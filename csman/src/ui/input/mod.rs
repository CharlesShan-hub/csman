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
    Render, SharedString, Style, TextAlign, TextRun, UTF16Selection, UnderlineStyle, Window,
    WrappedLine, actions, div, fill, point, prelude::*, px, relative, size,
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
        HistoryPrev,
        HistoryNext,
    ]
);

const KEY_CONTEXT: &str = "CsmanTextInput";

/// 聊天输入历史最多保留条数。
const HISTORY_MAX: usize = 100;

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
        KeyBinding::new("up", HistoryPrev, context),
        KeyBinding::new("down", HistoryNext, context),
    ]);
}

#[derive(Clone, Copy, Debug)]
pub struct InputEvent;

impl EventEmitter<InputEvent> for TextInput {}

/// 聊天输入模式（`set_submit_on_enter(true)`）下按 Enter 触发的提交信号。
#[derive(Clone, Copy, Debug)]
pub struct InputSubmit;

impl EventEmitter<InputSubmit> for TextInput {}

pub struct TextInput {
    focus_handle: FocusHandle,
    content: SharedString,
    placeholder: SharedString,
    selected_range: Range<usize>,
    selection_reversed: bool,
    marked_range: Option<Range<usize>>,
    last_lines: Vec<WrappedLine>,
    last_line_starts: Vec<usize>,
    /// 每个逻辑行的顶部 y（考虑行内软换行，与 last_lines 一一对应）。
    last_line_y: Vec<Pixels>,
    last_line_height: Pixels,
    last_bounds: Option<Bounds<Pixels>>,
    multiline: bool,
    /// 多行输入框高度（默认 240px，备忘录全屏编辑页用）。
    multiline_height: Pixels,
    /// Enter 提交模式：按 Enter 触发 `InputSubmit` 而不是换行（AI 聊天输入框用）。
    submit_on_enter: bool,
    /// 已发送消息历史（仅聊天输入模式；上 / 下箭头回溯，终端风格）。
    history: Vec<String>,
    /// 当前回溯到的历史下标；None = 不在回溯状态。
    history_pos: Option<usize>,
    /// 开始回溯前的草稿（下箭头越过最新一条时恢复）。
    history_draft: Option<String>,
    /// 多行输入框是否撑满父容器高度（默认固定高度，备忘录全屏编辑页用）。
    fill_height: bool,
    /// 无外框模式：外层容器统一画边框底色，内部透明（AI 聊天输入用）。
    bare: bool,
    is_selecting: bool,
}

impl TextInput {
    pub fn new(
        placeholder: impl Into<SharedString>,
        value: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) -> Self {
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
            last_line_y: Vec::new(),
            last_line_height: px(0.),
            last_bounds: None,
            multiline,
            multiline_height: px(240.),
            submit_on_enter: false,
            history: Vec::new(),
            history_pos: None,
            history_draft: None,
            fill_height: false,
            bare: false,
            is_selecting: false,
        }
    }

    /// 多行输入框改为撑满父容器高度（备忘录全屏编辑页用）。
    pub fn set_fill_height(&mut self, fill: bool) {
        self.fill_height = fill;
    }

    /// 无外框模式：容器样式交给外层（AI 聊天输入用）。
    pub fn set_bare(&mut self, bare: bool) {
        self.bare = bare;
    }

    /// 调整多行输入框的固定高度（默认 240px）。
    pub fn set_multiline_height(&mut self, height: Pixels) {
        self.multiline_height = height;
    }

    /// 聊天输入模式：Enter 触发 `InputSubmit`，不再往内容里插换行。
    pub fn set_submit_on_enter(&mut self, on: bool) {
        self.submit_on_enter = on;
    }

    /// 更新占位提示（切换界面语言时刷新已创建的输入框）。
    pub fn set_placeholder(
        &mut self,
        placeholder: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) {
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
        // 整体替换内容后原预编辑区间必然失效，不清会让下一次 IME 事件拿旧区间切片越界
        self.marked_range = None;
        cx.emit(InputEvent);
        cx.notify();
    }

    /// 记录一条已发送消息（聊天输入模式；连续重复不入栈）。
    pub fn push_history(&mut self, text: &str, cx: &mut Context<Self>) {
        if !text.trim().is_empty() && self.history.last().map(String::as_str) != Some(text) {
            self.history.push(text.to_string());
            if self.history.len() > HISTORY_MAX {
                self.history.remove(0);
            }
        }
        self.history_pos = None;
        self.history_draft = None;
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
                self.multiline_height.into()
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
            .on_action(cx.listener(Self::history_prev))
            .on_action(cx.listener(Self::history_next))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::copy))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .text_size(px(12.))
            .line_height(px(20.))
            .text_color(crate::ui::widgets::text_color(TEXT));
        // 无外框模式：底色 / 边框交给外层容器（AI 聊天输入）
        let container = if self.bare {
            container
        } else {
            container
                .bg(color(CARD))
                .border_1()
                .border_color(color(BORDER))
                .rounded(px(8.))
        };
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
