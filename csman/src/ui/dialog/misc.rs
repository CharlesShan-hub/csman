//! 零散的小弹窗：编辑器表单。脚本相关表单见 script_forms，参数面板见 script_vars。

use super::*;

use gpui::{Context, Div};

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
