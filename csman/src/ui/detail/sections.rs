use super::*;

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
        "连接",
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
        "数据库",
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
        "隧道",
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
        "链接",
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
        "密钥",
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
                    this.set_default_open(index, &name);
                }
                cx.notify();
            }))
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                set_hint(this, *hovered, "勾选一项作为项目默认打开方式");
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
        "打开方式",
        project.opens.len(),
        Some("add-open"),
        cx,
        Some(Overlay::Open(None)),
    )
    .child(body)
}
