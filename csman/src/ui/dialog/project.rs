use super::*;

use gpui::{Context, Div};

pub(super) fn project_form(
    app: &CsmanApp,
    index: Option<usize>,
    cx: &mut Context<CsmanApp>,
) -> (&'static str, f32, Div, Div) {
    let color_input = app
        .form
        .as_ref()
        .and_then(|form| form.field("color"))
        .cloned();
    let icon_input = app
        .form
        .as_ref()
        .and_then(|form| form.field("icon"))
        .cloned();

    let body = div()
        .child(input_field(app, "name", "项目名"))
        .child(browse_field(app, "path", "项目目录", "浏览目录", true, cx))
        .child(input_field(app, "group", "分组"))
        .child(input_field(app, "description", "备注（可选）"))
        .child(input_field(app, "color", "头像颜色（如 4f8cff）"))
        .child(input_field(app, "icon", "图标名（可选）"))
        .child(widgets::field_label("头像颜色"))
        .child(
            div()
                .mb(px(10.))
                .flex()
                .items_center()
                .gap(px(6.))
                .children(crate::theme::AVATAR_COLORS.iter().map(|value| {
                    let target = color_input.clone();
                    let hex = format!("{value:06x}");
                    div()
                        .id(("avatar-color", *value))
                        .w(px(22.))
                        .h(px(22.))
                        .rounded(px(99.))
                        .bg(color(*value))
                        .border_2()
                        .border_color(alpha(0xffff_ffu32, 0.18))
                        .cursor_pointer()
                        .on_click(cx.listener(move |_, _, _, cx| {
                            if let Some(input) = target.as_ref() {
                                input.update(cx, |input, cx| input.set_content(&hex, cx));
                            }
                            cx.notify();
                        }))
                })),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                // 预览实时跟随输入框值（改名 / 换色 / 换图标立即看到效果）
                .child(widgets::avatar(
                    &form_value(app, "name", cx).trim().to_string(),
                    form_value(app, "icon", cx).trim(),
                    form_value(app, "color", cx).trim().trim_start_matches('#'),
                    34.,
                ))
                .child(
                    div()
                        .flex_1()
                        .text_size(px(12.))
                        .text_color(widgets::text_color(MUTED))
                        .child(if form_value(app, "icon", cx).trim().is_empty() {
                            "自动（项目首字母）".to_string()
                        } else {
                            form_value(app, "icon", cx).trim().to_string()
                        }),
                )
        )
        .child(widgets::field_label("图标"))
        .child(
            div()
                .mb(px(10.))
                .flex()
                .flex_wrap()
                .gap(px(4.))
                .children(std::iter::once("").chain(ICONS).map(|choice| {
                    let target = icon_input.clone();
                    let value = choice.to_string();
                    // 选中高亮实时跟随输入框值（点击立即看到选中项）
                    let selected = form_value(app, "icon", cx).trim() == value;
                    div()
                        .id(("project-icon", widgets::hash_id("project-icon", choice)))
                        .w(px(28.))
                        .h(px(28.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(7.))
                        .cursor_pointer()
                        .bg(color(if selected { CARD_HOVER } else { CARD }))
                        .border_1()
                        .border_color(color(if selected { ACCENT } else { BORDER }))
                        .hover(|style| style.bg(color(CARD_HOVER)))
                        .child(if choice.is_empty() {
                            div()
                                .text_size(px(10.))
                                .text_color(widgets::text_color(MUTED))
                                .child("自动")
                                .into_any_element()
                        } else {
                            widgets::icon(choice, 14., 0.65).into_any_element()
                        })
                        .on_click(cx.listener(move |_, _, _, cx| {
                            if let Some(input) = target.as_ref() {
                                input.update(cx, |input, cx| input.set_content(&value, cx));
                            }
                            cx.notify();
                        }))
                })),
        );

    let footer = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(cancel_button(cx))
        .child(save_button(Overlay::Project(index), cx));

    (
        if index.is_some() { "修改项目" } else { "添加项目" },
        500.,
        body,
        footer,
    )
}

const ICONS: [&str; 44] = [
    // 目录 / 代码
    "folder",
    "folder-code",
    "folder-git-2",
    "code",
    "square-code",
    "file-code",
    "git-branch",
    // 服务 / 数据
    "server",
    "database",
    "hard-drive",
    "cloud",
    "network",
    "router",
    "cable",
    // 构建 / 工具
    "terminal",
    "box",
    "package",
    "layers",
    "cpu",
    "hammer",
    "wrench",
    "bug",
    // 科研 / 安全
    "flask-conical",
    "test-tube",
    "brain",
    "key",
    "shield-check",
    // 界面 / 产品
    "globe",
    "monitor",
    "smartphone",
    "rocket",
    "zap",
    // 文档 / 学习 / 生活
    "briefcase",
    "book-open",
    "graduation-cap",
    "gamepad-2",
    "music",
    "camera",
    "heart",
    "star",
    "leaf",
    "coffee",
    "bot",
    "palette",
];
