//! 轻量单行文本输入框，基于 GPUI 的 `EntityInputHandler`。
//!
//! GPUI 本身不提供现成的输入控件；这里按官方 `input` 示例精简，
//! 只保留单行编辑所需的光标、选择、复制粘贴和常用按键。
//!
//! 实现拆分：
//! - `element`  自绘 Element（文本、光标、选区的绘制与布局）；
//! - `commands` 按键与鼠标动作（光标移动、选择、剪贴板）；
//! - `handler`  `EntityInputHandler` 实现（IME、UTF-16 选区换算）。

use std::ops::Range;

use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, Element, ElementInputHandler, Entity,
    EntityInputHandler, EventEmitter, FocusHandle, Focusable, GlobalElementId, KeyBinding,
    LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PaintQuad, Pixels, Point,
    Render, ShapedLine, SharedString, Style, TextAlign, TextRun, UTF16Selection, UnderlineStyle,
    Window, actions, div, fill, point, prelude::*, px, relative, size,
};
use unicode_segmentation::UnicodeSegmentation;

use crate::theme::{ACCENT, BORDER, CARD, MUTED, SELECTED, TEXT, alpha, color};

mod commands;
mod element;
mod handler;

use element::*;

actions!(
    csman_input,
    [
        Backspace,
        Delete,
        Left,
        Right,
        SelectLeft,
        SelectRight,
        SelectAll,
        Home,
        End,
        Enter,
        Paste,
        Cut,
        Copy,
    ]
);

const KEY_CONTEXT: &str = "CsmanTextInput";

pub fn bind_keys(cx: &mut App) {
    let context = Some(KEY_CONTEXT);
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, context),
        KeyBinding::new("delete", Delete, context),
        KeyBinding::new("left", Left, context),
        KeyBinding::new("right", Right, context),
        KeyBinding::new("shift-left", SelectLeft, context),
        KeyBinding::new("shift-right", SelectRight, context),
        KeyBinding::new("cmd-a", SelectAll, context),
        KeyBinding::new("ctrl-a", SelectAll, context),
        KeyBinding::new("cmd-v", Paste, context),
        KeyBinding::new("ctrl-v", Paste, context),
        KeyBinding::new("cmd-c", Copy, context),
        KeyBinding::new("ctrl-c", Copy, context),
        KeyBinding::new("cmd-x", Cut, context),
        KeyBinding::new("ctrl-x", Cut, context),
        KeyBinding::new("home", Home, context),
        KeyBinding::new("end", End, context),
        KeyBinding::new("enter", Enter, context),
    ]);
}

#[derive(Clone, Copy, Debug)]
pub struct InputEvent;

impl EventEmitter<InputEvent> for TextInput {}

pub struct TextInput {
    focus_handle: FocusHandle,
    content: SharedString,
    placeholder: SharedString,
    selected_range: Range<usize>,
    selection_reversed: bool,
    marked_range: Option<Range<usize>>,
    last_lines: Vec<ShapedLine>,
    last_line_starts: Vec<usize>,
    last_line_height: Pixels,
    last_bounds: Option<Bounds<Pixels>>,
    multiline: bool,
    /// 多行输入框是否撑满父容器高度（默认固定 240px，备忘录全屏编辑页用）。
    fill_height: bool,
    is_selecting: bool,
}

impl TextInput {
    pub fn new(placeholder: impl Into<SharedString>, value: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        Self::create(placeholder, value, false, cx)
    }

    pub fn new_multiline(
        placeholder: impl Into<SharedString>,
        value: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::create(placeholder, value, true, cx)
    }

    fn create(
        placeholder: impl Into<SharedString>,
        value: impl Into<SharedString>,
        multiline: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            content: value.into(),
            placeholder: placeholder.into(),
            selected_range: 0..0,
            selection_reversed: false,
            marked_range: None,
            last_lines: Vec::new(),
            last_line_starts: Vec::new(),
            last_line_height: px(0.),
            last_bounds: None,
            multiline,
            fill_height: false,
            is_selecting: false,
        }
    }

    /// 多行输入框改为撑满父容器高度（备忘录全屏编辑页用）。
    pub fn set_fill_height(&mut self, fill: bool) {
        self.fill_height = fill;
    }

    /// 更新占位提示（切换界面语言时刷新已创建的输入框）。
    pub fn set_placeholder(&mut self, placeholder: impl Into<SharedString>, cx: &mut Context<Self>) {
        let placeholder = placeholder.into();
        if self.placeholder != placeholder {
            self.placeholder = placeholder;
            cx.notify();
        }
    }

    pub fn content(&self) -> String {
        self.content.to_string()
    }

    pub fn set_content(&mut self, text: &str, cx: &mut Context<Self>) {
        self.content = text.to_string().into();
        let end = self.content.len();
        self.selected_range = end..end;
        self.selection_reversed = false;
        cx.emit(InputEvent);
        cx.notify();
    }
}

impl Render for TextInput {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let multiline = self.multiline;
        let height: gpui::Length = if multiline {
            if self.fill_height {
                relative(1.).into()
            } else {
                px(240.).into()
            }
        } else {
            px(34.).into()
        };
        let container = div()
            .h(height)
            .w_full()
            .px(px(10.))
            .flex()
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus_handle(cx))
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::select_left))
            .on_action(cx.listener(Self::select_right))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::home))
            .on_action(cx.listener(Self::end))
            .on_action(cx.listener(Self::enter))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::copy))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .bg(color(CARD))
            .border_1()
            .border_color(color(BORDER))
            .rounded(px(8.))
            .text_size(px(12.))
            .line_height(px(20.))
            .text_color(crate::ui::widgets::text_color(TEXT));
        let container = if multiline {
            container.py(px(8.)).items_start().overflow_hidden()
        } else {
            container.items_center()
        };
        container.child(TextElement { input: cx.entity() })
    }
}

impl Focusable for TextInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}
