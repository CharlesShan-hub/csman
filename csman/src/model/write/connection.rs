//! connections.yaml 的写操作：全局连接的新增与删除。

use super::*;

/// 给全局连接新增或更新一条。
pub fn put_connection(name: &str, value: Value) -> Result<(), String> {
    let _lock = lock_writes()?;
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

/// 从全局连接里删除一个。
pub fn remove_connection(name: &str) -> Result<(), String> {
    let _lock = lock_writes()?;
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
