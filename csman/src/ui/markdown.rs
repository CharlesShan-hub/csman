//! 极简 Markdown 渲染（备忘录正文 / AI 回复用）：块级语法按行解析，
//! 标题 / 列表 / 代码块 / 引用 / 分割线 / 段落；行内支持 `**粗体**`、
//! `*斜体*` 与 `` `行内代码` ``（未闭合标记按普通文本原样显示）。

use gpui::{
    Div, FontStyle, FontWeight, HighlightStyle, ParentElement, SharedString, Styled, StyledText,
    div, px,
};

use crate::theme::{ACCENT, BORDER, CARD, MUTED, TEXT, alpha, color};
use crate::ui::widgets;

/// 等宽字体族（代码块 / 行内代码 / 原文视图共用）。
pub fn mono_family() -> &'static str {
    if cfg!(target_os = "macos") {
        "Menlo"
    } else if cfg!(target_os = "linux") {
        "monospace"
    } else {
        "Consolas"
    }
}

fn is_list_item(line: &str) -> bool {
    line.starts_with("- ") || line.starts_with("* ") || line.starts_with("+ ")
}

fn strip_ordered(line: &str) -> Option<&str> {
    let digits: usize = line.chars().take_while(char::is_ascii_digit).count();
    if digits == 0 {
        return None;
    }
    let rest = &line[digits..];
    let rest = rest.strip_prefix('.')?;
    rest.strip_prefix(' ')
}

fn is_rule(line: &str) -> bool {
    line.len() >= 3 && line.chars().all(|c| c == '-')
}

/// 把 markdown 文本渲染成块级元素序列（列表 / 引用等连续行合并成一块）。
pub fn render_markdown(src: &str) -> Div {
    let mut root = div().flex().flex_col();
    let lines: Vec<&str> = src.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();
        // 代码块：``` 之间的内容逐行等宽展示
        if trimmed.starts_with("```") {
            let mut code: Vec<&str> = Vec::new();
            i += 1;
            while i < lines.len() && !lines[i].trim().starts_with("```") {
                code.push(lines[i]);
                i += 1;
            }
            i += 1;
            root = root.child(code_block(&code));
            continue;
        }
        if trimmed.is_empty() {
            i += 1;
            continue;
        }
        if is_rule(trimmed) {
            root = root.child(div().my(px(4.)).h(px(1.)).w_full().bg(alpha(BORDER, 0.7)));
            i += 1;
            continue;
        }
        let level = trimmed.chars().take_while(|c| *c == '#').count();
        if level >= 1 && trimmed[level..].starts_with(' ') {
            root = root.child(heading(level.min(3), trimmed[level..].trim()));
            i += 1;
            continue;
        }
        if trimmed.starts_with('>') {
            let mut quote: Vec<String> = Vec::new();
            while i < lines.len() {
                let t = lines[i].trim();
                if t.starts_with('>') {
                    quote.push(t.trim_start_matches('>').trim().to_string());
                    i += 1;
                } else {
                    break;
                }
            }
            root = root.child(quote_block(&quote));
            continue;
        }
        if is_list_item(trimmed) || strip_ordered(trimmed).is_some() {
            let mut items: Vec<String> = Vec::new();
            let mut ordered = false;
            while i < lines.len() {
                let t = lines[i].trim();
                if let Some(rest) = t
                    .strip_prefix("- ")
                    .or_else(|| t.strip_prefix("* "))
                    .or_else(|| t.strip_prefix("+ "))
                {
                    items.push(rest.to_string());
                    i += 1;
                } else if let Some(rest) = strip_ordered(t) {
                    items.push(rest.to_string());
                    ordered = true;
                    i += 1;
                } else {
                    break;
                }
            }
            root = root.child(list_block(&items, ordered));
            continue;
        }
        // 普通段落：连续的普通行合并成一段
        let mut para: Vec<String> = Vec::new();
        while i < lines.len() {
            let t = lines[i].trim();
            if t.is_empty()
                || t.starts_with("```")
                || t.starts_with('>')
                || t.starts_with('#')
                || is_rule(t)
                || is_list_item(t)
                || strip_ordered(t).is_some()
            {
                break;
            }
            para.push(t.to_string());
            i += 1;
        }
        if !para.is_empty() {
            root = root.child(paragraph(&para.join(" ")));
        }
    }
    root
}

// ---------- 行内标记 ----------

/// 行内片段：一段连续文本及其样式（由行内解析产出）。
#[derive(Debug, PartialEq, Eq)]
struct InlineSpan {
    text: String,
    bold: bool,
    italic: bool,
    code: bool,
}

/// 行内标记种类。
#[derive(Debug, PartialEq, Eq)]
enum InlineMarker {
    Code,
    Bold,
    Italic,
}

impl InlineMarker {
    fn open(&self) -> &'static str {
        match self {
            InlineMarker::Code => "`",
            InlineMarker::Bold => "**",
            InlineMarker::Italic => "*",
        }
    }

    fn find_close(&self, rest: &str) -> Option<usize> {
        rest.find(self.open())
    }
}

/// 找最近的行内标记起点；`*` 与 `**` 同位时优先按粗体处理。
fn next_inline_marker(rest: &str) -> Option<(usize, InlineMarker)> {
    let code = rest.find('`').map(|i| (i, InlineMarker::Code));
    let bold = rest.find("**").map(|i| (i, InlineMarker::Bold));
    let italic = rest.find('*').map(|i| (i, InlineMarker::Italic));
    let rank = |marker: &InlineMarker| match marker {
        InlineMarker::Bold => 0,
        InlineMarker::Italic => 1,
        InlineMarker::Code => 2,
    };
    [code, bold, italic]
        .into_iter()
        .flatten()
        .min_by_key(|(i, marker)| (*i, rank(marker)))
}

/// 行内解析：`**粗体**`、`*斜体*`、`` `代码` ``；未闭合标记按普通文本原样保留。
/// 不做嵌套（如粗体里再套斜体按原样输出），保持解析可预测。
fn parse_inline(src: &str) -> Vec<InlineSpan> {
    let mut spans: Vec<InlineSpan> = Vec::new();
    let mut plain = String::new();
    let mut rest = src;
    while !rest.is_empty() {
        let Some((idx, marker)) = next_inline_marker(rest) else {
            plain.push_str(rest);
            break;
        };
        plain.push_str(&rest[..idx]);
        let after = &rest[idx + marker.open().len()..];
        let Some(close) = marker.find_close(after) else {
            // 没有配对：标记符本身按普通文本保留
            plain.push_str(marker.open());
            rest = after;
            continue;
        };
        let inner = &after[..close];
        if inner.is_empty() {
            // 空标记（如 **** / ``）：整段原样保留
            plain.push_str(marker.open());
            plain.push_str(marker.open());
            rest = &after[close + marker.open().len()..];
            continue;
        }
        if !plain.is_empty() {
            spans.push(InlineSpan {
                text: std::mem::take(&mut plain),
                bold: false,
                italic: false,
                code: false,
            });
        }
        spans.push(InlineSpan {
            text: inner.to_string(),
            bold: marker == InlineMarker::Bold,
            italic: marker == InlineMarker::Italic,
            code: marker == InlineMarker::Code,
        });
        rest = &after[close + marker.open().len()..];
    }
    if !plain.is_empty() {
        spans.push(InlineSpan {
            text: plain,
            bold: false,
            italic: false,
            code: false,
        });
    }
    spans
}

/// 行内片段渲染：单个 StyledText + 按片段高亮（粗体 / 斜体 / 行内代码底色）。
fn inline_text(spans: &[InlineSpan]) -> StyledText {
    let mut text = String::new();
    let mut highlights: Vec<(std::ops::Range<usize>, HighlightStyle)> = Vec::new();
    let mut code_ranges: Vec<(std::ops::Range<usize>, SharedString)> = Vec::new();
    for span in spans {
        let start = text.len();
        text.push_str(&span.text);
        let end = text.len();
        if start == end {
            continue;
        }
        if span.bold {
            highlights.push((
                start..end,
                HighlightStyle {
                    font_weight: Some(FontWeight::SEMIBOLD),
                    ..Default::default()
                },
            ));
        }
        if span.italic {
            highlights.push((
                start..end,
                HighlightStyle {
                    font_style: Some(FontStyle::Italic),
                    ..Default::default()
                },
            ));
        }
        if span.code {
            highlights.push((
                start..end,
                HighlightStyle {
                    color: Some(color(ACCENT).into()),
                    background_color: Some(alpha(BORDER, 0.4).into()),
                    ..Default::default()
                },
            ));
            code_ranges.push((start..end, SharedString::from(mono_family())));
        }
    }
    StyledText::new(text)
        .with_highlights(highlights)
        .with_font_family_overrides(code_ranges)
}

fn heading(level: usize, text: &str) -> Div {
    let (size, weight) = match level {
        1 => (px(17.), FontWeight::SEMIBOLD),
        2 => (px(14.), FontWeight::MEDIUM),
        _ => (px(12.5), FontWeight::MEDIUM),
    };
    div()
        .mt(px(if level == 1 { 6. } else { 4. }))
        .text_size(size)
        .font_weight(weight)
        .text_color(widgets::text_color(TEXT))
        .child(text.to_string())
}

fn paragraph(text: &str) -> Div {
    div()
        .text_size(px(12.5))
        .text_color(widgets::text_color(TEXT))
        .child(inline_text(&parse_inline(text)))
}

fn code_block(lines: &[&str]) -> Div {
    let mut body = div()
        .flex()
        .flex_col()
        .my(px(4.))
        .py(px(8.))
        .px(px(10.))
        .rounded(px(6.))
        .bg(color(CARD))
        .border_1()
        .border_color(color(BORDER))
        .font_family(mono_family());
    for line in lines {
        body = body.child(
            div()
                .min_h(px(14.))
                .text_size(px(11.))
                .text_color(widgets::text_color(TEXT))
                .child(line.to_string()),
        );
    }
    body
}

fn quote_block(lines: &[String]) -> Div {
    let mut body = div()
        .my(px(4.))
        .py(px(6.))
        .pl(px(10.))
        .border_l_2()
        .border_color(color(ACCENT))
        .flex()
        .flex_col()
        .gap(px(3.));
    for line in lines {
        body = body.child(
            div()
                .text_size(px(12.))
                .text_color(widgets::text_color(MUTED))
                .child(inline_text(&parse_inline(line))),
        );
    }
    body
}

fn list_block(items: &[String], ordered: bool) -> Div {
    let mut body = div().my(px(3.)).pl(px(4.)).flex().flex_col().gap(px(2.));
    for (index, item) in items.iter().enumerate() {
        let marker = if ordered {
            format!("{}.", index + 1)
        } else {
            "·".to_string()
        };
        body = body.child(
            div()
                .flex()
                .items_start()
                .gap(px(6.))
                .child(
                    div()
                        .min_w(px(14.))
                        .text_size(px(12.5))
                        .text_color(widgets::text_color(MUTED))
                        .child(marker),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .text_size(px(12.5))
                        .text_color(widgets::text_color(TEXT))
                        .child(inline_text(&parse_inline(item))),
                ),
        );
    }
    body
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 拼回去标记后的正文，校验解析不丢内容。
    fn plain_text(spans: &[InlineSpan]) -> String {
        spans.iter().map(|s| s.text.as_str()).collect()
    }

    #[test]
    fn inline_marks_parse_into_spans() {
        let spans = parse_inline("plain **bold** tail");
        assert_eq!(spans.len(), 3);
        assert!(spans[0].text == "plain " && !spans[0].bold);
        assert!(spans[1].text == "bold" && spans[1].bold);
        assert!(spans[2].text == " tail" && !spans[2].bold);

        let spans = parse_inline("*i* x");
        assert!(spans.iter().any(|s| s.text == "i" && s.italic && !s.bold));

        let spans = parse_inline("use `code` here");
        assert!(spans.iter().any(|s| s.text == "code" && s.code));
        assert_eq!(plain_text(&spans), "use code here");
    }

    #[test]
    fn unclosed_marks_stay_literal() {
        for src in ["3*4=12", "`code", "****", "*_x_", "a * b c"] {
            let spans = parse_inline(src);
            assert_eq!(plain_text(&spans), src, "src = {src}");
            assert!(spans.iter().all(|s| !s.bold && !s.italic && !s.code));
        }
    }

    #[test]
    fn bold_takes_priority_over_italic() {
        // ** 同位时按粗体处理而不是两个斜体
        let spans = parse_inline("**b**");
        assert_eq!(spans.len(), 1);
        assert!(spans[0].bold && !spans[0].italic);
    }

    #[test]
    fn marker_without_pair_keeps_text() {
        // 粗体开标记无配对：** 按字面保留，后续文本继续正常解析
        let spans = parse_inline("**a *i*");
        assert_eq!(plain_text(&spans), "**a i");
    }
}
