//! 输入框的 `EntityInputHandler` 实现：IME、选区换算与文本替换。

use super::*;

impl TextInput {
    fn offset_from_utf16(&self, offset: usize) -> usize {
        utf16_byte_offset(&self.content, offset)
    }

    fn offset_to_utf16(&self, offset: usize) -> usize {
        let mut utf16_offset = 0;
        let mut utf8_count = 0;
        for ch in self.content.chars() {
            if utf8_count >= offset {
                break;
            }
            utf8_count += ch.len_utf8();
            utf16_offset += ch.len_utf16();
        }
        utf16_offset
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(range.start)..self.offset_to_utf16(range.end)
    }

    fn range_from_utf16(&self, range_utf16: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(range_utf16.start)..self.offset_from_utf16(range_utf16.end)
    }

    /// 解析 IME 要替换的区间：utf16 换算或沿用内部记录，并夹到内容的合法字符边界。
    /// IME 缓存的选区 / 预编辑区间可能与当前内容短暂不一致（内容刚被整体替换等），
    /// 不夹取直接切片会越界 panic（实测崩溃：光标落在内容长度之外）。
    fn resolve_replace_range(&self, range_utf16: Option<&Range<usize>>) -> Range<usize> {
        let range = range_utf16
            .map(|range| self.range_from_utf16(range))
            .or(self.marked_range.clone())
            .unwrap_or_else(|| self.selected_range.clone());
        let start = clamp_boundary(&self.content, range.start);
        let end = clamp_boundary(&self.content, range.end).max(start);
        start..end
    }
}

impl EntityInputHandler for TextInput {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range_from_utf16(&range_utf16);
        actual_range.replace(self.range_to_utf16(&range));
        Some(self.content[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.range_to_utf16(&self.selected_range),
            reversed: self.selection_reversed,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.marked_range
            .as_ref()
            .map(|range| self.range_to_utf16(range))
    }

    fn unmark_text(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {
        self.marked_range = None;
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = self.resolve_replace_range(range_utf16.as_ref());
        let caret = range.start + new_text.len();
        self.content =
            (self.content[0..range.start].to_owned() + new_text + &self.content[range.end..])
                .into();
        self.selected_range = caret..caret;
        self.marked_range.take();
        cx.emit(InputEvent);
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = self.resolve_replace_range(range_utf16.as_ref());
        let start = range.start;
        self.content =
            (self.content[0..start].to_owned() + new_text + &self.content[range.end..]).into();
        // 新选区相对新文本（utf16）换算成字节偏移，再基于替换起点映射——
        // 之前误加 range.end，IME 预编辑每更新一次就把选区推到内容之外，最终切片越界 panic
        self.selected_range = new_selected_range_utf16
            .as_ref()
            .map(|range_utf16| {
                let from = start + utf16_byte_offset(new_text, range_utf16.start);
                let to = start + utf16_byte_offset(new_text, range_utf16.end);
                from..to.max(from)
            })
            .unwrap_or_else(|| start + new_text.len()..start + new_text.len());
        if !new_text.is_empty() {
            self.marked_range = Some(start..start + new_text.len());
        } else {
            self.marked_range = None;
        }
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let range = self.range_from_utf16(&range_utf16);
        let pos = self.position_for_offset(range.start)?;
        let line_height = self.effective_line_height();
        Some(Bounds::new(
            point(bounds.left() + pos.x, bounds.top() + pos.y),
            size(px(1.), line_height),
        ))
    }

    fn character_index_for_point(
        &mut self,
        mouse: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let local = self.last_bounds?.localize(&mouse)?;
        if self.last_lines.is_empty() {
            return None;
        }
        let (row, y) = self.line_for_y(local.y.max(px(0.)));
        let line = self.last_lines.get(row)?;
        let index = line
            .closest_index_for_position(point(local.x, y), self.effective_line_height())
            .unwrap_or_else(|nearest| nearest);
        let index =
            (self.last_line_starts.get(row).copied().unwrap_or(0) + index).min(self.content.len());
        Some(self.offset_to_utf16(index))
    }
}

/// utf16 偏移转文本内字节偏移；超出文本长度时返回文本长度，
/// 落在字符中间（如 astral 字符的代理对中间）时归到该字符之后。
fn utf16_byte_offset(text: &str, offset: usize) -> usize {
    let mut utf16_count = 0;
    let mut byte_offset = 0;
    for ch in text.chars() {
        if utf16_count >= offset {
            break;
        }
        utf16_count += ch.len_utf16();
        byte_offset += ch.len_utf8();
    }
    byte_offset
}

/// 把字节偏移夹到文本末尾或更小的合法字符边界（防切片越界 panic）。
fn clamp_boundary(text: &str, mut index: usize) -> usize {
    if index >= text.len() {
        return text.len();
    }
    while index > 0 && !text.is_char_boundary(index) {
        index -= 1;
    }
    index
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_offset_maps_to_char_boundaries() {
        assert_eq!(utf16_byte_offset("abc", 2), 2);
        assert_eq!(utf16_byte_offset("中文", 1), 3);
        assert_eq!(utf16_byte_offset("中文", 2), 6);
        // 超出文本长度按文本长度处理
        assert_eq!(utf16_byte_offset("中文", 9), 6);
        // astral 字符占 2 个 utf16 单元，落在代理对中间时归到该字符之后
        assert_eq!(utf16_byte_offset("😀x", 1), 4);
        assert_eq!(utf16_byte_offset("😀x", 2), 4);
        assert_eq!(utf16_byte_offset("😀x", 3), 5);
    }

    #[test]
    fn clamp_lands_on_char_boundary() {
        assert_eq!(clamp_boundary("中文a", 0), 0);
        // 落在字符中间向下取到边界
        assert_eq!(clamp_boundary("中文a", 4), 3);
        assert_eq!(clamp_boundary("中文a", 3), 3);
        // 超出文本长度按文本长度处理
        assert_eq!(clamp_boundary("中文a", 99), 7);
    }
}
