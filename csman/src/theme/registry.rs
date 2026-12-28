//! 主题注册表：解析内置与用户自定义主题 JSON、加载 / 重扫 / 切换。

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::RwLock;

use serde::Deserialize;

use super::parse_hex;
use super::{
    ACCENT, ACCENT_DEEP, ACCENT_HOVER, ADD, ADD_SOFT, BG, BORDER, CARD, CARD_HOVER, DANGER,
    DANGER_HOVER, DANGER_SOFT, MUTED, ON_ACCENT, SELECTED, SIDEBAR, TEXT, ThemeColor, WARN,
};
use crate::infra::i18n::{t, tf};

#[derive(Clone, Copy, Debug)]
pub struct BannerColors {
    pub top: u32,
    pub bottom: u32,
    pub text: u32,
    pub sub: u32,
    pub pill: u32,
    pub pill_text: u32,
    pub chip: u32,
    pub border: u32,
    pub border_alpha: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct ThemePalette {
    /// 主题的默认名 / 唯一标识：配置保存、查找与别名都以此为准，不随语言变化。
    pub name: &'static str,
    /// 其他语言名称（规范化语言标签 → 名称），来自主题 JSON 的 `name_<语言>` 字段。
    localized_names: &'static [(&'static str, &'static str)],
    pub mode: &'static str,
    pub custom: bool,
    pub bg: u32,
    pub sidebar: u32,
    pub card: u32,
    pub card_hover: u32,
    pub border: u32,
    pub text: u32,
    pub muted: u32,
    pub accent: u32,
    pub accent_hover: u32,
    pub accent_deep: u32,
    pub on_accent: u32,
    pub selected: u32,
    pub danger: u32,
    pub danger_hover: u32,
    pub danger_soft: u32,
    pub success: u32,
    pub success_soft: u32,
    pub warn: u32,
    pub banner: BannerColors,
}

#[derive(Deserialize)]
struct ThemeIndex {
    #[serde(default)]
    defaults: BTreeMap<String, String>,
    #[serde(default)]
    aliases: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct ThemeEntry {
    name: String,
    mode: String,
    bg: String,
    sidebar: String,
    card: String,
    card_hover: String,
    border: String,
    text: String,
    muted: String,
    accent: String,
    accent_hover: String,
    #[serde(default)]
    accent_deep: Option<String>,
    #[serde(default)]
    on_accent: Option<String>,
    selected: String,
    danger: String,
    danger_hover: String,
    danger_soft: String,
    success: String,
    success_soft: String,
    warn: String,
    banner: BannerEntry,
    /// 收集 `name_*` 等未声明字段，用来解析多语言主题名。
    #[serde(flatten)]
    extra: BTreeMap<String, serde_json::Value>,
}

#[derive(Deserialize)]
struct BannerEntry {
    top: String,
    bottom: String,
    text: String,
    sub: String,
    pill: String,
    pill_text: String,
    chip: String,
    border: String,
    #[serde(default = "default_border_alpha")]
    border_alpha: f32,
}

fn default_border_alpha() -> f32 {
    0.15
}

struct Registry {
    /// Box::leak 过的切片：重扫会整体替换，旧切片留在静态区（重扫是手动低频操作，泄漏可忽略）。
    themes: &'static [ThemePalette],
    defaults: BTreeMap<String, String>,
    aliases: BTreeMap<String, String>,
    warnings: Vec<String>,
}

static REGISTRY: RwLock<Option<Registry>> = RwLock::new(None);

fn with_registry<T>(f: impl FnOnce(&Registry) -> T) -> T {
    let guard = REGISTRY
        .read()
        .unwrap_or_else(|_| panic!("主题注册表读锁中毒"));
    let reg = guard
        .as_ref()
        .unwrap_or_else(|| panic!("主题尚未加载：请先调用 theme::load()"));
    f(reg)
}

/// 把主题条目解析成调色板；label 用于错误信息定位来源（内置文件名或用户文件名）。
fn parse_entry(entry: ThemeEntry, custom: bool, label: &str) -> Result<ThemePalette, String> {
    let localized_names = collect_localized_names(entry.extra);
    let name = entry.name.clone();
    let color = |field: &str, value: &str| -> Result<u32, String> {
        parse_hex(value).ok_or_else(|| {
            tf(
                "theme.registry.invalid_color",
                &[("label", label), ("name", &name), ("field", field)],
            )
        })
    };
    let accent = color("accent", &entry.accent)?;
    Ok(ThemePalette {
        custom,
        name: leak(entry.name),
        localized_names,
        mode: leak(entry.mode),
        bg: color("bg", &entry.bg)?,
        sidebar: color("sidebar", &entry.sidebar)?,
        card: color("card", &entry.card)?,
        card_hover: color("card_hover", &entry.card_hover)?,
        border: color("border", &entry.border)?,
        text: color("text", &entry.text)?,
        muted: color("muted", &entry.muted)?,
        accent,
        accent_hover: color("accent_hover", &entry.accent_hover)?,
        accent_deep: match entry.accent_deep.as_deref() {
            Some(value) => color("accent_deep", value)?,
            None => accent,
        },
        on_accent: match entry.on_accent.as_deref() {
            Some(value) => color("on_accent", value)?,
            None => 0xffffff,
        },
        selected: color("selected", &entry.selected)?,
        danger: color("danger", &entry.danger)?,
        danger_hover: color("danger_hover", &entry.danger_hover)?,
        danger_soft: color("danger_soft", &entry.danger_soft)?,
        success: color("success", &entry.success)?,
        success_soft: color("success_soft", &entry.success_soft)?,
        warn: color("warn", &entry.warn)?,
        banner: BannerColors {
            top: color("banner.top", &entry.banner.top)?,
            bottom: color("banner.bottom", &entry.banner.bottom)?,
            text: color("banner.text", &entry.banner.text)?,
            sub: color("banner.sub", &entry.banner.sub)?,
            pill: color("banner.pill", &entry.banner.pill)?,
            pill_text: color("banner.pill_text", &entry.banner.pill_text)?,
            chip: color("banner.chip", &entry.banner.chip)?,
            border: color("banner.border", &entry.banner.border)?,
            border_alpha: entry.banner.border_alpha,
        },
    })
}

impl ThemePalette {
    /// 当前界面语言下的主题显示名：优先精确匹配语言标签（如 `name_zh-CN`），
    /// 其次语言主标签（如 `name_zh`），都没有时回退默认 `name`。
    pub fn display_name(&self) -> &'static str {
        self.display_name_for(crate::infra::i18n::current_locale())
    }

    fn display_name_for(&self, locale: &str) -> &'static str {
        let locale = normalize_locale_tag(locale);
        let primary = locale.split('-').next().unwrap_or("");
        for &(tag, name) in self.localized_names {
            if tag == locale.as_str() {
                return name;
            }
        }
        for &(tag, name) in self.localized_names {
            if tag == primary {
                return name;
            }
        }
        self.name
    }
}

/// 把语言标签规范化为小写连字符形式（`zh_CN` / `zh-CN` → `zh-cn`）。
fn normalize_locale_tag(tag: &str) -> String {
    tag.trim().replace('_', "-").to_ascii_lowercase()
}

/// 从主题 JSON 的未知字段中收集 `name_<语言>` 本地化名称；空值与非法类型忽略。
fn collect_localized_names(
    extra: BTreeMap<String, serde_json::Value>,
) -> &'static [(&'static str, &'static str)] {
    let mut names: Vec<(&'static str, &'static str)> = Vec::new();
    for (key, value) in extra {
        let Some(suffix) = key.strip_prefix("name_") else {
            continue;
        };
        let Some(value) = value.as_str() else {
            continue;
        };
        let value = value.trim();
        let tag = normalize_locale_tag(suffix);
        if tag.is_empty() || value.is_empty() {
            continue;
        }
        names.push((leak(tag), leak(value.to_string())));
    }
    Box::leak(names.into_boxed_slice())
}

/// 构建注册表：内置 `themes/*.json` + 用户 `assets/custom/themes/*.json`（同名覆盖内置）。
/// 内置文件损坏返回 Err（属于嵌入包自身的错误，启动时应立刻暴露）；
/// 用户文件损坏只记入 warnings，跳过不影响其他主题。
fn build_registry() -> Result<Registry, String> {
    // 1. index.json：defaults + aliases
    let index_data = crate::infra::bundled::asset("themes/index.json")
        .ok_or_else(|| t("theme.registry.index_missing").to_string())?;
    let index: ThemeIndex =
        serde_json::from_str(&String::from_utf8_lossy(&index_data)).map_err(|err| {
            tf(
                "theme.registry.index_parse_failed",
                &[("error", &err.to_string())],
            )
        })?;

    // 2. 内置主题：assets/themes/ 下除 index.json 外的每个 .json
    let mut files: Vec<String> = crate::infra::bundled::asset_list("themes")
        .into_iter()
        .filter(|f| f.ends_with(".json") && f != "index.json")
        .collect();
    files.sort();
    let mut themes: Vec<ThemePalette> = Vec::with_capacity(files.len());
    for file in files {
        let data = crate::infra::bundled::asset(&format!("themes/{file}"))
            .ok_or_else(|| tf("theme.registry.theme_missing", &[("file", &file)]))?;
        let entry: ThemeEntry =
            serde_json::from_str(&String::from_utf8_lossy(&data)).map_err(|err| {
                tf(
                    "theme.registry.theme_parse_failed",
                    &[("file", &file), ("error", &err.to_string())],
                )
            })?;
        let label = tf("theme.registry.builtin_label", &[("file", &file)]);
        themes.push(parse_entry(entry, false, &label)?);
    }

    // 3. 用户自定义主题：exe 旁 assets/custom/themes/*.json，按文件名排序加载
    let mut warnings: Vec<String> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(custom_themes_dir()) {
        let mut user_files: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("json"))
            })
            .collect();
        user_files.sort();
        for path in user_files {
            let file = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            let result = std::fs::read_to_string(&path)
                .map_err(|err| tf("theme.registry.read_failed", &[("error", &err.to_string())]))
                .and_then(|text| {
                    serde_json::from_str::<ThemeEntry>(&text).map_err(|err| {
                        tf(
                            "theme.registry.parse_failed",
                            &[("error", &err.to_string())],
                        )
                    })
                })
                .and_then(|entry| parse_entry(entry, true, &file));
            match result {
                Ok(palette) => {
                    if let Some(pos) = themes.iter().position(|p| p.name == palette.name) {
                        let replaced = themes[pos].name;
                        warnings.push(if themes[pos].custom {
                            tf(
                                "theme.registry.duplicate_custom_warning",
                                &[("file", &file), ("replaced", replaced)],
                            )
                        } else {
                            tf(
                                "theme.registry.override_builtin_warning",
                                &[("file", &file), ("replaced", replaced)],
                            )
                        });
                        themes[pos] = palette;
                    } else {
                        themes.push(palette);
                    }
                }
                Err(err) => warnings.push(tf(
                    "theme.registry.skip_file_warning",
                    &[("file", &file), ("error", &err)],
                )),
            }
        }
    }
    if themes.is_empty() {
        return Err(t("theme.registry.no_themes").to_string());
    }

    Ok(Registry {
        themes: Box::leak(themes.into_boxed_slice()),
        defaults: index.defaults,
        aliases: index.aliases,
        warnings,
    })
}

/// 启动时构建主题注册表（release 嵌入包 / 磁盘回退）。重复调用是安全的。
pub fn load() -> Result<(), String> {
    let registry = build_registry()?;
    let mut guard = REGISTRY
        .write()
        .unwrap_or_else(|_| panic!("主题注册表写锁中毒"));
    if guard.is_some() {
        return Ok(());
    }
    *guard = Some(registry);
    Ok(())
}

/// 重新扫描内置与用户主题并整体替换注册表；返回扫描警告供状态栏显示。
/// 内置部分来自嵌入包，正常不会失败；万一失败也作为警告返回，保留当前主题可用。
pub fn rescan() -> Vec<String> {
    match build_registry() {
        Ok(registry) => {
            let warnings = registry.warnings.clone();
            if let Ok(mut guard) = REGISTRY.write() {
                *guard = Some(registry);
            }
            warnings
        }
        Err(err) => vec![err],
    }
}

fn leak(value: String) -> &'static str {
    Box::leak(value.into_boxed_str())
}

/// 全部主题，供设置页预览。
pub fn palettes() -> &'static [ThemePalette] {
    with_registry(|reg| reg.themes)
}

pub fn palette(name: &str) -> ThemePalette {
    with_registry(|reg| {
        reg.themes
            .iter()
            .copied()
            .find(|p| p.name == name)
            .or_else(|| {
                let default = reg.defaults.get("dark").map(String::as_str).unwrap_or("");
                reg.themes.iter().copied().find(|p| p.name == default)
            })
            .unwrap_or(reg.themes[0])
    })
}

/// 按主题名或别名查找主题（别名归一为正式名）；未知返回 None。
pub fn lookup_theme(name: &str) -> Option<ThemePalette> {
    let theme = name.trim();
    if theme.is_empty() {
        return None;
    }
    with_registry(|reg| {
        let canonical = reg.aliases.get(theme).map(String::as_str).unwrap_or(theme);
        reg.themes.iter().copied().find(|p| p.name == canonical)
    })
}

/// 按 `appearance`（dark/light/system）与主题名解析出实际生效的主题。
/// 别名会归一，模式不匹配时回退默认。
pub fn resolve(appearance: &str, theme: &str) -> &'static str {
    let mode = if appearance == "light" {
        "light"
    } else {
        "dark"
    };
    with_registry(|reg| {
        let alias = reg.aliases.get(theme).map(String::as_str).unwrap_or(theme);
        if let Some(p) = reg
            .themes
            .iter()
            .find(|p| p.name == alias && p.mode == mode)
        {
            return p.name;
        }
        let fallback = reg.defaults.get(mode).map(String::as_str).unwrap_or("");
        reg.themes
            .iter()
            .find(|p| p.name == fallback)
            .map(|p| p.name)
            .unwrap_or(reg.themes[0].name)
    })
}

/// 把某套主题写入全局颜色槽；下一次渲染立即使用新颜色。
pub fn apply(name: &str) {
    let p = palette(name);
    set(BG, p.bg);
    set(SIDEBAR, p.sidebar);
    set(CARD, p.card);
    set(CARD_HOVER, p.card_hover);
    set(BORDER, p.border);
    set(TEXT, p.text);
    set(MUTED, p.muted);
    set(ACCENT, p.accent);
    set(ACCENT_HOVER, p.accent_hover);
    set(ACCENT_DEEP, p.accent_deep);
    set(ON_ACCENT, p.on_accent);
    set(SELECTED, p.selected);
    set(DANGER, p.danger);
    set(DANGER_HOVER, p.danger_hover);
    set(DANGER_SOFT, p.danger_soft);
    set(ADD, p.success);
    set(ADD_SOFT, p.success_soft);
    set(WARN, p.warn);
}

fn set(slot: ThemeColor, value: u32) {
    slot.set(value);
}

pub fn banner_colors(theme: &str) -> BannerColors {
    palette(theme).banner
}

// ---------- 用户自定义主题 ----------

/// 用户自定义主题目录：Windows / Linux 是 exe 旁 `assets/custom/themes/`
/// （开发时 = 仓库 assets/custom/themes）；mac 上 exe 在 .app 里不可写，
/// 放数据目录 `~/.csman/custom/themes/`。
pub fn custom_themes_dir() -> PathBuf {
    #[cfg(target_os = "macos")]
    return crate::model::config_dir().join("custom").join("themes");
    #[cfg(not(target_os = "macos"))]
    crate::infra::bundled::asset_disk_root()
        .join("custom")
        .join("themes")
}

/// 确保自定义主题目录存在；目录里没有任何 .json 时写入一份可改的模板。返回目录路径。
pub fn ensure_custom_themes_dir() -> Result<PathBuf, String> {
    let dir = custom_themes_dir();
    std::fs::create_dir_all(&dir).map_err(|err| {
        tf(
            "theme.registry.create_dir_failed",
            &[("error", &err.to_string())],
        )
    })?;
    let has_files = std::fs::read_dir(&dir)
        .map(|entries| {
            entries.flatten().any(|e| {
                e.path()
                    .extension()
                    .is_some_and(|x| x.eq_ignore_ascii_case("json"))
            })
        })
        .unwrap_or(false);
    if !has_files {
        std::fs::write(dir.join("模板.json"), THEME_TEMPLATE).map_err(|err| {
            tf(
                "theme.registry.write_template_failed",
                &[("error", &err.to_string())],
            )
        })?;
    }
    Ok(dir)
}

/// 首次打开主题文件夹时写入的模板：所有字段齐全，改名即可用；
/// `_使用说明` 是写给用户的备注字段，加载时会被忽略。
const THEME_TEMPLATE: &str = r##"{
  "_使用说明": "复制本文件改成任意名字.json，改掉下面的 name 就是你的主题；name 是默认名，还可加 name_zh、name_en 等本地化名（按界面语言优先显示，缺失回退 name）；颜色一律 #RRGGBB；accent_deep、on_accent、banner.border_alpha 可省略；保存后到 设置·界面 点「重新扫描」即可看到",
  "name": "我的主题",
  "name_en": "My Theme",
  "mode": "dark",
  "bg": "#011314",
  "sidebar": "#06191a",
  "card": "#12282a",
  "card_hover": "#1a3436",
  "border": "#22403c",
  "text": "#e9f4ec",
  "muted": "#8fa79c",
  "accent": "#b5ff58",
  "accent_hover": "#c8ff7d",
  "accent_deep": "#2f7d4f",
  "on_accent": "#06191a",
  "selected": "#1e3a2e",
  "danger": "#ff6b6b",
  "danger_hover": "#ff8585",
  "danger_soft": "#3a1f22",
  "success": "#8fe0a8",
  "success_soft": "#1f3a2c",
  "warn": "#e8c35a",
  "banner": {
    "top": "#021314",
    "bottom": "#123829",
    "text": "#e9f4ec",
    "sub": "#a4beb2",
    "pill": "#173428",
    "pill_text": "#bee6b6",
    "chip": "#f4fbf2",
    "border": "#b5ff58",
    "border_alpha": 0.118
  }
}
"##;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn template_is_a_valid_theme() {
        let entry: ThemeEntry =
            serde_json::from_str(THEME_TEMPLATE).expect("模板应是合法的主题 JSON");
        let palette = parse_entry(entry, true, "模板.json").expect("模板应能解析成主题");
        assert_eq!(palette.name, "我的主题");
        assert_eq!(palette.display_name_for("zh-CN"), "我的主题");
        assert_eq!(palette.display_name_for("en-US"), "My Theme");
        assert!(palette.custom);
        assert_eq!(palette.accent, 0xb5ff58);
    }

    #[test]
    fn optional_fields_fall_back() {
        let text = r##"{
            "name": "最小", "mode": "light",
            "bg": "#000000", "sidebar": "#000000", "card": "#000000",
            "card_hover": "#000000", "border": "#000000", "text": "#ffffff",
            "muted": "#888888", "accent": "#ff0000", "accent_hover": "#ff3333",
            "selected": "#111111", "danger": "#ff0000", "danger_hover": "#ff3333",
            "danger_soft": "#220000", "success": "#00ff00", "success_soft": "#002200",
            "warn": "#ffff00",
            "banner": {
                "top": "#000000", "bottom": "#000000", "text": "#ffffff",
                "sub": "#888888", "pill": "#000000", "pill_text": "#ffffff",
                "chip": "#ffffff", "border": "#ffffff"
            }
        }"##;
        let entry: ThemeEntry = serde_json::from_str(text).expect("最小主题应能反序列化");
        let palette = parse_entry(entry, false, "test").expect("最小主题应能解析");
        assert!(!palette.custom);
        assert_eq!(palette.display_name_for("en-US"), "最小"); // 老格式没有本地化名时回退 name
        assert_eq!(palette.accent_deep, 0xff0000); // 省略时取 accent
        assert_eq!(palette.on_accent, 0xffffff); // 省略时取白色
        assert!((palette.banner.border_alpha - 0.15).abs() < 1e-6); // 省略时取默认透明度
    }

    #[test]
    fn localized_names_prefer_exact_locale_then_primary() {
        let text = r##"{
            "name": "青墨",
            "name_zh": "青墨中文",
            "name_en": "Ink",
            "name_en_US": "Ink US",
            "name_ja": "   ",
            "name_fr": 42,
            "mode": "light",
            "bg": "#000000", "sidebar": "#000000", "card": "#000000",
            "card_hover": "#000000", "border": "#000000", "text": "#ffffff",
            "muted": "#888888", "accent": "#ff0000", "accent_hover": "#ff3333",
            "selected": "#111111", "danger": "#ff0000", "danger_hover": "#ff3333",
            "danger_soft": "#220000", "success": "#00ff00", "success_soft": "#002200",
            "warn": "#ffff00",
            "banner": {
                "top": "#000000", "bottom": "#000000", "text": "#ffffff",
                "sub": "#888888", "pill": "#000000", "pill_text": "#ffffff",
                "chip": "#ffffff", "border": "#ffffff"
            }
        }"##;
        let entry: ThemeEntry = serde_json::from_str(text).unwrap();
        let palette = parse_entry(entry, true, "多语言.json").unwrap();
        // 标识仍是默认 name，展示名才按界面语言选择
        assert_eq!(palette.name, "青墨");
        assert_eq!(palette.display_name_for("zh-CN"), "青墨中文");
        assert_eq!(palette.display_name_for("en-US"), "Ink US"); // 精确标签优先于主标签
        assert_eq!(palette.display_name_for("en-GB"), "Ink"); // 同语言其他地区回退主标签
        assert_eq!(palette.display_name_for("ja-JP"), "青墨"); // 空值忽略
        assert_eq!(palette.display_name_for("fr-FR"), "青墨"); // 非字符串忽略
        assert_eq!(palette.display_name_for("de-DE"), "青墨"); // 无对应名称回退默认名
    }

    #[test]
    fn invalid_color_is_reported_with_label() {
        let text = r##"{
            "name": "坏色", "mode": "dark",
            "bg": "#000000", "sidebar": "#000000", "card": "#000000",
            "card_hover": "#000000", "border": "#000000", "text": "#ffffff",
            "muted": "#888888", "accent": "红色", "accent_hover": "#ff3333",
            "selected": "#111111", "danger": "#ff0000", "danger_hover": "#ff3333",
            "danger_soft": "#220000", "success": "#00ff00", "success_soft": "#002200",
            "warn": "#ffff00",
            "banner": {
                "top": "#000000", "bottom": "#000000", "text": "#ffffff",
                "sub": "#888888", "pill": "#000000", "pill_text": "#ffffff",
                "chip": "#ffffff", "border": "#ffffff"
            }
        }"##;
        let entry: ThemeEntry = serde_json::from_str(text).unwrap();
        let err = parse_entry(entry, true, "坏文件.json").unwrap_err();
        assert!(
            err.contains("坏文件.json") && err.contains("accent"),
            "{err}"
        );
    }
}
