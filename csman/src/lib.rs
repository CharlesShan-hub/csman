//! csman 共享库：GUI 与 CLI 共用的实现层与 GUI 入口。
//!
//! 模块划分：
//! - `actions`：项目脚本、SSH、终端、导入导出等动作；
//! - `model`：YAML 数据模型与读取；
//! - `theme`：可切换的主题色板与资源定位；
//! - `infra`：国际化、内嵌资源、网络 / 凭据 / PATH 等平台能力，以及备份、安装、更新；
//! - `app`：应用状态与设置入口；
//! - `ui`：侧栏、详情、设置界面、行内动作目录与通用小部件；
//! - `cli`：命令行实现。
//!
//! 运行：`cargo run`（首次会编译 GPUI，需要几分钟）
//! 测试其它数据目录：`$env:CSMAN_HOME="C:\tmp\csman-demo"; cargo run`

pub mod actions;
mod app;
pub mod cli;
mod infra;
pub mod model;
mod theme;
mod ui;

pub use infra::i18n;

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
        Ok(infra::bundled::asset(path))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Ok(infra::bundled::asset_list(path)
            .into_iter()
            .map(SharedString::from)
            .collect())
    }
}

/// GUI 进程入口（由 `main.rs` 调用）。
pub fn run() {
    // Linux：Wayland 初始化失败（如 WSLg 内置合成器协议版本过旧）时自动回退 X11，
    // 见 linux::run；其余平台直接跑。
    #[cfg(target_os = "linux")]
    {
        linux::run(main_body);
    }
    #[cfg(not(target_os = "linux"))]
    main_body();
}

/// 系统窗口标题：`csman · <本地化介绍>`。
pub(crate) fn window_title() -> String {
    format!("csman · {}", infra::i18n::t("sidebar.tagline"))
}

/// 把当前语言下的窗口标题同步到系统标题栏（切换语言 / 重载配置后调用）。
pub(crate) fn apply_window_title<C: gpui::AppContext>(
    handle: Option<gpui::AnyWindowHandle>,
    cx: &mut C,
) {
    let Some(handle) = handle else {
        return;
    };
    let title = window_title();
    let _ = handle.update(cx, |_, window, _| window.set_window_title(&title));
}

fn main_body() {
    model::apply_language();
    infra::updater::cleanup_old();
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
                window.set_window_title(&window_title());
                let app = cx.new(|_| CsmanApp::load());
                app.update(cx, |app, _| app.window = Some(window.window_handle()));
                let logo = app.read(cx).config.logo();
                infra::window_icon::apply(window, &logo);
                let subscription = app.update(cx, |_app, cx| {
                    cx.observe_window_activation(window, |this, window, cx| {
                        if window.is_window_active() {
                            this.reload_data();
                            cx.notify();
                        }
                    })
                });
                app.update(cx, |app, cx| {
                    app.activation_subscription = Some(subscription);
                    app.startup_component_check(cx);
                });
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

    use crate::infra::i18n::tf;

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
                eprintln!(
                    "{}",
                    tf("lib.x11_fallback_failed", &[("error", &err.to_string())])
                );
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
