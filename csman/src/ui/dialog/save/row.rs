//! 项目内命名条目的保存：链接 / 隧道 / 密钥 / 数据库 / 打开方式。
//!
//! 五类条目形状一致：校验必填 → 查重 → 改名时移除旧条目（密钥 / 数据库
//! 还要迁移密码）→ 写回 projects.yaml。

use super::*;

use crate::infra::i18n::{t, tf};

pub(super) fn save_site(
    app: &mut CsmanApp,
    index: Option<usize>,
    cx: &mut Context<CsmanApp>,
) -> Result<String, String> {
    let project = app
        .current_project()
        .map(|p| p.name.clone())
        .ok_or(t("dialog.save.project_required"))?;
    let original = app
        .current_project()
        .and_then(|p| index.and_then(|i| p.sites.get(i)))
        .map(|s| s.name.clone())
        .unwrap_or_default();
    let name = form_value(app, "name", cx).trim().to_string();
    let url = form_value(app, "url", cx);
    let description = form_value(app, "description", cx);
    if name.is_empty() || url.trim().is_empty() {
        return Err(t("dialog.save_row.site_required").into());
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
        return Err(tf(
            "dialog.save_row.site_name_exists",
            &[("name", name.as_str())],
        ));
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
    Ok(tf("dialog.save_row.site_saved", &[("name", name.as_str())]))
}

pub(super) fn save_tunnel(
    app: &mut CsmanApp,
    index: Option<usize>,
    cx: &mut Context<CsmanApp>,
) -> Result<String, String> {
    let project = app
        .current_project()
        .map(|p| p.name.clone())
        .ok_or(t("dialog.save.project_required"))?;
    let original = app
        .current_project()
        .and_then(|p| index.and_then(|i| p.tunnels.get(i)))
        .map(|t| t.name.clone())
        .unwrap_or_default();
    let name = form_value(app, "name", cx).trim().to_string();
    let config = form_value(app, "config", cx);
    if name.is_empty() || config.trim().is_empty() {
        return Err(t("dialog.save_row.tunnel_required").into());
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
        return Err(tf(
            "dialog.save_row.tunnel_name_exists",
            &[("name", name.as_str())],
        ));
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
    Ok(tf(
        "dialog.save_row.tunnel_saved",
        &[("name", name.as_str())],
    ))
}

pub(super) fn save_secret(
    app: &mut CsmanApp,
    index: Option<usize>,
    cx: &mut Context<CsmanApp>,
) -> Result<String, String> {
    let project = app
        .current_project()
        .map(|p| p.name.clone())
        .ok_or(t("dialog.save.project_required"))?;
    let original = app
        .current_project()
        .and_then(|p| index.and_then(|i| p.secrets.get(i)))
        .map(|s| s.key.clone())
        .unwrap_or_default();
    let key = form_value(app, "key", cx).trim().to_string();
    let description = form_value(app, "description", cx);
    let password = form_value(app, "password", cx);
    if key.is_empty() {
        return Err(t("dialog.save_row.secret_key_required").into());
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
        return Err(tf(
            "dialog.save_row.secret_key_exists",
            &[("key", key.as_str())],
        ));
    }
    let service = crate::infra::secrets::service(&project);
    if !original.is_empty() && original != key {
        model::project_remove_named(&project, "secrets", &original)?;
        if let Some(saved) = crate::infra::secrets::get(&service, &original) {
            crate::infra::secrets::set(&service, &key, &saved)?;
        }
        crate::infra::secrets::delete(&service, &original);
    }
    model::project_put_named(
        &project,
        "secrets",
        &key,
        serde_yaml::Value::String(description.trim().to_string()),
    )?;
    if form_flag(app, "clear_password") {
        crate::infra::secrets::delete(&service, &key);
    }
    if !password.is_empty() {
        crate::infra::secrets::set(&service, &key, &password)?;
    }
    app.reload_data();
    Ok(tf("dialog.save_row.secret_saved", &[("key", key.as_str())]))
}

pub(super) fn save_database(
    app: &mut CsmanApp,
    index: Option<usize>,
    cx: &mut Context<CsmanApp>,
) -> Result<String, String> {
    let project = app
        .current_project()
        .map(|p| p.name.clone())
        .ok_or(t("dialog.save.project_required"))?;
    let original = app
        .current_project()
        .and_then(|p| index.and_then(|i| p.databases.get(i)))
        .map(|d| d.name.clone())
        .unwrap_or_default();
    let name = form_value(app, "name", cx).trim().to_string();
    let password = form_value(app, "password", cx);
    if name.is_empty() {
        return Err(t("dialog.save_row.database_name_required").into());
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
        return Err(tf(
            "dialog.save_row.database_name_exists",
            &[("name", name.as_str())],
        ));
    }
    let service = crate::infra::secrets::service(&project);
    if !original.is_empty() && original != name {
        model::project_remove_named(&project, "databases", &original)?;
        let old_key = crate::infra::secrets::db_key(&original);
        if let Some(saved) = crate::infra::secrets::get(&service, &old_key) {
            crate::infra::secrets::set(&service, &crate::infra::secrets::db_key(&name), &saved)?;
        }
        crate::infra::secrets::delete(&service, &old_key);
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
        crate::infra::secrets::delete(&service, &crate::infra::secrets::db_key(&name));
    }
    if !password.is_empty() {
        crate::infra::secrets::set(&service, &crate::infra::secrets::db_key(&name), &password)?;
    }
    app.reload_data();
    Ok(tf(
        "dialog.save_row.database_saved",
        &[("name", name.as_str())],
    ))
}

pub(super) fn save_open(
    app: &mut CsmanApp,
    index: Option<usize>,
    cx: &mut Context<CsmanApp>,
) -> Result<String, String> {
    let project = app
        .current_project()
        .map(|p| p.name.clone())
        .ok_or(t("dialog.save.project_required"))?;
    let original = app
        .current_project()
        .and_then(|p| index.and_then(|i| p.opens.get(i)))
        .map(|o| o.name.clone())
        .unwrap_or_default();
    let name = form_value(app, "name", cx).trim().to_string();
    let editor = form_value(app, "editor", cx);
    let dir = form_value(app, "dir", cx);
    if name.is_empty() {
        return Err(t("dialog.save_row.open_name_required").into());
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
        return Err(tf(
            "dialog.save_row.open_name_exists",
            &[("name", name.as_str())],
        ));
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
    Ok(tf("dialog.save_row.open_saved", &[("name", name.as_str())]))
}
