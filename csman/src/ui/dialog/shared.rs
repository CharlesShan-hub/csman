use super::*;

use crate::infra::i18n::t;
use gpui::{Context, Div, PathPromptOptions};

pub(super) fn save_button(overlay: Overlay, cx: &mut Context<CsmanApp>) -> impl IntoElement {
    div()
        .id("dialog-save")
        .h(px(32.))
        .px(px(18.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.))
        .bg(color(ACCENT))
        .cursor_pointer()
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(widgets::text_color(ON_ACCENT))
        .child(t("common.save"))
        .on_click(cx.listener(move |this, _, _, cx| {
            match save_form(this, overlay, cx) {
                Ok(message) => {
                    // 保存成功走右上角横幅；失败是表单校验，留在状态栏
                    this.show_toast(true, message, cx);
                    // 有上一层弹窗（如参数面板）时保存完回去继续，否则整体关闭
                    this.dismiss_overlay(cx);
                }
                Err(err) => this.status = err,
            }
            cx.notify();
        }))
}

pub(super) fn cancel_button(cx: &mut Context<CsmanApp>) -> impl IntoElement {
    div()
        .id("dialog-cancel")
        .h(px(32.))
        .px(px(16.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.))
        .border_1()
        .border_color(color(BORDER))
        .cursor_pointer()
        .hover(|style| style.bg(color(CARD_HOVER)))
        .text_size(px(12.))
        .text_color(widgets::text_color(TEXT))
        .child(t("common.cancel"))
        .on_click(cx.listener(|this, _, _, cx| {
            this.dismiss_overlay(cx);
            cx.notify();
        }))
}

pub(super) fn input_field(app: &CsmanApp, key: &str, label: &str) -> Div {
    let input = app
        .form
        .as_ref()
        .and_then(|form| form.field(key))
        .cloned()
        .map(IntoElement::into_any_element)
        .unwrap_or_else(|| div().into_any_element());
    div()
        .mb(px(9.))
        .child(widgets::field_label(label))
        .child(input)
}

pub(super) fn field_value_only(label: &str, value: &str) -> Div {
    div()
        .mb(px(9.))
        .child(widgets::field_label(label))
        .child(widgets::field_value(if value.is_empty() {
            "—"
        } else {
            value
        }))
}

pub(super) fn two_col(left: Div, right: Div) -> Div {
    div()
        .flex()
        .gap(px(8.))
        .child(div().flex_1().min_w(px(0.)).child(left))
        .child(div().flex_1().min_w(px(0.)).child(right))
}

pub(super) fn browse_field(
    app: &CsmanApp,
    key: &'static str,
    label: &str,
    button: &str,
    directories: bool,
    cx: &mut Context<CsmanApp>,
) -> Div {
    let input = app.form.as_ref().and_then(|form| form.field(key)).cloned();
    let mut row = div().flex().gap(px(6.));
    if let Some(input) = input.as_ref() {
        row = row.child(div().flex_1().min_w(px(0.)).child(input.clone()));
    }
    let target = input.clone();
    let browse = div()
        .id(key)
        .h(px(34.))
        .px(px(10.))
        .flex()
        .items_center()
        .rounded(px(8.))
        .border_1()
        .border_color(color(BORDER))
        .cursor_pointer()
        .text_size(px(12.))
        .text_color(widgets::text_color(TEXT))
        .child(button.to_string())
        .on_click(cx.listener(move |_this, _, _, cx| {
            let Some(target) = target.clone() else {
                return;
            };
            let receiver = cx.prompt_for_paths(PathPromptOptions {
                files: !directories,
                directories,
                multiple: false,
                prompt: Some(t("dialog.shared.choose_path").into()),
            });
            cx.spawn(async move |_weak, cx| {
                let picked = match receiver.await {
                    Ok(Ok(Some(mut paths))) => paths.pop(),
                    _ => None,
                };
                if let Some(path) = picked {
                    // 强引用 Entity::update 在 0.3.0 起直接返回闭包结果，不再包 Result
                    target.update(cx, |input, cx| {
                        input.set_content(&path.display().to_string(), cx)
                    });
                }
            })
            .detach();
        }));
    div()
        .mb(px(9.))
        .child(widgets::field_label(label))
        .child(row.child(browse))
}

pub(super) fn check_field(
    app: &CsmanApp,
    key: &'static str,
    text: &str,
    cx: &mut Context<CsmanApp>,
) -> gpui::Stateful<Div> {
    let checked = app
        .form
        .as_ref()
        .map(|form| form.flag(key))
        .unwrap_or(false);
    div()
        .id(key)
        .mb(px(8.))
        .flex()
        .items_center()
        .gap(px(7.))
        .cursor_pointer()
        .child(widgets::checkbox(checked))
        .child(
            div()
                .text_size(px(12.))
                .text_color(widgets::text_color(MUTED))
                .child(text.to_string()),
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            if let Some(form) = this.form.as_mut() {
                form.toggle_flag(key);
            }
            cx.notify();
        }))
}
