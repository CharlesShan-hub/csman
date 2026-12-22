use super::*;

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
    if let Overlay::ScriptArgs { script: script_index, .. } = overlay {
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
        for (index, item) in scope.iter().chain(std::iter::once(&String::new())).enumerate() {
            let entity = cx.new(|cx| TextInput::new("选项", item.clone(), cx));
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
        Overlay::ScriptArgs { remember: false, .. } => vec![("remember_args", false)],
        // 迁移弹窗：备注 / 参数 / 隐藏状态三项默认全选
        Overlay::ScriptMigrate { .. } => vec![
            ("migrate_notes", true),
            ("migrate_args", true),
            ("migrate_hidden", true),
        ],
        _ => Vec::new(),
    }
}

pub(super) fn form_specs(app: &CsmanApp, overlay: Overlay) -> Vec<(&'static str, &'static str, String)> {
    let project = app.current_project();
    match overlay {
        Overlay::Project(index) => {
            let value = index.and_then(|i| app.projects.get(i));
            vec![
                ("name", "项目名", value.map(|p| p.name.clone()).unwrap_or_default()),
                ("path", "项目目录", value.map(|p| p.path.clone()).unwrap_or_default()),
                ("group", "分组", value.map(|p| p.group.clone()).unwrap_or_default()),
                (
                    "description",
                    "备注（可选）",
                    value.map(|p| p.description.clone()).unwrap_or_default(),
                ),
                ("icon", "图标名（可选）", value.map(|p| p.icon.clone()).unwrap_or_default()),
                ("color", "头像颜色（如 4f8cff）", value.map(|p| p.color.clone()).unwrap_or_default()),
                // 图标搜索框：过滤内置全量名单，未下载的图标点击时联网拉取
                ("icon_search", "搜索图标", String::new()),
            ]
        }
        Overlay::Connection(index) => {
            let value = index.and_then(|i| app.connections.get(i));
            vec![
                ("name", "连接名", value.map(|c| c.name.clone()).unwrap_or_default()),
                ("user", "用户名", value.map(|c| c.user.clone()).unwrap_or_default()),
                (
                    "host",
                    "地址",
                    value.map(|c| c.host.clone()).unwrap_or_default(),
                ),
                (
                    "port",
                    "端口（可选）",
                    value
                        .and_then(|c| c.port.clone())
                        .unwrap_or_default(),
                ),
                ("url", "网址（可选）", value.map(|c| c.url.clone()).unwrap_or_default()),
                ("password", "密码（留空保持不变）", String::new()),
            ]
        }
        Overlay::ProjectConnection => vec![
            ("name", "连接名", String::new()),
            ("user", "用户名", String::new()),
            ("host", "地址", String::new()),
            ("port", "端口（可选）", String::new()),
            ("url", "网址（可选）", String::new()),
            ("password", "密码（可选）", String::new()),
        ],
        Overlay::Editor(index) => {
            let value = index.and_then(|i| app.editors.get(i));
            vec![
                ("name", "编辑器名", value.map(|e| e.name.clone()).unwrap_or_default()),
                ("path", "可执行文件", value.map(|e| e.path.clone()).unwrap_or_default()),
                ("args", "启动参数（可选）", value.map(|e| e.args.clone()).unwrap_or_default()),
            ]
        }
        Overlay::Site(index) => {
            let value = project.and_then(|p| index.and_then(|i| p.sites.get(i)));
            vec![
                ("name", "链接名", value.map(|s| s.name.clone()).unwrap_or_default()),
                ("url", "网址", value.map(|s| s.url.clone()).unwrap_or_default()),
                ("description", "备注（可选）", value.map(|s| s.description.clone()).unwrap_or_default()),
            ]
        }
        Overlay::Tunnel(index) => {
            let value = project.and_then(|p| index.and_then(|i| p.tunnels.get(i)));
            vec![
                ("name", "隧道名", value.map(|t| t.name.clone()).unwrap_or_default()),
                ("config", "frpc 配置文件", value.map(|t| t.config.clone()).unwrap_or_default()),
            ]
        }
        Overlay::Secret(index) => {
            let value = project.and_then(|p| index.and_then(|i| p.secrets.get(i)));
            vec![
                ("key", "键名", value.map(|s| s.key.clone()).unwrap_or_default()),
                ("description", "备注（可选）", value.map(|s| s.description.clone()).unwrap_or_default()),
                ("password", "密码（留空保持不变）", String::new()),
            ]
        }
        Overlay::Database(index) => {
            let value = project.and_then(|p| index.and_then(|i| p.databases.get(i)));
            vec![
                ("name", "备忘名", value.map(|d| d.name.clone()).unwrap_or_default()),
                ("kind", "类型（如 postgres）", value.map(|d| d.kind.clone()).unwrap_or_default()),
                ("host", "地址", value.map(|d| d.host.clone()).unwrap_or_default()),
                ("port", "端口", value.and_then(|d| d.port.clone()).unwrap_or_default()),
                ("database", "库名", value.map(|d| d.database.clone()).unwrap_or_default()),
                ("username", "用户名", value.map(|d| d.username.clone()).unwrap_or_default()),
                ("note", "备注（可选）", value.map(|d| d.note.clone()).unwrap_or_default()),
                ("password", "密码（留空保持不变）", String::new()),
            ]
        }
        Overlay::Open(index) => {
            let value = project.and_then(|p| index.and_then(|i| p.opens.get(i)));
            vec![
                ("name", "名称", value.map(|o| o.name.clone()).unwrap_or_default()),
                ("editor", "编辑器（留空用全局默认）", value.map(|o| o.editor.clone()).unwrap_or_default()),
                ("dir", "目录（相对项目根）", value.map(|o| o.dir.clone()).unwrap_or_default()),
            ]
        }
        Overlay::ScriptNote(index) => {
            let value = project.and_then(|p| p.scripts.get(index));
            vec![(
                "note",
                "脚本备注（可选）",
                value.map(|s| s.description.clone()).unwrap_or_default(),
            )]
        }
        Overlay::JustVarEdit => {
            let name = app.editing_var.clone().unwrap_or_default();
            let value = project
                .and_then(|p| p.just_values.get(&name))
                .cloned()
                .unwrap_or_default();
            vec![("var_value", "变量值（留空恢复 justfile 默认）", value)]
        }
        Overlay::BackupExport => vec![
            ("password", "备份密码（至少 8 位）", String::new()),
            ("hint", "口令提示（可选）", String::new()),
        ],
        Overlay::BackupRestore => vec![("password", "备份密码", String::new())],
        Overlay::ImportYaml => vec![("yaml", "粘贴 YAML 内容", app.import_text.clone())],
        // 设置页新建分组：空名。重命名分支的重命名拦截在保存时做（validate_group_name）
        Overlay::GroupCreate => vec![("group_name", "分组名", String::new())],
        Overlay::GroupRename => vec![(
            "group_name",
            "新分组名",
            app.rename_group_source.clone().unwrap_or_default(),
        )],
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
    app.form.as_ref().map(|form| form.flag(key)).unwrap_or(false)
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
