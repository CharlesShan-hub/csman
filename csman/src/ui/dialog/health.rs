//! 项目体检弹窗：汇总失效项，支持点击跳转与复制清单。

use super::*;

use gpui::{Context, Div, FontWeight};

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
