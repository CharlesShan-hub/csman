//! 分组新建 / 重命名弹窗：单字段表单，共用 group_name 键。

use super::*;

use crate::infra::i18n::t;

pub(super) fn group_form(
    app: &mut CsmanApp,
    overlay: Overlay,
    cx: &mut Context<CsmanApp>,
) -> (&'static str, f32, Div, Div) {
    let is_rename = overlay == Overlay::GroupRename;
    let body = div()
        .child(input_field(
            app,
            "group_name",
            t("dialog.shared.field_group_name"),
        ))
        .child(
            div()
                .mt(px(6.))
                .text_size(px(11.))
                .text_color(widgets::text_color(MUTED))
                .child(if is_rename {
                    t("dialog.group.rename_hint")
                } else {
                    t("dialog.group.reserved_hint")
                }),
        );

    let footer = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(cancel_button(cx))
        .child(save_button(overlay, cx));

    (
        if is_rename {
            t("dialog.group.title_rename")
        } else {
            t("dialog.group.title_create")
        },
        420.,
        body,
        footer,
    )
}

/// AI 会话重命名单字段表单（键 `session_name`）。
pub(super) fn ai_session_rename_form(
    app: &mut CsmanApp,
    overlay: Overlay,
    cx: &mut Context<CsmanApp>,
) -> (&'static str, f32, Div, Div) {
    let body = div().child(input_field(
        app,
        "session_name",
        t("dialog.shared.field_session_name"),
    ));
    let footer = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(cancel_button(cx))
        .child(save_button(overlay, cx));
    (
        t("dialog.ai.title_rename_session"),
        420.,
        body,
        footer,
    )
}
