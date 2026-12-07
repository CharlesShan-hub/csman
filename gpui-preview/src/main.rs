//! csman 的 GPUI 原型。
//!
//! 模块划分：
//! - `theme`：可切换的主题色板与资源定位；
//! - `model`：YAML 数据模型与读取；
//! - `app`：应用状态与设置入口；
//! - `ui`：侧栏、详情、设置界面与通用小部件。
//!
//! 运行：`cargo run`（首次会编译 GPUI，需要几分钟）
//! 测试其它数据目录：`$env:CSMAN_HOME="C:\tmp\csman-demo"; cargo run`

// release 构建为 GUI 子系统：终端里敲 csman 不阻塞、双击不闪控制台黑窗；
// debug 保留控制台，方便看日志和 panic 输出。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actions;
mod app;
mod backup;
mod model;
mod path_env;
mod secrets;
mod row_actions;
mod theme;
mod ui;
mod window_icon;

use std::borrow::Cow;

use anyhow::Result;
use gpui::{
    App, Application, AssetSource, Bounds, SharedString, WindowBounds, WindowOptions, prelude::*,
    px, size,
};

use app::CsmanApp;

/// 从仓库 assets/ 目录按需读取资源，供 GPUI 渲染 SVG 图标。
struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(std::fs::read(theme::assets_dir().join(path))
            .ok()
            .map(Cow::Owned))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut items = Vec::new();
        if let Ok(entries) = std::fs::read_dir(theme::assets_dir().join(path)) {
            for entry in entries.flatten() {
                items.push(entry.file_name().to_string_lossy().to_string().into());
            }
        }
        Ok(items)
    }
}

fn main() {
    if let Err(err) = theme::load() {
        panic!("{err}");
    }
    Application::new().with_assets(Assets).run(|cx: &mut App| {
        ui::input::bind_keys(cx);
        let bounds = Bounds::centered(None, size(px(1060.), px(720.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |window, cx| {
                window.set_window_title("csman");
                let app = cx.new(|_| CsmanApp::load());
                let logo = app.read(cx).config.logo();
                window_icon::apply(window, &logo);
                app
            },
        )
        .unwrap();
        cx.activate(true);
    });
}
