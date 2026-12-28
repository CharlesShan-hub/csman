//! 右侧 AI 助手面板：对话消息、流式输出与输入区。
//!
//! 面板独立于设置页渲染（仅主界面右列展开），会话状态在 `AiChat`；
//! API key 等敏感信息只在发送与设置页出现，这里只展示配置是否缺模型。

use gpui::{
    Context, Div, FontWeight, MouseButton, MouseDownEvent, ParentElement, SharedString, Stateful,
    Styled, div, prelude::*, px, svg,
};

use crate::app::{CsmanApp, MenuKind};
use crate::infra::ai::{AiConfig, AiMode, AiRole, format_message_time};
use crate::infra::i18n::t;
use crate::theme::{
    ACCENT, BORDER, CARD, CARD_HOVER, DANGER, DANGER_SOFT, MUTED, ON_ACCENT, SELECTED, SIDEBAR,
    TEXT, alpha, color,
};
use crate::ui::markdown::render_markdown;
use crate::ui::widgets;

pub const PANEL_WIDTH: f32 = 380.;

pub fn render_with_width(app: &mut CsmanApp, width: f32, cx: &mut Context<CsmanApp>) -> Div {
    app.ensure_ai_panel(cx);
    let model_missing = AiConfig::from_config(&app.config).model.is_empty();

    div()
        .w(px(width))
        .h_full()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .bg(color(SIDEBAR))
        .border_l_1()
        .border_color(color(BORDER))
        .child(header(cx))
        .child(body(app, model_missing, cx))
        .child(input_bar(app, cx))
}

// ---------- 顶栏 ----------

fn header(cx: &mut Context<CsmanApp>) -> Div {
    let mut bar = div()
        .h(px(46.))
        .flex_shrink_0()
        .px(px(12.))
        .flex()
        .items_center()
        .gap(px(8.))
        .child(widgets::icon("sparkles", 15., 0.75))
        .child(
            div()
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(widgets::text_color(TEXT))
                .child(t("ai.panel.title")),
        )
        .child(div().flex_1());
    // 历史对话列表（Trae 式多会话：菜单行点击切换，行尾删除）
    bar = bar.child(
        widgets::small_button("message-square", false)
            .id("ai-sessions")
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                this.hint = if *hovered {
                    t("ai.panel.sessions_hint").to_string()
                } else {
                    String::new()
                };
                cx.notify();
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, _, cx| {
                    this.open_menu(MenuKind::AiSessions, 0, event.position.x, event.position.y);
                    cx.notify();
                }),
            ),
    );
    // 新建对话
    bar = bar.child(
        widgets::small_button("plus", false)
            .id("ai-new")
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                this.hint = if *hovered {
                    t("ai.panel.new_hint").to_string()
                } else {
                    String::new()
                };
                cx.notify();
            }))
            .on_click(cx.listener(|this, _, _, cx| {
                this.new_ai_session(cx);
                cx.notify();
            })),
    );
    // 跳到设置 · AI 助手（SETTINGS_PAGES 下标 9），配置模型 / 服务商 / Key
    bar = bar.child(
        widgets::small_button("settings", false)
            .id("ai-open-settings")
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                this.hint = if *hovered {
                    t("ai.panel.settings_hint").to_string()
                } else {
                    String::new()
                };
                cx.notify();
            }))
            .on_click(cx.listener(|this, _, _, cx| {
                this.open_settings_page(9);
                cx.notify();
            })),
    );
    bar.child(
        widgets::small_button("x", false)
            .id("ai-close")
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                this.hint = if *hovered {
                    t("ai.panel.close_hint").to_string()
                } else {
                    String::new()
                };
                cx.notify();
            }))
            .on_click(cx.listener(|this, _, _, cx| {
                this.toggle_ai_panel();
                cx.notify();
            })),
    )
}

// ---------- 消息区 ----------

fn body(app: &CsmanApp, model_missing: bool, cx: &Context<CsmanApp>) -> Stateful<Div> {
    let mut area = div()
        .id("ai-scroll")
        .flex_1()
        .min_h(px(0.))
        .overflow_y_scroll()
        .px(px(12.))
        .py(px(10.))
        .flex()
        .flex_col()
        .gap(px(10.));
    let Some(chat) = app.ai_chat.as_ref() else {
        return area;
    };
    if let Some(error) = chat.error.as_ref() {
        area = area.child(error_line(error, cx));
    }
    if chat.messages.is_empty() && chat.pending.is_empty() {
        area = area.child(empty_state(model_missing));
        return area;
    }
    for (index, message) in chat.messages.iter().enumerate() {
        match message.role {
            AiRole::User => {
                area = area.child(user_bubble(&message.content, message.at, app.ai_width))
            }
            AiRole::Tool => {
                area = area.child(tool_block(&message.content, index, message.expanded, cx))
            }
            AiRole::Assistant => {
                let raw = chat.raw_view.contains(&index);
                area = area.child(assistant_block(
                    &message.content,
                    Some(index),
                    raw,
                    message.at,
                    cx,
                ));
            }
        }
    }
    if !chat.pending.is_empty() {
        // 流式接收中的回复不带动作按钮与时间（还没定稿）
        area = area.child(assistant_block(&chat.pending, None, false, None, cx));
    } else if chat.busy {
        area = area.child(waiting_line());
    }
    area
}

fn empty_state(model_missing: bool) -> Div {
    div()
        .w_full()
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .child(widgets::icon("sparkles", 26., 0.3))
        .child(
            div()
                .px(px(24.))
                .text_size(px(12.))
                .text_color(widgets::text_color(MUTED))
                .child(if model_missing {
                    t("ai.panel.empty_unconfigured")
                } else {
                    t("ai.panel.empty")
                }),
        )
}

fn user_bubble(content: &str, at: Option<i64>, panel_width: f32) -> Div {
    let mut wrap = div().flex().flex_col().items_end().gap(px(2.));
    wrap = wrap.child(
        div()
            .max_w(px(panel_width - 64.))
            .px(px(10.))
            .py(px(6.))
            .rounded(px(10.))
            .bg(color(SELECTED))
            .text_size(px(12.))
            .line_height(px(18.))
            .text_color(widgets::text_color(TEXT))
            .child(content.to_string()),
    );
    if let Some(at) = at {
        wrap = wrap.child(message_time(at));
    }
    wrap
}

/// 工具调用记录：等宽代码块样式，首行是命令 / 路径，其后是输出。
/// 输出到达时展开，完成后收起只留头部；点击头部可再展开 / 收起。
fn tool_block(content: &str, index: usize, expanded: bool, cx: &Context<CsmanApp>) -> Div {
    let mut lines = content.splitn(2, '\n');
    let header = lines.next().unwrap_or_default();
    let rest = lines.next().unwrap_or_default();
    let chevron = if expanded {
        "chevron-down"
    } else {
        "chevron-right"
    };
    div().w_full().flex().flex_col().gap(px(2.)).child(
        div()
            .id(SharedString::from(format!("ai-tool-{index}")))
            .w_full()
            .px(px(8.))
            .py(px(6.))
            .rounded(px(6.))
            .bg(color(CARD))
            .border_1()
            .border_color(color(BORDER))
            .cursor_pointer()
            .hover(|style| style.bg(color(CARD_HOVER)))
            .flex()
            .flex_col()
            .gap(px(4.))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |app, _event: &MouseDownEvent, _, cx| {
                    app.toggle_ai_tool_block(index);
                    cx.notify();
                }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(widgets::icon("terminal", 12., 0.7))
                    .child(widgets::icon(chevron, 10., 0.45))
                    .child(
                        div()
                            .font_family(crate::ui::markdown::mono_family())
                            .text_size(px(11.))
                            .line_height(px(16.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(widgets::text_color(TEXT))
                            .child(header.to_string()),
                    ),
            )
            .when(expanded && !rest.is_empty(), |block| {
                block.child(
                    div()
                        .font_family(crate::ui::markdown::mono_family())
                        .text_size(px(11.))
                        .line_height(px(16.))
                        .text_color(widgets::text_color(MUTED))
                        .child(rest.to_string()),
                )
            }),
    )
}

/// assistant 消息：渲染视图 / 原语法视图；已完成消息带复制与视图切换按钮。
fn assistant_block(
    content: &str,
    index: Option<usize>,
    raw: bool,
    at: Option<i64>,
    cx: &Context<CsmanApp>,
) -> Div {
    let mut block = div().w_full().flex().flex_col();
    block = block.child(if raw {
        raw_source(content)
    } else {
        render_markdown(content)
    });
    if let Some(index) = index {
        block = block.child(assistant_actions(index, content, raw, at, cx));
    }
    block
}

/// 原语法视图：等宽字体 + 代码块样式底盒，所见即所得。
fn raw_source(content: &str) -> Div {
    div()
        .w_full()
        .px(px(8.))
        .py(px(6.))
        .rounded(px(6.))
        .bg(color(CARD))
        .border_1()
        .border_color(color(BORDER))
        .font_family(crate::ui::markdown::mono_family())
        .text_size(px(11.))
        .line_height(px(17.))
        .text_color(widgets::text_color(TEXT))
        .child(content.to_string())
}

/// assistant 消息的动作行：回答时间 + 复制 Markdown 原文 + 渲染 / 原文切换。
fn assistant_actions(
    index: usize,
    content: &str,
    raw: bool,
    at: Option<i64>,
    cx: &Context<CsmanApp>,
) -> Div {
    let text = content.to_string();
    let mut row = div()
        .mt(px(4.))
        .flex()
        .items_center()
        .justify_end()
        .gap(px(4.));
    if let Some(at) = at {
        row = row.child(message_time(at));
    }
    row.child(
        widgets::small_button("copy", false)
            .id(("ai-copy", index))
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                this.hint = if *hovered {
                    t("ai.panel.copy_hint").to_string()
                } else {
                    String::new()
                };
                cx.notify();
            }))
            .on_click(cx.listener(move |this, _, _, cx| {
                let ok = crate::actions::copy_text(cx, &text);
                this.show_toast(
                    ok,
                    t(if ok {
                        "common.copied"
                    } else {
                        "ai.panel.copy_failed"
                    }),
                    cx,
                );
            })),
    )
    .child(
        widgets::small_button(if raw { "eye" } else { "code" }, false)
            .id(("ai-raw", index))
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                this.hint = if *hovered {
                    t(if raw {
                        "ai.panel.rendered_hint"
                    } else {
                        "ai.panel.raw_hint"
                    })
                    .to_string()
                } else {
                    String::new()
                };
                cx.notify();
            }))
            .on_click(cx.listener(move |this, _, _, cx| {
                if let Some(chat) = this.ai_chat.as_mut() {
                    if chat.raw_view.contains(&index) {
                        chat.raw_view.remove(&index);
                    } else {
                        chat.raw_view.insert(index);
                    }
                }
                cx.notify();
            })),
    )
}

/// 消息时间小字：本地 HH:MM:SS，灰显。
fn message_time(at: i64) -> Div {
    div()
        .text_size(px(10.))
        .line_height(px(14.))
        .text_color(widgets::text_color(MUTED))
        .child(format_message_time(at))
}

fn waiting_line() -> Div {
    div()
        .text_size(px(12.))
        .text_color(widgets::text_color(MUTED))
        .child(t("ai.panel.thinking"))
}

fn error_line(message: &str, cx: &Context<CsmanApp>) -> Stateful<Div> {
    let message = message.to_string();
    div()
        .id("ai-error-copy")
        .px(px(10.))
        .py(px(6.))
        .rounded(px(8.))
        .bg(color(DANGER_SOFT))
        .flex()
        .items_start()
        .gap(px(8.))
        .cursor_pointer()
        .hover(|style| style.bg(color(crate::theme::DANGER_HOVER)))
        // 点击整行即复制完整错误（错误文本通常含地址 / 模型名，便于贴给他人排查）
        .on_click(cx.listener({
            let value = message.clone();
            move |this, _, _, cx| {
                let ok = crate::actions::copy_text(cx, &value);
                this.show_toast(
                    ok,
                    t(if ok {
                        "common.copied"
                    } else {
                        "ai.panel.copy_failed"
                    }),
                    cx,
                );
            }
        }))
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .text_size(px(11.))
                .text_color(widgets::text_color(DANGER))
                .child(message.clone()),
        )
        .child(widgets::icon("copy", 13., 0.9))
}

// ---------- 输入区 ----------

/// Trae 式输入容器：输入框在内，底部一行左侧 Agent / Chat 模式切换、右侧发送（框内）。
fn input_bar(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> Div {
    let Some(input) = app.ai_chat.as_ref().and_then(|chat| chat.input.clone()) else {
        return div();
    };
    let busy = app.ai_chat.as_ref().map(|chat| chat.busy).unwrap_or(false);
    let mode = app.ai_mode();
    let (action_id, action_icon_name, fg, bg) = if busy {
        ("ai-stop", "circle-stop", DANGER, CARD)
    } else {
        ("ai-send", "arrow-up", ON_ACCENT, ACCENT)
    };
    div()
        .mx(px(12.))
        .mb(px(12.))
        .mt(px(4.))
        .flex_shrink_0()
        .flex()
        .flex_col()
        .bg(color(CARD))
        .border_1()
        .border_color(alpha(ACCENT, 0.25))
        .rounded(px(10.))
        .overflow_hidden()
        .child(input)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .px(px(6.))
                .pb(px(6.))
                .pt(px(2.))
                .child(mode_pill(mode, cx))
                .child(profile_pill(
                    CsmanApp::ai_profile_name(&app.config.active_ai_profile()),
                    cx,
                ))
                .child(div().flex_1())
                .child(
                    div()
                        .id(action_id)
                        .w(px(28.))
                        .h(px(28.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(8.))
                        .bg(color(bg))
                        .cursor_pointer()
                        .hover(|style| style.opacity(0.85))
                        .child(action_icon(action_icon_name, fg))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if this.ai_chat.as_ref().map(|chat| chat.busy).unwrap_or(false) {
                                this.stop_ai();
                            } else {
                                this.send_ai_message(cx);
                            }
                            cx.notify();
                        })),
                ),
        )
}

/// 模式切换 pill：显示当前模式（Agent / Chat），点击弹出切换菜单。
fn mode_pill(mode: AiMode, cx: &mut Context<CsmanApp>) -> impl IntoElement {
    let (icon_name, label, hint_key) = match mode {
        AiMode::Agent => (
            "sparkles",
            t("ai.panel.mode_agent"),
            "ai.panel.mode_agent_hint",
        ),
        AiMode::Chat => (
            "message-square",
            t("ai.panel.mode_chat"),
            "ai.panel.mode_chat_hint",
        ),
    };
    div()
        .id("ai-mode-pill")
        .flex()
        .items_center()
        .gap(px(4.))
        .h(px(24.))
        .px(px(7.))
        .rounded(px(7.))
        .cursor_pointer()
        .hover(|style| style.bg(color(CARD_HOVER)))
        .child(widgets::icon(icon_name, 12., 0.6))
        .child(
            div()
                .text_size(px(11.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(widgets::text_color(TEXT))
                .child(label),
        )
        .child(widgets::icon("chevron-down", 10., 0.4))
        .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
            this.hint = if *hovered {
                t(hint_key).to_string()
            } else {
                String::new()
            };
            cx.notify();
        }))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, event: &MouseDownEvent, _, cx| {
                this.open_menu(MenuKind::AiMode, 0, event.position.x, event.position.y);
                cx.notify();
            }),
        )
}

/// 配置切换 pill：显示当前 AI 配置名，点击弹出配置切换菜单。
fn profile_pill(name: String, cx: &mut Context<CsmanApp>) -> impl IntoElement {
    div()
        .id("ai-profile-pill")
        .flex()
        .items_center()
        .gap(px(4.))
        .h(px(24.))
        .px(px(7.))
        .rounded(px(7.))
        .cursor_pointer()
        .hover(|style| style.bg(color(CARD_HOVER)))
        .child(widgets::icon("settings", 12., 0.6))
        .child(
            div()
                .max_w(px(110.))
                .truncate()
                .text_size(px(11.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(widgets::text_color(TEXT))
                .child(name),
        )
        .child(widgets::icon("chevron-down", 10., 0.4))
        .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
            this.hint = if *hovered {
                t("ai.panel.profile_hint").to_string()
            } else {
                String::new()
            };
            cx.notify();
        }))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, event: &MouseDownEvent, _, cx| {
                this.open_menu(MenuKind::AiProfiles, 0, event.position.x, event.position.y);
                cx.notify();
            }),
        )
}

/// 按钮里的动作图标（自定义前景色，与 widgets::icon 不同）。
fn action_icon(name: &str, fg: impl Into<u32>) -> Div {
    div().w(px(16.)).h(px(16.)).child(
        svg()
            .path(crate::theme::icon_asset(name))
            .w(px(16.))
            .h(px(16.))
            .text_color(widgets::text_color(fg)),
    )
}
