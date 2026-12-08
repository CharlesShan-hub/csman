use super::*;

// ---------- YAML 导出 ----------

pub(crate) fn text(value: &str) -> Value {
    Value::String(value.to_string())
}

pub(crate) fn mapping(pairs: Vec<(&str, Value)>) -> Value {
    let mut map = Mapping::new();
    for (key, value) in pairs {
        map.insert(Value::String(key.to_string()), value);
    }
    Value::Mapping(map)
}

pub(crate) fn insert_if(map: &mut Vec<(&'static str, Value)>, key: &'static str, value: &str) {
    if !value.trim().is_empty() {
        map.push((key, text(value)));
    }
}

pub fn export_connection_yaml(connection: &Connection, password: Option<&str>) -> String {
    let mut fields = vec![
        ("type", text("ssh-connection")),
        ("name", text(&connection.name)),
        ("host", text(&connection.host)),
    ];
    if let Some(port) = connection.port.as_deref().filter(|p| !p.is_empty()) {
        fields.push(("port", text(port)));
    }
    insert_if(&mut fields, "user", &connection.user);
    insert_if(&mut fields, "url", &connection.url);
    if let Some(password) = password.filter(|p| !p.is_empty()) {
        fields.push(("password", text(password)));
    }
    yaml_text(mapping(fields))
}

pub fn export_database_yaml(
    project: &Project,
    database: &Database,
    password: Option<&str>,
) -> String {
    let mut fields = vec![
        ("type", text("database")),
        ("project", text(&project.name)),
        ("name", text(&database.name)),
    ];
    insert_if(&mut fields, "kind", &database.kind);
    insert_if(&mut fields, "host", &database.host);
    if let Some(port) = database.port.as_deref().filter(|p| !p.is_empty()) {
        fields.push(("port", text(port)));
    }
    insert_if(&mut fields, "database", &database.database);
    insert_if(&mut fields, "username", &database.username);
    insert_if(&mut fields, "note", &database.note);
    if let Some(password) = password.filter(|p| !p.is_empty()) {
        fields.push(("password", text(password)));
    }
    yaml_text(mapping(fields))
}

pub fn export_site_yaml(site: &Site) -> String {
    let mut fields = vec![
        ("type", text("site")),
        ("name", text(&site.name)),
        ("url", text(&site.url)),
    ];
    insert_if(&mut fields, "description", &site.description);
    yaml_text(mapping(fields))
}

pub fn export_tunnel_yaml(tunnel: &Tunnel) -> String {
    yaml_text(mapping(vec![
        ("type", text("tunnel")),
        ("name", text(&tunnel.name)),
        ("config", text(&tunnel.config)),
    ]))
}

pub fn export_secret_yaml(
    project: &Project,
    key: &str,
    description: &str,
    value: Option<&str>,
) -> String {
    let mut fields = vec![
        ("type", text("secret")),
        ("project", text(&project.name)),
        ("key", text(key)),
    ];
    insert_if(&mut fields, "description", description);
    if let Some(value) = value.filter(|v| !v.is_empty()) {
        fields.push(("value", text(value)));
    }
    yaml_text(mapping(fields))
}

pub fn export_open_yaml(target: &OpenTarget) -> String {
    let mut fields = vec![("type", text("open")), ("name", text(&target.name))];
    insert_if(&mut fields, "editor", &target.editor);
    insert_if(&mut fields, "dir", &target.dir);
    yaml_text(mapping(fields))
}

fn yaml_text(value: Value) -> String {
    serde_yaml::to_string(&value).unwrap_or_default()
}

pub fn export_row_yaml(app: &CsmanApp, kind: &str, row: usize) -> Option<(String, String)> {
    let project = app.current_project()?;
    match kind {
        "connection" => app.connections.get(row).map(|c| {
            let password = crate::secrets::get(&crate::secrets::global_service(), &c.name);
            (
                c.name.clone(),
                export_connection_yaml(c, password.as_deref()),
            )
        }),
        "database" => project.databases.get(row).map(|d| {
            let service = crate::secrets::service(&project.name);
            let password = crate::secrets::get(&service, &crate::secrets::db_key(&d.name));
            (
                d.name.clone(),
                export_database_yaml(project, d, password.as_deref()),
            )
        }),
        "site" => project
            .sites
            .get(row)
            .map(|s| (s.name.clone(), export_site_yaml(s))),
        "tunnel" => project
            .tunnels
            .get(row)
            .map(|t| (t.name.clone(), export_tunnel_yaml(t))),
        "secret" => project.secrets.get(row).map(|s| {
            let service = crate::secrets::service(&project.name);
            let value = crate::secrets::get(&service, &s.key);
            (
                s.key.clone(),
                export_secret_yaml(project, &s.key, &s.description, value.as_deref()),
            )
        }),
        "open" => project
            .opens
            .get(row)
            .map(|o| (o.name.clone(), export_open_yaml(o))),
        _ => None,
    }
}
