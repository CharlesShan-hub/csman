//! 通用确认弹窗：危险操作前的一次拦截。

use super::*;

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
    // 放弃修改是丢输入，都不显示
    if !matches!(
        kind,
        ConfirmKind::RunScript { .. } | ConfirmKind::DiscardForm
    ) {
        body = body.child(
            div()
                .mt(px(8.))
                .text_size(px(11.))
                .text_color(widgets::text_color(MUTED))
                .child("这个操作只影响 csman 里的记录，不会删除项目文件。"),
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
                    .text_color(widgets::text_color(0xffff_ffu32))
                    .child("放弃")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let back = this.dismiss_back.take();
                        match back {
                            Some(back) => this.open_overlay(back),
                            None => this.close_overlay(),
                        }
                        this.status = "已放弃修改".into();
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
                    .text_color(widgets::text_color(0xffff_ffu32))
                    .child("确认")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.apply_confirm(kind);
                        this.close_overlay();
                        cx.notify();
                    })),
            ),
    };

    (
        if matches!(kind, ConfirmKind::DiscardForm) {
            "放弃修改"
        } else {
            "确认操作"
        },
        420.,
        body,
        footer,
    )
}

fn confirm_message(app: &CsmanApp, kind: ConfirmKind) -> String {
    let project = current_project(app);
    match kind {
        ConfirmKind::RemoveProject => format!(
            "确定把「{}」移出 csman 吗？",
            project.map(|p| p.name.as_str()).unwrap_or("这个项目")
        ),
        ConfirmKind::RemoveConnection(index) => format!(
            "确定移出连接「{}」吗？",
            app.connections
                .get(index)
                .map(|c| c.name.as_str())
                .unwrap_or("")
        ),
        ConfirmKind::DeleteConnection(index) => format!(
            "确定删除全局连接「{}」吗？所有项目都会失去这条连接。",
            app.connections
                .get(index)
                .map(|c| c.name.as_str())
                .unwrap_or("")
        ),
        ConfirmKind::RemoveEditor(index) => format!(
            "确定移出编辑器「{}」吗？",
            app.editors.get(index).map(|e| e.name.as_str()).unwrap_or("")
        ),
        ConfirmKind::RemoveSite(index) => format!(
            "确定移出链接「{}」吗？",
            project
                .and_then(|p| p.sites.get(index))
                .map(|s| s.name.as_str())
                .unwrap_or("")
        ),
        ConfirmKind::RemoveTunnel(index) => format!(
            "确定移出隧道「{}」吗？",
            project
                .and_then(|p| p.tunnels.get(index))
                .map(|t| t.name.as_str())
                .unwrap_or("")
        ),
        ConfirmKind::RemoveSecret(index) => format!(
            "确定移出密钥「{}」吗？",
            project
                .and_then(|p| p.secrets.get(index))
                .map(|s| s.key.as_str())
                .unwrap_or("")
        ),
        ConfirmKind::RemoveDatabase(index) => format!(
            "确定移出数据库「{}」吗？",
            project
                .and_then(|p| p.databases.get(index))
                .map(|d| d.name.as_str())
                .unwrap_or("")
        ),
        ConfirmKind::RemoveOpen(index) => format!(
            "确定移出打开方式「{}」吗？",
            project
                .and_then(|p| p.opens.get(index))
                .map(|o| o.name.as_str())
                .unwrap_or("")
        ),
        ConfirmKind::ResetRowActions => "恢复默认的行内操作与顺序？".into(),
        ConfirmKind::RunScript { script } => format!(
            "确定要运行脚本「{}」吗？脚本运行前需要确认，右键脚本可取消确认。",
            project
                .and_then(|p| p.scripts.get(script))
                .map(|s| s.name.as_str())
                .unwrap_or("")
        ),
        ConfirmKind::RemoveNote { note } => format!(
            "确定移出备忘录「{}」吗？",
            project
                .and_then(|p| p.notes.get(note))
                .map(|n| n.title.as_str())
                .unwrap_or("")
        ),
        ConfirmKind::RemoveGroup => {
            let target = app.remove_group_target.as_deref().unwrap_or("");
            let count = app
                .projects
                .iter()
                .filter(|project| project.group.trim() == target)
                .count();
            format!("确定删除分组「{target}」吗？组内 {count} 个项目将移入未分组。")
        }
        ConfirmKind::DiscardForm => "输入还没有保存，确定放弃吗？".into(),
    }
}
