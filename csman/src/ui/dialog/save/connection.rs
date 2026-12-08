//! 全局连接表单的保存：新建 / 编辑（含改名联动），以及为当前项目新建并引用。

use super::*;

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

pub(super) fn save_new_for_project(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> Result<String, String> {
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
