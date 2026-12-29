//! 弹窗层：项目 / 连接 / 编辑器 / 资源表单、连接选择、体检与确认框。

use gpui::{App, Context, Div, Entity, FontWeight, ParentElement, Styled, div, prelude::*, px};

use crate::app::{ConfirmKind, CsmanApp, FormState, Overlay};
use crate::model::{self, Project};
use crate::theme::{
    ACCENT, ADD_SOFT, BG, BORDER, CARD, CARD_HOVER, DANGER, DANGER_HOVER, DANGER_SOFT, MUTED,
    ON_ACCENT, SELECTED, TEXT, alpha, color,
};
use crate::ui::input::TextInput;
use crate::ui::widgets;

mod backup;
mod confirm;
mod connection;
mod forms;
mod group;
mod health;
mod misc;
mod project;
mod resource;
mod save;
mod script_forms;
mod script_vars;
mod shared;

use backup::*;
use confirm::*;
use connection::*;
use forms::*;
use group::*;
use health::*;
use misc::*;
use project::*;
use resource::*;
use save::*;
use script_forms::*;
use script_vars::*;
use shared::*;

pub fn render(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> impl IntoElement {
    let Some(overlay) = app.overlay else {
        return div().into_any_element();
    };
    ensure_form(app, overlay, cx);
    let (title, width, body, footer) = match overlay {
        Overlay::Project(index) => project_form(app, index, cx),
        Overlay::Connection(index) => connection_form(app, index, cx),
        Overlay::ProjectConnection => connection_form(app, None, cx),
        Overlay::Editor(index) => editor_form(app, index, cx),
        Overlay::Site(index) => site_form(app, index, cx),
        Overlay::Tunnel(index) => tunnel_form(app, index, cx),
        Overlay::Secret(index) => secret_form(app, index, cx),
        Overlay::Database(index) => database_form(app, index, cx),
        Overlay::Open(index) => open_form(app, index, cx),
        Overlay::ScriptNote(index) => script_note(app, index, cx),
        Overlay::ScriptArgs { script, remember } => script_args_form(app, script, remember, cx),
        Overlay::ScriptMigrate { script } => script_migrate_form(app, script, cx),
        Overlay::ScriptVars => script_vars_panel(app, cx),
        Overlay::JustVarEdit => just_var_edit_form(app, cx),
        Overlay::BackupExport => backup_export(app, cx),
        Overlay::BackupRestore => backup_restore(app, cx),
        Overlay::ImportYaml => import_yaml_form(app, cx),
        Overlay::ConnectionPicker => connection_picker(app, cx),
        Overlay::Health => health(app, cx),
        Overlay::GroupCreate => group_form(app, overlay, cx),
        Overlay::GroupRename => group_form(app, overlay, cx),
        Overlay::AiSessionRename(_) => ai_session_rename_form(app, overlay, cx),
        Overlay::Confirm(kind) => confirm(app, kind, cx),
    };

    let panel = div()
        .id("dialog-panel")
        .w(px(width))
        .max_h(px(620.))
        .flex()
        .flex_col()
        .rounded(px(14.))
        .border_1()
        .border_color(alpha(ACCENT, 0.22))
        .bg(color(BG))
        .overflow_hidden()
        .on_click(cx.listener(|_, _, _, cx| {
            // 弹窗内部的点击不要冒泡到遮罩，否则点一下输入框就会把弹窗关掉。
            cx.stop_propagation();
        }))
        .child(
            div()
                .px(px(18.))
                .pt(px(16.))
                .pb(px(10.))
                .flex()
                .items_center()
                .child(
                    div()
                        .flex_1()
                        .text_size(px(16.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(widgets::text_color(TEXT))
                        .child(title),
                )
                .child(
                    div()
                        .id("dialog-close")
                        .w(px(26.))
                        .h(px(26.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(7.))
                        .cursor_pointer()
                        .hover(|style| style.bg(color(CARD_HOVER)))
                        .child(widgets::icon("x", 13., 0.6))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.dismiss_overlay(cx);
                            cx.notify();
                        })),
                ),
        )
        .child(
            div()
                .id("dialog-scroll")
                .px(px(18.))
                .max_h(px(500.))
                .overflow_y_scroll()
                .child(body),
        )
        .child(
            div()
                .px(px(18.))
                .py(px(12.))
                .border_t_1()
                .border_color(color(BORDER))
                .flex()
                .items_center()
                .justify_end()
                .gap(px(8.))
                .child(footer),
        );

    div()
        .id("dialog-backdrop")
        .absolute()
        .inset_0()
        .occlude()
        .flex()
        .items_center()
        .justify_center()
        .bg(alpha(0x0000_0000_u32, 0.62))
        .on_click(cx.listener(|this, _, _, cx| {
            this.dismiss_overlay(cx);
            cx.notify();
        }))
        .child(panel)
        .into_any_element()
}
