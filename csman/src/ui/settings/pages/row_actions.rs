//! 设置 · 行内操作：选择资源行尾显示哪些动作，并调整顺序。

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use gpui::{
    Context, Div, FontWeight, ParentElement, Styled, Window, div, prelude::*, px,
};

use super::{card, section_label};
use crate::app::{ConfirmKind, CsmanApp, Overlay};
use crate::row_actions::{self, GROUPS};
use crate::theme::{
    ACCENT, ADD, ADD_SOFT, CARD, DANGER, MUTED, SELECTED, TEXT, alpha, color,
};
use crate::ui::widgets;

pub fn render(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> Div {
    let mut page = div().flex().flex_col().child(
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .mb(px(4.))
            .child(
                div()
                    .text_size(px(15.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(widgets::text_color(TEXT))
                    .child("行内操作"),
            )
            .child(div().flex_1())
            .child(
                div()
                    .id("reset-row-actions")
                    .h(px(26.))
                    .px(px(10.))
                    .flex()
                    .items_center()
                    .rounded(px(7.))
                    .border_1()
                    .border_color(color(crate::theme::BORDER))
                    .cursor_pointer()
                    .hover(|style| style.bg(color(crate::theme::CARD_HOVER)))
                    .text_size(px(11.))
                    .text_color(widgets::text_color(MUTED))
                    .child("恢复默认")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.open_overlay(Overlay::Confirm(ConfirmKind::ResetRowActions));
                        cx.notify();
                    })),
            ),
    );
    page = page.child(
        div()
            .mb(px(10.))
            .text_size(px(11.))
            .text_color(widgets::text_color(MUTED))
            .child("勾选 = 直接显示在行尾；不勾 = 收进「…」菜单。拖动行可调整先后顺序，改动立即生效"),
    );

    for (kind, title) in GROUPS {
        let actions = row_actions::ordered(&app.config, kind);
        let mut group = div().flex().flex_col().child(section_label(title));
        let mut rows = div().flex().flex_col();
        for action in actions.iter() {
            let on = app.config.row_action_on(kind, action.id, action.default_inline);
            let key_on = on;
            let kind_static = kind;
            let action_static = action.id;
            let mut row = div()
                .id(("row", stable_id(kind, action.id)))
                .h(px(34.))
                .flex()
                .items_center()
                .gap(px(9.))
                .rounded(px(5.))
                .cursor_pointer()
                .child(
                    div()
                        .id(("row-on", stable_id(kind, action.id)))
                        .cursor_pointer()
                        .child(widgets::checkbox(on))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.config.set_row_action(kind_static, action_static, !key_on);
                            this.persist_config();
                            cx.notify();
                        })),
                )
                .child(widgets::icon(action.icon, 14., if on { 0.8 } else { 0.45 }))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .truncate()
                        .text_size(px(12.))
                        .text_color(widgets::text_color(if action.danger { DANGER } else { TEXT }))
                        .child(action.label),
                )
                .child(
                    div()
                        .h(px(18.))
                        .px(px(7.))
                        .flex()
                        .items_center()
                        .rounded(px(99.))
                        .bg(color(if on { ADD_SOFT } else { crate::theme::CARD_HOVER }))
                        .text_size(px(10.))
                        .text_color(widgets::text_color(if on { ADD } else { MUTED }))
                        .child(if on { "行尾" } else { "菜单" }),
                )
                .child(drag_handle())
                .on_drag(
                    DragAction {
                        kind,
                        id: action.id,
                        label: action.label,
                    },
                    |drag, _, _, cx| cx.new(|_| DragGhost { label: drag.label }),
                )
                .on_drop(cx.listener(move |this, dragged: &DragAction, _window, cx| {
                    if dragged.kind == kind_static {
                        this.reorder_action(kind_static, dragged.id, action_static);
                        cx.notify();
                    }
                }));
            if action.accent && on {
                row = row.border_1().border_color(alpha(ACCENT, 0.12)).bg(alpha(SELECTED, 0.25));
            }
            rows = rows.child(row);
        }
        group = group.child(card().flex().flex_col().child(rows));
        page = page.child(group);
    }
    page
}

fn stable_id(kind: &str, action: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    (kind, action).hash(&mut hasher);
    hasher.finish()
}

/// 拖拽时携带的数据。
struct DragAction {
    kind: &'static str,
    id: &'static str,
    label: &'static str,
}

/// 跟随鼠标的拖拽预览。
struct DragGhost {
    label: &'static str,
}

impl Render for DragGhost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .h(px(30.))
            .px(px(12.))
            .flex()
            .items_center()
            .gap(px(6.))
            .rounded(px(8.))
            .border_1()
            .border_color(alpha(ACCENT, 0.5))
            .bg(color(CARD))
            .text_size(px(12.))
            .text_color(widgets::text_color(TEXT))
            .child(self.label)
    }
}

/// 行尾的六点拖拽把手。
fn drag_handle() -> Div {
    let dot = || div().w(px(3.)).h(px(3.)).rounded(px(99.)).bg(alpha(MUTED, 0.7));
    div()
        .w(px(16.))
        .h(px(22.))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(2.))
        .child(div().flex().gap(px(2.)).child(dot()).child(dot()))
        .child(div().flex().gap(px(2.)).child(dot()).child(dot()))
        .child(div().flex().gap(px(2.)).child(dot()).child(dot()))
}
