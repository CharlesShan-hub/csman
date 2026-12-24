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
use crate::model::{self, ProjectDraft};
use crate::secrets;

pub(super) fn write_failure(err: String) -> CliError {
    CliError::failure("write_error", err)
}

pub(super) fn read_stdin(what: &str) -> Result<String, CliError> {
    let mut text = String::new();
    std::io::stdin()
        .read_to_string(&mut text)
        .map_err(|err| CliError::failure("io_error", format!("读取标准输入（{what}）失败：{err}")))?;
    Ok(text)
}

pub(super) fn read_source(path: &str, what: &str) -> Result<String, CliError> {
    if path == "-" {
        return read_stdin(what);
    }
    fs::read_to_string(path)
        .map_err(|err| CliError::failure("io_error", format!("读取文件失败：{path}（{err}）")))
}

/// 破坏性操作的确认门槛：真实执行需要 `--yes`，dry-run 预览不需要。
fn confirm(operation: &str, yes: bool, dry_run: bool) -> Result<(), CliError> {
    if !dry_run && !yes {
        return Err(CliError::confirmation(format!(
            "{operation} 需要 --yes 确认（可先加 --dry-run 预览）"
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
            format!("标准输入中的{what}不能为空"),
        ));
    }
    Ok(value)
}

/// 必填文本参数：去掉首尾空白后不能为空。
pub(super) fn required_arg(value: &str, what: &str) -> Result<String, CliError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(CliError::usage(format!("{what}不能为空")));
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
    let project_key = required_arg(project, "项目名")?;
    let title = required_arg(title, "备忘标题")?;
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
                format!("读取文件失败：{file}（不是已存在的文件）"),
            ));
        }
        let action = if overwritten { "更新" } else { "新增" };
        let data = json!({
            "project": found.name,
            "title": title,
            "overwritten": overwritten,
            "dry_run": true,
        });
        let text = format!(
            "将{action}项目「{}」的备忘「{title}」（dry-run，未写入）",
            found.name
        );
        return Ok(Response::new(data, text));
    }

    let content = read_source(file, "备忘正文")?;
    model::set_note(&found.name, original.as_deref(), &title, &content).map_err(write_failure)?;
    let data = json!({
        "project": found.name,
        "title": title,
        "overwritten": overwritten,
        "bytes": content.len(),
        "dry_run": false,
    });
    let text = format!("已保存项目「{}」的备忘「{title}」", found.name);
    Ok(Response::new(data, text))
}

/// `note remove <项目> <标题> --yes`：删除指定备忘。
pub fn note_remove(
    project: &str,
    title: &str,
    yes: bool,
    dry_run: bool,
) -> Result<Response, CliError> {
    confirm("删除备忘", yes, dry_run)?;
    let project_key = required_arg(project, "项目名")?;
    let title = required_arg(title, "备忘标题")?;
    let loaded = load()?;
    let found = find_project(&loaded.projects, &project_key)?;
    let existing = found
        .notes
        .iter()
        .find(|note| note.title == title)
        .ok_or_else(|| {
            CliError::failure(
                "not_found",
                format!("项目「{}」没有备忘：{title}", found.name),
            )
        })?;
    let title = existing.title.clone();

    if dry_run {
        let data = json!({ "project": found.name, "title": title, "dry_run": true });
        let text = format!(
            "将移除项目「{}」的备忘「{title}」（dry-run，未写入）",
            found.name
        );
        return Ok(Response::new(data, text));
    }

    model::remove_note(&found.name, &title).map_err(write_failure)?;
    let data = json!({ "project": found.name, "title": title, "dry_run": false });
    let text = format!("已移除项目「{}」的备忘「{title}」", found.name);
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
        return Err(CliError::usage("项目名不能为空"));
    }
    let path = path.trim();
    if path.is_empty() {
        return Err(CliError::usage("项目路径不能为空"));
    }
    let group = group.map(str::trim).unwrap_or("");
    if !group.is_empty() && model::is_archive_group(group) {
        return Err(CliError::failure(
            "invalid_group",
            format!("「{group}」是保留归档分组名，不能用 --group 指定"),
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
        let mut text = format!("已添加项目「{resolved_name}」");
        if registered {
            text.push_str(&format!(" · 登记分组「{group}」"));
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
    let mut text = format!(
        "将添加项目「{resolved_name}」（路径：{resolved_path}；dry-run，未写入）"
    );
    if group_registered {
        text.push_str(&format!(" · 将登记分组「{group}」"));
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
        return Err(CliError::usage(
            "请至少指定一个修改项（--name / --path / --group / --description / --default-script）",
        ));
    }
    let project_key = required_arg(project, "项目名")?;
    let loaded = load()?;
    let old = find_project(&loaded.projects, &project_key)?;

    let new_name = match name {
        Some(value) => {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                return Err(CliError::usage("项目名不能为空"));
            }
            trimmed.to_string()
        }
        None => old.name.clone(),
    };
    let new_path = match path {
        Some(value) => {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                return Err(CliError::usage("项目路径不能为空"));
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
            format!("「{new_group}」是保留归档分组名，不能用 --group 指定"),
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
                                format!("项目「{}」没有可用脚本：{trimmed}", old.name),
                            )
                        } else {
                            CliError::failure(
                                "not_found",
                                format!(
                                    "项目「{}」没有脚本「{trimmed}」；可用脚本：{}",
                                    old.name,
                                    available.join(", ")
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
            format!(
                "将更新项目「{}」→「{resolved_name}」（dry-run，未写入）",
                old.name
            )
        } else {
            format!("将更新项目「{resolved_name}」（dry-run，未写入）")
        }
    } else if renamed {
        format!("已更新项目「{}」→「{resolved_name}」", old.name)
    } else {
        format!("已更新项目「{resolved_name}」")
    };
    if group_registered {
        if dry_run {
            text.push_str(&format!(" · 将登记分组「{new_group}」"));
        } else {
            text.push_str(&format!(" · 登记分组「{new_group}」"));
        }
    }
    if moved > 0 {
        text.push_str(&format!(" · 迁移 {moved} 条凭据"));
    }
    Ok(Response::new(data, text))
}

/// `project remove <项目> --yes`：只从 projects.yaml 移出项目。
pub fn project_remove(project: &str, yes: bool, dry_run: bool) -> Result<Response, CliError> {
    confirm("移除项目", yes, dry_run)?;
    let project_key = required_arg(project, "项目名")?;
    let loaded = load()?;
    let found = find_project(&loaded.projects, &project_key)?;
    if dry_run {
        let data = json!({ "project": found.name, "dry_run": true });
        let text = format!(
            "将移除项目「{}」（仅从 projects.yaml 移出，不删除目录与凭据；dry-run，未写入）",
            found.name
        );
        return Ok(Response::new(data, text));
    }
    model::remove_project_entry(&found.name).map_err(write_failure)?;
    let data = json!({ "project": found.name, "dry_run": false });
    let text = format!(
        "已移除项目「{}」（仅从 projects.yaml 移出，不删除目录与凭据）",
        found.name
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
        return Err(CliError::usage(
            "secret set 必须用 --value-stdin 从标准输入提供密钥值（不接受命令行明文）",
        ));
    }
    let project_key = required_arg(project, "项目名")?;
    let key = key.trim();
    if key.is_empty() {
        return Err(CliError::usage("密钥键不能为空"));
    }
    let loaded = load()?;
    let found = find_project(&loaded.projects, &project_key)?;

    if let Some(db_name) = key.strip_prefix("db:") {
        if db_name.is_empty() {
            return Err(CliError::usage("数据库密码键格式应为 db:<备忘名>"));
        }
        if description.is_some() {
            return Err(CliError::usage(format!(
                "db:{db_name} 对应数据库密码，不支持 --description"
            )));
        }
        let database = found
            .databases
            .iter()
            .find(|database| database.name == db_name)
            .ok_or_else(|| {
                CliError::failure(
                    "not_found",
                    format!("项目「{}」没有数据库：{db_name}", found.name),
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
            let text = format!(
                "将设置项目「{}」的数据库密码：{key}（dry-run，未写入）",
                found.name
            );
            return Ok(Response::new(data, text));
        }
        let value = read_stdin_value("密钥值")?;
        let service = secrets::service(&found.name);
        let secret_key = secrets::db_key(&db_name);
        secrets::set(&service, &secret_key, &value).map_err(|err| {
            CliError::failure("secret_error", format!("保存数据库密码失败：{err}"))
        })?;
        let data = json!({
            "project": found.name,
            "key": key,
            "kind": "database",
            "database": db_name,
            "dry_run": false,
        });
        let text = format!(
            "已设置项目「{}」的数据库密码：{key}",
            found.name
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
        let text = format!(
            "将设置项目「{}」的密钥：{key}（dry-run，未写入）",
            found.name
        );
        return Ok(Response::new(data, text));
    }
    let value = read_stdin_value("密钥值")?;
    model::project_put_named(
        &found.name,
        "secrets",
        key,
        serde_yaml::Value::String(description_value.clone()),
    )
    .map_err(write_failure)?;
    let service = secrets::service(&found.name);
    secrets::set(&service, key, &value)
        .map_err(|err| CliError::failure("secret_error", format!("保存密钥失败：{err}")))?;
    let data = json!({
        "project": found.name,
        "key": key,
        "kind": "secret",
        "description": description_value,
        "dry_run": false,
    });
    let text = format!("已设置项目「{}」的密钥：{key}", found.name);
    Ok(Response::new(data, text))
}

/// `secret remove <项目> <键> --yes`：删除密钥或数据库密码。
pub fn secret_remove(
    project: &str,
    key: &str,
    yes: bool,
    dry_run: bool,
) -> Result<Response, CliError> {
    confirm("删除密钥", yes, dry_run)?;
    let project_key = required_arg(project, "项目名")?;
    let key = key.trim();
    if key.is_empty() {
        return Err(CliError::usage("密钥键不能为空"));
    }
    let loaded = load()?;
    let found = find_project(&loaded.projects, &project_key)?;
    let service = secrets::service(&found.name);

    if let Some(db_name) = key.strip_prefix("db:") {
        if db_name.is_empty() {
            return Err(CliError::usage("数据库密码键格式应为 db:<备忘名>"));
        }
        if !found
            .databases
            .iter()
            .any(|database| database.name == db_name)
        {
            return Err(CliError::failure(
                "not_found",
                format!("项目「{}」没有数据库：{db_name}", found.name),
            ));
        }
        let secret_key = secrets::db_key(db_name);
        if !secrets::exists(&service, &secret_key) {
            return Err(CliError::failure(
                "not_found",
                format!("数据库「{db_name}」没有已保存的密码"),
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
            let text = format!(
                "将删除项目「{}」的数据库密码：{key}（dry-run，未写入）",
                found.name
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
        let text = format!(
            "已删除项目「{}」的数据库密码：{key}",
            found.name
        );
        return Ok(Response::new(data, text));
    }

    let entry_exists = found.secrets.iter().any(|secret| secret.key == key);
    let credential_exists = secrets::exists(&service, key);
    if !entry_exists && !credential_exists {
        return Err(CliError::failure(
            "not_found",
            format!("项目「{}」没有密钥：{key}", found.name),
        ));
    }
    if dry_run {
        let data = json!({
            "project": found.name,
            "key": key,
            "kind": "secret",
            "dry_run": true,
        });
        let text = format!(
            "将删除项目「{}」的密钥：{key}（dry-run，未写入）",
            found.name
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
    let text = format!("已删除项目「{}」的密钥：{key}", found.name);
    Ok(Response::new(data, text))
}
