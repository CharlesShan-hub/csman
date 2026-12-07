//! 设置 · 介绍页：品牌横幅、简介与仓库入口。

use gpui::{Context, Div, ParentElement, Styled, div, prelude::*, px};

use crate::app::CsmanApp;
use crate::theme::{BORDER, CARD_HOVER, GITHUB_URL, LUCIDE_URL, MUTED, TEXT, color};
use crate::ui::widgets;

pub fn render(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> Div {
    let mut page = div()
        .flex()
        .flex_col()
        .items_center()
        .pt(px(10.))
        .child(widgets::banner(
            &app.config.logo(),
            &app.config.theme_name(),
            560.,
            148.,
            &format!("v{}", crate::theme::APP_VERSION),
        ))
        .child(
            div()
                .mt(px(18.))
                .text_size(px(12.))
                .text_color(widgets::text_color(TEXT))
                .child("把启动脚本、SSH、密码、数据库备忘和常用链接收在一处。"),
        )
        .child(
            div()
                .mt(px(3.))
                .text_size(px(12.))
                .text_color(widgets::text_color(TEXT))
                .child("连接全局注册、项目按名字引用，命令行与图形界面共用一套数据。"),
        )
        .child(
            div()
                .mt(px(7.))
                .text_size(px(11.))
                .text_color(widgets::text_color(MUTED))
                .child("密码保存在系统凭据管理器，备份文件 AES-256 加密。"),
        )
        .child(
            div()
                .id("about-github")
                .mt(px(18.))
                .h(px(34.))
                .px(px(16.))
                .flex()
                .items_center()
                .gap(px(7.))
                .rounded(px(8.))
                .border_1()
                .border_color(color(BORDER))
                .cursor_pointer()
                .hover(|style| style.bg(color(CARD_HOVER)))
                .text_size(px(12.))
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(widgets::text_color(TEXT))
                .child("GitHub 仓库")
                .child(widgets::icon("arrow-up-right", 12., 0.55))
                .on_click(cx.listener(|_, _, _, cx| {
                    cx.open_url(GITHUB_URL);
                })),
        )
        .child(
            div()
                .id("about-icons")
                .mt(px(10.))
                .flex()
                .items_center()
                .gap(px(4.))
                .cursor_pointer()
                .text_size(px(11.))
                .text_color(widgets::text_color(MUTED))
                .child("图标素材来自 iconfont「猫猫合集」")
                .child(widgets::icon("arrow-up-right", 11., 0.45))
                .on_click(cx.listener(|_, _, _, cx| {
                    cx.open_url(crate::theme::ICON_URL);
                })),
        )
        .child(
            div()
                .id("about-lucide")
                .mt(px(3.))
                .flex()
                .items_center()
                .gap(px(4.))
                .cursor_pointer()
                .text_size(px(11.))
                .text_color(widgets::text_color(MUTED))
                .child("界面图标来自 Lucide（ISC）")
                .child(widgets::icon("arrow-up-right", 11., 0.45))
                .on_click(cx.listener(|_, _, _, cx| {
                    cx.open_url(LUCIDE_URL);
                })),
        );
    page = page.child(div().h(px(6.)));
    page
}
