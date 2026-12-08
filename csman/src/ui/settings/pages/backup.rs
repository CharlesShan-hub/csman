//! 设置 · 备份与恢复页。

use gpui::{Context, Div, ParentElement, Styled, div, prelude::*, px};

use super::page;
use crate::app::CsmanApp;
use crate::theme::{BORDER, CARD_HOVER, MUTED, TEXT, color};
use crate::ui::widgets;

pub fn render(_app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> Div {
    div()
        .flex()
        .flex_col()
        .child(page(
            "备份与恢复",
            "导出 .csmanbak：AES-256 加密，含密码；口令忘了无法恢复",
        ))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .mb(px(10.))
                .child(
                    div()
                        .id("backup-export")
                        .h(px(30.))
                        .px(px(12.))
                        .flex()
                        .items_center()
                        .rounded(px(8.))
                        .bg(color(CARD_HOVER))
                        .cursor_pointer()
                        .text_size(px(12.))
                        .text_color(widgets::text_color(TEXT))
                        .child("导出加密备份")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.prompt_backup_export(cx);
                        })),
                )
                .child(
                    div()
                        .id("backup-restore")
                        .h(px(30.))
                        .px(px(12.))
                        .flex()
                        .items_center()
                        .rounded(px(8.))
                        .border_1()
                        .border_color(color(BORDER))
                        .cursor_pointer()
                        .hover(|style| style.bg(color(CARD_HOVER)))
                        .text_size(px(12.))
                        .text_color(widgets::text_color(MUTED))
                        .child("从备份恢复")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.prompt_backup_restore(cx);
                        })),
                ),
        )
        .child(
            div()
                .mb(px(12.))
                .text_size(px(11.))
                .text_color(widgets::text_color(MUTED))
                .child("恢复会先把当前配置留底到 ~/.csman/restore-bak-时间戳/"),
        )
}
