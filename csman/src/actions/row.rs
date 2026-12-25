use super::*;
use crate::infra::i18n::{t, tf};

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
                app.status = tf("actions.row.yaml_copied", &[("name", &name)]);
            }
        }
        "copy_password" => {
            let project_name = app
                .current_project()
                .map(|p| p.name.clone())
                .unwrap_or_default();
            let service = crate::infra::secrets::service(&project_name);
            let password = match kind {
                // 连接行的 row 是全局 app.connections 下标（见 detail::connections_section）
                "connection" => app
                    .connections
                    .get(row)
                    .and_then(|c| {
                        crate::infra::secrets::get(&crate::infra::secrets::global_service(), &c.name)
                    }),
                "secret" => app
                    .current_project()
                    .and_then(|p| p.secrets.get(row))
                    .and_then(|s| crate::infra::secrets::get(&service, &s.key)),
                "database" => app
                    .current_project()
                    .and_then(|p| p.databases.get(row))
                    .and_then(|d| {
                        crate::infra::secrets::get(&service, &crate::infra::secrets::db_key(&d.name))
                    }),
                _ => None,
            };
            match password {
                Some(password) => {
                    copy_text(cx, &password);
                    app.status = t("actions.row.password_copied").into();
                }
                None => app.status = t("actions.row.no_saved_password").into(),
            }
        }
        "copy_address" => {
            if let Some(database) = app
                .current_project()
                .and_then(|p| p.databases.get(row))
            {
                let address = database.address();
                copy_text(cx, &address);
                app.status = tf("actions.row.database_address_copied", &[("address", &address)]);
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
                app.status = tf("actions.row.ssh_command_copied", &[("command", &command)]);
            }
        }
        "connect" => {
            let connection = app.connections.get(row).cloned();
            let project = app.current_project().cloned();
            if let (Some(connection), Some(project)) = (connection, project) {
                app.status = match connect_ssh(&app.config, &project, &connection) {
                    Ok(()) => tf("actions.row.connection_started", &[("name", &connection.name)]),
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
                    Ok(()) => tf("actions.row.tunnel_started", &[("name", &tunnel.name)]),
                    Err(err) => err,
                };
            }
        }
        "open" => match kind {
            "site" => {
                if let Some(site) = app.current_project().and_then(|p| p.sites.get(row)).cloned() {
                    app.status = match open_url(cx, &site.url) {
                        Ok(()) => tf("actions.row.site_opened", &[("name", &site.name)]),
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
                        Ok(()) => tf(
                            "actions.row.editor_opened",
                            &[("editor", &editor), ("name", &target.name)],
                        ),
                        Err(err) => err,
                    };
                }
            }
            _ => {}
        },
        other => {
            let label = crate::ui::row_actions::find(kind, other)
                .map(|a| a.hint)
                .unwrap_or(other);
            app.status = tf("actions.row.action_not_wired", &[("label", label)]);
        }
    }
    app.close_menu();
    cx.notify();
}
