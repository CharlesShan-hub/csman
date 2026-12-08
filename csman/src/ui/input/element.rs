use super::*;

pub(super) struct TextElement {
    pub(super) input: Entity<TextInput>,
}

pub(super) struct PrepaintState {
    lines: Vec<ShapedLine>,
    line_starts: Vec<usize>,
    line_height: Pixels,
    cursor: Option<PaintQuad>,
    selections: Vec<PaintQuad>,
}

impl IntoElement for TextElement {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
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

        let mut line_starts = vec![0usize];
        for (index, byte) in display_text.as_bytes().iter().enumerate() {
            if *byte == b'\n' {
                line_starts.push(index + 1);
            }
        }
        let text_len = display_text.len();
        let mut lines = Vec::with_capacity(line_starts.len());
        for (index, &start) in line_starts.iter().enumerate() {
            let end = line_end(&line_starts, index, text_len);
            let line_text: SharedString = display_text[start..end].to_string().into();
            let runs = line_runs(style.font(), text_color, start, end, marked_range.as_ref());
            let shaped = window
                .text_system()
                .shape_line(line_text, font_size, &runs, None);
            lines.push(shaped);
        }

        let cursor_offset = cursor_offset.min(text_len);
        let cursor_row = row_for_offset(&line_starts, cursor_offset, text_len);
        let cursor_x = lines[cursor_row].x_for_index(cursor_offset - line_starts[cursor_row]);
        let cursor = if selected_range.is_empty() {
            Some(fill(
                Bounds::new(
                    point(
                        bounds.left() + cursor_x,
                        bounds.top() + line_height * cursor_row as f32,
                    ),
                    size(px(1.5), line_height),
                ),
                color(ACCENT),
            ))
        } else {
            None
        };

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
                selections.push(fill(
                    Bounds::from_corners(
                        point(
                            bounds.left() + lines[index].x_for_index(sel_start - start),
                            bounds.top() + line_height * index as f32,
                        ),
                        point(
                            bounds.left() + lines[index].x_for_index(sel_end - start),
                            bounds.top() + line_height * (index as f32 + 1.),
                        ),
                    ),
                    alpha(SELECTED, 0.9),
                ));
            }
        }

        PrepaintState {
            lines,
            line_starts,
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
        let line_height = prepaint.line_height;
        for (index, line) in lines.iter().enumerate() {
            let origin = point(
                bounds.left(),
                bounds.top() + line_height * index as f32,
            );
            line.paint(origin, line_height, window, cx).unwrap();
        }
        if focus_handle.is_focused(window)
            && let Some(cursor) = prepaint.cursor.take()
        {
            window.paint_quad(cursor);
        }
        self.input.update(cx, |input, _cx| {
            input.last_lines = lines;
            input.last_line_starts = line_starts;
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

fn line_runs(
    font: gpui::Font,
    text_color: gpui::Hsla,
    start: usize,
    end: usize,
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
    let marked_range = marked.and_then(|range| {
        let from = range.start.max(start).min(end);
        let to = range.end.max(start).min(end);
        (from < to).then_some((from, to))
    });
    let mut spans = Vec::new();
    match marked_range {
        Some((from, to)) => {
            spans.push((start, from, false));
            spans.push((from, to, true));
            spans.push((to, end, false));
        }
        None => spans.push((start, end, false)),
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
