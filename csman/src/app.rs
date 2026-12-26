//! 应用状态：数据、当前选中项、设置页、菜单与弹窗。
//!
//! 实现拆分：
//! - `state`   弹窗 / 表单 / 菜单等状态类型；
//! - `ops`     派生操作（行表单、排序、终端路径、主题）；
//! - `update`  应用内更新交互；
//! - `install` 安装引导交互；
//! - `data_ops` 项目 / 连接 / 脚本等数据增删改。

mod ai;
mod data_ops;
mod install;
mod ops;
mod state;
mod toast;
mod update;

pub use state::*;

use std::collections::BTreeSet;
use std::path::PathBuf;

use gpui::{AppContext, Context, Entity, IntoElement, PathPromptOptions, Pixels, Render, Window};

use crate::infra::i18n::{t, tf};
use crate::model::{self, ConfigFile, Connection, Editor, Project};
use crate::theme;
use crate::ui::input::{InputEvent, TextInput};
use crate::ui::row_actions;

/// 图标搜索的后台预取状态：搜索结果的未缓存图标悄悄下载进本地缓存。
#[derive(Default)]
pub struct IconPrefetch {
    /// 当前预取对应的搜索词，换词即重置名单
    pub query: String,
    /// 已入队或已尝试过的图标名（成功 / 失败都不再重复发起）
    pub tried: std::collections::HashSet<String>,
    /// 后台在途数量（最多并发 4 个）
    pub in_flight: usize,
}

pub struct CsmanApp {
    pub projects: Vec<Project>,
    pub connections: Vec<Connection>,
    pub editors: Vec<Editor>,
    pub config: ConfigFile,
    pub selected: Option<usize>,
    pub settings: Option<SettingsState>,
    /// 设置侧栏分组导航的收起状态（会话内记忆，不持久化）：存组名。
    pub settings_nav_collapsed: BTreeSet<String>,
    pub error: Option<String>,
    pub search: String,
    pub search_input: Option<Entity<TextInput>>,
    pub search_subscription: Option<gpui::Subscription>,
    /// 窗口重新获得焦点时重载数据，避免旧内存覆盖其它进程（CLI）的写入。
    pub activation_subscription: Option<gpui::Subscription>,
    /// 主窗口句柄（切换语言 / 重载配置后同步系统标题栏）。
    pub window: Option<gpui::AnyWindowHandle>,
    pub status: String,
    pub hint: String,
    pub show_hidden: bool,
    pub collapsed: BTreeSet<String>,
    pub overlay: Option<Overlay>,
    pub form: Option<FormState>,
    pub menu: Option<MenuState>,
    pub backup_target: String,
    pub backup_source: String,
    pub backup_info: Option<crate::infra::backup::BackupInfo>,
    pub import_text: String,
    pub picker_search: Option<Entity<TextInput>>,
    /// 脚本迁移弹窗当前选中的源脚本名（行点击置位）。
    pub migrate_source: Option<String>,
    /// 参数面板里正在编辑的 justfile 变量名（打开编辑弹窗前置位）。
    pub editing_var: Option<String>,
    /// 弹窗链的返回目标：当前弹窗「取消 / 关闭 / 保存完成」时应回到的上层弹窗。
    pub overlay_back: Option<Overlay>,
    /// 放弃确认暂存：被中断的表单（确认框「取消」时原样恢复）。
    pub dismiss_form: Option<Overlay>,
    /// 放弃确认暂存：被中断表单的返回层（「放弃」时跳回去）。
    pub dismiss_back: Option<Overlay>,
    /// 备忘录子页面：Some = 正在看 / 编辑某条备忘录（盖在详情页之上）。
    pub note_page: Option<NotePage>,
    /// 备忘录编辑页的标题 / 正文输入框（进编辑模式时创建）。
    pub note_title_input: Option<Entity<TextInput>>,
    pub note_content_input: Option<Entity<TextInput>>,
    /// 侧栏「显示隐藏项」临时开关（不持久化）：开启时隐藏分组 / 项目半透明可见。
    pub show_hidden_items: bool,
    /// 重命名分组弹窗的目标组名（打开弹窗前置位）。
    pub rename_group_source: Option<String>,
    /// 删除分组确认弹窗的目标组名（置位确认弹窗前置位）。
    pub remove_group_target: Option<String>,
    /// 项目表单里「新建分组」就地展开的输入框（确认 / 取消后清理）。
    pub group_new_input: Option<Entity<TextInput>>,
    /// 图标搜索的后台预取状态。
    pub icon_prefetch: IconPrefetch,
    pub update: crate::infra::updater::Phase,
    pub ping: crate::infra::updater::PingPhase,
    /// 随安装包同行的组件状态（介绍页组件检查卡片）。
    pub components: Vec<crate::infra::updater::ComponentState>,
    /// 缺失组件的后台补齐状态（启动自愈 / 拉取按钮）。
    pub component_repair: crate::infra::updater::RepairPhase,
    pub install_mode: bool,
    pub install_dir_input: Option<Entity<TextInput>>,
    pub install_data_dir_input: Option<Entity<TextInput>>,
    pub install_use_default_data: bool,
    pub install_add_path: bool,
    pub install_copy_data: bool,
    pub install_busy: Option<String>,
    pub install_error: Option<String>,
    pub storage_copy_data: bool,
    pub storage_remove_old: bool,
    pub confirm_move_install: Option<PathBuf>,
    pub confirm_data_dir: Option<PathBuf>,
    /// 右侧 AI 面板是否展开（会话内记忆，不持久化）。
    pub ai_open: bool,
    /// 左侧栏宽度（px，拖拽分隔条调整，写回 config）。
    pub sidebar_width: f32,
    /// AI 面板宽度（px，拖拽分隔条调整，写回 config）。
    pub ai_width: f32,
    /// 进行中的分隔条拖拽（拖拽中更新宽度，松开时写回 config）。
    pub pane_drag: Option<crate::app::state::PaneDrag>,
    /// AI 面板会话状态（首次打开时懒创建）。
    pub ai_chat: Option<AiChat>,
    /// AI 历史会话（ai_sessions.yaml 的内存视图；多会话切换 / 落盘）。
    pub ai_sessions: crate::model::AiSessionsFile,
    /// 当前 AI 会话 id（0 = 尚未创建，首次打开面板时补建）。
    pub ai_active: i64,
    /// 设置页 AI 卡片的输入框（进入该页时懒创建，关设置页时清理）。
    pub ai_settings_inputs: Option<AiSettingsInputs>,
    /// 设置页「测试连接」的探测状态。
    pub ai_probe: AiProbe,
    /// AI run_command 确认弹窗在途的命令文本（ConfirmKind::AiRunCommand 展示用）。
    pub ai_confirm_command: Option<String>,
    /// 右上角 toast 横幅（即时反馈，自动过期；最多同时 4 条）。
    pub toasts: Vec<Toast>,
    /// toast 自增 id（去重 / 定点关闭用）。
    pub toast_seq: u64,
}

impl Default for CsmanApp {
    fn default() -> Self {
        Self {
            projects: Vec::new(),
            connections: Vec::new(),
            editors: Vec::new(),
            config: ConfigFile::default(),
            selected: None,
            settings: None,
            settings_nav_collapsed: BTreeSet::new(),
            error: None,
            search: String::new(),
            search_input: None,
            search_subscription: None,
            activation_subscription: None,
            window: None,
            status: t("app.status.ready").into(),
            hint: String::new(),
            show_hidden: false,
            collapsed: BTreeSet::new(),
            overlay: None,
            form: None,
            menu: None,
            backup_target: String::new(),
            backup_source: String::new(),
            backup_info: None,
            import_text: String::new(),
            picker_search: None,
            migrate_source: None,
            editing_var: None,
            overlay_back: None,
            dismiss_form: None,
            dismiss_back: None,
            note_page: None,
            note_title_input: None,
            note_content_input: None,
            show_hidden_items: false,
            rename_group_source: None,
            remove_group_target: None,
            group_new_input: None,
            icon_prefetch: IconPrefetch::default(),
            update: crate::infra::updater::Phase::Idle,
            ping: crate::infra::updater::PingPhase::Idle,
            components: Vec::new(),
            component_repair: crate::infra::updater::RepairPhase::Idle,
            install_mode: !crate::infra::install::is_installed(),
            install_dir_input: None,
            install_data_dir_input: None,
            install_use_default_data: true,
            install_add_path: true,
            install_copy_data: true,
            install_busy: None,
            install_error: None,
            storage_copy_data: true,
            storage_remove_old: true,
            confirm_move_install: None,
            confirm_data_dir: None,
            ai_open: false,
            sidebar_width: crate::theme::SIDEBAR_WIDTH,
            ai_width: crate::ui::ai::PANEL_WIDTH,
            pane_drag: None,
            ai_chat: None,
            ai_sessions: crate::model::AiSessionsFile::default(),
            ai_active: 0,
            ai_settings_inputs: None,
            ai_probe: AiProbe::default(),
            ai_confirm_command: None,
            toasts: Vec::new(),
            toast_seq: 0,
        }
    }
}

impl Render for CsmanApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::ui::main_view(self, window, cx)
    }
}

impl CsmanApp {
    pub fn load() -> Self {
        let mut app = Self::default();
        match model::load_all() {
            Ok((projects, connections, editors, config)) => {
                app.collapsed = config.collapsed_groups.iter().cloned().collect();
                app.projects = projects;
                app.connections = connections;
                app.editors = editors;
                app.config = config;
                app.sidebar_width = app
                    .config
                    .layout_sidebar_width
                    .unwrap_or(crate::theme::SIDEBAR_WIDTH);
                app.ai_width = app
                    .config
                    .layout_ai_width
                    .unwrap_or(crate::ui::ai::PANEL_WIDTH);
                theme::apply(&app.config.theme_name());
                app.status = tf(
                    "app.status.loaded_summary",
                    &[
                        ("projects", &app.projects.len().to_string()),
                        ("groups", &app.group_count().to_string()),
                    ],
                );
            }
            Err(message) => {
                app.error = Some(message);
                app.status = t("app.status.config_load_failed").into();
            }
        }
        app.components = crate::infra::updater::inspect_components();
        // 读历史会话；活动会话选最近更新的一个（0 = 无会话，首次打开面板时补建）
        app.ai_sessions = model::load_ai_sessions();
        app.ai_active = app
            .ai_sessions
            .sessions
            .iter()
            .max_by_key(|session| session.updated_at)
            .map(|session| session.id)
            .unwrap_or(0);
        app
    }

    pub fn group_count(&self) -> usize {
        self.projects
            .iter()
            .map(|p| p.group.trim())
            .filter(|g| !g.is_empty())
            .collect::<BTreeSet<_>>()
            .len()
    }

    /// 项目里实际存在的分组，按侧栏展示顺序排列（config.groups 里的顺序优先，
    /// 其余分组按名字随后，未分组除外）。与 sidebar::group_projects 的排序一致。
    pub fn group_order(&self) -> Vec<String> {
        let configured: Vec<String> = self
            .config
            .groups
            .iter()
            .map(|g| g.trim().to_string())
            .filter(|g| !g.is_empty())
            .collect();
        let existing: BTreeSet<String> = self
            .projects
            .iter()
            .map(|p| p.group.trim().to_string())
            .filter(|g| !g.is_empty())
            .collect();
        let mut order: Vec<String> = Vec::new();
        for group in &configured {
            if existing.contains(group) && !order.contains(group) {
                order.push(group.clone());
            }
        }
        for group in &existing {
            if !configured.contains(group) {
                order.push(group.clone());
            }
        }
        order
    }

    pub fn current_project(&self) -> Option<&Project> {
        self.selected.and_then(|index| self.projects.get(index))
    }

    /// 懒创建侧栏搜索框，并把输入内容同步到 `search`。
    pub fn ensure_search_input(&mut self, cx: &mut Context<Self>) {
        if self.search_input.is_some() {
            return;
        }
        let initial = self.search.clone();
        let input = cx.new(move |cx| TextInput::new(t("app.search_placeholder"), initial, cx));
        let subscription = cx.subscribe(&input, |this: &mut CsmanApp, _, _: &InputEvent, cx| {
            let text = this
                .search_input
                .as_ref()
                .map(|input| input.read(cx).content())
                .unwrap_or_default();
            if this.search != text {
                this.search = text;
                cx.notify();
            }
        });
        self.search_input = Some(input);
        self.search_subscription = Some(subscription);
    }

    pub fn open_settings(&mut self) {
        self.open_settings_page(10); // 默认打开「介绍」页（SETTINGS_PAGES 下标）
    }

    /// 打开指定下标的设置页（SETTINGS_PAGES 下标）。
    pub fn open_settings_page(&mut self, page: usize) {
        self.components = crate::infra::updater::inspect_components();
        self.settings = Some(SettingsState {
            active: page,
            search: None,
        });
        self.menu = None;
    }

    pub fn close_settings(&mut self) {
        self.settings = None;
        self.ai_settings_inputs = None;
        // 丢弃在途探测：Receiver 释放后后台线程在结束时收尾
        self.ai_probe = AiProbe::default();
        self.menu = None;
    }

    pub fn open_overlay(&mut self, overlay: Overlay) {
        self.overlay = Some(overlay);
        self.form = None;
        self.menu = None;
        // 返回层不随 open_overlay 传递；需要返回上一层的地方在调用后自行设置 overlay_back
        self.overlay_back = None;
    }

    /// 打开备忘录编辑模式（区块加号 / 菜单 / 编辑按钮入口）：创建输入框并进子页面。
    /// index 为 None 表示新建。
    pub fn open_note_editor(&mut self, index: Option<usize>, cx: &mut Context<Self>) {
        let project = self.projects.get(self.selected.unwrap_or(usize::MAX));
        let note: Option<crate::model::Note> =
            index.and_then(|i| project.and_then(|p| p.notes.get(i)).cloned());
        let title = note.as_ref().map(|n| n.title.clone()).unwrap_or_default();
        let content = note.as_ref().map(|n| n.content.clone()).unwrap_or_default();
        let title_input = cx.new(|cx| TextInput::new(t("app.note_title_placeholder"), title, cx));
        let content_input = cx.new(|cx| {
            let mut input =
                TextInput::new_multiline(t("app.note_content_placeholder"), content, cx);
            input.set_fill_height(true);
            input
        });
        self.note_title_input = Some(title_input);
        self.note_content_input = Some(content_input);
        self.note_page = Some(NotePage::Editing(index));
    }

    /// 关闭备忘录子页面（阅读 / 编辑都从这退），输入框一并清理。
    pub fn close_note_page(&mut self) {
        self.note_page = None;
        self.note_title_input = None;
        self.note_content_input = None;
    }

    /// 关闭当前弹窗：有上一层弹窗时返回上一层（如参数面板 → 变量编辑），否则整体关闭。
    /// 表单有未保存的修改时，先弹「确定放弃」确认，避免点遮罩 / 取消一下就清掉输入。
    pub fn dismiss_overlay(&mut self, cx: &mut Context<Self>) {
        // 放弃确认的「取消 / 遮罩 / ×」= 继续编辑：无损回到原表单（输入一直保留着）
        if matches!(
            self.overlay,
            Some(Overlay::Confirm(ConfirmKind::DiscardForm))
        ) {
            self.overlay = self.dismiss_form.take();
            self.overlay_back = self.dismiss_back.take();
            self.menu = None;
            return;
        }
        // AI 命令确认的取消 / 遮罩 / × = 拒绝执行，AI 线程收到决定后继续收尾
        if matches!(
            self.overlay,
            Some(Overlay::Confirm(ConfirmKind::AiRunCommand))
        ) {
            self.deny_ai_tool();
        }
        let dirty = self
            .form
            .as_ref()
            .map(|form| form.dirty(cx))
            .unwrap_or(false);
        if dirty && !matches!(self.overlay, Some(Overlay::Confirm(_))) {
            let Some(current) = self.overlay else {
                return;
            };
            // 只换 overlay 不动 form：确认弹窗的取消能完整恢复编辑中的输入
            self.dismiss_form = Some(current);
            self.dismiss_back = self.overlay_back.take();
            self.overlay = Some(Overlay::Confirm(ConfirmKind::DiscardForm));
            self.menu = None;
            return;
        }
        let back = self.overlay_back.take();
        match back {
            Some(back) => self.open_overlay(back),
            None => self.close_overlay(),
        }
    }

    pub fn close_overlay(&mut self) {
        self.overlay = None;
        self.form = None;
        self.backup_info = None;
        self.picker_search = None;
        self.migrate_source = None;
        self.editing_var = None;
        self.overlay_back = None;
        self.dismiss_form = None;
        self.dismiss_back = None;
        self.rename_group_source = None;
        self.remove_group_target = None;
        self.group_new_input = None;
    }

    /// 先选保存位置，再打开导出备份的密码弹窗。
    pub fn prompt_backup_export(&mut self, cx: &mut Context<Self>) {
        let directory = crate::model::home_dir();
        let name = crate::infra::backup::default_name();
        let receiver = cx.prompt_for_new_path(&directory, Some(&name));
        cx.spawn(async move |weak, cx| {
            let picked = match receiver.await {
                Ok(Ok(Some(path))) => Some(path),
                _ => None,
            };
            if let Some(path) = picked {
                weak.update(cx, |this, cx| {
                    this.backup_target = path.display().to_string();
                    this.open_overlay(Overlay::BackupExport);
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    /// 先选备份文件并读取文件头，再打开恢复弹窗。
    pub fn prompt_backup_restore(&mut self, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(t("app.pick_backup_prompt").into()),
        });
        cx.spawn(async move |weak, cx| {
            let picked = match receiver.await {
                Ok(Ok(Some(mut paths))) => paths.pop(),
                _ => None,
            };
            let Some(path) = picked else {
                return;
            };
            let info = crate::infra::backup::read_info(&path);
            weak.update(cx, |this, cx| {
                match info {
                    Ok(info) => {
                        this.backup_source = path.display().to_string();
                        this.backup_info = Some(info);
                        this.open_overlay(Overlay::BackupRestore);
                    }
                    Err(err) => this.show_toast(false, err, cx),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn open_menu(&mut self, kind: MenuKind, target: usize, x: Pixels, y: Pixels) {
        self.menu = Some(MenuState {
            kind,
            target,
            x,
            y,
            show_add: false,
            group: String::new(),
        });
    }

    /// 侧栏分组标题的右键菜单（携带目标组名）。
    pub fn open_group_menu(&mut self, group: &str, x: Pixels, y: Pixels) {
        self.menu = Some(MenuState {
            kind: MenuKind::Group,
            target: 0,
            x,
            y,
            show_add: false,
            group: group.to_string(),
        });
    }

    pub fn close_menu(&mut self) {
        self.menu = None;
    }

    pub fn toggle_group(&mut self, group: &str) {
        if !self.collapsed.remove(group) {
            self.collapsed.insert(group.to_string());
        }
        self.config.collapsed_groups = self.collapsed.iter().cloned().collect();
        self.persist_config();
    }

    /// 切换设置侧栏某分组的展开 / 收起（仅会话内记忆，不写配置）。
    pub fn toggle_settings_group(&mut self, name: &str) {
        if !self.settings_nav_collapsed.remove(name) {
            self.settings_nav_collapsed.insert(name.to_string());
        }
    }

    pub fn toggle_script_visibility(&mut self) {
        self.show_hidden = !self.show_hidden;
    }
}
