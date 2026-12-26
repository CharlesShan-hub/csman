//! 零散的小弹窗：编辑器表单。脚本相关表单见 script_forms，参数面板见 script_vars。

use super::*;

use crate::infra::i18n::t;
use gpui::{Context, Div};

pub(super) fn editor_form(
    app: &CsmanApp,
    index: Option<usize>,
    cx: &mut Context<CsmanApp>,
) -> (&'static str, f32, Div, Div) {
    let body = div()
        .child(input_field(
            app,
            "name",
            t("dialog.shared.field_editor_name"),
        ))
        .child(browse_field(
            app,
            "path",
            t("dialog.shared.field_executable"),
            t("dialog.shared.browse"),
            false,
            cx,
        ))
        .child(input_field(
            app,
            "args",
            t("dialog.shared.field_launch_args_optional"),
        ))
        .child(
            div()
                .text_size(px(10.))
                .text_color(widgets::text_color(MUTED))
                .child(t("dialog.misc.editor_args_hint")),
        );

    let footer = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(cancel_button(cx))
        .child(save_button(Overlay::Editor(index), cx));

    (
        if index.is_some() {
            t("dialog.misc.title_edit_editor")
        } else {
            t("dialog.misc.title_add_editor")
        },
        460.,
        body,
        footer,
    )
}
