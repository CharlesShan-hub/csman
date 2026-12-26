use super::*;

use crate::infra::i18n::t;
use gpui::{Context, Div};

pub(super) fn site_form(
    app: &CsmanApp,
    index: Option<usize>,
    cx: &mut Context<CsmanApp>,
) -> (&'static str, f32, Div, Div) {
    let body = div()
        .child(input_field(app, "name", t("dialog.shared.field_link_name")))
        .child(input_field(app, "url", t("dialog.shared.field_url")))
        .child(input_field(
            app,
            "description",
            t("dialog.shared.field_description_optional"),
        ));

    let footer = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(cancel_button(cx))
        .child(save_button(Overlay::Site(index), cx));

    (
        if index.is_some() {
            t("dialog.resource.title_edit_site")
        } else {
            t("dialog.resource.title_add_site")
        },
        460.,
        body,
        footer,
    )
}

pub(super) fn tunnel_form(
    app: &CsmanApp,
    index: Option<usize>,
    cx: &mut Context<CsmanApp>,
) -> (&'static str, f32, Div, Div) {
    let body = div()
        .child(input_field(
            app,
            "name",
            t("dialog.shared.field_tunnel_name"),
        ))
        .child(browse_field(
            app,
            "config",
            t("dialog.shared.field_frpc_config"),
            t("dialog.shared.browse"),
            false,
            cx,
        ))
        .child(
            div()
                .text_size(px(10.))
                .text_color(widgets::text_color(MUTED))
                .child(t("dialog.resource.tunnel_hint")),
        );

    let footer = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(cancel_button(cx))
        .child(save_button(Overlay::Tunnel(index), cx));

    (
        if index.is_some() {
            t("dialog.resource.title_edit_tunnel")
        } else {
            t("dialog.resource.title_add_tunnel")
        },
        460.,
        body,
        footer,
    )
}

pub(super) fn secret_form(
    app: &CsmanApp,
    index: Option<usize>,
    cx: &mut Context<CsmanApp>,
) -> (&'static str, f32, Div, Div) {
    let secret = current_project(app).and_then(|p| index.and_then(|i| p.secrets.get(i)));
    let has_value = secret.map(|s| s.has_value).unwrap_or(false);

    let mut body = div()
        .child(input_field(app, "key", t("dialog.shared.field_key_name")))
        .child(input_field(
            app,
            "description",
            t("dialog.shared.field_description_optional"),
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
                .child(if has_value {
                    t("dialog.shared.password_saved_hint")
                } else {
                    t("dialog.shared.password_credential_hint")
                }),
        )
        .child(
            div()
                .text_size(px(10.))
                .text_color(widgets::text_color(MUTED))
                .child(t("dialog.resource.secret_store_hint")),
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
        .child(save_button(Overlay::Secret(index), cx));

    (
        if index.is_some() {
            t("dialog.resource.title_edit_secret")
        } else {
            t("dialog.resource.title_add_secret")
        },
        460.,
        body,
        footer,
    )
}

pub(super) fn database_form(
    app: &CsmanApp,
    index: Option<usize>,
    cx: &mut Context<CsmanApp>,
) -> (&'static str, f32, Div, Div) {
    let database = current_project(app).and_then(|p| index.and_then(|i| p.databases.get(i)));
    let has_password = database.map(|d| d.has_password).unwrap_or(false);

    let mut body = div()
        .child(two_col(
            input_field(app, "name", t("dialog.shared.field_memo_name")),
            input_field(app, "kind", t("dialog.shared.field_kind_example")),
        ))
        .child(two_col(
            input_field(app, "host", t("dialog.shared.field_address")),
            input_field(app, "port", t("dialog.shared.field_port")),
        ))
        .child(two_col(
            input_field(app, "database", t("dialog.shared.field_database_name")),
            input_field(app, "username", t("dialog.shared.field_username")),
        ))
        .child(input_field(
            app,
            "note",
            t("dialog.shared.field_description_optional"),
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
        .child(save_button(Overlay::Database(index), cx));

    (
        if index.is_some() {
            t("dialog.resource.title_edit_database")
        } else {
            t("dialog.resource.title_add_database")
        },
        500.,
        body,
        footer,
    )
}

pub(super) fn open_form(
    app: &CsmanApp,
    index: Option<usize>,
    cx: &mut Context<CsmanApp>,
) -> (&'static str, f32, Div, Div) {
    let editor_input = app
        .form
        .as_ref()
        .and_then(|form| form.field("editor"))
        .cloned();
    // 选中态实时读输入框内容：点击选项写入后立即刷新高亮，反馈所见即所得。
    let editor_value = form_value(app, "editor", cx);
    let mut options = div()
        .mb(px(9.))
        .child(widgets::field_label(t("dialog.shared.field_editor")));
    if app.editors.is_empty() {
        options = options.child(
            div()
                .mb(px(4.))
                .text_size(px(11.))
                .text_color(widgets::text_color(MUTED))
                .child(t("dialog.resource.no_editors_hint")),
        );
    }
    let mut choices = vec![(
        String::new(),
        t("dialog.resource.global_default").to_string(),
    )];
    choices.extend(
        app.editors
            .iter()
            .map(|editor| (editor.name.clone(), editor.name.clone())),
    );
    for (value, label) in choices {
        let selected = value.trim().eq_ignore_ascii_case(editor_value.trim());
        let target = editor_input.clone();
        let chosen = value.clone();
        options = options.child(
            div()
                .id(("open-editor", widgets::hash_id("open-editor", &value)))
                .h(px(30.))
                .px(px(8.))
                .mb(px(3.))
                .flex()
                .items_center()
                .rounded(px(7.))
                .cursor_pointer()
                .bg(color(if selected { CARD_HOVER } else { CARD }))
                .border_1()
                .border_color(color(if selected { ACCENT } else { BORDER }))
                .hover(|style| style.bg(color(CARD_HOVER)))
                .text_size(px(12.))
                .text_color(widgets::text_color(TEXT))
                .child(label)
                .on_click(cx.listener(move |_, _, _, cx| {
                    if let Some(input) = target.as_ref() {
                        input.update(cx, |input, cx| input.set_content(&chosen, cx));
                    }
                    cx.notify();
                })),
        );
    }
    // 列表尾部常驻的快捷新建入口，与连接选择器的「新建连接」一致。
    options = options.child(
        div()
            .id("open-editor-new")
            .h(px(30.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(6.))
            .rounded(px(7.))
            .border_1()
            .border_color(color(BORDER))
            .cursor_pointer()
            .hover(|style| style.bg(color(CARD_HOVER)))
            .text_size(px(12.))
            .text_color(widgets::text_color(MUTED))
            .child(widgets::icon("plus", 12., 0.6))
            .child(t("dialog.resource.new_editor"))
            .on_click(cx.listener(|this, _, _, cx| {
                this.open_overlay(Overlay::Editor(None));
                cx.notify();
            })),
    );

    let body = div()
        .child(input_field(app, "name", t("dialog.shared.field_name")))
        .child(options)
        .child(browse_field(
            app,
            "dir",
            t("dialog.shared.field_dir_relative"),
            t("dialog.shared.browse_dir"),
            true,
            cx,
        ));

    let footer = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(cancel_button(cx))
        .child(save_button(Overlay::Open(index), cx));

    (
        if index.is_some() {
            t("dialog.resource.title_edit_open")
        } else {
            t("dialog.resource.title_add_open")
        },
        460.,
        body,
        footer,
    )
}
