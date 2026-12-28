//! 通用确认弹窗：危险操作前的一次拦截。

use super::*;

use crate::infra::i18n::{t, tf};
use gpui::{Context, Div, FontWeight};

pub(super) fn confirm(
    app: &CsmanApp,
    kind: ConfirmKind,
    cx: &mut Context<CsmanApp>,
) -> (&'static str, f32, Div, Div) {
    let message = confirm_message(app, kind);
    let mut body = div().child(
        div()
            .flex()
            .items_center()
            .gap(px(9.))
            .child(
                div()
                    .w(px(32.))
                    .h(px(32.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(99.))
                    .bg(color(DANGER_SOFT))
                    .child(widgets::icon("triangle-alert", 16., 0.9)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .whitespace_normal()
                    .text_size(px(12.))
                    .text_color(widgets::text_color(TEXT))
                    .child(message),
            ),
    );
    // 「只影响记录」的提示只对移出 / 删除类确认有意义；运行脚本是真实执行命令，
    // 放弃修改是丢输入，AI 命令确认自带说明，都不显示
    if !matches!(
        kind,
        ConfirmKind::RunScript { .. }
            | ConfirmKind::DiscardForm
            | ConfirmKind::AiRunCommand
            | ConfirmKind::AiDeleteProfile(_)
    ) {
        body = body.child(
            div()
                .mt(px(8.))
                .text_size(px(11.))
                .text_color(widgets::text_color(MUTED))
                .child(t("dialog.confirm.record_only_hint")),
        );
    }

    let footer = match kind {
        // 放弃修改：取消 = 继续编辑（dismiss_overlay 恢复原表单），确认 = 真正丢弃
        ConfirmKind::DiscardForm => div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(cancel_button(cx))
            .child(
                div()
                    .id("confirm-discard")
                    .h(px(32.))
                    .px(px(16.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(8.))
                    .bg(color(DANGER))
                    .cursor_pointer()
                    .hover(|style| style.bg(color(DANGER_HOVER)))
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(widgets::text_color(0x00ff_ffff_u32))
                    .child(t("dialog.confirm.discard_button"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let back = this.dismiss_back.take();
                        match back {
                            Some(back) => this.open_overlay(back),
                            None => this.close_overlay(),
                        }
                        this.show_toast(true, t("dialog.confirm.discard_status"), cx);
                        cx.notify();
                    })),
            ),
        _ => div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(cancel_button(cx))
            .child(
                div()
                    .id("confirm-ok")
                    .h(px(32.))
                    .px(px(16.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(8.))
                    .bg(color(DANGER))
                    .cursor_pointer()
                    .hover(|style| style.bg(color(DANGER_HOVER)))
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(widgets::text_color(0x00ff_ffff_u32))
                    .child(t("common.confirm"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.apply_confirm(kind, cx);
                        this.close_overlay();
                        cx.notify();
                    })),
            ),
    };

    (
        if matches!(kind, ConfirmKind::DiscardForm) {
            t("dialog.confirm.title_discard")
        } else {
            t("dialog.confirm.title_confirm")
        },
        420.,
        body,
        footer,
    )
}

fn confirm_message(app: &CsmanApp, kind: ConfirmKind) -> String {
    let project = current_project(app);
    match kind {
        ConfirmKind::RemoveProject => {
            let name = project
                .map(|p| p.name.as_str())
                .unwrap_or_else(|| t("dialog.confirm.this_project"));
            tf("dialog.confirm.remove_project", &[("name", name)])
        }
        ConfirmKind::RemoveConnection(index) => {
            let name = app
                .connections
                .get(index)
                .map(|c| c.name.as_str())
                .unwrap_or("");
            tf("dialog.confirm.remove_connection", &[("name", name)])
        }
        ConfirmKind::DeleteConnection(index) => {
            let name = app
                .connections
                .get(index)
                .map(|c| c.name.as_str())
                .unwrap_or("");
            tf("dialog.confirm.delete_connection", &[("name", name)])
        }
        ConfirmKind::RemoveEditor(index) => {
            let name = app
                .editors
                .get(index)
                .map(|e| e.name.as_str())
                .unwrap_or("");
            tf("dialog.confirm.remove_editor", &[("name", name)])
        }
        ConfirmKind::RemoveSite(index) => {
            let name = project
                .and_then(|p| p.sites.get(index))
                .map(|s| s.name.as_str())
                .unwrap_or("");
            tf("dialog.confirm.remove_site", &[("name", name)])
        }
        ConfirmKind::RemoveTunnel(index) => {
            let name = project
                .and_then(|p| p.tunnels.get(index))
                .map(|t| t.name.as_str())
                .unwrap_or("");
            tf("dialog.confirm.remove_tunnel", &[("name", name)])
        }
        ConfirmKind::RemoveSecret(index) => {
            let name = project
                .and_then(|p| p.secrets.get(index))
                .map(|s| s.key.as_str())
                .unwrap_or("");
            tf("dialog.confirm.remove_secret", &[("name", name)])
        }
        ConfirmKind::RemoveDatabase(index) => {
            let name = project
                .and_then(|p| p.databases.get(index))
                .map(|d| d.name.as_str())
                .unwrap_or("");
            tf("dialog.confirm.remove_database", &[("name", name)])
        }
        ConfirmKind::RemoveOpen(index) => {
            let name = project
                .and_then(|p| p.opens.get(index))
                .map(|o| o.name.as_str())
                .unwrap_or("");
            tf("dialog.confirm.remove_open", &[("name", name)])
        }
        ConfirmKind::ResetRowActions => t("dialog.confirm.reset_row_actions").into(),
        ConfirmKind::RunScript { script } => {
            let name = project
                .and_then(|p| p.scripts.get(script))
                .map(|s| s.name.as_str())
                .unwrap_or("");
            tf("dialog.confirm.run_script", &[("script", name)])
        }
        ConfirmKind::RemoveNote { note } => {
            let name = project
                .and_then(|p| p.notes.get(note))
                .map(|n| n.title.as_str())
                .unwrap_or("");
            tf("dialog.confirm.remove_note", &[("name", name)])
        }
        ConfirmKind::RemoveGroup => {
            let target = app.remove_group_target.as_deref().unwrap_or("");
            let count = app
                .projects
                .iter()
                .filter(|project| project.group.trim() == target)
                .count()
                .to_string();
            tf(
                "dialog.confirm.remove_group",
                &[("group", target), ("count", &count)],
            )
        }
        ConfirmKind::AiRunCommand => {
            let command = app.ai_confirm_command.as_deref().unwrap_or("");
            tf("dialog.confirm.ai_run", &[("command", command)])
        }
        ConfirmKind::AiDeleteSession(id) => {
            let name = app
                .ai_sessions
                .sessions
                .iter()
                .find(|session| session.id == id)
                .map(|session| session.title.clone())
                .filter(|title| !title.trim().is_empty())
                .unwrap_or_else(|| t("ai.panel.new_session").to_string());
            tf("dialog.confirm.ai_delete_session", &[("name", &name)])
        }
        ConfirmKind::AiDeleteProfile(index) => {
            let name = app
                .config
                .effective_ai_profiles()
                .get(index)
                .map(CsmanApp::ai_profile_name)
                .unwrap_or_else(|| t("settings.ai.profile_unnamed").to_string());
            tf("dialog.confirm.ai_delete_profile", &[("name", &name)])
        }
        ConfirmKind::DiscardForm => t("dialog.confirm.discard_form").into(),
    }
}
