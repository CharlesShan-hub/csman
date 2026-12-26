//! 右上角 toast 横幅：即时操作反馈的浮层渲染。
//!
//! 状态在 `CsmanApp::toasts`（弹出 / 关闭 / 到期清理见 `app/toast.rs`）；
//! 这里只负责画：按级别配色（成功绿 / 提示蓝 / 错误红），错误横幅可一键复制完整文本。

use std::time::Duration;

use gpui::{
    Animation, AnimationExt, Context, Div, IntoElement, ParentElement, Styled, div, ease_in_out,
    prelude::*, px,
};

use crate::app::{CsmanApp, Toast, ToastKind};
use crate::infra::i18n::t;
use crate::theme::{ACCENT, ADD, ADD_SOFT, DANGER, DANGER_SOFT, SELECTED, alpha, color};
use crate::ui::widgets;

/// 入场淡入时长。
const FADE_IN: Duration = Duration::from_millis(160);

/// 横幅层：固定在窗口右上角，最新的在最上面。
pub fn render(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> Div {
    let mut stack = div()
        .absolute()
        .top(px(12.))
        .right(px(12.))
        .w(px(340.))
        .flex()
        .flex_col()
        .gap(px(8.));
    for toast in app.toasts.iter().rev() {
        stack = stack.child(toast_card(toast.clone(), cx));
    }
    stack
}

fn toast_card(toast: Toast, cx: &mut Context<CsmanApp>) -> impl IntoElement {
    let id = toast.id as usize;
    let kind = toast.kind;
    // 按级别取色：柔和底色 + 同系描边 + 着色图标，与普通卡片明显区分
    let (tint, bg, border, icon_name) = match kind {
        ToastKind::Ok => (ADD, ADD_SOFT, alpha(ADD, 0.55), "check"),
        ToastKind::Info => (ACCENT, SELECTED, alpha(ACCENT, 0.55), "info"),
        ToastKind::Err => (DANGER, DANGER_SOFT, alpha(DANGER, 0.6), "triangle-alert"),
    };
    div()
        .id(("toast", id))
        .w_full()
        .px(px(10.))
        .py(px(8.))
        .flex()
        .items_start()
        .gap(px(8.))
        .rounded(px(10.))
        .border_1()
        .border_color(border)
        .bg(color(bg))
        .with_animation(
            ("toast-in", id),
            Animation::new(FADE_IN).with_easing(ease_in_out),
            |card, delta| card.opacity(delta),
        )
        .child(widgets::icon_tinted(icon_name, 14., 0.95, tint))
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .text_size(px(12.))
                .text_color(widgets::text_color(crate::theme::TEXT))
                .child(toast.text.clone()),
        )
        // 错误横幅可一键复制（错误文本通常含地址 / 模型名，便于贴给他人排查）
        .when(kind == ToastKind::Err, |card| {
            card.child(
                widgets::small_button("copy", false)
                    .id(("toast-copy", id))
                    .on_click(cx.listener({
                        let text = toast.text.clone();
                        move |this, _, _, cx| {
                            crate::actions::copy_text(cx, &text);
                            this.show_toast(true, t("common.copied"), cx);
                        }
                    })),
            )
        })
        .child(
            widgets::small_button("x", false)
                .id(("toast-close", id))
                .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                    this.hint = if *hovered {
                        t("common.close").to_string()
                    } else {
                        String::new()
                    };
                    cx.notify();
                }))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.dismiss_toast(toast.id, cx);
                })),
        )
}
