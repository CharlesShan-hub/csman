//! CLI 备份命令：创建 / 查看 / 恢复加密备份。
//!
//! 约定：
//! - 备份密码只从标准输入读取（`--password-stdin`），不接受命令行明文；
//! - `restore` 会覆盖当前配置，必须带 `--yes`（缺失退出码 3）；
//! - 加解密、留底与凭据恢复一律复用 `crate::infra::backup`，与 GUI 共用同一格式。

use std::path::{Path, PathBuf};

use serde_json::json;

use super::output::{CliError, Response};
use super::write::read_stdin_value;
use crate::infra::i18n::{t, tf};
use crate::{infra::backup, model};

/// 带占位符文案里固定不变的前缀（用于按当前语言文案归类带动态部分的错误）。
fn text_prefix(key: &'static str) -> &'static str {
    t(key).split('{').next().unwrap_or("")
}

/// 按 `backup::*` 的错误文案归类错误码，保证损坏文件 / 错密码 / 不存在可区分。
fn backup_failure(err: String) -> CliError {
    let code = if err.starts_with(text_prefix("backup.file_not_found")) {
        "not_found"
    } else if err.starts_with(text_prefix("backup.password_too_short"))
        || err == t("backup.password_process_failed")
        || err == t("backup.bad_password")
    {
        "invalid_password"
    } else if err == t("backup.not_backup_file")
        || err == t("backup.invalid_file")
        || err == t("backup.version_too_new")
        || err == t("backup.missing_payload")
        || err == t("backup.no_files_in_backup")
    {
        "invalid_backup"
    } else {
        "backup_error"
    };
    CliError::failure(code, err)
}

fn ensure_password_stdin(flag: bool, command: &str) -> Result<(), CliError> {
    if !flag {
        return Err(CliError::usage(tf(
            "cli.backup.password_stdin_required",
            &[("command", command)],
        )));
    }
    Ok(())
}

/// `backup create [--output 路径] [--hint 提示] --password-stdin`。
pub fn create(
    output: Option<&str>,
    hint: Option<&str>,
    password_stdin: bool,
) -> Result<Response, CliError> {
    ensure_password_stdin(password_stdin, "backup create")?;
    let dest = match output {
        Some(path) => {
            let trimmed = path.trim();
            if trimmed.is_empty() {
                return Err(CliError::usage(t("cli.backup.output_path_empty")));
            }
            PathBuf::from(trimmed)
        }
        None => model::home_dir().join(backup::default_name()),
    };
    let password = read_stdin_value(t("cli.backup.what_password"))?;
    let result = backup::create_backup(&dest, &password, hint.unwrap_or(""))
        .map_err(backup_failure)?;
    let text = tf(
        "cli.backup.create_summary",
        &[
            ("path", &result.path.display().to_string()),
            ("files", &result.files.len().to_string()),
            ("project_passwords", &result.project_passwords.to_string()),
            (
                "connection_passwords",
                &result.connection_passwords.to_string(),
            ),
        ],
    );
    let data = json!({
        "path": result.path.display().to_string(),
        "files": result.files,
        "project_passwords": result.project_passwords,
        "connection_passwords": result.connection_passwords,
    });
    Ok(Response::new(data, text))
}

/// `backup info <文件>`：读取备份头信息（不解密）。
pub fn info(file: &str) -> Result<Response, CliError> {
    let path = Path::new(file.trim());
    let info = backup::read_info(path).map_err(backup_failure)?;
    let hint = if info.hint.is_empty() {
        t("cli.backup.none_placeholder")
    } else {
        info.hint.as_str()
    };
    let text = tf(
        "cli.backup.info_text",
        &[
            ("file", file.trim()),
            ("created_at", info.created_at.as_str()),
            ("csman_version", info.csman_version.as_str()),
            ("hint", hint),
        ],
    );
    let data = json!({
        "path": file.trim(),
        "created_at": info.created_at,
        "csman_version": info.csman_version,
        "hint": info.hint,
    });
    Ok(Response::new(data, text))
}

/// `backup restore <文件> --password-stdin --yes`：恢复备份并覆盖当前配置。
pub fn restore(file: &str, password_stdin: bool, yes: bool) -> Result<Response, CliError> {
    ensure_password_stdin(password_stdin, "backup restore")?;
    if !yes {
        return Err(CliError::confirmation(t("cli.backup.restore_confirm")));
    }
    let password = read_stdin_value(t("cli.backup.what_password"))?;
    let path = Path::new(file.trim());
    let result = backup::restore_backup(path, &password).map_err(backup_failure)?;
    let mut text = tf(
        "cli.backup.restore_summary",
        &[
            ("files", &result.files.len().to_string()),
            ("credentials", &result.passwords.to_string()),
        ],
    );
    if !result.backup_dir.is_empty() {
        text.push_str(&tf(
            "cli.backup.restore_backup_dir",
            &[("dir", result.backup_dir.as_str())],
        ));
    }
    let data = json!({
        "path": file.trim(),
        "files": result.files,
        "passwords": result.passwords,
        "backup_dir": result.backup_dir,
    });
    Ok(Response::new(data, text))
}
