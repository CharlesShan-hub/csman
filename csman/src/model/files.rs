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

pub fn config_dir() -> PathBuf {
    if let Some(home) = env::var_os("CSMAN_HOME") {
        return PathBuf::from(home);
    }
    // 安装标记里自定义的数据目录（exe 旁 install.json 的 data_dir）
    if let Some(dir) = crate::install::data_dir_override() {
        return dir;
    }
    let base = env::var_os("USERPROFILE")
        .or_else(|| env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join(".csman")
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.yaml")
}

fn read_yaml<T: for<'de> Deserialize<'de> + Default>(path: &Path) -> Result<T, String> {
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

// ---------- justfile ----------

/// justfile recipe 的一个参数定义。
#[derive(Clone)]
pub struct RecipeParam {
    pub name: String,
    /// 默认值；None 表示必填。
    pub default: Option<String>,
    /// `*args` / `+args` 可变参数：值按空格拆开逐个拼接。
    pub variadic: bool,
}

/// justfile 里扫描到的一个 recipe。
#[derive(Clone)]
pub struct Recipe {
    pub name: String,
    pub params: Vec<RecipeParam>,
}

/// 读取项目目录下的 justfile，提取可运行的 recipe 与参数定义。
/// 对齐 Python 版 `justfile.py`：跳过缩进命令体、注释、变量赋值和 `_` 私有 recipe；
/// 冒号前的其余 token 是参数（`name` / `name="默认"` / `*可变`）。
pub fn justfile_recipes(dir: &Path) -> Vec<Recipe> {
    let Some(justfile) = find_justfile(dir) else {
        return Vec::new();
    };
    let Ok(text) = fs::read_to_string(&justfile) else {
        return Vec::new();
    };
    let mut recipes: Vec<Recipe> = Vec::new();
    for raw in text.lines() {
        if raw.is_empty() || raw.starts_with(' ') || raw.starts_with('\t') {
            continue;
        }
        let mut line = raw.trim();
        if line.starts_with('#') {
            continue;
        }
        if let Some(rest) = line.strip_prefix('@') {
            line = rest.trim();
        }
        if line.contains(":=") {
            continue;
        }
        let Some(colon) = line.find(':') else {
            continue;
        };
        let left = line[..colon].trim();
        let tokens = split_tokens(left);
        let Some(name) = tokens.first() else {
            continue;
        };
        if name.starts_with('_') {
            continue;
        }
        let mut chars = name.chars();
        let Some(first) = chars.next() else {
            continue;
        };
        if !(first.is_ascii_alphabetic() || first == '_') {
            continue;
        }
        if !chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
            continue;
        }
        let params = tokens[1..].iter().filter_map(|token| parse_param(token)).collect();
        if !recipes.iter().any(|recipe| &recipe.name == name) {
            recipes.push(Recipe {
                name: name.to_string(),
                params,
            });
        }
    }
    recipes
}

/// 按空格拆 token，引号内的空格保留（`env="a b"` 不被拆散）。
fn split_tokens(line: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for ch in line.chars() {
        if escaped {
            current.push('\\');
            current.push(ch);
            escaped = false;
            continue;
        }
        match ch {
            '\\' if quote.is_some() => escaped = true,
            '"' | '\'' if quote.is_none() => {
                quote = Some(ch);
                current.push(ch);
            }
            '"' | '\'' if quote == Some(ch) => {
                quote = None;
                current.push(ch);
            }
            c if quote.is_none() && c.is_whitespace() => {
                if !current.is_empty() {
                    tokens.push(std::mem::take(&mut current));
                }
            }
            c => current.push(c),
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

/// 解析一个参数 token：`name` / `name=值` / `*name` / `+name` / `$name`。
fn parse_param(token: &str) -> Option<RecipeParam> {
    let (variadic, rest) = match token.strip_prefix('*').or_else(|| token.strip_prefix('+')) {
        Some(rest) => (true, rest),
        None => (false, token),
    };
    let rest = rest.strip_prefix('$').unwrap_or(rest);
    let (name, default) = match rest.find('=') {
        Some(pos) => {
            let name = rest[..pos].trim();
            (name, Some(unquote(rest[pos + 1..].trim())))
        }
        None => (rest.trim(), None),
    };
    let valid = !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if !valid {
        return None;
    }
    Some(RecipeParam {
        name: name.to_string(),
        default,
        variadic,
    })
}

/// 去掉包裹的引号并还原 `\"` 转义。
fn unquote(value: &str) -> String {
    let bytes: Vec<char> = value.chars().collect();
    if bytes.len() >= 2 && (bytes[0] == '"' || bytes[0] == '\'') && bytes[bytes.len() - 1] == bytes[0] {
        let inner: String = bytes[1..bytes.len() - 1].iter().collect();
        return inner.replace("\\\"", "\"").replace("\\'", "'");
    }
    value.to_string()
}

/// 扫描 justfile 顶部的声明式变量（`name := value`，含 `export name := value`）。
/// 值为单行引号字符串时返回静态默认值 `Some(值)`；表达式 / 多行定义（如 `if os() ...`）
/// 无法静态求值，返回 `None`（变量仍可覆盖，只是没有可显示的默认值）。
pub fn justfile_vars(dir: &Path) -> BTreeMap<String, Option<String>> {
    let mut vars = BTreeMap::new();
    let Some(path) = find_justfile(dir) else {
        return vars;
    };
    let Ok(text) = fs::read_to_string(path) else {
        return vars;
    };
    for raw in text.lines() {
        if raw.is_empty() || raw.starts_with(' ') || raw.starts_with('\t') || raw.starts_with('#') {
            continue;
        }
        let line = raw.trim().strip_prefix("export ").unwrap_or(raw.trim()).trim();
        let Some(pos) = line.find(":=") else {
            continue;
        };
        let left = line[..pos].trim();
        if !(left
            .chars()
            .next()
            .map(|c| c.is_ascii_alphabetic() || c == '_')
            .unwrap_or(false)
            && left
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'))
        {
            continue;
        }
        let value = line[pos + 2..].trim();
        let first = value.chars().next().unwrap_or('"');
        let quoted = value.len() >= 2
            && (first == '"' || first == '\'')
            && value.ends_with(first)
            && !value[1..value.len() - 1].contains(first);
        let default = if quoted { Some(unquote(value)) } else { None };
        vars.entry(left.to_string()).or_insert(default);
    }
    vars
}

/// 找项目目录下的 justfile（Justfile / .justfile，大小写不敏感）；没有返回 None。
fn find_justfile(dir: &Path) -> Option<PathBuf> {
    if !dir.is_dir() {
        return None;
    }
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if (name == "justfile" || name == ".justfile") && entry.path().is_file() {
            return Some(entry.path());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_tokens_keeps_quoted_spaces() {
        assert_eq!(split_tokens("deploy target"), vec!["deploy", "target"]);
        assert_eq!(
            split_tokens("env=\"a b\" x"),
            vec!["env=\"a b\"", "x"]
        );
        assert_eq!(split_tokens("a  \t b"), vec!["a", "b"]);
    }

    #[test]
    fn parse_param_variants() {
        let plain = parse_param("target").unwrap();
        assert_eq!(plain.name, "target");
        assert!(plain.default.is_none());
        assert!(!plain.variadic);

        let with_default = parse_param("env=\"dev\"").unwrap();
        assert_eq!(with_default.default.as_deref(), Some("dev"));

        let spaced_default = parse_param("msg=\"a b\"").unwrap();
        assert_eq!(spaced_default.default.as_deref(), Some("a b"));

        let optional = parse_param("note=").unwrap();
        assert_eq!(optional.default.as_deref(), Some(""));

        let variadic = parse_param("*flags").unwrap();
        assert!(variadic.variadic);

        // 变量赋值、无名字面量等不是参数
        assert!(parse_param("\"just text\"").is_none());
        assert!(parse_param("=").is_none());
    }

    #[test]
    fn justfile_vars_reads_declared_variables() {
        let dir = std::env::temp_dir().join("csman-justfile-vars-test");
        std::fs::create_dir_all(&dir).ok();
        let path = dir.join("justfile");
        std::fs::write(
            &path,
            r#"# 注释里的 input := "skip" 不算
output := "D:/site"
export env := 'prod'
port := 8765
mode := if os() == "windows" { "win" } else { "unix" }
local := ""

hello:
    echo {{output}}
"#,
        )
        .ok();
        let vars = justfile_vars(&dir);
        assert_eq!(vars.get("output"), Some(&Some("D:/site".into())));
        assert_eq!(vars.get("env"), Some(&Some("prod".into())));
        // 数字字面量不是引号字符串 → 动态（不显示默认值）
        assert_eq!(vars.get("port"), Some(&None));
        // if 表达式 → 动态
        assert_eq!(vars.get("mode"), Some(&None));
        assert_eq!(vars.get("local"), Some(&Some(String::new())));
        // recipe 行和注释不是变量
        assert!(!vars.contains_key("hello"));
        assert_eq!(vars.len(), 5);
        std::fs::remove_file(&path).ok();
    }
}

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
