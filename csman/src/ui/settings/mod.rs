//! 设置面板外壳：左侧分组导航 + 可滚动内容区。
//!
//! 导航为「块状导航」：组标题统一左对齐，子项相对标题右缩进表达层级；
//! hover / 选中高亮都是不贴边的内缩圆角块；组头点击展开 / 收起时子项
//! 高度平滑过渡、箭头旋转过渡，列表超高时在侧栏内部滚动。

mod pages;

use std::time::Duration;

use gpui::{
    Animation, AnimationExt, Context, Div, FontWeight, ParentElement, Stateful, Styled,
    Transformation, div, ease_in_out, prelude::*, px, radians, svg,
};

use crate::app::{CsmanApp, SETTINGS_GROUPS, SETTINGS_PAGES};
use crate::infra::i18n::t;
use crate::theme;
use crate::theme::{
    ACCENT, BG, BORDER, CARD_HOVER, DANGER, MUTED, SELECTED, SIDEBAR, TEXT, alpha, color,
};
use crate::ui::widgets;

const PAGE_ICONS: [&str; 11] = [
    "cable",
    "square-code",
    "layers",
    "folder",
    "palette",
    "heart",
    "terminal",
    "package",
    "database",
    "sparkles",
    "info",
];

/// 侧栏页面标题键，按 `SETTINGS_PAGES` 下标排列（与各页标题复用同键）。
const PAGE_TITLE_KEYS: [&str; 11] = [
    "settings.connections.title",
    "settings.editors.title",
    "settings.row_actions.title",
    "settings.groups.title",
    "settings.appearance.title",
    "settings.nav.page_icon",
    "settings.nav.page_command",
    "settings.backup.title",
    "settings.storage.title",
    "settings.ai.title",
    "settings.nav.page_about",
];

/// 侧栏分组标题键，按 `SETTINGS_GROUPS` 顺序排列。
const GROUP_TITLE_KEYS: [&str; 3] = [
    "settings.nav.group_project",
    "settings.nav.group_appearance",
    "settings.nav.group_app",
];

/// 组内子项的行高 / 行距 / 顶部留白：展开高度按此估算，收展动画按它平滑过渡。
const NAV_ITEM_H: f32 = 28.;
const NAV_ITEM_GAP: f32 = 2.;
const NAV_ITEMS_TOP: f32 = 2.;
/// 箭头从「向下」（展开）转到「向右」（收起）的角度；gpui 旋转顺时针为正。
const CHEVRON_COLLAPSE_ANGLE: f32 = -std::f32::consts::FRAC_PI_2;

pub fn render(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> Div {
    let active = app.settings.as_ref().map(|state| state.active).unwrap_or(0);

    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(color(BG))
        .child(
            div()
                .w(px(780.))
                .h(px(660.))
                .flex()
                .flex_col()
                .rounded(px(14.))
                .border_1()
                .border_color(alpha(ACCENT, 0.18))
                .overflow_hidden()
                .bg(color(BG))
                .child(
                    div()
                        .flex_1()
                        .min_h(px(0.))
                        .flex()
                        .child(nav(app, active, cx))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .h_full()
                                .pl(px(14.))
                                .pr(px(10.))
                                .pt(px(10.))
                                .child(
                                    div()
                                        .id("settings-scroll")
                                        .size_full()
                                        .overflow_y_scroll()
                                        .pb(px(14.))
                                        .child(pages::render(active, app, cx)),
                                ),
                        ),
                )
                // 面板是覆盖层，主窗口状态栏被盖住：面板内的保存类操作写
                // status，由底部状态条承接反馈
                .child(status_line(app)),
        )
}

/// 设置面板底部状态条：与主窗口状态栏同一数据源（`status` / `error`）。
fn status_line(app: &CsmanApp) -> Div {
    let error = app.error.is_some();
    div()
        .h(px(26.))
        .flex_shrink_0()
        .pl(px(14.))
        .pr(px(14.))
        .flex()
        .items_center()
        .border_t_1()
        .border_color(color(BORDER))
        .bg(color(SIDEBAR))
        .child(
            div()
                .w(px(8.))
                .h(px(8.))
                .flex_shrink_0()
                .mr(px(5.))
                .rounded(px(99.))
                .bg(color(if error { DANGER } else { MUTED })),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .truncate()
                .text_size(px(11.))
                .text_color(widgets::text_color(if error { DANGER } else { MUTED }))
                .child(app.status.clone()),
        )
}

fn nav(app: &mut CsmanApp, active: usize, cx: &mut Context<CsmanApp>) -> Div {
    let mut list = div().flex().flex_col().px(px(10.)).pt(px(6.)).pb(px(10.));
    // 按类别分组：组头点击展开 / 收起（会话内记忆）；收起时子项仍渲染在
    // 高度为 0 的裁剪块里，配合高度动画做出平滑收拢的观感
    for (group_index, (name, pages)) in SETTINGS_GROUPS.iter().enumerate() {
        let collapsed = app.settings_nav_collapsed.contains(*name);
        let group_name = GROUP_TITLE_KEYS
            .get(group_index)
            .map(|key| t(key))
            .unwrap_or(*name);
        let items_height = nav_items_height(pages.len());
        // 组间间距明显大于组内行距；第一个组贴着标题区
        list = list.child(
            div()
                .mt(px(if group_index == 0 { 2. } else { 10. }))
                .flex()
                .flex_col()
                .child(
                    div()
                        .id(("settings-nav-group", group_index))
                        .h(px(26.))
                        .px(px(9.))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .rounded(px(7.))
                        .cursor_pointer()
                        .hover(|style| style.bg(color(CARD_HOVER)))
                        .child(nav_chevron(group_index, collapsed))
                        .child(
                            div()
                                .truncate()
                                .text_size(px(10.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(alpha(MUTED, 0.85))
                                .child(group_name),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.toggle_settings_group(name);
                            cx.notify();
                        })),
                )
                .child(
                    nav_items(pages, active, cx)
                        .ml(px(10.))
                        // 动画 id 带上收起状态：切换时元素重挂载、动画从头播，
                        // 展开从 0 撑到全高，收起从全高收到 0
                        .with_animation(
                            ("settings-nav-items", group_index * 2 + collapsed as usize),
                            Animation::new(Duration::from_millis(200)).with_easing(ease_in_out),
                            move |block, delta| {
                                let progress = if collapsed { 1. - delta } else { delta };
                                block.h(px(items_height * progress))
                            },
                        ),
                ),
        );
    }

    div()
        .w(px(150.))
        .h_full()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .bg(color(SIDEBAR))
        .child(
            div()
                .px(px(12.))
                .pt(px(14.))
                .pb(px(6.))
                .flex()
                .items_center()
                .gap(px(6.))
                .child(
                    div()
                        .text_size(px(14.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(widgets::text_color(TEXT))
                        .child(t("settings.title")),
                ),
        )
        // 子项很多时侧栏内部滚动，不撑开弹窗外框
        .child(
            div()
                .id("settings-nav-scroll")
                .flex_1()
                .min_h(px(0.))
                .overflow_y_scroll()
                .child(list),
        )
        .child(
            div()
                .px(px(10.))
                .pt(px(8.))
                .pb(px(12.))
                .flex()
                .flex_col()
                .child(
                    div()
                        .id("settings-close")
                        .h(px(32.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(8.))
                        .border_1()
                        .border_color(color(BORDER))
                        .cursor_pointer()
                        .hover(|style| style.bg(color(CARD_HOVER)))
                        .text_size(px(12.))
                        .text_color(widgets::text_color(TEXT))
                        .child(t("common.close"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.close_settings();
                            cx.notify();
                        })),
                ),
        )
}

/// 组头的展开 / 收起箭头：同一个 chevron-down 图标按角度旋转，
/// 收起转到 -90°（朝右）、展开转回 0°（朝下），切换带过渡。
fn nav_chevron(group_index: usize, collapsed: bool) -> impl IntoElement {
    let bit = collapsed as usize;
    svg()
        .path(theme::icon_asset("chevron-down"))
        .w(px(12.))
        .h(px(12.))
        .flex_shrink_0()
        .text_color(widgets::text_color(TEXT))
        .opacity(0.4)
        .with_animation(
            ("settings-nav-chevron", group_index * 2 + bit),
            Animation::new(Duration::from_millis(160)).with_easing(ease_in_out),
            move |icon, delta| {
                let turn = if collapsed { delta } else { 1. - delta };
                icon.with_transformation(Transformation::rotate(radians(
                    CHEVRON_COLLAPSE_ANGLE * turn,
                )))
            },
        )
}

/// 组内子项列表：外包一层 overflow_hidden，高度由外层动画控制。
fn nav_items(pages: &[usize], active: usize, cx: &mut Context<CsmanApp>) -> Div {
    let mut inner = div()
        .flex()
        .flex_col()
        .pt(px(NAV_ITEMS_TOP))
        .gap(px(NAV_ITEM_GAP));
    for &page in pages.iter() {
        inner = inner.child(nav_row(page, active, cx));
    }
    div().overflow_hidden().child(inner)
}

/// 组内子块展开后的总高度：顶部留白 + n 行 + 行间 gap，与布局常量严格一致。
fn nav_items_height(count: usize) -> f32 {
    NAV_ITEMS_TOP + count as f32 * NAV_ITEM_H + count.saturating_sub(1) as f32 * NAV_ITEM_GAP
}

/// 单个设置页面导航行：图标 + 文字的圆角块；选中为背景色块 + 提亮文字，无边框。
fn nav_row(page: usize, active: usize, cx: &mut Context<CsmanApp>) -> Stateful<Div> {
    let selected = page == active;
    let mut item = div()
        .id(("settings-nav", page))
        .h(px(NAV_ITEM_H))
        .px(px(9.))
        .flex()
        .items_center()
        .gap(px(8.))
        .rounded(px(7.))
        .cursor_pointer()
        .hover(|style| style.bg(color(CARD_HOVER)))
        .child(widgets::icon(
            PAGE_ICONS[page],
            13.,
            if selected { 0.95 } else { 0.55 },
        ))
        .child(
            div()
                .truncate()
                .text_size(px(12.))
                .font_weight(if selected {
                    FontWeight::MEDIUM
                } else {
                    FontWeight::NORMAL
                })
                .text_color(widgets::text_color(if selected { TEXT } else { MUTED }))
                .child(
                    PAGE_TITLE_KEYS
                        .get(page)
                        .map(|key| t(key))
                        .unwrap_or(SETTINGS_PAGES[page]),
                ),
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            if let Some(state) = this.settings.as_mut() {
                state.active = page;
            }
            cx.notify();
        }));
    if selected {
        item = item.bg(color(SELECTED));
    }
    item
}
