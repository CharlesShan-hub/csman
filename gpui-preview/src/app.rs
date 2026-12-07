//! 应用状态：数据、当前选中项、设置页、菜单与弹窗。

mod ops;
mod state;

pub use state::*;

use std::collections::BTreeSet;

use gpui::{
    AppContext, Context, Entity, IntoElement, PathPromptOptions, Pixels, Render, Window,
};

use crate::model::{self, ConfigFile, Connection, Editor, Project};
use crate::row_actions;
use crate::theme;
use crate::ui::input::{InputEvent, TextInput};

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
    }

    pub fn close_overlay(&mut self) {
        self.overlay = None;
        self.form = None;
        self.backup_info = None;
        self.picker_search = None;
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

    pub fn toggle_script(&mut self, index: usize) {
        let mut change = None;
        if let Some(project) = self.selected.and_then(|i| self.projects.get_mut(i)) {
            if let Some(script) = project.scripts.get_mut(index) {
                script.hidden = !script.hidden;
                change = Some((project.name.clone(), script.name.clone(), script.hidden));
            }
        }
        if let Some((project, script, hidden)) = change {
            match model::set_script_hidden(&project, &script, hidden) {
                Ok(()) => {
                    self.status = if hidden {
                        format!("已隐藏脚本：{script}")
                    } else {
                        format!("已显示脚本：{script}")
                    };
                }
                Err(err) => self.status = err,
            }
        }
    }

    pub fn set_script_note(&mut self, project_index: usize, script_index: usize, note: &str) {
        let Some(project) = self.projects.get(project_index) else {
            return;
        };
        let Some(script) = project.scripts.get(script_index) else {
            return;
        };
        let project_name = project.name.clone();
        let script_name = script.name.clone();
        match model::set_script_note(&project_name, &script_name, note) {
            Ok(()) => {
                if let Some(script) = self
                    .projects
                    .get_mut(project_index)
                    .and_then(|p| p.scripts.get_mut(script_index))
                {
                    script.description = note.trim().to_string();
                }
                self.status = format!("已更新脚本备注：{script_name}");
            }
            Err(err) => self.status = err,
        }
    }

    pub fn set_default_open(&mut self, project_index: usize, name: &str) {
        let Some(project) = self.projects.get_mut(project_index) else {
            return;
        };
        let project_name = project.name.clone();
        let next = if project.default_open == name {
            String::new()
        } else {
            name.to_string()
        };
        match model::set_default_open(&project_name, &next) {
            Ok(()) => {
                project.default_open = next.clone();
                self.status = if next.is_empty() {
                    "已清除默认打开方式".into()
                } else {
                    format!("默认打开方式：{next}")
                };
            }
            Err(err) => self.status = err,
        }
    }

    /// 从 projects.yaml 移出当前项目。
    pub fn remove_selected_project(&mut self) {
        let Some(index) = self.selected else {
            return;
        };
        let Some(project) = self.projects.get(index) else {
            return;
        };
        let name = project.name.clone();
        match model::remove_project_entry(&name) {
            Ok(()) => {
                self.reload_data();
                self.status = format!("已移出项目：{name}");
            }
            Err(err) => self.status = err,
        }
    }

    /// 给当前项目添加一条连接引用。
    pub fn attach_connection(&mut self, name: &str) {
        let Some(project) = self.current_project() else {
            self.status = "请先选择一个项目".into();
            return;
        };
        let project_name = project.name.clone();
        match model::attach_connection_ref(&project_name, name) {
            Ok(()) => {
                self.reload_data();
                self.status = format!("已添加连接引用：{name}");
                self.close_overlay();
            }
            Err(err) => self.status = err,
        }
    }

    /// 取消项目对某一个连接的引用。
    pub fn detach_connection(&mut self, row: usize) {
        let Some(project) = self.selected.and_then(|i| self.projects.get(i)) else {
            return;
        };
        let Some(connection) = project.connections.get(row) else {
            return;
        };
        let project_name = project.name.clone();
        let connection_name = connection.name.clone();
        match model::detach_connection_ref(&project_name, &connection_name) {
            Ok(()) => {
                self.reload_data();
                self.status = format!("已取消连接引用：{connection_name}");
            }
            Err(err) => self.status = err,
        }
    }

    /// 删除项目内的命名资源（站点 / 隧道 / 数据库 / 密钥 / 打开方式）。
    pub fn remove_named_row(&mut self, attr: &str, name: &str) {
        let Some(project) = self.selected.and_then(|i| self.projects.get(i)) else {
            return;
        };
        let project_name = project.name.clone();
        let clear_default = attr == "opens" && project.default_open == name;
        match model::project_remove_named(&project_name, attr, name) {
            Ok(()) => {
                if clear_default {
                    let _ = model::set_default_open(&project_name, "");
                }
                let service = crate::secrets::service(&project_name);
                match attr {
                    "secrets" => {
                        crate::secrets::delete(&service, name);
                    }
                    "databases" => {
                        crate::secrets::delete(&service, &crate::secrets::db_key(name));
                    }
                    _ => {}
                }
                self.reload_data();
                self.status = format!("已删除：{name}");
            }
            Err(err) => self.status = err,
        }
    }

    /// 确认弹窗点「确认」后执行对应操作。
    pub fn apply_confirm(&mut self, kind: ConfirmKind) {
        match kind {
            ConfirmKind::RemoveProject => self.remove_selected_project(),
            ConfirmKind::RemoveConnection(row) => self.detach_connection(row),
            ConfirmKind::DeleteConnection(row) => {
                let name = self.connections.get(row).map(|c| c.name.clone());
                if let Some(name) = name {
                    let result = model::detach_connection_refs(&name)
                        .and_then(|_| model::remove_connection(&name));
                    match result {
                        Ok(()) => {
                            crate::secrets::delete(&crate::secrets::global_service(), &name);
                            self.reload_data();
                            self.status = format!("已删除连接：{name}（已从所有项目摘除引用）");
                        }
                        Err(err) => self.status = err,
                    }
                }
            }
            ConfirmKind::RemoveEditor(row) => {
                let name = self.editors.get(row).map(|editor| editor.name.clone());
                if let Some(name) = name {
                    match model::remove_editor(&name) {
                        Ok(()) => {
                            self.reload_data();
                            self.status = format!("已移出编辑器：{name}");
                        }
                        Err(err) => self.status = err,
                    }
                }
            }
            ConfirmKind::RemoveSite(row) => {
                let name = self
                    .current_project()
                    .and_then(|p| p.sites.get(row))
                    .map(|site| site.name.clone());
                if let Some(name) = name {
                    self.remove_named_row("sites", &name);
                }
            }
            ConfirmKind::RemoveTunnel(row) => {
                let name = self
                    .current_project()
                    .and_then(|p| p.tunnels.get(row))
                    .map(|tunnel| tunnel.name.clone());
                if let Some(name) = name {
                    self.remove_named_row("tunnels", &name);
                }
            }
            ConfirmKind::RemoveSecret(row) => {
                let key = self
                    .current_project()
                    .and_then(|p| p.secrets.get(row))
                    .map(|secret| secret.key.clone());
                if let Some(key) = key {
                    self.remove_named_row("secrets", &key);
                }
            }
            ConfirmKind::RemoveDatabase(row) => {
                let name = self
                    .current_project()
                    .and_then(|p| p.databases.get(row))
                    .map(|database| database.name.clone());
                if let Some(name) = name {
                    self.remove_named_row("databases", &name);
                }
            }
            ConfirmKind::RemoveOpen(row) => {
                let name = self
                    .current_project()
                    .and_then(|p| p.opens.get(row))
                    .map(|open| open.name.clone());
                if let Some(name) = name {
                    self.remove_named_row("opens", &name);
                }
            }
            ConfirmKind::ResetRowActions => self.reset_row_actions(),
        }
    }

    /// 重新读取 projects / connections / editors，保留当前配置与选中项。
    pub fn reload_data(&mut self) {
        match model::load_all() {
            Ok((projects, connections, editors, _config)) => {
                self.projects = projects;
                self.connections = connections;
                self.editors = editors;
                let out_of_range = self
                    .selected
                    .map(|index| index >= self.projects.len())
                    .unwrap_or(true);
                if out_of_range {
                    self.selected = if self.projects.is_empty() {
                        None
                    } else {
                        Some(0)
                    };
                }
            }
            Err(err) => self.error = Some(err),
        }
    }

}
