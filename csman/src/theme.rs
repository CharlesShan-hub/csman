//! 主题色板与资源定位。
//!
//! 内置主题放在仓库 `assets/themes/`，一文件一主题（`index.json` 存 defaults/aliases，
//! 随嵌入包进 exe）；用户自定义主题放在 exe 旁 `assets/custom/themes/`，格式与内置
//! 完全相同，同名的用户文件覆盖内置。这里只保留"当前颜色槽 + 读取/切换/重扫逻辑"，
//! 不内置具体色值。

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::RwLock;
use std::sync::atomic::{AtomicU32, Ordering};

use gpui::{Hsla, Rgba, rgb};
use serde::Deserialize;

// ---------- 运行时可切换的颜色 ----------

/// 主题色槽：常量只是索引，真正的颜色存在全局静态表里，可运行时替换。
#[derive(Clone, Copy)]
pub struct ThemeColor(usize);

impl ThemeColor {
    const fn new(index: usize) -> Self {
        Self(index)
    }

    pub fn get(self) -> u32 {
        PALETTE[self.0].load(Ordering::Relaxed)
    }

    fn set(self, value: u32) {
        PALETTE[self.0].store(value, Ordering::Relaxed);
    }
}

/// 当前主题的实际颜色，顺序与下面的常量索引一一对应。
/// 初始值是黛绿，仅作为主题注册表加载前的兜底；启动后会被配置主题覆盖。
static PALETTE: [AtomicU32; 18] = [
    AtomicU32::new(0x011314), // BG
    AtomicU32::new(0x06191a), // SIDEBAR
    AtomicU32::new(0x12282a), // CARD
    AtomicU32::new(0x1a3436), // CARD_HOVER
    AtomicU32::new(0x22403c), // BORDER
    AtomicU32::new(0xe9f4ec), // TEXT
    AtomicU32::new(0x8fa79c), // MUTED
    AtomicU32::new(0xb5ff58), // ACCENT
    AtomicU32::new(0xc8ff7d), // ACCENT_HOVER
    AtomicU32::new(0x2f7d4f), // ACCENT_DEEP
    AtomicU32::new(0x06191a), // ON_ACCENT
    AtomicU32::new(0x1e3a2e), // SELECTED
    AtomicU32::new(0xff6b6b), // DANGER
    AtomicU32::new(0xff8585), // DANGER_HOVER
    AtomicU32::new(0x3a1f22), // DANGER_SOFT
    AtomicU32::new(0x8fe0a8), // ADD
    AtomicU32::new(0x1f3a2c), // ADD_SOFT
    AtomicU32::new(0xe8c35a), // WARN
];

impl From<ThemeColor> for u32 {
    fn from(value: ThemeColor) -> Self {
        value.get()
    }
}

impl From<&ThemeColor> for u32 {
    fn from(value: &ThemeColor) -> Self {
        value.get()
    }
}

// ---------- 主题颜色槽 ----------

pub const BG: ThemeColor = ThemeColor::new(0);
pub const SIDEBAR: ThemeColor = ThemeColor::new(1);
pub const CARD: ThemeColor = ThemeColor::new(2);
pub const CARD_HOVER: ThemeColor = ThemeColor::new(3);
pub const BORDER: ThemeColor = ThemeColor::new(4);
pub const TEXT: ThemeColor = ThemeColor::new(5);
pub const MUTED: ThemeColor = ThemeColor::new(6);

pub const ACCENT: ThemeColor = ThemeColor::new(7);
pub const ACCENT_HOVER: ThemeColor = ThemeColor::new(8);
pub const ACCENT_DEEP: ThemeColor = ThemeColor::new(9);
pub const ON_ACCENT: ThemeColor = ThemeColor::new(10);
pub const SELECTED: ThemeColor = ThemeColor::new(11);

pub const DANGER: ThemeColor = ThemeColor::new(12);
pub const DANGER_HOVER: ThemeColor = ThemeColor::new(13);
pub const DANGER_SOFT: ThemeColor = ThemeColor::new(14);
pub const ADD: ThemeColor = ThemeColor::new(15);
pub const ADD_SOFT: ThemeColor = ThemeColor::new(16);
pub const WARN: ThemeColor = ThemeColor::new(17);

pub const SIDEBAR_WIDTH: f32 = 300.0;

pub const APP_VERSION: &str = "0.11.0";
pub const DEFAULT_LOGO: &str = "牛奶猫";
pub const GITHUB_URL: &str = "https://github.com/CharlesShan-hub/csman";
pub const ICON_URL: &str =
    "https://www.iconfont.cn/collections/detail?spm=a313x.user_detail.i1.dc64b3430.4f813a815amtmt&cid=53057";
pub const LUCIDE_URL: &str = "https://lucide.dev";

pub fn color(value: impl Into<u32>) -> Rgba {
    rgb(value.into())
}

/// 带透明度的颜色，参数是 0..1。
pub fn alpha(value: impl Into<u32>, a: f32) -> Rgba {
    let mut c = rgb(value.into());
    c.a = a;
    c
}

pub fn hsla(value: u32) -> Hsla {
    rgb(value).into()
}

// ---------- 资源 ----------

/// 图标 SVG 相对 assets 目录的路径（GPUI 的 AssetSource 使用 `/` 分隔）。
pub fn icon_asset(name: &str) -> String {
    format!("icons/svg/{name}.svg")
}

// ---------- 头像 ----------

/// 默认头像色板：莫兰迪基调，覆盖蓝 / 紫 / 粉 / 绿 / 黄 / 棕等主要色相。
pub const AVATAR_COLORS: [u32; 20] = [
    0x8d99_ae, 0x9c8a_a5, 0xb5a8_a8, 0xa9b4_a0, 0xc2b8_a3, 0xa7a2_a0, 0x7d8c_a3, 0x8f80_73,
    0x8fa3_b8, 0x9aa8_c2, 0x8ca8_a0, 0x9db8_9a, 0xc9bf_a0, 0xd4c2_9a, 0xc9a8_8a, 0xb88a_8a,
    0xa88a_9c, 0x8a7d_9e, 0x6f8a_85, 0x7a9c_8f,
];

pub fn avatar_color(name: &str) -> u32 {
    let total: usize = name.chars().map(|c| c as usize).sum();
    AVATAR_COLORS[total % AVATAR_COLORS.len()]
}

/// 浅底用深字，深底用白字。
pub fn readable_on(value: u32) -> u32 {
    let r = (value >> 16) & 0xff;
    let g = (value >> 8) & 0xff;
    let b = value & 0xff;
    let luminance = 0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32;
    if luminance > 165.0 { 0x2b2b_2b } else { 0xffff_ff }
}

/// 解析 YAML / JSON 里的 #RRGGBB；无效时返回 None。
pub fn parse_hex(value: &str) -> Option<u32> {
    let raw = value.trim().trim_start_matches('#');
    if raw.len() != 6 {
        return None;
    }
    u32::from_str_radix(raw, 16).ok()
}

// ---------- 主题注册表 ----------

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
    pub name: &'static str,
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
    let name = entry.name.clone();
    let color = |field: &str, value: &str| -> Result<u32, String> {
        parse_hex(value).ok_or_else(|| format!("{label}: {name}.{field} 不是有效的 #RRGGBB"))
    };
    let accent = color("accent", &entry.accent)?;
    Ok(ThemePalette {
        custom,
        name: leak(entry.name),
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

/// 构建注册表：内置 `themes/*.json` + 用户 `assets/custom/themes/*.json`（同名覆盖内置）。
/// 内置文件损坏返回 Err（属于嵌入包自身的错误，启动时应立刻暴露）；
/// 用户文件损坏只记入 warnings，跳过不影响其他主题。
fn build_registry() -> Result<Registry, String> {
    // 1. index.json：defaults + aliases
    let index_data = crate::bundled::asset("themes/index.json")
        .ok_or_else(|| "themes/index.json 未找到（嵌入包与磁盘都没有）".to_string())?;
    let index: ThemeIndex = serde_json::from_str(&String::from_utf8_lossy(&index_data))
        .map_err(|err| format!("解析 themes/index.json 失败：{err}"))?;

    // 2. 内置主题：assets/themes/ 下除 index.json 外的每个 .json
    let mut files: Vec<String> = crate::bundled::asset_list("themes")
        .into_iter()
        .filter(|f| f.ends_with(".json") && f != "index.json")
        .collect();
    files.sort();
    let mut themes: Vec<ThemePalette> = Vec::with_capacity(files.len());
    for file in files {
        let data = crate::bundled::asset(&format!("themes/{file}"))
            .ok_or_else(|| format!("themes/{file} 未找到（嵌入包与磁盘都没有）"))?;
        let entry: ThemeEntry = serde_json::from_str(&String::from_utf8_lossy(&data))
            .map_err(|err| format!("解析 themes/{file} 失败：{err}"))?;
        themes.push(parse_entry(entry, false, &format!("内置主题 {file}"))?);
    }

    // 3. 用户自定义主题：exe 旁 assets/custom/themes/*.json，按文件名排序加载
    let mut warnings: Vec<String> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(custom_themes_dir()) {
        let mut user_files: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("json")))
            .collect();
        user_files.sort();
        for path in user_files {
            let file = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            let result = std::fs::read_to_string(&path)
                .map_err(|err| format!("读取失败：{err}"))
                .and_then(|text| {
                    serde_json::from_str::<ThemeEntry>(&text)
                        .map_err(|err| format!("解析失败：{err}"))
                })
                .and_then(|entry| parse_entry(entry, true, &file));
            match result {
                Ok(palette) => {
                    if let Some(pos) = themes.iter().position(|p| p.name == palette.name) {
                        let replaced = themes[pos].name;
                        warnings.push(if themes[pos].custom {
                            format!("{file}：与主题「{replaced}」重名，后者覆盖前者")
                        } else {
                            format!("{file}：覆盖了内置主题「{replaced}」")
                        });
                        themes[pos] = palette;
                    } else {
                        themes.push(palette);
                    }
                }
                Err(err) => warnings.push(format!("跳过 {file}：{err}")),
            }
        }
    }
    if themes.is_empty() {
        return Err("没有任何可用主题（内置加载失败且用户目录也没有有效主题）".to_string());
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

/// 按 `appearance`（dark/light/system）与主题名解析出实际生效的主题。
/// 与 Python 版 `themes.resolve_theme` 一致：别名会归一，模式不匹配时回退默认。
pub fn resolve(appearance: &str, theme: &str) -> &'static str {
    let mode = if appearance == "light" { "light" } else { "dark" };
    with_registry(|reg| {
        let alias = reg.aliases.get(theme).map(String::as_str).unwrap_or(theme);
        if let Some(p) = reg.themes.iter().find(|p| p.name == alias && p.mode == mode) {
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
    BG.set(p.bg);
    SIDEBAR.set(p.sidebar);
    CARD.set(p.card);
    CARD_HOVER.set(p.card_hover);
    BORDER.set(p.border);
    TEXT.set(p.text);
    MUTED.set(p.muted);
    ACCENT.set(p.accent);
    ACCENT_HOVER.set(p.accent_hover);
    ACCENT_DEEP.set(p.accent_deep);
    ON_ACCENT.set(p.on_accent);
    SELECTED.set(p.selected);
    DANGER.set(p.danger);
    DANGER_HOVER.set(p.danger_hover);
    DANGER_SOFT.set(p.danger_soft);
    ADD.set(p.success);
    ADD_SOFT.set(p.success_soft);
    WARN.set(p.warn);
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
    crate::bundled::asset_disk_root()
        .join("custom")
        .join("themes")
}

/// 确保自定义主题目录存在；目录里没有任何 .json 时写入一份可改的模板。返回目录路径。
pub fn ensure_custom_themes_dir() -> Result<PathBuf, String> {
    let dir = custom_themes_dir();
    std::fs::create_dir_all(&dir).map_err(|err| format!("创建主题目录失败：{err}"))?;
    let has_files = std::fs::read_dir(&dir)
        .map(|entries| {
            entries
                .flatten()
                .any(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("json")))
        })
        .unwrap_or(false);
    if !has_files {
        std::fs::write(dir.join("模板.json"), THEME_TEMPLATE)
            .map_err(|err| format!("写入主题模板失败：{err}"))?;
    }
    Ok(dir)
}

/// 首次打开主题文件夹时写入的模板：所有字段齐全，改名即可用；
/// `_使用说明` 是写给用户的备注字段，加载时会被忽略。
const THEME_TEMPLATE: &str = r##"{
  "_使用说明": "复制本文件改成任意名字.json，改掉下面的 name 就是你的主题；颜色一律 #RRGGBB；accent_deep、on_accent、banner.border_alpha 可省略；保存后到 设置·界面 点「重新扫描」即可看到",
  "name": "我的主题",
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
        assert_eq!(palette.accent_deep, 0xff0000); // 省略时取 accent
        assert_eq!(palette.on_accent, 0xffffff); // 省略时取白色
        assert!((palette.banner.border_alpha - 0.15).abs() < 1e-6); // 省略时取默认透明度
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
        assert!(err.contains("坏文件.json") && err.contains("accent"), "{err}");
    }
}
