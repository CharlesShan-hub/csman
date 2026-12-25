//! YAML 写回的共享基础设施：条目定位、字段写入与文件落盘。
//!
//! 按目标文件拆分：
//! - `project`    projects.yaml（项目条目、脚本、默认打开、连接引用、命名条目）；
//! - `connection` connections.yaml（全局连接增删）；
//! - `editor`     editors.yaml（编辑器增删）。

use super::*;

use crate::infra::i18n::tf;

mod connection;
mod editor;
mod project;

pub use connection::*;
pub use editor::*;
pub use project::*;

/// 数据写入锁：持有 `config_dir/.lock` 的排他锁，直到 drop 时释放。
pub struct WriteLock {
    file: fs::File,
}

impl Drop for WriteLock {
    fn drop(&mut self) {
        let _ = self.file.unlock();
    }
}

/// 获取数据写入锁：所有 YAML 的读-改-写都在锁内完成，
/// 避免 GUI 与 CLI 并发写入时互相覆盖。
pub(crate) fn lock_writes() -> Result<WriteLock, String> {
    let dir = config_dir();
    fs::create_dir_all(&dir).map_err(|e| {
        tf(
            "model.write.create_dir_failed",
            &[
                ("path", &dir.display().to_string()),
                ("error", &e.to_string()),
            ],
        )
    })?;
    let path = dir.join(".lock");
    let file = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(&path)
        .map_err(|e| {
            tf(
                "model.write.open_lock_failed",
                &[
                    ("path", &path.display().to_string()),
                    ("error", &e.to_string()),
                ],
            )
        })?;
    file.lock().map_err(|e| {
        tf(
            "model.write.lock_failed",
            &[
                ("path", &path.display().to_string()),
                ("error", &e.to_string()),
            ],
        )
    })?;
    Ok(WriteLock { file })
}

fn mutate_project<F>(project: &str, mutate: F) -> Result<(), String>
where
    F: FnOnce(&mut serde_yaml::Mapping),
{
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
        let Some(index) = find_entry_index(entries, project) else {
            return Err(tf(
                "model.write.project_not_registered",
                &[("project", project)],
            ));
        };
        let Value::Mapping(entry) = &mut entries[index] else {
            return Err(tf(
                "model.write.project_entry_invalid",
                &[("project", project)],
            ));
        };
        mutate(entry);
    }
    write_value(&path, &root)
}

/// 批量修改所有项目条目（分组重命名 / 解散用）。
fn mutate_all_projects<F>(mutate: F) -> Result<(), String>
where
    F: Fn(&mut serde_yaml::Mapping),
{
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
        for entry in entries.iter_mut() {
            if let Value::Mapping(entry) = entry {
                mutate(entry);
            }
        }
    }
    write_value(&path, &root)
}

fn set_entry_field(map: &mut serde_yaml::Mapping, key: &str, value: &str) {
    let key = Value::String(key.to_string());
    if value.trim().is_empty() {
        map.remove(&key);
    } else {
        map.insert(key, Value::String(value.to_string()));
    }
}

/// 头像颜色统一存 #RRGGBB：无 # 的六位十六进制自动补 #，其它值原样保留。
fn normalize_color(value: &str) -> String {
    let raw = value.trim();
    match crate::theme::parse_hex(raw) {
        Some(hex) => format!("#{hex:06x}"),
        None => raw.to_string(),
    }
}

fn expand_user_path(raw: &str) -> PathBuf {
    let raw = raw.trim();
    if raw == "~" {
        return home_dir();
    }
    if let Some(rest) = raw.strip_prefix("~/").or_else(|| raw.strip_prefix("~\\")) {
        return home_dir().join(rest);
    }
    PathBuf::from(raw)
}

pub(super) fn entry_name(entry: &Value) -> String {
    entry
        .get("name")
        .and_then(Value::as_str)
        .map(str::to_string)
        .or_else(|| {
            entry
                .get("path")
                .and_then(Value::as_str)
                .and_then(|path| Path::new(path).file_name())
                .and_then(|name| name.to_str())
                .map(str::to_string)
        })
        .unwrap_or_default()
}

fn same_path(a: &str, b: &Path) -> bool {
    let a = Path::new(a);
    a.to_string_lossy()
        .trim_end_matches(['\\', '/'])
        .eq_ignore_ascii_case(
            b.to_string_lossy().trim_end_matches(['\\', '/']),
        )
}

pub(super) fn write_value(path: &Path, value: &Value) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| {
            tf(
                "model.write.create_dir_failed",
                &[
                    ("path", &dir.display().to_string()),
                    ("error", &e.to_string()),
                ],
            )
        })?;
    }
    let text = serde_yaml::to_string(value).map_err(|e| {
        tf(
            "model.write.serialize_failed",
            &[("error", &e.to_string())],
        )
    })?;
    fs::write(path, text).map_err(|e| {
        tf(
            "model.write.write_failed",
            &[
                ("path", &path.display().to_string()),
                ("error", &e.to_string()),
            ],
        )
    })
}
