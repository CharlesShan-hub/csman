//! 右侧项目详情：头部操作、脚本网格、各类资源行与空状态。

use gpui::{
    Context, Div, FontWeight, IntoElement, MouseButton, MouseDownEvent, ParentElement, Styled, div,
    prelude::*, px,
};

use crate::actions;
use crate::app::{ConfirmKind, CsmanApp, MenuKind, NotePage, Overlay};
use crate::infra::i18n::{t, tf};
use crate::theme::{
    ACCENT, BG, BORDER, CARD, CARD_HOVER, DANGER, DANGER_SOFT, MUTED, SELECTED, TEXT, WARN, alpha,
    color,
};
use crate::ui::row_actions;
use crate::ui::widgets;

mod header;
mod notes;
mod row;
mod scripts;
mod sections;

use header::*;
use notes::*;
use row::*;
use scripts::*;
use sections::*;

/// 鼠标悬浮在按钮上时把说明写进右下角状态栏，移开时清掉。
pub(super) fn set_hint(app: &mut CsmanApp, hovered: bool, hint: &str) {
    if hovered {
        app.hint = hint.to_string();
    } else if app.hint == hint {
        app.hint.clear();
    }
}

pub fn render(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> impl IntoElement {
    // 备忘录子页面：盖在详情页之上（阅读 / 编辑某条备忘录）
    if app.note_page.is_some() {
        return note_page_view(app, cx);
    }
    let mut scroll = div()
        .id("detail-scroll")
        .flex_1()
        .min_w(px(0.))
        .min_h(px(0.))
        .overflow_y_scroll()
        .bg(color(BG))
        .px(px(12.))
        .pt(px(12.))
        .pb(px(16.));

    if let Some(error) = app.error.clone() {
        scroll = scroll.child(
            div()
                .mb(px(10.))
                .px(px(14.))
                .py(px(10.))
                .rounded(px(10.))
                .border_1()
                .border_color(alpha(DANGER, 0.4))
                .bg(color(DANGER_SOFT))
                .flex()
                .items_center()
                .gap(px(8.))
                .child(widgets::icon("triangle-alert", 15., 0.9))
                .child(
                    div()
                        .flex_1()
                        .text_size(px(12.))
                        .text_color(widgets::text_color(DANGER))
                        .child(error),
                ),
        );
    }

    let Some(index) = app.selected else {
        return scroll.child(empty_state(app, cx));
    };
    if index >= app.projects.len() {
        return scroll.child(empty_state(app, cx));
    }

    let project = &app.projects[index];
    if !project.path_exists {
        scroll = scroll.child(
            div()
                .mb(px(10.))
                .px(px(14.))
                .py(px(9.))
                .rounded(px(10.))
                .border_1()
                .border_color(alpha(WARN, 0.35))
                .bg(color(0x0033_2b16_u32))
                .flex()
                .items_center()
                .gap(px(8.))
                .child(widgets::icon("triangle-alert", 14., 0.85))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(widgets::text_color(WARN))
                        .child(tf("detail.dir_missing", &[("path", &project.path)])),
                ),
        );
    }

    let project = &app.projects[index];
    let is_empty_project = project.scripts.is_empty()
        && project.connections.is_empty()
        && project.databases.is_empty()
        && project.tunnels.is_empty()
        && project.sites.is_empty()
        && project.secrets.is_empty()
        && project.opens.is_empty()
        && project.notes.is_empty();
    let mut sections = scroll.child(header(app, index, cx));
    if is_empty_project {
        return sections.child(empty_project_guide(app, index, cx));
    }
    if !project.scripts.is_empty() {
        sections = sections.child(scripts_section(app, index, cx));
    }
    if !project.connections.is_empty() {
        sections = sections.child(connections_section(app, index, cx));
    }
    if !project.databases.is_empty() {
        sections = sections.child(databases_section(app, index, cx));
    }
    if !project.tunnels.is_empty() {
        sections = sections.child(tunnels_section(app, index, cx));
    }
    if !project.sites.is_empty() {
        sections = sections.child(sites_section(app, index, cx));
    }
    if !project.secrets.is_empty() {
        sections = sections.child(secrets_section(app, index, cx));
    }
    if !project.opens.is_empty() {
        sections = sections.child(opens_section(app, index, cx));
    }
    if !project.notes.is_empty() {
        sections = sections.child(notes_section(app, index, cx));
    }
    sections
}

/// 项目所有区块都空时的引导卡片：小猫 + 支持的功能清单 + 添加入口。
fn empty_project_guide(app: &CsmanApp, index: usize, cx: &mut Context<CsmanApp>) -> Div {
    let features: [(&str, &str, &str); 7] = [
        (
            "terminal",
            t("detail.section.connections"),
            t("detail.feature.connections_desc"),
        ),
        (
            "globe",
            t("detail.section.sites"),
            t("detail.feature.sites_desc"),
        ),
        (
            "database",
            t("detail.section.databases"),
            t("detail.feature.databases_desc"),
        ),
        (
            "key",
            t("detail.section.secrets"),
            t("detail.feature.secrets_desc"),
        ),
        (
            "folder-open",
            t("detail.section.opens"),
            t("detail.feature.opens_desc"),
        ),
        (
            "route",
            t("detail.section.tunnels"),
            t("detail.feature.tunnels_desc"),
        ),
        (
            "file-text",
            t("detail.section.notes"),
            t("detail.feature.notes_desc"),
        ),
    ];

    let mut cells = div().mt(px(2.)).flex().flex_col().gap(px(6.)).w_full();
    for chunk in features.chunks(2) {
        let mut row = div().flex().w_full().gap(px(6.));
        // 每行固定两个等宽格子，保证左右对齐。
        for slot in 0..2 {
            let mut cell = div().flex_1().min_w(px(0.));
            if let Some((icon_name, title, desc)) = chunk.get(slot) {
                cell = cell.child(
                    div()
                        .w_full()
                        .px(px(10.))
                        .py(px(9.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .rounded(px(8.))
                        .border_1()
                        .border_color(color(BORDER))
                        .bg(color(BG))
                        .child(widgets::icon(icon_name, 14., 0.7))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(widgets::text_color(TEXT))
                                        .child(title.to_string()),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .text_color(widgets::text_color(MUTED))
                                        .child(desc.to_string()),
                                ),
                        ),
                );
            }
            row = row.child(cell);
        }
        cells = cells.child(row);
    }

    div()
        .mb(px(10.))
        .px(px(18.))
        .py(px(18.))
        .rounded(px(12.))
        .border_1()
        .border_color(color(BORDER))
        .bg(color(CARD))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(12.))
        .child(widgets::logo(&app.config.logo(), 56.))
        .child(
            div()
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(widgets::text_color(TEXT))
                .child(t("detail.empty.title")),
        )
        .child(
            div()
                .text_size(px(12.))
                .text_color(widgets::text_color(MUTED))
                .child(t("detail.empty.desc")),
        )
        .child(cells)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(5.))
                .child(widgets::icon("terminal", 12., 0.6))
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(widgets::text_color(MUTED))
                        .child(t("detail.empty.justfile_hint")),
                ),
        )
        .child(
            div()
                .id("guide-add")
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                        this.open_menu(
                            MenuKind::AddMenu,
                            index,
                            event.position.x,
                            event.position.y,
                        );
                        cx.notify();
                    }),
                )
                .child(widgets::primary_button(t("detail.empty.add_content"))),
        )
}

fn empty_state(app: &CsmanApp, cx: &mut Context<CsmanApp>) -> Div {
    div()
        .h_full()
        .min_h(px(520.))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(14.))
        .child(widgets::banner(
            &app.config.logo(),
            &app.config.theme_name(),
            500.,
            150.,
            &format!("v{}", crate::theme::APP_VERSION),
        ))
        .child(
            div()
                .text_size(px(17.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(widgets::text_color(TEXT))
                .child(t("detail.empty.select_hint")),
        )
        .child(
            div()
                .id("empty-add")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.open_overlay(Overlay::Project(None));
                    cx.notify();
                }))
                .child(widgets::primary_button(t("detail.empty.add_project"))),
        )
}
