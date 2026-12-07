use super::*;

use gpui::{Context, Div};

pub(super) fn site_form(
    app: &CsmanApp,
    index: Option<usize>,
    cx: &mut Context<CsmanApp>,
) -> (&'static str, f32, Div, Div) {
    let site = current_project(app).and_then(|p| index.and_then(|i| p.sites.get(i)));
    let name = site.map(|s| s.name.as_str()).unwrap_or("");
    let url = site.map(|s| s.url.as_str()).unwrap_or("");
    let description = site.map(|s| s.description.as_str()).unwrap_or("");

    let body = div()
        .child(input_field(app, "name", "链接名"))
        .child(input_field(app, "url", "网址"))
        .child(input_field(app, "description", "备注（可选）"));

    let footer = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(cancel_button(cx))
        .child(save_button(Overlay::Site(index), cx));

    (
        if index.is_some() { "修改链接" } else { "添加链接" },
        460.,
        body,
        footer,
    )
}

pub(super) fn tunnel_form(
    app: &CsmanApp,
    index: Option<usize>,
    cx: &mut Context<CsmanApp>,
) -> (&'static str, f32, Div, Div) {
    let tunnel = current_project(app).and_then(|p| index.and_then(|i| p.tunnels.get(i)));
    let name = tunnel.map(|t| t.name.as_str()).unwrap_or("");
    let config = tunnel.map(|t| t.config.as_str()).unwrap_or("");

    let body = div()
        .child(input_field(app, "name", "隧道名"))
        .child(browse_field(app, "config", "frpc 配置文件", "浏览", false, cx))
        .child(
            div()
                .text_size(px(10.))
                .text_color(widgets::text_color(MUTED))
                .child("启动时会用 frpc -c 指定这个文件"),
        );

    let footer = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(cancel_button(cx))
        .child(save_button(Overlay::Tunnel(index), cx));

    (
        if index.is_some() { "修改隧道" } else { "添加隧道" },
        460.,
        body,
        footer,
    )
}

pub(super) fn secret_form(
    app: &CsmanApp,
    index: Option<usize>,
    cx: &mut Context<CsmanApp>,
) -> (&'static str, f32, Div, Div) {
    let secret = current_project(app).and_then(|p| index.and_then(|i| p.secrets.get(i)));
    let key = secret.map(|s| s.key.as_str()).unwrap_or("");
    let description = secret.map(|s| s.description.as_str()).unwrap_or("");
    let has_value = secret.map(|s| s.has_value).unwrap_or(false);

    let mut body = div()
        .child(input_field(app, "key", "键名"))
        .child(input_field(app, "description", "备注（可选）"))
        .child(input_field(app, "password", "密码（留空保持不变）"))
        .child(
            div()
                .text_size(px(10.))
                .text_color(widgets::text_color(MUTED))
                .child(if has_value {
                    "已保存密码；留空则保持不变，输入新密码会覆盖"
                } else {
                    "密码保存在系统凭据管理器，不会写进 YAML"
                }),
        )
        .child(
            div()
                .text_size(px(10.))
                .text_color(widgets::text_color(MUTED))
                .child("密钥按「项目名/键名」存进系统凭据管理器"),
        );
    if index.is_some() {
        body = body.child(check_field(app, "clear_password", "清除已保存的密码", cx));
    }

    let footer = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(cancel_button(cx))
        .child(save_button(Overlay::Secret(index), cx));

    (
        if index.is_some() { "修改密钥" } else { "添加密钥" },
        460.,
        body,
        footer,
    )
}

pub(super) fn database_form(
    app: &CsmanApp,
    index: Option<usize>,
    cx: &mut Context<CsmanApp>,
) -> (&'static str, f32, Div, Div) {
    let database = current_project(app).and_then(|p| index.and_then(|i| p.databases.get(i)));
    let name = database.map(|d| d.name.as_str()).unwrap_or("");
    let kind = database.map(|d| d.kind.as_str()).unwrap_or("");
    let host = database.map(|d| d.host.as_str()).unwrap_or("");
    let port = database.and_then(|d| d.port.as_deref()).unwrap_or("");
    let db_name = database.map(|d| d.database.as_str()).unwrap_or("");
    let username = database.map(|d| d.username.as_str()).unwrap_or("");
    let note = database.map(|d| d.note.as_str()).unwrap_or("");
    let has_password = database.map(|d| d.has_password).unwrap_or(false);

    let mut body = div()
        .child(two_col(
            input_field(app, "name", "备忘名"),
            input_field(app, "kind", "类型（如 postgres）"),
        ))
        .child(two_col(
            input_field(app, "host", "地址"),
            input_field(app, "port", "端口"),
        ))
        .child(two_col(
            input_field(app, "database", "库名"),
            input_field(app, "username", "用户名"),
        ))
        .child(input_field(app, "note", "备注（可选）"))
        .child(input_field(app, "password", "密码（留空保持不变）"))
        .child(
            div()
                .text_size(px(10.))
                .text_color(widgets::text_color(MUTED))
                .child(if has_password {
                    "已保存密码；留空则保持不变，输入新密码会覆盖"
                } else {
                    "密码保存在系统凭据管理器，不会写进 YAML"
                }),
        );
    if index.is_some() {
        body = body.child(check_field(app, "clear_password", "清除已保存的密码", cx));
    }

    let footer = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(cancel_button(cx))
        .child(save_button(Overlay::Database(index), cx));

    (
        if index.is_some() { "编辑数据库" } else { "添加数据库" },
        500.,
        body,
        footer,
    )
}

pub(super) fn open_form(
    app: &CsmanApp,
    index: Option<usize>,
    cx: &mut Context<CsmanApp>,
) -> (&'static str, f32, Div, Div) {
    let open = current_project(app).and_then(|p| index.and_then(|i| p.opens.get(i)));
    let name = open.map(|o| o.name.as_str()).unwrap_or("");
    let current = open.map(|o| o.editor.as_str()).unwrap_or("");
    let dir = open.map(|o| o.dir.as_str()).unwrap_or("");

    let editor_input = app
        .form
        .as_ref()
        .and_then(|form| form.field("editor"))
        .cloned();
    let mut options = div()
        .mb(px(9.))
        .child(widgets::field_label("编辑器"));
    let mut choices = vec![(String::new(), "（全局默认）".to_string())];
    choices.extend(
        app.editors
            .iter()
            .map(|editor| (editor.name.clone(), editor.name.clone())),
    );
    for (value, label) in choices {
        let selected = current == value;
        let target = editor_input.clone();
        let chosen = value.clone();
        options = options.child(
            div()
                .id((
                    "open-editor",
                    widgets::hash_id("open-editor", &value),
                ))
                .h(px(30.))
                .px(px(8.))
                .mb(px(3.))
                .flex()
                .items_center()
                .rounded(px(7.))
                .cursor_pointer()
                .bg(color(if selected { CARD_HOVER } else { CARD }))
                .border_1()
                .border_color(color(if selected { ACCENT } else { BORDER }))
                .hover(|style| style.bg(color(CARD_HOVER)))
                .text_size(px(12.))
                .text_color(widgets::text_color(TEXT))
                .child(label)
                .on_click(cx.listener(move |_, _, _, cx| {
                    if let Some(input) = target.as_ref() {
                        input.update(cx, |input, cx| input.set_content(&chosen, cx));
                    }
                })),
        );
    }

    let body = div()
        .child(input_field(app, "name", "名称"))
        .child(options)
        .child(browse_field(app, "dir", "目录（相对项目根）", "浏览目录", true, cx));

    let footer = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(cancel_button(cx))
        .child(save_button(Overlay::Open(index), cx));

    (
        if index.is_some() { "修改打开方式" } else { "添加打开方式" },
        460.,
        body,
        footer,
    )
}
