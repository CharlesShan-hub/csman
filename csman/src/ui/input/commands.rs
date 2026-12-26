//! 输入框的按键与鼠标动作：光标移动、选择、剪贴板与几何定位。

use super::*;

impl TextInput {
    pub(super) fn left(&mut self, _: &Left, _: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.previous_boundary(self.cursor_offset()), cx);
        } else {
            self.move_to(self.selected_range.start, cx)
        }
    }

    pub(super) fn right(&mut self, _: &Right, _: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.next_boundary(self.selected_range.end), cx);
        } else {
            self.move_to(self.selected_range.end, cx)
        }
    }

    pub(super) fn select_left(&mut self, _: &SelectLeft, _: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.previous_boundary(self.cursor_offset()), cx);
    }

    pub(super) fn select_right(&mut self, _: &SelectRight, _: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.next_boundary(self.cursor_offset()), cx);
    }

    pub(super) fn select_all(&mut self, _: &SelectAll, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, cx);
        self.select_to(self.content.len(), cx)
    }

    pub(super) fn home(&mut self, _: &Home, _: &mut Window, cx: &mut Context<Self>) {
        let offset = if self.selected_range.is_empty() {
            self.cursor_offset()
        } else {
            self.selected_range.start
        };
        let (start, _) = self.line_bounds(offset);
        self.move_to(start, cx);
    }

    pub(super) fn end(&mut self, _: &End, _: &mut Window, cx: &mut Context<Self>) {
        let offset = if self.selected_range.is_empty() {
            self.cursor_offset()
        } else {
            self.selected_range.end
        };
        let (_, end) = self.line_bounds(offset);
        self.move_to(end, cx);
    }

    pub(super) fn enter(&mut self, _: &Enter, window: &mut Window, cx: &mut Context<Self>) {
        // 聊天输入模式：Enter 提交，不再插入换行
        if self.submit_on_enter {
            cx.emit(InputSubmit);
            return;
        }
        if self.multiline {
            self.replace_text_in_range(None, "\n", window, cx);
        }
    }

    /// 上箭头：回溯上一条已发送消息（仅聊天输入模式；多行编辑不受影响）。
    pub(super) fn history_prev(&mut self, _: &HistoryPrev, _: &mut Window, cx: &mut Context<Self>) {
        if !self.submit_on_enter || self.history.is_empty() {
            return;
        }
        let index = match self.history_pos {
            Some(0) => return, // 已到最早一条
            Some(i) => i - 1,
            None => {
                // 进入回溯状态前先存草稿，便于下箭头越过后恢复
                self.history_draft = Some(self.content.to_string());
                self.history.len() - 1
            }
        };
        self.history_pos = Some(index);
        let text = self.history[index].clone();
        self.set_content(&text, cx);
    }

    /// 下箭头：向最新方向回溯；越过最新一条时恢复开始回溯前的草稿。
    pub(super) fn history_next(&mut self, _: &HistoryNext, _: &mut Window, cx: &mut Context<Self>) {
        if !self.submit_on_enter {
            return;
        }
        let Some(pos) = self.history_pos else {
            return;
        };
        if pos + 1 < self.history.len() {
            self.history_pos = Some(pos + 1);
            let text = self.history[pos + 1].clone();
            self.set_content(&text, cx);
        } else {
            self.history_pos = None;
            if let Some(draft) = self.history_draft.take() {
                self.set_content(&draft, cx);
            }
        }
    }

    pub(super) fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.select_to(self.previous_boundary(self.cursor_offset()), cx)
        }
        self.replace_text_in_range(None, "", window, cx)
    }

    pub(super) fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.select_to(self.next_boundary(self.cursor_offset()), cx)
        }
        self.replace_text_in_range(None, "", window, cx)
    }

    pub(super) fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle, cx);
        self.is_selecting = true;
        if event.modifiers.shift {
            self.select_to(self.index_for_mouse_position(event.position), cx);
        } else {
            self.move_to(self.index_for_mouse_position(event.position), cx)
        }
    }

    pub(super) fn on_mouse_up(
        &mut self,
        _: &MouseUpEvent,
        _window: &mut Window,
        _: &mut Context<Self>,
    ) {
        self.is_selecting = false;
    }

    pub(super) fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_selecting {
            self.select_to(self.index_for_mouse_position(event.position), cx);
        }
    }

    pub(super) fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            let text = if self.multiline {
                text.replace("\r\n", "\n").replace('\r', "\n")
            } else {
                text.replace(['\r', '\n'], " ")
            };
            self.replace_text_in_range(None, &text, window, cx);
        }
    }

    pub(super) fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
        }
    }

    pub(super) fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
            self.replace_text_in_range(None, "", window, cx)
        }
    }

    pub(super) fn move_to(&mut self, offset: usize, cx: &mut Context<Self>) {
        self.selected_range = offset..offset;
        cx.notify()
    }

    pub(super) fn cursor_offset(&self) -> usize {
        if self.selection_reversed {
            self.selected_range.start
        } else {
            self.selected_range.end
        }
    }

    pub(super) fn index_for_mouse_position(&self, position: Point<Pixels>) -> usize {
        if self.content.is_empty() {
            return 0;
        }
        let Some(bounds) = self.last_bounds.as_ref() else {
            return 0;
        };
        if self.last_lines.is_empty() {
            return 0;
        }
        let y_within = (position.y - bounds.top()).max(px(0.));
        let (row, y) = self.line_for_y(y_within);
        let Some(line) = self.last_lines.get(row) else {
            return 0;
        };
        let index = line
            .closest_index_for_position(
                point(position.x - bounds.left(), y),
                self.effective_line_height(),
            )
            .unwrap_or_else(|nearest| nearest);
        (self.last_line_starts[row] + index).min(self.content.len())
    }

    pub(super) fn effective_line_height(&self) -> Pixels {
        if self.last_line_height > px(0.) {
            self.last_line_height
        } else {
            px(20.)
        }
    }

    /// 局部 y 坐标 → (逻辑行下标, 行内 y)。考虑软换行占用的行数。
    pub(super) fn line_for_y(&self, mut y: Pixels) -> (usize, Pixels) {
        let line_height = self.effective_line_height();
        for (index, line) in self.last_lines.iter().enumerate() {
            let height = line_height * (line.wrap_boundaries().len() + 1) as f32;
            if y < height {
                return (index, y);
            }
            y -= height;
        }
        // 越过底部：归到最后一行
        (self.last_lines.len().saturating_sub(1), y)
    }

    /// 返回包含 `offset` 的那一行在内容中的字节范围（不含换行符）。
    pub(super) fn line_bounds(&self, offset: usize) -> (usize, usize) {
        let bytes = self.content.as_bytes();
        let offset = offset.min(bytes.len());
        let mut start = offset;
        while start > 0 && bytes[start - 1] != b'\n' {
            start -= 1;
        }
        let mut end = offset;
        while end < bytes.len() && bytes[end] != b'\n' {
            end += 1;
        }
        (start, end)
    }

    /// offset 对应的光标像素位置（相对输入框内容区左上角；考虑软换行）。
    pub(super) fn position_for_offset(&self, offset: usize) -> Option<Point<Pixels>> {
        if self.last_lines.is_empty() {
            return None;
        }
        let mut row = self.last_lines.len() - 1;
        for index in 0..self.last_line_starts.len() {
            let end = self
                .last_line_starts
                .get(index + 1)
                .map(|next| next.saturating_sub(1))
                .unwrap_or(self.content.len());
            if offset <= end {
                row = index;
                break;
            }
        }
        let line = self.last_lines.get(row)?;
        let column = offset.saturating_sub(self.last_line_starts.get(row).copied().unwrap_or(0));
        let pos = line.position_for_index(column, self.effective_line_height())?;
        Some(point(
            pos.x,
            self.last_line_y.get(row).copied().unwrap_or_default() + pos.y,
        ))
    }

    pub(super) fn select_to(&mut self, offset: usize, cx: &mut Context<Self>) {
        if self.selection_reversed {
            self.selected_range.start = offset
        } else {
            self.selected_range.end = offset
        };
        if self.selected_range.end < self.selected_range.start {
            self.selection_reversed = !self.selection_reversed;
            self.selected_range = self.selected_range.end..self.selected_range.start;
        }
        cx.notify()
    }

    pub(super) fn previous_boundary(&self, offset: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .rev()
            .find_map(|(idx, _)| (idx < offset).then_some(idx))
            .unwrap_or(0)
    }

    pub(super) fn next_boundary(&self, offset: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .find_map(|(idx, _)| (idx > offset).then_some(idx))
            .unwrap_or(self.content.len())
    }
}
