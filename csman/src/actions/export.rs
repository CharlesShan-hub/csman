use serde_yaml::{Mapping, Value};

use crate::model::{Connection, Database, OpenTarget, Project, Site, Tunnel};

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

/// 导出一行资源为可分享 YAML（不含备忘录；含该行密码 / 密钥值）。
/// 不再依赖 `CsmanApp`：调用方直接传入当前项目与全局连接列表。
pub fn export_row_yaml(
    project: Option<&Project>,
    connections: &[Connection],
    kind: &str,
    row: usize,
) -> Option<(String, String)> {
    match kind {
        "connection" => connections.get(row).map(|c| {
            let password = crate::infra::secrets::get(&crate::infra::secrets::global_service(), &c.name);
            (
                c.name.clone(),
                export_connection_yaml(c, password.as_deref()),
            )
        }),
        "database" => {
            let project = project?;
            project.databases.get(row).map(|d| {
                let service = crate::infra::secrets::service(&project.name);
                let password = crate::infra::secrets::get(&service, &crate::infra::secrets::db_key(&d.name));
                (
                    d.name.clone(),
                    export_database_yaml(project, d, password.as_deref()),
                )
            })
        }
        "site" => {
            let project = project?;
            project
                .sites
                .get(row)
                .map(|s| (s.name.clone(), export_site_yaml(s)))
        }
        "tunnel" => {
            let project = project?;
            project
                .tunnels
                .get(row)
                .map(|t| (t.name.clone(), export_tunnel_yaml(t)))
        }
        "secret" => {
            let project = project?;
            project.secrets.get(row).map(|s| {
                let service = crate::infra::secrets::service(&project.name);
                let value = crate::infra::secrets::get(&service, &s.key);
                (
                    s.key.clone(),
                    export_secret_yaml(project, &s.key, &s.description, value.as_deref()),
                )
            })
        }
        "open" => {
            let project = project?;
            project
                .opens
                .get(row)
                .map(|o| (o.name.clone(), export_open_yaml(o)))
        }
        _ => None,
    }
}

/// 导出类型归一化：`connection` / `database` / `site` / `tunnel` / `secret` / `open`。
pub fn canonical_kind(kind: &str) -> Option<&'static str> {
    match kind.trim() {
        "connection" | "ssh-connection" | "ssh" => Some("connection"),
        "database" | "db" => Some("database"),
        "secret" | "key" => Some("secret"),
        "site" | "link" => Some("site"),
        "tunnel" => Some("tunnel"),
        "open" => Some("open"),
        _ => None,
    }
}

fn find_named<'a, T>(
    items: &'a [T],
    name: &str,
    name_of: impl Fn(&T) -> &str,
) -> Option<&'a T> {
    items
        .iter()
        .find(|item| name_of(item) == name)
        .or_else(|| {
            items
                .iter()
                .find(|item| name_of(item).eq_ignore_ascii_case(name))
        })
}

/// 某类资源当前的可用名字（找不到时用于提示）。
pub fn names_for_kind(
    project: Option<&Project>,
    connections: &[Connection],
    kind: &str,
) -> Option<Vec<String>> {
    let names = match canonical_kind(kind)? {
        "connection" => connections.iter().map(|c| c.name.clone()).collect(),
        "database" => project?
            .databases
            .iter()
            .map(|d| d.name.clone())
            .collect(),
        "site" => project?.sites.iter().map(|s| s.name.clone()).collect(),
        "tunnel" => project?.tunnels.iter().map(|t| t.name.clone()).collect(),
        "secret" => project?.secrets.iter().map(|s| s.key.clone()).collect(),
        "open" => project?.opens.iter().map(|o| o.name.clone()).collect(),
        _ => return None,
    };
    Some(names)
}

/// 按名字导出单个资源；`with_password = false` 时不读取密钥库，YAML 不含密码。
/// 返回 `(规范类型, 资源名, YAML)`；找不到资源返回 `None`。
pub fn export_named_yaml(
    project: Option<&Project>,
    connections: &[Connection],
    kind: &str,
    name: &str,
    with_password: bool,
) -> Option<(&'static str, String, String)> {
    let kind = canonical_kind(kind)?;
    let name = name.trim();
    match kind {
        "connection" => {
            let connection = find_named(connections, name, |c| c.name.as_str())?;
            let password = if with_password {
                crate::infra::secrets::get(&crate::infra::secrets::global_service(), &connection.name)
            } else {
                None
            };
            Some((
                "connection",
                connection.name.clone(),
                export_connection_yaml(connection, password.as_deref()),
            ))
        }
        "database" => {
            let project = project?;
            let database = find_named(&project.databases, name, |d| d.name.as_str())?;
            let password = if with_password {
                let service = crate::infra::secrets::service(&project.name);
                crate::infra::secrets::get(&service, &crate::infra::secrets::db_key(&database.name))
            } else {
                None
            };
            Some((
                "database",
                database.name.clone(),
                export_database_yaml(project, database, password.as_deref()),
            ))
        }
        "site" => {
            let project = project?;
            let site = find_named(&project.sites, name, |s| s.name.as_str())?;
            Some(("site", site.name.clone(), export_site_yaml(site)))
        }
        "tunnel" => {
            let project = project?;
            let tunnel = find_named(&project.tunnels, name, |t| t.name.as_str())?;
            Some(("tunnel", tunnel.name.clone(), export_tunnel_yaml(tunnel)))
        }
        "secret" => {
            let project = project?;
            let secret = find_named(&project.secrets, name, |s| s.key.as_str())?;
            let value = if with_password {
                let service = crate::infra::secrets::service(&project.name);
                crate::infra::secrets::get(&service, &secret.key)
            } else {
                None
            };
            Some((
                "secret",
                secret.key.clone(),
                export_secret_yaml(project, &secret.key, &secret.description, value.as_deref()),
            ))
        }
        "open" => {
            let project = project?;
            let target = find_named(&project.opens, name, |o| o.name.as_str())?;
            Some(("open", target.name.clone(), export_open_yaml(target)))
        }
        _ => None,
    }
}
