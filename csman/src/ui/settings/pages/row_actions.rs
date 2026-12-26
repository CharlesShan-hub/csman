//! 设置 · 行内操作：选择资源行尾显示哪些动作，并调整顺序。

use gpui::{Context, Div, FontWeight, ParentElement, Styled, div, prelude::*, px};

use super::{card, section_label};
use crate::app::{ConfirmKind, CsmanApp, Overlay};
use crate::infra::i18n::t;
use crate::theme::{ACCENT, ADD, ADD_SOFT, DANGER, MUTED, SELECTED, TEXT, alpha, color};
use crate::ui::row_actions::{self, GROUPS};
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
                    .child(t("settings.row_actions.title")),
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
                    .child(t("settings.row_actions.reset_default"))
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
            .child(t("settings.row_actions.desc")),
    );

    for (kind, title) in GROUPS {
        let actions = row_actions::ordered(&app.config, kind);
        let mut group = div().flex().flex_col().child(section_label(title));
        let mut rows = div().flex().flex_col();
        for action in actions.iter() {
            let on = app
                .config
                .row_action_on(kind, action.id, action.default_inline);
            let key_on = on;
            let kind_static = kind;
            let action_static = action.id;
            let mut row = div()
                .id(("row", widgets::hash_id("row", &(kind, action.id))))
                .h(px(34.))
                .flex()
                .items_center()
                .gap(px(9.))
                .rounded(px(5.))
                .cursor_pointer()
                .child(
                    div()
                        .id(("row-on", widgets::hash_id("row-on", &(kind, action.id))))
                        .cursor_pointer()
                        .child(widgets::checkbox(on))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.config
                                .set_row_action(kind_static, action_static, !key_on);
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
                        .text_color(widgets::text_color(if action.danger {
                            DANGER
                        } else {
                            TEXT
                        }))
                        .child(action.label),
                )
                .child(
                    div()
                        .h(px(18.))
                        .px(px(7.))
                        .flex()
                        .items_center()
                        .rounded(px(99.))
                        .bg(color(if on {
                            ADD_SOFT
                        } else {
                            crate::theme::CARD_HOVER
                        }))
                        .text_size(px(10.))
                        .text_color(widgets::text_color(if on { ADD } else { MUTED }))
                        .child(if on {
                            t("settings.row_actions.position_inline")
                        } else {
                            t("settings.row_actions.position_menu")
                        }),
                )
                .child(widgets::drag_handle())
                .on_drag(
                    DragAction {
                        kind,
                        id: action.id,
                        label: action.label,
                    },
                    |drag, _, _, cx| {
                        cx.new(|_| widgets::DragGhost {
                            label: drag.label.into(),
                        })
                    },
                )
                .on_drop(cx.listener(move |this, dragged: &DragAction, _window, cx| {
                    if dragged.kind == kind_static {
                        this.reorder_action(kind_static, dragged.id, action_static);
                        cx.notify();
                    }
                }));
            if action.accent && on {
                row = row
                    .border_1()
                    .border_color(alpha(ACCENT, 0.12))
                    .bg(alpha(SELECTED, 0.25));
            }
            rows = rows.child(row);
        }
        group = group.child(card().flex().flex_col().child(rows));
        page = page.child(group);
    }
    page
}

/// 拖拽时携带的数据。
struct DragAction {
    kind: &'static str,
    id: &'static str,
    label: &'static str,
}
