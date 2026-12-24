//! 凭据读取：`secret get <项目> <键>` / `secret get --connection <连接名>`。
//!
//! 这是 CLI 唯一的明文出口：普通文本模式 stdout 只输出值（方便 `$(...)`）；
//! `--json` 时值放在统一信封的 `data.value`，不混入任何提示。

use serde_json::json;

use super::context::{find_project, load};
use super::output::{CliError, Response};
use crate::secrets;

pub(super) fn get(
    project: Option<&str>,
    key: Option<&str>,
    connection: Option<&str>,
) -> Result<Response, CliError> {
    match (connection, project, key) {
        (Some(connection), None, None) => connection_password(connection.trim()),
        (None, Some(project), Some(key)) => project_secret(project.trim(), key.trim()),
        _ => Err(CliError::usage(
            "用法：csman-cli secret get <项目> <键> 或 csman-cli secret get --connection <连接名>",
        )),
    }
}

fn project_secret(project_name: &str, key: &str) -> Result<Response, CliError> {
    if project_name.is_empty() {
        return Err(CliError::usage("项目名不能为空"));
    }
    if key.is_empty() {
        return Err(CliError::usage(
            "密钥键不能为空（数据库密码请用 db:<备忘名> 作键）",
        ));
    }
    let loaded = load()?;
    let project = find_project(&loaded.projects, project_name)?;
    let value = secrets::get(&secrets::service(&project.name), key).ok_or_else(|| {
        CliError::failure(
            "not_found",
            format!(
                "项目「{}」没有已保存的密钥：{key}（数据库密码请用 db:<备忘名> 作键）",
                project.name
            ),
        )
    })?;
    let data = json!({
        "scope": "project",
        "project": project.name.as_str(),
        "key": key,
        "value": value.as_str(),
    });
    Ok(Response::new(data, value))
}

fn connection_password(connection_name: &str) -> Result<Response, CliError> {
    if connection_name.is_empty() {
        return Err(CliError::usage("连接名不能为空"));
    }
    let loaded = load()?;
    let connection = loaded
        .connections
        .iter()
        .find(|connection| connection.name == connection_name)
        .or_else(|| {
            loaded
                .connections
                .iter()
                .find(|connection| connection.name.eq_ignore_ascii_case(connection_name))
        })
        .ok_or_else(|| {
            CliError::failure(
                "not_found",
                format!("未找到全局连接：{connection_name}"),
            )
        })?;
    let value = secrets::get(&secrets::global_service(), &connection.name).ok_or_else(|| {
        CliError::failure(
            "not_found",
            format!("连接「{}」没有已保存的密码", connection.name),
        )
    })?;
    let data = json!({
        "scope": "connection",
        "connection": connection.name.as_str(),
        "value": value.as_str(),
    });
    Ok(Response::new(data, value))
}
