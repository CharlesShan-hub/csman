use super::*;

use crate::infra::i18n::tf;

// ---------- 归档 / 保留分组 ----------

/// 归档分组的固定显示名（保留组，不能作为普通分组名）。
pub const ARCHIVE_GROUP: &str = "归档";

/// 是否归档保留组名（「Archive」不分大小写）。保留名拦截与归档判定共用。
pub fn is_archive_group(name: &str) -> bool {
    let trimmed = name.trim();
    trimmed == ARCHIVE_GROUP || trimmed.eq_ignore_ascii_case("Archive")
}

// ---------- 配置 ----------

#[derive(Default, Clone, Deserialize)]
pub struct ConfigFile {
    #[serde(default)]
    pub groups: Vec<String>,
    #[serde(default)]
    pub appearance: Option<String>,
    #[serde(default)]
    pub theme: Option<String>,
    /// 界面语言标签（如 `zh-CN` / `en-US`），未设置时用默认语言。
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default)]
    pub logo: Option<String>,
    #[serde(default)]
    pub editor: Option<String>,
    #[serde(default)]
    pub terminal: Option<String>,
    #[serde(default)]
    pub terminal_paths: BTreeMap<String, String>,
    #[serde(default)]
    pub collapsed_groups: Vec<String>,
    /// 侧栏隐藏的分组（归档组除外，归档组用 archive_visible）。
    #[serde(default)]
    pub hidden_groups: Vec<String>,
    /// 侧栏隐藏的项目（按项目名）。
    #[serde(default)]
    pub hidden_projects: Vec<String>,
    /// 归档分组是否在侧栏显示（默认 false = 不可见）。
    #[serde(default)]
    pub archive_visible: bool,
    /// 网络代理：URL（http:// / socks5://）；none/off/direct 强制直连；
    /// env 只看环境变量；system 只看系统代理；未设置自动（env > Windows 系统代理）。
    #[serde(default)]
    pub proxy: Option<String>,
    /// AI 侧边栏：服务商标识（openai / anthropic / gemini / deepseek / kimi / moonshot / ollama）。
    #[serde(default)]
    pub ai_provider: Option<String>,
    /// AI 侧边栏：自定义 API 地址（OpenAI 兼容网关用，缺省走服务商标准地址）。
    #[serde(default)]
    pub ai_base_url: Option<String>,
    /// AI 侧边栏：模型名（如 gpt-4o-mini、deepseek-chat）。
    #[serde(default)]
    pub ai_model: Option<String>,
    #[serde(default)]
    pub row_actions: BTreeMap<String, bool>,
    #[serde(default)]
    pub row_action_order: BTreeMap<String, Vec<String>>,
    /// 主界面布局：左侧栏宽度（px），缺省用内置默认。
    #[serde(default)]
    pub layout_sidebar_width: Option<f32>,
    /// 主界面布局：AI 面板宽度（px），缺省用内置默认。
    #[serde(default)]
    pub layout_ai_width: Option<f32>,
}

impl ConfigFile {
    pub fn appearance(&self) -> String {
        match self.appearance.as_deref().unwrap_or("dark") {
            mode @ ("light" | "system" | "dark") => mode.to_string(),
            _ => "dark".to_string(),
        }
    }

    pub fn theme_name(&self) -> String {
        crate::theme::resolve(&self.appearance(), self.theme.as_deref().unwrap_or("")).to_string()
    }

    pub fn language(&self) -> String {
        self.language
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| crate::infra::i18n::DEFAULT_LOCALE.to_string())
    }

    pub fn logo(&self) -> String {
        self.logo
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_LOGO.to_string())
    }

    pub fn editor_name(&self) -> String {
        self.editor
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "code".into())
    }

    pub fn terminal_name(&self) -> String {
        self.terminal
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| default_terminal().into())
    }

    pub fn row_action_on(&self, kind: &str, action: &str, default: bool) -> bool {
        let key = format!("{kind}.{action}");
        self.row_actions.get(&key).copied().unwrap_or(default)
    }

    pub fn set_row_action(&mut self, kind: &str, action: &str, on: bool) {
        self.row_actions.insert(format!("{kind}.{action}"), on);
    }

    pub fn action_order(&self, kind: &str) -> Option<&Vec<String>> {
        self.row_action_order.get(kind)
    }
}

/// 启动时尽早按 config.yaml 切好界面语言（CLI / GUI 入口在输出任何文案前调用）。
pub fn apply_language() {
    let config: ConfigFile = super::files::read_yaml(&config_path()).unwrap_or_default();
    crate::infra::i18n::set_locale(&config.language());
}

/// 把设置写回 config.yaml，保留文件里其它未知字段。
pub fn save_config(config: &ConfigFile) -> Result<(), String> {
    let _lock = super::write::lock_writes()?;
    save_config_unlocked(config)
}

/// 只更新 config.yaml 的 `language` 字段（保留其它配置），供 CLI / GUI 切换界面语言共用。
pub fn save_language(code: &str) -> Result<(), String> {
    let _lock = super::write::lock_writes()?;
    let path = config_path();
    let mut config: ConfigFile = super::files::read_yaml(&path)?;
    config.language = Some(code.to_string());
    save_config_unlocked(&config)
}

/// 确保分组已登记在 config.groups（空名 / 归档保留名忽略），返回是否新增。
pub fn ensure_group(group: &str) -> Result<bool, String> {
    let group = group.trim();
    if group.is_empty() || is_archive_group(group) {
        return Ok(false);
    }
    let _lock = super::write::lock_writes()?;
    let path = config_path();
    let mut config: ConfigFile = super::files::read_yaml(&path)?;
    if config
        .groups
        .iter()
        .any(|existing| existing.trim() == group)
    {
        return Ok(false);
    }
    config.groups.push(group.to_string());
    save_config_unlocked(&config)?;
    Ok(true)
}

/// 项目改名时同步 config.yaml 的隐藏项目标记，返回是否有改动。
pub fn rename_hidden_project(old_name: &str, new_name: &str) -> Result<bool, String> {
    let _lock = super::write::lock_writes()?;
    let path = config_path();
    let mut config: ConfigFile = super::files::read_yaml(&path)?;
    let Some(position) = config
        .hidden_projects
        .iter()
        .position(|name| name == old_name)
    else {
        return Ok(false);
    };
    config.hidden_projects[position] = new_name.to_string();
    save_config_unlocked(&config)?;
    Ok(true)
}

fn save_config_unlocked(config: &ConfigFile) -> Result<(), String> {
    let dir = config_dir();
    fs::create_dir_all(&dir).map_err(|e| {
        tf(
            "model.config.create_dir_failed",
            &[
                ("path", &dir.display().to_string()),
                ("error", &e.to_string()),
            ],
        )
    })?;
    let path = config_path();
    let text = fs::read_to_string(&path).unwrap_or_default();
    let mut value: Value =
        serde_yaml::from_str(&text).unwrap_or_else(|_| Value::Mapping(Default::default()));
    if !value.is_mapping() {
        value = Value::Mapping(Default::default());
    }
    let Value::Mapping(map) = &mut value else {
        unreachable!();
    };

    map.insert(
        Value::String("groups".into()),
        string_sequence(&config.groups),
    );
    set_string(map, "appearance", &config.appearance);
    set_string(map, "theme", &config.theme);
    set_string(map, "language", &config.language);
    set_string(map, "proxy", &config.proxy);
    set_string(map, "ai_provider", &config.ai_provider);
    set_string(map, "ai_base_url", &config.ai_base_url);
    set_string(map, "ai_model", &config.ai_model);
    set_string(map, "logo", &config.logo);
    set_string(map, "editor", &config.editor);
    set_string(map, "terminal", &config.terminal);

    set_or_remove(
        map,
        "collapsed_groups",
        (!config.collapsed_groups.is_empty()).then(|| string_sequence(&config.collapsed_groups)),
    );
    set_or_remove(
        map,
        "hidden_groups",
        (!config.hidden_groups.is_empty()).then(|| string_sequence(&config.hidden_groups)),
    );
    set_or_remove(
        map,
        "hidden_projects",
        (!config.hidden_projects.is_empty()).then(|| string_sequence(&config.hidden_projects)),
    );
    set_or_remove(
        map,
        "archive_visible",
        config.archive_visible.then_some(Value::Bool(true)),
    );
    set_or_remove(
        map,
        "terminal_paths",
        (!config.terminal_paths.is_empty()).then(|| string_mapping(&config.terminal_paths)),
    );
    set_or_remove(
        map,
        "row_actions",
        (!config.row_actions.is_empty()).then(|| bool_mapping(&config.row_actions)),
    );
    set_or_remove(
        map,
        "row_action_order",
        (!config.row_action_order.is_empty()).then(|| list_mapping(&config.row_action_order)),
    );
    set_number(map, "layout_sidebar_width", config.layout_sidebar_width);
    set_number(map, "layout_ai_width", config.layout_ai_width);

    let yaml = serde_yaml::to_string(&value).map_err(|e| {
        tf(
            "model.config.serialize_failed",
            &[("error", &e.to_string())],
        )
    })?;
    fs::write(&path, yaml).map_err(|e| {
        tf(
            "model.config.write_failed",
            &[
                ("path", &path.display().to_string()),
                ("error", &e.to_string()),
            ],
        )
    })
}

fn set_string(map: &mut serde_yaml::Mapping, key: &str, value: &Option<String>) {
    if let Some(text) = value {
        map.insert(Value::String(key.to_string()), Value::String(text.clone()));
    }
}

fn set_or_remove(map: &mut serde_yaml::Mapping, key: &str, value: Option<Value>) {
    let key = Value::String(key.to_string());
    match value {
        Some(value) => {
            map.insert(key, value);
        }
        None => {
            map.remove(&key);
        }
    }
}

fn set_number(map: &mut serde_yaml::Mapping, key: &str, value: Option<f32>) {
    if let Some(number) = value.filter(|n| *n > 0.0) {
        map.insert(
            Value::String(key.to_string()),
            Value::Number(f64::from(number).into()),
        );
    }
}

fn string_sequence(items: &[String]) -> Value {
    Value::Sequence(items.iter().cloned().map(Value::String).collect())
}

fn string_mapping(items: &BTreeMap<String, String>) -> Value {
    let mut map = serde_yaml::Mapping::new();
    for (key, value) in items {
        map.insert(Value::String(key.clone()), Value::String(value.clone()));
    }
    Value::Mapping(map)
}

fn bool_mapping(items: &BTreeMap<String, bool>) -> Value {
    let mut map = serde_yaml::Mapping::new();
    for (key, value) in items {
        map.insert(Value::String(key.clone()), Value::Bool(*value));
    }
    Value::Mapping(map)
}

fn list_mapping(items: &BTreeMap<String, Vec<String>>) -> Value {
    let mut map = serde_yaml::Mapping::new();
    for (key, value) in items {
        map.insert(Value::String(key.clone()), string_sequence(value));
    }
    Value::Mapping(map)
}

/// 平台默认终端：Windows 用 Windows Terminal，macOS 用系统自带 Terminal.app。
pub fn default_terminal() -> &'static str {
    if cfg!(target_os = "macos") {
        "Terminal"
    } else {
        "wt"
    }
}

/// 内置终端类型名。
pub fn terminal_kind(terminal: &str) -> &'static str {
    let stem = Path::new(terminal)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();
    // macOS：Terminal.app（含用户自定义路径指向 .app 的情况）
    if cfg!(target_os = "macos") && (stem == "terminal" || stem == "terminal.app") {
        return "mac-terminal";
    }
    match terminal {
        "wt" | "pwsh" | "powershell" | "wsl" | "cmd" => match terminal {
            "wt" => "wt",
            "pwsh" => "pwsh",
            "powershell" => "powershell",
            "wsl" => "wsl",
            _ => "cmd",
        },
        path => match Path::new(path)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_lowercase()
            .as_str()
        {
            "wt" => "wt",
            "pwsh" => "pwsh",
            "powershell" => "powershell",
            "wsl" => "wsl",
            "cmd" => "cmd",
            _ => "",
        },
    }
}
