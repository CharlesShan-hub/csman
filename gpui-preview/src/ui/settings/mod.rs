//! 设置面板外壳：左侧导航 + 可滚动内容区。

mod pages;

use gpui::{Context, Div, FontWeight, ParentElement, Styled, div, prelude::*, px};

use crate::app::{CsmanApp, SETTINGS_PAGES};
use crate::theme::{
    ACCENT, BG, BORDER, CARD_HOVER, MUTED, SELECTED, SIDEBAR, TEXT, alpha, color,
};
use crate::ui::widgets;

const PAGE_ICONS: [&str; 9] = [
    "cable",
    "square-code",
    "layers",
    "folder",
    "palette",
    "heart",
    "terminal",
    "package",
    "info",
];

pub fn render(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> Div {
    let active = app
        .settings
        .as_ref()
        .map(|state| state.active)
        .unwrap_or(0);

    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(color(BG))
        .child(
            div()
                .w(px(780.))
                .h(px(660.))
                .flex()
                .rounded(px(14.))
                .border_1()
                .border_color(alpha(ACCENT, 0.18))
                .overflow_hidden()
                .bg(color(BG))
                .child(nav(active, cx))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .h_full()
                        .pl(px(14.))
                        .pr(px(10.))
                        .pt(px(10.))
                        .child(
                            div()
                                .id("settings-scroll")
                                .size_full()
                                .overflow_y_scroll()
                                .pb(px(14.))
                                .child(pages::render(active, app, cx)),
                        ),
                ),
        )
}

fn nav(active: usize, cx: &mut Context<CsmanApp>) -> Div {
    let mut list = div().flex().flex_col().gap(px(3.)).px(px(8.)).pt(px(12.));
    for (index, page) in SETTINGS_PAGES.iter().enumerate() {
        let selected = index == active;
        let mut item = div()
            .id(("settings-nav", index))
            .h(px(34.))
            .px(px(9.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(px(8.))
            .cursor_pointer()
            .hover(|style| style.bg(color(CARD_HOVER)))
            .child(widgets::icon(PAGE_ICONS[index], 14., if selected { 0.95 } else { 0.55 }))
            .child(
                div()
                    .text_size(px(12.))
                    .font_weight(if selected {
                        FontWeight::MEDIUM
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(widgets::text_color(if selected { TEXT } else { MUTED }))
                    .child(*page),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                if let Some(state) = this.settings.as_mut() {
                    state.active = index;
                }
                cx.notify();
            }));
        if selected {
            item = item.bg(color(SELECTED));
        }
        list = list.child(item);
    }

    div()
        .w(px(150.))
        .h_full()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .bg(color(SIDEBAR))
        .child(
            div()
                .px(px(14.))
                .pt(px(14.))
                .pb(px(4.))
                .flex()
                .items_center()
                .gap(px(6.))
                .child(
                    div()
                        .text_size(px(14.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(widgets::text_color(TEXT))
                        .child("设置"),
                )
        )
        .child(list)
        .child(div().flex_1())
        .child(
            div()
                .px(px(10.))
                .pb(px(12.))
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(
                    div()
                        .id("settings-close")
                        .h(px(32.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(8.))
                        .border_1()
                        .border_color(color(BORDER))
                        .cursor_pointer()
                        .hover(|style| style.bg(color(CARD_HOVER)))
                        .text_size(px(12.))
                        .text_color(widgets::text_color(TEXT))
                        .child("关闭")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.close_settings();
                            cx.notify();
                        })),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(widgets::text_color(MUTED))
                        .child(format!("v{}", crate::theme::APP_VERSION)),
                ),
        )
}
