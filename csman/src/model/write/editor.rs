//! editors.yaml 的写操作：编辑器的新增与移除。

use super::*;

/// 新增或更新编辑器。
pub fn put_editor(name: &str, path: &str, args: &str) -> Result<(), String> {
    let _lock = lock_writes()?;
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
        fields.insert(
            Value::String("path".into()),
            Value::String(path.to_string()),
        );
        fields.insert(
            Value::String("args".into()),
            Value::String(args.to_string()),
        );
        Value::Mapping(fields)
    };
    items.insert(Value::String(name.to_string()), value);
    map.insert(key, Value::Mapping(items));
    write_value(&file, &root)
}

/// 从 editors.yaml 里移除一个编辑器（大小写不敏感）。
pub fn remove_editor(name: &str) -> Result<(), String> {
    let _lock = lock_writes()?;
    let path = editors_path();
    let mut root = read_value(&path);
    let map = mapping_mut(&mut root);
    let Some(items) = map
        .get_mut(Value::String("editors".into()))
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
