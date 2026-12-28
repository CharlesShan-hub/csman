//! 设置 · AI 助手：服务商、模型名、自定义地址与 API key。
//!
//! provider 即点即存；模型 / 地址走「保存」；key 只进系统凭据库，
//! 输入框不回填明文，保存后立即清空。

use gpui::{Context, Div, FontWeight, ParentElement, Styled, div, prelude::*, px};

use super::{card, page, section_label, tool};
use crate::app::{ConfirmKind, CsmanApp, Overlay};
use crate::infra::ai::{AiConfig, PROVIDERS};
use crate::infra::i18n::t;
use crate::theme::{ACCENT, BORDER, DANGER, MUTED, SELECTED, color};
use crate::ui::widgets;

pub fn render(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) -> Div {
    app.ensure_ai_settings_inputs(cx);
    let cfg = AiConfig::from_config(&app.config);

    let mut root = page(t("settings.ai.title"), t("settings.ai.subtitle"));

    // 配置列表：可保存多套服务商 / 模型 / key，随时切换
    let profiles = app.config.effective_ai_profiles();
    let active_id = app.config.active_ai_profile().id;
    let active_index = profiles
        .iter()
        .position(|profile| profile.id == active_id)
        .unwrap_or(0);
    let mut profile_chips = div().flex().flex_wrap().items_center().gap(px(6.));
    for (index, profile) in profiles.iter().enumerate() {
        let selected = profile.id == active_id;
        let label = CsmanApp::ai_profile_name(profile);
        let mut chip = div()
            .id(("ai-profile", widgets::hash_id("ai-profile", &profile.id)))
            .h(px(26.))
            .px(px(12.))
            .flex()
            .items_center()
            .rounded(px(8.))
            .border_1()
            .border_color(color(if selected { ACCENT } else { BORDER }))
            .cursor_pointer()
            .hover(|style| style.bg(color(crate::theme::CARD_HOVER)))
            .text_size(px(12.))
            .font_weight(if selected {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::NORMAL
            })
            .text_color(widgets::text_color(if selected { ACCENT } else { MUTED }))
            .child(label)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.switch_ai_profile(index, cx);
            }));
        if selected {
            chip = chip.bg(color(SELECTED));
        }
        profile_chips = profile_chips.child(chip);
    }
    profile_chips = profile_chips.child(
        widgets::pill_button("ai-profile-new", t("settings.ai.profile_new"), false).on_click(
            cx.listener(|this, _, _, cx| {
                this.create_ai_profile(cx);
            }),
        ),
    );
    let delete_button = (profiles.len() > 1).then(|| {
        widgets::pill_button("ai-profile-delete", t("settings.ai.profile_delete"), false).on_click(
            cx.listener(move |this, _, _, cx| {
                this.open_overlay(Overlay::Confirm(ConfirmKind::AiDeleteProfile(active_index)));
                cx.notify();
            }),
        )
    });
    let mut profile_footer = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(div().flex_1().min_w(px(0.)).child(hint_line(t("settings.ai.profiles_hint"))));
    if let Some(button) = delete_button {
        profile_footer = profile_footer.child(button);
    }
    root = root.child(
        card()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(section_label(t("settings.ai.profiles")))
            .child(profile_chips)
            .child(profile_footer),
    );

    // 服务商（即点即存）
    root = root.child(
        card()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(section_label(t("settings.ai.provider")))
            .child(provider_row(&cfg, cx))
            .child(hint_line(t("settings.ai.provider_hint"))),
    );

    // 配置名、模型名与自定义地址
    let (name_input, model_input, base_url_input) = app
        .ai_settings_inputs
        .as_ref()
        .map(|inputs| {
            (
                inputs.name.clone(),
                inputs.model.clone(),
                inputs.base_url.clone(),
            )
        })
        .expect("ai settings inputs ensured");
    root = root.child(
        card()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(section_label(t("settings.ai.profile_name")))
            .child(div().child(name_input))
            .child(section_label(t("settings.ai.model")))
            .child(div().child(model_input))
            .child(section_label(t("settings.ai.base_url")))
            .child(div().child(base_url_input))
            .child(hint_line(t("settings.ai.model_hint")))
            .child(
                widgets::pill_button("ai-save-model", t("common.save"), true).on_click(
                    cx.listener(|this, _, _, cx| {
                        this.save_ai_model_settings(cx);
                        cx.notify();
                    }),
                ),
            ),
    );

    // API key：只进系统凭据库
    let has_key = app
        .ai_settings_inputs
        .as_ref()
        .map(|inputs| inputs.has_key)
        .unwrap_or(false);
    let key_input = app
        .ai_settings_inputs
        .as_ref()
        .map(|inputs| inputs.key.clone())
        .expect("ai settings inputs ensured");
    root = root.child(
        card()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(section_label(t("settings.ai.api_key")))
                    .child(widgets::pill(
                        t(if has_key {
                            "settings.ai.key_saved_label"
                        } else {
                            "settings.ai.key_missing_label"
                        }),
                        if has_key { ACCENT } else { MUTED },
                        SELECTED,
                    )),
            )
            .child(div().child(key_input))
            .child(hint_line(t("settings.ai.key_hint")))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        widgets::pill_button("ai-save-key", t("settings.ai.key_save"), true)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.save_ai_key(cx);
                                cx.notify();
                            })),
                    )
                    .when(has_key, |row| {
                        row.child(
                            widgets::pill_button(
                                "ai-clear-key",
                                t("settings.ai.key_remove"),
                                false,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.clear_ai_key(cx);
                                cx.notify();
                            })),
                        )
                    })
                    .child(
                        widgets::pill_button("ai-probe", t("settings.ai.probe"), false).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.test_ai_connection(cx);
                                cx.notify();
                            }),
                        ),
                    ),
            )
            // 探测状态：测试中 / 成功 / 失败（错误信息已在 infra 层脱敏）
            .when(app.ai_probe.running, |card| {
                card.child(hint_line(t("settings.ai.probe_running")))
            })
            .when_some(app.ai_probe.result.clone(), |card, result| {
                let (ok, text) = result;
                let mut line = div().flex().items_start().gap(px(4.));
                line = line.child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .text_size(px(11.))
                        .text_color(widgets::text_color(if ok { ACCENT } else { DANGER }))
                        .child(text.clone()),
                );
                if !ok {
                    line = line.child(tool("copy", false).id("ai-probe-copy").on_click(
                        cx.listener(move |this, _, _, cx| {
                            crate::actions::copy_text(cx, &text);
                            this.show_toast(true, t("common.copied"), cx);
                        }),
                    ));
                }
                card.child(line)
            }),
    );
    root
}

fn provider_row(cfg: &AiConfig, cx: &mut Context<CsmanApp>) -> Div {
    let mut row = div().flex().flex_wrap().gap(px(6.));
    for provider in PROVIDERS {
        let selected = cfg.provider == *provider;
        let mut chip = div()
            .id(("ai-provider", widgets::hash_id("ai-provider", provider)))
            .h(px(26.))
            .px(px(12.))
            .flex()
            .items_center()
            .rounded(px(8.))
            .border_1()
            .border_color(color(if selected { ACCENT } else { BORDER }))
            .cursor_pointer()
            .hover(|style| style.bg(color(crate::theme::CARD_HOVER)))
            .text_size(px(12.))
            .font_weight(if selected {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::NORMAL
            })
            .text_color(widgets::text_color(if selected { ACCENT } else { MUTED }))
            .child((*provider).to_string())
            .on_click(cx.listener(move |this, _, _, cx| {
                this.set_ai_provider(provider, cx);
            }));
        if selected {
            chip = chip.bg(color(SELECTED));
        }
        row = row.child(chip);
    }
    row
}

fn hint_line(text: &str) -> Div {
    div()
        .text_size(px(11.))
        .text_color(widgets::text_color(MUTED))
        .child(text.to_string())
}
