//! 设置 · 界面：外观模式与主题配色。

use gpui::{Context, Div, FontWeight, ParentElement, Styled, div, prelude::*, px};

use crate::app::CsmanApp;
use crate::theme::{
    self, ACCENT, ACCENT_DEEP, BORDER, CARD, CARD_HOVER, MUTED, ON_ACCENT, SELECTED, TEXT, color,
};
use crate::ui::widgets;

pub fn render(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> Div {
    let current_theme = app.config.theme_name();
    let appearance = app.config.appearance();
    let is_light = theme::palette(&current_theme).mode == "light";

    let mut page = div().flex().flex_col().child(super::page(
        "界面",
        "深色 / 浅色 / 跟随系统，点击后立即生效并保存到 config.yaml",
    ));

    // 外观模式
    page = page.child(
        div()
            .mb(px(4.))
            .text_size(px(12.))
            .font_weight(FontWeight::BOLD)
            .text_color(widgets::text_color(TEXT))
            .child("外观模式"),
    );
    let mut segmented = div()
        .h(px(36.))
        .mb(px(14.))
        .p(px(3.))
        .flex()
        .items_center()
        .gap(px(2.))
        .rounded(px(9.))
        .bg(color(CARD));
    for (key, label) in [("dark", "深色"), ("light", "浅色"), ("system", "跟随系统")] {
        let selected = appearance == key;
        let selected_bg = if is_light { SELECTED } else { ACCENT_DEEP };
        let selected_fg = if is_light { TEXT } else { ON_ACCENT };
        let mut item = div()
            .id(("appearance-mode", widgets::hash_id("appearance-mode", key)))
            .flex_1()
            .h(px(30.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(7.))
            .cursor_pointer()
            .hover(|style| style.bg(color(CARD_HOVER)))
            .text_size(px(12.))
            .font_weight(FontWeight::MEDIUM)
            .child(label);
        if selected {
            item = item
                .bg(color(selected_bg))
                .text_color(widgets::text_color(selected_fg));
        } else {
            item = item.text_color(widgets::text_color(TEXT));
        }
        segmented = segmented.child(item.on_click(cx.listener(move |this, _, _, cx| {
            this.apply_appearance(key);
            cx.notify();
        })));
    }
    page = page.child(segmented);

    for (mode, title) in [("dark", "深色主题"), ("light", "浅色主题")] {
        page = page.child(
            div()
                .mb(px(6.))
                .text_size(px(12.))
                .font_weight(FontWeight::BOLD)
                .text_color(widgets::text_color(MUTED))
                .child(title),
        );
        let palettes: Vec<theme::ThemePalette> = theme::palettes()
            .iter()
            .copied()
            .filter(|p| p.mode == mode)
            .collect();
        let mut rows = div().flex().flex_col().gap(px(6.)).mb(px(10.));
        for chunk in palettes.chunks(2) {
            let mut row = div().flex().gap(px(6.));
            for palette in chunk {
                row = row.child(theme_card(app, *palette, cx));
            }
            if chunk.len() == 1 {
                row = row.child(div().flex_1());
            }
            rows = rows.child(row);
        }
        page = page.child(rows);
    }
    page
}

fn theme_card(
    app: &CsmanApp,
    palette: theme::ThemePalette,
    cx: &mut Context<CsmanApp>,
) -> impl IntoElement {
    let selected = app.config.theme_name() == palette.name;
    let name = palette.name;
    let mode = palette.mode;
    let border = if selected { ACCENT } else { BORDER };

    let preview = div()
        .h(px(50.))
        .mb(px(6.))
        .p(px(6.))
        .flex()
        .gap(px(5.))
        .rounded(px(8.))
        .border_1()
        .border_color(color(palette.border))
        .bg(color(palette.bg))
        .child(div().w(px(38.)).h_full().rounded(px(5.)).bg(color(palette.sidebar)))
        .child(
            div()
                .flex_1()
                .h_full()
                .px(px(8.))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(5.))
                .rounded(px(5.))
                .bg(color(palette.card))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(widgets::text_color(palette.text))
                                .child("Aa"),
                        )
                        .child(div().w(px(14.)).h(px(3.)).rounded(px(2.)).bg(color(palette.muted)))
                        .child(div().w(px(10.)).h(px(6.)).rounded(px(3.)).bg(color(palette.selected))),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(3.))
                        .child(div().w(px(5.)).h(px(5.)).rounded(px(99.)).bg(color(palette.card_hover)))
                        .child(div().w(px(9.)).h(px(5.)).rounded(px(2.)).bg(color(palette.accent_hover)))
                        .child(div().w(px(18.)).h(px(7.)).rounded(px(4.)).bg(color(palette.accent))),
                ),
        );

    let foot = div()
        .flex()
        .items_center()
        .gap(px(6.))
        .child(
            div()
                .flex_1()
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(widgets::text_color(TEXT))
                .child(name),
        )
        .when(selected, |el| {
            el.child(
                div()
                    .text_size(px(11.))
                    .text_color(widgets::text_color(ACCENT))
                    .child("当前"),
            )
        });

    div()
        .id(("theme", widgets::hash_id("theme", name)))
        .flex_1()
        .min_w(px(0.))
        .p(px(8.))
        .rounded(px(10.))
        .border_2()
        .border_color(color(border))
        .bg(color(CARD))
        .cursor_pointer()
        .hover(|style| style.bg(color(CARD_HOVER)))
        .child(preview)
        .child(foot)
        .on_click(cx.listener(move |this, _, _, cx| {
            this.apply_theme(name, mode);
            cx.notify();
        }))
}
