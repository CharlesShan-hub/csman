//! 设置 · 分组：新建 / 重命名 / 删除分组、调整项目分组在侧栏的显示顺序。

use gpui::{Context, Div, FontWeight, ParentElement, Stateful, Styled, div, prelude::*, px};

use super::card;
use crate::app::{ConfirmKind, CsmanApp, Overlay};
use crate::infra::i18n::{t, tf};
use crate::theme::{BORDER, CARD_HOVER, MUTED, TEXT, color};
use crate::ui::widgets;

pub fn render(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> Div {
    let page = div()
        .flex()
        .flex_col()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(widgets::text_color(TEXT))
                        .child(t("settings.groups.title")),
                )
                .child(
                    div()
                        .id("add-group")
                        .h(px(28.))
                        .px(px(12.))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .rounded(px(7.))
                        .border_1()
                        .border_color(color(BORDER))
                        .cursor_pointer()
                        .hover(|style| style.bg(color(CARD_HOVER)))
                        .child(widgets::icon("plus", 12., 0.7))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(widgets::text_color(TEXT))
                                .child(t("settings.groups.create_button")),
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.open_overlay(Overlay::GroupCreate);
                            cx.notify();
                        })),
                ),
        )
        .child(
            div()
                .mb(px(10.))
                .text_size(px(11.))
                .text_color(widgets::text_color(MUTED))
                .child(t("settings.groups.desc")),
        );

    let groups = app.group_order();
    if groups.is_empty() {
        return page.child(
            card()
                .flex()
                .flex_col()
                .child(archive_row(app))
                .child(
                    div()
                        .py(px(6.))
                        .text_size(px(11.))
                        .text_color(widgets::text_color(MUTED))
                        .child(t("settings.groups.empty")),
                ),
        );
    }

    let mut rows = div().flex().flex_col();
    rows = rows.child(archive_row(app));
    for group in groups.iter() {
        rows = rows.child(group_row(app, group.clone(), cx));
    }
    page.child(card().flex().flex_col().child(rows))
}

/// 成员计数徽章。
fn count_view(count: usize) -> Div {
    div()
        .h(px(18.))
        .min_w(px(24.))
        .px(px(6.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(99.))
        .bg(color(CARD_HOVER))
        .text_size(px(9.5))
        .text_color(widgets::text_color(MUTED))
        .child(tf(
            "settings.groups.project_count",
            &[("count", &count.to_string())],
        ))
}

/// 归档保留分组行：锁定展示，无任何操作按钮。
fn archive_row(app: &CsmanApp) -> Div {
    let count = app
        .projects
        .iter()
        .filter(|project| crate::model::is_archive_group(&project.group))
        .count();
    div()
        .h(px(34.))
        .flex()
        .items_center()
        .gap(px(9.))
        .rounded(px(5.))
        .child(widgets::icon("box", 14., 0.55))
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .truncate()
                .text_size(px(12.))
                .text_color(widgets::text_color(MUTED))
                .child(t("common.archive")),
        )
        .child(count_view(count))
        .child(
            div()
                .px(px(7.))
                .py(px(2.))
                .rounded(px(99.))
                .border_1()
                .border_color(color(BORDER))
                .text_size(px(9.5))
                .text_color(widgets::text_color(MUTED))
                .child(t("settings.groups.reserved_badge")),
        )
}

fn group_row(app: &CsmanApp, group: String, cx: &mut Context<CsmanApp>) -> Stateful<Div> {
    let count = app
        .projects
        .iter()
        .filter(|project| project.group.trim() == group)
        .count();
    let rename_name = group.clone();
    let remove_name = group.clone();
    div()
        .id(("group-row", widgets::hash_id("group-row", &group)))
        .h(px(34.))
        .flex()
        .items_center()
        .gap(px(9.))
        .rounded(px(5.))
        .child(widgets::icon("folder", 14., 0.55))
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .truncate()
                .text_size(px(12.))
                .text_color(widgets::text_color(TEXT))
                .child(group.clone()),
        )
        .child(count_view(count))
        .child(
            div()
                .id(("group-rename", widgets::hash_id("group-rename", &group)))
                .cursor_pointer()
                .child(widgets::small_button("pencil", false))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.rename_group_source = Some(rename_name.clone());
                    this.open_overlay(Overlay::GroupRename);
                    cx.notify();
                })),
        )
        .child(
            div()
                .id(("group-remove", widgets::hash_id("group-remove", &group)))
                .cursor_pointer()
                .child(widgets::small_button("x", true))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.remove_group_target = Some(remove_name.clone());
                    this.overlay = Some(Overlay::Confirm(ConfirmKind::RemoveGroup));
                    this.overlay_back = None;
                    cx.notify();
                })),
        )
        .child(widgets::drag_handle())
        .on_drag(
            DragGroup {
                name: group.clone(),
            },
            |drag, _, _, cx| {
                cx.new(|_| widgets::DragGhost {
                    label: drag.name.clone().into(),
                })
            },
        )
        .on_drop(cx.listener(move |this, dragged: &DragGroup, _window, cx| {
            if dragged.name != group {
                this.reorder_group(&dragged.name, &group);
                cx.notify();
            }
        }))
}

/// 拖拽时携带的数据：被拖动分组的名称。
struct DragGroup {
    name: String,
}
