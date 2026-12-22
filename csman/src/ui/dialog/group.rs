//! 分组新建 / 重命名弹窗：单字段表单，共用 group_name 键。

use super::*;

pub(super) fn group_form(
    app: &mut CsmanApp,
    overlay: Overlay,
    cx: &mut Context<CsmanApp>,
) -> (&'static str, f32, Div, Div) {
    let is_rename = overlay == Overlay::GroupRename;
    let body = div()
        .child(input_field(app, "group_name", "分组名"))
        .child(
            div()
                .mt(px(6.))
                .text_size(px(11.))
                .text_color(widgets::text_color(MUTED))
                .child(if is_rename {
                    "重命名会同步更新侧栏分组与组内所有项目的归属。"
                } else {
                    "「归档」「Archive」是保留分组名，不能作为普通分组名。"
                }),
        );

    let footer = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(cancel_button(cx))
        .child(save_button(overlay, cx));

    (
        if is_rename { "重命名分组" } else { "新建分组" },
        420.,
        body,
        footer,
    )
}
