use super::*;

// ---------- 终端 ----------

pub(crate) fn which(name: &str) -> Option<PathBuf> {
    let path_var = env::var_os("PATH")?;
    for dir in env::split_paths(&path_var) {
        for ext in ["exe", "cmd", "bat"] {
            let candidate = dir.join(format!("{name}.{ext}"));
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        let direct = dir.join(name);
        if direct.is_file() {
            return Some(direct);
        }
    }
    None
}

fn terminal_spec(config: &ConfigFile) -> (String, String) {
    let terminal = config.terminal_name();
    let custom = config
        .terminal_paths
        .get(&terminal)
        .cloned()
        .filter(|s| !s.trim().is_empty());
    let exe = custom.unwrap_or_else(|| terminal.clone());
    let kind = model::terminal_kind(&exe).to_string();
    (kind, exe)
}

fn to_wsl_path(path: &Path) -> Option<String> {
    let text = path.to_string_lossy();
    let mut chars = text.chars();
    let drive = chars.next()?;
    if !drive.is_ascii_alphabetic() || chars.next()? != ':' {
        return None;
    }
    let rest: String = chars.collect();
    Some(format!("/mnt/{}{}", drive.to_ascii_lowercase(), rest.replace('\\', "/")))
}

fn terminal_argv(kind: &str, exe: &str, cwd: &Path, command: &str) -> Vec<String> {
    let exe_is_file = Path::new(exe).is_file();
    match kind {
        "wt" => {
            if exe_is_file || which("wt").is_some() {
                vec![
                    exe.to_string(),
                    "-d".into(),
                    cwd.display().to_string(),
                    "cmd".into(),
                    "/k".into(),
                    command.to_string(),
                ]
            } else {
                vec!["cmd".into(), "/k".into(), command.to_string()]
            }
        }
        "pwsh" => {
            if exe_is_file || which("pwsh").is_some() {
                vec![
                    exe.to_string(),
                    "-NoExit".into(),
                    "-Command".into(),
                    command.to_string(),
                ]
            } else {
                vec![
                    "powershell".into(),
                    "-NoExit".into(),
                    "-Command".into(),
                    command.to_string(),
                ]
            }
        }
        "powershell" => vec![
            if exe_is_file { exe.to_string() } else { "powershell".into() },
            "-NoExit".into(),
            "-Command".into(),
            command.to_string(),
        ],
        "wsl" => {
            let linux_cwd = to_wsl_path(cwd).unwrap_or_else(|| "/".into());
            vec![
                if exe_is_file || which("wsl").is_some() {
                    exe.to_string()
                } else {
                    "wsl".into()
                },
                "--cd".into(),
                linux_cwd,
                "bash".into(),
                "-lic".into(),
                format!("{command}; exec bash"),
            ]
        }
        "mac-terminal" => vec![
            "osascript".into(),
            "-e".into(),
            format!(
                "tell application \"Terminal\" to do script \"{}\"",
                applescript_quote(&format!(
                    "cd {} && {}; exec zsh",
                    shell_double_quote(&cwd.display().to_string()),
                    command,
                )),
            ),
        ],
        "cmd" => vec![
            if exe_is_file { exe.to_string() } else { "cmd".into() },
            "/k".into(),
            command.to_string(),
        ],
        _ => vec!["cmd".into(), "/k".into(), command.to_string()],
    }
}

/// 在新终端窗口执行命令（不阻塞、不捕获输出）。
pub fn spawn_terminal(config: &ConfigFile, cwd: &Path, command: &str) -> Result<(), String> {
    spawn_terminal_env(config, cwd, command, &[])
}

fn spawn_terminal_env(
    config: &ConfigFile,
    cwd: &Path,
    command: &str,
    extra_env: &[(String, String)],
) -> Result<(), String> {
    let (kind, exe) = terminal_spec(config);
    let argv = terminal_argv(&kind, &exe, cwd, command);
    let mut process = Command::new(&argv[0]);
    process.args(&argv[1..]).current_dir(cwd);

    let stem = exe_stem(&argv[0]);
    let mut extra = extra_env.to_vec();
    if stem == "powershell" {
        match powershell_compatible_path(&env::var("PSModulePath").unwrap_or_default()) {
            Some(value) => process.env("PSModulePath", value),
            None => process.env_remove("PSModulePath"),
        };
    }
    if stem == "wsl" {
        extra = wsl_env(&extra);
    }
    process.envs(extra.iter().map(|(key, value)| (key, value)));

    #[cfg(windows)]
    {
        if kind != "wt" {
            process.creation_flags(CREATE_NEW_CONSOLE);
        }
    }
    process
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("启动终端失败：{e}"))
}

fn exe_stem(exe: &str) -> String {
    Path::new(exe)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(exe)
        .to_ascii_lowercase()
}

/// 清理给 Windows PowerShell 5.1 的 PSModulePath，避免命中的是 PowerShell 7 的模块。
fn powershell_compatible_path(value: &str) -> Option<String> {
    let keep: Vec<&str> = value
        .split(';')
        .filter(|part| {
            let low = part.to_lowercase().replace('/', "\\");
            let low = low.trim_end_matches('\\');
            if low.is_empty() {
                return false;
            }
            if low.contains("windowspowershell") {
                return true;
            }
            let padded = format!("{low}\\");
            !(padded.contains("\\pwsh\\")
                || low.ends_with("\\powershell\\modules")
                || low.contains("\\powershell\\7\\modules"))
        })
        .collect();
    if keep.is_empty() {
        None
    } else {
        Some(keep.join(";"))
    }
}

/// 把 ssh 自动输密码用的环境变量带进 WSL：换成 POSIX 脚本路径并在 WSLENV 里点名。
fn wsl_env(extra: &[(String, String)]) -> Vec<(String, String)> {
    let mut out = extra.to_vec();
    let script = model::config_dir().join("askpass-wsl.sh");
    if let Some((_, value)) = out.iter_mut().find(|(key, _)| key == "SSH_ASKPASS") {
        if let Some(path) = to_wsl_path(&script) {
            *value = path;
        }
    }
    let mut parts: Vec<String> = env::var("WSLENV")
        .unwrap_or_default()
        .split(':')
        .filter(|part| !part.is_empty())
        .map(str::to_string)
        .collect();
    if let Some((_, value)) = out.iter().find(|(key, _)| key == "WSLENV") {
        parts = value
            .split(':')
            .filter(|part| !part.is_empty())
            .map(str::to_string)
            .collect();
    }
    let have: Vec<String> = parts
        .iter()
        .map(|part| part.split('/').next().unwrap_or("").to_string())
        .collect();
    for name in ["SSH_ASKPASS", "SSH_ASKPASS_REQUIRE", "DISPLAY", "CSMAN_SSH_PW"] {
        if out.iter().any(|(key, _)| key == name) && !have.iter().any(|item| item == name) {
            parts.push(name.to_string());
        }
    }
    if !parts.is_empty() {
        if let Some((_, value)) = out.iter_mut().find(|(key, _)| key == "WSLENV") {
            *value = parts.join(":");
        } else {
            out.push(("WSLENV".into(), parts.join(":")));
        }
    }
    out
}

pub(crate) fn expand_env(raw: &str) -> String {
    let mut result = String::new();
    let mut rest = raw;
    while let Some(start) = rest.find('%') {
        result.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        if let Some(end) = after.find('%') {
            let name = &after[..end];
            match env::var(name) {
                Ok(value) => result.push_str(&value),
                Err(_) => {
                    result.push('%');
                    result.push_str(name);
                    result.push('%');
                }
            }
            rest = &after[end + 1..];
        } else {
            result.push_str(&rest[start..]);
            rest = "";
        }
    }
    result.push_str(rest);
    result
}

// ---------- SSH / 隧道 / 脚本 ----------

pub fn ssh_command(user: &str, host: &str, port: Option<&str>, accept_new: bool) -> String {
    let target = if user.is_empty() {
        host.to_string()
    } else {
        format!("{user}@{host}")
    };
    let port = port
        .filter(|p| !p.is_empty())
        .map(|p| format!(" -p {p}"))
        .unwrap_or_default();
    let check = if accept_new {
        " -o StrictHostKeyChecking=accept-new"
    } else {
        ""
    };
    format!("ssh{check}{port} {target}")
}

fn leading_number(text: &str) -> u32 {
    text.chars()
        .take_while(|c| c.is_ascii_digit())
        .collect::<String>()
        .parse()
        .unwrap_or(0)
}

/// OpenSSH >= 8.4 才支持 SSH_ASKPASS_REQUIRE=force。
fn ssh_supports_askpass() -> bool {
    let Ok(output) = Command::new("ssh").arg("-V").output() else {
        return false;
    };
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    let Some(pos) = text.find("OpenSSH") else {
        return false;
    };
    let rest = &text[pos + "OpenSSH".len()..];
    let rest = rest.strip_prefix("_for_Windows").unwrap_or(rest);
    let rest = rest.trim_start_matches(['_', '-', ' ']);
    let mut parts = rest.split('.');
    let major = parts.next().map(leading_number).unwrap_or(0);
    let minor = parts.next().map(leading_number).unwrap_or(0);
    major > 8 || (major == 8 && minor >= 4)
}

/// 生成 ssh 自动输密码的辅助脚本；Windows 是 bat（CRLF），Unix 是 sh（LF + 可执行位）。
fn ensure_askpass() -> Option<(PathBuf, PathBuf)> {
    let dir = model::config_dir();
    std::fs::create_dir_all(&dir).ok()?;
    let bat = dir.join("askpass.bat");
    if !bat.exists() {
        std::fs::write(
            &bat,
            b"@echo off\r\nsetlocal enabledelayedexpansion\r\necho !CSMAN_SSH_PW!\r\n",
        )
        .ok()?;
    }
    let sh = dir.join("askpass-wsl.sh");
    std::fs::write(&sh, b"#!/bin/sh\nprintf '%s\\n' \"$CSMAN_SSH_PW\"\n").ok()?;
    #[cfg(not(windows))]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&sh, std::fs::Permissions::from_mode(0o755));
    }
    Some((bat, sh))
}

fn askpass_env(password: &str) -> Option<Vec<(String, String)>> {
    if password.is_empty() || !ssh_supports_askpass() {
        return None;
    }
    let (bat, sh) = ensure_askpass()?;
    let script = if cfg!(windows) {
        bat.display().to_string()
    } else {
        sh.display().to_string()
    };
    Some(vec![
        ("SSH_ASKPASS".into(), script),
        ("SSH_ASKPASS_REQUIRE".into(), "force".into()),
        (
            "DISPLAY".into(),
            env::var("DISPLAY").unwrap_or_else(|_| "localhost:0".into()),
        ),
        ("CSMAN_SSH_PW".into(), password.to_string()),
    ])
}

pub fn connect_ssh(config: &ConfigFile, project: &Project, connection: &Connection) -> Result<(), String> {
    let password = crate::secrets::get(&crate::secrets::global_service(), &connection.name);
    let env = password.as_deref().and_then(askpass_env).unwrap_or_default();
    // 首连自动接受新主机密钥：askpass 被强制接管时，确认指纹会反复弹同一问题。
    let command = ssh_command(
        &connection.user,
        &connection.host,
        connection.port.as_deref(),
        !env.is_empty(),
    );
    spawn_terminal_env(config, Path::new(&project.path), &command, &env)
}

pub fn start_tunnel(config: &ConfigFile, project: &Project, tunnel: &Tunnel) -> Result<(), String> {
    let path = tunnel.config.trim();
    if path.is_empty() {
        return Err("隧道缺少 frpc 配置文件".into());
    }
    let command = format!("frpc -c \"{path}\"");
    spawn_terminal(config, Path::new(&project.path), &command)
}

pub fn run_script(config: &ConfigFile, project: &Project, script_name: &str, cmd: &str) -> Result<(), String> {
    let command = if cmd.trim().is_empty() {
        format!("just {script_name}")
    } else {
        cmd.to_string()
    };
    // 项目变量覆盖：just --set 注入（YAML 手写脚本不是 just 命令，跳过）
    let command = with_just_sets(&command, project);
    spawn_terminal(config, Path::new(&project.path), &command)
}

/// 把用户在参数面板改过的 justfile 变量拼成 `just --set k v …` 插到命令最前。
/// 只对 `just …` 命令生效；变量名必须是合法标识符，值走 quote_arg 转义。
fn with_just_sets(command: &str, project: &Project) -> String {
    if project.just_values.is_empty() {
        return command.to_string();
    }
    let mut sets = String::new();
    for (name, value) in &project.just_values {
        let valid = name
            .chars()
            .next()
            .map(|c| c.is_ascii_alphabetic() || c == '_')
            .unwrap_or(false)
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_');
        if valid {
            sets.push_str(&format!(" --set {} {}", name, quote_arg(value)));
        }
    }
    if sets.is_empty() {
        return command.to_string();
    }
    match command.strip_prefix("just") {
        Some(rest) => format!("just{sets}{rest}"),
        None => command.to_string(),
    }
}

/// 参数输入框的标签，说明类型：必填 / 默认值 / 可多值。
pub fn param_label(param: &RecipeParam) -> String {
    if param.variadic {
        format!("{}（可变参数，多个值用空格分隔）", param.name)
    } else if let Some(default) = &param.default {
        if default.is_empty() {
            format!("{}（可选）", param.name)
        } else {
            format!("{}（默认 {}）", param.name, default)
        }
    } else {
        format!("{}（必填）", param.name)
    }
}

/// 脚本悬浮提示里的参数签名：`deploy <target> [env=dev] [*flags]`。
pub fn param_signature(params: &[RecipeParam]) -> String {
    let parts: Vec<String> = params
        .iter()
        .map(|param| {
            if param.variadic {
                format!("[*{}]", param.name)
            } else if let Some(default) = &param.default {
                if default.is_empty() {
                    format!("[{}]", param.name)
                } else {
                    format!("[{}={}]", param.name, default)
                }
            } else {
                format!("<{}>", param.name)
            }
        })
        .collect();
    if parts.is_empty() {
        String::new()
    } else {
        format!(" {}", parts.join(" "))
    }
}

/// 把脚本 cmd 与参数值拼成最终命令：`just deploy prod --xx`。
/// 已保存的值优先；没保存的参数交给 justfile 自己的默认值（不拼 token）。
pub fn build_script_cmd(
    script: &Script,
    saved: Option<&BTreeMap<String, String>>,
) -> Result<String, String> {
    let mut parts: Vec<String> = Vec::new();
    for param in &script.params {
        let value = saved
            .and_then(|map| map.get(&param.name))
            .map(|value| value.trim().to_string())
            .unwrap_or_default();
        if param.variadic {
            for token in value.split_whitespace() {
                parts.push(quote_arg(token));
            }
        } else if value.is_empty() {
            if param.default.is_none() {
                return Err(format!("参数 {} 必填，请先填写（右键脚本可设置默认参数）", param.name));
            }
        } else {
            parts.push(quote_arg(&value));
        }
    }
    let base = script.cmd.trim().to_string();
    if parts.is_empty() {
        Ok(base)
    } else {
        Ok(format!("{base} {}", parts.join(" ")))
    }
}

/// 参数值含空白或 shell 特殊字符时加引号包裹（防注入，也防拆参）。
fn quote_arg(value: &str) -> String {
    let plain = value
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '/' | ':' | '@' | '%' | '+' | '='));
    if plain {
        return value.to_string();
    }
    #[cfg(windows)]
    {
        let mut out = String::from("\"");
        for ch in value.chars() {
            if ch == '"' || ch == '\\' {
                out.push('\\');
            }
            out.push(ch);
        }
        out.push('"');
        out
    }
    #[cfg(not(windows))]
    {
        format!("'{}'", value.replace('\'', "'\\''"))
    }
}

// ---------- macOS Terminal.app 的双层转义 ----------

/// 包进 shell 双引号内安全：转义 `\` `"` `` ` `` `$`。
fn shell_double_quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for ch in text.chars() {
        if matches!(ch, '\\' | '"' | '`' | '$') {
            out.push('\\');
        }
        out.push(ch);
    }
    out.push('"');
    out
}

/// 包进 AppleScript 字符串字面量内安全：转义 `\` 和 `"`。
fn applescript_quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        if matches!(ch, '\\' | '"') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_quote_escapes_specials() {
        assert_eq!(shell_double_quote("/tmp/a b"), "\"/tmp/a b\"");
        assert_eq!(shell_double_quote("a\"b"), "\"a\\\"b\"");
        assert_eq!(shell_double_quote("a\\b"), "\"a\\\\b\"");
        assert_eq!(shell_double_quote("a$b`c"), "\"a\\$b\\`c\"");
    }

    #[test]
    fn applescript_quote_escapes_specials() {
        assert_eq!(applescript_quote("plain"), "plain");
        assert_eq!(applescript_quote("say \"hi\""), "say \\\"hi\\\"");
        assert_eq!(applescript_quote("a\\b"), "a\\\\b");
    }

    #[test]
    fn mac_argv_roundtrip() {
        // 双层转义后，AppleScript 解析出的 shell 命令应还原出原始路径与命令
        let cwd = Path::new("/tmp/my dir");
        let argv = terminal_argv("mac-terminal", "Terminal", cwd, "echo \"hi\"");
        assert_eq!(argv[0], "osascript");
        let script = &argv[2];
        assert!(script.starts_with("tell application \"Terminal\" to do script \""));
        let inner = applescript_unquote(script).expect("应能还原 do script 的命令串");
        assert_eq!(inner, "cd \"/tmp/my dir\" && echo \"hi\"; exec zsh");
    }

    #[test]
    fn build_script_cmd_quotes_and_defaults() {
        let params = |defs: &[(&str, Option<&str>, bool)]| -> Vec<RecipeParam> {
            defs.iter()
                .map(|(name, default, variadic)| RecipeParam {
                    name: (*name).into(),
                    default: default.map(|d| d.into()),
                    variadic: *variadic,
                })
                .collect()
        };
        let mut script = Script {
            name: "deploy".into(),
            cmd: "just deploy".into(),
            description: String::new(),
            hidden: false,
            params: params(&[("target", None, false), ("env", Some("dev"), false)]),
        };

        // 无保存值：必填参数直接报错，不悄悄跑空参数
        let err = build_script_cmd(&script, None).unwrap_err();
        assert!(err.contains("target"));

        // 保存值含空格时加引号；未保存的 env 落到 justfile 默认值，不拼 token
        let mut saved = std::collections::BTreeMap::new();
        saved.insert("target".into(), "my target".into());
        assert_eq!(
            build_script_cmd(&script, Some(&saved)).unwrap(),
            if cfg!(windows) { "just deploy \"my target\"" } else { "just deploy 'my target'" }
        );

        // 可变参数按空格拆开逐个拼接
        script.params = params(&[("flags", None, true)]);
        let mut saved = std::collections::BTreeMap::new();
        saved.insert("flags".into(), "--verbose --dry-run".into());
        assert_eq!(
            build_script_cmd(&script, Some(&saved)).unwrap(),
            "just deploy --verbose --dry-run"
        );
    }

    #[test]
    fn param_signature_and_label() {
        let params = vec![
            RecipeParam { name: "target".into(), default: None, variadic: false },
            RecipeParam { name: "env".into(), default: Some("dev".into()), variadic: false },
            RecipeParam { name: "flags".into(), default: None, variadic: true },
        ];
        assert_eq!(
            param_signature(&params),
            " <target> [env=dev] [*flags]"
        );
        assert_eq!(param_label(&params[0]), "target（必填）");
        assert_eq!(param_label(&params[1]), "env（默认 dev）");
        assert_eq!(param_label(&params[2]), "flags（可变参数，多个值用空格分隔）");
    }

    #[test]
    fn with_just_sets_injects_project_vars() {
        let mut project = Project::default();
        // 非 just 命令不注入
        assert_eq!(with_just_sets("python a.py", &project), "python a.py");

        project.just_values.insert("port".into(), "9090".into());
        project.just_values.insert("msg".into(), "a b".into());
        project.just_values.insert("bad-name".into(), "x".into());
        assert_eq!(
            with_just_sets("just build", &project),
            if cfg!(windows) {
                "just --set port 9090 --set msg \"a b\" build"
            } else {
                "just --set port 9090 --set msg 'a b' build"
            }
        );
    }

    /// 还原 applescript_quote 的转义（仅测试用）。
    fn applescript_unquote(text: &str) -> Option<String> {
        let inner = text.strip_prefix("tell application \"Terminal\" to do script \"")?;
        let inner = inner.strip_suffix('"')?;
        let mut out = String::new();
        let mut chars = inner.chars();
        while let Some(ch) = chars.next() {
            if ch == '\\' {
                out.push(chars.next()?);
            } else {
                out.push(ch);
            }
        }
        Some(out)
    }
}
