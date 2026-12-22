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
mod icon_names;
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
    App, AssetSource, Bounds, SharedString, WindowBounds, WindowOptions, prelude::*, px, size,
};
use gpui_platform::application;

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
    // Linux：Wayland 初始化失败（如 WSLg 内置合成器协议版本过旧）时自动回退 X11，
    // 见 linux::run；其余平台直接跑。
    #[cfg(target_os = "linux")]
    {
        linux::run(main_body);
    }
    #[cfg(not(target_os = "linux"))]
    main_body();
}

fn main_body() {
    updater::cleanup_old();
    if let Err(err) = theme::load() {
        panic!("{err}");
    }
    application().with_assets(Assets).run(|cx: &mut App| {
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
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}

/// Linux 启动包装。gpui 0.2.2 在 Wayland 连接失败时直接 panic（不自动回退），
/// WSLg 的内置 Weston 协议版本过旧，握手报 `UnsupportedVersion` 就是典型场景。
/// 这里拦下该 panic：确认是 Wayland 版本协商失败且 X11 可用（DISPLAY 存在）时，
/// 摘掉 WAYLAND_DISPLAY 后 exec 重启自己走 X11；否则恢复原 panic 行为。
#[cfg(target_os = "linux")]
mod linux {
    use std::panic;

    pub fn run(body: fn()) {
        let result = panic::catch_unwind(panic::AssertUnwindSafe(body));
        if let Err(payload) = result {
            if payload_message(&payload).contains("UnsupportedVersion")
                && std::env::var_os("WAYLAND_DISPLAY").is_some()
                && std::env::var_os("DISPLAY").is_some()
            {
                use std::os::unix::process::CommandExt;
                let exe = std::env::current_exe().unwrap_or_else(|_| "csman".into());
                let err = std::process::Command::new(exe)
                    .env_remove("WAYLAND_DISPLAY")
                    .exec();
                // exec 成功不会返回到这里；失败才走打印并恢复 panic
                eprintln!("回退 X11 失败：{err}");
            }
            panic::resume_unwind(payload);
        }
    }

    fn payload_message(payload: &Box<dyn std::any::Any + Send>) -> String {
        if let Some(text) = payload.downcast_ref::<&str>() {
            (*text).to_string()
        } else if let Some(text) = payload.downcast_ref::<String>() {
            text.clone()
        } else {
            String::new()
        }
    }
}
