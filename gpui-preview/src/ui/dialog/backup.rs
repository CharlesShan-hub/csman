//! 备份相关弹窗：导出、恢复与 YAML 导入。

use super::*;

pub(super) fn backup_export(
    app: &CsmanApp,
    cx: &mut Context<CsmanApp>,
) -> (&'static str, f32, Div, Div) {
    let body = div()
        .child(field_value_only("保存到", &app.backup_target))
        .child(input_field(app, "password", "备份密码（至少 8 位）"))
        .child(input_field(app, "hint", "口令提示（可选）"));
    let footer = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(cancel_button(cx))
        .child(save_button(Overlay::BackupExport, cx));
    ("导出加密备份", 460., body, footer)
}

pub(super) fn backup_restore(
    app: &CsmanApp,
    cx: &mut Context<CsmanApp>,
) -> (&'static str, f32, Div, Div) {
    let mut body = div().child(field_value_only("备份文件", &app.backup_source));
    if let Some(info) = app.backup_info.as_ref() {
        body = body
            .child(field_value_only(
                "备份时间",
                if info.created_at.is_empty() {
                    "未知"
                } else {
                    &info.created_at
                },
            ))
            .child(field_value_only(
                "创建版本",
                if info.csman_version.is_empty() {
                    "未知"
                } else {
                    &info.csman_version
                },
            ));
        if !info.hint.is_empty() {
            body = body.child(field_value_only("口令提示", &info.hint));
        }
    }
    let body = body
        .child(input_field(app, "password", "备份密码"))
        .child(
            div()
                .text_size(px(10.))
                .text_color(widgets::text_color(MUTED))
                .child("将覆盖当前配置并写回密码，继续？"),
        );
    let footer = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(cancel_button(cx))
        .child(save_button(Overlay::BackupRestore, cx));
    ("从备份恢复", 480., body, footer)
}

pub(super) fn import_yaml_form(
    app: &CsmanApp,
    cx: &mut Context<CsmanApp>,
) -> (&'static str, f32, Div, Div) {
    let body = div().child(input_field(app, "yaml", "粘贴 YAML 内容"));
    let footer = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(cancel_button(cx))
        .child(save_button(Overlay::ImportYaml, cx));
    ("从 YAML 导入", 520., body, footer)
}
