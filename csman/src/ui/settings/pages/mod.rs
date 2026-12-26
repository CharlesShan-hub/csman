//! 设置页分发与各页共用的小部件。

mod about;
mod ai;
mod appearance;
mod backup;
mod command;
mod connections;
mod editors;
mod groups;
mod logo;
mod row_actions;
mod storage;

use gpui::{Context, Div, FontWeight, ParentElement, Styled, div, prelude::*, px};

use crate::app::{CsmanApp, Overlay};
use crate::theme::{BORDER, CARD, CARD_HOVER, MUTED, TEXT, color};
use crate::ui::widgets;

pub fn render(index: usize, app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> Div {
    match index {
        0 => connections::render(app, cx),
        1 => editors::render(app, cx),
        2 => row_actions::render(app, cx),
        3 => groups::render(app, cx),
        4 => appearance::render(app, cx),
        5 => logo::render(app, cx),
        6 => command::render(app, cx),
        7 => backup::render(app, cx),
        8 => storage::render(app, cx),
        9 => ai::render(app, cx),
        _ => about::render(app, cx),
    }
}

pub fn page(title: &str, subtitle: &str) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .mb(px(10.))
        .child(
            div()
                .text_size(px(15.))
                .font_weight(FontWeight::BOLD)
                .text_color(widgets::text_color(TEXT))
                .child(title.to_string()),
        )
        .child(
            div()
                .text_size(px(11.))
                .text_color(widgets::text_color(MUTED))
                .child(subtitle.to_string()),
        )
}

pub fn head(
    title: &str,
    subtitle: &str,
    count: Option<usize>,
    add: Option<Overlay>,
    cx: &mut Context<CsmanApp>,
) -> Div {
    let mut row = div().flex().items_center().gap(px(6.)).child(
        div()
            .text_size(px(15.))
            .font_weight(FontWeight::BOLD)
            .text_color(widgets::text_color(TEXT))
            .child(title.to_string()),
    );
    if let Some(count) = count {
        row = row.child(
            div()
                .text_size(px(11.))
                .text_color(widgets::text_color(MUTED))
                .child(count.to_string()),
        );
    }
    row = row.child(div().flex_1());
    if let Some(overlay) = add {
        let id = match overlay {
            Overlay::Connection(_) => "settings-add-connection",
            Overlay::Editor(_) => "settings-add-editor",
            _ => "settings-add-item",
        };
        row = row.child(
            div()
                .id(id)
                .w(px(28.))
                .h(px(28.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(7.))
                .border_1()
                .border_color(color(BORDER))
                .cursor_pointer()
                .hover(|style| style.bg(color(CARD_HOVER)))
                .child(widgets::icon("plus", 15., 0.65))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.open_overlay(overlay);
                    cx.notify();
                })),
        );
    }
    div().mb(px(4.)).child(row).child(
        div()
            .mt(px(2.))
            .text_size(px(11.))
            .text_color(widgets::text_color(MUTED))
            .child(subtitle.to_string()),
    )
}

pub fn card() -> Div {
    div()
        .px(px(12.))
        .py(px(8.))
        .mb(px(5.))
        .rounded(px(10.))
        .border_1()
        .border_color(color(BORDER))
        .bg(color(CARD))
}

pub fn tool(icon_name: &'static str, danger: bool) -> Div {
    let hover = if danger {
        crate::theme::DANGER_SOFT
    } else {
        CARD_HOVER
    };
    div()
        .w(px(26.))
        .h(px(24.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(7.))
        .cursor_pointer()
        .hover(move |style| style.bg(color(hover)))
        .child(widgets::icon(
            icon_name,
            13.,
            if danger { 0.9 } else { 0.65 },
        ))
}

pub fn empty_line(text: &str) -> Div {
    div()
        .py(px(14.))
        .text_size(px(12.))
        .text_color(widgets::text_color(MUTED))
        .child(text.to_string())
}

pub fn section_label(text: &str) -> Div {
    div()
        .mt(px(8.))
        .mb(px(4.))
        .text_size(px(12.))
        .font_weight(FontWeight::BOLD)
        .text_color(widgets::text_color(TEXT))
        .child(text.to_string())
}
