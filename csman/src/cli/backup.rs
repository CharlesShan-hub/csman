//! CLI 备份命令：创建 / 查看 / 恢复加密备份。
//!
//! 约定：
//! - 备份密码只从标准输入读取（`--password-stdin`），不接受命令行明文；
//! - `restore` 会覆盖当前配置，必须带 `--yes`（缺失退出码 3）；
//! - 加解密、留底与凭据恢复一律复用 `crate::backup`，与 GUI 共用同一格式。

use std::path::{Path, PathBuf};

use serde_json::json;

use super::output::{CliError, Response};
use super::write::read_stdin_value;
use crate::{backup, model};

/// 按 `backup::*` 的错误文案归类错误码，保证损坏文件 / 错密码 / 不存在可区分。
fn backup_failure(err: String) -> CliError {
    let code = if err.starts_with("备份文件不存在") {
        "not_found"
    } else if err.starts_with("备份密码至少")
        || err == "备份密码处理失败"
        || err == "备份密码错误或文件已损坏"
    {
        "invalid_password"
    } else if err.starts_with("不是 csman 备份文件")
        || err.starts_with("不是有效的 csman 备份文件")
        || err.starts_with("备份由更高版本的 csman 创建")
        || err.starts_with("备份文件缺少内容")
        || err.starts_with("备份里没有 csman 配置文件")
    {
        "invalid_backup"
    } else {
        "backup_error"
    };
    CliError::failure(code, err)
}

fn ensure_password_stdin(flag: bool, command: &str) -> Result<(), CliError> {
    if !flag {
        return Err(CliError::usage(format!(
            "{command} 需要 --password-stdin 从标准输入读取备份密码"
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
                return Err(CliError::usage("备份输出路径不能为空"));
            }
            PathBuf::from(trimmed)
        }
        None => model::home_dir().join(backup::default_name()),
    };
    let password = read_stdin_value("备份密码")?;
    let result = backup::create_backup(&dest, &password, hint.unwrap_or(""))
        .map_err(backup_failure)?;
    let text = format!(
        "已创建加密备份：{} · {} 个文件 · {} 个项目密码 · {} 个连接密码",
        result.path.display(),
        result.files.len(),
        result.project_passwords,
        result.connection_passwords,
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
        "（无）"
    } else {
        info.hint.as_str()
    };
    let text = format!(
        "备份文件：{}\n创建时间：{}\ncsman 版本：{}\n密码提示：{hint}",
        file.trim(),
        info.created_at,
        info.csman_version,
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
        return Err(CliError::confirmation(
            "backup restore 会覆盖当前配置（覆盖前自动留底），需要 --yes 确认",
        ));
    }
    let password = read_stdin_value("备份密码")?;
    let path = Path::new(file.trim());
    let result = backup::restore_backup(path, &password).map_err(backup_failure)?;
    let mut text = format!(
        "恢复完成：{} 个文件 · {} 条凭据",
        result.files.len(),
        result.passwords
    );
    if !result.backup_dir.is_empty() {
        text.push_str(&format!(" · 原配置已留底到 {}", result.backup_dir));
    }
    let data = json!({
        "path": file.trim(),
        "files": result.files,
        "passwords": result.passwords,
        "backup_dir": result.backup_dir,
    });
    Ok(Response::new(data, text))
}
