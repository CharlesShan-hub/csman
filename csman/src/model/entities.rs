use super::*;

use crate::infra::i18n::t;

// ---------- 界面数据 ----------

#[derive(Clone)]
pub struct Script {
    pub name: String,
    pub cmd: String,
    pub description: String,
    pub hidden: bool,
    /// 运行前确认（默认开启）：no_confirm_scripts 豁免名单里的脚本直接运行，其余弹确认框。
    pub confirm: bool,
    /// justfile recipe 的参数定义；YAML 手写脚本为空（参数直接写进 cmd）。
    pub params: Vec<RecipeParam>,
}

#[derive(Clone, Default)]
pub struct Connection {
    pub name: String,
    pub host: String,
    pub port: Option<String>,
    pub user: String,
    pub url: String,
    pub has_password: bool,
}

impl Connection {
    pub fn address(&self) -> String {
        if self.host.is_empty() && !self.url.is_empty() {
            return self.url.clone();
        }
        let mut text = String::new();
        if !self.user.is_empty() {
            text.push_str(&self.user);
            text.push('@');
        }
        text.push_str(&self.host);
        if let Some(port) = self.port.as_deref().filter(|p| !p.is_empty()) {
            text.push(':');
            text.push_str(port);
        }
        text
    }
}

#[derive(Clone, Default)]
pub struct Editor {
    pub name: String,
    pub path: String,
    pub args: String,
}

#[derive(Clone, Default)]
pub struct Site {
    pub name: String,
    pub url: String,
    pub description: String,
}

impl Site {
    pub fn info(&self) -> String {
        if self.description.is_empty() {
            self.url.clone()
        } else {
            format!("{}  ·  {}", self.url, self.description)
        }
    }
}

#[derive(Clone, Default)]
pub struct Tunnel {
    pub name: String,
    pub config: String,
}

#[derive(Clone, Default)]
pub struct Database {
    pub name: String,
    pub kind: String,
    pub host: String,
    pub port: Option<String>,
    pub database: String,
    pub username: String,
    pub note: String,
    pub has_password: bool,
}

impl Database {
    pub fn address(&self) -> String {
        let mut text = self.host.clone();
        if let Some(port) = self.port.as_deref().filter(|p| !p.is_empty()) {
            text.push(':');
            text.push_str(port);
        }
        if !self.database.is_empty() {
            text.push('/');
            text.push_str(&self.database);
        }
        text
    }

    pub fn info(&self) -> String {
        let address = self.address();
        let parts: Vec<&str> = [
            self.kind.as_str(),
            address.as_str(),
            self.username.as_str(),
            self.note.as_str(),
        ]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect();
        parts.join("  ·  ")
    }
}

#[derive(Clone, Default)]
pub struct OpenTarget {
    pub name: String,
    pub editor: String,
    pub dir: String,
}

impl OpenTarget {
    pub fn info(&self) -> String {
        let mut text = if self.dir.is_empty() {
            t("model.entities.project_root").to_string()
        } else {
            self.dir.clone()
        };
        if !self.editor.is_empty() {
            text.push_str("  ·  ");
            text.push_str(&self.editor);
        }
        text
    }
}

#[derive(Clone, Default)]
pub struct SecretEntry {
    pub key: String,
    pub description: String,
    pub has_value: bool,
}

impl SecretEntry {
    pub fn info(&self) -> String {
        let status = if self.has_value {
            t("common.set")
        } else {
            t("common.unset")
        };
        if self.description.is_empty() {
            status.to_string()
        } else {
            format!("{}  ·  {}", self.description, status)
        }
    }
}

/// 项目备忘录：标题 + Markdown 正文（部署步骤、排障记录、配置片段等）。
#[derive(Clone, Default)]
pub struct Note {
    pub title: String,
    pub content: String,
}

impl Note {
    /// 列表里的首行摘要：取正文第一个非空行，超长截断。
    pub fn summary(&self) -> String {
        let line = self
            .content
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty())
            .unwrap_or("");
        let plain = line
            .trim_start_matches('#')
            .trim_start()
            .trim_start_matches(['-', '*', '>', '`'])
            .trim_start();
        let mut text: String = plain.chars().take(60).collect();
        if plain.chars().count() > 60 {
            text.push('…');
        }
        text
    }
}

#[derive(Clone, Default)]
pub struct Project {
    pub name: String,
    pub path: String,
    pub group: String,
    pub description: String,
    pub icon: String,
    pub color: String,
    pub default_script: Option<String>,
    pub scripts: Vec<Script>,
    pub connections: Vec<Connection>,
    pub opens: Vec<OpenTarget>,
    pub default_open: String,
    pub sites: Vec<Site>,
    pub tunnels: Vec<Tunnel>,
    pub databases: Vec<Database>,
    pub secrets: Vec<SecretEntry>,
    /// 项目备忘录（YAML 的 notes）：Markdown 正文，只随项目与备份走，不进分享导出。
    pub notes: Vec<Note>,
    /// 脚本默认参数（项目 YAML 的 script_args）：脚本名 → 参数名 → 值。
    pub script_args: BTreeMap<String, BTreeMap<String, String>>,
    /// justfile 顶部的声明式变量（`name := value`）：变量名 → 静态默认值；
    /// None 表示表达式 / 多行定义（动态求值，没有可显示的默认值）。
    pub just_vars: BTreeMap<String, Option<String>>,
    /// justfile 变量的可选值列表（scope），csman 侧管理，UI 用来做选择。
    pub just_var_scopes: BTreeMap<String, Vec<String>>,
    /// 用户改过的 justfile 变量值，运行脚本时用 `just --set` 注入（空缺 = 用 justfile 默认）。
    pub just_values: BTreeMap<String, String>,
    /// YAML 里残留、但当前 justfile 扫描不到的脚本名（recipe 改名 / 删除后留下的备注、参数、隐藏状态）。
    pub historical_scripts: Vec<String>,
    pub path_exists: bool,
}

impl Project {
    pub(crate) fn from_entry(entry: ProjectEntry, global: &BTreeMap<String, Connection>) -> Option<Self> {
        if entry.path.trim().is_empty() {
            return None;
        }
        let name = if entry.name.trim().is_empty() {
            Path::new(&entry.path)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(t("model.entities.unnamed"))
                .to_string()
        } else {
            entry.name.clone()
        };
        let cred_service = crate::infra::secrets::service(&name);
        let hidden: BTreeSet<String> = entry.hidden_scripts.iter().cloned().collect();
        let no_confirm: BTreeSet<String> = entry.no_confirm_scripts.iter().cloned().collect();
        let notes = entry.script_notes.clone();

        // 先放 justfile 里的 recipe，再追加 YAML 里显式声明的脚本。
        let mut scripts: Vec<Script> = justfile_recipes(Path::new(&entry.path))
            .into_iter()
            .map(|recipe| Script {
                cmd: format!("just {}", recipe.name),
                name: recipe.name,
                description: String::new(),
                hidden: false,
                confirm: true,
                params: recipe.params,
            })
            .collect();
        for (script_name, value) in entry.scripts {
            let (cmd, description) = match value {
                Value::String(cmd) => (cmd, String::new()),
                Value::Mapping(map) => (
                    map_get_str(&map, "cmd"),
                    map_get_str(&map, "description"),
                ),
                _ => (String::new(), String::new()),
            };
            scripts.push(Script {
                name: script_name,
                cmd,
                description,
                hidden: false,
                confirm: true,
                params: Vec::new(),
            });
        }
        for script in &mut scripts {
            if let Some(note) = notes.get(&script.name).filter(|s| !s.is_empty()) {
                script.description = note.clone();
            }
            if hidden.contains(&script.name) {
                script.hidden = true;
            }
            if no_confirm.contains(&script.name) {
                script.confirm = false;
            }
        }

        let connections = entry
            .connections
            .iter()
            .filter_map(|reference| {
                global
                    .get(&reference.to_lowercase())
                    .cloned()
            })
            .collect();

        let opens = entry
            .opens
            .into_iter()
            .map(|(open_name, value)| match value {
                Value::String(dir) => OpenTarget {
                    name: open_name,
                    editor: String::new(),
                    dir,
                },
                Value::Mapping(map) => OpenTarget {
                    name: open_name,
                    editor: map_get_str(&map, "editor"),
                    dir: map_get_str(&map, "dir"),
                },
                _ => OpenTarget {
                    name: open_name,
                    ..Default::default()
                },
            })
            .collect();

        let sites = entry
            .sites
            .into_iter()
            .map(|(site_name, value)| match value {
                Value::String(url) => Site {
                    name: site_name,
                    url,
                    description: String::new(),
                },
                Value::Mapping(map) => Site {
                    name: site_name,
                    url: map_get_str(&map, "url"),
                    description: map_get_str(&map, "description"),
                },
                _ => Site {
                    name: site_name,
                    ..Default::default()
                },
            })
            .collect();

        let tunnels = entry
            .tunnels
            .into_iter()
            .filter_map(|(tunnel_name, value)| {
                let config = match value {
                    Value::String(config) => config,
                    Value::Mapping(map) => map_get_str(&map, "config"),
                    _ => String::new(),
                };
                if config.trim().is_empty() {
                    None
                } else {
                    Some(Tunnel {
                        name: tunnel_name,
                        config,
                    })
                }
            })
            .collect();

        let databases = entry
            .databases
            .into_iter()
            .filter_map(|(db_name, value)| {
                let Value::Mapping(map) = value else {
                    return None;
                };
                let has_password = crate::infra::secrets::exists(
                    &cred_service,
                    &crate::infra::secrets::db_key(&db_name),
                );
                Some(Database {
                    name: db_name,
                    kind: map_get_str(&map, "kind"),
                    host: map_get_str(&map, "host"),
                    port: map_get_value(&map, "port").and_then(value_to_string),
                    database: map_get_str(&map, "database"),
                    username: map_get_str(&map, "username"),
                    note: map_get_str(&map, "note"),
                    has_password,
                })
            })
            .collect();

        let secrets = entry
            .secrets
            .into_iter()
            .map(|(key, value)| {
                let description = match value {
                    Value::String(text) => text,
                    Value::Mapping(map) => map_get_str(&map, "description"),
                    _ => String::new(),
                };
                let has_value = crate::infra::secrets::exists(&cred_service, &key);
                SecretEntry {
                    key,
                    description,
                    has_value,
                }
            })
            .collect();

        // 备忘录：`标题: 正文` 或 `标题: {content: 正文}`（后者为将来扩展字段留余地）
        let notes = entry
            .notes
            .into_iter()
            .map(|(title, value)| {
                let content = match value {
                    Value::String(text) => text,
                    Value::Mapping(map) => map_get_str(&map, "content"),
                    _ => String::new(),
                };
                Note { title, content }
            })
            .collect();

        // 当前扫描不到、但 YAML 里还留着数据的脚本名（供「迁移数据」弹窗选择来源）
        let valid: BTreeSet<&str> = scripts.iter().map(|s| s.name.as_str()).collect();
        let mut historical_scripts: Vec<String> = entry
            .script_args
            .keys()
            .chain(entry.script_notes.keys())
            .chain(entry.hidden_scripts.iter())
            .filter(|name| !valid.contains(name.as_str()))
            .cloned()
            .collect();
        historical_scripts.sort();
        historical_scripts.dedup();

        let just_vars = justfile_vars(Path::new(&entry.path));

        Some(Project {
            name,
            path_exists: Path::new(&entry.path).is_dir(),
            path: entry.path,
            group: entry.group,
            description: entry.description,
            icon: entry.icon,
            color: entry.color,
            default_script: entry.default_script,
            scripts,
            connections,
            opens,
            default_open: entry.default_open,
            sites,
            tunnels,
            databases,
            secrets,
            notes,
            script_args: entry.script_args,
            just_vars,
            just_var_scopes: entry.just_var_scopes,
            just_values: entry.just_values,
            historical_scripts,
        })
    }
}
