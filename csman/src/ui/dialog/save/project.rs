//! 项目表单的保存：新建 / 编辑项目条目，并在改名后迁移密码。

use super::*;

pub(super) fn save(
    app: &mut CsmanApp,
    index: Option<usize>,
    cx: &mut Context<CsmanApp>,
) -> Result<String, String> {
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
        // 隐藏状态按项目名索引：改名同步，避免隐藏标记丢失
        if let Some(position) = app
            .config
            .hidden_projects
            .iter()
            .position(|hidden| hidden == &old.name)
        {
            app.config.hidden_projects[position] = name.clone();
            app.persist_config();
        }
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
