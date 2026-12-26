//! 参数面板与项目变量编辑弹窗（0.11.0 命令参数配置）。

use super::*;

use crate::infra::i18n::{t, tf};
use gpui::{Context, Div, Entity, FontWeight};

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
            .child(t("dialog.script_vars.intro")),
    );

    // ---- 项目变量 ----
    let var_count_text = var_count.to_string();
    body = body.child(widgets::field_label(tf(
        "dialog.script_vars.vars_section",
        &[("count", var_count_text.as_str())],
    )));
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
                        None => (t("dialog.script_vars.dynamic").to_string(), MUTED),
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
                    let count = scope.len().to_string();
                    row = row.child(
                        div()
                            .px(px(7.))
                            .py(px(2.))
                            .rounded(px(6.))
                            .bg(color(CARD_HOVER))
                            .text_size(px(10.))
                            .text_color(widgets::text_color(MUTED))
                            .child(tf(
                                "dialog.script_vars.scope_choices",
                                &[("count", count.as_str())],
                            )),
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
                    .child(t("dialog.script_vars.vars_empty")),
            );
        }
    }
    body = body.child(vars_list);

    // ---- 脚本参数 ----
    let arg_groups_text = arg_groups.to_string();
    body = body.child(widgets::field_label(tf(
        "dialog.script_vars.args_section",
        &[("count", arg_groups_text.as_str())],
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
                    .child(t("dialog.script_vars.args_empty")),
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
                            Some(default) if default.is_empty() => {
                                (t("dialog.script_vars.optional").to_string(), MUTED)
                            }
                            Some(default) => (
                                tf(
                                    "dialog.script_vars.default_value",
                                    &[("value", default.as_str())],
                                ),
                                MUTED,
                            ),
                            None => (t("dialog.script_vars.required").to_string(), DANGER),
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

    let footer = div().flex().items_center().gap(px(8.)).child(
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
            .child(t("common.close"))
            .on_click(cx.listener(|this, _, _, cx| {
                this.close_overlay();
                cx.notify();
            })),
    );

    (t("dialog.script_vars.title"), 560., body, footer)
}

/// 项目变量编辑弹窗：值（声明了可选值时以选项列表快选）+ 可选值（scope）编辑。
/// 保存后回到参数面板。
pub(super) fn just_var_edit_form(
    app: &CsmanApp,
    cx: &mut Context<CsmanApp>,
) -> (&'static str, f32, Div, Div) {
    let project = current_project(app);
    let name = app.editing_var.clone().unwrap_or_default();
    let default = project
        .and_then(|p| p.just_vars.get(&name))
        .cloned()
        .flatten();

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
                    Some(default) => tf(
                        "dialog.script_vars.var_default_hint",
                        &[("value", default.as_str())],
                    ),
                    None => t("dialog.script_vars.var_dynamic_hint").to_string(),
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
        let entity = cx.new(|cx| {
            TextInput::new(
                t("dialog.script_vars.option_placeholder"),
                String::new(),
                cx,
            )
        });
        rows.push((key, entity));
    }
    body = body.child(widgets::field_label(t("dialog.script_vars.scope_label")));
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
            .child(t("dialog.script_vars.add_option"))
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
                    let entity = cx.new(|cx| {
                        TextInput::new(
                            t("dialog.script_vars.option_placeholder"),
                            String::new(),
                            cx,
                        )
                    });
                    form.fields.push((format!("scope_{index}"), entity));
                }
                cx.notify();
            })),
    );

    let body = body
        .child(input_field(
            app,
            "var_value",
            t("dialog.script_vars.var_value_label"),
        ))
        .child(
            div()
                .text_size(px(10.))
                .text_color(widgets::text_color(MUTED))
                .child(t("dialog.script_vars.scope_hint")),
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
                .child(t("common.save"))
                .on_click(cx.listener(move |this, _, _, cx| {
                    match save_form(this, Overlay::JustVarEdit, cx) {
                        Ok(message) => {
                            this.show_toast(true, message, cx);
                            // 回到参数面板继续编辑其它项
                            this.open_overlay(Overlay::ScriptVars);
                        }
                        Err(err) => this.status = err,
                    }
                    cx.notify();
                })),
        );

    (t("dialog.script_vars.var_edit_title"), 440., body, footer)
}
