use super::*;

pub(super) struct TextElement {
    pub(super) input: Entity<TextInput>,
}

pub(super) struct PrepaintState {
    lines: Vec<WrappedLine>,
    line_starts: Vec<usize>,
    /// 每个逻辑行的顶部 y（该行软换行占用的行数累加，相对元素内容区）。
    line_y: Vec<Pixels>,
    line_height: Pixels,
    cursor: Option<PaintQuad>,
    selections: Vec<PaintQuad>,
}

impl Element for TextElement {
    type RequestLayoutState = ();
    type PrepaintState = PrepaintState;

    fn id(&self) -> Option<gpui::ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let multiline = self.input.read(cx).multiline;
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = if multiline {
            relative(1.).into()
        } else {
            window.line_height().into()
        };
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let input = self.input.read(cx);
        let content = input.content.clone();
        let selected_range = input.selected_range.clone();
        let cursor_offset = input.cursor_offset();
        let style = window.text_style();
        let line_height = window.line_height();
        let font_size = style.font_size.to_pixels(window.rem_size());

        let is_empty = content.is_empty();
        let display_text: SharedString = if is_empty {
            input.placeholder.clone()
        } else {
            content.clone()
        };
        let text_color: gpui::Hsla = if is_empty {
            color(MUTED).into()
        } else {
            style.color
        };
        let marked_range = if is_empty {
            None
        } else {
            input.marked_range.clone()
        };

        // 逻辑行起始偏移（按 \n 切分；行内软换行由 shape_text 处理）
        let mut line_starts = vec![0usize];
        for (index, byte) in display_text.as_bytes().iter().enumerate() {
            if *byte == b'\n' {
                line_starts.push(index + 1);
            }
        }
        let text_len = display_text.len();
        let runs = text_runs(style.font(), text_color, text_len, marked_range.as_ref());
        let wrap_width = input.multiline.then_some(bounds.size.width);
        let lines: Vec<WrappedLine> = window
            .text_system()
            .shape_text(display_text, font_size, &runs, wrap_width, None)
            .unwrap_or_default()
            .into_iter()
            .collect();
        // 每个逻辑行的顶部 y：该行软换行占用的行数逐行累加
        let mut line_y = Vec::with_capacity(lines.len());
        let mut y = px(0.);
        for line in &lines {
            line_y.push(y);
            y += line_height * (line.wrap_boundaries().len() + 1) as f32;
        }

        let cursor_offset = cursor_offset.min(text_len);
        let cursor_row = row_for_offset(&line_starts, cursor_offset, text_len);
        let cursor = lines.get(cursor_row).and_then(|line| {
            line.position_for_index(cursor_offset - line_starts[cursor_row], line_height)
                .map(|pos| {
                    fill(
                        Bounds::new(
                            point(
                                bounds.left() + pos.x,
                                bounds.top() + line_y[cursor_row] + pos.y,
                            ),
                            size(px(1.5), line_height),
                        ),
                        color(ACCENT),
                    )
                })
        });

        let mut selections = Vec::new();
        if !selected_range.is_empty() {
            let selection_end = selected_range.end.min(text_len);
            for (index, &start) in line_starts.iter().enumerate() {
                let end = line_end(&line_starts, index, text_len);
                let sel_start = selected_range.start.max(start).min(end);
                let sel_end = selection_end.max(start).min(end);
                if sel_end <= sel_start {
                    continue;
                }
                let Some(line) = lines.get(index) else {
                    continue;
                };
                // 按软换行段逐段画高亮；段边界字节序相对逻辑行自身
                let mut seg_start = 0usize;
                let mut seg_ends: Vec<usize> = line
                    .wrap_boundaries()
                    .iter()
                    .map(|boundary| line.runs()[boundary.run_ix].glyphs[boundary.glyph_ix].index)
                    .collect();
                seg_ends.push(line.len());
                for seg_end in seg_ends {
                    let from = sel_start.max(seg_start).min(seg_end);
                    let to = sel_end.max(seg_start).min(seg_end);
                    if to > from
                        && let (Some(p0), Some(p1)) = (
                            line.position_for_index(from, line_height),
                            line.position_for_index(to, line_height),
                        )
                    {
                        let top = bounds.top() + line_y[index] + p0.y;
                        selections.push(fill(
                            Bounds::from_corners(
                                point(bounds.left() + p0.x, top),
                                point(bounds.left() + p1.x, top + line_height),
                            ),
                            alpha(SELECTED, 0.9),
                        ));
                    }
                    seg_start = seg_end;
                }
            }
        }

        PrepaintState {
            lines,
            line_starts,
            line_y,
            line_height,
            cursor,
            selections,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus_handle = self.input.read(cx).focus_handle.clone();
        window.handle_input(
            &focus_handle,
            ElementInputHandler::new(bounds, self.input.clone()),
            cx,
        );
        for selection in prepaint.selections.drain(..) {
            window.paint_quad(selection);
        }
        let lines = std::mem::take(&mut prepaint.lines);
        let line_starts = std::mem::take(&mut prepaint.line_starts);
        let line_y = std::mem::take(&mut prepaint.line_y);
        let line_height = prepaint.line_height;
        for (index, line) in lines.iter().enumerate() {
            let origin = point(bounds.left(), bounds.top() + line_y[index]);
            line.paint(origin, line_height, TextAlign::Left, None, window, cx)
                .unwrap();
        }
        if focus_handle.is_focused(window)
            && let Some(cursor) = prepaint.cursor.take()
        {
            window.paint_quad(cursor);
        }
        self.input.update(cx, |input, _cx| {
            input.last_lines = lines;
            input.last_line_starts = line_starts;
            input.last_line_y = line_y;
            input.last_line_height = line_height;
            input.last_bounds = Some(bounds);
        });
    }
}

fn line_end(line_starts: &[usize], index: usize, text_len: usize) -> usize {
    line_starts
        .get(index + 1)
        .map(|next| next.saturating_sub(1))
        .unwrap_or(text_len)
}

fn row_for_offset(line_starts: &[usize], offset: usize, text_len: usize) -> usize {
    for (index, _) in line_starts.iter().enumerate() {
        if offset <= line_end(line_starts, index, text_len) {
            return index;
        }
    }
    line_starts.len().saturating_sub(1)
}

/// 全文的样式 run（按 IME 标记段切分；覆盖全部字节，含 \n——shape_text 逐行消费）。
fn text_runs(
    font: gpui::Font,
    text_color: gpui::Hsla,
    text_len: usize,
    marked: Option<&std::ops::Range<usize>>,
) -> Vec<TextRun> {
    let base = TextRun {
        len: 0,
        font,
        color: text_color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let marked_span = marked.and_then(|range| {
        let from = range.start.min(text_len);
        let to = range.end.min(text_len);
        (from < to).then_some((from, to))
    });
    let mut spans = Vec::new();
    match marked_span {
        Some((from, to)) => {
            spans.push((0, from, false));
            spans.push((from, to, true));
            spans.push((to, text_len, false));
        }
        None => spans.push((0, text_len, false)),
    }
    spans
        .into_iter()
        .filter(|(from, to, _)| to > from)
        .map(|(from, to, marked)| TextRun {
            len: to - from,
            underline: marked.then_some(UnderlineStyle {
                color: Some(text_color),
                thickness: px(1.0),
                wavy: false,
            }),
            ..base.clone()
        })
        .collect()
}
