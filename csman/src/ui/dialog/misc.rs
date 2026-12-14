//! 零散的小弹窗：编辑器表单与脚本备注。备份 / 体检 / 确认见同名模块。

use super::*;

use gpui::{Context, Div, FontWeight};

pub(super) fn editor_form(
    app: &CsmanApp,
    index: Option<usize>,
    cx: &mut Context<CsmanApp>,
) -> (&'static str, f32, Div, Div) {
    let body = div()
        .child(input_field(app, "name", "编辑器名"))
        .child(browse_field(app, "path", "可执行文件", "浏览", false, cx))
        .child(input_field(app, "args", "启动参数（可选）"))
        .child(
            div()
                .text_size(px(10.))
                .text_color(widgets::text_color(MUTED))
                .child("例如 --reuse-window；留空即可"),
        );

    let footer = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(cancel_button(cx))
        .child(save_button(Overlay::Editor(index), cx));

    (
        if index.is_some() { "修改编辑器" } else { "添加编辑器" },
        460.,
        body,
        footer,
    )
}

pub(super) fn script_note(
    app: &CsmanApp,
    index: usize,
    cx: &mut Context<CsmanApp>,
) -> (&'static str, f32, Div, Div) {
    let script = current_project(app).and_then(|p| p.scripts.get(index));
    let name = script.map(|s| s.name.as_str()).unwrap_or("");

    let body = div()
        .child(
            div()
                .mb(px(8.))
                .flex()
                .items_center()
                .gap(px(6.))
                .child(widgets::icon("terminal", 13., 0.6))
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(widgets::text_color(TEXT))
                        .child(name.to_string()),
                ),
        )
        .child(input_field(app, "note", "脚本备注（可选）"));

    let footer = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(cancel_button(cx))
        .child(save_button(Overlay::ScriptNote(index), cx));

    ("脚本备注", 440., body, footer)
}

/// 脚本参数弹窗：右键「修改参数」是保存模式；运行前缺参数是运行模式（带记住勾选）。
pub(super) fn script_args_form(
    app: &CsmanApp,
    script_index: usize,
    remember: bool,
    cx: &mut Context<CsmanApp>,
) -> (&'static str, f32, Div, Div) {
    let script = current_project(app).and_then(|p| p.scripts.get(script_index));
    let name = script.map(|s| s.name.as_str()).unwrap_or("");

    let mut body = div()
        .child(
            div()
                .mb(px(8.))
                .flex()
                .items_center()
                .gap(px(6.))
                .child(widgets::icon("terminal", 13., 0.6))
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(widgets::text_color(TEXT))
                        .child(name.to_string()),
                ),
        )
        .child(
            div()
                .mb(px(8.))
                .text_size(px(11.))
                .text_color(widgets::text_color(MUTED))
                .child(if remember {
                    "保存后点脚本按钮即按这些参数运行；留空表示用 justfile 里的默认值"
                } else {
                    "这个脚本还有必填参数没设置，填一次即可运行"
                }),
        );

    if let Some(script) = script {
        for param in &script.params {
            body = body.child(input_field(app, &param.name, &crate::actions::param_label(param)));
        }
    }

    let footer = if remember {
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(cancel_button(cx))
            .child(save_button(
                Overlay::ScriptArgs {
                    script: script_index,
                    remember: true,
                },
                cx,
            ))
    } else {
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(check_field(app, "remember_args", "记住为默认参数", cx))
            .child(cancel_button(cx))
            .child(save_button(
                Overlay::ScriptArgs {
                    script: script_index,
                    remember: false,
                },
                cx,
            ))
    };

    ("脚本参数", 440., body, footer)
}

/// 脚本数据迁移弹窗：来源是废弃命令（justfile 里已不存在的旧 recipe），
/// 把它的备注 / 参数 / 隐藏状态搬到目标脚本。
pub(super) fn script_migrate_form(
    app: &CsmanApp,
    script_index: usize,
    cx: &mut Context<CsmanApp>,
) -> (&'static str, f32, Div, Div) {
    let project = current_project(app);
    let name = project
        .and_then(|p| p.scripts.get(script_index))
        .map(|s| s.name.clone())
        .unwrap_or_default();

    // 源列表 = 废弃命令；菜单入口已保证非空。
    let leftovers = project
        .map(|p| p.historical_scripts.clone())
        .unwrap_or_default();
    let selected = app.migrate_source.clone();

    let mut body = div()
        .child(
            div()
                .mb(px(8.))
                .flex()
                .items_center()
                .gap(px(6.))
                .child(widgets::icon("terminal", 13., 0.6))
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(widgets::text_color(TEXT))
                        .child(name),
                ),
        )
        .child(
            div()
                .mb(px(10.))
                .text_size(px(11.))
                .text_color(widgets::text_color(MUTED))
                .child(
                    "选择一个废弃命令，把它的备注、默认参数、隐藏状态搬过来；迁移是移动，完成后旧命令的数据会清掉",
                ),
        );

    let mut list = div().mb(px(10.)).flex().flex_col();
    if leftovers.is_empty() {
        list = list.child(
            div()
                .py(px(14.))
                .text_size(px(12.))
                .text_color(widgets::text_color(MUTED))
                .child("没有废弃命令"),
        );
    }
    for (index, leftover) in leftovers.iter().enumerate() {
        let source_name = leftover.clone();
        let mut row = div()
            .id(("migrate-source", index))
            .h(px(32.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(px(7.))
            .cursor_pointer()
            .hover(|style| style.bg(color(CARD_HOVER)))
            .child(widgets::icon("file-text", 13., 0.55))
            .child(
                div()
                    .flex_1()
                    .truncate()
                    .text_size(px(12.))
                    .text_color(widgets::text_color(TEXT))
                    .child(source_name.clone()),
            );
        if selected.as_deref() == Some(leftover.as_str()) {
            row = row.bg(color(SELECTED));
        }
        list = list.child(row.on_click(cx.listener(move |this, _, _, cx| {
            this.migrate_source = Some(source_name.clone());
            cx.notify();
        })));
    }
    body = body
        .child(widgets::field_label("来源脚本"))
        .child(list)
        .child(check_field(app, "migrate_notes", "备注", cx))
        .child(check_field(app, "migrate_args", "默认参数", cx))
        .child(check_field(app, "migrate_hidden", "隐藏状态", cx));

    let footer = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(cancel_button(cx))
        .child(
            div()
                .id("dialog-migrate")
                .h(px(32.))
                .px(px(18.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(8.))
                .bg(color(ACCENT))
                .cursor_pointer()
                .text_size(px(12.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(widgets::text_color(ON_ACCENT))
                .child("迁移")
                .on_click(cx.listener(move |this, _, _, cx| {
                    match save_form(this, Overlay::ScriptMigrate { script: script_index }, cx) {
                        Ok(message) => {
                            this.status = message;
                            this.close_overlay();
                        }
                        Err(err) => this.status = err,
                    }
                    cx.notify();
                })),
        );

    ("迁移脚本数据", 440., body, footer)
}

/// 参数面板：项目变量（justfile 的 `name := value`）与脚本参数的集中管理总览。
/// 行点击进入对应的编辑弹窗（变量编辑 / 脚本参数），面板本身纯展示。
pub(super) fn script_vars_panel(
    app: &CsmanApp,
    cx: &mut Context<CsmanApp>,
) -> (&'static str, f32, Div, Div) {
    let project = current_project(app);
    let just_vars = project.map(|p| &p.just_vars);
    let scopes = project.map(|p| &p.just_var_scopes);
    let values = project.map(|p| &p.just_values);
    let args = project.map(|p| &p.script_args);
    let var_count = just_vars.map(|m| m.len()).unwrap_or(0);
    let arg_groups = project
        .map(|p| {
            p.scripts
                .iter()
                .enumerate()
                .filter(|(_, script)| !script.params.is_empty())
                .count()
        })
        .unwrap_or(0);

    let mut body = div().child(
        div()
            .mb(px(10.))
            .text_size(px(11.))
            .text_color(widgets::text_color(MUTED))
            .child(
                "项目变量对所有脚本生效（运行时用 just --set 注入，不改动 justfile）；点行修改。脚本参数按命令保存默认值。",
            ),
    );

    // ---- 项目变量 ----
    body = body.child(widgets::field_label(&format!("项目变量（{var_count}）")));
    let mut vars_list = div().mb(px(10.)).flex().flex_col();
    match just_vars.filter(|m| !m.is_empty()) {
        Some(just_vars) => {
            for (index, (name, default)) in just_vars.iter().enumerate() {
                let var_name = name.clone();
                let mut row = div()
                    .id(("var-row", index))
                    .h(px(32.))
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .rounded(px(7.))
                    .cursor_pointer()
                    .hover(|style| style.bg(color(CARD_HOVER)))
                    .child(
                        div()
                            .w(px(120.))
                            .truncate()
                            .text_size(px(12.))
                            .text_color(widgets::text_color(TEXT))
                            .child(name.clone()),
                    );
                let (text, tone) = match values.and_then(|m| m.get(name)) {
                    Some(value) => (value.clone(), TEXT),
                    None => match default {
                        Some(default) => (default.clone(), MUTED),
                        None => ("动态".to_string(), MUTED),
                    },
                };
                row = row.child(
                    div()
                        .flex_1()
                        .truncate()
                        .text_size(px(12.))
                        .text_color(widgets::text_color(tone))
                        .child(text),
                );
                if let Some(scope) = scopes.and_then(|m| m.get(name)) {
                    row = row.child(
                        div()
                            .px(px(7.))
                            .py(px(2.))
                            .rounded(px(6.))
                            .bg(color(CARD_HOVER))
                            .text_size(px(10.))
                            .text_color(widgets::text_color(MUTED))
                            .child(format!("{} 个可选值", scope.len())),
                    );
                }
                vars_list = vars_list.child(row.on_click(cx.listener(move |this, _, _, cx| {
                    this.editing_var = Some(var_name.clone());
                    this.open_overlay(Overlay::JustVarEdit);
                    // 弹窗链：编辑弹窗取消 / 保存后回到参数面板
                    this.overlay_back = Some(Overlay::ScriptVars);
                    cx.notify();
                })));
            }
        }
        None => {
            vars_list = vars_list.child(
                div()
                    .pb(px(4.))
                    .text_size(px(12.))
                    .text_color(widgets::text_color(MUTED))
                    .child("justfile 里还没有 `name := value` 形式的变量"),
            );
        }
    }
    body = body.child(vars_list);

    // ---- 脚本参数 ----
    body = body.child(widgets::field_label(&format!(
        "脚本参数（{arg_groups} 个命令）"
    )));
    let mut args_list = div().flex().flex_col();
    let mut groups = project
        .map(|p| {
            p.scripts
                .iter()
                .enumerate()
                .filter(|(_, script)| !script.params.is_empty())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    match groups.is_empty() {
        true => {
            args_list = args_list.child(
                div()
                    .pb(px(4.))
                    .text_size(px(12.))
                    .text_color(widgets::text_color(MUTED))
                    .child("还没有带参数的脚本命令"),
            );
        }
        false => {
            for (script_index, script) in groups.drain(..) {
                let signature = crate::actions::param_signature(&script.params);
                args_list = args_list.child(
                    div()
                        .mt(px(4.))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(widgets::icon("terminal", 12., 0.55))
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(widgets::text_color(TEXT))
                                .child(script.name.clone()),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(px(10.))
                                .text_color(widgets::text_color(MUTED))
                                .child(signature),
                        ),
                );
                for (param_index, param) in script.params.iter().enumerate() {
                    let (text, tone) = match args
                        .and_then(|m| m.get(&script.name))
                        .and_then(|map| map.get(&param.name))
                    {
                        Some(value) => (value.clone(), TEXT),
                        None => match &param.default {
                            Some(default) if default.is_empty() => ("可选".to_string(), MUTED),
                            Some(default) => (format!("默认 {default}"), MUTED),
                            None => ("必填".to_string(), DANGER),
                        },
                    };
                    let mut row = div()
                        .id(("arg-row", script_index * 1000 + param_index))
                        .ml(px(18.))
                        .h(px(28.))
                        .px(px(8.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .rounded(px(7.))
                        .cursor_pointer()
                        .hover(|style| style.bg(color(CARD_HOVER)))
                        .child(
                            div()
                                .w(px(110.))
                                .truncate()
                                .text_size(px(12.))
                                .text_color(widgets::text_color(TEXT))
                                .child(param.name.clone()),
                        )
                        .child(
                            div()
                                .flex_1()
                                .truncate()
                                .text_size(px(12.))
                                .text_color(widgets::text_color(tone))
                                .child(text),
                        );
                    row = row.on_click(cx.listener(move |this, _, _, cx| {
                        this.open_overlay(Overlay::ScriptArgs {
                            script: script_index,
                            remember: true,
                        });
                        // 弹窗链：参数弹窗取消 / 保存后回到参数面板
                        this.overlay_back = Some(Overlay::ScriptVars);
                        cx.notify();
                    }));
                    args_list = args_list.child(row);
                }
            }
        }
    }
    body = body.child(args_list);

    let footer = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(
            div()
                .id("vars-close")
                .h(px(32.))
                .px(px(18.))
                .flex()
                .items_center()
                .rounded(px(8.))
                .border_1()
                .border_color(color(BORDER))
                .cursor_pointer()
                .text_size(px(12.))
                .text_color(widgets::text_color(TEXT))
                .child("关闭")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.close_overlay();
                    cx.notify();
                })),
        );

    ("参数面板", 560., body, footer)
}

/// 项目变量编辑弹窗：值（声明了可选值时以选项列表快选）+ 可选值（scope）编辑。
/// 保存后回到参数面板。
pub(super) fn just_var_edit_form(
    app: &CsmanApp,
    cx: &mut Context<CsmanApp>,
) -> (&'static str, f32, Div, Div) {
    let project = current_project(app);
    let name = app.editing_var.clone().unwrap_or_default();
    let default = project.and_then(|p| p.just_vars.get(&name)).cloned().flatten();

    let mut body = div()
        .child(
            div()
                .mb(px(8.))
                .flex()
                .items_center()
                .gap(px(6.))
                .child(widgets::icon("braces", 13., 0.6))
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(widgets::text_color(TEXT))
                        .child(name.clone()),
                ),
        )
        .child(
            div()
                .mb(px(8.))
                .text_size(px(11.))
                .text_color(widgets::text_color(MUTED))
                .child(match &default {
                    Some(default) => format!("justfile 默认值：{default}；改动会在运行脚本时用 just --set 注入"),
                    None => "这个变量在 justfile 里是表达式（动态求值）；设置后运行脚本时用 just --set 覆盖".to_string(),
                }),
        );

    // 可选值编辑行：每行一个输入框，减号移除该行；下方加号新增一行。
    // 读取当前行（ensure_form 按已声明选项初始化，点加减号动态增删）。
    let mut rows: Vec<(String, Entity<TextInput>)> = app
        .form
        .as_ref()
        .map(|form| {
            form.fields
                .iter()
                .filter(|(key, _)| key.starts_with("scope_"))
                .map(|(key, input)| (key.clone(), input.clone()))
                .collect()
        })
        .unwrap_or_default();
    if rows.is_empty() {
        // 兜底：没有 form 时也给一行空位
        let key = "scope_0".to_string();
        let entity = cx.new(|cx| TextInput::new("选项", String::new(), cx));
        rows.push((key, entity));
    }
    body = body.child(widgets::field_label("可选值"));
    for (key, input) in &rows {
        let remove_key = key.clone();
        body = body.child(
            div()
                .mb(px(6.))
                .flex()
                .items_center()
                .gap(px(6.))
                .child(div().flex_1().child(input.clone()))
                .child(
                    div()
                        .id(("scope-del", widgets::hash_id("scope-del", key)))
                        .h(px(28.))
                        .w(px(28.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(7.))
                        .border_1()
                        .border_color(color(BORDER))
                        .cursor_pointer()
                        .text_size(px(13.))
                        .text_color(widgets::text_color(MUTED))
                        .child("−")
                        .hover(|style| {
                            style
                                .bg(color(DANGER_SOFT))
                                .text_color(widgets::text_color(DANGER))
                                .border_color(color(DANGER))
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(form) = this.form.as_mut() {
                                form.fields.retain(|(k, _)| k != &remove_key);
                            }
                            cx.notify();
                        })),
                ),
        );
    }
    body = body.child(
        div()
            .id("scope-add")
            .mb(px(10.))
            .h(px(30.))
            .flex()
            .items_center()
            .gap(px(6.))
            .px(px(8.))
            .rounded(px(7.))
            .border_1()
            .border_color(color(BORDER))
            .cursor_pointer()
            .text_size(px(12.))
            .text_color(widgets::text_color(MUTED))
            .child("＋")
            .child("添加选项")
            .hover(|style| style.bg(color(CARD_HOVER)))
            .on_click(cx.listener(|this, _, _, cx| {
                if let Some(form) = this.form.as_mut() {
                    let mut index = 0;
                    while form
                        .fields
                        .iter()
                        .any(|(k, _)| k == &format!("scope_{index}"))
                    {
                        index += 1;
                    }
                    let entity = cx.new(|cx| TextInput::new("选项", String::new(), cx));
                    form.fields.push((format!("scope_{index}"), entity));
                }
                cx.notify();
            })),
    );

    let body = body
        .child(input_field(app, "var_value", "变量值（留空恢复 justfile 默认）"))
        .child(
            div()
                .text_size(px(10.))
                .text_color(widgets::text_color(MUTED))
                .child("每行一个可选值，变量在运行弹窗里变成点选；全部清空则任意输入"),
        );

    let footer = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(cancel_button(cx))
        .child(
            div()
                .id("dialog-var-save")
                .h(px(32.))
                .px(px(18.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(8.))
                .bg(color(ACCENT))
                .cursor_pointer()
                .text_size(px(12.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(widgets::text_color(ON_ACCENT))
                .child("保存")
                .on_click(cx.listener(move |this, _, _, cx| {
                    match save_form(this, Overlay::JustVarEdit, cx) {
                        Ok(message) => {
                            this.status = message;
                            // 回到参数面板继续编辑其它项
                            this.open_overlay(Overlay::ScriptVars);
                        }
                        Err(err) => this.status = err,
                    }
                    cx.notify();
                })),
        );

    ("编辑变量", 440., body, footer)
}
