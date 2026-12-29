//! 右侧 AI 助手面板：对话消息、流式输出与输入区。
//!
//! 面板独立于设置页渲染（仅主界面右列展开），会话状态在 `AiChat`；
//! API key 等敏感信息只在发送与设置页出现，这里只展示配置是否缺模型。

use gpui::{
    Context, Div, FontWeight, MouseButton, MouseDownEvent, ParentElement, SharedString, Stateful,
    Styled, div, prelude::*, px, svg,
};

use crate::app::{CsmanApp, MenuKind};
use crate::infra::ai::{AiConfig, AiMessage, AiMode, AiRole, format_message_time};
use crate::infra::i18n::{t, tf};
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
    let (body_view, jumps) = body(app, model_missing, cx);
    let hovered = app.ai_chat.as_ref().and_then(|chat| chat.question_hover);
    let has_content = app
        .ai_chat
        .as_ref()
        .map(|chat| !chat.messages.is_empty() || !chat.pending.is_empty())
        .unwrap_or(false);
    let mut area = div()
        .relative()
        .flex_1()
        .min_h(px(0.))
        .flex()
        .flex_col()
        .child(body_view);
    if !jumps.is_empty() {
        area = area.child(question_dots(&jumps, hovered, cx));
    }
    if has_content {
        area = area.child(scroll_bottom_button(width, cx));
    }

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
        .child(area)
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

fn body(
    app: &CsmanApp,
    model_missing: bool,
    cx: &Context<CsmanApp>,
) -> (Stateful<Div>, Vec<UserJump>) {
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
        return (area, Vec::new());
    };
    area = area.track_scroll(&chat.scroll);
    if let Some(error) = chat.error.as_ref() {
        area = area.child(error_line(error, cx));
    }
    if chat.messages.is_empty() && chat.pending.is_empty() {
        area = area.child(empty_state(model_missing));
        return (area, Vec::new());
    }
    let mut index = 0;
    while index < chat.messages.len() {
        let message = &chat.messages[index];
        match message.role {
            AiRole::User => {
                area = area.child(user_bubble(
                    &message.content,
                    index,
                    message.at,
                    app.ai_width,
                    cx,
                ));
                index += 1;
            }
            AiRole::Tool => {
                let start = index;
                let end = tool_run_end(&chat.messages, start);
                if end - start > 1 {
                    let default_open = tool_group_default_open(
                        chat.busy,
                        chat.pending.is_empty(),
                        end,
                        chat.messages.len(),
                    );
                    let open = chat
                        .tool_group_open
                        .get(&start)
                        .copied()
                        .unwrap_or(default_open);
                    area = area.child(tool_group(
                        &chat.messages[start..end],
                        start,
                        open,
                        default_open,
                        cx,
                    ));
                } else {
                    area = area.child(tool_block(
                        &message.content,
                        index,
                        message.expanded,
                        cx,
                    ));
                }
                index = end;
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
                index += 1;
            }
        }
    }
    if !chat.pending.is_empty() {
        // 流式接收中的回复不带动作按钮与时间（还没定稿）
        area = area.child(assistant_block(&chat.pending, None, false, None, cx));
    } else if chat.busy {
        area = area.child(waiting_line());
    }
    (
        area,
        collect_user_jumps(&chat.messages, chat.error.is_some()),
    )
}

const JUMP_DOT_LIMIT: usize = 20;

struct UserJump {
    /// 该用户消息在滚动区直接子元素中的下标。
    child: usize,
    /// 用户消息在 `chat.messages` 中的下标（悬停状态与元素 id 用）。
    message: usize,
    /// 折叠空白并截断后的提问预览。
    question: String,
}

/// 侧边提问跳转点的悬停预览：折叠换行/空白并限制长度，避免超长提问撑爆气泡。
fn question_preview(text: &str) -> String {
    let compact = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = compact.chars();
    let mut out: String = chars.by_ref().take(80).collect();
    if chars.next().is_some() {
        out.push('…');
    }
    out
}

/// 计算最近 20 个提问在滚动区直接子元素中的下标：
/// 错误行占一个子元素，连续工具调用合并成一组只占一个子元素。
fn collect_user_jumps(messages: &[AiMessage], has_error: bool) -> Vec<UserJump> {
    let mut child_ix = usize::from(has_error);
    let mut jumps = Vec::new();
    let mut index = 0;
    while index < messages.len() {
        let message = &messages[index];
        match message.role {
            AiRole::User => {
                jumps.push(UserJump {
                    child: child_ix,
                    message: index,
                    question: question_preview(&message.content),
                });
                child_ix += 1;
                index += 1;
            }
            AiRole::Tool => {
                child_ix += 1;
                index = tool_run_end(messages, index);
            }
            AiRole::Assistant => {
                child_ix += 1;
                index += 1;
            }
        }
    }
    if jumps.len() > JUMP_DOT_LIMIT {
        let drop = jumps.len() - JUMP_DOT_LIMIT;
        jumps.drain(..drop);
    }
    jumps
}

/// 消息区右侧边缘的提问跳转点：只展示最近 20 个提问，悬停预览问题，点击跳转。
fn question_dots(jumps: &[UserJump], hovered: Option<usize>, cx: &Context<CsmanApp>) -> Div {
    let mut col = div()
        .absolute()
        .right(px(4.))
        .top(px(0.))
        .bottom(px(0.))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(5.));
    for jump in jumps {
        let child = jump.child;
        let message = jump.message;
        let is_hovered = hovered == Some(message);
        let preview = jump.question.clone();
        let mut row = div()
            .id(("ai-jump", message))
            .relative()
            .w(px(8.))
            .h(px(8.))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                if let Some(chat) = this.ai_chat.as_mut() {
                    if *hovered {
                        chat.question_hover = Some(message);
                    } else if chat.question_hover == Some(message) {
                        chat.question_hover = None;
                    }
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _event: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    if let Some(chat) = this.ai_chat.as_ref() {
                        chat.scroll.scroll_to_top_of_item(child);
                    }
                    if let Some(chat) = this.ai_chat.as_mut() {
                        chat.question_hover = None;
                    }
                    cx.notify();
                }),
            )
            .child(
                div()
                    .w(px(5.))
                    .h(px(5.))
                    .rounded_full()
                    .bg(alpha(
                        if is_hovered { ACCENT } else { MUTED },
                        if is_hovered { 1.0 } else { 0.45 },
                    )),
            );
        if is_hovered {
            row = row.child(
                div()
                    .absolute()
                    .right(px(14.))
                    .top(px(-4.))
                    .w(px(220.))
                    .px(px(8.))
                    .py(px(5.))
                    .rounded(px(6.))
                    .bg(color(CARD))
                    .border_1()
                    .border_color(color(BORDER))
                    .text_size(px(11.))
                    .line_height(px(16.))
                    .text_color(widgets::text_color(TEXT))
                    .child(preview),
            );
        }
        col = col.child(row);
    }
    col
}

/// 浮在消息区底部居中的「回到底部」按钮（避开右下角的消息操作按钮与小点）。
fn scroll_bottom_button(panel_width: f32, cx: &Context<CsmanApp>) -> Stateful<Div> {
    const SIZE: f32 = 28.;
    div()
        .id("ai-scroll-bottom")
        .absolute()
        .left(px((panel_width - SIZE).max(0.) / 2.))
        .bottom(px(12.))
        .w(px(SIZE))
        .h(px(SIZE))
        .rounded_full()
        .bg(color(CARD))
        .border_1()
        .border_color(color(BORDER))
        .cursor_pointer()
        .hover(|style| style.bg(color(CARD_HOVER)))
        .flex()
        .items_center()
        .justify_center()
        .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
            this.hint = if *hovered {
                t("ai.panel.scroll_bottom_hint").to_string()
            } else {
                String::new()
            };
            cx.notify();
        }))
        .on_click(cx.listener(|this, _, _, cx| {
            if let Some(chat) = this.ai_chat.as_ref() {
                chat.scroll.scroll_to_bottom();
            }
            cx.notify();
        }))
        .child(widgets::icon("chevron-down", 14., 0.7))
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

fn user_bubble(
    content: &str,
    index: usize,
    at: Option<i64>,
    panel_width: f32,
    cx: &Context<CsmanApp>,
) -> Div {
    let text = content.to_string();
    let mut meta = div().flex().items_center().gap(px(4.));
    if let Some(at) = at {
        meta = meta.child(message_time(at));
    }
    meta = meta.child(
        inline_icon_button("copy")
            .id(("ai-user-copy", index))
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                this.hint = if *hovered {
                    t("ai.panel.copy_user_hint").to_string()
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
    );
    meta = meta.child(
        inline_icon_button("git-branch")
            .id(("ai-user-fork", index))
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                this.hint = if *hovered {
                    t("ai.panel.fork_hint").to_string()
                } else {
                    String::new()
                };
                cx.notify();
            }))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.fork_ai_session_from(index, cx);
                cx.notify();
            })),
    );
    div()
        .flex()
        .flex_col()
        .items_end()
        .gap(px(2.))
        .child(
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
        )
        .child(meta)
}

/// 工具块标题中可直接复制的命令：shell 命令去掉展示用的 `$ ` 前缀。
fn tool_command(header: &str) -> &str {
    header.strip_prefix("$ ").unwrap_or(header)
}

/// 20×20 行内图标小按钮（复制、分叉、工具命令/输出复制共用）。
fn inline_icon_button(name: &'static str) -> Div {
    div()
        .w(px(20.))
        .h(px(20.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(5.))
        .cursor_pointer()
        .hover(|style| style.bg(color(CARD_HOVER)))
        .child(widgets::icon(name, 12., 0.65))
}

/// 工具调用记录：等宽代码块样式，首行是命令 / 路径，其后是输出。
/// 输出到达时展开，完成后收起只留头部；点击头部可再展开 / 收起。
fn tool_block(content: &str, index: usize, expanded: bool, cx: &Context<CsmanApp>) -> Div {
    let mut lines = content.splitn(2, '\n');
    let header = lines.next().unwrap_or_default();
    let rest = lines.next().unwrap_or_default();
    let command = tool_command(header).to_string();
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
                            .flex_1()
                            .min_w(px(0.))
                            .truncate()
                            .font_family(crate::ui::markdown::mono_family())
                            .text_size(px(11.))
                            .line_height(px(16.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(widgets::text_color(TEXT))
                            .child(header.to_string()),
                    )
                    // 点复制只复制命令本身（顺手不让父级展开/收起）
                    .child(
                        inline_icon_button("copy")
                            .id(("ai-tool-copy", index))
                            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                                this.hint = if *hovered {
                                    t("ai.panel.copy_command_hint").to_string()
                                } else {
                                    String::new()
                                };
                                cx.notify();
                            }))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _event: &MouseDownEvent, _, cx| {
                                    cx.stop_propagation();
                                    let ok = crate::actions::copy_text(cx, &command);
                                    this.show_toast(
                                        ok,
                                        t(if ok {
                                            "common.copied"
                                        } else {
                                            "ai.panel.copy_failed"
                                        }),
                                        cx,
                                    );
                                }),
                            ),
                    ),
            )
            .when(expanded && !rest.is_empty(), |block| {
                let output = rest.to_string();
                block.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .font_family(crate::ui::markdown::mono_family())
                                .text_size(px(11.))
                                .line_height(px(16.))
                                .text_color(widgets::text_color(MUTED))
                                .child(rest.to_string()),
                        )
                        .child(
                            div().flex().justify_end().child(
                                inline_icon_button("copy")
                                    .id(("ai-tool-out-copy", index))
                                    .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                                        this.hint = if *hovered {
                                            t("ai.panel.copy_output_hint").to_string()
                                        } else {
                                            String::new()
                                        };
                                        cx.notify();
                                    }))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(
                                            move |this, _event: &MouseDownEvent, _, cx| {
                                                cx.stop_propagation();
                                                let ok = crate::actions::copy_text(cx, &output);
                                                this.show_toast(
                                                    ok,
                                                    t(if ok {
                                                        "common.copied"
                                                    } else {
                                                        "ai.panel.copy_failed"
                                                    }),
                                                    cx,
                                                );
                                            },
                                        ),
                                    ),
                            ),
                        ),
                )
            }),
    )
}

/// 从 start 起连续工具消息的结束下标（不含）；用于把连续多条工具调用并成一组。
fn tool_run_end(messages: &[AiMessage], start: usize) -> usize {
    let mut end = start + 1;
    while end < messages.len() && messages[end].role == AiRole::Tool {
        end += 1;
    }
    end
}

/// 连续工具组未手动覆盖时的默认展开：仅进行中的末尾工具组展开，
/// 一轮结束（有后续消息或已经开始输出回答）后默认收起。
fn tool_group_default_open(
    busy: bool,
    pending_empty: bool,
    group_end: usize,
    total: usize,
) -> bool {
    busy && pending_empty && group_end == total
}

/// 连续多条工具调用：组头显示步数可整组收起/展开，子块保留各自折叠态与复制按钮。
fn tool_group(
    messages: &[AiMessage],
    start: usize,
    open: bool,
    default_open: bool,
    cx: &Context<CsmanApp>,
) -> Div {
    let chevron = if open {
        "chevron-down"
    } else {
        "chevron-right"
    };
    let summary = tf(
        "ai.panel.tool_group_summary",
        &[("count", &messages.len().to_string())],
    );
    let mut group = div().w_full().flex().flex_col().gap(px(4.)).child(
        div()
            .id(SharedString::from(format!("ai-tool-group-{start}")))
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
            .items_center()
            .gap(px(6.))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |app, _event: &MouseDownEvent, _, cx| {
                    app.toggle_ai_tool_group(start, default_open);
                    cx.notify();
                }),
            )
            .child(widgets::icon("terminal", 12., 0.7))
            .child(widgets::icon(chevron, 10., 0.45))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .truncate()
                    .text_size(px(11.))
                    .line_height(px(16.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(widgets::text_color(TEXT))
                    .child(summary),
            ),
    );
    if open {
        let mut children = div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .pl(px(6.))
            .border_l_1()
            .border_color(color(BORDER));
        for (offset, message) in messages.iter().enumerate() {
            children = children.child(tool_block(
                &message.content,
                start + offset,
                message.expanded,
                cx,
            ));
        }
        group = group.child(children);
    }
    group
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

#[cfg(test)]
mod tests {
    use super::{
        collect_user_jumps, question_preview, tool_command, tool_group_default_open, tool_run_end,
    };
    use crate::infra::ai::{AiMessage, AiRole};

    fn message(role: AiRole) -> AiMessage {
        AiMessage {
            role,
            content: String::new(),
            at: None,
            expanded: false,
        }
    }

    fn text_message(role: AiRole, content: &str) -> AiMessage {
        AiMessage {
            role,
            content: content.to_string(),
            at: None,
            expanded: false,
        }
    }

    #[test]
    fn tool_command_strips_shell_prompt_prefix() {
        assert_eq!(
            tool_command("$ csman-cli setting set language zh-CN"),
            "csman-cli setting set language zh-CN"
        );
        assert_eq!(tool_command("list_dir ."), "list_dir .");
        assert_eq!(tool_command("read_file README.md"), "read_file README.md");
        assert_eq!(tool_command("$ "), "");
    }

    #[test]
    fn consecutive_tool_messages_form_one_run() {
        let messages = vec![
            message(AiRole::User),
            message(AiRole::Tool),
            message(AiRole::Tool),
            message(AiRole::Tool),
            message(AiRole::Assistant),
            message(AiRole::Tool),
        ];
        assert_eq!(tool_run_end(&messages, 1), 4);
        // 单条工具消息不并组
        assert_eq!(tool_run_end(&messages, 5), 6);
    }

    #[test]
    fn running_tail_group_opens_and_finished_group_collapses() {
        // 进行中的末尾工具组默认展开
        assert!(tool_group_default_open(true, true, 4, 4));
        // 已开始输出回答或已有后续消息 → 默认收起
        assert!(!tool_group_default_open(true, false, 4, 4));
        assert!(!tool_group_default_open(true, true, 4, 5));
        // 请求结束后的历史会话默认收起
        assert!(!tool_group_default_open(false, true, 4, 4));
    }

    #[test]
    fn question_preview_collapses_whitespace_and_truncates() {
        assert_eq!(question_preview("  你好\n  世界\t！ "), "你好 世界 ！");
        let long = "问".repeat(100);
        let preview = question_preview(&long);
        assert_eq!(preview.chars().count(), 81);
        assert!(preview.ends_with('…'));
    }

    #[test]
    fn user_jumps_map_to_scroll_child_indices() {
        let messages = vec![
            text_message(AiRole::User, "第一个问题"),
            message(AiRole::Tool),
            message(AiRole::Tool),
            message(AiRole::Assistant),
            text_message(AiRole::User, "第二个问题"),
        ];
        let jumps = collect_user_jumps(&messages, false);
        assert_eq!(jumps.len(), 2);
        assert_eq!((jumps[0].child, jumps[0].message), (0, 0));
        // 两条连续工具消息并成一组只占一个子元素：0=user, 1=tool组, 2=assistant, 3=user
        assert_eq!((jumps[1].child, jumps[1].message), (3, 4));

        let with_error = collect_user_jumps(&messages, true);
        assert_eq!((with_error[0].child, with_error[1].child), (1, 4));
    }

    #[test]
    fn user_jumps_keep_only_latest_twenty_questions() {
        let messages: Vec<AiMessage> = (0..25)
            .map(|i| text_message(AiRole::User, &format!("问题 {i}")))
            .collect();
        let jumps = collect_user_jumps(&messages, false);
        assert_eq!(jumps.len(), 20);
        assert_eq!((jumps[0].child, jumps[0].message), (5, 5));
        assert_eq!((jumps[19].child, jumps[19].message), (24, 24));
    }
}
