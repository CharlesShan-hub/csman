//! 备份相关弹窗：导出、恢复与 YAML 导入。

use super::*;

use crate::infra::i18n::t;

pub(super) fn backup_export(
    app: &CsmanApp,
    cx: &mut Context<CsmanApp>,
) -> (&'static str, f32, Div, Div) {
    let body = div()
        .child(field_value_only(
            t("dialog.backup.target_label"),
            &app.backup_target,
        ))
        .child(input_field(
            app,
            "password",
            t("dialog.shared.field_backup_password_min"),
        ))
        .child(input_field(
            app,
            "hint",
            t("dialog.shared.field_hint_optional"),
        ));
    let footer = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(cancel_button(cx))
        .child(save_button(Overlay::BackupExport, cx));
    (t("dialog.backup.title_export"), 460., body, footer)
}

pub(super) fn backup_restore(
    app: &CsmanApp,
    cx: &mut Context<CsmanApp>,
) -> (&'static str, f32, Div, Div) {
    let mut body = div().child(field_value_only(
        t("dialog.backup.file_label"),
        &app.backup_source,
    ));
    if let Some(info) = app.backup_info.as_ref() {
        body = body
            .child(field_value_only(
                t("dialog.backup.created_at_label"),
                if info.created_at.is_empty() {
                    t("dialog.backup.unknown")
                } else {
                    &info.created_at
                },
            ))
            .child(field_value_only(
                t("dialog.backup.version_label"),
                if info.csman_version.is_empty() {
                    t("dialog.backup.unknown")
                } else {
                    &info.csman_version
                },
            ));
        if !info.hint.is_empty() {
            body = body.child(field_value_only(t("dialog.backup.hint_label"), &info.hint));
        }
    }
    let body = body
        .child(input_field(
            app,
            "password",
            t("dialog.shared.field_backup_password"),
        ))
        .child(
            div()
                .text_size(px(10.))
                .text_color(widgets::text_color(MUTED))
                .child(t("dialog.backup.restore_warning")),
        );
    let footer = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(cancel_button(cx))
        .child(save_button(Overlay::BackupRestore, cx));
    (t("dialog.backup.title_restore"), 480., body, footer)
}

pub(super) fn import_yaml_form(
    app: &CsmanApp,
    cx: &mut Context<CsmanApp>,
) -> (&'static str, f32, Div, Div) {
    let body = div().child(input_field(
        app,
        "yaml",
        t("dialog.shared.field_yaml_content"),
    ));
    let footer = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(cancel_button(cx))
        .child(save_button(Overlay::ImportYaml, cx));
    (t("dialog.backup.title_import"), 520., body, footer)
}
