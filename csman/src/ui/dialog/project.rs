use super::*;

use crate::infra::i18n::{t, tf};
use gpui::{Context, Div};

pub(super) fn project_form(
    app: &mut CsmanApp,
    index: Option<usize>,
    cx: &mut Context<CsmanApp>,
) -> (&'static str, f32, Div, Div) {
    let color_input = app
        .form
        .as_ref()
        .and_then(|form| form.field("color"))
        .cloned();

    let body = div()
        .child(input_field(app, "name", t("dialog.project.name_label")))
        .child(browse_field(
            app,
            "path",
            t("dialog.project.path_label"),
            t("dialog.project.browse_dir"),
            true,
            cx,
        ))
        .child(group_selector(app, cx))
        .child(input_field(
            app,
            "description",
            t("dialog.project.description_label"),
        ))
        // 头像颜色：色板点选 + 右侧显示当前值（代替输入框）
        .child(
            div()
                .mb(px(6.))
                .flex()
                .items_center()
                .justify_between()
                .child(widgets::field_label(t("dialog.project.avatar_color_label")))
                .child(color_value_view(app, cx)),
        )
        // 头像颜色：固定两排各 10 个圆形色块，整齐排列
        .child(color_swatches(app, &color_input, cx))
        // 图标：行内当前值 + 搜索框 + 网格（内置全量名单，未下载的点击联网拉取）
        .child(
            div()
                .mb(px(6.))
                .flex()
                .items_center()
                .justify_between()
                .child(widgets::field_label(t("dialog.project.icon_label")))
                .child(icon_value_view(app, cx)),
        )
        .child(input_field(
            app,
            "icon_search",
            t("dialog.project.icon_search_label"),
        ))
        .child(icon_grid(app, cx))
        // 预览实时跟随（改名 / 换色 / 换图标立即看到效果）
        .child(
            div()
                .mt(px(10.))
                .flex()
                .items_center()
                .gap(px(8.))
                .child(widgets::avatar(
                    form_value(app, "name", cx).trim(),
                    form_value(app, "icon", cx).trim(),
                    form_value(app, "color", cx).trim().trim_start_matches('#'),
                    34.,
                ))
                .child(
                    div()
                        .flex_1()
                        .text_size(px(12.))
                        .text_color(widgets::text_color(MUTED))
                        .child(if form_value(app, "icon", cx).trim().is_empty() {
                            t("dialog.project.icon_auto").to_string()
                        } else {
                            form_value(app, "icon", cx).trim().to_string()
                        }),
                ),
        );

    let footer = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(cancel_button(cx))
        .child(save_button(Overlay::Project(index), cx));

    (
        if index.is_some() {
            t("dialog.project.title_edit")
        } else {
            t("dialog.project.title_add")
        },
        500.,
        body,
        footer,
    )
}

const ICONS: [&str; 44] = [
    // 目录 / 代码
    "folder",
    "folder-code",
    "folder-git-2",
    "code",
    "square-code",
    "file-code",
    "git-branch",
    // 服务 / 数据
    "server",
    "database",
    "hard-drive",
    "cloud",
    "network",
    "router",
    "cable",
    // 构建 / 工具
    "terminal",
    "box",
    "package",
    "layers",
    "cpu",
    "hammer",
    "wrench",
    "bug",
    // 科研 / 安全
    "flask-conical",
    "test-tube",
    "brain",
    "key",
    "shield-check",
    // 界面 / 产品
    "globe",
    "monitor",
    "smartphone",
    "rocket",
    "zap",
    // 文档 / 学习 / 生活
    "briefcase",
    "book-open",
    "graduation-cap",
    "gamepad-2",
    "music",
    "camera",
    "heart",
    "star",
    "leaf",
    "coffee",
    "bot",
    "palette",
];

/// 分组选择：label 行（当前值）+ 常驻组列表（点选写回 group 字段）+「新建分组」就地展开。
/// group 字段仍留在 FormState 里作值容器：dirty 检测与保存读取路径不变。
fn group_selector(app: &CsmanApp, cx: &mut Context<CsmanApp>) -> Div {
    let group_input = app
        .form
        .as_ref()
        .and_then(|form| form.field("group"))
        .cloned();
    let raw = form_value(app, "group", cx).trim().to_string();
    let current = if raw.is_empty() {
        t("common.ungrouped").to_string()
    } else if crate::model::is_archive_group(&raw) {
        t("common.archive").to_string()
    } else {
        raw.clone()
    };

    // 选项：(值, 显示名, 是否归档组)。普通组跳过归档残留；未分组的值是空串；
    // 编辑归档项目时兜底加归档组。
    let mut options: Vec<(String, String, bool)> = app
        .group_order()
        .into_iter()
        .filter(|g| !crate::model::is_archive_group(g))
        .map(|g| (g.clone(), g, false))
        .collect();
    options.push((String::new(), t("common.ungrouped").to_string(), false));
    if crate::model::is_archive_group(&raw) {
        options.push((raw.clone(), t("common.archive").to_string(), true));
    }

    let mut body = div().mb(px(10.)).flex().flex_col().gap(px(4.));
    body = body.child(
        div()
            .mb(px(2.))
            .flex()
            .items_center()
            .justify_between()
            .child(widgets::field_label(t("dialog.project.group_label")))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(widgets::icon("folder", 13., 0.6))
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(widgets::text_color(MUTED))
                            .child(tf(
                                "dialog.project.group_current",
                                &[("current", current.as_str())],
                            )),
                    ),
            ),
    );

    // 「新建分组」就地展开：输入框 + ✓确认 + ×取消
    if let Some(new_input) = app.group_new_input.clone() {
        body = body.child(
            div()
                .mb(px(2.))
                .flex()
                .items_center()
                .gap(px(4.))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .h(px(30.))
                        .px(px(8.))
                        .rounded(px(7.))
                        .border_1()
                        .border_color(color(BORDER))
                        .bg(color(BG))
                        .child(new_input),
                )
                .child(
                    div()
                        .id("group-new-confirm")
                        .cursor_pointer()
                        .child(widgets::small_button("check", false))
                        .on_click(cx.listener(|this, _, _, cx| {
                            let name = this
                                .group_new_input
                                .as_ref()
                                .map(|input| input.read(cx).content().trim().to_string())
                                .unwrap_or_default();
                            match this.create_group(&name) {
                                Ok(()) => {
                                    let name = name.trim().to_string();
                                    if let Some(input) = this
                                        .form
                                        .as_ref()
                                        .and_then(|form| form.field("group"))
                                        .cloned()
                                    {
                                        input.update(cx, |input, cx| input.set_content(&name, cx));
                                    }
                                    this.group_new_input = None;
                                    this.show_toast(
                                        true,
                                        tf(
                                            "dialog.project.group_created",
                                            &[("name", name.as_str())],
                                        ),
                                        cx,
                                    );
                                }
                                Err(err) => this.status = err,
                            }
                            cx.notify();
                        })),
                )
                .child(
                    div()
                        .id("group-new-cancel")
                        .cursor_pointer()
                        .child(widgets::small_button("x", true))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.group_new_input = None;
                            cx.notify();
                        })),
                ),
        );
    }

    for (option_index, (value, label, is_archive)) in options.iter().enumerate() {
        let selected = *value == raw;
        let target = group_input.clone();
        let value = value.clone();
        let label = label.clone();
        let archive_flag = *is_archive;
        body = body.child(
            div()
                .id(("group-option", option_index))
                .h(px(28.))
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(8.))
                .rounded(px(7.))
                .border_1()
                .border_color(if selected {
                    color(ACCENT)
                } else {
                    color(0x0000_0000u32)
                })
                .bg(if selected {
                    color(CARD_HOVER)
                } else {
                    color(0x0000_0000u32)
                })
                .cursor_pointer()
                .hover(|style| style.bg(color(CARD_HOVER)))
                .child(widgets::icon(
                    "folder",
                    13.,
                    if selected { 0.8 } else { 0.5 },
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .truncate()
                        .text_size(px(12.))
                        .text_color(widgets::text_color(if selected { TEXT } else { MUTED }))
                        .child(label),
                )
                .child(if archive_flag {
                    div()
                        .text_size(px(10.))
                        .text_color(widgets::text_color(MUTED))
                        .child(t("dialog.project.archive_group_tag"))
                } else {
                    div()
                })
                .on_click(cx.listener(move |_, _, _, cx| {
                    if let Some(input) = target.as_ref() {
                        input.update(cx, |input, cx| input.set_content(&value, cx));
                    }
                    cx.notify();
                })),
        );
    }

    // 「＋ 新建分组…」入口：展开就地输入框
    body = body.child(
        div()
            .id("group-new-toggle")
            .h(px(28.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(6.))
            .rounded(px(7.))
            .cursor_pointer()
            .hover(|style| style.bg(color(CARD_HOVER)))
            .child(widgets::icon("plus", 12., 0.6))
            .child(
                div()
                    .text_size(px(11.5))
                    .text_color(widgets::text_color(MUTED))
                    .child(if app.group_new_input.is_some() {
                        t("dialog.project.new_group_placeholder_active")
                    } else {
                        t("dialog.project.new_group_placeholder")
                    }),
            )
            .on_click(cx.listener(|this, _, _, cx| {
                if this.group_new_input.is_none() {
                    let input = cx.new(|cx| {
                        TextInput::new(t("dialog.project.new_group_input_placeholder"), "", cx)
                    });
                    this.group_new_input = Some(input);
                }
                cx.notify();
            })),
    );
    body
}

/// 头像颜色色板：固定两排各 10 个圆形色块，点选写入 color 字段。
fn color_swatches(
    app: &CsmanApp,
    color_input: &Option<Entity<TextInput>>,
    cx: &mut Context<CsmanApp>,
) -> Div {
    let current = form_value(app, "color", cx)
        .trim()
        .trim_start_matches('#')
        .to_string();
    let mut board = div().mb(px(10.)).flex().flex_col().gap(px(6.));
    for row in crate::theme::AVATAR_COLORS.chunks(10) {
        let mut line = div().flex().gap(px(6.));
        for value in row {
            let target = color_input.clone();
            let hex = format!("{value:06x}");
            let selected = current == hex;
            line = line.child(
                div()
                    .id(("avatar-color", *value))
                    .w(px(22.))
                    .h(px(22.))
                    .rounded(px(99.))
                    .bg(color(*value))
                    .border_2()
                    .border_color(if selected {
                        color(ACCENT)
                    } else {
                        color(0x0000_0000u32)
                    })
                    .cursor_pointer()
                    .hover(|style| style.border_color(alpha(0x00ff_ffff_u32, 0.5)))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        if let Some(input) = target.as_ref() {
                            input.update(cx, |input, cx| input.set_content(&hex, cx));
                        }
                        cx.notify();
                    })),
            );
        }
        board = board.child(line);
    }
    board
}

/// 颜色行右侧的当前值视图：色块 + （hex），代替输入框。
fn color_value_view(app: &CsmanApp, cx: &mut Context<CsmanApp>) -> Div {
    let raw = form_value(app, "color", cx)
        .trim()
        .trim_start_matches('#')
        .to_string();
    let tint = u32::from_str_radix(&raw, 16)
        .ok()
        .filter(|_| raw.len() == 6);
    let mut row = div().flex().items_center().gap(px(6.));
    row = row.child(
        div()
            .w(px(16.))
            .h(px(16.))
            .rounded(px(99.))
            .bg(color(tint.unwrap_or(0x0044_4444_u32)))
            .border_1()
            .border_color(color(BORDER)),
    );
    row = row.child(
        div()
            .text_size(px(11.))
            .text_color(widgets::text_color(MUTED))
            .child(if raw.is_empty() {
                t("dialog.project.auto_short").to_string()
            } else {
                tf("dialog.project.color_current", &[("value", raw.as_str())])
            }),
    );
    row
}

/// 图标行右侧的当前值视图：图标预览 + （名字），代替输入框。
fn icon_value_view(app: &CsmanApp, cx: &mut Context<CsmanApp>) -> Div {
    let name = form_value(app, "icon", cx).trim().to_string();
    let mut row = div().flex().items_center().gap(px(6.));
    if name.is_empty() {
        row = row.child(
            div()
                .text_size(px(11.))
                .text_color(widgets::text_color(MUTED))
                .child(t("dialog.project.auto_short")),
        );
    } else {
        if crate::infra::bundled::icon_available(&name) {
            row = row.child(widgets::icon(&name, 14., 0.65));
        }
        row = row.child(
            div()
                .text_size(px(11.))
                .text_color(widgets::text_color(MUTED))
                .child(tf(
                    "dialog.project.icon_current",
                    &[("name", name.as_str())],
                )),
        );
    }
    row
}

/// 后台预取下一批未缓存图标：图标网格渲染时触发，下载完成回调里链式补批
/// （不依赖重渲染推进）；最多 4 个并发在途，换搜索词重置名单，
/// 弹窗不再是项目表单就停，队列永不堆积。
fn spawn_prefetch_batch(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) {
    if !matches!(app.overlay, Some(Overlay::Project(_))) {
        return;
    }
    let query = form_value(app, "icon_search", cx).trim().to_lowercase();
    if query.is_empty() {
        return;
    }
    let names = crate::actions::search_icons(&query, 66);
    let prefetch = &mut app.icon_prefetch;
    if prefetch.query != query {
        prefetch.query = query.clone();
        prefetch.tried.clear();
        prefetch.in_flight = 0;
    }
    let slots = 4usize.saturating_sub(prefetch.in_flight);
    let batch: Vec<String> = names
        .iter()
        .filter(|name| {
            !name.is_empty()
                && !crate::infra::bundled::icon_available(name.as_str())
                && !prefetch.tried.contains(*name)
        })
        .take(slots)
        .cloned()
        .collect();
    for name in &batch {
        prefetch.tried.insert(name.clone());
    }
    prefetch.in_flight += batch.len();
    for name in batch {
        let task = cx
            .background_executor()
            .spawn(async move { crate::actions::download_icon(&name) });
        cx.spawn(async move |weak, cx| {
            let _ = task.await;
            weak.update(cx, |app, cx| {
                app.icon_prefetch.in_flight = app.icon_prefetch.in_flight.saturating_sub(1);
                // 完成一个就在回调里补下一个，推进不依赖界面重绘
                spawn_prefetch_batch(app, cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

/// 图标选择列表：无搜索词时显示「自动 + 精选本地图标」；有词时过滤全量名单（本地优先）。
/// 两列 key:value——左列完整英文名，右列图标预览；未缓存的先只有名字，
/// 后台按最多 4 个并发预取进本地缓存，完成后图标自动出现。
/// 列表不自设滚动区，随弹窗整体滚动，避免双层滚动条打架。
fn icon_grid(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> Div {
    let icon_input = app
        .form
        .as_ref()
        .and_then(|form| form.field("icon"))
        .cloned();
    let query = form_value(app, "icon_search", cx).trim().to_lowercase();
    let icon_value = form_value(app, "icon", cx).trim().to_string();
    let names: Vec<String> = if query.is_empty() {
        std::iter::once(String::new())
            .chain(ICONS.iter().map(|s| s.to_string()))
            .collect()
    } else {
        crate::actions::search_icons(&query, 66)
    };

    // 后台预取：由独立函数负责入队（渲染时触发 + 完成回调链式补批）
    spawn_prefetch_batch(app, cx);

    // key:value 两列：左列完整英文名，右列图标预览；未缓存的等预取完成后图标自动出现
    let mut list = div().flex().flex_col().gap(px(2.)).w_full();
    if names.is_empty() {
        list = list.child(
            div()
                .py(px(10.))
                .text_size(px(11.))
                .text_color(widgets::text_color(MUTED))
                .child(t("dialog.project.icon_empty")),
        );
    }
    for pair in names.chunks(2) {
        let mut line = div().flex().gap(px(2.));
        for name in pair {
            let available = name.is_empty() || crate::infra::bundled::icon_available(name);
            let selected = icon_value == name.as_str();
            let target = icon_input.clone();
            let download_name = name.clone();
            let select_name = name.clone();
            let label = if name.is_empty() {
                t("dialog.project.icon_auto").to_string()
            } else {
                name.clone()
            };
            let mut row = div()
                .id(("project-icon", widgets::hash_id("project-icon", name)))
                .flex_1()
                .min_w(px(0.))
                .h(px(28.))
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(8.))
                .rounded(px(6.))
                .cursor_pointer()
                .bg(color(if selected { CARD_HOVER } else { CARD }))
                .border_1()
                .border_color(if selected {
                    color(ACCENT)
                } else {
                    color(BORDER)
                })
                .hover(|style| style.bg(color(CARD_HOVER)))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .truncate()
                        .text_size(px(11.))
                        .text_color(widgets::text_color(if selected || available {
                            TEXT
                        } else {
                            MUTED
                        }))
                        .child(label),
                );
            if available && !name.is_empty() {
                row = row.child(widgets::icon(name, 16., 0.7));
            }
            row = row.on_click(cx.listener(move |this, _, _, cx| {
                if available {
                    if let Some(input) = target.as_ref() {
                        input.update(cx, |input, cx| input.set_content(&select_name, cx));
                    }
                } else {
                    match crate::actions::download_icon(&download_name) {
                        Ok(()) => {
                            if let Some(input) = target.as_ref() {
                                input.update(cx, |input, cx| input.set_content(&download_name, cx));
                            }
                            this.show_toast(
                                true,
                                tf(
                                    "dialog.project.icon_downloaded",
                                    &[("name", download_name.as_str())],
                                ),
                                cx,
                            );
                        }
                        Err(err) => this.status = err,
                    }
                }
                cx.notify();
            }));
            line = line.child(row);
        }
        list = list.child(line);
    }
    list
}
