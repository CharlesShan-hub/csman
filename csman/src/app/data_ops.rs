//! CsmanApp 的数据操作：脚本 / 项目 / 连接 / 命名条目的增删改，与确认弹窗的执行。

use std::collections::BTreeMap;

use super::*;
use crate::infra::i18n::{t, tf};

impl CsmanApp {
    pub fn toggle_script(&mut self, index: usize, cx: &mut Context<Self>) {
        let mut change = None;
        if let Some(project) = self.selected.and_then(|i| self.projects.get_mut(i))
            && let Some(script) = project.scripts.get_mut(index)
        {
            script.hidden = !script.hidden;
            change = Some((project.name.clone(), script.name.clone(), script.hidden));
        }
        if let Some((project, script, hidden)) = change {
            match model::set_script_hidden(&project, &script, hidden) {
                Ok(()) => {
                    let text = if hidden {
                        tf("app.status.script_hidden", &[("script", &script)])
                    } else {
                        tf("app.status.script_shown", &[("script", &script)])
                    };
                    self.show_toast(true, text, cx);
                }
                Err(err) => self.show_toast(false, err, cx),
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
                self.status = tf(
                    "app.status.script_note_updated",
                    &[("script", &script_name)],
                );
            }
            Err(err) => self.status = err,
        }
    }

    pub fn set_script_args(
        &mut self,
        project_index: usize,
        script_index: usize,
        args: BTreeMap<String, String>,
    ) {
        let Some(project) = self.projects.get(project_index) else {
            return;
        };
        let Some(script) = project.scripts.get(script_index) else {
            return;
        };
        let project_name = project.name.clone();
        let script_name = script.name.clone();
        match model::set_script_args(&project_name, &script_name, &args) {
            Ok(()) => {
                if let Some(project) = self.projects.get_mut(project_index) {
                    let params = project
                        .scripts
                        .get(script_index)
                        .map(|s| s.params.clone())
                        .unwrap_or_default();
                    let entry = project.script_args.entry(script_name.clone()).or_default();
                    for param in &params {
                        let value = args.get(&param.name).cloned().unwrap_or_default();
                        if value.is_empty() {
                            entry.remove(&param.name);
                        } else {
                            entry.insert(param.name.clone(), value);
                        }
                    }
                    if entry.is_empty() {
                        project.script_args.remove(&script_name);
                    }
                }
                self.status = tf("app.status.script_args_saved", &[("script", &script_name)]);
            }
            Err(err) => self.status = err,
        }
    }

    /// 迁移脚本数据（备注 / 参数 / 隐藏状态）：from 可为历史残留脚本名，移动到 to 后清除源端。
    pub fn migrate_script(
        &mut self,
        project_index: usize,
        script_index: usize,
        from: &str,
        notes: bool,
        args: bool,
        hidden: bool,
    ) -> Result<(), String> {
        let Some(project) = self.projects.get(project_index) else {
            return Err(t("app.data_ops.select_project_first").into());
        };
        let Some(to) = project.scripts.get(script_index).map(|s| s.name.clone()) else {
            return Err(t("app.data_ops.script_not_found").into());
        };
        let project_name = project.name.clone();
        match model::migrate_script(&project_name, from, &to, notes, args, hidden) {
            Ok(()) => {
                self.reload_data();
                self.status = tf(
                    "app.status.script_data_migrated",
                    &[("from", from), ("to", &to)],
                );
                Ok(())
            }
            Err(err) => {
                self.status = err.clone();
                Err(err)
            }
        }
    }

    /// 设置 justfile 变量值（运行脚本时 `just --set` 注入；空值 = 恢复 justfile 默认）。
    pub fn set_just_var(&mut self, project_index: usize, name: &str, value: &str) {
        let Some(project) = self.projects.get(project_index) else {
            return;
        };
        let project_name = project.name.clone();
        let value = value.trim().to_string();
        match model::set_just_var(&project_name, name, &value) {
            Ok(()) => {
                if let Some(project) = self.projects.get_mut(project_index) {
                    if value.is_empty() {
                        project.just_values.remove(name);
                    } else {
                        project.just_values.insert(name.to_string(), value.clone());
                    }
                }
                self.status = if value.is_empty() {
                    tf("app.status.var_default_restored", &[("name", name)])
                } else {
                    tf(
                        "app.status.var_value_set",
                        &[("name", name), ("value", &value)],
                    )
                };
            }
            Err(err) => self.status = err,
        }
    }

    /// 设置 justfile 变量的可选值列表（scope；空列表 = 清除，恢复自由输入）。
    pub fn set_just_var_scope(&mut self, project_index: usize, name: &str, values: Vec<String>) {
        let Some(project) = self.projects.get(project_index) else {
            return;
        };
        let project_name = project.name.clone();
        match model::set_just_var_scope(&project_name, name, &values) {
            Ok(()) => {
                if let Some(project) = self.projects.get_mut(project_index) {
                    if values.is_empty() {
                        project.just_var_scopes.remove(name);
                    } else {
                        project.just_var_scopes.insert(name.to_string(), values);
                    }
                }
                self.status = tf("app.status.var_scope_updated", &[("name", name)]);
            }
            Err(err) => self.status = err,
        }
    }

    pub fn set_default_open(&mut self, project_index: usize, name: &str, cx: &mut Context<Self>) {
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
                let text = if next.is_empty() {
                    t("app.status.default_open_cleared").to_string()
                } else {
                    tf("app.status.default_open_set", &[("name", &next)])
                };
                self.show_toast(true, text, cx);
            }
            Err(err) => self.show_toast(false, err, cx),
        }
    }

    /// 从 projects.yaml 移出当前项目。
    pub fn remove_selected_project(&mut self, cx: &mut Context<Self>) {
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
                self.show_toast(
                    true,
                    tf("app.status.project_removed", &[("name", &name)]),
                    cx,
                );
            }
            Err(err) => self.show_toast(false, err, cx),
        }
    }

    /// 给当前项目添加一条连接引用。
    pub fn attach_connection(&mut self, name: &str, cx: &mut Context<Self>) {
        let Some(project) = self.current_project() else {
            self.status = t("app.data_ops.select_project_first").into();
            return;
        };
        let project_name = project.name.clone();
        match model::attach_connection_ref(&project_name, name) {
            Ok(()) => {
                self.reload_data();
                self.show_toast(
                    true,
                    tf("app.status.connection_ref_added", &[("name", name)]),
                    cx,
                );
                self.close_overlay();
            }
            Err(err) => self.show_toast(false, err, cx),
        }
    }

    /// 取消项目对某一个连接的引用。row 为全局 app.connections 下标。
    pub fn detach_connection(&mut self, row: usize, cx: &mut Context<Self>) {
        let Some(project) = self.selected.and_then(|i| self.projects.get(i)) else {
            return;
        };
        let Some(connection) = self.connections.get(row) else {
            return;
        };
        let project_name = project.name.clone();
        let connection_name = connection.name.clone();
        match model::detach_connection_ref(&project_name, &connection_name) {
            Ok(()) => {
                self.reload_data();
                self.show_toast(
                    true,
                    tf(
                        "app.status.connection_ref_removed",
                        &[("name", &connection_name)],
                    ),
                    cx,
                );
            }
            Err(err) => self.show_toast(false, err, cx),
        }
    }

    /// 删除项目内的命名资源（站点 / 隧道 / 数据库 / 密钥 / 打开方式）。
    pub fn remove_named_row(&mut self, attr: &str, name: &str, cx: &mut Context<Self>) {
        let Some(project) = self.selected.and_then(|i| self.projects.get(i)) else {
            return;
        };
        let project_name = project.name.clone();
        let clear_default = attr == "opens" && project.default_open == name;
        let result = if attr == "notes" {
            model::remove_note(&project_name, name)
        } else {
            model::project_remove_named(&project_name, attr, name)
        };
        match result {
            Ok(()) => {
                if clear_default {
                    let _ = model::set_default_open(&project_name, "");
                }
                let service = crate::infra::secrets::service(&project_name);
                match attr {
                    "secrets" => {
                        crate::infra::secrets::delete(&service, name);
                    }
                    "databases" => {
                        crate::infra::secrets::delete(
                            &service,
                            &crate::infra::secrets::db_key(name),
                        );
                    }
                    _ => {}
                }
                self.reload_data();
                self.show_toast(true, tf("app.status.deleted", &[("name", name)]), cx);
            }
            Err(err) => self.show_toast(false, err, cx),
        }
    }

    // ---------- 分组管理 ----------

    /// 校验组名：非空、非保留名、不与现有组重名（exclude 为重命名时的自身旧名）。
    fn validate_group_name(&self, name: &str, exclude: Option<&str>) -> Result<(), String> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(t("app.data_ops.group_name_required").into());
        }
        if model::is_archive_group(trimmed) {
            return Err(tf("app.data_ops.group_name_reserved", &[("name", trimmed)]));
        }
        if self
            .config
            .groups
            .iter()
            .any(|g| g == trimmed && Some(g.as_str()) != exclude)
        {
            return Err(tf(
                "app.data_ops.group_already_exists",
                &[("name", trimmed)],
            ));
        }
        Ok(())
    }

    /// 新建分组（设置页弹窗 / 项目表单就地新建共用）。
    pub fn create_group(&mut self, name: &str) -> Result<(), String> {
        self.validate_group_name(name, None)?;
        self.config.groups.push(name.trim().to_string());
        self.persist_config();
        Ok(())
    }

    /// 重命名分组：config 三处 + YAML 所有成员（group / archived_from）联动，原位保序。
    pub fn rename_group(&mut self, old: &str, new: &str) -> Result<(), String> {
        let new = new.trim();
        self.validate_group_name(new, Some(old))?;
        if old == new {
            return Ok(());
        }
        model::rename_group_entries(old, new)?;
        for group in self
            .config
            .groups
            .iter_mut()
            .chain(self.config.collapsed_groups.iter_mut())
            .chain(self.config.hidden_groups.iter_mut())
        {
            if group == old {
                *group = new.to_string();
            }
        }
        if self.collapsed.remove(old) {
            self.collapsed.insert(new.to_string());
        }
        self.persist_config();
        Ok(())
    }

    /// 解散分组：成员项目移入未分组，config 里的组名与折叠 / 隐藏状态一并移除。
    pub fn dissolve_group(&mut self, group: &str, cx: &mut Context<Self>) {
        match model::dissolve_group_entries(group) {
            Ok(()) => {
                self.config.groups.retain(|g| g != group);
                self.config.collapsed_groups.retain(|g| g != group);
                self.config.hidden_groups.retain(|g| g != group);
                self.collapsed.remove(group);
                self.persist_config();
                self.reload_data();
                self.show_toast(
                    true,
                    tf("app.status.group_dissolved", &[("group", group)]),
                    cx,
                );
            }
            Err(err) => self.show_toast(false, err, cx),
        }
    }

    /// 归档项目：进归档分组，原分组记进 YAML 的 archived_from。
    pub fn archive_project(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(project) = self.projects.get(index) else {
            return;
        };
        let name = project.name.clone();
        match model::archive_project_entry(&name) {
            Ok(()) => {
                self.reload_data();
                self.show_toast(
                    true,
                    tf("app.status.project_archived", &[("name", &name)]),
                    cx,
                );
            }
            Err(err) => self.show_toast(false, err, cx),
        }
    }

    /// 取消归档：回 archived_from 记录的原分组（原分组已不在则回未分组）。
    pub fn unarchive_project(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(project) = self.projects.get(index) else {
            return;
        };
        let name = project.name.clone();
        // 现存组 = config.groups + 其它项目的 group（归档名除外）
        let mut existing: Vec<String> = self.config.groups.clone();
        for other in &self.projects {
            let group = other.group.trim();
            if !group.is_empty()
                && !model::is_archive_group(group)
                && other.name != name
                && !existing.iter().any(|g| g == group)
            {
                existing.push(group.to_string());
            }
        }
        match model::unarchive_project_entry(&name, &existing) {
            Ok(()) => {
                self.reload_data();
                self.show_toast(
                    true,
                    tf("app.status.project_unarchived", &[("name", &name)]),
                    cx,
                );
            }
            Err(err) => self.show_toast(false, err, cx),
        }
    }

    /// 切换分组可见性：归档组走 archive_visible，普通组走 hidden_groups。
    pub fn toggle_group_visibility(&mut self, group: &str, cx: &mut Context<Self>) {
        if model::is_archive_group(group) {
            self.config.archive_visible = !self.config.archive_visible;
            let text = if self.config.archive_visible {
                t("app.status.archive_group_shown").to_string()
            } else {
                t("app.status.archive_group_hidden").to_string()
            };
            self.show_toast(true, text, cx);
        } else if let Some(pos) = self.config.hidden_groups.iter().position(|g| g == group) {
            self.config.hidden_groups.remove(pos);
            self.show_toast(true, tf("app.status.group_shown", &[("group", group)]), cx);
        } else {
            self.config.hidden_groups.push(group.to_string());
            self.show_toast(true, tf("app.status.group_hidden", &[("group", group)]), cx);
        }
        self.persist_config();
    }

    /// 切换项目可见性（按项目名，存 config.hidden_projects）。
    pub fn toggle_project_visibility(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(project) = self.projects.get(index) else {
            return;
        };
        let name = project.name.clone();
        if let Some(pos) = self.config.hidden_projects.iter().position(|n| n == &name) {
            self.config.hidden_projects.remove(pos);
            self.show_toast(true, tf("app.status.project_shown", &[("name", &name)]), cx);
        } else {
            self.config.hidden_projects.push(name.clone());
            self.show_toast(
                true,
                tf("app.status.project_hidden", &[("name", &name)]),
                cx,
            );
        }
        self.persist_config();
    }

    /// 确认弹窗点「确认」后执行对应操作。
    pub fn apply_confirm(&mut self, kind: ConfirmKind, cx: &mut Context<Self>) {
        match kind {
            ConfirmKind::RemoveProject => self.remove_selected_project(cx),
            ConfirmKind::RemoveConnection(row) => self.detach_connection(row, cx),
            ConfirmKind::DeleteConnection(row) => {
                let name = self.connections.get(row).map(|c| c.name.clone());
                if let Some(name) = name {
                    let result = model::detach_connection_refs(&name)
                        .and_then(|_| model::remove_connection(&name));
                    match result {
                        Ok(()) => {
                            crate::infra::secrets::delete(
                                &crate::infra::secrets::global_service(),
                                &name,
                            );
                            self.reload_data();
                            self.show_toast(
                                true,
                                tf("app.status.connection_deleted", &[("name", &name)]),
                                cx,
                            );
                        }
                        Err(err) => self.show_toast(false, err, cx),
                    }
                }
            }
            ConfirmKind::RemoveEditor(row) => {
                let name = self.editors.get(row).map(|editor| editor.name.clone());
                if let Some(name) = name {
                    match model::remove_editor(&name) {
                        Ok(()) => {
                            self.reload_data();
                            self.show_toast(
                                true,
                                tf("app.status.editor_removed", &[("name", &name)]),
                                cx,
                            );
                        }
                        Err(err) => self.show_toast(false, err, cx),
                    }
                }
            }
            ConfirmKind::RemoveSite(row) => {
                let name = self
                    .current_project()
                    .and_then(|p| p.sites.get(row))
                    .map(|site| site.name.clone());
                if let Some(name) = name {
                    self.remove_named_row("sites", &name, cx);
                }
            }
            ConfirmKind::RemoveTunnel(row) => {
                let name = self
                    .current_project()
                    .and_then(|p| p.tunnels.get(row))
                    .map(|tunnel| tunnel.name.clone());
                if let Some(name) = name {
                    self.remove_named_row("tunnels", &name, cx);
                }
            }
            ConfirmKind::RemoveSecret(row) => {
                let key = self
                    .current_project()
                    .and_then(|p| p.secrets.get(row))
                    .map(|secret| secret.key.clone());
                if let Some(key) = key {
                    self.remove_named_row("secrets", &key, cx);
                }
            }
            ConfirmKind::RemoveNote { note } => {
                let title = self
                    .current_project()
                    .and_then(|p| p.notes.get(note))
                    .map(|note| note.title.clone());
                if let Some(title) = title {
                    self.remove_named_row("notes", &title, cx);
                }
            }
            ConfirmKind::RemoveDatabase(row) => {
                let name = self
                    .current_project()
                    .and_then(|p| p.databases.get(row))
                    .map(|database| database.name.clone());
                if let Some(name) = name {
                    self.remove_named_row("databases", &name, cx);
                }
            }
            ConfirmKind::RemoveOpen(row) => {
                let name = self
                    .current_project()
                    .and_then(|p| p.opens.get(row))
                    .map(|open| open.name.clone());
                if let Some(name) = name {
                    self.remove_named_row("opens", &name, cx);
                }
            }
            ConfirmKind::ResetRowActions => self.reset_row_actions(),
            ConfirmKind::RunScript { script } => self.run_confirmed_script(script, cx),
            // 放弃修改不走这里：确认弹窗的「放弃」按钮单独处理（要回上一层表单链），
            // 「取消」由 dismiss_overlay 恢复原表单
            ConfirmKind::RemoveGroup => {
                let target = self.remove_group_target.take().unwrap_or_default();
                if !target.is_empty() {
                    self.dissolve_group(&target, cx);
                }
            }
            // AI 命令确认：放行后 AI 线程执行命令并把输出发回对话
            ConfirmKind::AiRunCommand => self.allow_ai_tool(),
            // AI 会话删除：删历史记录（确认弹窗标题里带会话名）
            ConfirmKind::AiDeleteSession(id) => self.delete_ai_session(id, cx),
            // AI 配置删除：移除配置及其凭据库里的 API key
            ConfirmKind::AiDeleteProfile(index) => self.delete_ai_profile(index, cx),
            ConfirmKind::DiscardForm => {}
        }
    }

    /// 确认运行脚本：参数齐备直接跑，缺必填参数时弹参数弹窗（运行模式）。
    fn run_confirmed_script(&mut self, script_index: usize, cx: &mut Context<Self>) {
        let Some(project_index) = self.selected else {
            return;
        };
        let found = self.projects.get(project_index).and_then(|project| {
            project
                .scripts
                .get(script_index)
                .map(|script| (project.clone(), script.clone()))
        });
        let Some((project, script)) = found else {
            self.status = t("app.data_ops.script_not_found").into();
            return;
        };
        let saved = project.script_args.get(&script.name);
        let ready = script.params.iter().all(|param| {
            param.variadic
                || param.default.is_some()
                || saved
                    .and_then(|map| map.get(&param.name))
                    .map(|value| !value.trim().is_empty())
                    .unwrap_or(false)
        });
        if script.params.is_empty() || ready {
            match crate::actions::build_script_cmd(&script, saved) {
                Ok(cmd) => {
                    match crate::actions::run_script(&self.config, &project, &script.name, &cmd) {
                        Ok(()) => self.show_toast(
                            true,
                            tf("app.status.script_started", &[("script", &script.name)]),
                            cx,
                        ),
                        Err(err) => self.show_toast(false, err, cx),
                    }
                }
                Err(err) => self.show_toast(false, err, cx),
            }
        } else {
            self.open_overlay(Overlay::ScriptArgs {
                script: script_index,
                remember: false,
            });
        }
    }

    /// 设置脚本「运行前确认」开关（脚本右键菜单切换）。
    pub fn set_script_confirm(
        &mut self,
        script_index: usize,
        confirm: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(project_index) = self.selected else {
            return;
        };
        let Some(project) = self.projects.get(project_index) else {
            return;
        };
        let project_name = project.name.clone();
        let Some(script) = project.scripts.get(script_index) else {
            return;
        };
        let script_name = script.name.clone();
        match model::set_script_confirm(&project_name, &script_name, confirm) {
            Ok(()) => {
                if let Some(project) = self.projects.get_mut(project_index)
                    && let Some(script) = project.scripts.get_mut(script_index)
                {
                    script.confirm = confirm;
                }
                let text = if confirm {
                    tf("app.status.script_confirm_on", &[("script", &script_name)])
                } else {
                    tf("app.status.script_confirm_off", &[("script", &script_name)])
                };
                self.show_toast(true, text, cx);
            }
            Err(err) => self.show_toast(false, err, cx),
        }
    }

    /// 只刷新单个项目（重读其 YAML 条目并重新扫描 justfile），其它项目与当前配置保持不变。
    pub fn refresh_project(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(project) = self.projects.get(index) else {
            self.status = t("menu.status_no_project").to_string();
            return;
        };
        let name = project.name.clone();
        match model::load_project(&name) {
            Ok(Some(fresh)) => {
                self.projects[index] = fresh;
                self.show_toast(
                    true,
                    tf("menu.status_project_refreshed", &[("name", &name)]),
                    cx,
                );
            }
            Ok(None) => {
                self.show_toast(
                    false,
                    tf("menu.status_project_not_found", &[("name", &name)]),
                    cx,
                );
            }
            Err(err) => self.show_toast(false, err, cx),
        }
    }

    /// 重新读取 projects / connections / editors，保留当前配置与选中项。
    pub fn reload_data(&mut self) {
        let selected_name = self
            .selected
            .and_then(|index| self.projects.get(index))
            .map(|project| project.name.clone());
        match model::load_all() {
            Ok((projects, connections, editors, _config)) => {
                self.projects = projects;
                self.connections = connections;
                self.editors = editors;
                let index = selected_name
                    .as_deref()
                    .and_then(|name| self.projects.iter().position(|p| p.name == name))
                    .or(self.selected.filter(|index| *index < self.projects.len()))
                    .or_else(|| (!self.projects.is_empty()).then_some(0));
                self.selected = index;
            }
            Err(err) => self.error = Some(err),
        }
    }
}
