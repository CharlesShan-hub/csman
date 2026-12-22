//! 弹窗保存逻辑：按弹窗类型分发到各实现。
//!
//! 拆分：
//! - `project`    项目表单（含改名后的密码迁移）；
//! - `connection` 全局连接表单（新建 / 编辑 / 为项目新建）；
//! - `row`        项目内命名条目（链接 / 隧道 / 密钥 / 数据库 / 打开方式）；
//! - 本文件保留小表单（编辑器 / 脚本备注 / YAML 导入 / 备份）。

use super::*;

mod connection;
mod project;
mod row;

pub(super) fn save_form(app: &mut CsmanApp, overlay: Overlay, cx: &mut Context<CsmanApp>) -> Result<String, String> {
    let result = match overlay {
        Overlay::Project(index) => project::save(app, index, cx),
        Overlay::Connection(index) => connection::save(app, index, cx),
        Overlay::ProjectConnection => connection::save_new_for_project(app, cx),
        Overlay::Editor(index) => save_editor(app, index, cx),
        Overlay::Site(index) => row::save_site(app, index, cx),
        Overlay::Tunnel(index) => row::save_tunnel(app, index, cx),
        Overlay::Secret(index) => row::save_secret(app, index, cx),
        Overlay::Database(index) => row::save_database(app, index, cx),
        Overlay::Open(index) => row::save_open(app, index, cx),
        Overlay::ScriptNote(index) => save_script_note(app, index, cx),
        Overlay::ScriptArgs {
            script: script_index,
            remember,
        } => save_script_args(app, script_index, remember, cx),
        Overlay::ScriptMigrate { script } => save_script_migrate(app, script, cx),
        Overlay::JustVarEdit => save_just_var_edit(app, cx),
        Overlay::ImportYaml => save_import_yaml(app, cx),
        Overlay::BackupExport => save_backup_export(app, cx),
        Overlay::BackupRestore => save_backup_restore(app, cx),
        Overlay::GroupCreate => save_group_create(app, cx),
        Overlay::GroupRename => save_group_rename(app, cx),
        _ => Ok("设置已保存".into()),
    };
    // 保存成功后把当前输入记为新基线：之后的关闭弹窗不再触发「放弃」确认
    if result.is_ok() {
        if let Some(form) = app.form.as_mut() {
            form.sync_initial(cx);
        }
    }
    result
}

fn save_editor(app: &mut CsmanApp, index: Option<usize>, cx: &mut Context<CsmanApp>) -> Result<String, String> {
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

fn save_script_note(app: &mut CsmanApp, index: usize, cx: &mut Context<CsmanApp>) -> Result<String, String> {
    let project_index = app.selected.ok_or("请先选择一个项目")?;
    let note = form_value(app, "note", cx);
    app.set_script_note(project_index, index, &note);
    Ok("已更新脚本备注".into())
}

/// 脚本参数弹窗：保存模式写回 script_args；运行模式拼命令执行（可顺带记住）。
fn save_script_args(
    app: &mut CsmanApp,
    script_index: usize,
    remember: bool,
    cx: &mut Context<CsmanApp>,
) -> Result<String, String> {
    let project_index = app.selected.ok_or("请先选择一个项目")?;
    let project = app
        .projects
        .get(project_index)
        .ok_or("请先选择一个项目")?
        .clone();
    let script = project
        .scripts
        .get(script_index)
        .ok_or("脚本不存在")?
        .clone();

    let mut args = std::collections::BTreeMap::new();
    for param in &script.params {
        let value = form_value(app, &param.name, cx).trim().to_string();
        if !value.is_empty() {
            args.insert(param.name.clone(), value);
        }
    }

    if remember {
        app.set_script_args(project_index, script_index, args);
        return Ok(format!("已保存脚本参数：{}", script.name));
    }

    let cmd = crate::actions::build_script_cmd(&script, Some(&args))?;
    if form_flag(app, "remember_args") {
        app.set_script_args(project_index, script_index, args);
    }
    crate::actions::run_script(&app.config, &project, &script.name, &cmd)?;
    Ok(format!("已在新窗口运行脚本：{}", script.name))
}

/// 脚本数据迁移：把来源脚本（其它脚本或历史残留）的备注 / 参数 / 隐藏状态搬过来。
fn save_script_migrate(
    app: &mut CsmanApp,
    script_index: usize,
    _cx: &mut Context<CsmanApp>,
) -> Result<String, String> {
    let project_index = app.selected.ok_or("请先选择一个项目")?;
    let from = app
        .migrate_source
        .clone()
        .ok_or("请先在列表里选择来源脚本")?;
    let notes = form_flag(app, "migrate_notes");
    let args = form_flag(app, "migrate_args");
    let hidden = form_flag(app, "migrate_hidden");
    if !notes && !args && !hidden {
        return Err("至少勾选一项要迁移的数据".into());
    }
    app.migrate_script(project_index, script_index, &from, notes, args, hidden)?;
    Ok(app.status.clone())
}

/// 项目变量编辑：写回覆盖值与可选值（scope，每行一个输入框），保存后回到参数面板。
fn save_just_var_edit(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> Result<String, String> {
    let project_index = app.selected.ok_or("请先选择一个项目")?;
    let name = app.editing_var.clone().ok_or("未选择变量")?;
    let value = form_value(app, "var_value", cx);
    let mut scope: Vec<String> = Vec::new();
    if let Some(form) = app.form.as_ref() {
        for (key, input) in &form.fields {
            if key.starts_with("scope_") {
                let text = input.read(cx).content().trim().to_string();
                if !text.is_empty() {
                    scope.push(text);
                }
            }
        }
    }
    app.set_just_var_scope(project_index, &name, scope);
    app.set_just_var(project_index, &name, &value);
    Ok(format!("已保存变量：{name}"))
}

fn save_import_yaml(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> Result<String, String> {
    let raw = form_value(app, "yaml", cx);
    if raw.trim().is_empty() {
        return Err("请先粘贴 YAML".into());
    }
    crate::actions::import_yaml(app, &raw, cx)
}

/// 设置页新建分组：校验（保留名 / 重名）在 create_group 里。
fn save_group_create(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> Result<String, String> {
    let name = form_value(app, "group_name", cx);
    app.create_group(&name)?;
    Ok(format!("已新建分组：{}", name.trim()))
}

/// 设置页重命名分组：config 三处 + YAML 成员联动在 rename_group 里。
fn save_group_rename(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> Result<String, String> {
    let old = app
        .rename_group_source
        .clone()
        .ok_or("未选择要重命名的分组")?;
    let new = form_value(app, "group_name", cx);
    let new = new.trim().to_string();
    app.rename_group(&old, &new)?;
    app.reload_data();
    if old == new {
        Ok(format!("分组「{old}」未变化"))
    } else {
        Ok(format!("已重命名分组：{old} → {new}"))
    }
}

fn save_backup_export(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> Result<String, String> {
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

fn save_backup_restore(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> Result<String, String> {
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
