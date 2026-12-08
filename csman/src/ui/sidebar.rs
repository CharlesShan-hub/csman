//! 左侧项目栏：顶部工具按钮、搜索、分组折叠、项目行与右键菜单入口。

use std::collections::BTreeMap;

use gpui::{
    Context, Div, FontWeight, MouseButton, MouseDownEvent, ParentElement, Styled, div, prelude::*,
    px,
};

use crate::app::{CsmanApp, MenuKind, Overlay};
use crate::theme::{
    ACCENT, BORDER, CARD, CARD_HOVER, MUTED, SELECTED, SIDEBAR, SIDEBAR_WIDTH, TEXT, color,
};
use crate::ui::widgets;

pub fn render(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> Div {
    app.ensure_search_input(cx);
    let search = app
        .search_input
        .clone()
        .map(IntoElement::into_any_element)
        .unwrap_or_else(|| div().into_any_element());
    let mut panel = div()
        .w(px(SIDEBAR_WIDTH))
        .h_full()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .bg(color(SIDEBAR))
        .overflow_hidden();

    // 标题行
    panel = panel.child(
        div()
            .flex()
            .items_center()
            .gap(px(7.))
            .px(px(16.))
            .pt(px(14.))
            .child(
                div()
                    .text_size(px(20.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(widgets::text_color(TEXT))
                    .child("csman"),
            )
            .child(
                div()
                    .text_size(px(10.))
                    .text_color(widgets::text_color(MUTED))
                    .child(format!("v{}", crate::theme::APP_VERSION)),
            )
            .child(div().flex_1())
            .child(
                header_button("stethoscope")
                    .id("health")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.open_overlay(Overlay::Health);
                        cx.notify();
                    })),
            )
            .child(
                header_button("refresh-cw")
                    .id("refresh")
                    .on_click(cx.listener(|this, _, _, cx| {
                        *this = CsmanApp::load();
                        cx.notify();
                    })),
            )
            .child(
                header_button("settings")
                    .id("open-settings")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.open_settings();
                        cx.notify();
                    })),
            ),
    );

    panel = panel.child(
        div()
            .px(px(16.))
            .pt(px(2.))
            .pb(px(10.))
            .text_size(px(10.))
            .text_color(widgets::text_color(MUTED))
            .child("项目环境管理器"),
    );

    // 搜索 + 添加
    panel = panel.child(
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .px(px(12.))
            .pb(px(8.))
            .child(div().flex_1().min_w(px(0.)).child(search))
            .child(
                div()
                    .id("add-project")
                    .w(px(32.))
                    .h(px(32.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(color(BORDER))
                    .cursor_pointer()
                    .hover(|style| style.bg(color(CARD_HOVER)))
                    .child(
                        div()
                            .text_size(px(16.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(widgets::text_color(ACCENT))
                            .child("＋"),
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.open_overlay(Overlay::Project(None));
                        cx.notify();
                    })),
            ),
    );

    // 项目列表
    let mut list = div()
        .id("project-scroll")
        .flex_1()
        .min_h(px(0.))
        .overflow_y_scroll()
        .px(px(6.))
        .pb(px(8.));

    let groups = group_projects(app);
    if groups.is_empty() {
        list = list.child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(8.))
                .pt(px(48.))
                .px(px(24.))
                .child(widgets::icon("folder", 28., 0.35))
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(widgets::text_color(TEXT))
                        .child(if app.search.is_empty() {
                            "还没有项目"
                        } else {
                            "没有匹配的项目"
                        }),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(widgets::text_color(MUTED))
                        .child(if app.search.is_empty() {
                            "点上方 ＋ 添加第一个项目"
                        } else {
                            "换个关键词试试"
                        }),
                ),
        );
    } else {
        let mut group_index = 0usize;
        for (group, indexes) in groups {
            let collapsed = app.collapsed.contains(&group);
            list = list.child(group_header(&group, indexes.len(), collapsed, group_index, cx));
            group_index += 1;
            if collapsed {
                continue;
            }
            for index in indexes {
                list = list.child(project_row(app, index, cx));
            }
        }
    }
    panel.child(list)
}

fn group_projects(app: &CsmanApp) -> Vec<(String, Vec<usize>)> {
    let keyword = app.search.trim().to_lowercase();
    // 先按 config.yaml 里的分组顺序排，再补上配置里没有的项目分组
    let mut order: Vec<String> = Vec::new();
    for group in &app.config.groups {
        let group = group.trim();
        if !group.is_empty() && !order.iter().any(|item| item.as_str() == group) {
            order.push(group.to_string());
        }
    }
    let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let mut ungrouped: Vec<usize> = Vec::new();
    for (index, project) in app.projects.iter().enumerate() {
        if !keyword.is_empty() {
            let haystack = format!("{} {} {}", project.name, project.path, project.group).to_lowercase();
            if !haystack.contains(&keyword) {
                continue;
            }
        }
        let group = project.group.trim();
        if group.is_empty() {
            ungrouped.push(index);
        } else {
            if !groups.contains_key(group) {
                order.push(group.to_string());
            }
            groups.entry(group.to_string()).or_default().push(index);
        }
    }
    let mut result: Vec<(String, Vec<usize>)> = order
        .into_iter()
        .filter_map(|group| groups.remove(&group).map(|items| (group, items)))
        .collect();
    if !ungrouped.is_empty() {
        result.push(("未分组".into(), ungrouped));
    }
    result
}

fn header_button(icon_name: &'static str) -> Div {
    div()
        .w(px(28.))
        .h(px(28.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(7.))
        .cursor_pointer()
        .hover(|style| style.bg(color(CARD_HOVER)))
        .child(widgets::icon(icon_name, 15., 0.65))
}

fn group_header(
    group: &str,
    count: usize,
    collapsed: bool,
    index: usize,
    cx: &mut Context<CsmanApp>,
) -> impl IntoElement {
    let group_name = group.to_string();
    let toggle_name = group_name.clone();
    div()
        .id(("group", index))
        .h(px(30.))
        .px(px(8.))
        .mt(px(6.))
        .flex()
        .items_center()
        .gap(px(5.))
        .rounded(px(7.))
        .cursor_pointer()
        .hover(|style| style.bg(color(CARD_HOVER)))
        .child(widgets::icon(
            if collapsed { "chevron-right" } else { "chevron-down" },
            12.,
            0.5,
        ))
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .truncate()
                .text_size(px(10.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(widgets::text_color(MUTED))
                .child(group_name),
        )
        .child(
            div()
                .h(px(16.))
                .min_w(px(22.))
                .px(px(6.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(99.))
                .bg(color(CARD))
                .text_size(px(9.))
                .text_color(widgets::text_color(MUTED))
                .child(count.to_string()),
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            this.toggle_group(&toggle_name);
            cx.notify();
        }))
}

fn project_row(app: &CsmanApp, index: usize, cx: &mut Context<CsmanApp>) -> impl IntoElement {
    let project = &app.projects[index];
    let selected = app.selected == Some(index);
    let name = project.name.clone();
    let icon_name = project.icon.clone();
    let color_hex = project.color.clone();

    let mut row = div()
        .id(("project", index))
        .h(px(38.))
        .mx(px(4.))
        .my(px(1.))
        .px(px(6.))
        .flex()
        .items_center()
        .gap(px(8.))
        .rounded(px(8.))
        .cursor_pointer()
        .hover(|style| style.bg(color(CARD_HOVER)))
        .child(
            div()
                .w(px(3.))
                .h(px(18.))
                .flex_shrink_0()
                .rounded(px(2.))
                .bg(if selected { color(ACCENT) } else { color(SIDEBAR) }),
        )
        .child(widgets::avatar(&project.name, &icon_name, &color_hex, 22.))
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .truncate()
                .text_size(px(12.))
                .text_color(widgets::text_color(if selected { TEXT } else { MUTED }))
                .child(name),
        );

    if selected {
        row = row.bg(color(SELECTED));
    }

    row.on_click(cx.listener(move |this, _, _, cx| {
        this.selected = Some(index);
        this.menu = None;
        cx.notify();
    }))
    .on_mouse_down(
        MouseButton::Right,
        cx.listener(move |this, event: &MouseDownEvent, _, cx| {
            this.selected = Some(index);
            this.open_menu(MenuKind::Project, index, event.position.x, event.position.y);
            cx.notify();
        }),
    )
}
