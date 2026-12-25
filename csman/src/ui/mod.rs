//! 主界面：侧栏 + 详情 + 状态栏，以及最上层的菜单和弹窗。

pub mod detail;
pub mod dialog;
pub mod input;
pub mod install;
pub mod markdown;
pub mod menu;
pub mod row_actions;
pub mod settings;
pub mod sidebar;
pub mod widgets;

use gpui::{Context, Div, ParentElement, Styled, Window, div, px};

use crate::app::CsmanApp;
use crate::theme::{BG, BORDER, DANGER, MUTED, SIDEBAR, TEXT, color};

pub fn main_view(app: &mut CsmanApp, window: &Window, cx: &mut Context<CsmanApp>) -> Div {
    let mut root = div()
        .relative()
        .size_full()
        .flex()
        .flex_col()
        .bg(color(BG))
        .font_family("Microsoft YaHei UI")
        .text_color(widgets::text_color(TEXT))
        .overflow_hidden();

    // 裸 exe 首次启动：先过安装引导
    if app.install_mode {
        return install::render(app, cx);
    }

    if app.settings.is_some() {
        root = root.child(settings::render(app, cx));
    } else {
        root = root.child(
            div()
                .flex()
                .flex_row()
                .flex_1()
                .min_h(px(0.))
                .child(sidebar::render(app, cx))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .h_full()
                        .flex()
                        .flex_col()
                        .child(detail::render(app, cx))
                        .child(status_bar(app)),
                ),
        );
    }

    if app.menu.is_some() {
        root = root.child(menu::render(app, window, cx));
    }
    if app.overlay.is_some() {
        root = root.child(dialog::render(app, cx));
    }
    root
}

fn status_bar(app: &CsmanApp) -> Div {
    let error = app.error.is_some();
    let mut hint = app.hint.trim().to_string();
    if hint.chars().count() > 60 {
        hint = hint.chars().take(59).collect::<String>() + "…";
    }
    div()
        .h(px(28.))
        .flex_shrink_0()
        .pl(px(14.))
        .pr(px(14.))
        .flex()
        .items_center()
        .bg(color(SIDEBAR))
        .border_t_1()
        .border_color(color(BORDER))
        .child(
            div()
                .w(px(8.))
                .h(px(8.))
                .flex_shrink_0()
                .mr(px(5.))
                .rounded(px(99.))
                .bg(color(if error { DANGER } else { MUTED })),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .truncate()
                .text_size(px(12.))
                .text_color(widgets::text_color(if error { DANGER } else { MUTED }))
                .child(app.status.clone()),
        )
        .child(
            div()
                .flex_shrink_0()
                .ml(px(4.))
                .truncate()
                .text_size(px(12.))
                .text_color(widgets::text_color(MUTED))
                .child(hint),
        )
}
