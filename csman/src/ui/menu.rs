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
    let items = items(app, kind);

    // 靠近窗口边缘时把菜单往里推，避免右侧或底部被裁掉。
    let viewport = window.viewport_size();
    let viewport_w: f32 = viewport.width.into();
    let viewport_h: f32 = viewport.height.into();
    let panel_w = 192.;
    let panel_h = items.len() as f32 * 30. + 8.;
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

    for (item_index, item) in items.into_iter().enumerate() {
        let danger = item.danger;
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
        if item.id == "add_menu" {
            row = row.child(widgets::icon("chevron-right", 11., 0.4));
        }
        row = row.on_click(cx.listener(move |this, _, _, cx| {
            handle(this, kind, target, item.id, cx);
        }));
        panel = panel.child(row);
    }

    div()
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
        .child(panel)
        .into_any_element()
}

fn items(app: &CsmanApp, kind: MenuKind) -> Vec<Item> {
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
        MenuKind::Script => vec![
            item("script_note", "编辑备注…", "file-text", false),
            item("toggle_hidden", "显示 / 隐藏脚本", "eye-off", false),
        ],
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
                menu.kind = MenuKind::AddMenu;
                menu.x = menu.x + px(24.);
                menu.y = menu.y + px(96.);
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
        "add_connection" => app.open_overlay(Overlay::ProjectConnection),
        "add_database" => app.open_overlay(Overlay::Database(None)),
        "add_site" => app.open_overlay(Overlay::Site(None)),
        "add_secret" => app.open_overlay(Overlay::Secret(None)),
        "add_open" => app.open_overlay(Overlay::Open(None)),
        "add_tunnel" => app.open_overlay(Overlay::Tunnel(None)),
        "script_note" => app.open_overlay(Overlay::ScriptNote(target)),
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
