use super::*;

use gpui::{Context, Div, FontWeight};

pub(super) fn editor_form(
    app: &CsmanApp,
    index: Option<usize>,
    cx: &mut Context<CsmanApp>,
) -> (&'static str, f32, Div, Div) {
    let editor = index.and_then(|i| app.editors.get(i));
    let name = editor.map(|e| e.name.as_str()).unwrap_or("");
    let path = editor.map(|e| e.path.as_str()).unwrap_or("");
    let args = editor.map(|e| e.args.as_str()).unwrap_or("");

    let body = div()
        .child(input_field(app, "name", "编辑器名"))
        .child(browse_field(app, "path", "可执行文件", "浏览", false, cx))
        .child(input_field(app, "args", "启动参数（可选）"))
        .child(
            div()
                .text_size(px(10.))
                .text_color(widgets::text_color(MUTED))
                .child("例如 --reuse-window；留空即可"),
        );

    let footer = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(cancel_button(cx))
        .child(save_button(Overlay::Editor(index), cx));

    (
        if index.is_some() { "修改编辑器" } else { "添加编辑器" },
        460.,
        body,
        footer,
    )
}

pub(super) fn script_note(
    app: &CsmanApp,
    index: usize,
    cx: &mut Context<CsmanApp>,
) -> (&'static str, f32, Div, Div) {
    let script = current_project(app).and_then(|p| p.scripts.get(index));
    let name = script.map(|s| s.name.as_str()).unwrap_or("");
    let note = script.map(|s| s.description.as_str()).unwrap_or("");

    let body = div()
        .child(
            div()
                .mb(px(8.))
                .flex()
                .items_center()
                .gap(px(6.))
                .child(widgets::icon("terminal", 13., 0.6))
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(widgets::text_color(TEXT))
                        .child(name.to_string()),
                ),
        )
        .child(input_field(app, "note", "脚本备注（可选）"));

    let footer = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(cancel_button(cx))
        .child(save_button(Overlay::ScriptNote(index), cx));

    ("脚本备注", 440., body, footer)
}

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

pub(super) fn health(app: &CsmanApp, cx: &mut Context<CsmanApp>) -> (&'static str, f32, Div, Div) {
    let report = crate::actions::check_all(&app.projects, &app.editors, &app.config);
    let clean = report.items.is_empty();
    let mut body = div()
        .child(
            div()
                .mb(px(8.))
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .w(px(30.))
                        .h(px(30.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(99.))
                        .bg(color(if clean { ADD_SOFT } else { DANGER_SOFT }))
                        .child(widgets::icon(
                            if clean { "shield-check" } else { "triangle-alert" },
                            16.,
                            0.9,
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(1.))
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(widgets::text_color(TEXT))
                                .child(if clean {
                                    "没有发现失效项"
                                } else {
                                    "有项目需要处理"
                                }),
                        )
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(widgets::text_color(MUTED))
                                .child(format!(
                                    "已检查 {} 个项目 · {} 个错误 · {} 个提示",
                                    report.projects, report.errors, report.warnings
                                )),
                        ),
                ),
        )
        .child(div().h(px(1.)).w_full().bg(color(BORDER)).my(px(6.)));

    if !clean {
        body = body.child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .children(report.items.iter().map(|item| {
                    let error = item.level == crate::actions::Level::Error;
                    let project = item.project.clone();
                    let row = div()
                        .id((
                            "health",
                            widgets::hash_id("health", &format!("{}{}", item.project, item.message)),
                        ))
                        .min_h(px(28.))
                        .py(px(2.))
                        .flex()
                        .items_center()
                        .gap(px(7.))
                        .child(widgets::icon(
                            if error { "x" } else { "triangle-alert" },
                            12.,
                            0.65,
                        ))
                        .child(
                            div()
                                .w(px(120.))
                                .truncate()
                                .text_size(px(12.))
                                .text_color(widgets::text_color(TEXT))
                                .child(if project.is_empty() {
                                    "全局".to_string()
                                } else {
                                    project.clone()
                                }),
                        )
                        .child(
                            div()
                                .flex_1()
                                .text_size(px(11.))
                                .text_color(widgets::text_color(if error { DANGER } else { MUTED }))
                                .child(item.message.clone()),
                        );
                    if project.is_empty() {
                        row
                    } else {
                        row.cursor_pointer()
                            .hover(|style| style.bg(color(CARD_HOVER)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(index) =
                                    this.projects.iter().position(|p| p.name == project)
                                {
                                    this.selected = Some(index);
                                }
                                this.close_overlay();
                                cx.notify();
                            }))
                    }
                })),
        );
    }

    let text = report.as_text();
    let footer = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(
            div()
                .id("health-copy")
                .h(px(32.))
                .px(px(14.))
                .flex()
                .items_center()
                .rounded(px(8.))
                .border_1()
                .border_color(color(BORDER))
                .cursor_pointer()
                .hover(|style| style.bg(color(CARD_HOVER)))
                .text_size(px(12.))
                .text_color(widgets::text_color(TEXT))
                .child("复制清单")
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(text.clone()));
                    this.status = "已复制体检清单".into();
                    cx.notify();
                })),
        )
        .child(cancel_button(cx));
    ("项目体检", 520., body, footer)
}

pub(super) fn confirm(
    app: &CsmanApp,
    kind: ConfirmKind,
    cx: &mut Context<CsmanApp>,
) -> (&'static str, f32, Div, Div) {
    let message = confirm_message(app, kind);
    let body = div()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(9.))
                .child(
                    div()
                        .w(px(32.))
                        .h(px(32.))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(99.))
                        .bg(color(DANGER_SOFT))
                        .child(widgets::icon("triangle-alert", 16., 0.9)),
                )
                .child(
                    div()
                        .flex_1()
                        .text_size(px(12.))
                        .text_color(widgets::text_color(TEXT))
                        .child(message),
                ),
        )
        .child(
            div()
                .mt(px(8.))
                .text_size(px(11.))
                .text_color(widgets::text_color(MUTED))
                .child("这个操作只影响 csman 里的记录，不会删除项目文件。"),
        );

    let footer = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(cancel_button(cx))
        .child(
            div()
                .id("confirm-ok")
                .h(px(32.))
                .px(px(16.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(8.))
                .bg(color(DANGER))
                .cursor_pointer()
                .hover(|style| style.bg(color(DANGER_HOVER)))
                .text_size(px(12.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(widgets::text_color(0xffff_ffu32))
                .child("确认")
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.apply_confirm(kind);
                    this.close_overlay();
                    cx.notify();
                })),
        );

    ("确认操作", 420., body, footer)
}

fn confirm_message(app: &CsmanApp, kind: ConfirmKind) -> String {
    let project = current_project(app);
    match kind {
        ConfirmKind::RemoveProject => format!(
            "确定把「{}」移出 csman 吗？",
            project.map(|p| p.name.as_str()).unwrap_or("这个项目")
        ),
        ConfirmKind::RemoveConnection(index) => format!(
            "确定移出连接「{}」吗？",
            app.connections
                .get(index)
                .map(|c| c.name.as_str())
                .unwrap_or("")
        ),
        ConfirmKind::DeleteConnection(index) => format!(
            "确定删除全局连接「{}」吗？所有项目都会失去这条连接。",
            app.connections
                .get(index)
                .map(|c| c.name.as_str())
                .unwrap_or("")
        ),
        ConfirmKind::RemoveEditor(index) => format!(
            "确定移出编辑器「{}」吗？",
            app.editors.get(index).map(|e| e.name.as_str()).unwrap_or("")
        ),
        ConfirmKind::RemoveSite(index) => format!(
            "确定移出链接「{}」吗？",
            project
                .and_then(|p| p.sites.get(index))
                .map(|s| s.name.as_str())
                .unwrap_or("")
        ),
        ConfirmKind::RemoveTunnel(index) => format!(
            "确定移出隧道「{}」吗？",
            project
                .and_then(|p| p.tunnels.get(index))
                .map(|t| t.name.as_str())
                .unwrap_or("")
        ),
        ConfirmKind::RemoveSecret(index) => format!(
            "确定移出密钥「{}」吗？",
            project
                .and_then(|p| p.secrets.get(index))
                .map(|s| s.key.as_str())
                .unwrap_or("")
        ),
        ConfirmKind::RemoveDatabase(index) => format!(
            "确定移出数据库「{}」吗？",
            project
                .and_then(|p| p.databases.get(index))
                .map(|d| d.name.as_str())
                .unwrap_or("")
        ),
        ConfirmKind::RemoveOpen(index) => format!(
            "确定移出打开方式「{}」吗？",
            project
                .and_then(|p| p.opens.get(index))
                .map(|o| o.name.as_str())
                .unwrap_or("")
        ),
        ConfirmKind::ResetRowActions => "恢复默认的行内操作与顺序？".into(),
    }
}
