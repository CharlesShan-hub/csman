//! 设置 · 连接：全局 SSH 连接列表。

use gpui::{Context, Div, FontWeight, ParentElement, Styled, div, prelude::*, px};

use super::{card, empty_line, head};
use crate::app::{ConfirmKind, CsmanApp, Overlay};
use crate::infra::i18n::t;
use crate::theme::{MUTED, TEXT};
use crate::ui::input::TextInput;
use crate::ui::widgets;

pub fn render(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> Div {
    let count = app.connections.len();
    let mut page = div().flex().flex_col().child(head(
        t("settings.connections.title"),
        t("settings.connections.desc"),
        Some(count),
        Some(Overlay::Connection(None)),
        cx,
    ));

    let search = app
        .settings
        .as_mut()
        .and_then(|settings| settings.search.clone())
        .unwrap_or_else(|| {
            cx.new(|cx| {
                TextInput::new(t("settings.connections.search_placeholder"), "", cx)
            })
        });
    if let Some(settings) = app.settings.as_mut()
        && settings.search.is_none() {
            settings.search = Some(search.clone());
        }
    let query = search.read(cx).content().trim().to_lowercase();
    page = page.child(div().mt(px(6.)).mb(px(6.)).child(search));

    if app.connections.is_empty() {
        return page.child(empty_line(t("settings.connections.empty")));
    }

    let mut list = div().flex().flex_col();
    let mut shown = 0;
    for (index, connection) in app.connections.iter().enumerate() {
        let name = connection.name.clone();
        let address = connection.address();
        let has_password = connection.has_password;
        if !query.is_empty()
            && !name.to_lowercase().contains(&query)
            && !address.to_lowercase().contains(&query)
            && !connection.user.to_lowercase().contains(&query)
        {
            continue;
        }
        shown += 1;
        let mut right = div().flex().items_center().gap(px(2.));
        if has_password {
            right = right.child(div().mr(px(4.)).child(widgets::pill(
                t("settings.connections.password_saved"),
                crate::theme::ACCENT,
                crate::theme::SELECTED,
            )));
        }
        right = right
            .child(
                tool("pencil", false)
                    .id(("conn-edit", index))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open_overlay(Overlay::Connection(Some(index)));
                        cx.notify();
                    })),
            )
            .child(
                tool("x", true)
                    .id(("conn-remove", index))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open_overlay(Overlay::Confirm(ConfirmKind::DeleteConnection(index)));
                        cx.notify();
                    })),
            );

        list = list.child(
            card()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(1.))
                        .flex_1()
                        .min_w(px(0.))
                        .child(
                            div()
                                .truncate()
                                .text_size(px(13.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(widgets::text_color(TEXT))
                                .child(name),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(px(11.))
                                .text_color(widgets::text_color(MUTED))
                                .child(address),
                        ),
                )
                .child(right),
        );
    }
    if shown == 0 {
        list = list.child(empty_line(t("settings.connections.no_match")));
    }
    page.child(list)
}

fn tool(icon_name: &'static str, danger: bool) -> Div {
    super::tool(icon_name, danger)
}
