//! 极简 Markdown 渲染（备忘录正文用）：块级语法按行解析，
//! 标题 / 列表 / 代码块 / 引用 / 分割线 / 段落；行内标记 v1 原样显示。

use gpui::{div, px, Div, FontWeight, ParentElement, Styled};

use crate::theme::{alpha, color, ACCENT, BORDER, CARD, MUTED, TEXT};
use crate::ui::widgets;

fn mono_family() -> &'static str {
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
        .child(text.to_string())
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
                .child(line.clone()),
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
                        .child(item.clone()),
                ),
        );
    }
    body
}
