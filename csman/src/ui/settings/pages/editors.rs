//! 设置 · 编辑器：注册编辑器与全局默认编辑器。

use gpui::{Context, Div, FontWeight, ParentElement, Styled, div, prelude::*, px};

use super::{card, empty_line, head};
use crate::app::{ConfirmKind, CsmanApp, Overlay};
use crate::theme::{ACCENT, MUTED, SELECTED, TEXT};
use crate::ui::widgets;

pub fn render(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> Div {
    let count = app.editors.len();
    let page = div().flex().flex_col().child(head(
        "编辑器",
        "勾选即全局默认，csman open 与「编辑器打开」立即生效",
        Some(count),
        Some(Overlay::Editor(None)),
        cx,
    ));

    if app.editors.is_empty() {
        return page.child(empty_line("还没有注册编辑器，点右上角的加号添加"));
    }

    let default_name = app.config.editor_name();
    let mut list = div().flex().flex_col();
    for (index, editor) in app.editors.iter().enumerate() {
        let name = editor.name.clone();
        let path = if editor.args.is_empty() {
            editor.path.clone()
        } else {
            format!("{}  {}", editor.path, editor.args)
        };
        let is_default = editor.name == default_name;
        let toggle_name = name.clone();

        let mut right = div().flex().items_center().gap(px(2.));
        if is_default {
            right = right.child(div().mr(px(4.)).child(widgets::pill(
                "默认",
                ACCENT,
                SELECTED,
            )));
        }
        right = right
            .child(
                super::tool("pencil", false)
                    .id(("editor-edit", index))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open_overlay(Overlay::Editor(Some(index)));
                        cx.notify();
                    })),
            )
            .child(
                super::tool("x", true)
                    .id(("editor-remove", index))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open_overlay(Overlay::Confirm(ConfirmKind::RemoveEditor(index)));
                        cx.notify();
                    })),
            );

        list = list.child(
            card()
                .flex()
                .items_center()
                .gap(px(9.))
                .child(
                    div()
                        .id(("editor-default", index))
                        .cursor_pointer()
                        .child(widgets::checkbox(is_default))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.config.editor = Some(toggle_name.clone());
                            this.persist_config();
                            cx.notify();
                        })),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(1.))
                        .flex_1()
                        .min_w(px(0.))
                        .child(
                            div()
                                .truncate()
                                .text_size(px(13.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(widgets::text_color(TEXT))
                                .child(name),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(px(11.))
                                .text_color(widgets::text_color(MUTED))
                                .child(path),
                        ),
                )
                .child(right),
        );
    }
    page.child(list)
}
