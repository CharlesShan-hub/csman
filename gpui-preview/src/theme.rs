//! 主题色板与资源定位。
//!
//! 四套主题的数据放在仓库 `assets/themes.json`，启动时读取并注册；
//! 这里只保留“当前颜色槽 + 读取/切换逻辑”，不再内置具体色值。

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::OnceLock;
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
/// 初始值是黛绿，仅作为 `themes.json` 加载前的兜底；启动后会被配置主题覆盖。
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

pub const APP_VERSION: &str = "0.7.0";
pub const PYTHON_VERSION: &str = "0.6.0";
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

/// 资源目录：发布包里优先 exe 旁边的 assets/；开发时（target\debug 下没有）
/// 回退到仓库根目录的 assets/（编译期路径）。
pub fn assets_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let bundled = dir.join("assets");
            if bundled.join("icons").is_dir() {
                return bundled;
            }
        }
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(|p| p.join("assets"))
        .unwrap_or_else(|| PathBuf::from("assets"))
}

pub fn logo_path(name: &str) -> PathBuf {
    assets_dir().join("logos").join("png").join(format!("{name}.png"))
}

/// 图标 SVG 相对 assets 目录的路径（GPUI 的 AssetSource 使用 `/` 分隔）。
pub fn icon_asset(name: &str) -> String {
    format!("icons/svg/{name}.svg")
}

// ---------- 头像 ----------

/// 默认真彩色板（莫兰迪），与 Python 版 `gui/icons.py` 一致。
pub const AVATAR_COLORS: [u32; 8] = [
    0x8d99_ae, 0x9c8a_a5, 0xb5a8_a8, 0xa9b4_a0, 0xc2b8_a3, 0xa7a2_a0, 0x7d8c_a3, 0x8f80_73,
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

#[derive(Clone, Copy)]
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

#[derive(Clone, Copy)]
pub struct ThemePalette {
    pub name: &'static str,
    pub mode: &'static str,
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
struct ThemeFile {
    #[serde(default)]
    defaults: BTreeMap<String, String>,
    #[serde(default)]
    aliases: BTreeMap<String, String>,
    themes: Vec<ThemeEntry>,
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
    themes: Vec<ThemePalette>,
    defaults: BTreeMap<String, String>,
    aliases: BTreeMap<String, String>,
}

static REGISTRY: OnceLock<Registry> = OnceLock::new();

/// 启动时读取 `assets/themes.json`。重复调用是安全的。
pub fn load() -> Result<(), String> {
    let path = assets_dir().join("themes.json");
    let text = std::fs::read_to_string(&path)
        .map_err(|err| format!("读取 {} 失败：{err}", path.display()))?;
    let file: ThemeFile =
        serde_json::from_str(&text).map_err(|err| format!("解析 themes.json 失败：{err}"))?;
    if file.themes.is_empty() {
        return Err("themes.json 里没有任何主题".to_string());
    }

    let mut themes = Vec::with_capacity(file.themes.len());
    for entry in file.themes {
        let name = entry.name.clone();
        let color = |field: &str, value: &str| -> Result<u32, String> {
            parse_hex(value).ok_or_else(|| format!("themes.json: {name}.{field} 不是有效的 #RRGGBB"))
        };
        let accent = color("accent", &entry.accent)?;
        themes.push(ThemePalette {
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
        });
    }

    let registry = Registry {
        themes,
        defaults: file.defaults,
        aliases: file.aliases,
    };
    Ok(REGISTRY.set(registry).map(|_| ()).unwrap_or(()))
}

fn leak(value: String) -> &'static str {
    Box::leak(value.into_boxed_str())
}

fn registry() -> &'static Registry {
    REGISTRY.get().unwrap_or_else(|| {
        panic!("主题尚未加载：请先调用 theme::load() 读取 assets/themes.json")
    })
}

/// 全部主题，供设置页预览。
pub fn palettes() -> &'static [ThemePalette] {
    &registry().themes
}

pub fn palette(name: &str) -> ThemePalette {
    let reg = registry();
    reg.themes
        .iter()
        .copied()
        .find(|p| p.name == name)
        .or_else(|| {
            let default = reg.defaults.get("dark").map(String::as_str).unwrap_or("");
            reg.themes.iter().copied().find(|p| p.name == default)
        })
        .unwrap_or(reg.themes[0])
}

/// 按 `appearance`（dark/light/system）与主题名解析出实际生效的主题。
/// 与 Python 版 `themes.resolve_theme` 一致：别名会归一，模式不匹配时回退默认。
pub fn resolve(appearance: &str, theme: &str) -> &'static str {
    let mode = if appearance == "light" { "light" } else { "dark" };
    let reg = registry();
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
