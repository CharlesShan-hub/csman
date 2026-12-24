use super::*;

// ---------- 行内动作分发 ----------

pub fn row_action(
    app: &mut CsmanApp,
    kind: &str,
    row: usize,
    action: &str,
    cx: &mut Context<CsmanApp>,
) {
    match action {
        "edit" => {
            let overlay = app.row_form(kind, row);
            app.open_overlay(overlay);
        }
        "remove" => {
            let overlay = app.row_confirm(kind, row);
            app.open_overlay(overlay);
        }
        "import_yaml" => {
            app.import_text = cx
                .read_from_clipboard()
                .and_then(|item| item.text())
                .unwrap_or_default();
            app.open_overlay(Overlay::ImportYaml);
            cx.notify();
        }
        "export" => {
            if let Some((name, yaml)) =
                export_row_yaml(app.current_project(), &app.connections, kind, row)
            {
                copy_text(cx, &yaml);
                app.status = format!("已复制 YAML：{name}");
            }
        }
        "copy_password" => {
            let project_name = app
                .current_project()
                .map(|p| p.name.clone())
                .unwrap_or_default();
            let service = crate::secrets::service(&project_name);
            let password = match kind {
                // 连接行的 row 是全局 app.connections 下标（见 detail::connections_section）
                "connection" => app
                    .connections
                    .get(row)
                    .and_then(|c| {
                        crate::secrets::get(&crate::secrets::global_service(), &c.name)
                    }),
                "secret" => app
                    .current_project()
                    .and_then(|p| p.secrets.get(row))
                    .and_then(|s| crate::secrets::get(&service, &s.key)),
                "database" => app
                    .current_project()
                    .and_then(|p| p.databases.get(row))
                    .and_then(|d| {
                        crate::secrets::get(&service, &crate::secrets::db_key(&d.name))
                    }),
                _ => None,
            };
            match password {
                Some(password) => {
                    copy_text(cx, &password);
                    app.status = "密码已复制到剪贴板".into();
                }
                None => app.status = "没有保存密码，先在编辑弹窗里输入".into(),
            }
        }
        "copy_address" => {
            if let Some(database) = app
                .current_project()
                .and_then(|p| p.databases.get(row))
            {
                let address = database.address();
                copy_text(cx, &address);
                app.status = format!("数据库地址已复制：{address}");
            }
        }
        "copy_command" => {
            if let Some(connection) = app.connections.get(row) {
                let command = ssh_command(
                    &connection.user,
                    &connection.host,
                    connection.port.as_deref(),
                    false,
                );
                copy_text(cx, &command);
                app.status = format!("已复制 SSH 命令：{command}");
            }
        }
        "connect" => {
            let connection = app.connections.get(row).cloned();
            let project = app.current_project().cloned();
            if let (Some(connection), Some(project)) = (connection, project) {
                app.status = match connect_ssh(&app.config, &project, &connection) {
                    Ok(()) => format!("已在新窗口发起连接：{}", connection.name),
                    Err(err) => err,
                };
            }
        }
        "play" => {
            let tunnel = app
                .current_project()
                .and_then(|p| p.tunnels.get(row))
                .cloned();
            let project = app.current_project().cloned();
            if let (Some(tunnel), Some(project)) = (tunnel, project) {
                app.status = match start_tunnel(&app.config, &project, &tunnel) {
                    Ok(()) => format!("已在新窗口启动隧道：{}", tunnel.name),
                    Err(err) => err,
                };
            }
        }
        "open" => match kind {
            "site" => {
                if let Some(site) = app.current_project().and_then(|p| p.sites.get(row)).cloned() {
                    app.status = match open_url(cx, &site.url) {
                        Ok(()) => format!("已在浏览器打开：{}", site.name),
                        Err(err) => err,
                    };
                }
            }
            "open" => {
                let project = app.current_project().cloned();
                let target = project.as_ref().and_then(|p| p.opens.get(row)).cloned();
                if let (Some(project), Some(target)) = (project, target) {
                    let editor = if target.editor.trim().is_empty() {
                        app.config.editor_name()
                    } else {
                        target.editor.clone()
                    };
                    let dir = open_target_path(&project, &target);
                    app.status = match open_editor(&dir, &editor, &app.editors) {
                        Ok(()) => format!("已用「{editor}」打开：{}", target.name),
                        Err(err) => err,
                    };
                }
            }
            _ => {}
        },
        other => {
            let label = crate::row_actions::find(kind, other)
                .map(|a| a.hint)
                .unwrap_or(other);
            app.status = format!("{label}（暂未接入）");
        }
    }
    app.close_menu();
    cx.notify();
}
