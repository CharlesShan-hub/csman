use super::*;

use crate::infra::i18n::t;

fn section_shell(
    icon_name: &'static str,
    title: &str,
    count: usize,
    add_id: Option<&'static str>,
    cx: &mut Context<CsmanApp>,
    add_overlay: Option<Overlay>,
) -> Div {
    let mut head = div()
        .px(px(16.))
        .pt(px(12.))
        .pb(px(8.))
        .flex()
        .items_center()
        .gap(px(8.))
        .child(widgets::section_title(icon_name, title, count))
        .child(div().flex_1());

    if let (Some(id), Some(overlay)) = (add_id, add_overlay) {
        head = head.child(
            div()
                .id(id)
                .w(px(26.))
                .h(px(24.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(7.))
                .cursor_pointer()
                .hover(|style| style.bg(color(CARD_HOVER)))
                .child(widgets::icon("plus", 14., 0.7))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.open_overlay(overlay);
                    cx.notify();
                })),
        );
    }

    div()
        .mb(px(10.))
        .rounded(px(12.))
        .border_1()
        .border_color(color(BORDER))
        .bg(color(CARD))
        .child(head)
}

pub(super) fn connections_section(app: &CsmanApp, index: usize, cx: &mut Context<CsmanApp>) -> Div {
    let project = &app.projects[index];
    let mut body = div().px(px(16.)).pb(px(14.));
    // 连接是全局引用：行的 index 统一传全局 app.connections 的下标，
    // 编辑 / 连接 / 复制密码等动作都按它定位，避免与项目内顺序错位。
    for connection in &project.connections {
        let Some(global_index) = app
            .connections
            .iter()
            .position(|c| c.name.eq_ignore_ascii_case(&connection.name))
        else {
            continue;
        };
        let row = resource_row(
            app,
            index,
            "connection",
            global_index,
            "terminal",
            &connection.name,
            &connection.address(),
            connection.has_password,
            None,
            cx,
        );
        body = body.child(row);
    }
    section_shell(
        "terminal",
        t("detail.section.connections"),
        project.connections.len(),
        Some("add-connection"),
        cx,
        Some(Overlay::ConnectionPicker),
    )
    .child(body)
}

pub(super) fn databases_section(app: &CsmanApp, index: usize, cx: &mut Context<CsmanApp>) -> Div {
    let project = &app.projects[index];
    let mut body = div().px(px(16.)).pb(px(14.));
    for (row_index, database) in project.databases.iter().enumerate() {
        let row = resource_row(
            app,
            index,
            "database",
            row_index,
            "database",
            &database.name,
            &database.info(),
            database.has_password,
            None,
            cx,
        );
        body = body.child(row);
    }
    section_shell(
        "database",
        t("detail.section.databases"),
        project.databases.len(),
        Some("add-database"),
        cx,
        Some(Overlay::Database(None)),
    )
    .child(body)
}

pub(super) fn tunnels_section(app: &CsmanApp, index: usize, cx: &mut Context<CsmanApp>) -> Div {
    let project = &app.projects[index];
    let mut body = div().px(px(16.)).pb(px(14.));
    for (row_index, tunnel) in project.tunnels.iter().enumerate() {
        let row = resource_row(
            app,
            index,
            "tunnel",
            row_index,
            "route",
            &tunnel.name,
            &tunnel.config,
            false,
            None,
            cx,
        );
        body = body.child(row);
    }
    section_shell(
        "route",
        t("detail.section.tunnels"),
        project.tunnels.len(),
        Some("add-tunnel"),
        cx,
        Some(Overlay::Tunnel(None)),
    )
    .child(body)
}

pub(super) fn sites_section(app: &CsmanApp, index: usize, cx: &mut Context<CsmanApp>) -> Div {
    let project = &app.projects[index];
    let mut body = div().px(px(16.)).pb(px(14.));
    for (row_index, site) in project.sites.iter().enumerate() {
        let row = resource_row(
            app,
            index,
            "site",
            row_index,
            "globe",
            &site.name,
            &site.info(),
            false,
            None,
            cx,
        );
        body = body.child(row);
    }
    section_shell(
        "globe",
        t("detail.section.sites"),
        project.sites.len(),
        Some("add-site"),
        cx,
        Some(Overlay::Site(None)),
    )
    .child(body)
}

pub(super) fn secrets_section(app: &CsmanApp, index: usize, cx: &mut Context<CsmanApp>) -> Div {
    let project = &app.projects[index];
    let mut body = div().px(px(16.)).pb(px(14.));
    for (row_index, secret) in project.secrets.iter().enumerate() {
        let row = resource_row(
            app,
            index,
            "secret",
            row_index,
            "key",
            &secret.key,
            &secret.info(),
            secret.has_value,
            None,
            cx,
        );
        body = body.child(row);
    }
    section_shell(
        "key",
        t("detail.section.secrets"),
        project.secrets.len(),
        Some("add-secret"),
        cx,
        Some(Overlay::Secret(None)),
    )
    .child(body)
}

pub(super) fn opens_section(app: &CsmanApp, index: usize, cx: &mut Context<CsmanApp>) -> Div {
    let project = &app.projects[index];
    let mut body = div().px(px(16.)).pb(px(14.));
    for (row_index, open) in project.opens.iter().enumerate() {
        let checked = open.name == project.default_open;
        let leading = div()
            .id(("open-default", index * 1000 + row_index))
            .cursor_pointer()
            .child(widgets::checkbox(checked))
            .on_click(cx.listener(move |this, _, _, cx| {
                let name = this
                    .projects
                    .get(index)
                    .and_then(|project| project.opens.get(row_index))
                    .map(|open| open.name.clone());
                if let Some(name) = name {
                    this.set_default_open(index, &name, cx);
                }
                cx.notify();
            }))
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                set_hint(this, *hovered, t("detail.sections.default_open_hint"));
                cx.notify();
            }));
        body = body.child(resource_row(
            app,
            index,
            "open",
            row_index,
            "folder-open",
            &open.name,
            &open.info(),
            false,
            Some(leading.into_any_element()),
            cx,
        ));
    }
    section_shell(
        "folder-open",
        t("detail.section.opens"),
        project.opens.len(),
        Some("add-open"),
        cx,
        Some(Overlay::Open(None)),
    )
    .child(body)
}

/// 备忘录区块：标题 + 首行摘要 + 行内编辑 / 移出；点击行进入阅读子页面。
/// 加号直接进子页面新建（Markdown 编辑要大屏，不走弹窗）。
pub(super) fn notes_section(app: &CsmanApp, index: usize, cx: &mut Context<CsmanApp>) -> Div {
    let project = &app.projects[index];
    let mut body = div().px(px(16.)).pb(px(14.));
    for (row_index, note) in project.notes.iter().enumerate() {
        let summary = note.summary();
        let note_index = row_index;
        let open_hint = t("detail.sections.note_open_hint");
        let edit_hint = t("detail.sections.note_edit_hint");
        let remove_hint = t("detail.sections.note_remove_hint");
        let row = div()
            .id(("note-row", row_index))
            .h(px(32.))
            .px(px(6.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(px(7.))
            .cursor_pointer()
            .hover(|style| style.bg(color(CARD_HOVER)))
            .child(widgets::icon("file-text", 14., 0.55))
            .child(
                div()
                    .w(px(150.))
                    .flex_shrink_0()
                    .truncate()
                    .text_size(px(12.))
                    .text_color(widgets::text_color(TEXT))
                    .child(note.title.clone()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .truncate()
                    .text_size(px(11.))
                    .text_color(widgets::text_color(MUTED))
                    .child(summary),
            )
            // 行内编辑：stop_propagation 避免冒泡触发整行的「打开」
            .child(
                div()
                    .id(("note-inline-edit", row_index))
                    .cursor_pointer()
                    .child(widgets::small_button("pencil", false))
                    .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                        set_hint(this, *hovered, edit_hint);
                        cx.notify();
                    }))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.open_note_editor(Some(note_index), cx);
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .id(("note-inline-remove", row_index))
                    .cursor_pointer()
                    .child(widgets::small_button("x", true))
                    .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                        set_hint(this, *hovered, remove_hint);
                        cx.notify();
                    }))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.overlay = Some(Overlay::Confirm(ConfirmKind::RemoveNote {
                            note: note_index,
                        }));
                        this.overlay_back = None;
                        cx.notify();
                    })),
            )
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                set_hint(this, *hovered, open_hint);
                cx.notify();
            }))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.note_page = Some(NotePage::Reading(note_index));
                cx.notify();
            }));
        body = body.child(row);
    }
    // 加号进子页面新建（不走弹窗）
    div()
        .mb(px(10.))
        .rounded(px(12.))
        .border_1()
        .border_color(color(BORDER))
        .bg(color(CARD))
        .child(
            div()
                .px(px(16.))
                .pt(px(12.))
                .pb(px(8.))
                .flex()
                .items_center()
                .gap(px(8.))
                .child(widgets::section_title(
                    "file-text",
                    t("detail.section.notes"),
                    project.notes.len(),
                ))
                .child(div().flex_1())
                .child(
                    div()
                        .id("add-note")
                        .w(px(26.))
                        .h(px(24.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(7.))
                        .cursor_pointer()
                        .hover(|style| style.bg(color(CARD_HOVER)))
                        .child(widgets::icon("plus", 14., 0.7))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.open_note_editor(None, cx);
                            cx.notify();
                        })),
                ),
        )
        .child(body)
}
