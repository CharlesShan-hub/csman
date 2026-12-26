//! 全局连接与项目引用之间的联动写回。

use serde_yaml::Value;

use super::write::{entry_name, lock_writes, write_value};
use super::{connections_path, projects_path, read_value};

/// 全局连接名是否存在（大小写不敏感）。
pub fn connection_exists(name: &str) -> Result<bool, String> {
    let root = read_value(&connections_path());
    let Some(items) = root.get("connections").and_then(Value::as_mapping) else {
        return Ok(false);
    };
    Ok(items.keys().any(|key| {
        key.as_str()
            .map(|text| text.eq_ignore_ascii_case(name))
            .unwrap_or(false)
    }))
}

fn project_entries() -> Vec<Value> {
    read_value(&projects_path())
        .get("projects")
        .and_then(Value::as_sequence)
        .cloned()
        .unwrap_or_default()
}

/// 返回引用了某个全局连接的项目名（大小写不敏感）。
pub fn projects_referencing(name: &str) -> Vec<String> {
    project_entries()
        .iter()
        .filter(|entry| {
            entry
                .get("connections")
                .and_then(Value::as_sequence)
                .map(|refs| {
                    refs.iter().any(|item| {
                        item.as_str()
                            .map(|text| text.eq_ignore_ascii_case(name))
                            .unwrap_or(false)
                    })
                })
                .unwrap_or(false)
        })
        .map(entry_name)
        .collect()
}

/// 把所有项目对 old_name 的引用改成 new_name。
pub fn rename_connection_refs(old_name: &str, new_name: &str) -> Result<(), String> {
    let _lock = lock_writes()?;
    let path = projects_path();
    let mut root = read_value(&path);
    let mut changed = false;
    if let Some(entries) = root.get_mut("projects").and_then(Value::as_sequence_mut) {
        for entry in entries {
            let Some(refs) = entry
                .get_mut("connections")
                .and_then(Value::as_sequence_mut)
            else {
                continue;
            };
            for item in refs {
                if item
                    .as_str()
                    .map(|text| text.eq_ignore_ascii_case(old_name))
                    .unwrap_or(false)
                {
                    *item = Value::String(new_name.to_string());
                    changed = true;
                }
            }
        }
    }
    if changed {
        write_value(&path, &root)?;
    }
    Ok(())
}

/// 从所有项目里摘除对某个全局连接的引用。
pub fn detach_connection_refs(name: &str) -> Result<(), String> {
    let _lock = lock_writes()?;
    let path = projects_path();
    let mut root = read_value(&path);
    let mut changed = false;
    if let Some(entries) = root.get_mut("projects").and_then(Value::as_sequence_mut) {
        for entry in entries {
            let Some(refs) = entry
                .get_mut("connections")
                .and_then(Value::as_sequence_mut)
            else {
                continue;
            };
            let before = refs.len();
            refs.retain(|item| {
                !item
                    .as_str()
                    .map(|text| text.eq_ignore_ascii_case(name))
                    .unwrap_or(false)
            });
            if refs.len() != before {
                changed = true;
            }
        }
    }
    if changed {
        write_value(&path, &root)?;
    }
    Ok(())
}
