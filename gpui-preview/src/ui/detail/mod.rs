//! 右侧项目详情：头部操作、脚本网格、各类资源行与空状态。

use gpui::{
    Context, Div, FontWeight, IntoElement, MouseButton, MouseDownEvent, ParentElement, Styled, div,
    prelude::*, px,
};

use crate::actions;
use crate::app::{ConfirmKind, CsmanApp, MenuKind, Overlay};
use crate::row_actions;
use crate::theme::{
    ACCENT, BG, BORDER, CARD, CARD_HOVER, DANGER, DANGER_SOFT, MUTED, SELECTED, TEXT, WARN, alpha,
    color,
};
use crate::ui::widgets;

mod header;
mod row;
mod scripts;
mod sections;

use header::*;
use sections::*;
use scripts::*;
use row::*;

/// 鼠标悬浮在按钮上时把说明写进右下角状态栏，移开时清掉。
pub(super) fn set_hint(app: &mut CsmanApp, hovered: bool, hint: &str) {
    if hovered {
        app.hint = hint.to_string();
    } else if app.hint == hint {
        app.hint.clear();
    }
}

pub fn render(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> impl IntoElement {    let mut scroll = div()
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
                .bg(color(0x332b_16u32))
                .flex()
                .items_center()
                .gap(px(8.))
                .child(widgets::icon("triangle-alert", 14., 0.85))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(widgets::text_color(WARN))
                        .child(format!("项目目录不存在：{}", project.path)),
                ),
        );
    }

    let project = &app.projects[index];
    let mut sections = scroll
        .child(header(app, index, cx))
        .child(scripts_section(app, index, cx));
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
    sections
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
                .child("还没有选择项目"),
        )
        .child(
            div()
                .text_size(px(12.))
                .text_color(widgets::text_color(MUTED))
                .child("从左侧选择一个项目，或者先添加一个"),
        )
        .child(
            div()
                .id("empty-add")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.open_overlay(Overlay::Project(None));
                    cx.notify();
                }))
                .child(widgets::primary_button("＋  添加项目")),
        )
}
