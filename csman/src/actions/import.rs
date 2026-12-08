use super::*;

// ---------- 从 YAML 导入 ----------

fn import_alias(kind: &str) -> Option<&'static str> {
    match kind {
        "ssh-connection" | "connection" | "ssh" => Some("ssh-connection"),
        "database" | "db" => Some("database"),
        "secret" | "key" => Some("secret"),
        "site" | "link" => Some("site"),
        "tunnel" => Some("tunnel"),
        "open" => Some("open"),
        _ => None,
    }
}

fn str_field(map: &Mapping, key: &str) -> String {
    map.get(Value::String(key.to_string()))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

pub fn import_yaml(app: &mut CsmanApp, raw: &str, cx: &mut Context<CsmanApp>) -> Result<String, String> {
    let parsed: Value = serde_yaml::from_str(raw)
        .map_err(|err| format!("YAML 解析失败：{err}"))?;
    let Value::Mapping(map) = &parsed else {
        return Err("无法识别 YAML：顶层应为映射".into());
    };
    let kind = str_field(map, "type");
    let Some(kind) = import_alias(kind.trim()) else {
        return Err(
            "无法识别 type，应为 ssh-connection / database / secret / site / tunnel / open".into(),
        );
    };
    let name = str_field(map, "name").trim().to_string();
    let result = match kind {
        "ssh-connection" => {
            if name.is_empty() {
                Err("连接名不能为空".to_string())
            } else {
                let mut fields = Vec::new();
                insert_if(&mut fields, "host", &str_field(map, "host"));
                insert_if(&mut fields, "port", &str_field(map, "port"));
                insert_if(&mut fields, "user", &str_field(map, "user"));
                insert_if(&mut fields, "url", &str_field(map, "url"));
                let result = model::put_connection(&name, mapping(fields));
                if result.is_ok() {
                    let password = str_field(map, "password");
                    if !password.is_empty() {
                        let _ = crate::secrets::set(
                            &crate::secrets::global_service(),
                            &name,
                            &password,
                        );
                    }
                    if let Some(project) = app.current_project().map(|p| p.name.clone()) {
                        let _ = model::attach_connection_ref(&project, &name);
                    }
                }
                result
            }
        }
        _ => {
            let Some(project) = app.current_project().cloned() else {
                return Err("请先选择一个项目".into());
            };
            let key = match kind {
                "secret" => str_field(map, "key"),
                _ => name.clone(),
            };
            if key.trim().is_empty() {
                return Err("名称不能为空".into());
            }
            let value = match kind {
                "site" => {
                    let description = str_field(map, "description");
                    let url = str_field(map, "url");
                    if description.is_empty() {
                        text(&url)
                    } else {
                        mapping(vec![("url", text(&url)), ("description", text(&description))])
                    }
                }
                "tunnel" => text(&str_field(map, "config")),
                "database" => {
                    let mut fields = Vec::new();
                    insert_if(&mut fields, "kind", &str_field(map, "kind"));
                    insert_if(&mut fields, "host", &str_field(map, "host"));
                    insert_if(&mut fields, "port", &str_field(map, "port"));
                    insert_if(&mut fields, "database", &str_field(map, "database"));
                    insert_if(&mut fields, "username", &str_field(map, "username"));
                    insert_if(&mut fields, "note", &str_field(map, "note"));
                    mapping(fields)
                }
                "secret" => text(&str_field(map, "description")),
                "open" => {
                    let editor = str_field(map, "editor");
                    let dir = str_field(map, "dir");
                    if editor.is_empty() {
                        text(&dir)
                    } else {
                        mapping(vec![("editor", text(&editor)), ("dir", text(&dir))])
                    }
                }
                _ => text(""),
            };
            let attr = match kind {
                "site" => "sites",
                "tunnel" => "tunnels",
                "database" => "databases",
                "secret" => "secrets",
                _ => "opens",
            };
            let result = model::project_put_named(&project.name, attr, &key, value);
            if result.is_ok() {
                let service = crate::secrets::service(&project.name);
                match kind {
                    "database" => {
                        let password = str_field(map, "password");
                        if !password.is_empty() {
                            let _ = crate::secrets::set(
                                &service,
                                &crate::secrets::db_key(&key),
                                &password,
                            );
                        }
                    }
                    "secret" => {
                        let value = str_field(map, "value");
                        let value = if value.is_empty() {
                            str_field(map, "password")
                        } else {
                            value
                        };
                        if !value.is_empty() {
                            let _ = crate::secrets::set(&service, &key, &value);
                        }
                    }
                    _ => {}
                }
            }
            result
        }
    };
    app.close_menu();
    cx.notify();
    result?;
    app.reload_data();
    Ok(format!("已导入：{}", if name.is_empty() { kind } else { &name }))
}
