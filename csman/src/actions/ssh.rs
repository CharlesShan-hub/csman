//! SSH 连接：命令构造、OpenSSH askpass 自动输密码、在终端发起连接。

use super::terminal::spawn_terminal_env;
use super::*;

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
