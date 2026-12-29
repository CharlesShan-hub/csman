use super::*;

use crate::infra::i18n::t;

pub(super) fn ensure_form(app: &mut CsmanApp, overlay: Overlay, cx: &mut Context<CsmanApp>) {
    if app.form.as_ref().map(|form| form.overlay) == Some(overlay) {
        return;
    }
    let mut fields: Vec<(String, Entity<TextInput>)> = Vec::new();
    let mut initial: Vec<(String, String)> = Vec::new();
    for (key, placeholder, value) in form_specs(app, overlay) {
        let multiline = overlay == Overlay::ImportYaml && key == "yaml";
        // 先记基线快照再 move：value 的所有权随后交给输入框闭包
        initial.push((key.to_string(), value.clone()));
        let entity = cx.new(move |cx| {
            if multiline {
                TextInput::new_multiline(placeholder, value, cx)
            } else {
                TextInput::new(placeholder, value, cx)
            }
        });
        fields.push((key.to_string(), entity));
    }
    // 脚本参数弹窗：字段名来自 recipe 参数定义，数量运行时才知道，单独追加。
    if let Overlay::ScriptArgs {
        script: script_index,
        ..
    } = overlay
    {
        let project = app.projects.get(app.selected.unwrap_or(usize::MAX));
        let script = project.and_then(|p| p.scripts.get(script_index));
        if let Some(script) = script {
            let saved = project
                .and_then(|p| p.script_args.get(&script.name))
                .cloned()
                .unwrap_or_default();
            for param in &script.params {
                let placeholder = crate::actions::param_label(param);
                let value = saved.get(&param.name).cloned().unwrap_or_default();
                let entity = cx.new(|cx| TextInput::new(&placeholder, value.clone(), cx));
                initial.push((param.name.clone(), value.clone()));
                fields.push((param.name.clone(), entity));
            }
        }
    }
    // 变量编辑弹窗：可选值每行一个输入框（＋ 新增 / − 删除），数量运行时才知道，单独追加。
    if let Overlay::JustVarEdit = overlay {
        let name = app.editing_var.clone().unwrap_or_default();
        let scope = app
            .projects
            .get(app.selected.unwrap_or(usize::MAX))
            .and_then(|p| p.just_var_scopes.get(&name))
            .cloned()
            .unwrap_or_default();
        // 已声明过的选项各占一行；没有声明也给一行空位，方便直接添加
        for (index, item) in scope
            .iter()
            .chain(std::iter::once(&String::new()))
            .enumerate()
        {
            let entity =
                cx.new(|cx| TextInput::new(t("dialog.shared.field_option"), item.clone(), cx));
            initial.push((format!("scope_{index}"), item.clone()));
            fields.push((format!("scope_{index}"), entity));
        }
    }
    let flags = flag_specs(overlay);
    app.form = Some(FormState {
        overlay,
        fields,
        flags,
        initial,
    });
}

fn flag_specs(overlay: Overlay) -> Vec<(&'static str, bool)> {
    match overlay {
        Overlay::Connection(Some(_)) | Overlay::Secret(Some(_)) | Overlay::Database(Some(_)) => {
            vec![("clear_password", false)]
        }
        // 运行前填参数时才出现「记住为默认参数」勾选
        Overlay::ScriptArgs {
            remember: false, ..
        } => vec![("remember_args", false)],
        // 迁移弹窗：备注 / 参数 / 隐藏状态三项默认全选
        Overlay::ScriptMigrate { .. } => vec![
            ("migrate_notes", true),
            ("migrate_args", true),
            ("migrate_hidden", true),
        ],
        _ => Vec::new(),
    }
}

pub(super) fn form_specs(
    app: &CsmanApp,
    overlay: Overlay,
) -> Vec<(&'static str, &'static str, String)> {
    let project = app.current_project();
    match overlay {
        Overlay::Project(index) => {
            let value = index.and_then(|i| app.projects.get(i));
            vec![
                (
                    "name",
                    t("dialog.shared.field_project_name"),
                    value.map(|p| p.name.clone()).unwrap_or_default(),
                ),
                (
                    "path",
                    t("dialog.shared.field_project_dir"),
                    value.map(|p| p.path.clone()).unwrap_or_default(),
                ),
                (
                    "group",
                    t("dialog.shared.field_group"),
                    value.map(|p| p.group.clone()).unwrap_or_default(),
                ),
                (
                    "description",
                    t("dialog.shared.field_description_optional"),
                    value.map(|p| p.description.clone()).unwrap_or_default(),
                ),
                (
                    "icon",
                    t("dialog.shared.field_icon_name_optional"),
                    value.map(|p| p.icon.clone()).unwrap_or_default(),
                ),
                (
                    "color",
                    t("dialog.shared.field_avatar_color"),
                    value.map(|p| p.color.clone()).unwrap_or_default(),
                ),
                // 图标搜索框：过滤内置全量名单，未下载的图标点击时联网拉取
                (
                    "icon_search",
                    t("dialog.shared.field_search_icons"),
                    String::new(),
                ),
            ]
        }
        Overlay::Connection(index) => {
            let value = index.and_then(|i| app.connections.get(i));
            vec![
                (
                    "name",
                    t("dialog.shared.field_connection_name"),
                    value.map(|c| c.name.clone()).unwrap_or_default(),
                ),
                (
                    "user",
                    t("dialog.shared.field_username"),
                    value.map(|c| c.user.clone()).unwrap_or_default(),
                ),
                (
                    "host",
                    t("dialog.shared.field_address"),
                    value.map(|c| c.host.clone()).unwrap_or_default(),
                ),
                (
                    "port",
                    t("dialog.shared.field_port_optional"),
                    value.and_then(|c| c.port.clone()).unwrap_or_default(),
                ),
                (
                    "url",
                    t("dialog.shared.field_url_optional"),
                    value.map(|c| c.url.clone()).unwrap_or_default(),
                ),
                (
                    "password",
                    t("dialog.shared.field_password_keep"),
                    String::new(),
                ),
            ]
        }
        Overlay::ProjectConnection => vec![
            (
                "name",
                t("dialog.shared.field_connection_name"),
                String::new(),
            ),
            ("user", t("dialog.shared.field_username"), String::new()),
            ("host", t("dialog.shared.field_address"), String::new()),
            (
                "port",
                t("dialog.shared.field_port_optional"),
                String::new(),
            ),
            ("url", t("dialog.shared.field_url_optional"), String::new()),
            (
                "password",
                t("dialog.shared.field_password_optional"),
                String::new(),
            ),
        ],
        Overlay::Editor(index) => {
            let value = index.and_then(|i| app.editors.get(i));
            vec![
                (
                    "name",
                    t("dialog.shared.field_editor_name"),
                    value.map(|e| e.name.clone()).unwrap_or_default(),
                ),
                (
                    "path",
                    t("dialog.shared.field_executable"),
                    value.map(|e| e.path.clone()).unwrap_or_default(),
                ),
                (
                    "args",
                    t("dialog.shared.field_launch_args_optional"),
                    value.map(|e| e.args.clone()).unwrap_or_default(),
                ),
            ]
        }
        Overlay::Site(index) => {
            let value = project.and_then(|p| index.and_then(|i| p.sites.get(i)));
            vec![
                (
                    "name",
                    t("dialog.shared.field_link_name"),
                    value.map(|s| s.name.clone()).unwrap_or_default(),
                ),
                (
                    "url",
                    t("dialog.shared.field_url"),
                    value.map(|s| s.url.clone()).unwrap_or_default(),
                ),
                (
                    "description",
                    t("dialog.shared.field_description_optional"),
                    value.map(|s| s.description.clone()).unwrap_or_default(),
                ),
            ]
        }
        Overlay::Tunnel(index) => {
            let value = project.and_then(|p| index.and_then(|i| p.tunnels.get(i)));
            vec![
                (
                    "name",
                    t("dialog.shared.field_tunnel_name"),
                    value.map(|t| t.name.clone()).unwrap_or_default(),
                ),
                (
                    "config",
                    t("dialog.shared.field_frpc_config"),
                    value.map(|t| t.config.clone()).unwrap_or_default(),
                ),
            ]
        }
        Overlay::Secret(index) => {
            let value = project.and_then(|p| index.and_then(|i| p.secrets.get(i)));
            vec![
                (
                    "key",
                    t("dialog.shared.field_key_name"),
                    value.map(|s| s.key.clone()).unwrap_or_default(),
                ),
                (
                    "description",
                    t("dialog.shared.field_description_optional"),
                    value.map(|s| s.description.clone()).unwrap_or_default(),
                ),
                (
                    "password",
                    t("dialog.shared.field_password_keep"),
                    String::new(),
                ),
            ]
        }
        Overlay::Database(index) => {
            let value = project.and_then(|p| index.and_then(|i| p.databases.get(i)));
            vec![
                (
                    "name",
                    t("dialog.shared.field_memo_name"),
                    value.map(|d| d.name.clone()).unwrap_or_default(),
                ),
                (
                    "kind",
                    t("dialog.shared.field_kind_example"),
                    value.map(|d| d.kind.clone()).unwrap_or_default(),
                ),
                (
                    "host",
                    t("dialog.shared.field_address"),
                    value.map(|d| d.host.clone()).unwrap_or_default(),
                ),
                (
                    "port",
                    t("dialog.shared.field_port"),
                    value.and_then(|d| d.port.clone()).unwrap_or_default(),
                ),
                (
                    "database",
                    t("dialog.shared.field_database_name"),
                    value.map(|d| d.database.clone()).unwrap_or_default(),
                ),
                (
                    "username",
                    t("dialog.shared.field_username"),
                    value.map(|d| d.username.clone()).unwrap_or_default(),
                ),
                (
                    "note",
                    t("dialog.shared.field_description_optional"),
                    value.map(|d| d.note.clone()).unwrap_or_default(),
                ),
                (
                    "password",
                    t("dialog.shared.field_password_keep"),
                    String::new(),
                ),
            ]
        }
        Overlay::Open(index) => {
            let value = project.and_then(|p| index.and_then(|i| p.opens.get(i)));
            vec![
                (
                    "name",
                    t("dialog.shared.field_name"),
                    value.map(|o| o.name.clone()).unwrap_or_default(),
                ),
                (
                    "editor",
                    t("dialog.shared.field_editor_keep_default"),
                    value.map(|o| o.editor.clone()).unwrap_or_default(),
                ),
                (
                    "dir",
                    t("dialog.shared.field_dir_relative"),
                    value.map(|o| o.dir.clone()).unwrap_or_default(),
                ),
            ]
        }
        Overlay::ScriptNote(index) => {
            let value = project.and_then(|p| p.scripts.get(index));
            vec![(
                "note",
                t("dialog.shared.field_script_note_optional"),
                value.map(|s| s.description.clone()).unwrap_or_default(),
            )]
        }
        Overlay::JustVarEdit => {
            let name = app.editing_var.clone().unwrap_or_default();
            let value = project
                .and_then(|p| p.just_values.get(&name))
                .cloned()
                .unwrap_or_default();
            vec![("var_value", t("dialog.shared.field_var_value"), value)]
        }
        Overlay::BackupExport => vec![
            (
                "password",
                t("dialog.shared.field_backup_password_min"),
                String::new(),
            ),
            (
                "hint",
                t("dialog.shared.field_hint_optional"),
                String::new(),
            ),
        ],
        Overlay::BackupRestore => vec![(
            "password",
            t("dialog.shared.field_backup_password"),
            String::new(),
        )],
        Overlay::ImportYaml => vec![(
            "yaml",
            t("dialog.shared.field_yaml_content"),
            app.import_text.clone(),
        )],
        // 设置页新建分组：空名。重命名分支的重命名拦截在保存时做（validate_group_name）
        Overlay::GroupCreate => vec![(
            "group_name",
            t("dialog.shared.field_group_name"),
            String::new(),
        )],
        Overlay::GroupRename => vec![(
            "group_name",
            t("dialog.shared.field_new_group_name"),
            app.rename_group_source.clone().unwrap_or_default(),
        )],
        Overlay::AiSessionRename(id) => {
            let title = app
                .ai_sessions
                .sessions
                .iter()
                .find(|session| session.id == id)
                .map(|session| session.title.clone())
                .unwrap_or_default();
            vec![("session_name", t("dialog.shared.field_session_name"), title)]
        }
        _ => Vec::new(),
    }
}

pub(super) fn form_value(app: &CsmanApp, key: &str, cx: &App) -> String {
    app.form
        .as_ref()
        .and_then(|form| form.field(key))
        .map(|input| input.read(cx).content())
        .unwrap_or_default()
}

pub(super) fn form_flag(app: &CsmanApp, key: &str) -> bool {
    app.form
        .as_ref()
        .map(|form| form.flag(key))
        .unwrap_or(false)
}

pub(super) fn yaml_fields(fields: &[(&str, String)]) -> serde_yaml::Value {
    let mut map = serde_yaml::Mapping::new();
    for (key, value) in fields {
        if !value.trim().is_empty() {
            map.insert(
                serde_yaml::Value::String(key.to_string()),
                serde_yaml::Value::String(value.trim().to_string()),
            );
        }
    }
    serde_yaml::Value::Mapping(map)
}

pub(super) fn current_project(app: &CsmanApp) -> Option<&Project> {
    app.selected.and_then(|index| app.projects.get(index))
}
