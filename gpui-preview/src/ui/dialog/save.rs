use super::*;

pub(super) fn save_form(app: &mut CsmanApp, overlay: Overlay, cx: &mut Context<CsmanApp>) -> Result<String, String> {
    match overlay {
        Overlay::Project(index) => {
            let original = index
                .and_then(|i| app.projects.get(i))
                .map(|p| p.name.clone());
            let old_project = index.and_then(|i| app.projects.get(i)).cloned();
            let draft = model::ProjectDraft {
                name: form_value(app, "name", cx),
                path: form_value(app, "path", cx),
                group: form_value(app, "group", cx),
                description: form_value(app, "description", cx),
                icon: form_value(app, "icon", cx),
                color: form_value(app, "color", cx),
            };
            if draft.path.trim().is_empty() {
                return Err("项目目录不能为空".into());
            }
            model::upsert_project(original.as_deref(), &draft)?;
            let name = if draft.name.trim().is_empty() {
                std::path::Path::new(draft.path.trim())
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("未命名")
                    .to_string()
            } else {
                draft.name.trim().to_string()
            };
            let mut moved = 0;
            if let Some(old) = old_project.filter(|p| p.name != name) {
                moved = migrate_project_secrets(&old, &name);
            }
            app.reload_data();
            if let Some(position) = app.projects.iter().position(|p| p.name == name) {
                app.selected = Some(position);
            }
            let base = if original.is_some() {
                format!("已更新项目：{name}")
            } else {
                format!("已添加项目：{name}")
            };
            Ok(if moved > 0 {
                format!("{base} · 迁移 {moved} 条密码")
            } else {
                base
            })
        }
        Overlay::Connection(index) => {
            let original = index
                .and_then(|i| app.connections.get(i))
                .map(|c| c.name.clone());
            let name = form_value(app, "name", cx).trim().to_string();
            if name.is_empty() {
                return Err("连接名不能为空".into());
            }
            let host = form_value(app, "host", cx);
            if host.trim().is_empty() {
                return Err("地址不能为空".into());
            }
            let renamed = original
                .as_ref()
                .map(|old| old != &name)
                .unwrap_or(false);
            if renamed && model::connection_exists(&name)? {
                return Err(format!("连接名已存在：{name}"));
            }
            if original.is_none() && model::connection_exists(&name)? {
                return Err(format!("连接名已存在：{name}"));
            }
            if let Some(old) = original.as_ref().filter(|_| renamed) {
                let old_refs = model::projects_referencing(old);
                let new_refs = model::projects_referencing(&name);
                let conflicts: Vec<&String> = old_refs
                    .iter()
                    .filter(|project| {
                        new_refs
                            .iter()
                            .any(|other| other.eq_ignore_ascii_case(project))
                    })
                    .collect();
                if !conflicts.is_empty() {
                    let names: Vec<String> =
                        conflicts.iter().map(|name| name.to_string()).collect();
                    return Err(format!(
                        "这些项目同时引用了新旧连接名，无法重命名：{}",
                        names.join(", ")
                    ));
                }
            }
            let password = form_value(app, "password", cx);
            let value = yaml_fields(&[
                ("host", host),
                ("port", form_value(app, "port", cx)),
                ("user", form_value(app, "user", cx)),
                ("url", form_value(app, "url", cx)),
            ]);
            let service = crate::secrets::global_service();
            model::put_connection(&name, value)?;
            if let Some(old) = original.filter(|old| old != &name) {
                if let Some(saved) = crate::secrets::get(&service, &old) {
                    crate::secrets::set(&service, &name, &saved)?;
                }
                crate::secrets::delete(&service, &old);
                model::remove_connection(&old)?;
                model::rename_connection_refs(&old, &name)?;
            }
            if form_flag(app, "clear_password") {
                crate::secrets::delete(&service, &name);
            }
            if !password.is_empty() {
                crate::secrets::set(&service, &name, &password)?;
            }
            app.reload_data();
            Ok(format!("已保存连接：{name}"))
        }
        Overlay::ProjectConnection => {
            let project = app.current_project().map(|p| p.name.clone());
            let name = form_value(app, "name", cx).trim().to_string();
            if name.is_empty() {
                return Err("连接名不能为空".into());
            }
            if model::connection_exists(&name)? {
                return Err(format!("连接名已存在：{name}"));
            }
            let host = form_value(app, "host", cx);
            if host.trim().is_empty() {
                return Err("地址不能为空".into());
            }
            let password = form_value(app, "password", cx);
            let value = yaml_fields(&[
                ("host", host),
                ("port", form_value(app, "port", cx)),
                ("user", form_value(app, "user", cx)),
                ("url", form_value(app, "url", cx)),
            ]);
            model::put_connection(&name, value)?;
            if let Some(project) = project {
                model::attach_connection_ref(&project, &name)?;
            }
            if !password.is_empty() {
                crate::secrets::set(&crate::secrets::global_service(), &name, &password)?;
            }
            app.reload_data();
            Ok(format!("已添加连接：{name}"))
        }
        Overlay::Editor(index) => {
            let original = index.and_then(|i| app.editors.get(i)).map(|e| e.name.clone());
            let name = form_value(app, "name", cx).trim().to_string();
            let path = form_value(app, "path", cx).trim().to_string();
            if name.is_empty() || path.is_empty() {
                return Err("编辑器名和可执行文件都不能为空".into());
            }
            if app.editors.iter().enumerate().any(|(position, editor)| {
                Some(position) != index && editor.name.eq_ignore_ascii_case(&name)
            }) {
                return Err(format!("编辑器名已存在：{name}"));
            }
            let path = crate::actions::resolve_editor_path(&path)?;
            model::put_editor(&name, &path, form_value(app, "args", cx).trim())?;
            if let Some(old) = original.filter(|old| !old.eq_ignore_ascii_case(&name)) {
                model::remove_editor(&old)?;
            }
            app.reload_data();
            Ok(format!("已保存编辑器：{name}"))
        }
        Overlay::Site(index) => {
            let project = app
                .current_project()
                .map(|p| p.name.clone())
                .ok_or("请先选择一个项目")?;
            let original = app
                .current_project()
                .and_then(|p| index.and_then(|i| p.sites.get(i)))
                .map(|s| s.name.clone())
                .unwrap_or_default();
            let name = form_value(app, "name", cx).trim().to_string();
            let url = form_value(app, "url", cx);
            let description = form_value(app, "description", cx);
            if name.is_empty() || url.trim().is_empty() {
                return Err("链接名和网址都不能为空".into());
            }
            if app
                .current_project()
                .map(|p| {
                    p.sites
                        .iter()
                        .enumerate()
                        .any(|(position, s)| Some(position) != index && s.name == name)
                })
                .unwrap_or(false)
            {
                return Err(format!("链接名已存在：{name}"));
            }
            if !original.is_empty() && original != name {
                model::project_remove_named(&project, "sites", &original)?;
            }
            let value = if description.trim().is_empty() {
                serde_yaml::Value::String(url.trim().to_string())
            } else {
                yaml_fields(&[("url", url), ("description", description)])
            };
            model::project_put_named(&project, "sites", &name, value)?;
            app.reload_data();
            Ok(format!("已保存链接：{name}"))
        }
        Overlay::Tunnel(index) => {
            let project = app
                .current_project()
                .map(|p| p.name.clone())
                .ok_or("请先选择一个项目")?;
            let original = app
                .current_project()
                .and_then(|p| index.and_then(|i| p.tunnels.get(i)))
                .map(|t| t.name.clone())
                .unwrap_or_default();
            let name = form_value(app, "name", cx).trim().to_string();
            let config = form_value(app, "config", cx);
            if name.is_empty() || config.trim().is_empty() {
                return Err("隧道名和配置文件都不能为空".into());
            }
            if app
                .current_project()
                .map(|p| {
                    p.tunnels
                        .iter()
                        .enumerate()
                        .any(|(position, t)| Some(position) != index && t.name == name)
                })
                .unwrap_or(false)
            {
                return Err(format!("隧道名已存在：{name}"));
            }
            if !original.is_empty() && original != name {
                model::project_remove_named(&project, "tunnels", &original)?;
            }
            model::project_put_named(
                &project,
                "tunnels",
                &name,
                serde_yaml::Value::String(config.trim().to_string()),
            )?;
            app.reload_data();
            Ok(format!("已保存隧道：{name}"))
        }
        Overlay::Secret(index) => {
            let project = app
                .current_project()
                .map(|p| p.name.clone())
                .ok_or("请先选择一个项目")?;
            let original = app
                .current_project()
                .and_then(|p| index.and_then(|i| p.secrets.get(i)))
                .map(|s| s.key.clone())
                .unwrap_or_default();
            let key = form_value(app, "key", cx).trim().to_string();
            let description = form_value(app, "description", cx);
            let password = form_value(app, "password", cx);
            if key.is_empty() {
                return Err("键名不能为空".into());
            }
            if app
                .current_project()
                .map(|p| {
                    p.secrets
                        .iter()
                        .enumerate()
                        .any(|(position, s)| Some(position) != index && s.key == key)
                })
                .unwrap_or(false)
            {
                return Err(format!("密钥已存在：{key}"));
            }
            let service = crate::secrets::service(&project);
            if !original.is_empty() && original != key {
                model::project_remove_named(&project, "secrets", &original)?;
                if let Some(saved) = crate::secrets::get(&service, &original) {
                    crate::secrets::set(&service, &key, &saved)?;
                }
                crate::secrets::delete(&service, &original);
            }
            model::project_put_named(
                &project,
                "secrets",
                &key,
                serde_yaml::Value::String(description.trim().to_string()),
            )?;
            if form_flag(app, "clear_password") {
                crate::secrets::delete(&service, &key);
            }
            if !password.is_empty() {
                crate::secrets::set(&service, &key, &password)?;
            }
            app.reload_data();
            Ok(format!("已保存密钥：{key}"))
        }
        Overlay::Database(index) => {
            let project = app
                .current_project()
                .map(|p| p.name.clone())
                .ok_or("请先选择一个项目")?;
            let original = app
                .current_project()
                .and_then(|p| index.and_then(|i| p.databases.get(i)))
                .map(|d| d.name.clone())
                .unwrap_or_default();
            let name = form_value(app, "name", cx).trim().to_string();
            let password = form_value(app, "password", cx);
            if name.is_empty() {
                return Err("备忘名不能为空".into());
            }
            if app
                .current_project()
                .map(|p| {
                    p.databases
                        .iter()
                        .enumerate()
                        .any(|(position, d)| Some(position) != index && d.name == name)
                })
                .unwrap_or(false)
            {
                return Err(format!("数据库名已存在：{name}"));
            }
            let service = crate::secrets::service(&project);
            if !original.is_empty() && original != name {
                model::project_remove_named(&project, "databases", &original)?;
                let old_key = crate::secrets::db_key(&original);
                if let Some(saved) = crate::secrets::get(&service, &old_key) {
                    crate::secrets::set(&service, &crate::secrets::db_key(&name), &saved)?;
                }
                crate::secrets::delete(&service, &old_key);
            }
            let value = yaml_fields(&[
                ("kind", form_value(app, "kind", cx)),
                ("host", form_value(app, "host", cx)),
                ("port", form_value(app, "port", cx)),
                ("database", form_value(app, "database", cx)),
                ("username", form_value(app, "username", cx)),
                ("note", form_value(app, "note", cx)),
            ]);
            model::project_put_named(&project, "databases", &name, value)?;
            if form_flag(app, "clear_password") {
                crate::secrets::delete(&service, &crate::secrets::db_key(&name));
            }
            if !password.is_empty() {
                crate::secrets::set(&service, &crate::secrets::db_key(&name), &password)?;
            }
            app.reload_data();
            Ok(format!("已保存数据库：{name}"))
        }
        Overlay::Open(index) => {
            let project = app
                .current_project()
                .map(|p| p.name.clone())
                .ok_or("请先选择一个项目")?;
            let original = app
                .current_project()
                .and_then(|p| index.and_then(|i| p.opens.get(i)))
                .map(|o| o.name.clone())
                .unwrap_or_default();
            let name = form_value(app, "name", cx).trim().to_string();
            let editor = form_value(app, "editor", cx);
            let dir = form_value(app, "dir", cx);
            if name.is_empty() {
                return Err("名称不能为空".into());
            }
            if app
                .current_project()
                .map(|p| {
                    p.opens
                        .iter()
                        .enumerate()
                        .any(|(position, o)| Some(position) != index && o.name == name)
                })
                .unwrap_or(false)
            {
                return Err(format!("打开方式名已存在：{name}"));
            }
            let default_open = app
                .current_project()
                .map(|p| p.default_open.clone())
                .unwrap_or_default();
            if !original.is_empty() && original != name {
                model::project_remove_named(&project, "opens", &original)?;
                if default_open == original {
                    model::set_default_open(&project, "")?;
                }
            }
            let value = if editor.trim().is_empty() {
                serde_yaml::Value::String(dir.trim().to_string())
            } else {
                yaml_fields(&[("editor", editor), ("dir", dir)])
            };
            model::project_put_named(&project, "opens", &name, value)?;
            app.reload_data();
            Ok(format!("已保存打开方式：{name}"))
        }
        Overlay::ScriptNote(index) => {
            let project_index = app.selected.ok_or("请先选择一个项目")?;
            let note = form_value(app, "note", cx);
            app.set_script_note(project_index, index, &note);
            Ok("已更新脚本备注".into())
        }
        Overlay::ImportYaml => {
            let raw = form_value(app, "yaml", cx);
            if raw.trim().is_empty() {
                return Err("请先粘贴 YAML".into());
            }
            crate::actions::import_yaml(app, &raw, cx)
        }
        Overlay::BackupExport => {
            let target = app.backup_target.clone();
            if target.trim().is_empty() {
                return Err("请选择备份保存位置".into());
            }
            let password = form_value(app, "password", cx);
            let hint = form_value(app, "hint", cx);
            let result = crate::backup::create_backup(
                std::path::Path::new(&target),
                &password,
                &hint,
            )?;
            let name = result
                .path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("备份文件");
            Ok(format!(
                "已导出加密备份：{name} · {} 个文件 · {} 个项目密码 · {} 个连接密码",
                result.files.len(),
                result.project_passwords,
                result.connection_passwords
            ))
        }
        Overlay::BackupRestore => {
            let source = app.backup_source.clone();
            if source.trim().is_empty() {
                return Err("请选择备份文件".into());
            }
            let password = form_value(app, "password", cx);
            let result = crate::backup::restore_backup(
                std::path::Path::new(&source),
                &password,
            )?;
            app.reload_data();
            Ok(format!(
                "恢复完成：{} 个文件 · {} 个密码{}",
                result.files.len(),
                result.passwords,
                if result.backup_dir.is_empty() {
                    String::new()
                } else {
                    format!(" · 原配置已留底到 {}", result.backup_dir)
                }
            ))
        }
        _ => Ok("设置已保存".into()),
    }
}

/// 项目改名后把密钥 / 数据库密码迁移到新的 service 下。
fn migrate_project_secrets(old: &crate::model::Project, new_name: &str) -> usize {
    let old_service = crate::secrets::service(&old.name);
    let new_service = crate::secrets::service(new_name);
    let keys = old
        .secrets
        .iter()
        .map(|secret| secret.key.clone())
        .chain(
            old.databases
                .iter()
                .map(|database| crate::secrets::db_key(&database.name)),
        );
    let mut moved = 0;
    for key in keys {
        let Some(value) = crate::secrets::get(&old_service, &key) else {
            continue;
        };
        if crate::secrets::set(&new_service, &key, &value).is_ok() {
            crate::secrets::delete(&old_service, &key);
            moved += 1;
        }
    }
    moved
}
