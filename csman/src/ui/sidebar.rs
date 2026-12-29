//! 左侧项目栏：顶部工具按钮、搜索、分组折叠、项目行与右键菜单入口。

use std::collections::BTreeMap;

use gpui::{
    Context, Div, FontWeight, MouseButton, MouseDownEvent, ParentElement, Styled, div, prelude::*,
    px,
};

use crate::app::{CsmanApp, MenuKind, Overlay};
use crate::infra::i18n::t;
use crate::theme::{ACCENT, BORDER, CARD, CARD_HOVER, MUTED, SELECTED, SIDEBAR, TEXT, color};
use crate::ui::widgets;

pub fn render_with_width(app: &mut CsmanApp, width: f32, cx: &mut Context<CsmanApp>) -> Div {
    app.ensure_search_input(cx);
    let search = app
        .search_input
        .clone()
        .map(IntoElement::into_any_element)
        .unwrap_or_else(|| div().into_any_element());
    let mut panel = div()
        .w(px(width))
        .h_full()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .bg(color(SIDEBAR))
        .overflow_hidden();

    // 标题行
    panel =
        panel.child(
            div()
                .flex()
                .items_center()
                .gap(px(7.))
                .px(px(12.))
                .pt(px(14.))
                .pb(px(10.))
                .child(
                    div()
                        .text_size(px(20.))
                        .line_height(px(24.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(widgets::text_color(TEXT))
                        .child("csman"),
                )
                // 窄侧栏（默认 260）放不下版本胶囊时隐藏，拖宽后再显示
                .when(width >= 300.0, |row| {
                    row.child(
                        div()
                            .h(px(18.))
                            .px(px(6.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .border_1()
                            .border_color(color(BORDER))
                            .bg(color(CARD))
                            .text_size(px(10.))
                            .line_height(px(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(widgets::text_color(MUTED))
                            .child(format!("v{}", crate::theme::APP_VERSION)),
                    )
                })
                .child(div().flex_1())
                // 顶部按钮簇：用比标题行更小的间距，避免五枚按钮撑出侧栏宽度
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(2.))
                        .child(
                            header_button("sparkles")
                                .id("toggle-ai")
                                .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                                    this.hint = if *hovered {
                                        t("sidebar.ai_hint").to_string()
                                    } else {
                                        String::new()
                                    };
                                    cx.notify();
                                }))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.toggle_ai_panel();
                                    cx.notify();
                                })),
                        )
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
                                    let window = this.window;
                                    *this = CsmanApp::load();
                                    this.window = window;
                                    crate::apply_window_title(window, cx);
                                    cx.notify();
                                })),
                        )
                        .child(
                            header_button("languages")
                                .id("language-menu")
                                .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                                    this.hint = if *hovered {
                                        t("sidebar.language_hint").to_string()
                                    } else {
                                        String::new()
                                    };
                                    cx.notify();
                                }))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, event: &MouseDownEvent, _, cx| {
                                        this.open_menu(
                                            MenuKind::Language,
                                            0,
                                            event.position.x,
                                            event.position.y,
                                        );
                                        cx.notify();
                                    }),
                                ),
                        )
                        .child(header_button("settings").id("open-settings").on_click(
                            cx.listener(|this, _, _, cx| {
                                this.open_settings();
                                cx.notify();
                            }),
                        )),
                ),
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
                header_button(if app.show_hidden_items {
                    "eye"
                } else {
                    "eye-off"
                })
                .id("toggle-hidden-items")
                .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                    this.hint = if *hovered {
                        t("sidebar.toggle_hidden_hint").to_string()
                    } else {
                        String::new()
                    };
                    cx.notify();
                }))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.show_hidden_items = !this.show_hidden_items;
                    cx.notify();
                })),
            )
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
                            t("sidebar.empty_no_projects")
                        } else {
                            t("sidebar.empty_no_match")
                        }),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(widgets::text_color(MUTED))
                        .child(if app.search.is_empty() {
                            t("sidebar.empty_hint_add")
                        } else {
                            t("sidebar.empty_hint_search")
                        }),
                ),
        );
    } else {
        for (group_index, (group, indexes)) in groups.into_iter().enumerate() {
            let collapsed = app.collapsed.contains(&group);
            list = list.child(group_header(
                app,
                &group,
                indexes.len(),
                collapsed,
                group_index,
                cx,
            ));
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
    // 搜索或开了「显示隐藏项」时豁免过滤：隐藏的组 / 项目命中即显示（半透明标注）
    let reveal = !keyword.is_empty() || app.show_hidden_items;
    // 先按 config.yaml 里的分组顺序排（归档保留名跳过），再补上配置里没有的项目分组
    let mut order: Vec<String> = Vec::new();
    for group in &app.config.groups {
        let group = group.trim();
        if group.is_empty() || crate::model::is_archive_group(group) {
            continue;
        }
        if !order.iter().any(|item| item.as_str() == group) {
            order.push(group.to_string());
        }
    }
    let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let mut ungrouped: Vec<usize> = Vec::new();
    let mut archived: Vec<usize> = Vec::new();
    for (index, project) in app.projects.iter().enumerate() {
        if !reveal {
            // 常态：隐藏项目不进列表；隐藏分组在最后统一过滤
            if app
                .config
                .hidden_projects
                .iter()
                .any(|n| n == &project.name)
            {
                continue;
            }
        } else {
            let haystack =
                format!("{} {} {}", project.name, project.path, project.group).to_lowercase();
            if !haystack.contains(&keyword) {
                continue;
            }
        }
        let group = project.group.trim();
        if group.is_empty() {
            ungrouped.push(index);
        } else if crate::model::is_archive_group(group) {
            // 归档组：默认不可见，仅在搜索或开了显示隐藏项时出现
            if !reveal && !app.config.archive_visible {
                continue;
            }
            archived.push(index);
        } else {
            if !groups.contains_key(group) {
                order.push(group.to_string());
            }
            groups.entry(group.to_string()).or_default().push(index);
        }
    }
    let mut result: Vec<(String, Vec<usize>)> = order
        .into_iter()
        .filter(|group| {
            reveal
                || !app
                    .config
                    .hidden_groups
                    .iter()
                    .any(|hidden| hidden == group)
        })
        .filter_map(|group| groups.remove(&group).map(|items| (group, items)))
        .collect();
    if !ungrouped.is_empty() {
        result.push(("未分组".into(), ungrouped));
    }
    // 归档组固定排最末（未分组之后）
    if !archived.is_empty() {
        result.push((crate::model::ARCHIVE_GROUP.into(), archived));
    }
    result
}

/// 分组当前是否处于隐藏态（归档组看 archive_visible，普通组看 hidden_groups）。
fn group_hidden(app: &CsmanApp, group: &str) -> bool {
    if crate::model::is_archive_group(group) {
        !app.config.archive_visible
    } else {
        app.config
            .hidden_groups
            .iter()
            .any(|hidden| hidden == group)
    }
}

fn header_button(icon_name: &'static str) -> Div {
    div()
        .w(px(26.))
        .h(px(26.))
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
    app: &CsmanApp,
    group: &str,
    count: usize,
    collapsed: bool,
    index: usize,
    cx: &mut Context<CsmanApp>,
) -> impl IntoElement {
    let group_name = group.to_string();
    let toggle_name = group_name.clone();
    let eye_name = group_name.clone();
    let menu_name = group_name.clone();
    let is_archive = crate::model::is_archive_group(group);
    // 「未分组」是虚拟组，不提供隐藏 / 右键入口
    let can_hide = !group.is_empty() && group != "未分组";
    let hidden = group_hidden(app, group);
    // 归档 / 未分组是数据哨兵，仅显示时翻译
    let display_name = if is_archive {
        t("common.archive").to_string()
    } else if group == "未分组" {
        t("common.ungrouped").to_string()
    } else {
        group_name
    };

    let mut row = div()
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
        .opacity(if hidden { 0.45 } else { 1.0 })
        .child(widgets::icon(
            if collapsed {
                "chevron-right"
            } else {
                "chevron-down"
            },
            12.,
            if hidden { 0.3 } else { 0.5 },
        ))
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .flex()
                .items_center()
                .gap(px(4.))
                .truncate()
                .child(if is_archive {
                    widgets::icon("box", 11., 0.45)
                } else {
                    div()
                })
                .child(
                    div()
                        .truncate()
                        .text_size(px(10.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(widgets::text_color(MUTED))
                        .child(display_name),
                ),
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
        );
    // 行尾小眼睛只在隐藏态出现（全局眼睛开启时可见），点击取消隐藏；隐藏入口在右键菜单
    if can_hide && hidden {
        row = row.child(
            div()
                .id(("group-eye", index))
                .cursor_pointer()
                .child(widgets::icon("eye-off", 13., 0.55))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.toggle_group_visibility(&eye_name, cx);
                    cx.notify();
                })),
        );
    }
    row.on_click(cx.listener(move |this, _, _, cx| {
        this.toggle_group(&toggle_name);
        cx.notify();
    }))
    .on_mouse_down(
        MouseButton::Right,
        cx.listener(move |this, event: &MouseDownEvent, _, cx| {
            // 隐藏中的分组（含隐藏的归档组）不弹菜单，取消隐藏走行尾小眼睛
            let menu_open = can_hide && (!is_archive || this.config.archive_visible);
            if menu_open {
                this.open_group_menu(&menu_name, event.position.x, event.position.y);
                cx.notify();
            }
        }),
    )
}

fn project_row(app: &CsmanApp, index: usize, cx: &mut Context<CsmanApp>) -> impl IntoElement {
    let project = &app.projects[index];
    let selected = app.selected == Some(index);
    let name = project.name.clone();
    let icon_name = project.icon.clone();
    let color_hex = project.color.clone();
    let hidden = app
        .config
        .hidden_projects
        .iter()
        .any(|hidden| hidden == &project.name);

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
        .opacity(if hidden { 0.45 } else { 1.0 })
        .child(
            div()
                .w(px(3.))
                .h(px(18.))
                .flex_shrink_0()
                .rounded(px(2.))
                .bg(if selected {
                    color(ACCENT)
                } else {
                    color(SIDEBAR)
                }),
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

    // 行尾小眼睛只在隐藏态出现（全局眼睛开启时可见），点击取消隐藏；隐藏入口在右键菜单
    if hidden {
        row = row.child(
            div()
                .id(("project-eye", index))
                .cursor_pointer()
                .child(widgets::icon("eye-off", 13., 0.55))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.toggle_project_visibility(index, cx);
                    cx.notify();
                })),
        );
    }

    if selected {
        row = row.bg(color(SELECTED));
    }

    row.on_click(cx.listener(move |this, _, _, cx| {
        this.selected = Some(index);
        this.menu = None;
        // 换项目就退出备忘录子页面，避免读 / 编辑到另一个项目的同序号备忘录
        this.close_note_page();
        cx.notify();
    }))
    .on_mouse_down(
        MouseButton::Right,
        cx.listener(move |this, event: &MouseDownEvent, _, cx| {
            // 右键只弹菜单不选中项目；点菜单里的操作项时才选中目标（menu.rs handle）
            this.open_menu(MenuKind::Project, index, event.position.x, event.position.y);
            cx.notify();
        }),
    )
}
