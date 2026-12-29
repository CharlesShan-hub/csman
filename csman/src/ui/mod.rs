//! 主界面：侧栏 + 详情 + AI 面板 + 状态栏，以及最上层的菜单和弹窗。

pub mod ai;
pub mod detail;
pub mod dialog;
pub mod input;
pub mod install;
pub mod markdown;
pub mod menu;
pub mod row_actions;
pub mod settings;
pub mod sidebar;
pub mod toast;
pub mod widgets;

use gpui::{
    Context, CursorStyle, Div, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement, Styled, Window, div, prelude::FluentBuilder, px,
};

use crate::app::{CsmanApp, PaneDrag, PaneTarget};
use crate::theme::{BG, BORDER, DANGER, MUTED, SIDEBAR, TEXT, color};

/// 侧栏可拖宽度范围。
const SIDEBAR_MIN: f32 = 220.;
const SIDEBAR_MAX: f32 = 560.;
/// AI 面板可拖宽度范围。
const AI_MIN: f32 = 300.;
const AI_MAX: f32 = 720.;
/// 中间详情区保底宽度（拖拽时保证其始终可见）。
const DETAIL_MIN: f32 = 420.;
/// 面板分隔条宽度；计算可用宽度时必须计入，否则右列会被窗口裁掉。
const RESIZER_WIDTH: f32 = 6.;

pub fn main_view(app: &mut CsmanApp, window: &mut Window, cx: &mut Context<CsmanApp>) -> Div {
    let mut root = div()
        .relative()
        .size_full()
        .flex()
        .flex_col()
        .bg(color(BG))
        .font_family("Microsoft YaHei UI")
        .text_color(widgets::text_color(TEXT))
        .overflow_hidden()
        // 分隔条只有 6px 宽，拖拽跟随与松开监听挂在整个根容器上才能全程跟踪
        .on_mouse_move(cx.listener(on_pane_move))
        .on_mouse_up(MouseButton::Left, cx.listener(on_pane_drop))
        .on_mouse_up_out(MouseButton::Left, cx.listener(on_pane_drop));

    // 裸 exe 首次启动：先过安装引导
    if app.install_mode {
        return install::render(app, cx);
    }

    if app.settings.is_some() {
        root = root.child(settings::render(app, cx));
    } else {
        // 侧栏宽度来自状态（拖拽可调），渲染时按视口收敛，保证中间区保底宽度
        let viewport = f32::from(window.viewport_size().width);
        let sidebar_w = app.sidebar_width.clamp(SIDEBAR_MIN, SIDEBAR_MAX);
        let ai_w = app
            .ai_width
            .clamp(AI_MIN, AI_MAX)
            .min((viewport - sidebar_w - DETAIL_MIN - 2. * RESIZER_WIDTH).max(AI_MIN));
        root = root.child(
            div()
                .flex()
                .flex_row()
                .flex_1()
                .min_h(px(0.))
                .child(sidebar::render_with_width(app, sidebar_w, cx))
                .child(resizer(PaneTarget::Sidebar, cx))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(DETAIL_MIN))
                        .h_full()
                        .flex()
                        .flex_col()
                        .child(detail::render(app, cx))
                        .child(status_bar(app)),
                )
                // 右侧 AI 助手面板（独立列，可开关，宽度可拖拽调整）
                .when(app.ai_open, |row| {
                    row.child(resizer(PaneTarget::Ai, cx))
                        .child(ai::render_with_width(app, ai_w, cx))
                }),
        );
    }

    if app.menu.is_some() {
        root = root.child(menu::render(app, window, cx));
    }
    if app.overlay.is_some() {
        root = root.child(dialog::render(app, cx));
    }
    // 右上角 toast 横幅：盖在所有浮层之上（设置页 / 弹窗里的反馈也要可见）
    root = root.child(toast::render(app, cx));
    root
}

/// 面板之间的可拖拽分隔条（悬停变色 + 左右调整光标）。
fn resizer(target: PaneTarget, cx: &mut Context<CsmanApp>) -> impl IntoElement {
    let id = match target {
        PaneTarget::Sidebar => "resizer-sidebar",
        PaneTarget::Ai => "resizer-ai",
    };
    div()
        .id(id)
        .w(px(RESIZER_WIDTH))
        .h_full()
        .flex_shrink_0()
        .cursor(CursorStyle::ResizeLeftRight)
        .hover(|style| style.bg(color(BORDER)))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |app, event: &MouseDownEvent, _, cx| {
                let origin_width = match target {
                    PaneTarget::Sidebar => app.sidebar_width,
                    PaneTarget::Ai => app.ai_width,
                };
                app.pane_drag = Some(PaneDrag {
                    target,
                    origin_x: event.position.x,
                    origin_width,
                });
                cx.notify();
            }),
        )
}

/// 拖拽中跟随鼠标更新面板宽度（另一面板与中间区保底宽度参与上限计算）。
fn on_pane_move(
    app: &mut CsmanApp,
    event: &MouseMoveEvent,
    window: &mut Window,
    cx: &mut Context<CsmanApp>,
) {
    let Some(drag) = app.pane_drag else { return };
    let delta = f32::from(event.position.x - drag.origin_x);
    let viewport = f32::from(window.viewport_size().width);
    // AI 面板在右：向左拖 = 加宽；侧栏在左：向右拖 = 加宽
    // 上限要把分隔条与 AI 是否展开一并扣掉，同时保证中间详情区不低于 DETAIL_MIN
    let ai_fixed = if app.ai_open {
        app.ai_width.clamp(AI_MIN, AI_MAX) + RESIZER_WIDTH
    } else {
        0.
    };
    let (width, max_fixed) = match drag.target {
        PaneTarget::Sidebar => (
            drag.origin_width + delta,
            (viewport - ai_fixed - DETAIL_MIN - RESIZER_WIDTH).min(SIDEBAR_MAX),
        ),
        PaneTarget::Ai => (
            drag.origin_width - delta,
            (viewport
                - app.sidebar_width.clamp(SIDEBAR_MIN, SIDEBAR_MAX)
                - DETAIL_MIN
                - 2. * RESIZER_WIDTH)
                .min(AI_MAX),
        ),
    };
    let width = width.clamp(
        match drag.target {
            PaneTarget::Sidebar => SIDEBAR_MIN,
            PaneTarget::Ai => AI_MIN,
        },
        max_fixed.max(match drag.target {
            PaneTarget::Sidebar => SIDEBAR_MIN,
            PaneTarget::Ai => AI_MIN,
        }),
    );
    match drag.target {
        PaneTarget::Sidebar => app.sidebar_width = width,
        PaneTarget::Ai => app.ai_width = width,
    }
    cx.notify();
}

/// 松开（窗口内或窗口外）结束拖拽，宽度写回 config.yaml。
fn on_pane_drop(app: &mut CsmanApp, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<CsmanApp>) {
    if app.pane_drag.take().is_some() {
        app.persist_config();
        cx.notify();
    }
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
