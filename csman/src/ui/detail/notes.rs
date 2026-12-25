//! 备忘录子页面：阅读某条 Markdown 备忘录，或全页编辑（新建 / 修改）。
//! 盖在详情页之上，由 detail::render 入口分流。

use gpui::{Context, Div, FontWeight, ParentElement, Stateful, Styled, div, prelude::*, px};

use super::set_hint;
use crate::app::{CsmanApp, NotePage};
use crate::infra::i18n::{t, tf};
use crate::theme::{ACCENT, BG, BORDER, CARD, CARD_HOVER, MUTED, TEXT, color};
use crate::ui::markdown::render_markdown;
use crate::ui::widgets;

/// 保存编辑中的备忘录：新建或改名都要查重；成功后回到阅读视图。
fn save_note(
    app: &mut CsmanApp,
    original: Option<usize>,
    cx: &mut Context<CsmanApp>,
) -> Result<String, String> {
    let (project_name, original_title) = {
        let project = app
            .projects
            .get(app.selected.unwrap_or(usize::MAX))
            .ok_or(t("detail.notes.select_project_first").to_string())?;
        (
            project.name.clone(),
            original
                .and_then(|index| project.notes.get(index))
                .map(|note| note.title.clone()),
        )
    };
    let title = app
        .note_title_input
        .as_ref()
        .map(|input| input.read(cx).content().trim().to_string())
        .unwrap_or_default();
    let content = app
        .note_content_input
        .as_ref()
        .map(|input| input.read(cx).content())
        .unwrap_or_default();
    crate::model::set_note(&project_name, original_title.as_deref(), &title, &content)?;
    app.reload_data();
    let index = app
        .projects
        .get(app.selected.unwrap_or(usize::MAX))
        .and_then(|p| p.notes.iter().position(|n| n.title == title));
    app.note_title_input = None;
    app.note_content_input = None;
    match index {
        Some(index) => {
            app.note_page = Some(NotePage::Reading(index));
            Ok(tf("detail.notes.saved", &[("title", &title)]))
        }
        None => {
            app.note_page = None;
            Ok(tf("detail.notes.saved", &[("title", &title)]))
        }
    }
}

/// 子页面主体：阅读视图 / 编辑视图（根节点带 id，与详情页滚动容器同为 Stateful<Div>）。
pub fn note_page_view(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> Stateful<Div> {
    match app.note_page {
        Some(NotePage::Editing(index)) => editor_view(app, index, cx),
        Some(NotePage::Reading(index)) => reading_view(app, index, cx),
        None => page_shell(),
    }
}

/// 阅读视图：返回 + 标题 + 编辑按钮 + Markdown 正文（滚动）。
fn reading_view(app: &mut CsmanApp, index: usize, cx: &mut Context<CsmanApp>) -> Stateful<Div> {
    let note = app
        .projects
        .get(app.selected.unwrap_or(usize::MAX))
        .and_then(|p| p.notes.get(index))
        .cloned();
    let mut page = page_shell();
    let Some(note) = note else {
        // 备忘录被删 / 项目切换后索引失效：给个返回出口
        return page.child(
            div()
                .mt(px(20.))
                .text_size(px(12.))
                .text_color(widgets::text_color(MUTED))
                .child(t("detail.notes.missing")),
        );
    };
    let summary = note.summary();
    let editor_index = index;
    page = page
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .mb(px(6.))
                .child(
                    back_button().on_click(cx.listener(|this, _, _, cx| {
                        this.close_note_page();
                        cx.notify();
                    })),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .truncate()
                        .text_size(px(16.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(widgets::text_color(TEXT))
                        .child(note.title.clone()),
                )
                .child(
                    div()
                        .id("note-edit")
                        .h(px(30.))
                        .px(px(14.))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .rounded(px(8.))
                        .border_1()
                        .border_color(color(BORDER))
                        .cursor_pointer()
                        .text_size(px(12.))
                        .text_color(widgets::text_color(TEXT))
                        .child(widgets::icon("pencil", 12., 0.7))
                        .child(t("detail.notes.edit"))
                        .hover(|style| style.bg(color(CARD_HOVER)))
                        .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                            set_hint(this, *hovered, t("detail.notes.edit_hint"));
                            cx.notify();
                        }))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.open_note_editor(Some(editor_index), cx);
                            cx.notify();
                        })),
                ),
        )
        .child(
            div()
                .mb(px(8.))
                .text_size(px(11.))
                .text_color(widgets::text_color(MUTED))
                .child(summary),
        )
        .child(
            div()
                .id("note-body")
                .flex_1()
                .min_w(px(0.))
                .min_h(px(0.))
                .overflow_y_scroll()
                .px(px(14.))
                .py(px(12.))
                .rounded(px(10.))
                .border_1()
                .border_color(color(BORDER))
                .bg(color(CARD))
                .child(render_markdown(&note.content)),
        );
    page
}

/// 编辑视图：返回 + 标题框 + 大正文框（等宽）+ 保存。
fn editor_view(app: &mut CsmanApp, index: Option<usize>, cx: &mut Context<CsmanApp>) -> Stateful<Div> {
    let original = index;
    let title_input = app.note_title_input.clone();
    let content_input = app.note_content_input.clone();
    let title_text = index
        .and_then(|i| {
            app.projects
                .get(app.selected.unwrap_or(usize::MAX))
                .and_then(|p| p.notes.get(i))
                .map(|n| n.title.clone())
        })
        .unwrap_or_else(|| t("detail.notes.new_title").into());

    let mut page = page_shell().child(
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .mb(px(10.))
            .child(
                back_button().on_click(cx.listener(|this, _, _, cx| {
                    this.close_note_page();
                    cx.notify();
                })),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .truncate()
                    .text_size(px(16.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(widgets::text_color(TEXT))
                    .child(title_text),
            )
            .child(
                div()
                    .id("note-save")
                    .h(px(30.))
                    .px(px(16.))
                    .flex()
                    .items_center()
                    .rounded(px(8.))
                    .bg(color(ACCENT))
                    .cursor_pointer()
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(widgets::text_color(crate::theme::ON_ACCENT))
                    .child(t("common.save"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        match save_note(this, original, cx) {
                            Ok(message) => this.status = message,
                            Err(err) => this.status = err,
                        }
                        cx.notify();
                    })),
            ),
    );

    let mut body = div().flex().flex_col().gap(px(8.)).flex_1().min_h(px(0.));
    // 输入框自带边框与背景，直接放即可；正文外面只留一层透明布局 wrapper 用于撑满
    if let Some(input) = title_input {
        body = body.child(input);
    }
    if let Some(input) = content_input {
        body = body.child(div().flex_1().min_h(px(0.)).child(input));
    }
    page = page.child(body).child(
        div()
            .mt(px(6.))
            .text_size(px(11.))
            .text_color(widgets::text_color(MUTED))
            .child(t("detail.notes.markdown_hint")),
    );
    page
}

/// 子页面公共壳：与详情页同底色，纵向布局撑满（id 使其成为 Stateful<Div>）。
fn page_shell() -> Stateful<Div> {
    div()
        .id("note-page")
        .flex_1()
        .min_w(px(0.))
        .min_h(px(0.))
        .flex()
        .flex_col()
        .bg(color(BG))
        .px(px(12.))
        .pt(px(12.))
        .pb(px(16.))
}

fn back_button() -> Stateful<Div> {
    div()
        .id("note-back")
        .h(px(30.))
        .w(px(30.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.))
        .border_1()
        .border_color(color(BORDER))
        .cursor_pointer()
        .hover(|style| style.bg(color(CARD_HOVER)))
        .child(widgets::icon("chevron-down", 14., 0.7))
}
