//! 资源行动作目录。
//!
//! 每个动作可以显示在行尾，也可以收进 `…` 菜单；默认位置与顺序集中在 `ACTIONS`。

use crate::infra::i18n::t;
use crate::model::ConfigFile;

#[derive(Clone, Copy)]
pub struct RowAction {
    pub id: &'static str,
    pub label: &'static str,
    pub icon: &'static str,
    pub hint: &'static str,
    pub accent: bool,
    pub danger: bool,
    pub default_inline: bool,
}

/// 动作分组（kind, 标题）；遍历时按当前语言取标题。
pub struct Groups;

impl IntoIterator for Groups {
    type Item = (&'static str, &'static str);
    type IntoIter = std::array::IntoIter<(&'static str, &'static str), 6>;

    fn into_iter(self) -> Self::IntoIter {
        [
            ("connection", t("row_actions.group.connection")),
            ("database", t("row_actions.group.database")),
            ("tunnel", t("row_actions.group.tunnel")),
            ("site", t("row_actions.group.site")),
            ("secret", t("row_actions.group.secret")),
            ("open", t("row_actions.group.open")),
        ]
        .into_iter()
    }
}

pub const GROUPS: Groups = Groups;

fn connection() -> [RowAction; 6] {
    [
        RowAction {
            id: "connect",
            label: t("row_actions.connect.label"),
            icon: "terminal",
            hint: t("row_actions.connect.hint"),
            accent: true,
            danger: false,
            default_inline: true,
        },
        RowAction {
            id: "copy_password",
            label: t("row_actions.copy_password.label"),
            icon: "key",
            hint: t("row_actions.copy_password.hint"),
            accent: false,
            danger: false,
            default_inline: true,
        },
        RowAction {
            id: "copy_command",
            label: t("row_actions.copy_command.label"),
            icon: "file-code",
            hint: t("row_actions.copy_command.hint"),
            accent: false,
            danger: false,
            default_inline: false,
        },
        RowAction {
            id: "edit",
            label: t("row_actions.edit_ssh.label"),
            icon: "pencil",
            hint: t("row_actions.edit_ssh.hint"),
            accent: false,
            danger: false,
            default_inline: false,
        },
        RowAction {
            id: "export",
            label: t("row_actions.export.label"),
            icon: "file-text",
            hint: t("row_actions.export.hint"),
            accent: false,
            danger: false,
            default_inline: false,
        },
        RowAction {
            id: "remove",
            label: t("row_actions.remove_connection.label"),
            icon: "x",
            hint: t("row_actions.remove_connection.hint"),
            accent: false,
            danger: true,
            default_inline: false,
        },
    ]
}

fn database() -> [RowAction; 5] {
    [
        RowAction {
            id: "copy_address",
            label: t("row_actions.copy_address.label"),
            icon: "link",
            hint: t("row_actions.copy_address.hint"),
            accent: false,
            danger: false,
            default_inline: true,
        },
        RowAction {
            id: "copy_password",
            label: t("row_actions.copy_password.label"),
            icon: "key",
            hint: t("row_actions.copy_password.hint_database"),
            accent: false,
            danger: false,
            default_inline: true,
        },
        RowAction {
            id: "edit",
            label: t("row_actions.edit_database.label"),
            icon: "pencil",
            hint: t("row_actions.edit_database.hint"),
            accent: false,
            danger: false,
            default_inline: false,
        },
        RowAction {
            id: "export",
            label: t("row_actions.export.label"),
            icon: "file-text",
            hint: t("row_actions.export.hint"),
            accent: false,
            danger: false,
            default_inline: false,
        },
        RowAction {
            id: "remove",
            label: t("row_actions.remove_database.label"),
            icon: "x",
            hint: t("row_actions.remove_database.hint"),
            accent: false,
            danger: true,
            default_inline: false,
        },
    ]
}

fn tunnel() -> [RowAction; 3] {
    [
        RowAction {
            id: "play",
            label: t("row_actions.play_tunnel.label"),
            icon: "play",
            hint: t("row_actions.play_tunnel.hint"),
            accent: true,
            danger: false,
            default_inline: true,
        },
        RowAction {
            id: "export",
            label: t("row_actions.export.label"),
            icon: "file-text",
            hint: t("row_actions.export.hint"),
            accent: false,
            danger: false,
            default_inline: false,
        },
        RowAction {
            id: "remove",
            label: t("row_actions.remove_tunnel.label"),
            icon: "x",
            hint: t("row_actions.remove_tunnel.hint"),
            accent: false,
            danger: true,
            default_inline: false,
        },
    ]
}

fn site() -> [RowAction; 4] {
    [
        RowAction {
            id: "open",
            label: t("row_actions.open_site.label"),
            icon: "arrow-up-right",
            hint: t("row_actions.open_site.hint"),
            accent: true,
            danger: false,
            default_inline: true,
        },
        RowAction {
            id: "edit",
            label: t("row_actions.edit_site.label"),
            icon: "pencil",
            hint: t("row_actions.edit_site.hint"),
            accent: false,
            danger: false,
            default_inline: false,
        },
        RowAction {
            id: "export",
            label: t("row_actions.export.label"),
            icon: "file-text",
            hint: t("row_actions.export.hint"),
            accent: false,
            danger: false,
            default_inline: false,
        },
        RowAction {
            id: "remove",
            label: t("row_actions.remove_site.label"),
            icon: "x",
            hint: t("row_actions.remove_site.hint"),
            accent: false,
            danger: true,
            default_inline: false,
        },
    ]
}

fn secret() -> [RowAction; 4] {
    [
        RowAction {
            id: "copy_password",
            label: t("row_actions.copy_password.label"),
            icon: "key",
            hint: t("row_actions.copy_password.hint"),
            accent: false,
            danger: false,
            default_inline: true,
        },
        RowAction {
            id: "edit",
            label: t("row_actions.edit_secret.label"),
            icon: "pencil",
            hint: t("row_actions.edit_secret.hint"),
            accent: false,
            danger: false,
            default_inline: false,
        },
        RowAction {
            id: "export",
            label: t("row_actions.export.label"),
            icon: "file-text",
            hint: t("row_actions.export.hint"),
            accent: false,
            danger: false,
            default_inline: false,
        },
        RowAction {
            id: "remove",
            label: t("row_actions.remove_secret.label"),
            icon: "x",
            hint: t("row_actions.remove_secret.hint"),
            accent: false,
            danger: true,
            default_inline: false,
        },
    ]
}

fn open() -> [RowAction; 4] {
    [
        RowAction {
            id: "open",
            label: t("common.open"),
            icon: "folder-open",
            hint: t("row_actions.open.hint"),
            accent: true,
            danger: false,
            default_inline: true,
        },
        RowAction {
            id: "edit",
            label: t("row_actions.edit_open.label"),
            icon: "pencil",
            hint: t("row_actions.edit_open.hint"),
            accent: false,
            danger: false,
            default_inline: false,
        },
        RowAction {
            id: "export",
            label: t("row_actions.export.label"),
            icon: "file-text",
            hint: t("row_actions.export.hint"),
            accent: false,
            danger: false,
            default_inline: false,
        },
        RowAction {
            id: "remove",
            label: t("row_actions.remove_open.label"),
            icon: "x",
            hint: t("row_actions.remove_open.hint"),
            accent: false,
            danger: true,
            default_inline: false,
        },
    ]
}

pub fn catalog(kind: &str) -> Vec<RowAction> {
    match kind {
        "connection" => connection().to_vec(),
        "database" => database().to_vec(),
        "tunnel" => tunnel().to_vec(),
        "site" => site().to_vec(),
        "secret" => secret().to_vec(),
        "open" => open().to_vec(),
        _ => Vec::new(),
    }
}

/// 按配置顺序返回动作；配置里缺失的按目录顺序补在末尾。
pub fn ordered(config: &ConfigFile, kind: &str) -> Vec<RowAction> {
    let actions = catalog(kind);
    let Some(saved) = config.action_order(kind) else {
        return actions;
    };
    let mut result = Vec::with_capacity(actions.len());
    for id in saved {
        if let Some(action) = actions.iter().find(|a| a.id == id)
            && !result.iter().any(|a: &RowAction| a.id == action.id) {
                result.push(*action);
            }
    }
    for action in actions {
        if !result.iter().any(|a| a.id == action.id) {
            result.push(action);
        }
    }
    result
}

pub fn inline_ids(config: &ConfigFile, kind: &str) -> Vec<&'static str> {
    ordered(config, kind)
        .into_iter()
        .filter(|action| config.row_action_on(kind, action.id, action.default_inline))
        .map(|action| action.id)
        .collect()
}

/// 行尾「…」菜单里的固定项，跟随「导出 YAML」的位置排列。
fn import_yaml() -> RowAction {
    RowAction {
        id: "import_yaml",
        label: t("row_actions.import_yaml.label"),
        icon: "file-text",
        hint: t("row_actions.import_yaml.hint"),
        accent: false,
        danger: false,
        default_inline: false,
    }
}

pub fn menu_actions(config: &ConfigFile, kind: &str) -> Vec<RowAction> {
    let mut result = Vec::new();
    let mut has_import = false;
    for action in ordered(config, kind) {
        if config.row_action_on(kind, action.id, action.default_inline) {
            // 导出在行尾时，导入仍留在菜单里原本的位置。
            if action.id == "export" {
                result.push(import_yaml());
                has_import = true;
            }
            continue;
        }
        result.push(action);
        if action.id == "export" {
            result.push(import_yaml());
            has_import = true;
        }
    }
    if !result.is_empty() && !has_import {
        result.push(import_yaml());
    }
    result
}

pub fn find(kind: &str, id: &str) -> Option<RowAction> {
    catalog(kind).into_iter().find(|action| action.id == id)
}
