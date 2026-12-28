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

/// 默认 AI 配置 id；兼容旧版单配置，其 API key 沿用凭据库里的 `api-key`。
pub const DEFAULT_AI_PROFILE_ID: &str = "default";

/// 一套 AI 接口配置（服务商 / 模型 / 自定义地址）；API key 按 id 单独存系统凭据库。
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct AiProfile {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub provider: Option<String>,
    #[serde(default)]
    pub base_url: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
}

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
    /// AI 多套配置列表；为空时按旧版 ai_provider / ai_model / ai_base_url 视为默认配置。
    #[serde(default)]
    pub ai_profiles: Vec<AiProfile>,
    /// 当前生效的 AI 配置 id（缺省取第一套）。
    #[serde(default)]
    pub ai_active_profile: Option<String>,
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
    /// 有效的 AI 配置列表：显式列表优先，否则把旧版单配置视为默认配置。
    pub fn effective_ai_profiles(&self) -> Vec<AiProfile> {
        let source: Vec<AiProfile> = if self.ai_profiles.is_empty() {
            vec![AiProfile {
                id: DEFAULT_AI_PROFILE_ID.to_string(),
                name: String::new(),
                provider: self.ai_provider.clone(),
                base_url: self.ai_base_url.clone(),
                model: self.ai_model.clone(),
            }]
        } else {
            self.ai_profiles.clone()
        };
        normalize_ai_profiles(source)
    }

    /// 把生效的配置列表落实到 `ai_profiles`（首次编辑 / 保存前调用）。
    pub fn ensure_ai_profiles(&mut self) {
        self.ai_profiles = self.effective_ai_profiles();
        let active_exists = self.ai_active_profile.as_deref().is_some_and(|id| {
            let id = id.trim();
            self.ai_profiles.iter().any(|profile| profile.id == id)
        });
        if !active_exists {
            self.ai_active_profile = self.ai_profiles.first().map(|profile| profile.id.clone());
        }
    }

    /// 当前生效的 AI 配置（未设置 / id 失效时回退到第一套）。
    pub fn active_ai_profile(&self) -> AiProfile {
        let profiles = self.effective_ai_profiles();
        let active_id = self.active_ai_profile_id(&profiles);
        profiles
            .into_iter()
            .find(|profile| profile.id == active_id)
            .expect("ai profiles is never empty")
    }

    /// 当前生效配置在 `ai_profiles` 中的下标；调用前需先 `ensure_ai_profiles`。
    pub fn active_ai_profile_index(&self) -> usize {
        let active_id = self.ai_active_profile.as_deref().map(str::trim).unwrap_or("");
        self.ai_profiles
            .iter()
            .position(|profile| profile.id == active_id)
            .unwrap_or(0)
    }

    /// 把当前生效配置同步回旧版单配置字段，保持旧版本 / 旧逻辑可读。
    pub fn sync_legacy_ai_fields(&mut self) {
        let active = self.active_ai_profile();
        self.ai_provider = active.provider;
        self.ai_base_url = active.base_url;
        self.ai_model = active.model;
    }

    fn active_ai_profile_id(&self, profiles: &[AiProfile]) -> String {
        let wanted = self.ai_active_profile.as_deref().map(str::trim).unwrap_or("");
        profiles
            .iter()
            .find(|profile| profile.id == wanted)
            .or_else(|| profiles.first())
            .map(|profile| profile.id.clone())
            .unwrap_or_else(|| DEFAULT_AI_PROFILE_ID.to_string())
    }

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

fn nonempty(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

/// 读改写 config.yaml 的公共入口（内有写锁，保留未知字段）。
fn update_config(mut change: impl FnMut(&mut ConfigFile)) -> Result<(), String> {
    let _lock = super::write::lock_writes()?;
    let path = config_path();
    let mut config: ConfigFile = super::files::read_yaml(&path)?;
    change(&mut config);
    save_config_unlocked(&config)
}

/// 保存界面语言；None 清除（回落默认语言）。
pub fn save_language_setting(code: Option<&str>) -> Result<(), String> {
    update_config(|config| config.language = nonempty(code))
}

/// 保存外观模式（dark / light / system）；空值清除。
pub fn save_appearance(mode: Option<&str>) -> Result<(), String> {
    update_config(|config| config.appearance = nonempty(mode))
}

/// 保存主题名（具体主题名查表由调用方校验）；空值清除。
pub fn save_theme(name: Option<&str>) -> Result<(), String> {
    update_config(|config| config.theme = nonempty(name))
}

/// 保存网络代理设置；空值清除（恢复自动探测）。
pub fn save_proxy(value: Option<&str>) -> Result<(), String> {
    update_config(|config| config.proxy = nonempty(value))
}

/// 保存默认编辑器名；空值清除（回落默认）。
pub fn save_default_editor(name: Option<&str>) -> Result<(), String> {
    update_config(|config| config.editor = nonempty(name))
}

/// 保存默认终端名；空值清除（回落平台默认）。
pub fn save_default_terminal(name: Option<&str>) -> Result<(), String> {
    update_config(|config| config.terminal = nonempty(name))
}

/// 分组改名：同步 config.yaml 的 groups / collapsed_groups / hidden_groups。
pub fn rename_group_config(old: &str, new: &str) -> Result<(), String> {
    update_config(|config| {
        for list in [
            &mut config.groups,
            &mut config.collapsed_groups,
            &mut config.hidden_groups,
        ] {
            for group in list.iter_mut() {
                if group == old {
                    *group = new.to_string();
                }
            }
        }
    })
}

/// 解散分组：从 config.yaml 移除该组及折叠 / 隐藏标记。
pub fn remove_group_config(group: &str) -> Result<(), String> {
    update_config(|config| {
        config.groups.retain(|g| g != group);
        config.collapsed_groups.retain(|g| g != group);
        config.hidden_groups.retain(|g| g != group);
    })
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
    set_optional_string(map, "appearance", &config.appearance);
    set_optional_string(map, "theme", &config.theme);
    set_optional_string(map, "language", &config.language);
    set_optional_string(map, "proxy", &config.proxy);
    set_optional_string(map, "ai_provider", &config.ai_provider);
    set_optional_string(map, "ai_base_url", &config.ai_base_url);
    set_optional_string(map, "ai_model", &config.ai_model);
    set_or_remove(
        map,
        "ai_profiles",
        (!config.ai_profiles.is_empty()).then(|| ai_profiles_value(&config.ai_profiles)),
    );
    set_optional_string(map, "ai_active_profile", &config.ai_active_profile);
    set_optional_string(map, "logo", &config.logo);
    set_optional_string(map, "editor", &config.editor);
    set_optional_string(map, "terminal", &config.terminal);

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

/// None 会删掉旧键，保证清空字段 / 删除配置后不会残留旧值。
fn set_optional_string(map: &mut serde_yaml::Mapping, key: &str, value: &Option<String>) {
    set_or_remove(
        map,
        key,
        value.as_ref().map(|text| Value::String(text.clone())),
    );
}

fn ai_profiles_value(profiles: &[AiProfile]) -> Value {
    Value::Sequence(
        profiles
            .iter()
            .map(|profile| {
                let mut item = serde_yaml::Mapping::new();
                item.insert(
                    Value::String("id".into()),
                    Value::String(profile.id.clone()),
                );
                if !profile.name.is_empty() {
                    item.insert(
                        Value::String("name".into()),
                        Value::String(profile.name.clone()),
                    );
                }
                for (key, value) in [
                    ("provider", &profile.provider),
                    ("base_url", &profile.base_url),
                    ("model", &profile.model),
                ] {
                    if let Some(text) = value {
                        item.insert(
                            Value::String(key.into()),
                            Value::String(text.clone()),
                        );
                    }
                }
                Value::Mapping(item)
            })
            .collect(),
    )
}

/// 规整配置列表：补齐缺失 id、去重、裁剪空白，并把空字段视为未设置。
fn normalize_ai_profiles(profiles: Vec<AiProfile>) -> Vec<AiProfile> {
    let mut used = BTreeSet::new();
    profiles
        .into_iter()
        .enumerate()
        .map(|(index, mut profile)| {
            let mut base = profile.id.trim().to_string();
            if base.is_empty() {
                base = format!("p{}", index + 1);
            }
            let mut id = base.clone();
            let mut suffix = 1;
            while !used.insert(id.clone()) {
                suffix += 1;
                id = format!("{base}-{suffix}");
            }
            profile.id = id;
            profile.name = profile.name.trim().to_string();
            profile.provider = trim_nonempty(profile.provider);
            profile.base_url = trim_nonempty(profile.base_url);
            profile.model = trim_nonempty(profile.model);
            profile
        })
        .collect()
}

fn trim_nonempty(value: Option<String>) -> Option<String> {
    value
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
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

/// 可写入配置的内置默认终端名（`setting set terminal` 校验与目录展示用）。
pub fn terminal_choices() -> &'static [&'static str] {
    if cfg!(target_os = "macos") {
        &["Terminal"]
    } else {
        &["wt", "pwsh", "powershell", "wsl", "cmd"]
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

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(id: &str, name: &str, provider: &str, base_url: &str, model: &str) -> AiProfile {
        AiProfile {
            id: id.to_string(),
            name: name.to_string(),
            provider: (!provider.is_empty()).then(|| provider.to_string()),
            base_url: (!base_url.is_empty()).then(|| base_url.to_string()),
            model: (!model.is_empty()).then(|| model.to_string()),
        }
    }

    #[test]
    fn legacy_single_profile_is_migrated_as_default() {
        let cfg = ConfigFile {
            ai_provider: Some("deepseek".into()),
            ai_base_url: Some("https://api.deepseek.com/v1".into()),
            ai_model: Some("deepseek-chat".into()),
            ..Default::default()
        };
        let profiles = cfg.effective_ai_profiles();
        assert_eq!(profiles.len(), 1);
        assert_eq!(profiles[0].id, DEFAULT_AI_PROFILE_ID);
        assert_eq!(profiles[0].provider.as_deref(), Some("deepseek"));
        assert_eq!(
            profiles[0].base_url.as_deref(),
            Some("https://api.deepseek.com/v1")
        );
        assert_eq!(profiles[0].model.as_deref(), Some("deepseek-chat"));
        assert_eq!(cfg.active_ai_profile().id, DEFAULT_AI_PROFILE_ID);
    }

    #[test]
    fn ai_profiles_normalize_ids_and_fields() {
        let cfg = ConfigFile {
            ai_profiles: vec![
                AiProfile {
                    id: "  ".into(),
                    name: " 官方 ".into(),
                    provider: Some(" openai ".into()),
                    base_url: Some("  ".into()),
                    model: Some(" gpt-4o-mini ".into()),
                },
                profile("p1", "", "openai", "", ""),
                profile("p1", "", "openai", "", ""),
            ],
            ..Default::default()
        };
        let profiles = cfg.effective_ai_profiles();
        assert_eq!(profiles.len(), 3);
        assert_eq!(profiles[0].id, "p1");
        assert_eq!(profiles[0].name, "官方");
        assert_eq!(profiles[0].provider.as_deref(), Some("openai"));
        assert_eq!(profiles[0].base_url, None);
        assert_eq!(profiles[0].model.as_deref(), Some("gpt-4o-mini"));
        assert_eq!(profiles[1].id, "p1-2");
        assert_eq!(profiles[2].id, "p1-3");
    }

    #[test]
    fn active_profile_falls_back_and_ensure_keeps_valid_id() {
        let mut cfg = ConfigFile {
            ai_profiles: vec![
                profile("p1", "一", "openai", "", ""),
                profile("p2", "二", "anthropic", "", ""),
            ],
            ai_active_profile: Some("missing".into()),
            ..Default::default()
        };
        assert_eq!(cfg.active_ai_profile().id, "p1");
        cfg.ensure_ai_profiles();
        assert_eq!(cfg.ai_active_profile.as_deref(), Some("p1"));
        cfg.ai_active_profile = Some("p2".into());
        cfg.ensure_ai_profiles();
        assert_eq!(cfg.ai_active_profile.as_deref(), Some("p2"));
        assert_eq!(cfg.active_ai_profile_index(), 1);
        cfg.sync_legacy_ai_fields();
        assert_eq!(cfg.ai_provider.as_deref(), Some("anthropic"));
    }

    #[test]
    fn ai_profiles_serialize_roundtrip_without_empty_fields() {
        let profiles = vec![
            profile("p1", "官方", "openai", "", "gpt-4o-mini"),
            profile("p2", "", "ollama", "http://localhost:11434/v1", ""),
        ];
        let value = ai_profiles_value(&profiles);
        let parsed: Vec<AiProfile> = serde_yaml::from_value(value.clone()).expect("parse profiles");
        assert_eq!(parsed, profiles);
        let Value::Sequence(items) = &value else {
            panic!("expected sequence");
        };
        let keys_of = |item: &Value| -> Vec<String> {
            item.as_mapping()
                .expect("mapping")
                .keys()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        };
        let first_keys = keys_of(&items[0]);
        assert!(!first_keys.iter().any(|key| key == "base_url"));
        let second_keys = keys_of(&items[1]);
        assert!(!second_keys.iter().any(|key| key == "name"));
        assert!(!second_keys.iter().any(|key| key == "model"));
    }
}
