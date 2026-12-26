use super::*;

use crate::infra::i18n::tf;

#[allow(clippy::too_many_arguments)]
pub(super) fn resource_row(
    app: &CsmanApp,
    _project_index: usize,
    kind: &'static str,
    row_index: usize,
    icon_name: &'static str,
    title: &str,
    info: &str,
    has_password: bool,
    leading: Option<gpui::AnyElement>,
    cx: &mut Context<CsmanApp>,
) -> Div {
    let inline = row_actions::inline_ids(&app.config, kind);
    let menu = row_actions::menu_actions(&app.config, kind);
    let mut row = div()
        .h(px(32.))
        .px(px(6.))
        .flex()
        .items_center()
        .gap(px(8.))
        .rounded(px(7.))
        .hover(|style| style.bg(color(CARD_HOVER)))
        .child(widgets::icon(icon_name, 14., 0.55))
        .child(
            div()
                .w(px(150.))
                .flex_shrink_0()
                .truncate()
                .text_size(px(12.))
                .text_color(widgets::text_color(TEXT))
                .child(title.to_string()),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .truncate()
                .text_size(px(11.))
                .text_color(widgets::text_color(MUTED))
                .child(info.to_string()),
        );

    if let Some(leading) = leading {
        row = row.child(leading);
    }

    for action in inline {
        if !action_available(action, has_password) {
            continue;
        }
        if let Some(meta) = row_actions::find(kind, action) {
            let hint = meta.hint;
            row = row.child(
                div()
                    .id((
                        "row-act",
                        widgets::hash_id("row-act", &(kind, row_index, meta.id)),
                    ))
                    .cursor_pointer()
                    .child(widgets::small_button(meta.icon, meta.danger))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        handle_row_action(this, kind, row_index, meta.id, cx);
                    }))
                    .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                        set_hint(this, *hovered, hint);
                        cx.notify();
                    })),
            );
        }
    }

    if !menu.is_empty() {
        let actions = menu
            .iter()
            .map(|action| action.label)
            .collect::<Vec<_>>()
            .join(" / ");
        let more_hint = tf("detail.row.more", &[("actions", &actions)]);
        row = row.child(
            div()
                .id((
                    "row-more",
                    widgets::hash_id("row-more", &(kind, row_index, "more")),
                ))
                .flex()
                .items_center()
                .cursor_pointer()
                .child(widgets::small_button("ellipsis", false))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                        this.open_menu(
                            MenuKind::Row(kind),
                            row_index,
                            event.position.x,
                            event.position.y,
                        );
                        cx.notify();
                    }),
                )
                .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                    set_hint(this, *hovered, &more_hint);
                    cx.notify();
                })),
        );
    }

    row
}

fn action_available(action: &'static str, has_password: bool) -> bool {
    !matches!(action, "copy_password") || has_password
}

fn handle_row_action(
    app: &mut CsmanApp,
    kind: &'static str,
    row_index: usize,
    action_id: &'static str,
    cx: &mut Context<CsmanApp>,
) {
    actions::row_action(app, kind, row_index, action_id, cx);
}
