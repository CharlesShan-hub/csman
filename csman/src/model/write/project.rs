//! projects.yaml 的写操作：项目条目、脚本、默认打开方式、连接引用与命名条目。

use super::*;

use crate::infra::i18n::{t, tf};

/// 新建 / 修改项目时提交的字段。
#[derive(Default)]
pub struct ProjectDraft {
    pub name: String,
    pub path: String,
    pub group: String,
    pub description: String,
    pub icon: String,
    pub color: String,
}

struct ResolvedDraft {
    name: String,
    path_text: String,
    dir: PathBuf,
}

fn resolve_project_draft(draft: &ProjectDraft) -> Result<ResolvedDraft, String> {
    let draft_path = draft.path.trim();
    if draft_path.is_empty() {
        return Err(t("model.write_project.dir_required").into());
    }
    let dir = expand_user_path(draft_path);
    if !dir.is_dir() {
        return Err(tf(
            "model.write_project.dir_missing",
            &[("path", &dir.display().to_string())],
        ));
    }
    let name = if draft.name.trim().is_empty() {
        dir.file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(t("model.entities.unnamed"))
            .to_string()
    } else {
        draft.name.trim().to_string()
    };
    let path_text = dir.display().to_string();
    Ok(ResolvedDraft {
        name,
        path_text,
        dir,
    })
}

fn validate_project_entries(
    entries: &[Value],
    original: Option<&str>,
    resolved: &ResolvedDraft,
) -> Result<Option<usize>, String> {
    let index = match original {
        Some(original) => Some(find_entry_index(entries, original).ok_or_else(|| {
            tf(
                "model.write.project_not_registered",
                &[("project", original)],
            )
        })?),
        None => None,
    };
    for (position, entry) in entries.iter().enumerate() {
        if Some(position) == index {
            continue;
        }
        if entry_name(entry).eq_ignore_ascii_case(&resolved.name) {
            return Err(tf(
                "model.write_project.name_exists",
                &[("name", &resolved.name)],
            ));
        }
        if let Some(existing) = entry.get("path").and_then(Value::as_str)
            && same_path(existing, &resolved.dir)
        {
            return Err(tf(
                "model.write_project.path_exists",
                &[("path", &resolved.dir.display().to_string())],
            ));
        }
    }
    Ok(index)
}

/// 只校验不落盘（供 CLI `--dry-run` 预览复用 `upsert_project` 的规则），
/// 返回 `(规范化项目名, 落盘路径)`。
pub fn validate_project(
    original: Option<&str>,
    draft: &ProjectDraft,
) -> Result<(String, String), String> {
    let resolved = resolve_project_draft(draft)?;
    let root = read_value(&projects_path());
    let entries: Vec<Value> = root
        .get("projects")
        .and_then(Value::as_sequence)
        .cloned()
        .unwrap_or_default();
    validate_project_entries(&entries, original, &resolved)?;
    Ok((resolved.name, resolved.path_text))
}

/// 新增项目，或按 `original` 找到旧条目后更新（支持改名）。
/// 返回 `(规范化项目名, 落盘路径)`。
pub fn upsert_project(
    original: Option<&str>,
    draft: &ProjectDraft,
) -> Result<(String, String), String> {
    let resolved = resolve_project_draft(draft)?;
    let _lock = lock_writes()?;
    let path = projects_path();
    let mut root = read_value(&path);
    {
        let map = mapping_mut(&mut root);
        let entries = map
            .entry(Value::String("projects".into()))
            .or_insert_with(|| Value::Sequence(Vec::new()));
        if !entries.is_sequence() {
            *entries = Value::Sequence(Vec::new());
        }
        let Value::Sequence(entries) = entries else {
            unreachable!();
        };

        let index = validate_project_entries(entries, original, &resolved)?;

        if let Some(index) = index {
            let Value::Mapping(entry) = &mut entries[index] else {
                return Err(t("model.write_project.entry_invalid").into());
            };
            set_entry_field(entry, "name", &resolved.name);
            set_entry_field(entry, "path", &resolved.path_text);
            set_entry_field(entry, "group", &draft.group);
            set_entry_field(entry, "description", &draft.description);
            set_entry_field(entry, "icon", &draft.icon);
            set_entry_field(entry, "color", &normalize_color(&draft.color));
        } else {
            let mut entry = serde_yaml::Mapping::new();
            set_entry_field(&mut entry, "name", &resolved.name);
            set_entry_field(&mut entry, "path", &resolved.path_text);
            set_entry_field(&mut entry, "group", &draft.group);
            set_entry_field(&mut entry, "description", &draft.description);
            set_entry_field(&mut entry, "icon", &draft.icon);
            set_entry_field(&mut entry, "color", &normalize_color(&draft.color));
            entries.push(Value::Mapping(entry));
        }
    }
    write_value(&path, &root)?;
    Ok((resolved.name, resolved.path_text))
}

// ---------- 分组写操作 ----------

/// 归档项目：group 写归档组，原分组记进 archived_from（原来是未分组则不记）。
pub fn archive_project_entry(project: &str) -> Result<(), String> {
    mutate_project(project, |entry| {
        let original = entry
            .get(Value::String("group".into()))
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        set_entry_field(entry, "group", ARCHIVE_GROUP);
        set_entry_field(entry, "archived_from", &original);
    })
}

/// 取消归档：group 回 archived_from 记录的原分组（不在 `existing_groups` 里则回未分组），
/// 并删除 archived_from 键。
pub fn unarchive_project_entry(project: &str, existing_groups: &[String]) -> Result<(), String> {
    mutate_project(project, |entry| {
        let restore = entry
            .get(Value::String("archived_from".into()))
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let valid = !restore.is_empty() && existing_groups.iter().any(|g| g == &restore);
        let target = if valid { restore.as_str() } else { "" };
        set_entry_field(entry, "group", target);
        entry.remove(Value::String("archived_from".into()));
    })
}

/// 重命名分组：所有条目的 group / archived_from 里的旧名改成新名（原位保序）。
pub fn rename_group_entries(old: &str, new: &str) -> Result<(), String> {
    mutate_all_projects(|entry| {
        for key in ["group", "archived_from"] {
            let field = Value::String(key.into());
            if entry.get(&field).and_then(Value::as_str) == Some(old) {
                set_entry_field(entry, key, new);
            }
        }
    })
}

/// 解散分组：所有成员的 group 键删除（回到未分组）。
pub fn dissolve_group_entries(group: &str) -> Result<(), String> {
    mutate_all_projects(|entry| {
        let field = Value::String("group".into());
        if entry.get(&field).and_then(Value::as_str) == Some(group) {
            entry.remove(&field);
        }
    })
}

/// 隐藏 / 取消隐藏脚本，同步写回 projects.yaml。
pub fn set_script_hidden(project: &str, script: &str, hidden: bool) -> Result<(), String> {
    mutate_project(project, |entry| {
        let key = Value::String("hidden_scripts".into());
        let mut items: Vec<Value> = entry
            .get(&key)
            .and_then(Value::as_sequence)
            .cloned()
            .unwrap_or_default();
        items.retain(|item| item.as_str() != Some(script));
        if hidden {
            items.push(Value::String(script.to_string()));
        }
        if items.is_empty() {
            entry.remove(&key);
        } else {
            entry.insert(key, Value::Sequence(items));
        }
    })
}

/// 设置脚本「运行前确认」。默认所有脚本都需要确认；no_confirm_scripts 是豁免名单，
/// 取消确认时把脚本记进名单，恢复确认时从名单移除。
pub fn set_script_confirm(project: &str, script: &str, confirm: bool) -> Result<(), String> {
    mutate_project(project, |entry| {
        let key = Value::String("no_confirm_scripts".into());
        let mut items: Vec<Value> = entry
            .get(&key)
            .and_then(Value::as_sequence)
            .cloned()
            .unwrap_or_default();
        items.retain(|item| item.as_str() != Some(script));
        if !confirm {
            items.push(Value::String(script.to_string()));
        }
        if items.is_empty() {
            entry.remove(&key);
        } else {
            entry.insert(key, Value::Sequence(items));
        }
    })
}

/// 设置脚本备注；传空字符串表示清除，同步写回 projects.yaml。
pub fn set_script_note(project: &str, script: &str, note: &str) -> Result<(), String> {
    mutate_project(project, |entry| {
        let key = Value::String("script_notes".into());
        let mut notes = entry
            .get(&key)
            .and_then(Value::as_mapping)
            .cloned()
            .unwrap_or_default();
        let note = note.trim();
        if note.is_empty() {
            notes.remove(Value::String(script.to_string()));
        } else {
            notes.insert(
                Value::String(script.to_string()),
                Value::String(note.into()),
            );
        }
        if notes.is_empty() {
            entry.remove(&key);
        } else {
            entry.insert(key, Value::Mapping(notes));
        }
    })
}

/// 设置脚本默认参数（覆盖式写入 `script_args`；空映射表示清除该脚本的参数）。
pub fn set_script_args(
    project: &str,
    script: &str,
    args: &BTreeMap<String, String>,
) -> Result<(), String> {
    mutate_project(project, |entry| {
        let key = Value::String("script_args".into());
        let mut all = entry
            .get(&key)
            .and_then(Value::as_mapping)
            .cloned()
            .unwrap_or_default();
        let mut inner = serde_yaml::Mapping::new();
        for (name, value) in args {
            let value = value.trim();
            if !value.is_empty() {
                inner.insert(
                    Value::String(name.clone()),
                    Value::String(value.to_string()),
                );
            }
        }
        let script_key = Value::String(script.to_string());
        if inner.is_empty() {
            all.remove(&script_key);
        } else {
            all.insert(script_key, Value::Mapping(inner));
        }
        if all.is_empty() {
            entry.remove(&key);
        } else {
            entry.insert(key, Value::Mapping(all));
        }
    })
}

/// 把 from 脚本的备注 / 默认参数 / 隐藏状态迁移到 to（移动语义：源端清除）。
/// 三个布尔位分别控制三类数据是否迁移。
pub fn migrate_script(
    project: &str,
    from: &str,
    to: &str,
    notes: bool,
    args: bool,
    hidden: bool,
) -> Result<(), String> {
    mutate_project(project, |entry| {
        let from_key = Value::String(from.to_string());
        let to_key = Value::String(to.to_string());

        if notes {
            let key = Value::String("script_notes".into());
            if let Some(mut mapping) = entry.get(&key).and_then(Value::as_mapping).cloned()
                && let Some(value) = mapping.remove(&from_key)
            {
                mapping.insert(to_key.clone(), value);
                if mapping.is_empty() {
                    entry.remove(&key);
                } else {
                    entry.insert(key, Value::Mapping(mapping));
                }
            }
        }

        if hidden {
            let key = Value::String("hidden_scripts".into());
            let items: Vec<Value> = entry
                .get(&key)
                .and_then(Value::as_sequence)
                .cloned()
                .unwrap_or_default();
            if items.iter().any(|v| v.as_str() == Some(from)) {
                let mut updated: Vec<Value> = items
                    .into_iter()
                    .filter(|v| v.as_str() != Some(from))
                    .collect();
                if !updated.iter().any(|v| v.as_str() == Some(to)) {
                    updated.push(to_key.clone());
                }
                if updated.is_empty() {
                    entry.remove(&key);
                } else {
                    entry.insert(key, Value::Sequence(updated));
                }
            }
        }

        if args {
            let key = Value::String("script_args".into());
            if let Some(mut mapping) = entry.get(&key).and_then(Value::as_mapping).cloned()
                && let Some(value) = mapping.remove(&from_key)
            {
                mapping.insert(to_key.clone(), value);
                if mapping.is_empty() {
                    entry.remove(&key);
                } else {
                    entry.insert(key, Value::Mapping(mapping));
                }
            }
        }
    })
}

/// 设置项目默认脚本（空字符串表示清除）。
pub fn set_default_script(project: &str, script: &str) -> Result<(), String> {
    mutate_project(project, |entry| {
        set_entry_field(entry, "default_script", script.trim());
    })
}

/// 设置项目默认打开方式（空字符串表示清除）。
pub fn set_default_open(project: &str, name: &str) -> Result<(), String> {
    mutate_project(project, |entry| {
        let key = Value::String("default_open".into());
        if name.trim().is_empty() {
            entry.remove(&key);
        } else {
            entry.insert(key, Value::String(name.to_string()));
        }
    })
}

/// 设置 justfile 变量的覆盖值（运行脚本时 `just --set` 注入；空值表示恢复 justfile 默认）。
pub fn set_just_var(project: &str, name: &str, value: &str) -> Result<(), String> {
    mutate_project(project, |entry| {
        let key = Value::String("just_values".into());
        let mut all = entry
            .get(&key)
            .and_then(Value::as_mapping)
            .cloned()
            .unwrap_or_default();
        let name_key = Value::String(name.to_string());
        let value = value.trim();
        if value.is_empty() {
            all.remove(&name_key);
        } else {
            all.insert(name_key, Value::String(value.to_string()));
        }
        if all.is_empty() {
            entry.remove(&key);
        } else {
            entry.insert(key, Value::Mapping(all));
        }
    })
}

/// 设置 justfile 变量的可选值列表（scope；空列表表示清除，恢复自由输入）。
pub fn set_just_var_scope(project: &str, name: &str, values: &[String]) -> Result<(), String> {
    mutate_project(project, |entry| {
        let key = Value::String("just_var_scopes".into());
        let mut all = entry
            .get(&key)
            .and_then(Value::as_mapping)
            .cloned()
            .unwrap_or_default();
        let name_key = Value::String(name.to_string());
        let items: Vec<Value> = values
            .iter()
            .map(|value| Value::String(value.clone()))
            .collect();
        if items.is_empty() {
            all.remove(&name_key);
        } else {
            all.insert(name_key, Value::Sequence(items));
        }
        if all.is_empty() {
            entry.remove(&key);
        } else {
            entry.insert(key, Value::Mapping(all));
        }
    })
}

/// 从 projects.yaml 移出项目（不删除任何文件）。
pub fn remove_project_entry(project: &str) -> Result<(), String> {
    let _lock = lock_writes()?;
    let path = projects_path();
    let mut root = read_value(&path);
    {
        let map = mapping_mut(&mut root);
        let entries = map
            .entry(Value::String("projects".into()))
            .or_insert_with(|| Value::Sequence(Vec::new()));
        let Value::Sequence(entries) = entries else {
            return Ok(());
        };
        let Some(index) = find_entry_index(entries, project) else {
            return Err(tf(
                "model.write.project_not_registered",
                &[("project", project)],
            ));
        };
        entries.remove(index);
    }
    write_value(&path, &root)
}

/// 给项目增加一条全局连接引用（已存在则跳过）。
pub fn attach_connection_ref(project: &str, name: &str) -> Result<(), String> {
    mutate_project(project, |entry| {
        let key = Value::String("connections".into());
        let mut items: Vec<Value> = entry
            .get(&key)
            .and_then(Value::as_sequence)
            .cloned()
            .unwrap_or_default();
        if !items.iter().any(|item| {
            item.as_str()
                .map(|s| s.eq_ignore_ascii_case(name))
                .unwrap_or(false)
        }) {
            items.push(Value::String(name.to_string()));
        }
        entry.insert(key, Value::Sequence(items));
    })
}

/// 取消项目对某个全局连接的引用。
pub fn detach_connection_ref(project: &str, name: &str) -> Result<(), String> {
    mutate_project(project, |entry| {
        let key = Value::String("connections".into());
        let mut items: Vec<Value> = entry
            .get(&key)
            .and_then(Value::as_sequence)
            .cloned()
            .unwrap_or_default();
        items.retain(|item| {
            item.as_str()
                .map(|text| !text.eq_ignore_ascii_case(name))
                .unwrap_or(true)
        });
        if items.is_empty() {
            entry.remove(&key);
        } else {
            entry.insert(key, Value::Sequence(items));
        }
    })
}

/// 项目内命名条目（sites / opens / databases / tunnels / secrets / notes）的字段名。
pub fn named_section(attr: &str) -> &'static str {
    match attr {
        "sites" => "sites",
        "opens" => "opens",
        "databases" => "databases",
        "tunnels" => "tunnels",
        "secrets" => "secrets",
        "notes" => "notes",
        _ => "sites",
    }
}

/// 给项目添加 / 覆盖一个命名条目。
pub fn project_put_named(
    project: &str,
    attr: &str,
    name: &str,
    value: Value,
) -> Result<(), String> {
    let attr = named_section(attr).to_string();
    mutate_project(project, |entry| {
        let key = Value::String(attr);
        let mut items = entry
            .get(&key)
            .and_then(Value::as_mapping)
            .cloned()
            .unwrap_or_default();
        items.insert(Value::String(name.to_string()), value);
        entry.insert(key, Value::Mapping(items));
    })
}

/// 从项目里移除一个命名条目。
pub fn project_remove_named(project: &str, attr: &str, name: &str) -> Result<(), String> {
    let attr = named_section(attr).to_string();
    mutate_project(project, |entry| {
        let key = Value::String(attr);
        let Some(items) = entry.get_mut(&key).and_then(Value::as_mapping_mut) else {
            return;
        };
        items.remove(Value::String(name.to_string()));
        if items.is_empty() {
            entry.remove(&key);
        }
    })
}

/// 新建或修改备忘录：标题不能为空且同项目不重名；改名时删旧条目再写新条目。
/// `original` 是正在编辑的旧标题（新建为 None）。
pub fn set_note(
    project: &str,
    original: Option<&str>,
    title: &str,
    content: &str,
) -> Result<(), String> {
    let title = title.trim();
    if title.is_empty() {
        return Err(t("model.write_project.note_title_required").into());
    }
    let _lock = lock_writes()?;
    let path = projects_path();
    let mut root = read_value(&path);
    {
        let map = mapping_mut(&mut root);
        let entries = map
            .entry(Value::String("projects".into()))
            .or_insert_with(|| Value::Sequence(Vec::new()));
        if !entries.is_sequence() {
            *entries = Value::Sequence(Vec::new());
        }
        let Value::Sequence(entries) = entries else {
            unreachable!();
        };
        let index = find_entry_index(entries, project).ok_or_else(|| {
            tf(
                "model.write.project_not_registered",
                &[("project", project)],
            )
        })?;
        let Value::Mapping(entry) = &mut entries[index] else {
            return Err(tf(
                "model.write.project_entry_invalid",
                &[("project", project)],
            ));
        };
        let key = Value::String("notes".into());
        let mut notes = entry
            .get(&key)
            .and_then(Value::as_mapping)
            .cloned()
            .unwrap_or_default();
        let title_key = Value::String(title.to_string());
        if original != Some(title) && notes.contains_key(&title_key) {
            return Err(tf("model.write_project.note_exists", &[("title", title)]));
        }
        if let Some(old) = original.filter(|old| *old != title) {
            notes.remove(Value::String(old.to_string()));
        }
        notes.insert(title_key, Value::String(content.to_string()));
        entry.insert(key, Value::Mapping(notes));
    }
    write_value(&path, &root)
}

/// 移除项目的某条备忘录。
pub fn remove_note(project: &str, title: &str) -> Result<(), String> {
    project_remove_named(project, "notes", title)
}

// ---------- YAML 脚本条目（`scripts:` 下显式声明的脚本） ----------

/// 新增或覆盖一个 YAML 脚本条目；`cmd` 必填，`description` 非空才写入。
pub fn put_script_entry(
    project: &str,
    name: &str,
    cmd: &str,
    description: &str,
) -> Result<(), String> {
    mutate_project(project, |entry| {
        let key = Value::String("scripts".into());
        let mut scripts = entry
            .get(&key)
            .and_then(Value::as_mapping)
            .cloned()
            .unwrap_or_default();
        let mut item = serde_yaml::Mapping::new();
        item.insert(Value::String("cmd".into()), Value::String(cmd.to_string()));
        let description = description.trim();
        if !description.is_empty() {
            item.insert(
                Value::String("description".into()),
                Value::String(description.to_string()),
            );
        }
        scripts.insert(Value::String(name.to_string()), Value::Mapping(item));
        entry.insert(key, Value::Mapping(scripts));
    })
}

/// 删除 YAML 脚本条目，并清理该脚本的备注 / 参数 / 隐藏 / 免确认标记与默认脚本引用。
pub fn remove_script_entry(project: &str, name: &str) -> Result<(), String> {
    mutate_project(project, |entry| {
        let key = Value::String("scripts".into());
        if let Some(mut scripts) = entry.get(&key).and_then(Value::as_mapping).cloned() {
            scripts.remove(Value::String(name.to_string()));
            if scripts.is_empty() {
                entry.remove(&key);
            } else {
                entry.insert(key, Value::Mapping(scripts));
            }
        }
        let name_key = Value::String(name.to_string());
        for field in ["script_notes", "script_args"] {
            let field_key = Value::String(field.into());
            if let Some(mut mapping) = entry
                .get(&field_key)
                .and_then(Value::as_mapping)
                .cloned()
            {
                mapping.remove(&name_key);
                if mapping.is_empty() {
                    entry.remove(&field_key);
                } else {
                    entry.insert(field_key, Value::Mapping(mapping));
                }
            }
        }
        for field in ["hidden_scripts", "no_confirm_scripts"] {
            let field_key = Value::String(field.into());
            if let Some(items) = entry.get(&field_key).and_then(Value::as_sequence).cloned() {
                let kept: Vec<Value> = items
                    .into_iter()
                    .filter(|item| item.as_str() != Some(name))
                    .collect();
                if kept.is_empty() {
                    entry.remove(&field_key);
                } else {
                    entry.insert(field_key, Value::Sequence(kept));
                }
            }
        }
        if entry.get("default_script").and_then(Value::as_str) == Some(name) {
            entry.remove(Value::String("default_script".into()));
        }
    })
}

/// 重命名 YAML 脚本条目，并同步迁移备注 / 参数 / 隐藏 / 免确认标记与默认脚本引用。
pub fn rename_script_entry(project: &str, old: &str, new: &str) -> Result<(), String> {
    mutate_project(project, |entry| {
        let key = Value::String("scripts".into());
        if let Some(mut scripts) = entry.get(&key).and_then(Value::as_mapping).cloned()
            && let Some(value) = scripts.remove(Value::String(old.to_string()))
        {
            scripts.insert(Value::String(new.to_string()), value);
            entry.insert(key, Value::Mapping(scripts));
        }
        for field in ["script_notes", "script_args"] {
            let field_key = Value::String(field.into());
            if let Some(mut mapping) = entry
                .get(&field_key)
                .and_then(Value::as_mapping)
                .cloned()
                && let Some(value) = mapping.remove(Value::String(old.to_string()))
            {
                mapping.insert(Value::String(new.to_string()), value);
                entry.insert(field_key, Value::Mapping(mapping));
            }
        }
        for field in ["hidden_scripts", "no_confirm_scripts"] {
            let field_key = Value::String(field.into());
            if let Some(items) = entry.get(&field_key).and_then(Value::as_sequence).cloned() {
                let updated: Vec<Value> = items
                    .into_iter()
                    .map(|item| {
                        if item.as_str() == Some(old) {
                            Value::String(new.to_string())
                        } else {
                            item
                        }
                    })
                    .collect();
                entry.insert(field_key, Value::Sequence(updated));
            }
        }
        if entry.get("default_script").and_then(Value::as_str) == Some(old) {
            set_entry_field(entry, "default_script", new);
        }
    })
}

/// 项目改名后把已保存的密钥 / 数据库密码迁移到新项目 service，返回迁移条数。
pub fn migrate_project_secrets(old: &Project, new_name: &str) -> usize {
    let old_service = crate::infra::secrets::service(&old.name);
    let new_service = crate::infra::secrets::service(new_name);
    if old_service == new_service {
        return 0;
    }
    let mut moved = 0;
    for secret in &old.secrets {
        if let Some(value) = crate::infra::secrets::get(&old_service, &secret.key)
            && crate::infra::secrets::set(&new_service, &secret.key, &value).is_ok()
        {
            let _ = crate::infra::secrets::delete(&old_service, &secret.key);
            moved += 1;
        }
    }
    for database in &old.databases {
        let key = crate::infra::secrets::db_key(&database.name);
        if let Some(value) = crate::infra::secrets::get(&old_service, &key)
            && crate::infra::secrets::set(&new_service, &key, &value).is_ok()
        {
            let _ = crate::infra::secrets::delete(&old_service, &key);
            moved += 1;
        }
    }
    moved
}

/// 项目改名后的联动：迁移已存凭据并同步 config.yaml 的隐藏标记，返回迁移条数。
/// 项目条目本身由调用方先经 `upsert_project` 改名。
pub fn after_project_rename(old: &Project, new_name: &str) -> Result<usize, String> {
    let moved = migrate_project_secrets(old, new_name);
    super::super::config::rename_hidden_project(&old.name, new_name)?;
    Ok(moved)
}

/// 读取项目在 projects.yaml `scripts:` 下显式声明的脚本名（排序）。
pub fn yaml_script_names(project: &str) -> Result<Vec<String>, String> {
    let entries = read_value(&projects_path())
        .get("projects")
        .and_then(Value::as_sequence)
        .cloned()
        .unwrap_or_default();
    let index = find_entry_index(&entries, project).ok_or_else(|| {
        tf(
            "model.write.project_not_registered",
            &[("project", project)],
        )
    })?;
    let mut names: Vec<String> = entries[index]
        .get("scripts")
        .and_then(Value::as_mapping)
        .map(|map| {
            map.keys()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    Ok(names)
}
