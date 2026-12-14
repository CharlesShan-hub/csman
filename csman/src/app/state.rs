use gpui::{Entity, Pixels};

use crate::ui::input::TextInput;

pub const SETTINGS_PAGES: [&str; 10] = [
    "连接",
    "编辑器",
    "行内操作",
    "分组",
    "界面",
    "图标",
    "命令行",
    "备份与恢复",
    "存储",
    "介绍",
];

/// 当前显示的弹窗。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Overlay {
    Project(Option<usize>),
    Connection(Option<usize>),
    /// 为当前项目新建一条全局连接，并在保存后自动引用。
    ProjectConnection,
    Editor(Option<usize>),
    Site(Option<usize>),
    Tunnel(Option<usize>),
    Secret(Option<usize>),
    Database(Option<usize>),
    Open(Option<usize>),
    ScriptNote(usize),
    /// 脚本参数弹窗：`remember = true` 是右键「修改参数」，`false` 是缺参数时运行前填写。
    ScriptArgs { script: usize, remember: bool },
    /// 脚本数据迁移弹窗：把残留 / 其它脚本的备注、参数、隐藏状态迁到该脚本。
    ScriptMigrate { script: usize },
    /// 参数面板：项目变量（justfile）与脚本参数的集中管理。
    ScriptVars,
    /// 项目变量编辑弹窗：值 + 可选值（scope）；变量名在 app.editing_var。
    JustVarEdit,
    BackupExport,
    BackupRestore,
    ImportYaml,
    ConnectionPicker,
    Health,
    Confirm(ConfirmKind),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ConfirmKind {
    RemoveProject,
    RemoveConnection(usize),
    DeleteConnection(usize),
    RemoveEditor(usize),
    RemoveSite(usize),
    RemoveTunnel(usize),
    RemoveSecret(usize),
    RemoveDatabase(usize),
    RemoveOpen(usize),
    ResetRowActions,
    /// 运行开启了「运行前确认」的脚本。
    RunScript { script: usize },
}

#[derive(Clone, Copy)]
pub enum MenuKind {
    Project,
    AddMenu,
    Row(&'static str),
    Script,
}

pub struct MenuState {
    pub kind: MenuKind,
    pub target: usize,
    pub x: Pixels,
    pub y: Pixels,
    /// 项目右键菜单的「添加…」子面板是否展开（悬停或点击行时置位）。
    pub show_add: bool,
}

pub struct SettingsState {
    pub active: usize,
    pub search: Option<Entity<TextInput>>,
}

/// 弹窗表单的输入框集合；打开弹窗时按需创建。
/// key 用 String：脚本参数弹窗的字段名来自 justfile，运行时才知道。
pub struct FormState {
    pub overlay: Overlay,
    pub fields: Vec<(String, Entity<TextInput>)>,
    pub flags: Vec<(&'static str, bool)>,
}

impl FormState {
    pub fn field(&self, key: &str) -> Option<&Entity<TextInput>> {
        self.fields
            .iter()
            .find(|(name, _)| *name == key)
            .map(|(_, input)| input)
    }

    pub fn flag(&self, key: &str) -> bool {
        self.flags
            .iter()
            .find(|(name, _)| *name == key)
            .map(|(_, value)| *value)
            .unwrap_or(false)
    }

    pub fn toggle_flag(&mut self, key: &str) {
        if let Some((_, value)) = self.flags.iter_mut().find(|(name, _)| *name == key) {
            *value = !*value;
        }
    }
}
