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
    spawn_terminal(config, Path::new(&project.path), &command)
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
