//! 设置 · 命令行：终端选择与 PATH 设置。

#[cfg(windows)]
use std::env;
#[cfg(any(windows, target_os = "macos"))]
use std::path::Path;

use gpui::{
    Context, Div, FontWeight, ParentElement, PathPromptOptions, Styled, div, prelude::*, px,
};

use super::card;
use crate::app::CsmanApp;
use crate::infra::i18n::{t, tf};
#[cfg(windows)]
use crate::infra::path_env;
use crate::theme::{ACCENT, MUTED, SELECTED, TEXT};
#[cfg(windows)]
use crate::theme::{BORDER, color};
use crate::ui::widgets;

#[cfg(target_os = "macos")]
fn terminals() -> Vec<(&'static str, &'static str)> {
    vec![("Terminal", t("settings.command.terminal_macos_label"))]
}

#[cfg(not(target_os = "macos"))]
fn terminals() -> Vec<(&'static str, &'static str)> {
    vec![
        ("wt", "Windows Terminal"),
        ("pwsh", "PowerShell 7"),
        ("powershell", "Windows PowerShell"),
        ("cmd", t("settings.command.terminal_cmd_label")),
        ("wsl", "WSL"),
    ]
}

pub fn render(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> Div {
    let default_key = app.config.terminal_name();
    let terminals = terminals();
    let detected = terminals
        .iter()
        .filter(|(key, _)| terminal_path(app, key).is_some())
        .count();

    let mut page = div().flex().flex_col().child(
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(
                div()
                    .text_size(px(15.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(widgets::text_color(TEXT))
                    .child(t("settings.command.title")),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(widgets::text_color(MUTED))
                    .child(tf(
                        "settings.command.detected_count",
                        &[
                            ("detected", &detected.to_string()),
                            ("total", &terminals.len().to_string()),
                        ],
                    )),
            )
            .child(div().flex_1())
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(widgets::text_color(MUTED))
                    .child(t("settings.command.hint")),
            ),
    );

    let mut list = div().flex().flex_col().mt(px(6.));
    for &(key, label) in &terminals {
        let selected = key == default_key;
        let custom = app
            .config
            .terminal_paths
            .get(key)
            .cloned()
            .filter(|s| !s.trim().is_empty());
        let path = terminal_path(app, key);
        let shown = match (&path, &custom) {
            (Some(path), Some(_)) => tf(
                "settings.command.terminal_custom_path",
                &[("path", path.as_str())],
            ),
            (Some(path), None) => path.clone(),
            (None, _) => t("settings.command.not_detected").to_string(),
        };

        let mut right = div().flex().items_center().gap(px(2.));
        if selected {
            right = right.child(div().mr(px(4.)).child(widgets::pill(
                t("settings.default"),
                ACCENT,
                SELECTED,
            )));
        }
        right = right.child(
            super::tool("pencil", false)
                .id(("terminal-pencil", widgets::hash_id("terminal-pencil", key)))
                .on_click(cx.listener(move |_, _, _, cx| {
                    let terminal_key = key.to_string();
                    let receiver = cx.prompt_for_paths(PathPromptOptions {
                        files: true,
                        directories: false,
                        multiple: false,
                        prompt: Some(t("settings.command.pick_executable_prompt").into()),
                    });
                    cx.spawn(async move |weak, cx| {
                        let picked = match receiver.await {
                            Ok(Ok(Some(mut paths))) => paths.pop(),
                            _ => None,
                        };
                        if let Some(path) = picked {
                            weak.update(cx, |this, cx| {
                                this.set_terminal_path(
                                    &terminal_key,
                                    Some(path.display().to_string()),
                                    cx,
                                );
                                cx.notify();
                            })
                            .ok();
                        }
                    })
                    .detach();
                })),
        );
        if custom.is_some() {
            right = right.child(
                super::tool("x", true)
                    .id(("terminal-clear", widgets::hash_id("terminal-clear", key)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.set_terminal_path(key, None, cx);
                        cx.notify();
                    })),
            );
        }

        let toggle_key = key;
        list = list.child(
            card()
                .flex()
                .items_center()
                .gap(px(9.))
                .child(
                    div()
                        .id((
                            "terminal-default",
                            widgets::hash_id("terminal-default", key),
                        ))
                        .cursor_pointer()
                        .child(widgets::checkbox(selected))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.config.terminal = Some(toggle_key.to_string());
                            this.persist_config();
                            cx.notify();
                        })),
                )
                .child(widgets::icon("terminal", 15., 0.6))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(1.))
                        .flex_1()
                        .min_w(px(0.))
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(widgets::text_color(TEXT))
                                .child(label),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(px(11.))
                                .text_color(widgets::text_color(MUTED))
                                .child(shown),
                        ),
                )
                .child(right),
        );
    }
    page = page.child(list);

    // 把 exe 目录加入用户 PATH：依赖注册表，仅 Windows 提供
    #[cfg(windows)]
    {
        page = path_section(page, cx);
    }
    page
}

/// 「直接使用 csman 命令」：读取 / 写入用户 PATH（Windows 注册表）。
#[cfg(windows)]
fn path_section(mut page: Div, cx: &mut Context<CsmanApp>) -> Div {
    page = page.child(div().h(px(1.)).w_full().bg(color(BORDER)).my(px(14.)));

    page = page.child(
        div()
            .text_size(px(13.))
            .font_weight(FontWeight::BOLD)
            .text_color(widgets::text_color(TEXT))
            .child(t("settings.command.path_section_title")),
    );
    page = page.child(
        div()
            .text_size(px(11.))
            .text_color(widgets::text_color(MUTED))
            .child(t("settings.command.path_section_desc")),
    );

    let exe = env::current_exe().ok();
    let exe_dir = exe.as_ref().and_then(|p| p.parent()).map(Path::to_path_buf);
    let user_path_value = path_env::read_user_path().unwrap_or_default();
    let in_path = exe_dir
        .as_ref()
        .map(|dir| path_env::path_has_dir(&user_path_value, dir))
        .unwrap_or(false);
    let toggle_dir = exe_dir.clone();

    let exe_text = match &exe {
        Some(path) => path.display().to_string(),
        None => t("settings.command.exe_not_found").to_string(),
    };
    page = page.child(
        div()
            .mt(px(8.))
            .truncate()
            .text_size(px(11.))
            .text_color(widgets::text_color(MUTED))
            .child(tf("settings.command.exe_label", &[("path", &exe_text)])),
    );

    page = page.child(
        div()
            .mt(px(4.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .flex_1()
                    .text_size(px(11.))
                    .text_color(widgets::text_color(MUTED))
                    .child(if in_path {
                        t("settings.command.path_in_path")
                    } else {
                        t("settings.command.path_not_in_path")
                    }),
            )
            .child(
                div()
                    .id("toggle-path")
                    .h(px(26.))
                    .px(px(12.))
                    .flex()
                    .items_center()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(color(BORDER))
                    .cursor_pointer()
                    .hover(|style| style.bg(color(crate::theme::CARD_HOVER)))
                    .text_size(px(12.))
                    .text_color(widgets::text_color(TEXT))
                    .child(if in_path {
                        t("settings.command.remove_from_path")
                    } else {
                        t("settings.command.add_to_path")
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(dir) = toggle_dir.as_ref() {
                            this.status = match path_env::toggle_user_path(dir, !in_path) {
                                Ok(()) if in_path => tf(
                                    "settings.command.path_removed",
                                    &[("path", &dir.display().to_string())],
                                ),
                                Ok(()) => tf(
                                    "settings.command.path_added",
                                    &[("path", &dir.display().to_string())],
                                ),
                                Err(err) => err,
                            };
                        }
                        cx.notify();
                    })),
            ),
    );
    page
}

fn terminal_path(app: &CsmanApp, key: &str) -> Option<String> {
    if let Some(custom) = app
        .config
        .terminal_paths
        .get(key)
        .cloned()
        .filter(|s| !s.trim().is_empty())
    {
        return Some(custom);
    }
    // Terminal.app 不是 PATH 里的可执行文件，按固定位置探测
    #[cfg(target_os = "macos")]
    if key == "Terminal" {
        return [
            "/System/Applications/Utilities/Terminal.app",
            "/Applications/Utilities/Terminal.app",
        ]
        .into_iter()
        .find(|p| Path::new(p).is_dir())
        .map(str::to_string);
    }
    crate::actions::which(key).map(|p| p.display().to_string())
}
