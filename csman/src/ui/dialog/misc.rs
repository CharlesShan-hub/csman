//! 零散的小弹窗：编辑器表单与脚本备注。备份 / 体检 / 确认见同名模块。

use super::*;

use gpui::{Context, Div, FontWeight};

pub(super) fn editor_form(
    app: &CsmanApp,
    index: Option<usize>,
    cx: &mut Context<CsmanApp>,
) -> (&'static str, f32, Div, Div) {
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

/// 脚本参数弹窗：右键「修改参数」是保存模式；运行前缺参数是运行模式（带记住勾选）。
pub(super) fn script_args_form(
    app: &CsmanApp,
    script_index: usize,
    remember: bool,
    cx: &mut Context<CsmanApp>,
) -> (&'static str, f32, Div, Div) {
    let script = current_project(app).and_then(|p| p.scripts.get(script_index));
    let name = script.map(|s| s.name.as_str()).unwrap_or("");

    let mut body = div()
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
        .child(
            div()
                .mb(px(8.))
                .text_size(px(11.))
                .text_color(widgets::text_color(MUTED))
                .child(if remember {
                    "保存后点脚本按钮即按这些参数运行；留空表示用 justfile 里的默认值"
                } else {
                    "这个脚本还有必填参数没设置，填一次即可运行"
                }),
        );

    if let Some(script) = script {
        for param in &script.params {
            body = body.child(input_field(app, &param.name, &crate::actions::param_label(param)));
        }
    }

    let footer = if remember {
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(cancel_button(cx))
            .child(save_button(
                Overlay::ScriptArgs {
                    script: script_index,
                    remember: true,
                },
                cx,
            ))
    } else {
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(check_field(app, "remember_args", "记住为默认参数", cx))
            .child(cancel_button(cx))
            .child(save_button(
                Overlay::ScriptArgs {
                    script: script_index,
                    remember: false,
                },
                cx,
            ))
    };

    ("脚本参数", 440., body, footer)
}

/// 脚本数据迁移弹窗：来源是废弃命令（justfile 里已不存在的旧 recipe），
/// 把它的备注 / 参数 / 隐藏状态搬到目标脚本。
pub(super) fn script_migrate_form(
    app: &CsmanApp,
    script_index: usize,
    cx: &mut Context<CsmanApp>,
) -> (&'static str, f32, Div, Div) {
    let project = current_project(app);
    let name = project
        .and_then(|p| p.scripts.get(script_index))
        .map(|s| s.name.clone())
        .unwrap_or_default();

    // 源列表 = 废弃命令；菜单入口已保证非空。
    let leftovers = project
        .map(|p| p.historical_scripts.clone())
        .unwrap_or_default();
    let selected = app.migrate_source.clone();

    let mut body = div()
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
                        .child(name),
                ),
        )
        .child(
            div()
                .mb(px(10.))
                .text_size(px(11.))
                .text_color(widgets::text_color(MUTED))
                .child(
                    "选择一个废弃命令，把它的备注、默认参数、隐藏状态搬过来；迁移是移动，完成后旧命令的数据会清掉",
                ),
        );

    let mut list = div().mb(px(10.)).flex().flex_col();
    if leftovers.is_empty() {
        list = list.child(
            div()
                .py(px(14.))
                .text_size(px(12.))
                .text_color(widgets::text_color(MUTED))
                .child("没有废弃命令"),
        );
    }
    for (index, leftover) in leftovers.iter().enumerate() {
        let source_name = leftover.clone();
        let mut row = div()
            .id(("migrate-source", index))
            .h(px(32.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(px(7.))
            .cursor_pointer()
            .hover(|style| style.bg(color(CARD_HOVER)))
            .child(widgets::icon("file-text", 13., 0.55))
            .child(
                div()
                    .flex_1()
                    .truncate()
                    .text_size(px(12.))
                    .text_color(widgets::text_color(TEXT))
                    .child(source_name.clone()),
            );
        if selected.as_deref() == Some(leftover.as_str()) {
            row = row.bg(color(SELECTED));
        }
        list = list.child(row.on_click(cx.listener(move |this, _, _, cx| {
            this.migrate_source = Some(source_name.clone());
            cx.notify();
        })));
    }
    body = body
        .child(widgets::field_label("来源脚本"))
        .child(list)
        .child(check_field(app, "migrate_notes", "备注", cx))
        .child(check_field(app, "migrate_args", "默认参数", cx))
        .child(check_field(app, "migrate_hidden", "隐藏状态", cx));

    let footer = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(cancel_button(cx))
        .child(
            div()
                .id("dialog-migrate")
                .h(px(32.))
                .px(px(18.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(8.))
                .bg(color(ACCENT))
                .cursor_pointer()
                .text_size(px(12.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(widgets::text_color(ON_ACCENT))
                .child("迁移")
                .on_click(cx.listener(move |this, _, _, cx| {
                    match save_form(this, Overlay::ScriptMigrate { script: script_index }, cx) {
                        Ok(message) => {
                            this.status = message;
                            this.close_overlay();
                        }
                        Err(err) => this.status = err,
                    }
                    cx.notify();
                })),
        );

    ("迁移脚本数据", 440., body, footer)
}
