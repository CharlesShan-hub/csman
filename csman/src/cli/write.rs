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

use super::context::{find_project, load};
use super::output::{CliError, Response};
use crate::infra::i18n::{t, tf};
use crate::model::{self, ProjectDraft};
use crate::infra::secrets;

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
    if prefix.next().is_none() { Some(first) } else { None }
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
        tf("cli.read.language_set_done", &[("code", code), ("name", &name)]),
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
        &[
            ("project", found.name.as_str()),
            ("title", title.as_str()),
        ],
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
            &[
                ("project", found.name.as_str()),
                ("title", title.as_str()),
            ],
        );
        return Ok(Response::new(data, text));
    }

    model::remove_note(&found.name, &title).map_err(write_failure)?;
    let data = json!({ "project": found.name, "title": title, "dry_run": false });
    let text = tf(
        "cli.write.note_removed",
        &[
            ("project", found.name.as_str()),
            ("title", title.as_str()),
        ],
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
        &[("project", resolved_name.as_str()), ("path", &resolved_path)],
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
                                    &[
                                        ("project", old.name.as_str()),
                                        ("script", trimmed),
                                    ],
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
                &[
                    ("old", old.name.as_str()),
                    ("new", resolved_name.as_str()),
                ],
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
            &[
                ("old", old.name.as_str()),
                ("new", resolved_name.as_str()),
            ],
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

/// `secret set <项目> <键> --value-stdin [--description]`：保存密钥或数据库密码。
pub fn secret_set(
    project: &str,
    key: &str,
    value_stdin: bool,
    description: Option<&str>,
    dry_run: bool,
) -> Result<Response, CliError> {
    if !value_stdin {
        return Err(CliError::usage(t("cli.write.err_require_value_stdin")));
    }
    let project_key = required_arg(project, t("cli.write.what_project_name"))?;
    let key = key.trim();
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
                tf("cli.write.err_save_db_password", &[("error", &err.to_string())]),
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
        None => entry.map(|secret| secret.description.clone()).unwrap_or_default(),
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

/// `secret remove <项目> <键> --yes`：删除密钥或数据库密码。
pub fn secret_remove(
    project: &str,
    key: &str,
    yes: bool,
    dry_run: bool,
) -> Result<Response, CliError> {
    confirm(t("cli.write.op_remove_secret"), yes, dry_run)?;
    let project_key = required_arg(project, t("cli.write.what_project_name"))?;
    let key = key.trim();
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
