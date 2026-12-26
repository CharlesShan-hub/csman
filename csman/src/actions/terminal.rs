//! 终端启动：探测终端类型、按终端构造 argv、在新窗口执行命令。
//! SSH 见 ssh.rs，脚本运行见 script_run.rs。

use super::*;
use crate::infra::i18n::tf;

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

pub(crate) fn to_wsl_path(path: &Path) -> Option<String> {
    let text = path.to_string_lossy();
    if let Some(wsl) = super::wsl::parse_wsl_unc(&text) {
        return Some(wsl.linux_path);
    }
    let mut chars = text.chars();
    let drive = chars.next()?;
    if !drive.is_ascii_alphabetic() || chars.next()? != ':' {
        return None;
    }
    let rest: String = chars.collect();
    Some(format!(
        "/mnt/{}{}",
        drive.to_ascii_lowercase(),
        rest.replace('\\', "/")
    ))
}

/// 以 `wsl.exe` 参数进入指定 WSL 目录执行命令。
fn wsl_shell_args(wsl: &super::wsl::WslPath, command: &str) -> Vec<String> {
    vec![
        "-d".into(),
        wsl.distro.clone(),
        "--cd".into(),
        wsl.linux_path.clone(),
        "bash".into(),
        "-lic".into(),
        format!("{command}; exec bash"),
    ]
}

/// 把 Windows 路径转成终端里可用的形式（统一反斜杠）。
fn windows_cwd_text(cwd: &Path) -> String {
    cwd.to_string_lossy().replace('/', "\\")
}

fn powershell_literal(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

fn terminal_argv(kind: &str, exe: &str, cwd: &Path, command: &str) -> Vec<String> {
    let exe_is_file = Path::new(exe).is_file();
    let wsl_unc = super::wsl::parse_wsl_unc(&cwd.to_string_lossy());
    match kind {
        "wt" => {
            if let Some(wsl) = &wsl_unc {
                if exe_is_file || which("wt").is_some() {
                    let mut argv = vec![exe.to_string(), "wsl.exe".into()];
                    argv.extend(wsl_shell_args(wsl, command));
                    return argv;
                }
                let mut argv = vec!["wsl".into()];
                argv.extend(wsl_shell_args(wsl, command));
                return argv;
            }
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
            let command = if wsl_unc.is_some() {
                format!(
                    "Set-Location -LiteralPath {}; {command}",
                    powershell_literal(&windows_cwd_text(cwd))
                )
            } else {
                command.to_string()
            };
            if exe_is_file || which("pwsh").is_some() {
                vec![
                    exe.to_string(),
                    "-NoExit".into(),
                    "-Command".into(),
                    command,
                ]
            } else {
                vec![
                    "powershell".into(),
                    "-NoExit".into(),
                    "-Command".into(),
                    command,
                ]
            }
        }
        "powershell" => {
            let command = if wsl_unc.is_some() {
                format!(
                    "Set-Location -LiteralPath {}; {command}",
                    powershell_literal(&windows_cwd_text(cwd))
                )
            } else {
                command.to_string()
            };
            vec![
                if exe_is_file {
                    exe.to_string()
                } else {
                    "powershell".into()
                },
                "-NoExit".into(),
                "-Command".into(),
                command,
            ]
        }
        "wsl" => {
            let mut argv = vec![if exe_is_file || which("wsl").is_some() {
                exe.to_string()
            } else {
                "wsl".into()
            }];
            if let Some(wsl) = &wsl_unc {
                argv.extend(wsl_shell_args(wsl, command));
            } else {
                let linux_cwd = to_wsl_path(cwd).unwrap_or_else(|| "/".into());
                argv.extend([
                    "--cd".into(),
                    linux_cwd,
                    "bash".into(),
                    "-lic".into(),
                    format!("{command}; exec bash"),
                ]);
            }
            argv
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
        "cmd" => {
            let command = if wsl_unc.is_some() {
                format!("pushd \"{}\" && {command}", windows_cwd_text(cwd))
            } else {
                command.to_string()
            };
            vec![
                if exe_is_file {
                    exe.to_string()
                } else {
                    "cmd".into()
                },
                "/k".into(),
                command,
            ]
        }
        _ => {
            let command = if wsl_unc.is_some() {
                format!("pushd \"{}\" && {command}", windows_cwd_text(cwd))
            } else {
                command.to_string()
            };
            vec!["cmd".into(), "/k".into(), command]
        }
    }
}

/// 在新终端窗口执行命令（不阻塞、不捕获输出）。
pub fn spawn_terminal(config: &ConfigFile, cwd: &Path, command: &str) -> Result<(), String> {
    spawn_terminal_env(config, cwd, command, &[])
}

pub(crate) fn spawn_terminal_env(
    config: &ConfigFile,
    cwd: &Path,
    command: &str,
    extra_env: &[(String, String)],
) -> Result<(), String> {
    let (kind, exe) = terminal_spec(config);
    let argv = terminal_argv(&kind, &exe, cwd, command);
    let mut process = Command::new(&argv[0]);
    process.args(&argv[1..]);
    if super::wsl::parse_wsl_unc(&cwd.to_string_lossy()).is_some() {
        // Windows 不能把 WSL UNC 路径作为子进程工作目录；目录切换已写进命令行。
        process.current_dir(env::temp_dir());
    } else {
        process.current_dir(cwd);
    }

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
        if kind != "wt" || exe_stem(&argv[0]) != exe_stem(&exe) {
            process.creation_flags(CREATE_NEW_CONSOLE);
        }
    }
    process.spawn().map(|_| ()).map_err(|e| {
        tf(
            "actions.terminal.err_spawn_failed",
            &[("error", &e.to_string())],
        )
    })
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
    if let Some((_, value)) = out.iter_mut().find(|(key, _)| key == "SSH_ASKPASS")
        && let Some(path) = to_wsl_path(&script)
    {
        *value = path;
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
    for name in [
        "SSH_ASKPASS",
        "SSH_ASKPASS_REQUIRE",
        "DISPLAY",
        "CSMAN_SSH_PW",
    ] {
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

// ---------- 隧道 ----------

pub fn start_tunnel(config: &ConfigFile, project: &Project, tunnel: &Tunnel) -> Result<(), String> {
    let path = tunnel.config.trim();
    if path.is_empty() {
        return Err(crate::infra::i18n::t("actions.terminal.err_missing_frpc_config").into());
    }
    let command = format!("frpc -c \"{path}\"");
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

    #[test]
    fn to_wsl_path_accepts_wsl_unc_and_drive_paths() {
        assert_eq!(
            to_wsl_path(Path::new(
                r"\\wsl.localhost\Ubuntu\home\charles\project\learn-java"
            )),
            Some("/home/charles/project/learn-java".into())
        );
        assert_eq!(
            to_wsl_path(Path::new(r"\\?\UNC\wsl$\Ubuntu-22.04\home\charles")),
            Some("/home/charles".into())
        );
        assert_eq!(
            to_wsl_path(Path::new(r"C:\Users\charles\project")),
            Some("/mnt/c/Users/charles/project".into())
        );
        assert_eq!(to_wsl_path(Path::new("relative/path")), None);
    }

    #[test]
    fn wsl_kind_uses_wsl_distro_and_linux_cwd() {
        let cwd = Path::new(r"\\wsl.localhost\Ubuntu\home\charles\project");
        let argv = terminal_argv("wsl", "wsl", cwd, "just build");
        assert_eq!(
            argv,
            vec![
                "wsl",
                "-d",
                "Ubuntu",
                "--cd",
                "/home/charles/project",
                "bash",
                "-lic",
                "just build; exec bash",
            ]
        );
    }

    #[test]
    fn windows_shells_switch_to_wsl_unc_directory() {
        let cwd = Path::new(r"\\wsl.localhost\Ubuntu\home\charles\project");

        let cmd = terminal_argv("cmd", "cmd", cwd, "just build");
        assert_eq!(cmd[0], "cmd");
        assert_eq!(
            cmd[2],
            r#"pushd "\\wsl.localhost\Ubuntu\home\charles\project" && just build"#
        );

        for kind in ["powershell", "pwsh"] {
            let argv = terminal_argv(kind, kind, cwd, "just build");
            assert_eq!(
                argv[3],
                r"Set-Location -LiteralPath '\\wsl.localhost\Ubuntu\home\charles\project'; just build"
            );
        }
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
