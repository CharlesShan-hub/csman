use super::*;

// ---------- 文件结构 ----------

#[derive(Default, Deserialize)]
struct ProjectsFile {
    #[serde(default)]
    projects: Vec<ProjectEntry>,
}

#[derive(Default, Deserialize)]
pub(crate) struct ProjectEntry {
    #[serde(default)]
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) path: String,
    #[serde(default)]
    pub(crate) group: String,
    #[serde(default)]
    pub(crate) description: String,
    #[serde(default)]
    pub(crate) icon: String,
    #[serde(default)]
    pub(crate) color: String,
    pub(crate) default_script: Option<String>,
    #[serde(default)]
    pub(crate) hidden_scripts: Vec<String>,
    /// 已取消运行确认的脚本名（豁免名单）：不在名单里的脚本运行前弹确认框。
    #[serde(default)]
    pub(crate) no_confirm_scripts: Vec<String>,
    #[serde(default)]
    pub(crate) script_notes: BTreeMap<String, String>,
    #[serde(default)]
    pub(crate) script_args: BTreeMap<String, BTreeMap<String, String>>,
    /// justfile 变量的可选值列表（scope），csman 侧管理，UI 用来做选择。
    #[serde(default)]
    pub(crate) just_var_scopes: BTreeMap<String, Vec<String>>,
    /// 用户改过的 justfile 变量值，运行脚本时用 `just --set` 注入。
    #[serde(default)]
    pub(crate) just_values: BTreeMap<String, String>,
    #[serde(default)]
    pub(crate) scripts: BTreeMap<String, Value>,
    #[serde(default)]
    pub(crate) connections: Vec<String>,
    #[serde(default)]
    pub(crate) opens: BTreeMap<String, Value>,
    #[serde(default)]
    pub(crate) default_open: String,
    #[serde(default)]
    pub(crate) sites: BTreeMap<String, Value>,
    #[serde(default)]
    pub(crate) tunnels: BTreeMap<String, Value>,
    #[serde(default)]
    pub(crate) databases: BTreeMap<String, Value>,
    #[serde(default)]
    pub(crate) secrets: BTreeMap<String, Value>,
    /// 项目备忘录（标题 → Markdown 正文或 {content: 正文}）。
    #[serde(default)]
    pub(crate) notes: BTreeMap<String, Value>,
}

#[derive(Default, Deserialize)]
struct ConnectionsFile {
    #[serde(default)]
    connections: BTreeMap<String, ConnectionValue>,
}

#[derive(Default, Deserialize)]
struct ConnectionValue {
    #[serde(default)]
    host: String,
    #[serde(default)]
    port: Option<Value>,
    #[serde(default)]
    user: String,
    #[serde(default)]
    url: String,
}

#[derive(Default, Deserialize)]
struct EditorsFile {
    #[serde(default)]
    editors: BTreeMap<String, EditorValue>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum EditorValue {
    Path(String),
    Full {
        #[serde(default)]
        path: String,
        #[serde(default)]
        args: String,
    },
}

// ---------- 读取 ----------

/// 当前用户主目录（`USERPROFILE` / `HOME`）；都未设置时返回 `None`。
pub fn home_dir_opt() -> Option<PathBuf> {
    env::var_os("USERPROFILE")
        .or_else(|| env::var_os("HOME"))
        .map(PathBuf::from)
}

/// 当前用户主目录；无法确定时退化为当前目录。
pub fn home_dir() -> PathBuf {
    home_dir_opt().unwrap_or_else(|| PathBuf::from("."))
}

pub fn config_dir() -> PathBuf {
    if let Some(home) = env::var_os("CSMAN_HOME") {
        return PathBuf::from(home);
    }
    // 安装标记里自定义的数据目录（exe 旁 install.json 的 data_dir）
    if let Some(dir) = crate::install::data_dir_override() {
        return dir;
    }
    home_dir().join(".csman")
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.yaml")
}

pub(crate) fn read_yaml<T: for<'de> Deserialize<'de> + Default>(
    path: &Path,
) -> Result<T, String> {
    if !path.exists() {
        return Ok(T::default());
    }
    let text = fs::read_to_string(path).map_err(|e| format!("读取 {} 失败：{e}", path.display()))?;
    if text.trim().is_empty() {
        return Ok(T::default());
    }
    serde_yaml::from_str(&text).map_err(|e| format!("解析 {} 失败：{e}", path.display()))
}

pub fn load_all() -> Result<(Vec<Project>, Vec<Connection>, Vec<Editor>, ConfigFile), String> {
    let dir = config_dir();
    let config: ConfigFile = read_yaml(&config_path())?;
    let global_file: ConnectionsFile = read_yaml(&dir.join("connections.yaml"))?;
    let editors_file: EditorsFile = read_yaml(&dir.join("editors.yaml"))?;
    let projects_file: ProjectsFile = read_yaml(&dir.join("projects.yaml"))?;

    let mut global = BTreeMap::new();
    for (name, value) in global_file.connections {
        let has_password =
            crate::secrets::exists(&crate::secrets::global_service(), &name);
        global.insert(
            name.to_lowercase(),
            Connection {
                name,
                host: value.host,
                port: value.port.and_then(|port| value_to_string(&port)),
                user: value.user,
                url: value.url,
                has_password,
            },
        );
    }
    let connections: Vec<Connection> = global.values().cloned().collect();

    let editors: Vec<Editor> = editors_file
        .editors
        .into_iter()
        .map(|(name, value)| match value {
            EditorValue::Path(path) => Editor {
                name,
                path,
                args: String::new(),
            },
            EditorValue::Full { path, args } => Editor { name, path, args },
        })
        .collect();

    let projects = projects_file
        .projects
        .into_iter()
        .filter_map(|entry| Project::from_entry(entry, &global))
        .collect();

    Ok((projects, connections, editors, config))
}

// ---------- YAML 小工具 ----------

pub(crate) fn map_get_value<'a>(map: &'a serde_yaml::Mapping, key: &str) -> Option<&'a Value> {
    map.get(&Value::String(key.to_string()))
}

pub(crate) fn map_get_str(map: &serde_yaml::Mapping, key: &str) -> String {
    map_get_value(map, key)
        .and_then(value_to_string)
        .unwrap_or_default()
}

pub(crate) fn value_to_string(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(flag) => Some(flag.to_string()),
        _ => None,
    }
}

// ---------- justfile 解析见 justfile.rs ----------

pub fn projects_path() -> PathBuf {
    config_dir().join("projects.yaml")
}

pub fn connections_path() -> PathBuf {
    config_dir().join("connections.yaml")
}

pub fn editors_path() -> PathBuf {
    config_dir().join("editors.yaml")
}

pub(crate) fn read_value(path: &Path) -> Value {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_yaml::from_str::<Value>(&text).ok())
        .filter(Value::is_mapping)
        .unwrap_or_else(|| Value::Mapping(Default::default()))
}

pub(crate) fn mapping_mut(value: &mut Value) -> &mut serde_yaml::Mapping {
    if !value.is_mapping() {
        *value = Value::Mapping(Default::default());
    }
    match value {
        Value::Mapping(map) => map,
        _ => unreachable!(),
    }
}

fn entry_name_value(entry: &Value) -> String {
    let Value::Mapping(map) = entry else {
        return String::new();
    };
    map_get_str(map, "name")
}

/// 在 projects.yaml 的 entries 里按名字找条目（大小写不敏感），找不到返回 None。
pub(crate) fn find_entry_index(entries: &[Value], project: &str) -> Option<usize> {
    let key = project.to_lowercase();
    entries.iter().position(|entry| {
        let name = entry_name_value(entry);
        let fallback = {
            let Value::Mapping(map) = entry else {
                return false;
            };
            Path::new(&map_get_str(map, "path"))
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_string()
        };
        name.to_lowercase() == key || (name.is_empty() && fallback.to_lowercase() == key)
    })
}
