//! 设置 · 存储页：查看与修改安装位置、数据目录。
//!
//! 移动安装与修改数据目录都走「选择目录 → 行内二次确认 → 执行」的流程：
//! 系统目录选择器定目标，确认行显示动作摘要与确认/取消按钮。

use gpui::{Context, Div, ParentElement, Styled, div, prelude::*, px};

use super::{card, page};
use crate::app::CsmanApp;
use crate::theme::{CARD_HOVER, DANGER, DANGER_SOFT, MUTED, TEXT, color};
use crate::ui::widgets;

pub fn render(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> Div {
    let install_dir = crate::install::exe_dir();
    let data_dir = crate::install::current_data_dir();
    let data_source = data_source_label();

    // 安装位置卡片（mac 是 .app 结构，移动安装的「整目录搬移」语义不成立，只留打开）
    let mut install_card = card()
        .child(section("安装位置", &install_dir.display().to_string()))
        .child({
            let mut row = div().mt(px(2.)).flex().items_center().gap(px(8.));
            #[cfg(not(target_os = "macos"))]
            {
                row = row.child(action_button(
                    cx,
                    "storage-move",
                    "移动安装到其他目录…",
                    |app, cx| {
                        app.move_install(cx);
                    },
                ));
            }
            row = row.child(action_button(
                cx,
                "storage-open",
                "打开安装目录",
                |app, cx| {
                    app.open_install_dir(cx);
                },
            ));
            #[cfg(not(target_os = "macos"))]
            {
                row = row.child(check_row(
                    cx,
                    "移动后删除原来的目录",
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
                &format!("确认把安装整个移动到 {}？", target.display()),
                if app.storage_remove_old {
                    "移动后旧目录会被删除"
                } else {
                    "旧目录会保留"
                },
                "storage-move-confirm",
                "确认移动",
                |app, cx| app.confirm_move(cx),
                "storage-move-cancel",
                |app, cx| app.cancel_move(cx),
            ));
        }
        install_card = install_card.child(
            div()
                .mt(px(2.))
                .text_size(px(11.))
                .text_color(widgets::text_color(MUTED))
                .child("移动 = 整个文件夹搬到新位置（自定义资源、数据标记都随行），从新位置启动后自动清掉旧目录"),
        );
    }

    // 数据目录卡片
    let mut data_card = card()
        .child(section("数据目录", &data_dir.display().to_string()))
        .child(
            div()
                .text_size(px(11.))
                .text_color(widgets::text_color(MUTED))
                .child(format!("来源：{data_source}")),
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
                    "更改数据目录…",
                    |app, cx| {
                        app.change_data_dir(cx);
                    },
                ))
                .child(action_button(
                    cx,
                    "storage-open-data",
                    "打开数据目录",
                    |app, cx| {
                        app.open_data_dir(cx);
                    },
                ))
                .child(check_row(
                    cx,
                    "把现有数据复制到新目录",
                    app.storage_copy_data,
                    |app, on, cx| app.toggle_storage_copy_data(on, cx),
                )),
        );
    if let Some(target) = app.confirm_data_dir.clone() {
        data_card = data_card.child(confirm_row(
            cx,
            &format!("确认把数据目录改到 {}？", target.display()),
            if app.storage_copy_data {
                "会先把现有数据复制过去，重启 csman 生效"
            } else {
                "不复制现有数据，重启 csman 生效"
            },
            "storage-data-confirm",
            "确认修改",
            |app, cx| app.confirm_data_dir(cx),
            "storage-data-cancel",
            |app, cx| app.cancel_data_dir(cx),
        ));
    }
    data_card = data_card.child(
        div()
            .mt(px(2.))
            .text_size(px(11.))
            .text_color(widgets::text_color(MUTED))
            .child("修改后写进 install.json，重启 csman 生效；当设置过环境变量 CSMAN_HOME 时，以它为准"),
    );

    div()
        .flex()
        .flex_col()
        .child(page(
            "存储",
            "安装位置跟随 csman.exe；数据目录写进安装目录的 install.json",
        ))
        .child(install_card)
        .child(data_card)
        .child(
            div()
                .mt(px(6.))
                .text_size(px(11.))
                .text_color(widgets::text_color(MUTED))
                .child("数据目录里放着 projects.yaml / connections.yaml / editors.yaml / config.yaml 与 assets/custom 自定义资源"),
        )
}

fn data_source_label() -> &'static str {
    if std::env::var_os("CSMAN_HOME").is_some() {
        "环境变量 CSMAN_HOME"
    } else if crate::install::data_dir_override().is_some() {
        "install.json（安装目录里）"
    } else {
        "默认用户目录（~/.csman）"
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

/// 危险动作的行内确认条：红底提示 + 确认/取消。
fn confirm_row(
    cx: &mut Context<CsmanApp>,
    text: &str,
    note: &str,
    confirm_id: &'static str,
    confirm_label: &str,
    on_confirm: impl Fn(&mut CsmanApp, &mut Context<CsmanApp>) + 'static,
    cancel_id: &'static str,
    on_cancel: impl Fn(&mut CsmanApp, &mut Context<CsmanApp>) + 'static,
) -> Div {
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
        .child(confirm_button(cx, confirm_id, confirm_label, on_confirm))
        .child(action_button(cx, cancel_id, "取消", on_cancel))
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
