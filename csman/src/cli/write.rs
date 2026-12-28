//! CLI 写命令：备注 / 项目 / 密钥的新增、修改与删除。
//!
//! 约定：
//! - 正文与密钥值只从文件 / stdin / `--value-stdin` 读取，不接受命令行明文；
//! - 删除类操作必须带 `--yes`（缺失退出码 3），`--dry-run` 只预览不写入；
//! - 落盘一律调用 `model` 共享实现层（与 GUI 共用校验、改名联动与文件锁）。

use std::fs;
use std::io::Read;
use std::path::Path;

use serde_json::json;

use super::args::ResourceFields;
use super::context::{find_project, load};
use super::output::{CliError, Response};
use crate::infra::i18n::{t, tf};
use crate::infra::secrets;
use crate::model::{self, Connection, Project, ProjectDraft};

pub(super) fn write_failure(err: String) -> CliError {
    CliError::failure("write_error", err)
}

/// 语言输入归一化：接受语言标签（大小写不敏感）、本名，或唯一匹配的语言主标签（如 `en` / `zh`）。
fn resolve_language(input: &str, available: &[&'static str]) -> Option<&'static str> {
    if input.is_empty() {
        return None;
    }
    if let Some(code) = available
        .iter()
        .find(|code| code.eq_ignore_ascii_case(input))
        .copied()
    {
        return Some(code);
    }
    if let Some(code) = available
        .iter()
        .find(|code| crate::infra::i18n::locale_native_name(code).eq_ignore_ascii_case(input))
        .copied()
    {
        return Some(code);
    }
    let mut prefix = available.iter().filter(|code| {
        code.split('-')
            .next()
            .map(|part| part.eq_ignore_ascii_case(input))
            .unwrap_or(false)
    });
    let first = prefix.next().copied()?;
    if prefix.next().is_none() {
        Some(first)
    } else {
        None
    }
}

/// `language set <代码>`：校验语言存在后写入 config.yaml，并立即切换本进程输出语言。
pub fn language_set(input: &str) -> Result<Response, CliError> {
    let trimmed = input.trim();
    let available = crate::infra::i18n::available_locales();
    let Some(code) = resolve_language(trimmed, &available) else {
        return Err(CliError::failure(
            "invalid_language",
            tf(
                "cli.read.language_unknown",
                &[("code", input), ("available", &available.join(", "))],
            ),
        ));
    };
    model::save_language(code).map_err(write_failure)?;
    crate::infra::i18n::set_locale(code);
    let name = crate::infra::i18n::locale_native_name(code);
    Ok(Response::new(
        json!({ "code": code, "native_name": name, "saved": true }),
        tf(
            "cli.read.language_set_done",
            &[("code", code), ("name", &name)],
        ),
    ))
}

pub(super) fn read_stdin(what: &str) -> Result<String, CliError> {
    let mut text = String::new();
    std::io::stdin().read_to_string(&mut text).map_err(|err| {
        CliError::failure(
            "io_error",
            tf(
                "cli.write.err_read_stdin",
                &[("what", what), ("error", &err.to_string())],
            ),
        )
    })?;
    Ok(text)
}

pub(super) fn read_source(path: &str, what: &str) -> Result<String, CliError> {
    if path == "-" {
        return read_stdin(what);
    }
    fs::read_to_string(path).map_err(|err| {
        CliError::failure(
            "io_error",
            tf(
                "cli.write.err_read_file",
                &[("path", path), ("error", &err.to_string())],
            ),
        )
    })
}

/// 破坏性操作的确认门槛：真实执行需要 `--yes`，dry-run 预览不需要。
fn confirm(operation: &str, yes: bool, dry_run: bool) -> Result<(), CliError> {
    if !dry_run && !yes {
        return Err(CliError::confirmation(tf(
            "cli.write.err_need_yes",
            &[("operation", operation)],
        )));
    }
    Ok(())
}

/// 从标准输入读取一行值并去掉行尾换行；空值报错，用于密钥值与备份密码。
pub(super) fn read_stdin_value(what: &str) -> Result<String, CliError> {
    let raw = read_stdin(what)?;
    let value = raw.trim_end_matches(['\r', '\n']).to_string();
    if value.is_empty() {
        return Err(CliError::failure(
            "invalid_value",
            tf("cli.write.err_stdin_empty", &[("what", what)]),
        ));
    }
    Ok(value)
}

/// 必填文本参数：去掉首尾空白后不能为空。
pub(super) fn required_arg(value: &str, what: &str) -> Result<String, CliError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(CliError::usage(tf(
            "cli.write.err_arg_empty",
            &[("what", what)],
        )));
    }
    Ok(trimmed.to_string())
}

/// `note set <项目> <标题> --file <路径|->`：新建或覆盖备忘正文。
pub fn note_set(
    project: &str,
    title: &str,
    file: &str,
    dry_run: bool,
) -> Result<Response, CliError> {
    let project_key = required_arg(project, t("cli.write.what_project_name"))?;
    let title = required_arg(title, t("cli.write.what_note_title"))?;
    let loaded = load()?;
    let found = find_project(&loaded.projects, &project_key)?;
    let original = found
        .notes
        .iter()
        .find(|note| note.title == title)
        .map(|note| note.title.clone());
    let overwritten = original.is_some();

    if dry_run {
        if file != "-" && !Path::new(file).is_file() {
            return Err(CliError::failure(
                "io_error",
                tf("cli.write.err_file_missing", &[("file", file)]),
            ));
        }
        let action = if overwritten {
            t("cli.write.action_update")
        } else {
            t("cli.write.action_create")
        };
        let data = json!({
            "project": found.name,
            "title": title,
            "overwritten": overwritten,
            "dry_run": true,
        });
        let text = tf(
            "cli.write.dry_run_note_set",
            &[
                ("action", action),
                ("project", found.name.as_str()),
                ("title", title.as_str()),
            ],
        );
        return Ok(Response::new(data, text));
    }

    let content = read_source(file, t("cli.write.what_note_body"))?;
    model::set_note(&found.name, original.as_deref(), &title, &content).map_err(write_failure)?;
    let data = json!({
        "project": found.name,
        "title": title,
        "overwritten": overwritten,
        "bytes": content.len(),
        "dry_run": false,
    });
    let text = tf(
        "cli.write.note_saved",
        &[("project", found.name.as_str()), ("title", title.as_str())],
    );
    Ok(Response::new(data, text))
}

/// `note remove <项目> <标题> --yes`：删除指定备忘。
pub fn note_remove(
    project: &str,
    title: &str,
    yes: bool,
    dry_run: bool,
) -> Result<Response, CliError> {
    confirm(t("cli.write.op_remove_note"), yes, dry_run)?;
    let project_key = required_arg(project, t("cli.write.what_project_name"))?;
    let title = required_arg(title, t("cli.write.what_note_title"))?;
    let loaded = load()?;
    let found = find_project(&loaded.projects, &project_key)?;
    let existing = found
        .notes
        .iter()
        .find(|note| note.title == title)
        .ok_or_else(|| {
            CliError::failure(
                "not_found",
                tf(
                    "cli.write.note_not_found",
                    &[("project", found.name.as_str()), ("title", title.as_str())],
                ),
            )
        })?;
    let title = existing.title.clone();

    if dry_run {
        let data = json!({ "project": found.name, "title": title, "dry_run": true });
        let text = tf(
            "cli.write.dry_run_note_remove",
            &[("project", found.name.as_str()), ("title", title.as_str())],
        );
        return Ok(Response::new(data, text));
    }

    model::remove_note(&found.name, &title).map_err(write_failure)?;
    let data = json!({ "project": found.name, "title": title, "dry_run": false });
    let text = tf(
        "cli.write.note_removed",
        &[("project", found.name.as_str()), ("title", title.as_str())],
    );
    Ok(Response::new(data, text))
}

/// `project add <名字> <路径> [--group] [--description]`：新增项目。
pub fn project_add(
    name: &str,
    path: &str,
    group: Option<&str>,
    description: Option<&str>,
    dry_run: bool,
) -> Result<Response, CliError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(CliError::usage(tf(
            "cli.write.err_arg_empty",
            &[("what", t("cli.write.what_project_name"))],
        )));
    }
    let path = path.trim();
    if path.is_empty() {
        return Err(CliError::usage(t("cli.write.err_project_path_empty")));
    }
    let group = group.map(str::trim).unwrap_or("");
    if !group.is_empty() && model::is_archive_group(group) {
        return Err(CliError::failure(
            "invalid_group",
            tf("cli.write.err_reserved_group", &[("group", group)]),
        ));
    }
    let description = description.map(str::trim).unwrap_or("");
    let draft = ProjectDraft {
        name: name.to_string(),
        path: path.to_string(),
        group: group.to_string(),
        description: description.to_string(),
        icon: String::new(),
        color: String::new(),
    };

    let loaded = load()?;
    let would_register_group =
        !group.is_empty() && !loaded.config.groups.iter().any(|g| g.trim() == group);
    let group_registered = if dry_run {
        would_register_group
    } else {
        let (resolved_name, resolved_path) =
            model::upsert_project(None, &draft).map_err(write_failure)?;
        let registered = if group.is_empty() {
            false
        } else {
            model::ensure_group(group).map_err(write_failure)?
        };
        let data = json!({
            "project": resolved_name,
            "path": resolved_path,
            "group": group,
            "description": description,
            "group_registered": registered,
            "dry_run": false,
        });
        let mut text = tf(
            "cli.write.project_added",
            &[("project", resolved_name.as_str())],
        );
        if registered {
            text.push_str(&tf(
                "cli.write.group_registered_suffix",
                &[("group", group)],
            ));
        }
        return Ok(Response::new(data, text));
    };

    let (resolved_name, resolved_path) =
        model::validate_project(None, &draft).map_err(write_failure)?;
    let data = json!({
        "project": resolved_name,
        "path": resolved_path,
        "group": group,
        "description": description,
        "group_registered": group_registered,
        "dry_run": true,
    });
    let mut text = tf(
        "cli.write.dry_run_project_add",
        &[
            ("project", resolved_name.as_str()),
            ("path", &resolved_path),
        ],
    );
    if group_registered {
        text.push_str(&tf(
            "cli.write.group_will_register_suffix",
            &[("group", group)],
        ));
    }
    Ok(Response::new(data, text))
}

/// `project edit <项目> [--name] [--path] [--group] [--description] [--default-script]`。
pub fn project_edit(
    project: &str,
    name: Option<&str>,
    path: Option<&str>,
    group: Option<&str>,
    description: Option<&str>,
    default_script: Option<&str>,
    dry_run: bool,
) -> Result<Response, CliError> {
    if name.is_none()
        && path.is_none()
        && group.is_none()
        && description.is_none()
        && default_script.is_none()
    {
        return Err(CliError::usage(t("cli.write.err_edit_no_fields")));
    }
    let project_key = required_arg(project, t("cli.write.what_project_name"))?;
    let loaded = load()?;
    let old = find_project(&loaded.projects, &project_key)?;

    let new_name = match name {
        Some(value) => {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                return Err(CliError::usage(tf(
                    "cli.write.err_arg_empty",
                    &[("what", t("cli.write.what_project_name"))],
                )));
            }
            trimmed.to_string()
        }
        None => old.name.clone(),
    };
    let new_path = match path {
        Some(value) => {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                return Err(CliError::usage(t("cli.write.err_project_path_empty")));
            }
            trimmed.to_string()
        }
        None => old.path.clone(),
    };
    let new_group = match group {
        Some(value) => value.trim().to_string(),
        None => old.group.clone(),
    };
    if group.is_some() && !new_group.is_empty() && model::is_archive_group(&new_group) {
        return Err(CliError::failure(
            "invalid_group",
            tf(
                "cli.write.err_reserved_group",
                &[("group", new_group.as_str())],
            ),
        ));
    }
    let new_description = match description {
        Some(value) => value.trim().to_string(),
        None => old.description.clone(),
    };
    let new_default_script = match default_script {
        Some(value) => {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                Some(String::new())
            } else {
                let matched = old
                    .scripts
                    .iter()
                    .find(|script| script.name == trimmed)
                    .or_else(|| {
                        old.scripts
                            .iter()
                            .find(|script| script.name.eq_ignore_ascii_case(trimmed))
                    })
                    .ok_or_else(|| {
                        let available: Vec<&str> = old
                            .scripts
                            .iter()
                            .map(|script| script.name.as_str())
                            .collect();
                        if available.is_empty() {
                            CliError::failure(
                                "not_found",
                                tf(
                                    "cli.write.err_no_scripts",
                                    &[("project", old.name.as_str()), ("script", trimmed)],
                                ),
                            )
                        } else {
                            let available_text = available.join(", ");
                            CliError::failure(
                                "not_found",
                                tf(
                                    "cli.write.err_script_not_found",
                                    &[
                                        ("project", old.name.as_str()),
                                        ("script", trimmed),
                                        ("available", &available_text),
                                    ],
                                ),
                            )
                        }
                    })?;
                Some(matched.name.clone())
            }
        }
        None => None,
    };

    let draft = ProjectDraft {
        name: new_name.clone(),
        path: new_path.clone(),
        group: new_group.clone(),
        description: new_description.clone(),
        icon: old.icon.clone(),
        color: old.color.clone(),
    };
    let group_will_register = !new_group.is_empty()
        && !model::is_archive_group(&new_group)
        && !loaded.config.groups.iter().any(|g| g.trim() == new_group);
    let final_default_script = match &new_default_script {
        Some(value) if value.is_empty() => None,
        Some(value) => Some(value.clone()),
        None => old.default_script.clone().filter(|value| !value.is_empty()),
    };

    let mut moved = 0;
    let (resolved_name, resolved_path, group_registered) = if dry_run {
        let (resolved_name, resolved_path) =
            model::validate_project(Some(&old.name), &draft).map_err(write_failure)?;
        (resolved_name, resolved_path, group_will_register)
    } else {
        let (resolved_name, resolved_path) =
            model::upsert_project(Some(&old.name), &draft).map_err(write_failure)?;
        if resolved_name != old.name {
            moved = model::after_project_rename(old, &resolved_name).map_err(write_failure)?;
        }
        let registered = if new_group.is_empty() {
            false
        } else {
            model::ensure_group(&new_group).map_err(write_failure)?
        };
        if let Some(script) = &new_default_script {
            model::set_default_script(&resolved_name, script).map_err(write_failure)?;
        }
        (resolved_name, resolved_path, registered)
    };
    let renamed = old.name != resolved_name;
    let data = json!({
        "project": old.name,
        "name": resolved_name,
        "path": resolved_path,
        "group": new_group,
        "description": new_description,
        "default_script": final_default_script,
        "renamed": renamed,
        "migrated_credentials": moved,
        "group_registered": group_registered,
        "dry_run": dry_run,
    });
    let mut text = if dry_run {
        if renamed {
            tf(
                "cli.write.dry_run_project_update_renamed",
                &[("old", old.name.as_str()), ("new", resolved_name.as_str())],
            )
        } else {
            tf(
                "cli.write.dry_run_project_update",
                &[("project", resolved_name.as_str())],
            )
        }
    } else if renamed {
        tf(
            "cli.write.project_updated_renamed",
            &[("old", old.name.as_str()), ("new", resolved_name.as_str())],
        )
    } else {
        tf(
            "cli.write.project_updated",
            &[("project", resolved_name.as_str())],
        )
    };
    if group_registered {
        if dry_run {
            text.push_str(&tf(
                "cli.write.group_will_register_suffix",
                &[("group", new_group.as_str())],
            ));
        } else {
            text.push_str(&tf(
                "cli.write.group_registered_suffix",
                &[("group", new_group.as_str())],
            ));
        }
    }
    if moved > 0 {
        text.push_str(&tf(
            "cli.write.migrated_credentials_suffix",
            &[("count", &moved.to_string())],
        ));
    }
    Ok(Response::new(data, text))
}

/// `project remove <项目> --yes`：只从 projects.yaml 移出项目。
pub fn project_remove(project: &str, yes: bool, dry_run: bool) -> Result<Response, CliError> {
    confirm(t("cli.write.op_remove_project"), yes, dry_run)?;
    let project_key = required_arg(project, t("cli.write.what_project_name"))?;
    let loaded = load()?;
    let found = find_project(&loaded.projects, &project_key)?;
    if dry_run {
        let data = json!({ "project": found.name, "dry_run": true });
        let text = tf(
            "cli.write.dry_run_project_remove",
            &[("project", found.name.as_str())],
        );
        return Ok(Response::new(data, text));
    }
    model::remove_project_entry(&found.name).map_err(write_failure)?;
    let data = json!({ "project": found.name, "dry_run": false });
    let text = tf(
        "cli.write.project_removed",
        &[("project", found.name.as_str())],
    );
    Ok(Response::new(data, text))
}

/// `secret set <项目> <键> --value-stdin [--description]` 或 `--connection <连接>`：保存密钥、数据库密码或连接密码。
pub fn secret_set(
    project: Option<&str>,
    key: Option<&str>,
    connection: Option<&str>,
    value_stdin: bool,
    description: Option<&str>,
    dry_run: bool,
) -> Result<Response, CliError> {
    if !value_stdin {
        return Err(CliError::usage(t("cli.write.err_require_value_stdin")));
    }
    if let Some(connection) = connection {
        if description.is_some() {
            return Err(CliError::usage(t("cli.write.err_connection_no_description")));
        }
        let wanted = required_arg(connection, t("cli.write.what_connection_name"))?;
        let loaded = load()?;
        let found = find_connection(&loaded.connections, &wanted)?;
        let name = found.name.clone();
        if dry_run {
            let data = json!({
                "scope": "connection",
                "connection": name,
                "kind": "connection",
                "dry_run": true,
            });
            let text = tf(
                "cli.write.dry_run_set_connection_password",
                &[("connection", name.as_str())],
            );
            return Ok(Response::new(data, text));
        }
        let value = read_stdin_value(t("cli.write.what_secret_value"))?;
        let service = secrets::global_service();
        secrets::set(&service, &name, &value).map_err(|err| {
            CliError::failure(
                "secret_error",
                tf(
                    "cli.write.err_save_connection_password",
                    &[("error", &err.to_string())],
                ),
            )
        })?;
        let data = json!({
            "scope": "connection",
            "connection": name,
            "kind": "connection",
            "dry_run": false,
        });
        let text = tf(
            "cli.write.connection_password_set",
            &[("connection", name.as_str())],
        );
        return Ok(Response::new(data, text));
    }
    let Some(project) = project else {
        return Err(CliError::usage(t(
            "cli.write.err_need_project_or_connection",
        )));
    };
    let project_key = required_arg(project, t("cli.write.what_project_name"))?;
    let key = key.unwrap_or_default().trim();
    if key.is_empty() {
        return Err(CliError::usage(t("cli.write.err_secret_key_empty")));
    }
    let loaded = load()?;
    let found = find_project(&loaded.projects, &project_key)?;

    if let Some(db_name) = key.strip_prefix("db:") {
        if db_name.is_empty() {
            return Err(CliError::usage(t("cli.write.err_db_key_format")));
        }
        if description.is_some() {
            return Err(CliError::usage(tf(
                "cli.write.err_db_no_description",
                &[("database", db_name)],
            )));
        }
        let database = found
            .databases
            .iter()
            .find(|database| database.name == db_name)
            .ok_or_else(|| {
                CliError::failure(
                    "not_found",
                    tf(
                        "cli.write.err_database_not_found",
                        &[("project", found.name.as_str()), ("database", db_name)],
                    ),
                )
            })?;
        let db_name = database.name.clone();
        if dry_run {
            let data = json!({
                "project": found.name,
                "key": key,
                "kind": "database",
                "database": db_name,
                "dry_run": true,
            });
            let text = tf(
                "cli.write.dry_run_set_db_password",
                &[("project", found.name.as_str()), ("key", key)],
            );
            return Ok(Response::new(data, text));
        }
        let value = read_stdin_value(t("cli.write.what_secret_value"))?;
        let service = secrets::service(&found.name);
        let secret_key = secrets::db_key(&db_name);
        secrets::set(&service, &secret_key, &value).map_err(|err| {
            CliError::failure(
                "secret_error",
                tf(
                    "cli.write.err_save_db_password",
                    &[("error", &err.to_string())],
                ),
            )
        })?;
        let data = json!({
            "project": found.name,
            "key": key,
            "kind": "database",
            "database": db_name,
            "dry_run": false,
        });
        let text = tf(
            "cli.write.db_password_set",
            &[("project", found.name.as_str()), ("key", key)],
        );
        return Ok(Response::new(data, text));
    }

    let entry = found.secrets.iter().find(|secret| secret.key == key);
    let description_value = match description {
        Some(value) => value.trim().to_string(),
        None => entry
            .map(|secret| secret.description.clone())
            .unwrap_or_default(),
    };
    if dry_run {
        let data = json!({
            "project": found.name,
            "key": key,
            "kind": "secret",
            "description": description_value,
            "dry_run": true,
        });
        let text = tf(
            "cli.write.dry_run_set_secret",
            &[("project", found.name.as_str()), ("key", key)],
        );
        return Ok(Response::new(data, text));
    }
    let value = read_stdin_value(t("cli.write.what_secret_value"))?;
    model::project_put_named(
        &found.name,
        "secrets",
        key,
        serde_yaml::Value::String(description_value.clone()),
    )
    .map_err(write_failure)?;
    let service = secrets::service(&found.name);
    secrets::set(&service, key, &value).map_err(|err| {
        CliError::failure(
            "secret_error",
            tf("cli.write.err_save_secret", &[("error", &err.to_string())]),
        )
    })?;
    let data = json!({
        "project": found.name,
        "key": key,
        "kind": "secret",
        "description": description_value,
        "dry_run": false,
    });
    let text = tf(
        "cli.write.secret_set",
        &[("project", found.name.as_str()), ("key", key)],
    );
    Ok(Response::new(data, text))
}

/// `secret remove <项目> <键> --yes` 或 `--connection <连接> --yes`：删除密钥、数据库密码或连接密码。
pub fn secret_remove(
    project: Option<&str>,
    key: Option<&str>,
    connection: Option<&str>,
    yes: bool,
    dry_run: bool,
) -> Result<Response, CliError> {
    confirm(t("cli.write.op_remove_secret"), yes, dry_run)?;
    if let Some(connection) = connection {
        let wanted = required_arg(connection, t("cli.write.what_connection_name"))?;
        let loaded = load()?;
        let found = find_connection(&loaded.connections, &wanted)?;
        let name = found.name.clone();
        let service = secrets::global_service();
        if !secrets::exists(&service, &name) {
            return Err(CliError::failure(
                "not_found",
                tf(
                    "cli.write.err_connection_password_not_found",
                    &[("connection", name.as_str())],
                ),
            ));
        }
        if dry_run {
            let data = json!({
                "scope": "connection",
                "connection": name,
                "kind": "connection",
                "dry_run": true,
            });
            let text = tf(
                "cli.write.dry_run_delete_connection_password",
                &[("connection", name.as_str())],
            );
            return Ok(Response::new(data, text));
        }
        secrets::delete(&service, &name);
        let data = json!({
            "scope": "connection",
            "connection": name,
            "kind": "connection",
            "dry_run": false,
        });
        let text = tf(
            "cli.write.connection_password_deleted",
            &[("connection", name.as_str())],
        );
        return Ok(Response::new(data, text));
    }
    let Some(project) = project else {
        return Err(CliError::usage(t(
            "cli.write.err_need_project_or_connection",
        )));
    };
    let project_key = required_arg(project, t("cli.write.what_project_name"))?;
    let key = key.unwrap_or_default().trim();
    if key.is_empty() {
        return Err(CliError::usage(t("cli.write.err_secret_key_empty")));
    }
    let loaded = load()?;
    let found = find_project(&loaded.projects, &project_key)?;
    let service = secrets::service(&found.name);

    if let Some(db_name) = key.strip_prefix("db:") {
        if db_name.is_empty() {
            return Err(CliError::usage(t("cli.write.err_db_key_format")));
        }
        if !found
            .databases
            .iter()
            .any(|database| database.name == db_name)
        {
            return Err(CliError::failure(
                "not_found",
                tf(
                    "cli.write.err_database_not_found",
                    &[("project", found.name.as_str()), ("database", db_name)],
                ),
            ));
        }
        let secret_key = secrets::db_key(db_name);
        if !secrets::exists(&service, &secret_key) {
            return Err(CliError::failure(
                "not_found",
                tf(
                    "cli.write.err_db_password_not_found",
                    &[("database", db_name)],
                ),
            ));
        }
        if dry_run {
            let data = json!({
                "project": found.name,
                "key": key,
                "kind": "database",
                "database": db_name,
                "dry_run": true,
            });
            let text = tf(
                "cli.write.dry_run_delete_db_password",
                &[("project", found.name.as_str()), ("key", key)],
            );
            return Ok(Response::new(data, text));
        }
        secrets::delete(&service, &secret_key);
        let data = json!({
            "project": found.name,
            "key": key,
            "kind": "database",
            "database": db_name,
            "dry_run": false,
        });
        let text = tf(
            "cli.write.db_password_deleted",
            &[("project", found.name.as_str()), ("key", key)],
        );
        return Ok(Response::new(data, text));
    }

    let entry_exists = found.secrets.iter().any(|secret| secret.key == key);
    let credential_exists = secrets::exists(&service, key);
    if !entry_exists && !credential_exists {
        return Err(CliError::failure(
            "not_found",
            tf(
                "cli.write.err_secret_not_found",
                &[("project", found.name.as_str()), ("key", key)],
            ),
        ));
    }
    if dry_run {
        let data = json!({
            "project": found.name,
            "key": key,
            "kind": "secret",
            "dry_run": true,
        });
        let text = tf(
            "cli.write.dry_run_delete_secret",
            &[("project", found.name.as_str()), ("key", key)],
        );
        return Ok(Response::new(data, text));
    }
    if credential_exists {
        secrets::delete(&service, key);
    }
    if entry_exists {
        model::project_remove_named(&found.name, "secrets", key).map_err(write_failure)?;
    }
    let data = json!({
        "project": found.name,
        "key": key,
        "kind": "secret",
        "dry_run": false,
    });
    let text = tf(
        "cli.write.secret_deleted",
        &[("project", found.name.as_str()), ("key", key)],
    );
    Ok(Response::new(data, text))
}

// ---------- 设置 ----------

fn setting_response(
    key: &str,
    value: Option<&str>,
    previous: Option<&str>,
    dry_run: bool,
) -> Response {
    let data = json!({
        "key": key,
        "value": value,
        "previous": previous,
        "dry_run": dry_run,
    });
    let shown = value.unwrap_or("default");
    let text = if dry_run {
        tf("cli.write.dry_run_setting", &[("key", key), ("value", shown)])
    } else {
        tf("cli.write.setting_set_done", &[("key", key), ("value", shown)])
    };
    Response::new(data, text)
}

/// `setting set <key> <value>`：修改 config.yaml 中可经 CLI 调整的设置项。
pub fn setting_set(key: &str, value: &str, dry_run: bool) -> Result<Response, CliError> {
    let key = key.trim().to_ascii_lowercase();
    let raw = value.trim();
    let reset = raw.is_empty() || raw.eq_ignore_ascii_case("default");
    let loaded = load()?;
    match key.as_str() {
        "language" => {
            let previous = loaded.config.language();
            if reset {
                if !dry_run {
                    model::save_language_setting(None).map_err(write_failure)?;
                    crate::infra::i18n::set_locale(crate::infra::i18n::DEFAULT_LOCALE);
                }
                Ok(setting_response(
                    "language",
                    None,
                    Some(&previous),
                    dry_run,
                ))
            } else {
                let available = crate::infra::i18n::available_locales();
                let Some(code) = resolve_language(raw, &available) else {
                    return Err(CliError::failure(
                        "invalid_language",
                        tf(
                            "cli.read.language_unknown",
                            &[("code", raw), ("available", &available.join(", "))],
                        ),
                    ));
                };
                if !dry_run {
                    model::save_language_setting(Some(code)).map_err(write_failure)?;
                    crate::infra::i18n::set_locale(code);
                }
                Ok(setting_response(
                    "language",
                    Some(code),
                    Some(&previous),
                    dry_run,
                ))
            }
        }
        "appearance" => {
            let previous = loaded.config.appearance();
            let target = if reset {
                None
            } else {
                let mode = raw.to_ascii_lowercase();
                if !matches!(mode.as_str(), "dark" | "light" | "system") {
                    return Err(CliError::failure(
                        "invalid_value",
                        tf("cli.write.err_appearance_invalid", &[("value", raw)]),
                    ));
                }
                Some(mode)
            };
            if !dry_run {
                model::save_appearance(target.as_deref()).map_err(write_failure)?;
            }
            Ok(setting_response(
                "appearance",
                target.as_deref(),
                Some(&previous),
                dry_run,
            ))
        }
        "theme" => {
            crate::theme::load().map_err(write_failure)?;
            let previous = loaded.config.theme_name();
            let target = if reset {
                None
            } else {
                let Some(palette) = crate::theme::lookup_theme(raw) else {
                    let available: Vec<&str> = crate::theme::palettes()
                        .iter()
                        .map(|palette| palette.name)
                        .collect();
                    return Err(CliError::failure(
                        "invalid_value",
                        tf(
                            "cli.write.err_theme_invalid",
                            &[("value", raw), ("available", &available.join(", "))],
                        ),
                    ));
                };
                let mode = if loaded.config.appearance().eq_ignore_ascii_case("light") {
                    "light"
                } else {
                    "dark"
                };
                if palette.mode != mode {
                    return Err(CliError::failure(
                        "invalid_value",
                        tf(
                            "cli.write.err_theme_mode_mismatch",
                            &[("theme", palette.name), ("mode", mode)],
                        ),
                    ));
                }
                Some(palette.name)
            };
            if !dry_run {
                model::save_theme(target).map_err(write_failure)?;
            }
            Ok(setting_response("theme", target, Some(&previous), dry_run))
        }
        "proxy" => {
            let previous = loaded.config.proxy.clone();
            let target = if reset {
                None
            } else {
                if !crate::infra::net::valid_proxy_setting(raw) {
                    return Err(CliError::failure(
                        "invalid_value",
                        tf("cli.write.err_proxy_invalid", &[("value", raw)]),
                    ));
                }
                Some(raw.to_string())
            };
            if !dry_run {
                model::save_proxy(target.as_deref()).map_err(write_failure)?;
            }
            Ok(setting_response(
                "proxy",
                target.as_deref(),
                previous.as_deref(),
                dry_run,
            ))
        }
        "editor" => {
            let previous = loaded.config.editor_name();
            let target = if reset {
                None
            } else if loaded.editors.is_empty() {
                return Err(CliError::failure(
                    "invalid_value",
                    t("cli.write.err_editor_none"),
                ));
            } else {
                let found = loaded
                    .editors
                    .iter()
                    .find(|editor| editor.name.eq_ignore_ascii_case(raw))
                    .ok_or_else(|| {
                        let available: Vec<&str> = loaded
                            .editors
                            .iter()
                            .map(|editor| editor.name.as_str())
                            .collect();
                        CliError::failure(
                            "invalid_value",
                            tf(
                                "cli.write.err_editor_invalid",
                                &[("value", raw), ("available", &available.join(", "))],
                            ),
                        )
                    })?;
                Some(found.name.clone())
            };
            if !dry_run {
                model::save_default_editor(target.as_deref()).map_err(write_failure)?;
            }
            Ok(setting_response(
                "editor",
                target.as_deref(),
                Some(&previous),
                dry_run,
            ))
        }
        "terminal" => {
            let previous = loaded.config.terminal_name();
            let target = if reset {
                None
            } else {
                let choices = model::terminal_choices();
                let found = choices
                    .iter()
                    .find(|choice| choice.eq_ignore_ascii_case(raw))
                    .copied()
                    .ok_or_else(|| {
                        CliError::failure(
                            "invalid_value",
                            tf(
                                "cli.write.err_terminal_invalid",
                                &[("value", raw), ("available", &choices.join(", "))],
                            ),
                        )
                    })?;
                Some(found)
            };
            if !dry_run {
                model::save_default_terminal(target).map_err(write_failure)?;
            }
            Ok(setting_response(
                "terminal",
                target,
                Some(&previous),
                dry_run,
            ))
        }
        _ => Err(CliError::usage(tf(
            "cli.write.err_setting_key_unknown",
            &[("key", key.as_str())],
        ))),
    }
}

// ---------- 分组 ----------

fn group_present(loaded: &super::context::Loaded, group: &str) -> bool {
    loaded
        .config
        .groups
        .iter()
        .any(|item| item.trim() == group)
        || loaded
            .projects
            .iter()
            .any(|project| project.group.trim() == group)
}

/// `group add <名称>`：在 config.yaml 登记一个分组。
pub fn group_add(name: &str) -> Result<Response, CliError> {
    let group = required_arg(name, t("cli.write.what_group_name"))?;
    if model::is_archive_group(&group) {
        return Err(CliError::failure(
            "invalid_group",
            tf("cli.write.err_archive_group", &[("group", group.as_str())]),
        ));
    }
    let loaded = load()?;
    if group_present(&loaded, &group) {
        return Err(CliError::failure(
            "already_exists",
            tf("cli.write.err_group_exists", &[("group", group.as_str())]),
        ));
    }
    let added = model::ensure_group(&group).map_err(write_failure)?;
    let data = json!({ "group": group, "added": added });
    let text = tf("cli.write.group_added", &[("group", group.as_str())]);
    Ok(Response::new(data, text))
}

/// `group rename <原名称> <新名称>`：同步迁移项目分组与侧栏状态。
pub fn group_rename(name: &str, new_name: &str, dry_run: bool) -> Result<Response, CliError> {
    let old = required_arg(name, t("cli.write.what_group_name"))?;
    let new = required_arg(new_name, t("cli.write.what_group_name"))?;
    for group in [old.as_str(), new.as_str()] {
        if model::is_archive_group(group) {
            return Err(CliError::failure(
                "invalid_group",
                tf("cli.write.err_archive_group", &[("group", group)]),
            ));
        }
    }
    let loaded = load()?;
    if !group_present(&loaded, &old) {
        return Err(CliError::failure(
            "not_found",
            tf("cli.write.err_group_not_found", &[("group", old.as_str())]),
        ));
    }
    let projects = loaded
        .projects
        .iter()
        .filter(|project| project.group.trim() == old)
        .count();
    let renamed = old != new;
    if renamed && group_present(&loaded, &new) {
        return Err(CliError::failure(
            "already_exists",
            tf("cli.write.err_group_exists", &[("group", new.as_str())]),
        ));
    }
    if renamed && !dry_run {
        model::rename_group_entries(&old, &new).map_err(write_failure)?;
        model::rename_group_config(&old, &new).map_err(write_failure)?;
        model::ensure_group(&new).map_err(write_failure)?;
    }
    let data = json!({
        "group": old,
        "new_name": new,
        "projects": projects,
        "renamed": renamed,
        "dry_run": dry_run,
    });
    let count = projects.to_string();
    let text = if dry_run {
        tf(
            "cli.write.dry_run_group_rename",
            &[
                ("group", old.as_str()),
                ("new_name", new.as_str()),
                ("count", count.as_str()),
            ],
        )
    } else {
        tf(
            "cli.write.group_renamed",
            &[
                ("group", old.as_str()),
                ("new_name", new.as_str()),
                ("count", count.as_str()),
            ],
        )
    };
    Ok(Response::new(data, text))
}

/// `group remove <名称> --yes`：解散分组，组内项目回到未分组。
pub fn group_remove(name: &str, yes: bool, dry_run: bool) -> Result<Response, CliError> {
    confirm(t("cli.write.op_remove_group"), yes, dry_run)?;
    let group = required_arg(name, t("cli.write.what_group_name"))?;
    if model::is_archive_group(&group) {
        return Err(CliError::failure(
            "invalid_group",
            tf("cli.write.err_archive_group", &[("group", group.as_str())]),
        ));
    }
    let loaded = load()?;
    if !group_present(&loaded, &group) {
        return Err(CliError::failure(
            "not_found",
            tf("cli.write.err_group_not_found", &[("group", group.as_str())]),
        ));
    }
    let projects = loaded
        .projects
        .iter()
        .filter(|project| project.group.trim() == group)
        .count();
    if !dry_run {
        model::dissolve_group_entries(&group).map_err(write_failure)?;
        model::remove_group_config(&group).map_err(write_failure)?;
    }
    let data = json!({
        "group": group,
        "projects": projects,
        "dry_run": dry_run,
    });
    let count = projects.to_string();
    let text = if dry_run {
        tf(
            "cli.write.dry_run_group_remove",
            &[("group", group.as_str()), ("count", count.as_str())],
        )
    } else {
        tf(
            "cli.write.group_removed",
            &[("group", group.as_str()), ("count", count.as_str())],
        )
    };
    Ok(Response::new(data, text))
}

// ---------- 项目资源 ----------

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ResourceKind {
    Connection,
    Database,
    Site,
    Tunnel,
    Open,
    Script,
}

impl ResourceKind {
    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::Connection => "connection",
            Self::Database => "database",
            Self::Site => "site",
            Self::Tunnel => "tunnel",
            Self::Open => "open",
            Self::Script => "script",
        }
    }
}

pub(super) fn parse_resource_kind(input: &str) -> Result<ResourceKind, CliError> {
    match input.trim().to_ascii_lowercase().as_str() {
        "connection" | "connections" => Ok(ResourceKind::Connection),
        "database" | "databases" => Ok(ResourceKind::Database),
        "site" | "sites" => Ok(ResourceKind::Site),
        "tunnel" | "tunnels" => Ok(ResourceKind::Tunnel),
        "open" | "opens" => Ok(ResourceKind::Open),
        "script" | "scripts" => Ok(ResourceKind::Script),
        _ => Err(CliError::usage(tf(
            "cli.write.err_resource_kind",
            &[("kind", input.trim())],
        ))),
    }
}

fn find_connection<'a>(
    connections: &'a [Connection],
    name: &str,
) -> Result<&'a Connection, CliError> {
    let key = name.trim();
    connections
        .iter()
        .find(|connection| connection.name == key)
        .or_else(|| {
            connections
                .iter()
                .find(|connection| connection.name.eq_ignore_ascii_case(key))
        })
        .ok_or_else(|| {
            CliError::failure(
                "not_found",
                tf(
                    "cli.write.err_connection_not_found",
                    &[("connection", key)],
                ),
            )
        })
}

fn require_project<'a>(
    projects: &'a [Project],
    project: Option<&str>,
) -> Result<&'a Project, CliError> {
    let Some(name) = project.map(str::trim).filter(|name| !name.is_empty()) else {
        return Err(CliError::usage(t("cli.write.err_need_project")));
    };
    find_project(projects, name)
}

fn resource_not_found(kind: ResourceKind, name: &str, project: &str) -> CliError {
    CliError::failure(
        "not_found",
        tf(
            "cli.write.err_resource_not_found",
            &[
                ("kind", kind.as_str()),
                ("name", name),
                ("project", project),
            ],
        ),
    )
}

fn pick_field(overrides: &Option<String>, old: &str) -> String {
    match overrides {
        Some(value) => value.trim().to_string(),
        None => old.to_string(),
    }
}

fn connection_value(host: &str, port: &str, user: &str, url: &str) -> serde_yaml::Value {
    let mut map = serde_yaml::Mapping::new();
    map.insert(
        serde_yaml::Value::String("host".into()),
        serde_yaml::Value::String(host.to_string()),
    );
    if !port.is_empty() {
        map.insert(
            serde_yaml::Value::String("port".into()),
            serde_yaml::Value::String(port.to_string()),
        );
    }
    if !user.is_empty() {
        map.insert(
            serde_yaml::Value::String("user".into()),
            serde_yaml::Value::String(user.to_string()),
        );
    }
    if !url.is_empty() {
        map.insert(
            serde_yaml::Value::String("url".into()),
            serde_yaml::Value::String(url.to_string()),
        );
    }
    serde_yaml::Value::Mapping(map)
}

fn database_value(
    kind: &str,
    host: &str,
    port: &str,
    database: &str,
    username: &str,
    note: &str,
) -> serde_yaml::Value {
    let mut map = serde_yaml::Mapping::new();
    for (field, value) in [
        ("kind", kind),
        ("host", host),
        ("port", port),
        ("database", database),
        ("username", username),
        ("note", note),
    ] {
        if !value.is_empty() {
            map.insert(
                serde_yaml::Value::String(field.into()),
                serde_yaml::Value::String(value.to_string()),
            );
        }
    }
    serde_yaml::Value::Mapping(map)
}

fn site_value(url: &str, description: &str) -> serde_yaml::Value {
    if description.is_empty() {
        serde_yaml::Value::String(url.to_string())
    } else {
        let mut map = serde_yaml::Mapping::new();
        map.insert(
            serde_yaml::Value::String("url".into()),
            serde_yaml::Value::String(url.to_string()),
        );
        map.insert(
            serde_yaml::Value::String("description".into()),
            serde_yaml::Value::String(description.to_string()),
        );
        serde_yaml::Value::Mapping(map)
    }
}

fn open_value(editor: &str, dir: &str) -> serde_yaml::Value {
    if editor.is_empty() {
        serde_yaml::Value::String(dir.to_string())
    } else {
        let mut map = serde_yaml::Mapping::new();
        map.insert(
            serde_yaml::Value::String("editor".into()),
            serde_yaml::Value::String(editor.to_string()),
        );
        map.insert(
            serde_yaml::Value::String("dir".into()),
            serde_yaml::Value::String(dir.to_string()),
        );
        serde_yaml::Value::Mapping(map)
    }
}

fn resource_done(
    operation: &str,
    kind: ResourceKind,
    name: &str,
    project: Option<&str>,
    dry_run: bool,
    extra: serde_json::Value,
) -> Response {
    let kind_text = kind.as_str();
    let mut data = json!({
        "kind": kind_text,
        "name": name,
        "project": project,
        "operation": operation,
        "dry_run": dry_run,
    });
    if let (Some(map), Some(extra_map)) = (data.as_object_mut(), extra.as_object()) {
        for (key, value) in extra_map {
            map.insert(key.clone(), value.clone());
        }
    }
    let key = match (operation, dry_run) {
        ("add", true) => "cli.write.dry_run_resource_add",
        ("add", false) => "cli.write.resource_added",
        ("edit", true) => "cli.write.dry_run_resource_edit",
        ("edit", false) => "cli.write.resource_edited",
        ("rename", true) => "cli.write.dry_run_resource_rename",
        ("rename", false) => "cli.write.resource_renamed",
        ("remove", true) => "cli.write.dry_run_resource_remove",
        _ => "cli.write.resource_removed",
    };
    let text = tf(key, &[("kind", kind_text), ("name", name)]);
    Response::new(data, text)
}

/// `resource add <类型> <名称>`：新增连接、数据库、站点、隧道、打开目标或 YAML 脚本。
pub fn resource_add(
    kind: &str,
    name: &str,
    project: Option<&str>,
    fields: &ResourceFields,
    dry_run: bool,
) -> Result<Response, CliError> {
    let kind = parse_resource_kind(kind)?;
    let name = required_arg(name, t("cli.write.what_resource_name"))?;
    let loaded = load()?;
    match kind {
        ResourceKind::Connection => {
            let host = fields.host.as_deref().unwrap_or("").trim().to_string();
            if host.is_empty() {
                return Err(CliError::usage(tf(
                    "cli.write.err_connection_field",
                    &[("field", "host")],
                )));
            }
            if loaded
                .connections
                .iter()
                .any(|connection| connection.name.eq_ignore_ascii_case(&name))
            {
                return Err(CliError::failure(
                    "already_exists",
                    tf(
                        "cli.write.err_connection_exists",
                        &[("connection", name.as_str())],
                    ),
                ));
            }
            let target_project = match project.map(str::trim).filter(|p| !p.is_empty()) {
                Some(project_name) => {
                    Some(require_project(&loaded.projects, Some(project_name))?.name.clone())
                }
                None => None,
            };
            if !dry_run {
                let value = connection_value(
                    &host,
                    fields.port.as_deref().unwrap_or("").trim(),
                    fields.user.as_deref().unwrap_or("").trim(),
                    fields.url.as_deref().unwrap_or("").trim(),
                );
                model::put_connection(&name, value).map_err(write_failure)?;
                if let Some(project_name) = target_project.as_deref() {
                    model::attach_connection_ref(project_name, &name).map_err(write_failure)?;
                }
            }
            Ok(resource_done(
                "add",
                kind,
                &name,
                target_project.as_deref(),
                dry_run,
                json!({}),
            ))
        }
        ResourceKind::Database => {
            let project_ref = require_project(&loaded.projects, project)?;
            let project_name = project_ref.name.clone();
            if project_ref.databases.iter().any(|db| db.name == name) {
                return Err(CliError::failure(
                    "already_exists",
                    tf(
                        "cli.write.err_resource_exists",
                        &[("kind", kind.as_str()), ("name", name.as_str())],
                    ),
                ));
            }
            let db_kind = fields.db_kind.as_deref().unwrap_or("").trim();
            let host = fields.host.as_deref().unwrap_or("").trim();
            if db_kind.is_empty() && host.is_empty() {
                return Err(CliError::usage(tf(
                    "cli.write.err_database_field",
                    &[("field", "db-kind")],
                )));
            }
            if !dry_run {
                let value = database_value(
                    db_kind,
                    host,
                    fields.port.as_deref().unwrap_or("").trim(),
                    fields.database.as_deref().unwrap_or("").trim(),
                    fields.user.as_deref().unwrap_or("").trim(),
                    fields.note.as_deref().unwrap_or("").trim(),
                );
                model::project_put_named(&project_name, "databases", &name, value)
                    .map_err(write_failure)?;
            }
            Ok(resource_done(
                "add",
                kind,
                &name,
                Some(&project_name),
                dry_run,
                json!({}),
            ))
        }
        ResourceKind::Site => {
            let project_ref = require_project(&loaded.projects, project)?;
            let project_name = project_ref.name.clone();
            if project_ref.sites.iter().any(|site| site.name == name) {
                return Err(CliError::failure(
                    "already_exists",
                    tf(
                        "cli.write.err_resource_exists",
                        &[("kind", kind.as_str()), ("name", name.as_str())],
                    ),
                ));
            }
            let url = fields.url.as_deref().unwrap_or("").trim();
            if url.is_empty() {
                return Err(CliError::usage(t("cli.write.err_site_url_empty")));
            }
            let description = fields.description.as_deref().unwrap_or("").trim();
            if !dry_run {
                let value = site_value(url, description);
                model::project_put_named(&project_name, "sites", &name, value)
                    .map_err(write_failure)?;
            }
            Ok(resource_done(
                "add",
                kind,
                &name,
                Some(&project_name),
                dry_run,
                json!({}),
            ))
        }
        ResourceKind::Tunnel => {
            let project_ref = require_project(&loaded.projects, project)?;
            let project_name = project_ref.name.clone();
            if project_ref.tunnels.iter().any(|tunnel| tunnel.name == name) {
                return Err(CliError::failure(
                    "already_exists",
                    tf(
                        "cli.write.err_resource_exists",
                        &[("kind", kind.as_str()), ("name", name.as_str())],
                    ),
                ));
            }
            let config = fields.config.as_deref().unwrap_or("").trim();
            if config.is_empty() {
                return Err(CliError::usage(t("cli.write.err_tunnel_config_empty")));
            }
            if !dry_run {
                let value = serde_yaml::Value::String(config.to_string());
                model::project_put_named(&project_name, "tunnels", &name, value)
                    .map_err(write_failure)?;
            }
            Ok(resource_done(
                "add",
                kind,
                &name,
                Some(&project_name),
                dry_run,
                json!({}),
            ))
        }
        ResourceKind::Open => {
            let project_ref = require_project(&loaded.projects, project)?;
            let project_name = project_ref.name.clone();
            if project_ref.opens.iter().any(|open| open.name == name) {
                return Err(CliError::failure(
                    "already_exists",
                    tf(
                        "cli.write.err_resource_exists",
                        &[("kind", kind.as_str()), ("name", name.as_str())],
                    ),
                ));
            }
            let editor = fields.editor.as_deref().unwrap_or("").trim();
            let dir = fields.dir.as_deref().unwrap_or("").trim();
            if !dry_run {
                let value = open_value(editor, dir);
                model::project_put_named(&project_name, "opens", &name, value)
                    .map_err(write_failure)?;
            }
            Ok(resource_done(
                "add",
                kind,
                &name,
                Some(&project_name),
                dry_run,
                json!({}),
            ))
        }
        ResourceKind::Script => {
            let project_ref = require_project(&loaded.projects, project)?;
            let project_name = project_ref.name.clone();
            if project_ref.scripts.iter().any(|script| script.name == name) {
                return Err(CliError::failure(
                    "already_exists",
                    tf("cli.write.err_script_exists", &[("script", name.as_str())]),
                ));
            }
            let cmd = fields.cmd.as_deref().unwrap_or("").trim();
            if cmd.is_empty() {
                return Err(CliError::usage(t("cli.write.err_script_cmd_empty")));
            }
            let description = fields.description.as_deref().unwrap_or("").trim();
            if !dry_run {
                model::put_script_entry(&project_name, &name, cmd, description)
                    .map_err(write_failure)?;
            }
            Ok(resource_done(
                "add",
                kind,
                &name,
                Some(&project_name),
                dry_run,
                json!({}),
            ))
        }
    }
}

/// `resource edit <类型> <名称>`：只更新显式给出的字段，可配合 `--new-name` 改名。
pub fn resource_edit(
    kind: &str,
    name: &str,
    project: Option<&str>,
    new_name: Option<&str>,
    fields: &ResourceFields,
    dry_run: bool,
) -> Result<Response, CliError> {
    let kind = parse_resource_kind(kind)?;
    let name = required_arg(name, t("cli.write.what_resource_name"))?;
    let target_name = new_name
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| name.clone());
    let renamed = target_name != name;
    let operation = if renamed { "rename" } else { "edit" };
    let loaded = load()?;
    match kind {
        ResourceKind::Connection => {
            let old = find_connection(&loaded.connections, &name)?;
            if renamed
                && loaded
                    .connections
                    .iter()
                    .any(|connection| connection.name.eq_ignore_ascii_case(&target_name))
            {
                return Err(CliError::failure(
                    "already_exists",
                    tf(
                        "cli.write.err_connection_exists",
                        &[("connection", target_name.as_str())],
                    ),
                ));
            }
            let target_project = match project.map(str::trim).filter(|p| !p.is_empty()) {
                Some(project_name) => {
                    Some(require_project(&loaded.projects, Some(project_name))?.name.clone())
                }
                None => None,
            };
            let host = pick_field(&fields.host, &old.host);
            if host.is_empty() {
                return Err(CliError::usage(tf(
                    "cli.write.err_connection_field",
                    &[("field", "host")],
                )));
            }
            let port = pick_field(&fields.port, old.port.as_deref().unwrap_or(""));
            let user = pick_field(&fields.user, &old.user);
            let url = pick_field(&fields.url, &old.url);
            if !dry_run {
                let value = connection_value(&host, &port, &user, &url);
                model::put_connection(&target_name, value).map_err(write_failure)?;
                if renamed {
                    model::remove_connection(&name).map_err(write_failure)?;
                    model::rename_connection_refs(&name, &target_name).map_err(write_failure)?;
                    let service = secrets::global_service();
                    if let Some(password) = secrets::get(&service, &name) {
                        secrets::set(&service, &target_name, &password)
                            .map_err(write_failure)?;
                        secrets::delete(&service, &name);
                    }
                }
                if let Some(project_name) = target_project.as_deref() {
                    model::attach_connection_ref(project_name, &target_name)
                        .map_err(write_failure)?;
                }
            }
            Ok(resource_done(
                operation,
                kind,
                &target_name,
                target_project.as_deref(),
                dry_run,
                json!({ "old_name": name }),
            ))
        }
        ResourceKind::Database => {
            let project_ref = require_project(&loaded.projects, project)?;
            let project_name = project_ref.name.clone();
            let old = project_ref
                .databases
                .iter()
                .find(|db| db.name == name)
                .ok_or_else(|| resource_not_found(kind, &name, &project_name))?;
            if renamed && project_ref.databases.iter().any(|db| db.name == target_name) {
                return Err(CliError::failure(
                    "already_exists",
                    tf(
                        "cli.write.err_resource_exists",
                        &[("kind", kind.as_str()), ("name", target_name.as_str())],
                    ),
                ));
            }
            let db_kind = pick_field(&fields.db_kind, &old.kind);
            let host = pick_field(&fields.host, &old.host);
            if db_kind.is_empty() && host.is_empty() {
                return Err(CliError::usage(tf(
                    "cli.write.err_database_field",
                    &[("field", "db-kind")],
                )));
            }
            let port = pick_field(&fields.port, old.port.as_deref().unwrap_or(""));
            let database = pick_field(&fields.database, &old.database);
            let username = pick_field(&fields.user, &old.username);
            let note = pick_field(&fields.note, &old.note);
            if !dry_run {
                let value = database_value(&db_kind, &host, &port, &database, &username, &note);
                model::project_put_named(&project_name, "databases", &target_name, value)
                    .map_err(write_failure)?;
                if renamed {
                    model::project_remove_named(&project_name, "databases", &name)
                        .map_err(write_failure)?;
                    let service = secrets::service(&project_name);
                    let old_key = secrets::db_key(&name);
                    let new_key = secrets::db_key(&target_name);
                    if let Some(password) = secrets::get(&service, &old_key) {
                        secrets::set(&service, &new_key, &password)
                            .map_err(write_failure)?;
                        secrets::delete(&service, &old_key);
                    }
                }
            }
            Ok(resource_done(
                operation,
                kind,
                &target_name,
                Some(&project_name),
                dry_run,
                json!({ "old_name": name }),
            ))
        }
        ResourceKind::Site => {
            let project_ref = require_project(&loaded.projects, project)?;
            let project_name = project_ref.name.clone();
            let old = project_ref
                .sites
                .iter()
                .find(|site| site.name == name)
                .ok_or_else(|| resource_not_found(kind, &name, &project_name))?;
            if renamed && project_ref.sites.iter().any(|site| site.name == target_name) {
                return Err(CliError::failure(
                    "already_exists",
                    tf(
                        "cli.write.err_resource_exists",
                        &[("kind", kind.as_str()), ("name", target_name.as_str())],
                    ),
                ));
            }
            let url = pick_field(&fields.url, &old.url);
            if url.is_empty() {
                return Err(CliError::usage(t("cli.write.err_site_url_empty")));
            }
            let description = pick_field(&fields.description, &old.description);
            if !dry_run {
                let value = site_value(&url, &description);
                model::project_put_named(&project_name, "sites", &target_name, value)
                    .map_err(write_failure)?;
                if renamed {
                    model::project_remove_named(&project_name, "sites", &name)
                        .map_err(write_failure)?;
                }
            }
            Ok(resource_done(
                operation,
                kind,
                &target_name,
                Some(&project_name),
                dry_run,
                json!({ "old_name": name }),
            ))
        }
        ResourceKind::Tunnel => {
            let project_ref = require_project(&loaded.projects, project)?;
            let project_name = project_ref.name.clone();
            let old = project_ref
                .tunnels
                .iter()
                .find(|tunnel| tunnel.name == name)
                .ok_or_else(|| resource_not_found(kind, &name, &project_name))?;
            if renamed && project_ref.tunnels.iter().any(|t| t.name == target_name) {
                return Err(CliError::failure(
                    "already_exists",
                    tf(
                        "cli.write.err_resource_exists",
                        &[("kind", kind.as_str()), ("name", target_name.as_str())],
                    ),
                ));
            }
            let config = pick_field(&fields.config, &old.config);
            if config.is_empty() {
                return Err(CliError::usage(t("cli.write.err_tunnel_config_empty")));
            }
            if !dry_run {
                let value = serde_yaml::Value::String(config);
                model::project_put_named(&project_name, "tunnels", &target_name, value)
                    .map_err(write_failure)?;
                if renamed {
                    model::project_remove_named(&project_name, "tunnels", &name)
                        .map_err(write_failure)?;
                }
            }
            Ok(resource_done(
                operation,
                kind,
                &target_name,
                Some(&project_name),
                dry_run,
                json!({ "old_name": name }),
            ))
        }
        ResourceKind::Open => {
            let project_ref = require_project(&loaded.projects, project)?;
            let project_name = project_ref.name.clone();
            let old = project_ref
                .opens
                .iter()
                .find(|open| open.name == name)
                .ok_or_else(|| resource_not_found(kind, &name, &project_name))?;
            if renamed && project_ref.opens.iter().any(|open| open.name == target_name) {
                return Err(CliError::failure(
                    "already_exists",
                    tf(
                        "cli.write.err_resource_exists",
                        &[("kind", kind.as_str()), ("name", target_name.as_str())],
                    ),
                ));
            }
            let editor = pick_field(&fields.editor, &old.editor);
            let dir = pick_field(&fields.dir, &old.dir);
            if !dry_run {
                let value = open_value(&editor, &dir);
                model::project_put_named(&project_name, "opens", &target_name, value)
                    .map_err(write_failure)?;
                if renamed {
                    model::project_remove_named(&project_name, "opens", &name)
                        .map_err(write_failure)?;
                    if project_ref.default_open == name {
                        model::set_default_open(&project_name, &target_name)
                            .map_err(write_failure)?;
                    }
                }
            }
            Ok(resource_done(
                operation,
                kind,
                &target_name,
                Some(&project_name),
                dry_run,
                json!({ "old_name": name }),
            ))
        }
        ResourceKind::Script => {
            let project_ref = require_project(&loaded.projects, project)?;
            let project_name = project_ref.name.clone();
            let old = project_ref
                .scripts
                .iter()
                .find(|script| script.name == name)
                .ok_or_else(|| resource_not_found(kind, &name, &project_name))?;
            let yaml_names = model::yaml_script_names(&project_name).map_err(write_failure)?;
            if !yaml_names.iter().any(|script| script == &name) {
                return Err(CliError::failure(
                    "invalid_value",
                    tf("cli.write.err_script_not_yaml", &[("script", name.as_str())]),
                ));
            }
            if renamed && project_ref.scripts.iter().any(|s| s.name == target_name) {
                return Err(CliError::failure(
                    "already_exists",
                    tf(
                        "cli.write.err_script_exists",
                        &[("script", target_name.as_str())],
                    ),
                ));
            }
            let cmd = pick_field(&fields.cmd, &old.cmd);
            if cmd.is_empty() {
                return Err(CliError::usage(t("cli.write.err_script_cmd_empty")));
            }
            let description = pick_field(&fields.description, &old.description);
            if !dry_run {
                if renamed {
                    model::rename_script_entry(&project_name, &name, &target_name)
                        .map_err(write_failure)?;
                }
                model::put_script_entry(&project_name, &target_name, &cmd, &description)
                    .map_err(write_failure)?;
                if fields.description.is_some() {
                    model::set_script_note(&project_name, &target_name, &description)
                        .map_err(write_failure)?;
                }
            }
            Ok(resource_done(
                operation,
                kind,
                &target_name,
                Some(&project_name),
                dry_run,
                json!({ "old_name": name }),
            ))
        }
    }
}

/// `resource remove <类型> <名称> --yes`：删除资源，关联的密码凭据一并清理。
pub fn resource_remove(
    kind: &str,
    name: &str,
    project: Option<&str>,
    yes: bool,
    dry_run: bool,
) -> Result<Response, CliError> {
    let kind = parse_resource_kind(kind)?;
    let name = required_arg(name, t("cli.write.what_resource_name"))?;
    confirm(t("cli.write.op_remove_resource"), yes, dry_run)?;
    let loaded = load()?;
    match kind {
        ResourceKind::Connection => {
            let found = find_connection(&loaded.connections, &name)?;
            let name = found.name.clone();
            if !dry_run {
                model::detach_connection_refs(&name).map_err(write_failure)?;
                model::remove_connection(&name).map_err(write_failure)?;
                let service = secrets::global_service();
                secrets::delete(&service, &name);
            }
            Ok(resource_done(
                "remove",
                kind,
                &name,
                None,
                dry_run,
                json!({}),
            ))
        }
        ResourceKind::Database => {
            let project_ref = require_project(&loaded.projects, project)?;
            let project_name = project_ref.name.clone();
            if !project_ref.databases.iter().any(|db| db.name == name) {
                return Err(resource_not_found(kind, &name, &project_name));
            }
            if !dry_run {
                model::project_remove_named(&project_name, "databases", &name)
                    .map_err(write_failure)?;
                let service = secrets::service(&project_name);
                secrets::delete(&service, &secrets::db_key(&name));
            }
            Ok(resource_done(
                "remove",
                kind,
                &name,
                Some(&project_name),
                dry_run,
                json!({}),
            ))
        }
        ResourceKind::Site => {
            let project_ref = require_project(&loaded.projects, project)?;
            let project_name = project_ref.name.clone();
            if !project_ref.sites.iter().any(|site| site.name == name) {
                return Err(resource_not_found(kind, &name, &project_name));
            }
            if !dry_run {
                model::project_remove_named(&project_name, "sites", &name)
                    .map_err(write_failure)?;
            }
            Ok(resource_done(
                "remove",
                kind,
                &name,
                Some(&project_name),
                dry_run,
                json!({}),
            ))
        }
        ResourceKind::Tunnel => {
            let project_ref = require_project(&loaded.projects, project)?;
            let project_name = project_ref.name.clone();
            if !project_ref.tunnels.iter().any(|tunnel| tunnel.name == name) {
                return Err(resource_not_found(kind, &name, &project_name));
            }
            if !dry_run {
                model::project_remove_named(&project_name, "tunnels", &name)
                    .map_err(write_failure)?;
            }
            Ok(resource_done(
                "remove",
                kind,
                &name,
                Some(&project_name),
                dry_run,
                json!({}),
            ))
        }
        ResourceKind::Open => {
            let project_ref = require_project(&loaded.projects, project)?;
            let project_name = project_ref.name.clone();
            if !project_ref.opens.iter().any(|open| open.name == name) {
                return Err(resource_not_found(kind, &name, &project_name));
            }
            if !dry_run {
                model::project_remove_named(&project_name, "opens", &name)
                    .map_err(write_failure)?;
                if project_ref.default_open == name {
                    model::set_default_open(&project_name, "").map_err(write_failure)?;
                }
            }
            Ok(resource_done(
                "remove",
                kind,
                &name,
                Some(&project_name),
                dry_run,
                json!({}),
            ))
        }
        ResourceKind::Script => {
            let project_ref = require_project(&loaded.projects, project)?;
            let project_name = project_ref.name.clone();
            if !project_ref.scripts.iter().any(|script| script.name == name) {
                return Err(resource_not_found(kind, &name, &project_name));
            }
            let yaml_names = model::yaml_script_names(&project_name).map_err(write_failure)?;
            if !yaml_names.iter().any(|script| script == &name) {
                return Err(CliError::failure(
                    "invalid_value",
                    tf("cli.write.err_script_not_yaml", &[("script", name.as_str())]),
                ));
            }
            if !dry_run {
                model::remove_script_entry(&project_name, &name).map_err(write_failure)?;
            }
            Ok(resource_done(
                "remove",
                kind,
                &name,
                Some(&project_name),
                dry_run,
                json!({}),
            ))
        }
    }
}
