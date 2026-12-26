use super::*;

use crate::infra::i18n::{t, tf};

pub(super) fn scripts_section(app: &CsmanApp, index: usize, cx: &mut Context<CsmanApp>) -> Div {
    let project = &app.projects[index];
    let visible: Vec<(usize, &crate::model::Script)> = project
        .scripts
        .iter()
        .enumerate()
        .filter(|(_, script)| !script.hidden || app.show_hidden)
        .collect();
    let hidden_count = project.scripts.iter().filter(|s| s.hidden).count();
    let exempt_count = project.scripts.iter().filter(|s| !s.confirm).count();

    let mut head = div()
        .px(px(16.))
        .pt(px(12.))
        .pb(px(8.))
        .flex()
        .items_center()
        .gap(px(8.))
        .child(widgets::section_title(
            "terminal",
            t("detail.section.scripts"),
            project.scripts.len(),
        ))
        .child(div().flex_1());

    if hidden_count > 0 {
        head = head.child(div().child(widgets::pill(
            tf(
                "detail.scripts.hidden",
                &[("count", &hidden_count.to_string())],
            ),
            MUTED,
            CARD_HOVER,
        )));
    }
    // 豁免名单可见性：计数一眼看总量，行内闪电图标标出具体是哪些
    if exempt_count > 0 {
        head = head.child(div().child(widgets::pill(
            tf(
                "detail.scripts.exempt",
                &[("count", &exempt_count.to_string())],
            ),
            MUTED,
            CARD_HOVER,
        )));
    }
    // 参数面板：项目变量 + 脚本参数集中管理
    head = head.child(
        div()
            .id("script-vars-panel")
            .w(px(26.))
            .h(px(24.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(7.))
            .cursor_pointer()
            .hover(|style| style.bg(color(CARD_HOVER)))
            .child(widgets::icon("braces", 14., 0.7))
            .on_click(cx.listener(|this, _, _, cx| {
                this.open_overlay(Overlay::ScriptVars);
                cx.notify();
            })),
    );
    head = head.child(
        div()
            .id("toggle-hidden-scripts")
            .w(px(26.))
            .h(px(24.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(7.))
            .cursor_pointer()
            .hover(|style| style.bg(color(CARD_HOVER)))
            .child(widgets::icon(
                if app.show_hidden { "eye" } else { "eye-off" },
                14.,
                0.7,
            ))
            .on_click(cx.listener(|this, _, _, cx| {
                this.toggle_script_visibility();
                cx.notify();
            })),
    );

    let mut body = div().px(px(16.)).pb(px(12.));
    if visible.is_empty() {
        // 区块只在项目有脚本时渲染，走到这里说明全部隐藏且当前未显示隐藏项。
        body = body.child(
            div()
                .pt(px(2.))
                .pb(px(4.))
                .text_size(px(12.))
                .text_color(widgets::text_color(MUTED))
                .child(tf(
                    "detail.scripts.all_hidden",
                    &[("count", &hidden_count.to_string())],
                )),
        );
    } else {
        let mut grid = div().flex().flex_col().w_full().gap(px(6.));
        for chunk in visible.chunks(3) {
            let mut row = div().flex().w_full().gap(px(6.));
            // 每行固定三个等宽格子，末行不足三个时用空格子占位，
            // 保证最后一行按钮的宽度和上面的行一致。
            for slot in 0..3 {
                let mut cell = div().flex_1().min_w(px(0.));
                if let Some((script_index, script)) = chunk.get(slot) {
                    cell = cell.child(script_button(app, index, *script_index, script, cx));
                }
                row = row.child(cell);
            }
            grid = grid.child(row);
        }
        body = body.child(grid);
    }

    div()
        .mb(px(10.))
        .rounded(px(12.))
        .border_1()
        .border_color(color(BORDER))
        .bg(color(CARD))
        .child(head)
        .child(body)
}

fn script_button(
    _app: &CsmanApp,
    project_index: usize,
    script_index: usize,
    script: &crate::model::Script,
    cx: &mut Context<CsmanApp>,
) -> impl IntoElement {
    let name = script.name.clone();
    let hidden = script.hidden;
    let status_hide = if hidden {
        t("detail.scripts.unhide")
    } else {
        t("detail.scripts.hide")
    }
    .to_string();
    // 已免确认的脚本行首用淡色闪电（点一下直接跑），与需要确认的播放键区分
    let confirm_tag = if script.confirm {
        ""
    } else {
        t("detail.scripts.confirmed_tag")
    };
    let hover_text = {
        let note = script.description.trim();
        let info = if note.is_empty() {
            script.cmd.clone()
        } else {
            note.to_string()
        };
        // 带参数的 recipe 提示签名，如 deploy <target> [env=dev]
        format!(
            "{}{} · {}{}",
            script.name,
            crate::actions::param_signature(&script.params),
            info,
            confirm_tag
        )
    };
    div()
        .id(("script", project_index * 1000 + script_index))
        .w_full()
        .min_w(px(0.))
        .h(px(30.))
        .px(px(8.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded(px(8.))
        .border_1()
        .border_color(color(BORDER))
        .bg(color(BG))
        .cursor_pointer()
        .hover(|style| style.bg(color(CARD_HOVER)))
        .when(hidden, |el| el.opacity(0.55))
        .child(widgets::icon(
            if hidden {
                "eye-off"
            } else if script.confirm {
                "play"
            } else {
                "zap"
            },
            12.,
            if hidden || script.confirm { 0.7 } else { 0.5 },
        ))
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .truncate()
                .text_size(px(12.))
                .text_color(widgets::text_color(if hidden { MUTED } else { TEXT }))
                .child(name),
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            let found = this.projects.get(project_index).and_then(|project| {
                project
                    .scripts
                    .get(script_index)
                    .map(|script| (project.clone(), script.clone()))
            });
            let Some((project, script)) = found else {
                this.status = t("detail.scripts.not_found").into();
                cx.notify();
                return;
            };
            // 开启「运行前确认」的脚本先弹确认框，防误触危险命令
            if script.confirm {
                this.open_overlay(Overlay::Confirm(ConfirmKind::RunScript {
                    script: script_index,
                }));
                cx.notify();
                return;
            }
            // 四种情况：无参直接跑 / 已保存参数直接跑 / 全部参数有默认值直接跑 / 缺必填参数弹窗
            let saved = project.script_args.get(&script.name);
            let ready = script.params.iter().all(|param| {
                param.variadic
                    || param.default.is_some()
                    || saved
                        .and_then(|map| map.get(&param.name))
                        .map(|value| !value.trim().is_empty())
                        .unwrap_or(false)
            });
            if script.params.is_empty() || ready {
                let (ok, text) = match crate::actions::build_script_cmd(&script, saved) {
                    Ok(cmd) => {
                        match crate::actions::run_script(&this.config, &project, &script.name, &cmd)
                        {
                            Ok(()) => (
                                true,
                                tf("detail.scripts.started", &[("name", &script.name)]),
                            ),
                            Err(err) => (false, err),
                        }
                    }
                    Err(err) => (false, err),
                };
                this.show_toast(ok, text, cx);
            } else {
                this.open_overlay(Overlay::ScriptArgs {
                    script: script_index,
                    remember: false,
                });
            }
            cx.notify();
        }))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                this.hint = status_hide.clone();
                this.open_menu(
                    MenuKind::Script,
                    script_index,
                    event.position.x,
                    event.position.y,
                );
                cx.notify();
            }),
        )
        .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
            if *hovered {
                this.hint = hover_text.clone();
            } else if this.hint == hover_text {
                this.hint.clear();
            }
            cx.notify();
        }))
}
