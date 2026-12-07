use super::*;

use gpui::{Context, Div};

pub(super) fn connection_form(
    app: &CsmanApp,
    index: Option<usize>,
    cx: &mut Context<CsmanApp>,
) -> (&'static str, f32, Div, Div) {
    let connection = index.and_then(|i| app.connections.get(i));
    let name = connection.map(|c| c.name.as_str()).unwrap_or("");
    let user = connection.map(|c| c.user.as_str()).unwrap_or("");
    let host = connection.map(|c| c.host.as_str()).unwrap_or("");
    let port = connection
        .and_then(|c| c.port.as_deref())
        .unwrap_or("");
    let has_password = connection.map(|c| c.has_password).unwrap_or(false);

    let mut body = div()
        .child(input_field(app, "name", "连接名"))
        .child(two_col(
            input_field(app, "user", "用户名"),
            input_field(app, "port", "端口（可选）"),
        ))
        .child(input_field(app, "host", "地址"))
        .child(input_field(app, "url", "网址（可选）"))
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
        .child(save_button(Overlay::Connection(index), cx));

    (
        if index.is_some() { "修改连接" } else { "添加连接" },
        460.,
        body,
        footer,
    )
}

pub(super) fn connection_picker(
    app: &mut CsmanApp,
    cx: &mut Context<CsmanApp>,
) -> (&'static str, f32, Div, Div) {
    if app.picker_search.is_none() {
        app.picker_search = Some(cx.new(|cx| {
            TextInput::new("搜索连接名 / 地址 / 用户", "", cx)
        }));
    }
    let search = app.picker_search.clone().expect("picker search");
    let query = search.read(cx).content().trim().to_lowercase();
    let mut body = div().child(search);
    let mut list = div().mt(px(6.)).flex().flex_col();
    if app.connections.is_empty() {
        list = list.child(
            div()
                .py(px(14.))
                .text_size(px(12.))
                .text_color(widgets::text_color(MUTED))
                .child("还没有全局连接"),
        );
    }
    for (index, connection) in app.connections.iter().enumerate() {
        let name = connection.name.clone();
        let address = connection.address();
        if !query.is_empty()
            && !name.to_lowercase().contains(&query)
            && !address.to_lowercase().contains(&query)
            && !connection.user.to_lowercase().contains(&query)
        {
            continue;
        }
        list = list.child(
            div()
                .id(("pick-connection", index))
                .h(px(36.))
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(8.))
                .rounded(px(7.))
                .cursor_pointer()
                .hover(|style| style.bg(color(CARD_HOVER)))
                .child(widgets::icon("terminal", 13., 0.55))
                .child(
                    div()
                        .w(px(150.))
                        .truncate()
                        .text_size(px(12.))
                        .text_color(widgets::text_color(TEXT))
                        .child(name.clone()),
                )
                .child(
                    div()
                        .flex_1()
                        .truncate()
                        .text_size(px(11.))
                        .text_color(widgets::text_color(MUTED))
                        .child(address),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.attach_connection(&name);
                    cx.notify();
                })),
        );
    }
    body = body.child(list);

    let footer = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(
            div()
                .id("picker-new")
                .h(px(32.))
                .px(px(14.))
                .flex()
                .items_center()
                .rounded(px(8.))
                .border_1()
                .border_color(color(BORDER))
                .cursor_pointer()
                .text_size(px(12.))
                .text_color(widgets::text_color(TEXT))
                .child("新建连接")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.open_overlay(Overlay::ProjectConnection);
                    cx.notify();
                })),
        )
        .child(cancel_button(cx));

    ("选择连接", 500., body, footer)
}
