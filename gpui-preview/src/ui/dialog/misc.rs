//! 零散的小弹窗：编辑器表单与脚本备注。备份 / 体检 / 确认见同名模块。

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
