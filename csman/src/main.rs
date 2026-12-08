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
mod bundled;
mod install;
mod model;
mod path_env;
mod secrets;
mod row_actions;
mod theme;
mod ui;
mod updater;
mod window_icon;

use std::borrow::Cow;

use anyhow::Result;
use gpui::{
    App, Application, AssetSource, Bounds, SharedString, WindowBounds, WindowOptions, prelude::*,
    px, size,
};

use app::CsmanApp;

/// GPUI 资源源：release 构建全部来自嵌入包（bundled），磁盘仅作开发回退。
struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(bundled::asset(path))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Ok(bundled::asset_list(path)
            .into_iter()
            .map(SharedString::from)
            .collect())
    }
}

fn main() {
    updater::cleanup_old();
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
