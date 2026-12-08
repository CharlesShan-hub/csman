//! 设置 · 分组：调整项目分组在侧栏的显示顺序。

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use gpui::{
    Context, Div, FontWeight, ParentElement, Stateful, Styled, div, percentage, prelude::*, px,
    svg, Transformation,
};

use super::{card, empty_line};
use crate::app::CsmanApp;
use crate::theme::{BORDER, CARD_HOVER, MUTED, TEXT, color};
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
                .child("调整分组在侧栏的先后顺序，「未分组」始终排在最后，改动立即生效"),
        );

    let groups = app.group_order();
    if groups.is_empty() {
        return page.child(empty_line("还没有分组：在添加或编辑项目时填写「分组」即可创建"));
    }

    let mut rows = div().flex().flex_col();
    let total = groups.len();
    for (index, group) in groups.iter().enumerate() {
        rows = rows.child(group_row(group, index, total, cx));
    }
    page.child(card().flex().flex_col().child(rows))
}

fn stable_id(group: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    group.hash(&mut hasher);
    hasher.finish()
}

fn group_row(group: &str, index: usize, total: usize, cx: &mut Context<CsmanApp>) -> Div {
    div()
        .h(px(34.))
        .flex()
        .items_center()
        .gap(px(9.))
        .child(widgets::icon("folder", 14., 0.55))
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .truncate()
                .text_size(px(12.))
                .text_color(widgets::text_color(TEXT))
                .child(group.to_string()),
        )
        .child(arrow_button("group-up", group, index > 0, true, cx))
        .child(arrow_button("group-down", group, index + 1 < total, false, cx))
}

/// 上 / 下移动按钮；不可用时只显示变暗的箭头。
fn arrow_button(
    id: &'static str,
    group: &str,
    enabled: bool,
    up: bool,
    cx: &mut Context<CsmanApp>,
) -> Stateful<Div> {
    let name = group.to_string();
    let direction = if up { "up" } else { "down" };
    let mut el = div()
        .id((id, stable_id(group)))
        .w(px(24.))
        .h(px(24.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.))
        .border_1()
        .border_color(color(BORDER));
    if enabled {
        el = el
            .cursor_pointer()
            .hover(|style| style.bg(color(CARD_HOVER)))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.move_group(&name, direction);
                cx.notify();
            }));
    }
    el.child(chevron(up))
}

/// chevron-down 旋转 180° 当上箭头（图标库里没有现成的 chevron-up）。
fn chevron(up: bool) -> Div {
    div()
        .w(px(13.))
        .h(px(13.))
        .flex_shrink_0()
        .child(
            svg()
                .path(crate::theme::icon_asset("chevron-down"))
                .w(px(13.))
                .h(px(13.))
                .text_color(widgets::text_color(MUTED))
                .with_transformation(Transformation::rotate(percentage(if up {
                    0.5
                } else {
                    0.0
                }))),
        )
}
