//! 主题色板与资源定位。
//!
//! 内置主题放在仓库 `assets/themes/`，一文件一主题（`index.json` 存 defaults/aliases，
//! 随嵌入包进 exe）；用户自定义主题放在 exe 旁 `assets/custom/themes/`，格式与内置
//! 完全相同，同名的用户文件覆盖内置。这里只保留"颜色槽 + 基础色值工具"，
//! 主题的解析 / 加载 / 切换见 registry 子模块。

mod registry;

pub use registry::*;

use std::sync::atomic::{AtomicU32, Ordering};

use gpui::{Hsla, Rgba, rgb};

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

    pub(super) fn set(self, value: u32) {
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

pub const APP_VERSION: &str = "0.15.0";
pub const DEFAULT_LOGO: &str = "牛奶猫";
pub const GITHUB_URL: &str = "https://github.com/CharlesShan-hub/csman";
pub const ICON_URL: &str = "https://www.iconfont.cn/collections/detail?spm=a313x.user_detail.i1.dc64b3430.4f813a815amtmt&cid=53057";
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
    0x008d_99ae,
    0x009c_8aa5,
    0x00b5_a8a8,
    0x00a9_b4a0,
    0x00c2_b8a3,
    0x00a7_a2a0,
    0x007d_8ca3,
    0x008f_8073,
    0x008f_a3b8,
    0x009a_a8c2,
    0x008c_a8a0,
    0x009d_b89a,
    0x00c9_bfa0,
    0x00d4_c29a,
    0x00c9_a88a,
    0x00b8_8a8a,
    0x00a8_8a9c,
    0x008a_7d9e,
    0x006f_8a85,
    0x007a_9c8f,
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
    if luminance > 165.0 {
        0x002b_2b2b
    } else {
        0x00ff_ffff
    }
}

/// 解析 YAML / JSON 里的 #RRGGBB；无效时返回 None。
pub fn parse_hex(value: &str) -> Option<u32> {
    let raw = value.trim().trim_start_matches('#');
    if raw.len() != 6 {
        return None;
    }
    u32::from_str_radix(raw, 16).ok()
}
