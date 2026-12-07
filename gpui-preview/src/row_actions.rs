//! 资源行动作目录，对应 Python 版 `row_actions.py`。
//!
//! 每个动作可以显示在行尾，也可以收进 `…` 菜单；默认值保持与 Python 版一致。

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

pub const GROUPS: [(&str, &str); 6] = [
    ("connection", "SSH 连接"),
    ("database", "数据库"),
    ("tunnel", "隧道"),
    ("site", "链接"),
    ("secret", "密钥"),
    ("open", "打开方式"),
];

const CONNECTION: [RowAction; 6] = [
    RowAction {
        id: "connect",
        label: "连接（终端）",
        icon: "terminal",
        hint: "连接 · 在新终端 SSH",
        accent: true,
        danger: false,
        default_inline: true,
    },
    RowAction {
        id: "copy_password",
        label: "复制密码",
        icon: "key",
        hint: "复制密码",
        accent: false,
        danger: false,
        default_inline: true,
    },
    RowAction {
        id: "copy_command",
        label: "复制 SSH 命令",
        icon: "file-code",
        hint: "复制 SSH 命令",
        accent: false,
        danger: false,
        default_inline: false,
    },
    RowAction {
        id: "edit",
        label: "修改 SSH 信息",
        icon: "pencil",
        hint: "修改 SSH 信息",
        accent: false,
        danger: false,
        default_inline: false,
    },
    RowAction {
        id: "export",
        label: "导出 YAML",
        icon: "file-text",
        hint: "导出 YAML · 复制到剪贴板",
        accent: false,
        danger: false,
        default_inline: false,
    },
    RowAction {
        id: "remove",
        label: "移出连接",
        icon: "x",
        hint: "移出连接",
        accent: false,
        danger: true,
        default_inline: false,
    },
];

const DATABASE: [RowAction; 5] = [
    RowAction {
        id: "copy_address",
        label: "复制地址",
        icon: "link",
        hint: "复制数据库地址",
        accent: false,
        danger: false,
        default_inline: true,
    },
    RowAction {
        id: "copy_password",
        label: "复制密码",
        icon: "key",
        hint: "复制数据库密码",
        accent: false,
        danger: false,
        default_inline: true,
    },
    RowAction {
        id: "edit",
        label: "编辑数据库",
        icon: "pencil",
        hint: "编辑数据库",
        accent: false,
        danger: false,
        default_inline: false,
    },
    RowAction {
        id: "export",
        label: "导出 YAML",
        icon: "file-text",
        hint: "导出 YAML · 复制到剪贴板",
        accent: false,
        danger: false,
        default_inline: false,
    },
    RowAction {
        id: "remove",
        label: "移出数据库",
        icon: "x",
        hint: "移出数据库",
        accent: false,
        danger: true,
        default_inline: false,
    },
];

const TUNNEL: [RowAction; 3] = [
    RowAction {
        id: "play",
        label: "启动隧道",
        icon: "play",
        hint: "启动隧道",
        accent: true,
        danger: false,
        default_inline: true,
    },
    RowAction {
        id: "export",
        label: "导出 YAML",
        icon: "file-text",
        hint: "导出 YAML · 复制到剪贴板",
        accent: false,
        danger: false,
        default_inline: false,
    },
    RowAction {
        id: "remove",
        label: "移出隧道",
        icon: "x",
        hint: "移出隧道",
        accent: false,
        danger: true,
        default_inline: false,
    },
];

const SITE: [RowAction; 4] = [
    RowAction {
        id: "open",
        label: "打开链接",
        icon: "arrow-up-right",
        hint: "打开 · 在浏览器访问",
        accent: true,
        danger: false,
        default_inline: true,
    },
    RowAction {
        id: "edit",
        label: "修改链接",
        icon: "pencil",
        hint: "修改链接",
        accent: false,
        danger: false,
        default_inline: false,
    },
    RowAction {
        id: "export",
        label: "导出 YAML",
        icon: "file-text",
        hint: "导出 YAML · 复制到剪贴板",
        accent: false,
        danger: false,
        default_inline: false,
    },
    RowAction {
        id: "remove",
        label: "移出链接",
        icon: "x",
        hint: "移出链接",
        accent: false,
        danger: true,
        default_inline: false,
    },
];

const SECRET: [RowAction; 4] = [
    RowAction {
        id: "copy_password",
        label: "复制密码",
        icon: "key",
        hint: "复制密码",
        accent: false,
        danger: false,
        default_inline: true,
    },
    RowAction {
        id: "edit",
        label: "修改密钥",
        icon: "pencil",
        hint: "修改密钥",
        accent: false,
        danger: false,
        default_inline: false,
    },
    RowAction {
        id: "export",
        label: "导出 YAML",
        icon: "file-text",
        hint: "导出 YAML · 复制到剪贴板",
        accent: false,
        danger: false,
        default_inline: false,
    },
    RowAction {
        id: "remove",
        label: "移出密钥",
        icon: "x",
        hint: "移出密钥",
        accent: false,
        danger: true,
        default_inline: false,
    },
];

const OPEN: [RowAction; 4] = [
    RowAction {
        id: "open",
        label: "打开",
        icon: "folder-open",
        hint: "打开 · 用该方式打开项目",
        accent: true,
        danger: false,
        default_inline: true,
    },
    RowAction {
        id: "edit",
        label: "修改打开方式",
        icon: "pencil",
        hint: "修改打开方式",
        accent: false,
        danger: false,
        default_inline: false,
    },
    RowAction {
        id: "export",
        label: "导出 YAML",
        icon: "file-text",
        hint: "导出 YAML · 复制到剪贴板",
        accent: false,
        danger: false,
        default_inline: false,
    },
    RowAction {
        id: "remove",
        label: "移出打开方式",
        icon: "x",
        hint: "移出打开方式",
        accent: false,
        danger: true,
        default_inline: false,
    },
];

pub fn catalog(kind: &str) -> &'static [RowAction] {
    match kind {
        "connection" => &CONNECTION,
        "database" => &DATABASE,
        "tunnel" => &TUNNEL,
        "site" => &SITE,
        "secret" => &SECRET,
        "open" => &OPEN,
        _ => &[],
    }
}

/// 按配置顺序返回动作；配置里缺失的按目录顺序补在末尾。
pub fn ordered(config: &ConfigFile, kind: &str) -> Vec<RowAction> {
    let actions = catalog(kind);
    let Some(saved) = config.action_order(kind) else {
        return actions.to_vec();
    };
    let mut result = Vec::with_capacity(actions.len());
    for id in saved {
        if let Some(action) = actions.iter().find(|a| a.id == id) {
            if !result.iter().any(|a: &RowAction| a.id == action.id) {
                result.push(*action);
            }
        }
    }
    for action in actions {
        if !result.iter().any(|a| a.id == action.id) {
            result.push(*action);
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

/// 行尾「…」菜单里的固定项，跟随「导出 YAML」的位置，与 Python 版一致。
pub const IMPORT_YAML: RowAction = RowAction {
    id: "import_yaml",
    label: "导入 YAML",
    icon: "file-text",
    hint: "从 YAML 导入",
    accent: false,
    danger: false,
    default_inline: false,
};

pub fn menu_actions(config: &ConfigFile, kind: &str) -> Vec<RowAction> {
    let mut result = Vec::new();
    let mut has_import = false;
    for action in ordered(config, kind) {
        if config.row_action_on(kind, action.id, action.default_inline) {
            // 导出在行尾时，导入仍留在菜单里原本的位置。
            if action.id == "export" {
                result.push(IMPORT_YAML);
                has_import = true;
            }
            continue;
        }
        result.push(action);
        if action.id == "export" {
            result.push(IMPORT_YAML);
            has_import = true;
        }
    }
    if !result.is_empty() && !has_import {
        result.push(IMPORT_YAML);
    }
    result
}

pub fn find(kind: &str, id: &str) -> Option<RowAction> {
    catalog(kind).iter().copied().find(|action| action.id == id)
}
