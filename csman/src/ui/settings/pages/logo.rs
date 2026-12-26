//! 设置 · 图标：选择应用图标。

use gpui::{Context, Div, ParentElement, Styled, div, prelude::*, px};

use crate::app::CsmanApp;
use crate::infra::i18n::t;
use crate::theme::{ACCENT, BORDER, CARD, CARD_HOVER, ICON_URL, MUTED, TEXT, color};
use crate::ui::widgets;

const LOGOS: [&str; 20] = [
    "白猫",
    "波斯猫",
    "博学猫",
    "布偶",
    "黑猫",
    "黄猫",
    "橘猫",
    "蓝猫",
    "狸花猫",
    "猫",
    "美短",
    "眯眯眼猫",
    "缅因猫",
    "牛奶猫",
    "三花猫",
    "傻猫",
    "田园猫",
    "无毛猫",
    "暹罗猫",
    "英短猫",
];

pub fn render(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> Div {
    let current = app.config.logo();
    let mut page = div().flex().flex_col().child(super::page(
        t("settings.logo.title"),
        t("settings.logo.desc"),
    ));

    page = page.child(
        div()
            .id("logo-source")
            .mb(px(8.))
            .flex()
            .items_center()
            .gap(px(4.))
            .cursor_pointer()
            .text_size(px(11.))
            .text_color(widgets::text_color(MUTED))
            .child(t("settings.logo.source"))
            .child(widgets::icon("arrow-up-right", 11., 0.5))
            .on_click(cx.listener(|_, _, _, cx| {
                cx.open_url(ICON_URL);
            })),
    );

    let mut grid = div().flex().flex_col().gap(px(6.));
    for chunk in LOGOS.chunks(4) {
        let mut row = div().flex().gap(px(6.));
        for name in chunk {
            let selected = *name == current;
            row = row.child(
                div()
                    .id(("logo", widgets::hash_id("logo", name)))
                    .flex_1()
                    .min_w(px(0.))
                    .h(px(104.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(5.))
                    .rounded(px(10.))
                    .border_2()
                    .border_color(color(if selected { ACCENT } else { BORDER }))
                    .bg(color(CARD))
                    .cursor_pointer()
                    .hover(|style| style.bg(color(CARD_HOVER)))
                    .child(widgets::logo(name, 54.))
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(widgets::text_color(if selected { TEXT } else { MUTED }))
                            .child(*name),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.config.logo = Some(name.to_string());
                        this.persist_config();
                        crate::infra::window_icon::apply(window, name);
                        cx.notify();
                    })),
            );
        }
        for _ in chunk.len()..4 {
            row = row.child(div().flex_1());
        }
        grid = grid.child(row);
    }
    page.child(grid)
}
