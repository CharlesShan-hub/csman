//! 通用小部件：文字、胶囊、头像、图标按钮、复选框、搜索框、卡片与品牌横幅。

use gpui::{
    Context, Div, FontWeight, Hsla, ParentElement, SharedString, Styled, Window, div, img,
    linear_color_stop, linear_gradient, prelude::*, px, svg,
};

use crate::infra::i18n::t;
use crate::theme::{
    self, ACCENT, BG, BORDER, CARD, CARD_HOVER, DANGER, DANGER_SOFT, MUTED, ON_ACCENT, TEXT,
    ThemeColor, alpha, avatar_color, color, hsla, readable_on,
};

pub fn text_color(value: impl Into<u32>) -> Hsla {
    color(value).into()
}

/// 把前缀与任意可哈希值组合成稳定的 ElementId（GPUI 只接受 &str 或单一数字）。
pub fn hash_id<T: std::hash::Hash + ?Sized>(prefix: &str, value: &T) -> u64 {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    (prefix, value).hash(&mut hasher);
    hasher.finish()
}

/// 行尾的六点拖拽把手（拖拽排序通用：行内操作页、分组页）。
pub fn drag_handle() -> Div {
    let dot = || {
        div()
            .w(px(3.))
            .h(px(3.))
            .rounded(px(99.))
            .bg(alpha(MUTED, 0.7))
    };
    div()
        .w(px(16.))
        .h(px(22.))
        .flex_shrink_0()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(2.))
        .child(div().flex().gap(px(2.)).child(dot()).child(dot()))
        .child(div().flex().gap(px(2.)).child(dot()).child(dot()))
        .child(div().flex().gap(px(2.)).child(dot()).child(dot()))
}

/// 跟随鼠标的拖拽预览卡片；拖拽行用 `.on_drag(.., |drag, _, _, cx| cx.new(|_| DragGhost { .. }))` 挂上。
pub struct DragGhost {
    pub label: SharedString,
}

impl Render for DragGhost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .h(px(30.))
            .px(px(12.))
            .flex()
            .items_center()
            .rounded(px(8.))
            .border_1()
            .border_color(alpha(ACCENT, 0.5))
            .bg(color(CARD))
            .text_size(px(12.))
            .text_color(text_color(TEXT))
            .child(self.label.clone())
    }
}

pub fn muted(text: impl Into<String>) -> Div {
    div()
        .text_size(px(12.))
        .text_color(text_color(MUTED))
        .child(text.into())
}

pub fn pill(text: impl Into<String>, fg: impl Into<u32>, bg: impl Into<u32>) -> Div {
    div()
        .h(px(19.))
        .px(px(7.))
        .flex()
        .items_center()
        .rounded(px(99.))
        .bg(color(bg))
        .text_size(px(10.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(text_color(fg))
        .child(text.into())
}

pub fn icon(name: &str, size: f32, opacity: f32) -> Div {
    div()
        .w(px(size))
        .h(px(size))
        .flex_shrink_0()
        .opacity(opacity)
        .child(
            svg()
                .path(theme::icon_asset(name))
                .w(px(size))
                .h(px(size))
                .text_color(text_color(TEXT)),
        )
}

/// 指定主题色的图标（toast 等需要按级别着色的场景）。
pub fn icon_tinted(name: &str, size: f32, opacity: f32, tint: ThemeColor) -> Div {
    div()
        .w(px(size))
        .h(px(size))
        .flex_shrink_0()
        .opacity(opacity)
        .child(
            svg()
                .path(theme::icon_asset(name))
                .w(px(size))
                .h(px(size))
                .text_color(text_color(tint)),
        )
}

pub fn logo(name: &str, size: f32) -> Div {
    div()
        .w(px(size))
        .h(px(size))
        .flex_shrink_0()
        .child(img(format!("logos/png/{name}.png")).w(px(size)).h(px(size)))
}

/// 22px 项目头像；有图标时显示图标，否则显示首字母。
pub fn avatar(name: &str, icon_name: &str, color_hex: &str, size: f32) -> Div {
    let bg_value = theme::parse_hex(color_hex).unwrap_or_else(|| avatar_color(name));
    let ink = readable_on(bg_value);
    let mut el = div()
        .w(px(size))
        .h(px(size))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(7.))
        .bg(color(bg_value))
        .text_size(px(size * 0.45))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(text_color(ink));
    if icon_name.trim().is_empty() {
        let letter = name
            .chars()
            .next()
            .map(|c| c.to_string())
            .unwrap_or_default();
        el = el.child(letter);
    } else {
        el = el.child(icon(icon_name, size * 0.6, 1.0));
    }
    el
}

/// 26×24 小号图标按钮。
pub fn small_button(icon_name: &str, danger: bool) -> Div {
    let fg = if danger { DANGER } else { MUTED };
    let hover = if danger { DANGER_SOFT } else { CARD_HOVER };
    div()
        .w(px(26.))
        .h(px(24.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(7.))
        .cursor_pointer()
        .hover(move |style| style.bg(color(hover)))
        .child(icon(icon_name, 13., if danger { 0.9 } else { 0.75 }))
        .when(danger, |el| el.text_color(text_color(fg)))
}

pub fn checkbox(checked: bool) -> Div {
    let base = div()
        .w(px(16.))
        .h(px(16.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(4.))
        .border_1()
        .text_size(px(11.))
        .font_weight(FontWeight::BOLD);
    if checked {
        base.bg(color(ACCENT))
            .border_color(color(ACCENT))
            .text_color(text_color(ON_ACCENT))
            .child("✓")
    } else {
        base.border_color(color(BORDER)).bg(color(BG))
    }
}

/// 主操作按钮（描边 pill）：accent = true 时用强调色文字与描边，false 走普通色。
/// 事件由调用方 `.on_click(cx.listener(...))` 绑定。
pub fn pill_button(id: &'static str, label: &str, accent: bool) -> gpui::Stateful<Div> {
    let fg = if accent { ACCENT } else { TEXT };
    div()
        .id(id)
        .h(px(30.))
        .px(px(14.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.))
        .border_1()
        .border_color(color(if accent { ACCENT } else { BORDER }))
        .cursor_pointer()
        .hover(|style| style.bg(color(CARD_HOVER)))
        .text_size(px(12.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(text_color(fg))
        .child(label.to_string())
}

pub fn field_label(text: impl Into<String>) -> Div {
    div()
        .mb(px(5.))
        .text_size(px(12.))
        .text_color(text_color(MUTED))
        .child(text.into())
}

pub fn field_value(value: impl Into<String>) -> Div {
    div()
        .min_h(px(34.))
        .px(px(10.))
        .py(px(7.))
        .flex()
        .items_center()
        .rounded(px(8.))
        .border_1()
        .border_color(color(BORDER))
        .bg(color(CARD))
        .text_size(px(12.))
        .text_color(text_color(TEXT))
        .child(value.into())
}

pub fn primary_button(text: impl Into<String>) -> Div {
    div()
        .h(px(32.))
        .px(px(14.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.))
        .bg(color(ACCENT))
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(text_color(ON_ACCENT))
        .cursor_pointer()
        .child(text.into())
}

pub fn section_title(icon_name: &'static str, title: &str, count: usize) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(7.))
        .child(icon(icon_name, 14., 0.8))
        .child(
            div()
                .text_size(px(14.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(text_color(TEXT))
                .child(title.to_string()),
        )
        .child(muted(count.to_string()))
}

/// 品牌横幅：渐变底 + 白色猫头 + 版本胶囊。
pub fn banner(logo_name: &str, theme_name: &str, width: f32, height: f32, version: &str) -> Div {
    let colors = theme::banner_colors(theme_name);
    div()
        .w(px(width))
        .h(px(height))
        .flex_shrink_0()
        .relative()
        .overflow_hidden()
        .rounded(px(14.))
        .border_1()
        .border_color(alpha(colors.border, colors.border_alpha))
        .bg(linear_gradient(
            135.,
            linear_color_stop(hsla(colors.top), 0.),
            linear_color_stop(hsla(colors.bottom), 1.),
        ))
        .child(
            div()
                .h_full()
                .flex()
                .items_center()
                .gap(px(16.))
                .px(px(18.))
                .child(
                    div()
                        .size(px(64.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(14.))
                        .bg(color(colors.chip))
                        .child(logo(logo_name, 50.)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .child(
                            div()
                                .text_size(px(24.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(text_color(colors.text))
                                .child("csman"),
                        )
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(text_color(colors.sub))
                                .child(t("widgets.banner_tagline")),
                        ),
                ),
        )
        .child(
            div()
                .absolute()
                .top(px(14.))
                .right(px(14.))
                .px(px(8.))
                .h(px(20.))
                .flex()
                .items_center()
                .rounded(px(99.))
                .bg(color(colors.pill))
                .text_size(px(10.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(text_color(colors.pill_text))
                .child(version.to_string()),
        )
}
