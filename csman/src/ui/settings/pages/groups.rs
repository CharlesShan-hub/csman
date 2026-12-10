//! 设置 · 分组：调整项目分组在侧栏的显示顺序。

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use gpui::{Context, Div, FontWeight, ParentElement, Stateful, Styled, div, prelude::*, px};

use super::{card, empty_line};
use crate::app::CsmanApp;
use crate::theme::{MUTED, TEXT};
use crate::ui::widgets;

pub fn render(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> Div {
    let page = div()
        .flex()
        .flex_col()
        .child(
            div()
                .text_size(px(15.))
                .font_weight(FontWeight::BOLD)
                .text_color(widgets::text_color(TEXT))
                .child("分组"),
        )
        .child(
            div()
                .mb(px(10.))
                .text_size(px(11.))
                .text_color(widgets::text_color(MUTED))
                .child("拖动行调整分组在侧栏的先后顺序（放到目标行上 = 移到它之前），改动立即生效"),
        );

    let groups = app.group_order();
    if groups.is_empty() {
        return page.child(empty_line("还没有分组：在添加或编辑项目时填写「分组」即可创建"));
    }

    let mut rows = div().flex().flex_col();
    for group in groups.iter() {
        rows = rows.child(group_row(group.clone(), cx));
    }
    page.child(card().flex().flex_col().child(rows))
}

fn stable_id(group: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    group.hash(&mut hasher);
    hasher.finish()
}

fn group_row(group: String, cx: &mut Context<CsmanApp>) -> Stateful<Div> {
    div()
        .id(("group-row", stable_id(&group)))
        .h(px(34.))
        .flex()
        .items_center()
        .gap(px(9.))
        .rounded(px(5.))
        .child(widgets::icon("folder", 14., 0.55))
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .truncate()
                .text_size(px(12.))
                .text_color(widgets::text_color(TEXT))
                .child(group.clone()),
        )
        .child(widgets::drag_handle())
        .on_drag(
            DragGroup {
                name: group.clone(),
            },
            |drag, _, _, cx| {
                cx.new(|_| widgets::DragGhost {
                    label: drag.name.clone().into(),
                })
            },
        )
        .on_drop(cx.listener(move |this, dragged: &DragGroup, _window, cx| {
            if dragged.name != group {
                this.reorder_group(&dragged.name, &group);
                cx.notify();
            }
        }))
}

/// 拖拽时携带的数据：被拖动分组的名称。
struct DragGroup {
    name: String,
}
