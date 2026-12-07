use super::*;

// ---------- 写回 projects.yaml / connections.yaml ----------

fn mutate_project<F>(project: &str, mutate: F) -> Result<(), String>
where
    F: FnOnce(&mut serde_yaml::Mapping),
{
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
            return Err(format!("未注册项目：{project}"));
        };
        let Value::Mapping(entry) = &mut entries[index] else {
            return Err(format!("项目条目格式不正确：{project}"));
        };
        mutate(entry);
    }
    write_value(&path, &root)
}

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

fn set_entry_field(map: &mut serde_yaml::Mapping, key: &str, value: &str) {
    let key = Value::String(key.to_string());
    if value.trim().is_empty() {
        map.remove(&key);
    } else {
        map.insert(key, Value::String(value.to_string()));
    }
}

/// 头像颜色统一存 #RRGGBB：无 # 的六位十六进制自动补 #，
/// 否则 Python 版（Tk / PIL）不认识这种格式会崩。颜色名等其它值原样保留。
fn normalize_color(value: &str) -> String {
    let raw = value.trim();
    match crate::theme::parse_hex(raw) {
        Some(hex) => format!("#{hex:06x}"),
        None => raw.to_string(),
    }
}

fn home_dir() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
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

/// 新增项目，或按 `original` 找到旧条目后更新（支持改名）。
pub fn upsert_project(original: Option<&str>, draft: &ProjectDraft) -> Result<(), String> {
    let draft_path = draft.path.trim();
    if draft_path.is_empty() {
        return Err("项目目录不能为空".into());
    }
    let dir = expand_user_path(draft_path);
    if !dir.is_dir() {
        return Err(format!("目录不存在：{}", dir.display()));
    }
    let path_text = dir.display().to_string();
    let name = if draft.name.trim().is_empty() {
        dir.file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("未命名")
            .to_string()
    } else {
        draft.name.trim().to_string()
    };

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

        let index = match original {
            Some(original) => Some(
                find_entry_index(entries, original)
                    .ok_or_else(|| format!("未注册项目：{original}"))?,
            ),
            None => None,
        };
        for (position, entry) in entries.iter().enumerate() {
            if Some(position) == index {
                continue;
            }
            if entry_name(entry).eq_ignore_ascii_case(&name) {
                return Err(format!("项目名已存在：{name}"));
            }
            if let Some(existing) = entry.get("path").and_then(Value::as_str) {
                if same_path(existing, &dir) {
                    return Err(format!("该路径已注册：{}", dir.display()));
                }
            }
        }

        if let Some(index) = index {
            let Value::Mapping(entry) = &mut entries[index] else {
                return Err("项目条目格式不正确".into());
            };
            set_entry_field(entry, "name", &name);
            set_entry_field(entry, "path", &path_text);
            set_entry_field(entry, "group", &draft.group);
            set_entry_field(entry, "description", &draft.description);
            set_entry_field(entry, "icon", &draft.icon);
            set_entry_field(entry, "color", &normalize_color(&draft.color));
        } else {
            let mut entry = serde_yaml::Mapping::new();
            set_entry_field(&mut entry, "name", &name);
            set_entry_field(&mut entry, "path", &path_text);
            set_entry_field(&mut entry, "group", &draft.group);
            set_entry_field(&mut entry, "description", &draft.description);
            set_entry_field(&mut entry, "icon", &draft.icon);
            set_entry_field(&mut entry, "color", &normalize_color(&draft.color));
            entries.push(Value::Mapping(entry));
        }
    }
    write_value(&path, &root)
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
            notes.insert(Value::String(script.to_string()), Value::String(note.into()));
        }
        if notes.is_empty() {
            entry.remove(&key);
        } else {
            entry.insert(key, Value::Mapping(notes));
        }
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

/// 从 projects.yaml 移出项目（不删除任何文件）。
pub fn remove_project_entry(project: &str) -> Result<(), String> {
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
            return Err(format!("未注册项目：{project}"));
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
        if !items
            .iter()
            .any(|item| item.as_str().map(|s| s.eq_ignore_ascii_case(name)).unwrap_or(false))
        {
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

/// 项目内命名条目（sites / opens / databases / tunnels / secrets）的字段名。
pub fn named_section(attr: &str) -> &'static str {
    match attr {
        "sites" => "sites",
        "opens" => "opens",
        "databases" => "databases",
        "tunnels" => "tunnels",
        "secrets" => "secrets",
        _ => "sites",
    }
}

/// 给项目添加 / 覆盖一个命名条目。
pub fn project_put_named(project: &str, attr: &str, name: &str, value: Value) -> Result<(), String> {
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

/// 给全局连接新增或更新一条。
pub fn put_connection(name: &str, value: Value) -> Result<(), String> {
    let path = connections_path();
    let mut root = read_value(&path);
    let map = mapping_mut(&mut root);
    let key = Value::String("connections".into());
    let mut items = map
        .get(&key)
        .and_then(Value::as_mapping)
        .cloned()
        .unwrap_or_default();
    items.insert(Value::String(name.to_string()), value);
    map.insert(key, Value::Mapping(items));
    write_value(&path, &root)
}

/// 从 editors.yaml 里移除一个编辑器（大小写不敏感）。
pub fn remove_editor(name: &str) -> Result<(), String> {
    let path = editors_path();
    let mut root = read_value(&path);
    let map = mapping_mut(&mut root);
    let Some(items) = map
        .get_mut(&Value::String("editors".into()))
        .and_then(Value::as_mapping_mut)
    else {
        return Ok(());
    };
    let target = name.to_lowercase();
    let found = items
        .keys()
        .filter_map(Value::as_str)
        .find(|key| key.to_lowercase() == target)
        .map(str::to_string);
    if let Some(key) = found {
        items.remove(Value::String(key));
    }
    write_value(&path, &root)
}

/// 新增或更新编辑器。
pub fn put_editor(name: &str, path: &str, args: &str) -> Result<(), String> {
    let file = editors_path();
    let mut root = read_value(&file);
    let map = mapping_mut(&mut root);
    let key = Value::String("editors".into());
    let mut items = map
        .get(&key)
        .and_then(Value::as_mapping)
        .cloned()
        .unwrap_or_default();
    let value = if args.trim().is_empty() {
        Value::String(path.to_string())
    } else {
        let mut fields = serde_yaml::Mapping::new();
        fields.insert(Value::String("path".into()), Value::String(path.to_string()));
        fields.insert(Value::String("args".into()), Value::String(args.to_string()));
        Value::Mapping(fields)
    };
    items.insert(Value::String(name.to_string()), value);
    map.insert(key, Value::Mapping(items));
    write_value(&file, &root)
}

/// 从全局连接里删除一个。
pub fn remove_connection(name: &str) -> Result<(), String> {
    let path = connections_path();
    let mut root = read_value(&path);
    let map = mapping_mut(&mut root);
    let Some(items) = map
        .get_mut(&Value::String("connections".into()))
        .and_then(Value::as_mapping_mut)
    else {
        return Ok(());
    };
    items.remove(Value::String(name.to_string()));
    write_value(&path, &root)
}

pub(super) fn write_value(path: &Path, value: &Value) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("创建 {} 失败：{e}", dir.display()))?;
    }
    let text = serde_yaml::to_string(value).map_err(|e| format!("序列化失败：{e}"))?;
    fs::write(path, text).map_err(|e| format!("写入 {} 失败：{e}", path.display()))
}
