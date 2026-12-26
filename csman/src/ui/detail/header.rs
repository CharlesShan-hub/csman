use super::*;

use crate::infra::i18n::{t, tf};

pub(super) fn header(app: &CsmanApp, index: usize, cx: &mut Context<CsmanApp>) -> Div {
    let project = &app.projects[index];
    let mut title_row = div().flex().items_center().gap(px(8.)).child(
        div()
            .text_size(px(22.))
            .font_weight(FontWeight::BOLD)
            .text_color(widgets::text_color(TEXT))
            .child(project.name.clone()),
    );

    if !project.group.trim().is_empty() {
        title_row =
            title_row.child(div().child(widgets::pill(project.group.clone(), ACCENT, SELECTED)));
    }
    if !project.path_exists {
        title_row = title_row.child(div().child(widgets::pill(
            t("detail.header.path_missing"),
            DANGER,
            DANGER_SOFT,
        )));
    }
    if let Some(default_script) = app
        .projects
        .get(index)
        .and_then(|p| p.default_script.clone())
    {
        title_row = title_row.child(div().child(widgets::pill(
            tf("detail.header.default_script", &[("name", &default_script)]),
            MUTED,
            CARD_HOVER,
        )));
    }

    title_row = title_row
        .child(div().flex_1())
        .child(with_hint(
            action_button("x", DANGER, true)
                .id("project-remove")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.open_overlay(Overlay::Confirm(ConfirmKind::RemoveProject));
                    cx.notify();
                })),
            t("detail.header.hint.remove_project"),
            cx,
        ))
        .child(with_hint(
            action_button("pencil", MUTED, false)
                .id("project-edit")
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.open_overlay(Overlay::Project(Some(index)));
                    cx.notify();
                })),
            t("detail.header.hint.edit_project"),
            cx,
        ))
        .child(with_hint(
            action_button("folder-open", MUTED, false)
                .id("project-folder")
                .on_click(cx.listener(|this, _, _, cx| {
                    let result = match this.current_project() {
                        Some(project) => actions::open_folder(cx, &project.path)
                            .map(|_| tf("detail.header.opened_dir", &[("path", &project.path)])),
                        None => Err(t("detail.header.no_project").into()),
                    };
                    match result {
                        Ok(text) => this.show_toast(true, text, cx),
                        Err(err) => this.show_toast(false, err, cx),
                    }
                    cx.notify();
                })),
            t("detail.header.hint.open_folder"),
            cx,
        ))
        .child(with_hint(
            action_button("code", MUTED, false)
                .id("project-code")
                .on_click(cx.listener(|this, _, _, cx| {
                    let result = match this.current_project() {
                        Some(project) => {
                            let editor = this.config.editor_name();
                            actions::open_editor(
                                std::path::Path::new(&project.path),
                                &editor,
                                &this.editors,
                            )
                            .map(|_| {
                                tf(
                                    "detail.header.opened_in_editor",
                                    &[("editor", &editor), ("name", &project.name)],
                                )
                            })
                        }
                        None => Err(t("detail.header.no_project").into()),
                    };
                    match result {
                        Ok(text) => this.show_toast(true, text, cx),
                        Err(err) => this.show_toast(false, err, cx),
                    }
                    cx.notify();
                })),
            t("detail.header.hint.open_editor"),
            cx,
        ))
        .child(with_hint(
            action_button("plus", ACCENT, false)
                .id("project-add-menu")
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                        this.open_menu(
                            MenuKind::AddMenu,
                            index,
                            event.position.x,
                            event.position.y,
                        );
                        cx.notify();
                    }),
                ),
            t("detail.header.hint.add"),
            cx,
        ));

    let mut meta = div().mt(px(8.)).flex().items_center().gap(px(12.));
    if !project.description.trim().is_empty() {
        meta = meta.child(
            div()
                .flex_1()
                .min_w(px(0.))
                .truncate()
                .text_size(px(12.))
                .text_color(widgets::text_color(MUTED))
                .child(project.description.clone()),
        );
    } else {
        meta = meta.child(div().flex_1());
    }
    meta = meta.child(
        div()
            .flex()
            .items_center()
            .gap(px(5.))
            .child(widgets::icon("folder", 12., 0.4))
            .child(
                div()
                    .max_w(px(430.))
                    .truncate()
                    .text_size(px(11.))
                    .text_color(widgets::text_color(MUTED))
                    .child(project.path.clone()),
            ),
    );

    div()
        .mb(px(10.))
        .px(px(18.))
        .py(px(14.))
        .rounded(px(12.))
        .border_1()
        .border_color(color(BORDER))
        .bg(color(CARD))
        .child(title_row)
        .child(meta)
}

fn with_hint<E: gpui::StatefulInteractiveElement>(
    element: E,
    hint: &'static str,
    cx: &mut Context<CsmanApp>,
) -> E {
    element.on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
        if *hovered {
            this.hint = hint.to_string();
        } else if this.hint == hint {
            this.hint.clear();
        }
        cx.notify();
    }))
}

fn action_button(icon_name: &'static str, fg: impl Into<u32>, danger: bool) -> Div {
    let hover = if danger {
        DANGER_SOFT.get()
    } else {
        CARD_HOVER.get()
    };
    div()
        .w(px(30.))
        .h(px(30.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.))
        .border_1()
        .border_color(color(BORDER))
        .cursor_pointer()
        .hover(move |style| style.bg(color(hover)))
        .child(widgets::icon(
            icon_name,
            15.,
            if danger { 0.95 } else { 0.7 },
        ))
        .when(danger, |el| el.text_color(widgets::text_color(fg)))
}
