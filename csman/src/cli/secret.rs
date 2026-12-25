//! 凭据读取：`secret get <项目> <键>` / `secret get --connection <连接名>`。
//!
//! 这是 CLI 唯一的明文出口：普通文本模式 stdout 只输出值（方便 `$(...)`）；
//! `--json` 时值放在统一信封的 `data.value`，不混入任何提示。

use serde_json::json;

use super::context::{find_project, load};
use super::output::{CliError, Response};
use crate::infra::i18n::{t, tf};
use crate::infra::secrets;

pub(super) fn get(
    project: Option<&str>,
    key: Option<&str>,
    connection: Option<&str>,
) -> Result<Response, CliError> {
    match (connection, project, key) {
        (Some(connection), None, None) => connection_password(connection.trim()),
        (None, Some(project), Some(key)) => project_secret(project.trim(), key.trim()),
        _ => Err(CliError::usage(t("cli.secret.usage"))),
    }
}

fn project_secret(project_name: &str, key: &str) -> Result<Response, CliError> {
    if project_name.is_empty() {
        return Err(CliError::usage(t("cli.secret.project_name_empty")));
    }
    if key.is_empty() {
        return Err(CliError::usage(t("cli.secret.key_empty")));
    }
    let loaded = load()?;
    let project = find_project(&loaded.projects, project_name)?;
    let value = secrets::get(&secrets::service(&project.name), key).ok_or_else(|| {
        CliError::failure(
            "not_found",
            tf(
                "cli.secret.secret_not_found",
                &[
                    ("project", project.name.as_str()),
                    ("key", key),
                ],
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
        return Err(CliError::usage(t("cli.secret.connection_name_empty")));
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
                tf(
                    "cli.secret.connection_not_found",
                    &[("name", connection_name)],
                ),
            )
        })?;
    let value = secrets::get(&secrets::global_service(), &connection.name).ok_or_else(|| {
        CliError::failure(
            "not_found",
            tf(
                "cli.secret.connection_password_not_found",
                &[("name", connection.name.as_str())],
            ),
        )
    })?;
    let data = json!({
        "scope": "connection",
        "connection": connection.name.as_str(),
        "value": value.as_str(),
    });
    Ok(Response::new(data, value))
}
