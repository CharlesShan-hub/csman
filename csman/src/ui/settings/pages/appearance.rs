//! 设置 · 界面：外观模式与主题配色。

use gpui::{Context, Div, FontWeight, ParentElement, Stateful, Styled, div, prelude::*, px};

use crate::app::CsmanApp;
use crate::infra::i18n::t;
use crate::theme::{
    self, ACCENT, ACCENT_DEEP, BORDER, CARD, CARD_HOVER, MUTED, ON_ACCENT, SELECTED, TEXT, color,
};
use crate::ui::widgets;

pub fn render(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> Div {
    let current_theme = app.config.theme_name();
    let appearance = app.config.appearance();
    let is_light = theme::palette(&current_theme).mode == "light";

    let mut page = div().flex().flex_col().child(super::page(
        t("settings.appearance.title"),
        t("settings.appearance.desc"),
    ));

    // 外观模式
    page = page.child(
        div()
            .mb(px(4.))
            .text_size(px(12.))
            .font_weight(FontWeight::BOLD)
            .text_color(widgets::text_color(TEXT))
            .child(t("settings.appearance.mode_title")),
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
    for (key, label_key) in [
        ("dark", "settings.appearance.mode_dark"),
        ("light", "settings.appearance.mode_light"),
        ("system", "settings.appearance.mode_system"),
    ] {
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
            .child(t(label_key));
        if selected {
            item = item
                .bg(color(selected_bg))
                .text_color(widgets::text_color(selected_fg));
        } else {
            item = item.text_color(widgets::text_color(TEXT));
        }
        segmented = segmented.child(item.on_click(cx.listener(move |this, _, _, cx| {
            this.apply_appearance(key, cx);
            cx.notify();
        })));
    }
    page = page.child(segmented);

    // 界面语言：语言名用各自语言原样展示，不随当前语言翻译
    page = page.child(
        div()
            .mt(px(6.))
            .mb(px(4.))
            .text_size(px(12.))
            .font_weight(FontWeight::BOLD)
            .text_color(widgets::text_color(TEXT))
            .child(crate::infra::i18n::t("appearance.language.title")),
    );
    let mut languages = div()
        .h(px(36.))
        .mb(px(4.))
        .p(px(3.))
        .flex()
        .items_center()
        .gap(px(2.))
        .rounded(px(9.))
        .bg(color(CARD));
    let current_language = app.config.language();
    let mut locale_codes = crate::infra::i18n::available_locales();
    // 默认语言放最前，其余按代码排序
    locale_codes.sort_by_key(|code| (*code != crate::infra::i18n::DEFAULT_LOCALE, *code));
    for code in locale_codes {
        let label = crate::infra::i18n::locale_native_name(code);
        let selected = current_language == code;
        let selected_bg = if is_light { SELECTED } else { ACCENT_DEEP };
        let selected_fg = if is_light { TEXT } else { ON_ACCENT };
        let mut item = div()
            .id((
                "appearance-language",
                widgets::hash_id("appearance-language", code),
            ))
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
        languages = languages.child(item.on_click(cx.listener(move |this, _, _, cx| {
            this.apply_language(code, cx);
        })));
    }
    page = page.child(languages);
    page = page.child(
        div()
            .mb(px(14.))
            .text_size(px(11.))
            .text_color(widgets::text_color(MUTED))
            .child(crate::infra::i18n::t("appearance.language.desc")),
    );

    // 自定义主题工具条：打开文件夹（首次生成模板）+ 重新扫描
    page = page.child(
        div()
            .mb(px(14.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .text_size(px(12.))
                    .text_color(widgets::text_color(MUTED))
                    .child(t("settings.appearance.custom_themes_hint")),
            )
            .child(
                theme_action_pill(t("settings.appearance.open_theme_folder")).on_click(
                    cx.listener(|this, _, _, cx| {
                        this.open_theme_folder(cx);
                    }),
                ),
            )
            .child(
                theme_action_pill(t("settings.appearance.rescan_themes")).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.rescan_themes(cx);
                    },
                )),
            ),
    );

    for (mode, title_key) in [
        ("dark", "settings.appearance.dark_themes_title"),
        ("light", "settings.appearance.light_themes_title"),
    ] {
        page = page.child(
            div()
                .mb(px(6.))
                .text_size(px(12.))
                .font_weight(FontWeight::BOLD)
                .text_color(widgets::text_color(MUTED))
                .child(t(title_key)),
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
    let display_name = palette.display_name();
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
        .child(
            div()
                .w(px(38.))
                .h_full()
                .rounded(px(5.))
                .bg(color(palette.sidebar)),
        )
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
                        .child(
                            div()
                                .w(px(14.))
                                .h(px(3.))
                                .rounded(px(2.))
                                .bg(color(palette.muted)),
                        )
                        .child(
                            div()
                                .w(px(10.))
                                .h(px(6.))
                                .rounded(px(3.))
                                .bg(color(palette.selected)),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(3.))
                        .child(
                            div()
                                .w(px(5.))
                                .h(px(5.))
                                .rounded(px(99.))
                                .bg(color(palette.card_hover)),
                        )
                        .child(
                            div()
                                .w(px(9.))
                                .h(px(5.))
                                .rounded(px(2.))
                                .bg(color(palette.accent_hover)),
                        )
                        .child(
                            div()
                                .w(px(18.))
                                .h(px(7.))
                                .rounded(px(4.))
                                .bg(color(palette.accent)),
                        ),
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
                .child(display_name),
        )
        .when(palette.custom, |el| {
            el.child(
                div()
                    .text_size(px(11.))
                    .text_color(widgets::text_color(MUTED))
                    .child(t("common.custom")),
            )
        })
        .when(selected, |el| {
            el.child(
                div()
                    .text_size(px(11.))
                    .text_color(widgets::text_color(ACCENT))
                    .child(t("common.current")),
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
            this.apply_theme(name, mode, cx);
            cx.notify();
        }))
}

/// 界面页的小按钮（打开主题文件夹 / 重新扫描），样式与页内其他小控件一致。
fn theme_action_pill(label: &'static str) -> Stateful<Div> {
    div()
        .id(("theme-action", widgets::hash_id("theme-action", label)))
        .px(px(10.))
        .h(px(26.))
        .flex()
        .items_center()
        .rounded(px(7.))
        .border_1()
        .border_color(color(BORDER))
        .bg(color(CARD))
        .cursor_pointer()
        .hover(|style| style.bg(color(CARD_HOVER)))
        .text_size(px(12.))
        .text_color(widgets::text_color(TEXT))
        .child(label)
}
