//! 全局连接表单的保存：新建 / 编辑（含改名联动），以及为当前项目新建并引用。

use super::*;

use crate::infra::i18n::{t, tf};

pub(super) fn save(
    app: &mut CsmanApp,
    index: Option<usize>,
    cx: &mut Context<CsmanApp>,
) -> Result<String, String> {
    let original = index
        .and_then(|i| app.connections.get(i))
        .map(|c| c.name.clone());
    let name = form_value(app, "name", cx).trim().to_string();
    if name.is_empty() {
        return Err(t("dialog.save_connection.name_required").into());
    }
    let host = form_value(app, "host", cx);
    if host.trim().is_empty() {
        return Err(t("dialog.save_connection.host_required").into());
    }
    let renamed = original
        .as_ref()
        .map(|old| old != &name)
        .unwrap_or(false);
    if renamed && model::connection_exists(&name)? {
        return Err(tf(
            "dialog.save_connection.name_exists",
            &[("name", name.as_str())],
        ));
    }
    if original.is_none() && model::connection_exists(&name)? {
        return Err(tf(
            "dialog.save_connection.name_exists",
            &[("name", name.as_str())],
        ));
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
            return Err(tf(
                "dialog.save_connection.rename_conflict",
                &[("projects", names.join(", ").as_str())],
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
    let service = crate::infra::secrets::global_service();
    model::put_connection(&name, value)?;
    if let Some(old) = original.filter(|old| old != &name) {
        if let Some(saved) = crate::infra::secrets::get(&service, &old) {
            crate::infra::secrets::set(&service, &name, &saved)?;
        }
        crate::infra::secrets::delete(&service, &old);
        model::remove_connection(&old)?;
        model::rename_connection_refs(&old, &name)?;
    }
    if form_flag(app, "clear_password") {
        crate::infra::secrets::delete(&service, &name);
    }
    if !password.is_empty() {
        crate::infra::secrets::set(&service, &name, &password)?;
    }
    app.reload_data();
    Ok(tf(
        "dialog.save_connection.saved",
        &[("name", name.as_str())],
    ))
}

pub(super) fn save_new_for_project(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> Result<String, String> {
    let project = app.current_project().map(|p| p.name.clone());
    let name = form_value(app, "name", cx).trim().to_string();
    if name.is_empty() {
        return Err(t("dialog.save_connection.name_required").into());
    }
    if model::connection_exists(&name)? {
        return Err(tf(
            "dialog.save_connection.name_exists",
            &[("name", name.as_str())],
        ));
    }
    let host = form_value(app, "host", cx);
    if host.trim().is_empty() {
        return Err(t("dialog.save_connection.host_required").into());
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
        crate::infra::secrets::set(&crate::infra::secrets::global_service(), &name, &password)?;
    }
    app.reload_data();
    Ok(tf(
        "dialog.save_connection.added",
        &[("name", name.as_str())],
    ))
}
