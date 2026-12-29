//! 弹窗保存逻辑：按弹窗类型分发到各实现。
//!
//! 拆分：
//! - `project`    项目表单（含改名后的密码迁移）；
//! - `connection` 全局连接表单（新建 / 编辑 / 为项目新建）；
//! - `row`        项目内命名条目（链接 / 隧道 / 密钥 / 数据库 / 打开方式）；
//! - 本文件保留小表单（编辑器 / 脚本备注 / YAML 导入 / 备份）。

use super::*;

use crate::infra::i18n::{t, tf};

mod connection;
mod project;
mod row;

pub(super) fn save_form(
    app: &mut CsmanApp,
    overlay: Overlay,
    cx: &mut Context<CsmanApp>,
) -> Result<String, String> {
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
        Overlay::AiSessionRename(id) => {
            let title = form_value(app, "session_name", cx);
            app.rename_ai_session(id, &title, cx)?;
            Ok(t("dialog.save.session_renamed").into())
        }
        _ => Ok(t("dialog.save.settings_saved").into()),
    };
    // 保存成功后把当前输入记为新基线：之后的关闭弹窗不再触发「放弃」确认
    if result.is_ok()
        && let Some(form) = app.form.as_mut()
    {
        form.sync_initial(cx);
    }
    result
}

fn save_editor(
    app: &mut CsmanApp,
    index: Option<usize>,
    cx: &mut Context<CsmanApp>,
) -> Result<String, String> {
    let original = index
        .and_then(|i| app.editors.get(i))
        .map(|e| e.name.clone());
    let name = form_value(app, "name", cx).trim().to_string();
    let path = form_value(app, "path", cx).trim().to_string();
    if name.is_empty() || path.is_empty() {
        return Err(t("dialog.save.editor_name_path_required").into());
    }
    if app.editors.iter().enumerate().any(|(position, editor)| {
        Some(position) != index && editor.name.eq_ignore_ascii_case(&name)
    }) {
        return Err(tf(
            "dialog.save.editor_name_exists",
            &[("name", name.as_str())],
        ));
    }
    let path = crate::actions::resolve_editor_path(&path)?;
    model::put_editor(&name, &path, form_value(app, "args", cx).trim())?;
    if let Some(old) = original.filter(|old| !old.eq_ignore_ascii_case(&name)) {
        model::remove_editor(&old)?;
    }
    app.reload_data();
    Ok(tf("dialog.save.editor_saved", &[("name", name.as_str())]))
}

fn save_script_note(
    app: &mut CsmanApp,
    index: usize,
    cx: &mut Context<CsmanApp>,
) -> Result<String, String> {
    let project_index = app.selected.ok_or(t("dialog.save.project_required"))?;
    let note = form_value(app, "note", cx);
    app.set_script_note(project_index, index, &note);
    Ok(t("dialog.save.script_note_updated").into())
}

/// 脚本参数弹窗：保存模式写回 script_args；运行模式拼命令执行（可顺带记住）。
fn save_script_args(
    app: &mut CsmanApp,
    script_index: usize,
    remember: bool,
    cx: &mut Context<CsmanApp>,
) -> Result<String, String> {
    let project_index = app.selected.ok_or(t("dialog.save.project_required"))?;
    let project = app
        .projects
        .get(project_index)
        .ok_or(t("dialog.save.project_required"))?
        .clone();
    let script = project
        .scripts
        .get(script_index)
        .ok_or(t("dialog.save.script_missing"))?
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
        return Ok(tf(
            "dialog.save.script_args_saved",
            &[("name", script.name.as_str())],
        ));
    }

    let cmd = crate::actions::build_script_cmd(&script, Some(&args))?;
    if form_flag(app, "remember_args") {
        app.set_script_args(project_index, script_index, args);
    }
    crate::actions::run_script(&app.config, &project, &script.name, &cmd)?;
    Ok(tf(
        "dialog.save.script_started",
        &[("name", script.name.as_str())],
    ))
}

/// 脚本数据迁移：把来源脚本（其它脚本或历史残留）的备注 / 参数 / 隐藏状态搬过来。
fn save_script_migrate(
    app: &mut CsmanApp,
    script_index: usize,
    _cx: &mut Context<CsmanApp>,
) -> Result<String, String> {
    let project_index = app.selected.ok_or(t("dialog.save.project_required"))?;
    let from = app
        .migrate_source
        .clone()
        .ok_or(t("dialog.save.migrate_source_required"))?;
    let notes = form_flag(app, "migrate_notes");
    let args = form_flag(app, "migrate_args");
    let hidden = form_flag(app, "migrate_hidden");
    if !notes && !args && !hidden {
        return Err(t("dialog.save.migrate_nothing_selected").into());
    }
    app.migrate_script(project_index, script_index, &from, notes, args, hidden)?;
    Ok(app.status.clone())
}

/// 项目变量编辑：写回覆盖值与可选值（scope，每行一个输入框），保存后回到参数面板。
fn save_just_var_edit(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> Result<String, String> {
    let project_index = app.selected.ok_or(t("dialog.save.project_required"))?;
    let name = app
        .editing_var
        .clone()
        .ok_or(t("dialog.save.var_not_selected"))?;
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
    Ok(tf("dialog.save.var_saved", &[("name", name.as_str())]))
}

fn save_import_yaml(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> Result<String, String> {
    let raw = form_value(app, "yaml", cx);
    if raw.trim().is_empty() {
        return Err(t("dialog.save.yaml_required").into());
    }
    crate::actions::import_yaml(app, &raw, cx)
}

/// 设置页新建分组：校验（保留名 / 重名）在 create_group 里。
fn save_group_create(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> Result<String, String> {
    let name = form_value(app, "group_name", cx);
    app.create_group(&name)?;
    Ok(tf("dialog.project.group_created", &[("name", name.trim())]))
}

/// 设置页重命名分组：config 三处 + YAML 成员联动在 rename_group 里。
fn save_group_rename(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> Result<String, String> {
    let old = app
        .rename_group_source
        .clone()
        .ok_or(t("dialog.save.rename_group_required"))?;
    let new = form_value(app, "group_name", cx);
    let new = new.trim().to_string();
    app.rename_group(&old, &new)?;
    app.reload_data();
    if old == new {
        Ok(tf(
            "dialog.save.group_unchanged",
            &[("group", old.as_str())],
        ))
    } else {
        Ok(tf(
            "dialog.save.group_renamed",
            &[("old", old.as_str()), ("new", new.as_str())],
        ))
    }
}

fn save_backup_export(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> Result<String, String> {
    let target = app.backup_target.clone();
    if target.trim().is_empty() {
        return Err(t("dialog.save.backup_target_required").into());
    }
    let password = form_value(app, "password", cx);
    let hint = form_value(app, "hint", cx);
    let result =
        crate::infra::backup::create_backup(std::path::Path::new(&target), &password, &hint)?;
    let name = result
        .path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(t("dialog.save.backup_file_fallback"));
    let files = result.files.len().to_string();
    let project_passwords = result.project_passwords.to_string();
    let connection_passwords = result.connection_passwords.to_string();
    Ok(tf(
        "dialog.save.backup_exported",
        &[
            ("name", name),
            ("files", files.as_str()),
            ("project_passwords", project_passwords.as_str()),
            ("connection_passwords", connection_passwords.as_str()),
        ],
    ))
}

fn save_backup_restore(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> Result<String, String> {
    let source = app.backup_source.clone();
    if source.trim().is_empty() {
        return Err(t("dialog.save.backup_source_required").into());
    }
    let password = form_value(app, "password", cx);
    let result = crate::infra::backup::restore_backup(std::path::Path::new(&source), &password)?;
    app.reload_data();
    let backup_dir = if result.backup_dir.is_empty() {
        String::new()
    } else {
        tf(
            "dialog.save.backup_restored_backup",
            &[("dir", result.backup_dir.as_str())],
        )
    };
    let files = result.files.len().to_string();
    let passwords = result.passwords.to_string();
    Ok(tf(
        "dialog.save.backup_restored",
        &[
            ("files", files.as_str()),
            ("passwords", passwords.as_str()),
            ("backup", backup_dir.as_str()),
        ],
    ))
}
