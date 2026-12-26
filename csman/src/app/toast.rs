//! 右上角 toast 横幅：弹出、定点关闭与到期自动清理。

use std::time::Duration;

use gpui::Context;

use super::{CsmanApp, Toast, ToastKind};

/// 横幅同时最多显示条数，超量挤掉最旧的。
const MAX_TOASTS: usize = 4;
/// 到期轮询间隔（gpui 0.3 无 request_repaint_after，用后台 timer 轮询兜底）。
const POLL_INTERVAL: Duration = Duration::from_millis(500);

impl CsmanApp {
    /// 弹出一条右上角横幅（成功 / 失败）；超量时挤掉最旧的，到期由轮询任务移除。
    pub fn show_toast(&mut self, ok: bool, text: impl Into<String>, cx: &mut Context<Self>) {
        self.push_toast(if ok { ToastKind::Ok } else { ToastKind::Err }, text, cx);
    }

    /// 弹出中性提示横幅（既非成功也非失败，蓝色 info 样式）。
    pub fn show_info_toast(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.push_toast(ToastKind::Info, text, cx);
    }

    fn push_toast(&mut self, kind: ToastKind, text: impl Into<String>, cx: &mut Context<Self>) {
        self.toast_seq += 1;
        let toast = Toast {
            id: self.toast_seq,
            kind,
            text: text.into(),
            at: std::time::Instant::now(),
        };
        self.toasts.push(toast);
        if self.toasts.len() > MAX_TOASTS {
            self.toasts.remove(0);
        }
        cx.notify();
        cx.spawn(async move |weak, cx| {
            loop {
                cx.background_executor().timer(POLL_INTERVAL).await;
                let alive = weak.update(cx, |app, cx| {
                    let before = app.toasts.len();
                    app.toasts.retain(|t| t.at.elapsed() < t.lifetime());
                    if app.toasts.len() != before {
                        cx.notify();
                    }
                    !app.toasts.is_empty()
                });
                if !alive.unwrap_or(false) {
                    return;
                }
            }
        })
        .detach();
    }

    /// 手动关闭一条横幅（点右上角 ×）。
    pub fn dismiss_toast(&mut self, id: u64, cx: &mut Context<Self>) {
        self.toasts.retain(|t| t.id != id);
        cx.notify();
    }
}
