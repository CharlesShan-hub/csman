//! 弹出菜单：项目右键、详情「添加…」子菜单、资源行「…」菜单与脚本菜单。

use std::path::Path;

use gpui::{Context, ParentElement, Styled, Window, div, prelude::*, px};

use crate::actions;
use crate::app::{ConfirmKind, CsmanApp, MenuKind, Overlay};
use crate::row_actions::{self, RowAction};
use crate::theme::{BORDER, CARD, CARD_HOVER, DANGER, DANGER_SOFT, TEXT, color};
use crate::ui::widgets;

struct Item {
    id: &'static str,
    label: String,
    icon: &'static str,
    danger: bool,
}

pub fn render(
    app: &mut CsmanApp,
    window: &Window,
    cx: &mut Context<CsmanApp>,
) -> impl IntoElement {
    let Some(menu) = app.menu.as_ref() else {
        return div().into_any_element();
    };
    let kind = menu.kind;
    let target = menu.target;
    let menu_items = items(app, kind, target);

    // 靠近窗口边缘时把菜单往里推，避免右侧或底部被裁掉。
    let viewport = window.viewport_size();
    let viewport_w: f32 = viewport.width.into();
    let viewport_h: f32 = viewport.height.into();
    let panel_w = 192.;
    let panel_h = menu_items.len() as f32 * 30. + 8.;
    let x = f32::from(menu.x).min(viewport_w - panel_w - 8.).max(8.);
    let y = f32::from(menu.y).min(viewport_h - panel_h - 8.).max(8.);

    let mut panel = div()
        .id("menu-panel")
        .absolute()
        .left(px(x))
        .top(px(y))
        .w(px(panel_w))
        .p(px(4.))
        .flex()
        .flex_col()
        .rounded(px(9.))
        .border_1()
        .border_color(color(BORDER))
        .bg(color(CARD))
        .on_click(cx.listener(|_, _, _, _| {}));

    // 「添加…」子面板展开状态：悬停行或点击行都会置位；移到其它行时收起。
    let show_add = menu.show_add && matches!(kind, MenuKind::Project);

    for (item_index, item) in menu_items.into_iter().enumerate() {
        let danger = item.danger;
        let is_add = item.id == "add_menu";
        let mut row = div()
            .id(("menu-item", item_index))
            .h(px(30.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(px(6.))
            .cursor_pointer()
            .hover(move |style| {
                style.bg(color(if danger { DANGER_SOFT } else { CARD_HOVER }))
            })
            .child(widgets::icon(item.icon, 13., 0.6))
            .child(
                div()
                    .flex_1()
                    .truncate()
                    .text_size(px(12.))
                    .text_color(widgets::text_color(if danger { DANGER } else { TEXT }))
                    .child(item.label),
            );
        if is_add {
            row = row.child(widgets::icon("chevron-right", 11., 0.4)).on_hover(
                cx.listener(move |this, hovered: &bool, _, cx| {
                    if *hovered {
                        if let Some(menu) = this.menu.as_mut() {
                            if !menu.show_add {
                                menu.show_add = true;
                                cx.notify();
                            }
                        }
                    }
                }),
            );
        } else {
            row = row.on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                if *hovered {
                    if let Some(menu) = this.menu.as_mut() {
                        if menu.show_add {
                            menu.show_add = false;
                            cx.notify();
                        }
                    }
                }
            }));
        }
        row = row.on_click(cx.listener(move |this, _, _, cx| {
            handle(this, kind, target, item.id, cx);
        }));
        panel = panel.child(row);
    }

    let mut layer = div()
        .id("menu-layer")
        .absolute()
        .inset_0()
        .occlude()
        .child(
            div()
                .id("menu-backdrop")
                .absolute()
                .inset_0()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.close_menu();
                    cx.notify();
                })),
        )
        .child(panel);

    // 「添加…」子面板：主菜单右侧浮出，右侧放不下时反向朝左。
    if show_add {
        let sub_items = items(app, MenuKind::AddMenu, target);
        let sub_w = panel_w;
        let sub_h = sub_items.len() as f32 * 30. + 8.;
        let mut sub_x = x + panel_w + 4.;
        if sub_x + sub_w > viewport_w - 8. {
            sub_x = (x - sub_w - 4.).max(8.);
        }
        let sub_y = f32::from(menu.y).min(viewport_h - sub_h - 8.).max(8.);
        let mut sub = div()
            .id("menu-sub-panel")
            .absolute()
            .left(px(sub_x))
            .top(px(sub_y))
            .w(px(sub_w))
            .p(px(4.))
            .flex()
            .flex_col()
            .rounded(px(9.))
            .border_1()
            .border_color(color(BORDER))
            .bg(color(CARD))
            .on_click(cx.listener(|_, _, _, _| {}));
        for (item_index, item) in sub_items.into_iter().enumerate() {
            let danger = item.danger;
            let row = div()
                .id(("menu-sub-item", item_index))
                .h(px(30.))
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(8.))
                .rounded(px(6.))
                .cursor_pointer()
                .hover(move |style| {
                    style.bg(color(if danger { DANGER_SOFT } else { CARD_HOVER }))
                })
                .child(widgets::icon(item.icon, 13., 0.6))
                .child(
                    div()
                        .flex_1()
                        .truncate()
                        .text_size(px(12.))
                        .text_color(widgets::text_color(if danger { DANGER } else { TEXT }))
                        .child(item.label),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    handle(this, MenuKind::AddMenu, target, item.id, cx);
                }));
            sub = sub.child(row);
        }
        layer = layer.child(sub);
    }

    layer.into_any_element()
}

fn items(app: &CsmanApp, kind: MenuKind, target: usize) -> Vec<Item> {
    match kind {
        MenuKind::Project => vec![
            item("open_editor", "用编辑器打开", "square-code", false),
            item("open_folder", "打开目录", "folder-open", false),
            item("edit_project", "修改项目信息", "pencil", false),
            item("add_menu", "添加…", "plus", false),
            item("remove_project", "移出项目", "x", true),
        ],
        MenuKind::AddMenu => vec![
            item("add_connection", "连接", "terminal", false),
            item("add_database", "数据库", "database", false),
            item("add_site", "链接", "globe", false),
            item("add_secret", "密钥", "key", false),
            item("add_open", "打开方式", "folder-open", false),
            item("add_tunnel", "隧道", "route", false),
            item("import_yaml", "从 YAML 导入", "file-code", false),
        ],
        MenuKind::Row(kind) => row_actions::menu_actions(&app.config, kind)
            .into_iter()
            .map(|action| Item {
                id: action.id,
                label: action.label.to_string(),
                icon: action.icon,
                danger: action.danger,
            })
            .collect(),
        MenuKind::Script => {
            let script = app
                .selected
                .and_then(|i| app.projects.get(i))
                .and_then(|project| project.scripts.get(target));
            // 文案随开关状态切换：未开启 → 需要确认执行；已开启 → 取消确认执行
            let confirm_label = if script.map(|s| s.confirm).unwrap_or(false) {
                "取消确认执行"
            } else {
                "需要确认执行"
            };
            let mut items = vec![
                item("script_note", "编辑备注…", "file-text", false),
                item("script_confirm", confirm_label, "shield-check", false),
            ];
            let has_params = script
                .map(|script| !script.params.is_empty())
                .unwrap_or(false);
            if has_params {
                items.push(item("script_args", "修改参数…", "settings", false));
            }
            // 只在有废弃命令（justfile 里已不存在的旧 recipe）时提供迁移入口。
            let has_leftover = app
                .selected
                .and_then(|i| app.projects.get(i))
                .map(|project| !project.historical_scripts.is_empty())
                .unwrap_or(false);
            if has_leftover {
                items.push(item("script_migrate", "迁移数据…", "refresh-cw", false));
            }
            items.push(item("toggle_hidden", "显示 / 隐藏脚本", "eye-off", false));
            items
        }
    }
}

fn item(id: &'static str, label: &str, icon: &'static str, danger: bool) -> Item {
    Item {
        id,
        label: label.to_string(),
        icon,
        danger,
    }
}

fn handle(app: &mut CsmanApp, kind: MenuKind, target: usize, action: &str, cx: &mut Context<CsmanApp>) {
    if let MenuKind::Row(row_kind) = kind {
        actions::row_action(app, row_kind, target, action, cx);
        return;
    }
    match action {
        "add_menu" => {
            if let Some(menu) = app.menu.as_mut() {
                menu.show_add = true;
            }
        }
        "open_editor" => {
            let result = match app.projects.get(target) {
                Some(project) => {
                    let editor = app.config.editor_name();
                    actions::open_editor(Path::new(&project.path), &editor, &app.editors)
                        .map(|_| format!("已用「{editor}」打开：{}", project.name))
                }
                None => Err("未选择项目".into()),
            };
            app.status = result.unwrap_or_else(|err| err);
            app.close_menu();
        }
        "open_folder" => {
            let result = match app.projects.get(target) {
                Some(project) => actions::open_folder(cx, &project.path)
                    .map(|_| format!("已打开目录：{}", project.path)),
                None => Err("未选择项目".into()),
            };
            app.status = result.unwrap_or_else(|err| err);
            app.close_menu();
        }
        "edit_project" => app.open_overlay(Overlay::Project(Some(target))),
        "remove_project" => app.open_overlay(Overlay::Confirm(ConfirmKind::RemoveProject)),
        "add_connection" => app.open_overlay(Overlay::ConnectionPicker),
        "add_database" => app.open_overlay(Overlay::Database(None)),
        "add_site" => app.open_overlay(Overlay::Site(None)),
        "add_secret" => app.open_overlay(Overlay::Secret(None)),
        "add_open" => app.open_overlay(Overlay::Open(None)),
        "add_tunnel" => app.open_overlay(Overlay::Tunnel(None)),
        "script_note" => app.open_overlay(Overlay::ScriptNote(target)),
        "script_args" => {
            if app.selected.is_some() {
                app.open_overlay(Overlay::ScriptArgs {
                    script: target,
                    remember: true,
                });
            }
        }
        "script_migrate" => {
            app.migrate_source = None;
            app.open_overlay(Overlay::ScriptMigrate { script: target });
        }
        "script_confirm" => {
            let confirmed = app
                .selected
                .and_then(|i| app.projects.get(i))
                .and_then(|project| project.scripts.get(target))
                .map(|script| script.confirm)
                .unwrap_or(false);
            app.set_script_confirm(target, !confirmed);
            app.close_menu();
        }
        "toggle_hidden" => {
            app.toggle_script(target);
            app.close_menu();
        }
        "import_yaml" => {
            app.import_text = cx
                .read_from_clipboard()
                .and_then(|item| item.text())
                .unwrap_or_default();
            app.open_overlay(Overlay::ImportYaml);
        }
        other => {
            let hint = row_actions::find("project", other)
                .map(|a| a.hint)
                .unwrap_or(other);
            app.status = format!("{hint}（暂未接入）");
            app.close_menu();
        }
    }
    cx.notify();
}

pub fn _unused(_: &RowAction) {}
