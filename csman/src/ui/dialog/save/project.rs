//! 项目表单的保存：新建 / 编辑项目条目，并在改名后迁移密码。

use super::*;

use crate::infra::i18n::{t, tf};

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
        return Err(t("dialog.save_project.path_required").into());
    }
    let (name, _path) = model::upsert_project(original.as_deref(), &draft)?;
    let mut moved = 0;
    if let Some(old) = old_project.filter(|p| p.name != name) {
        moved = model::after_project_rename(&old, &name)?;
        // 隐藏状态按项目名索引：改名同步，避免隐藏标记丢失
        // （文件内的隐藏标记已由 model 同步写回，这里只更新内存）。
        if let Some(position) = app
            .config
            .hidden_projects
            .iter()
            .position(|hidden| hidden == &old.name)
        {
            app.config.hidden_projects[position] = name.clone();
        }
    }
    app.reload_data();
    if let Some(position) = app.projects.iter().position(|p| p.name == name) {
        app.selected = Some(position);
    }
    let base = if original.is_some() {
        tf("dialog.save_project.updated", &[("name", name.as_str())])
    } else {
        tf("dialog.save_project.added", &[("name", name.as_str())])
    };
    Ok(if moved > 0 {
        let moved = moved.to_string();
        tf(
            "dialog.save_project.migrated_suffix",
            &[("base", base.as_str()), ("count", moved.as_str())],
        )
    } else {
        base
    })
}
