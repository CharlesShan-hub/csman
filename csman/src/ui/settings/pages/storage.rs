//! 设置 · 存储页：查看与修改安装位置、数据目录。
//!
//! 移动安装与修改数据目录都走「选择目录 → 行内二次确认 → 执行」的流程：
//! 系统目录选择器定目标，确认行显示动作摘要与确认/取消按钮。

use gpui::{Context, Div, ParentElement, Styled, div, prelude::*, px};

use super::{card, page};
use crate::app::CsmanApp;
use crate::infra::i18n::{t, tf};
use crate::theme::{CARD_HOVER, DANGER, DANGER_SOFT, MUTED, TEXT, color};
use crate::ui::widgets;

pub fn render(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> Div {
    let install_dir = crate::infra::install::exe_dir();
    let data_dir = crate::infra::install::current_data_dir();
    let data_source = data_source_label();

    // 安装位置卡片（mac 是 .app 结构，移动安装的「整目录搬移」语义不成立，只留打开）
    let mut install_card = card()
        .child(section(
            t("settings.storage.install_dir_title"),
            &install_dir.display().to_string(),
        ))
        .child({
            let mut row = div().mt(px(2.)).flex().items_center().gap(px(8.));
            #[cfg(not(target_os = "macos"))]
            {
                row = row.child(action_button(
                    cx,
                    "storage-move",
                    t("settings.storage.move_install"),
                    |app, cx| {
                        app.move_install(cx);
                    },
                ));
            }
            row = row.child(action_button(
                cx,
                "storage-open",
                t("settings.storage.open_install_dir"),
                |app, cx| {
                    app.open_install_dir(cx);
                },
            ));
            #[cfg(not(target_os = "macos"))]
            {
                row = row.child(check_row(
                    cx,
                    t("settings.storage.remove_old_dir"),
                    app.storage_remove_old,
                    |app, on, cx| app.toggle_storage_remove_old(on, cx),
                ));
            }
            row
        });
    // mac 是 .app 结构，「整目录搬移」语义不成立，移动安装相关 UI 只在 Windows / Linux 出现
    if !cfg!(target_os = "macos") {
        if let Some(target) = app.confirm_move_install.clone() {
            install_card = install_card.child(confirm_row(
                cx,
                &tf(
                    "settings.storage.confirm_move_install",
                    &[("path", &target.display().to_string())],
                ),
                if app.storage_remove_old {
                    t("settings.storage.remove_old_note")
                } else {
                    t("settings.storage.keep_old_note")
                },
                RowButton {
                    id: "storage-move-confirm",
                    label: t("settings.storage.confirm_move"),
                    on_click: |app: &mut CsmanApp, cx: &mut Context<CsmanApp>| app.confirm_move(cx),
                },
                RowButton {
                    id: "storage-move-cancel",
                    label: t("common.cancel"),
                    on_click: |app: &mut CsmanApp, cx: &mut Context<CsmanApp>| app.cancel_move(cx),
                },
            ));
        }
        install_card = install_card.child(
            div()
                .mt(px(2.))
                .text_size(px(11.))
                .text_color(widgets::text_color(MUTED))
                .child(t("settings.storage.move_hint")),
        );
    }

    // 数据目录卡片
    let mut data_card = card()
        .child(section(
            t("settings.storage.data_dir_title"),
            &data_dir.display().to_string(),
        ))
        .child(
            div()
                .text_size(px(11.))
                .text_color(widgets::text_color(MUTED))
                .child(tf(
                    "settings.storage.source_label",
                    &[("source", data_source)],
                )),
        )
        .child(
            div()
                .mt(px(4.))
                .flex()
                .items_center()
                .gap(px(8.))
                .child(action_button(
                    cx,
                    "storage-data",
                    t("settings.storage.change_data_dir"),
                    |app, cx| {
                        app.change_data_dir(cx);
                    },
                ))
                .child(action_button(
                    cx,
                    "storage-open-data",
                    t("settings.storage.open_data_dir"),
                    |app, cx| {
                        app.open_data_dir(cx);
                    },
                ))
                .child(check_row(
                    cx,
                    t("settings.storage.copy_existing_data"),
                    app.storage_copy_data,
                    |app, on, cx| app.toggle_storage_copy_data(on, cx),
                )),
        );
    if let Some(target) = app.confirm_data_dir.clone() {
        data_card = data_card.child(confirm_row(
            cx,
            &tf(
                "settings.storage.confirm_change_data_dir",
                &[("path", &target.display().to_string())],
            ),
            if app.storage_copy_data {
                t("settings.storage.copy_note")
            } else {
                t("settings.storage.no_copy_note")
            },
            RowButton {
                id: "storage-data-confirm",
                label: t("settings.storage.confirm_change"),
                on_click: |app: &mut CsmanApp, cx: &mut Context<CsmanApp>| {
                    app.confirm_data_dir(cx)
                },
            },
            RowButton {
                id: "storage-data-cancel",
                label: t("common.cancel"),
                on_click: |app: &mut CsmanApp, cx: &mut Context<CsmanApp>| {
                    app.cancel_data_dir(cx)
                },
            },
        ));
    }
    data_card = data_card.child(
        div()
            .mt(px(2.))
            .text_size(px(11.))
            .text_color(widgets::text_color(MUTED))
            .child(t("settings.storage.data_hint")),
    );

    div()
        .flex()
        .flex_col()
        .child(page(
            t("settings.storage.title"),
            t("settings.storage.desc"),
        ))
        .child(install_card)
        .child(data_card)
        .child(
            div()
                .mt(px(6.))
                .text_size(px(11.))
                .text_color(widgets::text_color(MUTED))
                .child(t("settings.storage.data_dir_detail")),
        )
}

fn data_source_label() -> &'static str {
    if std::env::var_os("CSMAN_HOME").is_some() {
        t("settings.storage.source_env")
    } else if crate::infra::install::data_dir_override().is_some() {
        t("settings.storage.source_install_json")
    } else {
        t("settings.storage.source_default")
    }
}

fn section(title: &str, value: &str) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(
            div()
                .text_size(px(12.5))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(widgets::text_color(TEXT))
                .child(title.to_string()),
        )
        .child(
            div()
                .text_size(px(11.5))
                .text_color(widgets::text_color(MUTED))
                .child(value.to_string()),
        )
}

fn action_button(
    cx: &mut Context<CsmanApp>,
    id: &'static str,
    label: &str,
    on_click: impl Fn(&mut CsmanApp, &mut Context<CsmanApp>) + 'static,
) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .h(px(28.))
        .px(px(12.))
        .flex()
        .items_center()
        .rounded(px(7.))
        .bg(color(CARD_HOVER))
        .cursor_pointer()
        .text_size(px(11.5))
        .text_color(widgets::text_color(TEXT))
        .child(label.to_string())
        .on_click(cx.listener(move |app: &mut CsmanApp, _, _, cx| {
            on_click(app, cx);
            cx.notify();
        }))
}

fn check_row(
    cx: &mut Context<CsmanApp>,
    label: &str,
    checked: bool,
    on_toggle: impl Fn(&mut CsmanApp, bool, &mut Context<CsmanApp>) + 'static,
) -> gpui::Stateful<Div> {
    div()
        .id("storage-check")
        .flex()
        .items_center()
        .gap(px(6.))
        .child(widgets::checkbox(checked))
        .child(
            div()
                .text_size(px(11.5))
                .text_color(widgets::text_color(TEXT))
                .child(label.to_string()),
        )
        .hover(|style| style.opacity(0.85))
        .cursor_pointer()
        .on_click(cx.listener(move |app: &mut CsmanApp, _, _, cx| {
            on_toggle(app, !checked, cx);
            cx.notify();
        }))
}

struct RowButton<'a, F> {
    id: &'static str,
    label: &'a str,
    on_click: F,
}

/// 危险动作的行内确认条：红底提示 + 确认/取消。
fn confirm_row<F, G>(
    cx: &mut Context<CsmanApp>,
    text: &str,
    note: &str,
    confirm: RowButton<'_, F>,
    cancel: RowButton<'_, G>,
) -> Div
where
    F: Fn(&mut CsmanApp, &mut Context<CsmanApp>) + 'static,
    G: Fn(&mut CsmanApp, &mut Context<CsmanApp>) + 'static,
{
    div()
        .mt(px(6.))
        .flex()
        .items_start()
        .gap(px(8.))
        .p(px(9.))
        .rounded(px(8.))
        .bg(color(DANGER_SOFT))
        .border_1()
        .border_color(color(DANGER))
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .text_size(px(11.5))
                        .whitespace_normal()
                        .text_color(widgets::text_color(TEXT))
                        .child(text.to_string()),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(widgets::text_color(MUTED))
                        .child(note.to_string()),
                ),
        )
        .child(confirm_button(cx, confirm.id, confirm.label, confirm.on_click))
        .child(action_button(cx, cancel.id, cancel.label, cancel.on_click))
}

fn confirm_button(
    cx: &mut Context<CsmanApp>,
    id: &'static str,
    label: &str,
    on_click: impl Fn(&mut CsmanApp, &mut Context<CsmanApp>) + 'static,
) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .h(px(28.))
        .px(px(12.))
        .flex()
        .items_center()
        .rounded(px(7.))
        .border_1()
        .border_color(color(DANGER))
        .cursor_pointer()
        .hover(|style| style.bg(color(DANGER_SOFT)))
        .text_size(px(11.5))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(color(DANGER))
        .child(label.to_string())
        .on_click(cx.listener(move |app: &mut CsmanApp, _, _, cx| {
            on_click(app, cx);
            cx.notify();
        }))
}
