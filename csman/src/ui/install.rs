//! 安装引导页：裸 exe（旁边没有 install.json）首次启动时的向导。
//!
//! 两个出口：
//! - 「安装到本机」：复制自身到选定目录 + 写安装标记（含可选的自定义数据目录）
//!   + 可选加入 PATH + 可选迁移旧数据，然后启动安装版退出；
//! - 「直接开始用」：就地安装，写一个最小标记（下次不再引导），用默认数据目录直接进入主界面。

use gpui::{Context, Div, FontWeight, ParentElement, Styled, div, prelude::*, px};

use crate::app::CsmanApp;
use crate::infra::i18n::t;
use crate::theme::{APP_VERSION, BORDER, CARD, DANGER, MUTED, SIDEBAR, TEXT, color};
use crate::ui::{input::TextInput, widgets};

pub fn render(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> Div {
    app.ensure_install_inputs(cx);
    let default_data_dir = crate::infra::install::current_data_dir();
    let legacy_has_data = default_data_dir.join("projects.yaml").is_file();
    let customizing = !app.install_use_default_data;
    let show_copy_row = customizing && legacy_has_data;

    let mut page = div()
        .relative()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .pt(px(34.))
        .bg(color(crate::theme::BG))
        .font_family("Microsoft YaHei UI")
        .text_color(widgets::text_color(TEXT))
        .overflow_hidden();

    page = page
        .child(widgets::banner(
            &app.config.logo(),
            &app.config.theme_name(),
            420.,
            110.,
            &format!("v{APP_VERSION}"),
        ))
        .child(
            div()
                .mt(px(14.))
                .text_size(px(17.))
                .font_weight(FontWeight::BOLD)
                .text_color(widgets::text_color(TEXT))
                .child(t("ui_install.title")),
        )
        .child(
            div()
                .mt(px(4.))
                .text_size(px(12.))
                .text_color(widgets::text_color(MUTED))
                .child(t("ui_install.subtitle")),
        );

    // ---- 表单卡片 ----
    let mut card = div()
        .mt(px(16.))
        .w(px(480.))
        .flex()
        .flex_col()
        .gap(px(8.))
        .rounded(px(12.))
        .border_1()
        .border_color(color(BORDER))
        .bg(color(SIDEBAR))
        .p(px(16.));

    // 安装位置
    card = card
        .child(widgets::field_label(t("ui_install.install_dir")))
        .child(dir_row(
            "install-browse-dir",
            app.install_dir_input.clone(),
            cx.listener(|app, _, _, cx| app.pick_install_dir(cx)),
        ));

    // 数据位置
    card = card.child(widgets::field_label(t("ui_install.data_dir")));
    card = card.child(choice_row(
        "install-data-default",
        t("ui_install.data_default"),
        &default_data_dir.display().to_string(),
        app.install_use_default_data,
        cx.listener(|app, _, _, cx| app.toggle_install_data_choice(true, cx)),
    ));
    card = card.child(choice_row(
        "install-data-custom",
        t("ui_install.data_custom"),
        t("ui_install.data_custom_hint"),
        !app.install_use_default_data,
        cx.listener(|app, _, _, cx| app.toggle_install_data_choice(false, cx)),
    ));
    if customizing {
        card = card.child(dir_row(
            "install-browse-data",
            app.install_data_dir_input.clone(),
            cx.listener(|app, _, _, cx| app.pick_data_dir(cx)),
        ));
        if show_copy_row {
            card = card.child(check_row(
                "install-copy-data",
                t("ui_install.copy_existing"),
                app.install_copy_data,
                cx.listener(|app, _, _, cx| {
                    app.toggle_install_copy_data(!app.install_copy_data, cx)
                }),
            ));
        }
    }

    // 加入 PATH
    card = card.child(check_row(
        "install-add-path",
        t("ui_install.add_path"),
        app.install_add_path,
        cx.listener(|app, _, _, cx| app.toggle_install_add_path(!app.install_add_path, cx)),
    ));

    page = page.child(card);

    // ---- 按钮区 ----
    let mut actions = div().mt(px(16.)).flex().items_center().gap(px(10.));
    if let Some(busy) = app.install_busy.clone() {
        actions = actions.child(
            div()
                .text_size(px(12.))
                .text_color(widgets::text_color(MUTED))
                .child(busy),
        );
    } else {
        actions = actions
            .child(
                widgets::pill_button("install-run", t("ui_install.install_button"), true)
                    .on_click(cx.listener(|app, _, _, cx| app.run_install(cx))),
            )
            .child(
                widgets::pill_button("install-skip", t("ui_install.start_here"), false)
                    .on_click(cx.listener(|app, _, _, cx| app.start_here(cx))),
            );
    }
    page = page.child(actions);

    if let Some(err) = app.install_error.clone() {
        page = page.child(
            div()
                .mt(px(10.))
                .w(px(480.))
                .text_size(px(12.))
                .text_color(widgets::text_color(DANGER))
                .child(err),
        );
    }

    page = page.child(
        div()
            .mt(px(14.))
            .text_size(px(11.))
            .text_color(widgets::text_color(MUTED))
            .child(t("ui_install.start_here_note")),
    );

    page
}

/// 路径输入行：输入框 + 浏览按钮。on_browse 已经是 cx.listener 的产物。
fn dir_row(
    browse_id: &'static str,
    input: Option<gpui::Entity<TextInput>>,
    on_browse: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .children(input.map(|input| div().flex_1().min_w(px(0.)).child(input)))
        .child(
            div()
                .id(browse_id)
                .h(px(30.))
                .px(px(10.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .rounded(px(7.))
                .border_1()
                .border_color(color(BORDER))
                .cursor_pointer()
                .text_size(px(12.))
                .text_color(widgets::text_color(MUTED))
                .hover(|style| style.bg(color(CARD)))
                .child(t("ui_install.browse"))
                .on_click(on_browse),
        )
}

/// 单选行：checkbox 当 radio 用，主文案 + 弱化说明。
fn choice_row(
    id: &'static str,
    title: &str,
    hint: &str,
    selected: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(7.))
        .cursor_pointer()
        .child(widgets::checkbox(selected))
        .child(
            div()
                .text_size(px(12.5))
                .text_color(widgets::text_color(TEXT))
                .child(title.to_string()),
        )
        .child(
            div()
                .text_size(px(11.))
                .text_color(widgets::text_color(MUTED))
                .child(hint.to_string()),
        )
        .on_click(on_click)
}

fn check_row(
    id: &'static str,
    label: &str,
    checked: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(7.))
        .cursor_pointer()
        .child(widgets::checkbox(checked))
        .child(
            div()
                .text_size(px(12.5))
                .text_color(widgets::text_color(TEXT))
                .child(label.to_string()),
        )
        .on_click(on_click)
}
