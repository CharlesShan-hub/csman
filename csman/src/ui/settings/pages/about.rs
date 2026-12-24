//! 设置 · 介绍页：品牌横幅、特性卡片、更新卡片、组件检查卡片与底部链接行。

use gpui::{
    ClickEvent, Context, Div, FontWeight, ParentElement, Styled, div, prelude::*, px, relative, svg,
};

use crate::app::CsmanApp;
use crate::theme::{
    ACCENT, APP_VERSION, BORDER, CARD, CARD_HOVER, DANGER, GITHUB_URL, LUCIDE_URL, MUTED, TEXT,
    WARN, color,
};
use crate::ui::widgets;
use crate::updater;

pub fn render(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .pt(px(10.))
        .child(widgets::banner(
            &app.config.logo(),
            &app.config.theme_name(),
            560.,
            148.,
            &format!("v{APP_VERSION}"),
        ))
        .child(
            div()
                .mt(px(16.))
                .w(px(560.))
                .flex()
                .flex_col()
                .gap(px(10.))
                .rounded(px(10.))
                .border_1()
                .border_color(color(BORDER))
                .bg(color(CARD))
                .p(px(14.))
                .child(feature_line(
                    "package",
                    "项目、脚本、SSH、密码、链接 —— 一个入口全收拢",
                ))
                .child(feature_line(
                    "cable",
                    "连接全局注册、项目按名字引用，改一处全局生效",
                ))
                .child(feature_line(
                    "shield-check",
                    "密码保存在系统凭据管理器，备份文件 AES-256 加密",
                )),
        )
        .child(update_section(app, cx))
        .child(component_section(app, cx))
        .child(links_row(cx))
        .child(div().h(px(6.)))
}

// ---------- 简介卡片 ----------

fn feature_line(icon_name: &'static str, text: &str) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(9.))
        .child(widgets::icon(icon_name, 14., 0.65))
        .child(
            div()
                .text_size(px(12.))
                .text_color(widgets::text_color(TEXT))
                .child(text.to_string()),
        )
}

// ---------- 更新卡片 ----------

fn update_section(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> Div {
    let mut section = div()
        .mt(px(14.))
        .w(px(560.))
        .flex()
        .flex_col()
        .gap(px(10.))
        .rounded(px(10.))
        .border_1()
        .border_color(color(BORDER))
        .bg(color(CARD))
        .p(px(14.));

    // 标题行：标题 + 版本胶囊 + 连通性结果胶囊 + 常驻按钮（连通性测试 / 发布页）
    let releases_url = format!("{GITHUB_URL}/releases");
    section = section
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(title("更新"))
                .child(version_pill(&format!("当前 v{APP_VERSION}")))
                .child(div().flex_1())
                .child(ping_result(&app.ping))
                .child(secondary_button(
                    "update-ping",
                    "连通性测试",
                    cx.listener(|app, _, _, cx| app.ping_github(cx)),
                ))
                .child(secondary_button(
                    "update-open-release",
                    "发布页",
                    move |_, _, cx| cx.open_url(&releases_url),
                )),
        );

    match app.update.clone() {
        updater::Phase::Idle => {
            section = section
                .child(status_line(
                    "refresh-cw",
                    MUTED,
                    "还没检查过更新；检查与下载都在后台进行，不影响当前窗口。",
                ))
                .child(actions(vec![pill(
                    "update-check",
                    "检查更新",
                    false,
                    cx.listener(|app, _, _, cx| app.check_for_update(cx)),
                )]));
        }
        updater::Phase::Checking => {
            section = section.child(status_line("refresh-cw", MUTED, "正在检查更新…"));
        }
        updater::Phase::UpToDate(latest) => {
            section = section
                .child(status_line(
                    "check",
                    ACCENT,
                    &format!("已是最新版本。当前 v{APP_VERSION}，GitHub 最新 v{latest}。"),
                ))
                .child(actions(vec![pill(
                    "update-check-again",
                    "再次检查",
                    false,
                    cx.listener(|app, _, _, cx| app.check_for_update(cx)),
                )]));
        }
        updater::Phase::Available(info) => {
            section = section
                .child(status_line(
                    "cloud",
                    ACCENT,
                    &format!(
                        "发现新版本 {}；下载完成后自动替换程序文件，重启即生效。",
                        info.tag
                    ),
                ))
                .child(actions(vec![pill(
                    "update-download",
                    "下载并更新",
                    true,
                    cx.listener(|app, _, _, cx| app.download_update(cx)),
                )]));
        }
        updater::Phase::Downloading { received, total } => {
            section = section.child(match total {
                Some(total) if total > 0 => status_line(
                    "refresh-cw",
                    MUTED,
                    &format!("下载中 {:.1} / {:.1} MB", mb(received), mb(total)),
                ),
                _ => status_line(
                    "refresh-cw",
                    MUTED,
                    &format!("下载中 {:.1} MB", mb(received)),
                ),
            });
            if let Some(total) = total.filter(|&value| value > 0) {
                section = section.child(progress_bar(received as f32 / total as f32));
            }
            section = section.child(muted_hint(
                "下载完成后会自动替换程序文件，别急着关窗口。",
            ));
        }
        updater::Phase::Ready { tag, size } => {
            section = section
                .child(status_line(
                    "check",
                    ACCENT,
                    &format!(
                        "{tag}（{:.1} MB）已就位，当前会话仍是旧版本。点「立即重启」马上换新版，不点的话下次打开生效。",
                        mb(size)
                    ),
                ))
                .child(actions(vec![pill(
                    "update-restart",
                    "立即重启",
                    true,
                    cx.listener(|app, _, _, _| app.restart_now()),
                )]));
        }
        updater::Phase::Failed(err) => {
            section = section
                .child(status_line("triangle-alert", DANGER, &format!("更新失败：{err}")))
                .child(actions(vec![pill(
                    "update-retry",
                    "重试",
                    false,
                    cx.listener(|app, _, _, cx| app.check_for_update(cx)),
                )]));
        }
    }
    section
}

// ---------- 组件检查卡片 ----------

fn component_section(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> Div {
    let missing = app.components.iter().any(|state| !state.ok);
    let mut section = div()
        .mt(px(14.))
        .w(px(560.))
        .flex()
        .flex_col()
        .gap(px(10.))
        .rounded(px(10.))
        .border_1()
        .border_color(color(BORDER))
        .bg(color(CARD))
        .p(px(14.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(title("组件检查"))
                .child(version_pill(&format!("同版本 v{APP_VERSION} 补齐"))),
        );

    for state in &app.components {
        let component = state.component;
        let text = match (state.ok, state.size) {
            (true, Some(size)) => format!(
                "{}（{}）· {} · 就位",
                component.label,
                component.file_name,
                file_size_text(size)
            ),
            (false, Some(size)) => format!(
                "{}（{}）· {} · 不完整（至少需要 {}）",
                component.label,
                component.file_name,
                file_size_text(size),
                file_size_text(component.min_bytes)
            ),
            _ => format!("{}（{}）· 缺失", component.label, component.file_name),
        };
        section = section.child(if state.ok {
            status_line("check", ACCENT, &text)
        } else {
            status_line("triangle-alert", DANGER, &text)
        });
    }

    section = match &app.component_repair {
        updater::RepairPhase::Idle => section.child(if missing {
            status_line(
                "triangle-alert",
                WARN,
                "检测到组件缺失或不完整；点「拉取补齐」从同版本发布包取回。",
            )
        } else {
            status_line(
                "check",
                MUTED,
                "随主程序同行的组件都在位；缺失时可用同版本发布包补齐。",
            )
        }),
        updater::RepairPhase::Repairing => section.child(status_line(
            "refresh-cw",
            MUTED,
            "正在下载同版本发布包并补齐组件…",
        )),
        updater::RepairPhase::Done(message) => {
            section.child(status_line("check", ACCENT, message))
        }
        updater::RepairPhase::Failed(err) => {
            section.child(status_line("triangle-alert", DANGER, &format!("补齐失败：{err}")))
        }
    };

    if missing && !matches!(app.component_repair, updater::RepairPhase::Repairing) {
        let label = if matches!(app.component_repair, updater::RepairPhase::Failed(_)) {
            "重新拉取"
        } else {
            "拉取补齐"
        };
        section = section.child(actions(vec![pill(
            "components-repair",
            label,
            true,
            cx.listener(|app, _, _, cx| app.repair_components(cx)),
        )]));
    }
    section
}

fn file_size_text(bytes: u64) -> String {
    if bytes >= 1_000_000 {
        format!("{:.1} MB", mb(bytes))
    } else if bytes >= 1_000 {
        format!("{:.0} KB", bytes as f64 / 1024.)
    } else {
        format!("{bytes} B")
    }
}

fn title(text: &str) -> Div {
    div()
        .text_size(px(13.))
        .font_weight(FontWeight::BOLD)
        .text_color(widgets::text_color(TEXT))
        .child(text.to_string())
}

fn version_pill(text: &str) -> Div {
    div()
        .px(px(8.))
        .h(px(20.))
        .flex()
        .items_center()
        .rounded(px(6.))
        .bg(color(CARD_HOVER))
        .text_size(px(11.))
        .text_color(widgets::text_color(MUTED))
        .child(text.to_string())
}

/// 状态行：彩色图标 + 文字。文字 min_w(0) 保证收缩换行，永远不会把按钮挤出卡片。
fn status_line(icon_name: &'static str, fg: impl Into<u32>, text: &str) -> Div {
    div()
        .flex()
        .items_start()
        .gap(px(8.))
        .child(status_icon(icon_name, fg))
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .whitespace_normal()
                .text_size(px(12.))
                .text_color(widgets::text_color(TEXT))
                .child(text.to_string()),
        )
}

fn status_icon(icon_name: &'static str, fg: impl Into<u32>) -> Div {
    let size = px(14.);
    div()
        .w(size)
        .h(size)
        .flex_shrink_0()
        .mt(px(2.))
        .child(
            svg()
                .path(format!("icons/svg/{icon_name}.svg"))
                .w(size)
                .h(size)
                .text_color(color(fg)),
        )
}

fn progress_bar(value: f32) -> Div {
    div()
        .h(px(5.))
        .w_full()
        .rounded(px(3.))
        .bg(color(BORDER))
        .child(
            div()
                .h(px(5.))
                .w(relative(value.clamp(0.02, 1.0)))
                .rounded(px(3.))
                .bg(color(ACCENT)),
        )
}

fn muted_hint(text: &str) -> Div {
    div()
        .text_size(px(11.))
        .text_color(widgets::text_color(MUTED))
        .child(text.to_string())
}

/// 按钮行：独立一行，与状态文字分离。
fn actions(buttons: Vec<gpui::Stateful<Div>>) -> Div {
    let mut row = div().flex().items_center().gap(px(8.));
    for button in buttons {
        row = row.child(button);
    }
    row
}

fn pill(
    id: &'static str,
    label: &str,
    accent: bool,
    on_click: impl Fn(&ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> gpui::Stateful<gpui::Div> {
    widgets::pill_button(id, label, accent).on_click(on_click)
}

/// 次按钮：弱化样式，只做与更新无关的辅助动作（如打开网页）。
fn secondary_button<F>(id: &'static str, label: &str, on_click: F) -> gpui::Stateful<gpui::Div>
where
    F: Fn(&ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
{
    div()
        .id(id)
        .h(px(26.))
        .px(px(12.))
        .flex()
        .items_center()
        .rounded(px(8.))
        .border_1()
        .border_color(color(BORDER))
        .cursor_pointer()
        .hover(|style| style.bg(color(CARD_HOVER)))
        .text_size(px(12.))
        .text_color(widgets::text_color(MUTED))
        .child(label.to_string())
        .on_click(on_click)
}

// ---------- 底部链接行 ----------

fn links_row(cx: &mut Context<CsmanApp>) -> Div {
    div()
        .mt(px(14.))
        .w(px(560.))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .child(link_button("about-github", "GitHub 仓库", GITHUB_URL, cx))
        .child(dot())
        .child(link_button(
            "about-icons",
            "图标素材 · iconfont 猫猫合集",
            crate::theme::ICON_URL,
            cx,
        ))
        .child(dot())
        .child(link_button("about-lucide", "Lucide（ISC）", LUCIDE_URL, cx))
}

fn dot() -> Div {
    div()
        .text_size(px(11.))
        .text_color(widgets::text_color(MUTED))
        .child("·")
}

fn link_button(
    id: &'static str,
    label: &str,
    url: &str,
    cx: &mut Context<CsmanApp>,
) -> gpui::Stateful<Div> {
    let url = url.to_string();
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(3.))
        .cursor_pointer()
        .text_size(px(11.))
        .text_color(widgets::text_color(MUTED))
        .hover(|style| style.text_color(color(TEXT)))
        .child(label.to_string())
        .child(widgets::icon("arrow-up-right", 10., 0.45))
        .on_click(cx.listener(move |_, _, _, cx| {
            cx.open_url(&url);
        }))
}

fn mb(bytes: u64) -> f64 {
    bytes as f64 / (1024. * 1024.)
}

// ---------- 连通性测试 ----------

/// 连通性测试结果胶囊（Clash 风格：彩点 + 毫秒）。未测试时占位为空。
fn ping_result(phase: &updater::PingPhase) -> Div {
    match phase {
        updater::PingPhase::Idle => div(),
        updater::PingPhase::Testing => ping_pill(MUTED, "测试中…"),
        updater::PingPhase::Done(ms) => ping_pill(ping_color(*ms), &format!("GitHub {ms} ms")),
        updater::PingPhase::Failed(_) => ping_pill(DANGER, "不可达"),
    }
}

fn ping_pill(fg: impl Into<u32>, text: &str) -> Div {
    div()
        .px(px(8.))
        .h(px(20.))
        .flex()
        .items_center()
        .gap(px(5.))
        .rounded(px(6.))
        .bg(color(CARD_HOVER))
        .text_size(px(11.))
        .text_color(widgets::text_color(MUTED))
        .child(div().w(px(6.)).h(px(6.)).rounded_full().bg(color(fg)))
        .child(text.to_string())
}

/// Clash 的延迟配色：<200ms 绿、<500ms 黄、更慢红。
fn ping_color(ms: u64) -> impl Into<u32> {
    if ms < 200 {
        ACCENT
    } else if ms < 500 {
        WARN
    } else {
        DANGER
    }
}
