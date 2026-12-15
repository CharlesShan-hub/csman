//! 应用状态：数据、当前选中项、设置页、菜单与弹窗。
//!
//! 实现拆分：
//! - `state`   弹窗 / 表单 / 菜单等状态类型；
//! - `ops`     派生操作（行表单、排序、终端路径、主题）；
//! - `update`  应用内更新交互；
//! - `install` 安装引导交互；
//! - `data_ops` 项目 / 连接 / 脚本等数据增删改。

mod data_ops;
mod install;
mod ops;
mod state;
mod update;

pub use state::*;

use std::collections::BTreeSet;
use std::path::PathBuf;

use gpui::{
    AppContext, Context, Entity, IntoElement, PathPromptOptions, Pixels, Render, Window,
};

use crate::model::{self, ConfigFile, Connection, Editor, Project};
use crate::row_actions;
use crate::theme;
use crate::ui::input::{InputEvent, TextInput};

/// 图标搜索的后台预取状态：搜索结果的未缓存图标悄悄下载进本地缓存。
pub struct IconPrefetch {
    /// 当前预取对应的搜索词，换词即重置名单
    pub query: String,
    /// 已入队或已尝试过的图标名（成功 / 失败都不再重复发起）
    pub tried: std::collections::HashSet<String>,
    /// 后台在途数量（最多并发 4 个）
    pub in_flight: usize,
}

impl Default for IconPrefetch {
    fn default() -> Self {
        Self {
            query: String::new(),
            tried: std::collections::HashSet::new(),
            in_flight: 0,
        }
    }
}

pub struct CsmanApp {
    pub projects: Vec<Project>,
    pub connections: Vec<Connection>,
    pub editors: Vec<Editor>,
    pub config: ConfigFile,
    pub selected: Option<usize>,
    pub settings: Option<SettingsState>,
    pub error: Option<String>,
    pub search: String,
    pub search_input: Option<Entity<TextInput>>,
    pub search_subscription: Option<gpui::Subscription>,
    pub status: String,
    pub hint: String,
    pub show_hidden: bool,
    pub collapsed: BTreeSet<String>,
    pub overlay: Option<Overlay>,
    pub form: Option<FormState>,
    pub menu: Option<MenuState>,
    pub backup_target: String,
    pub backup_source: String,
    pub backup_info: Option<crate::backup::BackupInfo>,
    pub import_text: String,
    pub picker_search: Option<Entity<TextInput>>,
    /// 脚本迁移弹窗当前选中的源脚本名（行点击置位）。
    pub migrate_source: Option<String>,
    /// 参数面板里正在编辑的 justfile 变量名（打开编辑弹窗前置位）。
    pub editing_var: Option<String>,
    /// 弹窗链的返回目标：当前弹窗「取消 / 关闭 / 保存完成」时应回到的上层弹窗。
    pub overlay_back: Option<Overlay>,
    /// 图标搜索的后台预取状态。
    pub icon_prefetch: IconPrefetch,
    pub update: crate::updater::Phase,
    pub ping: crate::updater::PingPhase,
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
            error: None,
            search: String::new(),
            search_input: None,
            search_subscription: None,
            status: "就绪".into(),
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
            icon_prefetch: IconPrefetch::default(),
            update: crate::updater::Phase::Idle,
            ping: crate::updater::PingPhase::Idle,
            install_mode: !crate::install::is_installed(),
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
                theme::apply(&app.config.theme_name());
                app.status = format!(
                    "共 {} 个项目 · {} 个分组",
                    app.projects.len(),
                    app.group_count()
                );
            }
            Err(message) => {
                app.error = Some(message);
                app.status = "配置加载失败".into();
            }
        }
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
        let input = cx.new(move |cx| TextInput::new("搜索项目…", initial, cx));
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
        self.settings = Some(SettingsState {
            active: 0,
            search: None,
        });
        self.menu = None;
    }

    pub fn close_settings(&mut self) {
        self.settings = None;
        self.menu = None;
    }

    pub fn open_overlay(&mut self, overlay: Overlay) {
        self.overlay = Some(overlay);
        self.form = None;
        self.menu = None;
        // 返回层不随 open_overlay 传递；需要返回上一层的地方在调用后自行设置 overlay_back
        self.overlay_back = None;
    }

    /// 关闭当前弹窗：有上一层弹窗时返回上一层（如参数面板 → 变量编辑），否则整体关闭。
    pub fn dismiss_overlay(&mut self) {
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
    }

    /// 先选保存位置，再打开导出备份的密码弹窗。
    pub fn prompt_backup_export(&mut self, cx: &mut Context<Self>) {
        let directory = crate::backup::home_dir();
        let name = crate::backup::default_name();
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
            prompt: Some("选择 csman 备份".into()),
        });
        cx.spawn(async move |weak, cx| {
            let picked = match receiver.await {
                Ok(Ok(Some(mut paths))) => paths.pop(),
                _ => None,
            };
            let Some(path) = picked else {
                return;
            };
            let info = crate::backup::read_info(&path);
            weak.update(cx, |this, cx| {
                match info {
                    Ok(info) => {
                        this.backup_source = path.display().to_string();
                        this.backup_info = Some(info);
                        this.open_overlay(Overlay::BackupRestore);
                    }
                    Err(err) => this.status = err,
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

    pub fn toggle_script_visibility(&mut self) {
        self.show_hidden = !self.show_hidden;
    }
}
