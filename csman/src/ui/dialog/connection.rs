use super::*;

use crate::infra::i18n::t;
use gpui::{Context, Div};

pub(super) fn connection_form(
    app: &CsmanApp,
    index: Option<usize>,
    cx: &mut Context<CsmanApp>,
) -> (&'static str, f32, Div, Div) {
    let connection = index.and_then(|i| app.connections.get(i));
    let has_password = connection.map(|c| c.has_password).unwrap_or(false);

    let mut body = div()
        .child(input_field(
            app,
            "name",
            t("dialog.shared.field_connection_name"),
        ))
        .child(two_col(
            input_field(app, "user", t("dialog.shared.field_username")),
            input_field(app, "port", t("dialog.shared.field_port_optional")),
        ))
        .child(input_field(app, "host", t("dialog.shared.field_address")))
        .child(input_field(
            app,
            "url",
            t("dialog.shared.field_url_optional"),
        ))
        .child(input_field(
            app,
            "password",
            t("dialog.shared.field_password_keep"),
        ))
        .child(
            div()
                .text_size(px(10.))
                .text_color(widgets::text_color(MUTED))
                .child(if has_password {
                    t("dialog.shared.password_saved_hint")
                } else {
                    t("dialog.shared.password_credential_hint")
                }),
        );
    if index.is_some() {
        body = body.child(check_field(
            app,
            "clear_password",
            t("dialog.shared.clear_saved_password"),
            cx,
        ));
    }

    let footer = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(cancel_button(cx))
        .child(save_button(Overlay::Connection(index), cx));

    (
        if index.is_some() {
            t("dialog.connection.title_edit")
        } else {
            t("dialog.connection.title_add")
        },
        460.,
        body,
        footer,
    )
}

pub(super) fn connection_picker(
    app: &mut CsmanApp,
    cx: &mut Context<CsmanApp>,
) -> (&'static str, f32, Div, Div) {
    if app.picker_search.is_none() {
        app.picker_search =
            Some(cx.new(|cx| TextInput::new(t("dialog.connection.search_placeholder"), "", cx)));
    }
    let search = app.picker_search.clone().expect("picker search");
    let query = search.read(cx).content().trim().to_lowercase();
    let mut body = div().child(search);
    let mut list = div().mt(px(6.)).flex().flex_col();
    if app.connections.is_empty() {
        list = list.child(
            div()
                .py(px(14.))
                .text_size(px(12.))
                .text_color(widgets::text_color(MUTED))
                .child(t("dialog.connection.empty")),
        );
    }
    for (index, connection) in app.connections.iter().enumerate() {
        let name = connection.name.clone();
        let address = connection.address();
        if !query.is_empty()
            && !name.to_lowercase().contains(&query)
            && !address.to_lowercase().contains(&query)
            && !connection.user.to_lowercase().contains(&query)
        {
            continue;
        }
        list = list.child(
            div()
                .id(("pick-connection", index))
                .h(px(36.))
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(8.))
                .rounded(px(7.))
                .cursor_pointer()
                .hover(|style| style.bg(color(CARD_HOVER)))
                .child(widgets::icon("terminal", 13., 0.55))
                .child(
                    div()
                        .w(px(150.))
                        .truncate()
                        .text_size(px(12.))
                        .text_color(widgets::text_color(TEXT))
                        .child(name.clone()),
                )
                .child(
                    div()
                        .flex_1()
                        .truncate()
                        .text_size(px(11.))
                        .text_color(widgets::text_color(MUTED))
                        .child(address),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.attach_connection(&name, cx);
                    cx.notify();
                })),
        );
    }
    body = body.child(list);

    let footer = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(
            div()
                .id("picker-new")
                .h(px(32.))
                .px(px(14.))
                .flex()
                .items_center()
                .rounded(px(8.))
                .border_1()
                .border_color(color(BORDER))
                .cursor_pointer()
                .text_size(px(12.))
                .text_color(widgets::text_color(TEXT))
                .child(t("dialog.connection.new"))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.open_overlay(Overlay::ProjectConnection);
                    // 弹窗链：新建连接取消 / 保存后回到选择连接
                    this.overlay_back = Some(Overlay::ConnectionPicker);
                    cx.notify();
                })),
        )
        .child(cancel_button(cx));

    (t("dialog.connection.title_picker"), 500., body, footer)
}
