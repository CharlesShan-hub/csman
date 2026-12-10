//! CsmanApp 的数据操作：脚本 / 项目 / 连接 / 命名条目的增删改，与确认弹窗的执行。

use std::collections::BTreeMap;

use super::*;

impl CsmanApp {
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
                    let entry = project
                        .script_args
                        .entry(script_name.clone())
                        .or_default();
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
                self.status = format!("已保存脚本参数：{script_name}");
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
            return Err("请先选择一个项目".into());
        };
        let Some(to) = project.scripts.get(script_index).map(|s| s.name.clone()) else {
            return Err("脚本不存在".into());
        };
        let project_name = project.name.clone();
        match model::migrate_script(&project_name, from, &to, notes, args, hidden) {
            Ok(()) => {
                self.reload_data();
                self.status = format!("已迁移脚本数据：{from} → {to}");
                Ok(())
            }
            Err(err) => {
                self.status = err.clone();
                Err(err)
            }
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

    /// 取消项目对某一个连接的引用。row 为全局 app.connections 下标。
    pub fn detach_connection(&mut self, row: usize) {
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
