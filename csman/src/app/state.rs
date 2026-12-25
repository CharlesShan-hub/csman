use gpui::{App, Entity, Pixels};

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

/// 设置侧栏导航分组：组名 + 组内页面索引（对应 SETTINGS_PAGES 下标）。
pub const SETTINGS_GROUPS: &[(&str, &[usize])] = &[
    ("项目", &[3, 0, 1, 2]), // 分组、连接、编辑器、行内操作
    ("外观", &[4, 5]),       // 界面、图标
    ("应用", &[6, 7, 8, 9]), // 命令行、备份与恢复、存储、介绍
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
    /// 设置页新建分组弹窗（单字段 group_name）。
    GroupCreate,
    /// 设置页重命名分组弹窗（目标组名在 app.rename_group_source）。
    GroupRename,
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
    /// 移出项目备忘录（带确认）。
    RemoveNote { note: usize },
    /// 表单有未保存的修改时点遮罩 / 取消 / 关闭：确认放弃后才真正走关闭流程。
    /// 无数据：被中断的表单与返回层暂存在 app.dismiss_form / app.dismiss_back。
    DiscardForm,
    /// 删除分组：成员项目移入未分组（目标组名在 app.remove_group_target）。
    RemoveGroup,
}

/// 备忘录子页面状态：阅读某条，或编辑（Some = 改已有，None = 新建）。
#[derive(Clone, Copy)]
pub enum NotePage {
    Reading(usize),
    Editing(Option<usize>),
}

#[derive(Clone, Copy)]
pub enum MenuKind {
    Project,
    AddMenu,
    Row(&'static str),
    Script,
    /// 侧栏分组标题的右键菜单（组名在 MenuState.group）。
    Group,
    /// 侧栏语言按钮的快捷切换菜单（菜单项 id 为语言标签）。
    Language,
}

pub struct MenuState {
    pub kind: MenuKind,
    pub target: usize,
    pub x: Pixels,
    pub y: Pixels,
    /// 项目右键菜单的「添加…」子面板是否展开（悬停或点击行时置位）。
    pub show_add: bool,
    /// 分组右键菜单的目标组名（MenuKind::Group 用）。
    pub group: String,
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
    /// 打开时的输入快照（与 fields 同序）：判断「有没有改动」用。
    pub initial: Vec<(String, String)>,
}

impl FormState {
    pub fn field(&self, key: &str) -> Option<&Entity<TextInput>> {
        self.fields
            .iter()
            .find(|(name, _)| *name == key)
            .map(|(_, input)| input)
    }

    /// 任一输入框的内容与打开时不同即视为有改动。
    pub fn dirty(&self, cx: &App) -> bool {
        self.fields.iter().any(|(key, input)| {
            let current = input.read(cx).content();
            match self.initial.iter().find(|(name, _)| name == key) {
                Some((_, initial)) => &current != initial,
                None => !current.is_empty(),
            }
        })
    }

    /// 保存成功后把当前值记为新的基线，关闭弹窗不再触发「放弃」确认。
    pub fn sync_initial(&mut self, cx: &App) {
        self.initial = self
            .fields
            .iter()
            .map(|(key, input)| (key.clone(), input.read(cx).content()))
            .collect();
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
