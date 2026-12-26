//! 界面文案国际化：所有显示文案集中在 `assets/locales/<语言>.json`（扁平键值对）。
//!
//! 新增语言只需在 `assets/locales/` 放一份同格式 JSON（文件名即语言标签，如 `en-US.json`），
//! 发布构建会随 `assets/` 一起嵌入 exe；缺失的键自动回退到默认语言 `zh-CN`。
//! 代码中统一通过 [`t`] / [`tf`] 取文案，不要在渲染代码里留裸字符串。

use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

/// 默认语言（也是缺失翻译时的回退语言）。
pub const DEFAULT_LOCALE: &str = "zh-CN";

struct Locale {
    code: &'static str,
    messages: HashMap<String, &'static str>,
}

struct State {
    active: &'static Locale,
    locales: HashMap<String, &'static Locale>,
}

fn leak_str(value: &str) -> &'static str {
    Box::leak(value.to_string().into_boxed_str())
}

fn load_locale(code: &str) -> Option<&'static Locale> {
    let bytes = crate::infra::bundled::asset(&format!("locales/{code}.json"))?;
    let value: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    let object = value.as_object()?;
    let mut messages = HashMap::with_capacity(object.len());
    for (key, value) in object {
        if let Some(text) = value.as_str() {
            messages.insert(key.clone(), leak_str(text));
        }
    }
    Some(Box::leak(Box::new(Locale {
        code: leak_str(code),
        messages,
    })))
}

fn state() -> &'static RwLock<State> {
    static STATE: OnceLock<RwLock<State>> = OnceLock::new();
    STATE.get_or_init(|| {
        let mut locales: HashMap<String, &'static Locale> = HashMap::new();
        for file in crate::infra::bundled::asset_list("locales") {
            if let Some(code) = file.strip_suffix(".json")
                && !locales.contains_key(code)
                && let Some(locale) = load_locale(code)
            {
                locales.insert(code.to_string(), locale);
            }
        }
        let default_locale = locales
            .get(DEFAULT_LOCALE)
            .copied()
            .or_else(|| locales.values().next().copied())
            .unwrap_or_else(|| {
                Box::leak(Box::new(Locale {
                    code: DEFAULT_LOCALE,
                    messages: HashMap::new(),
                }))
            });
        locales
            .entry(DEFAULT_LOCALE.to_string())
            .or_insert(default_locale);
        RwLock::new(State {
            active: default_locale,
            locales,
        })
    })
}

/// 查一条文案；当前语言缺失该键时回退默认语言，仍缺失则返回键名本身。
pub fn t(key: &'static str) -> &'static str {
    let state = state().read().unwrap();
    if let Some(text) = state.active.messages.get(key) {
        return text;
    }
    if let Some(text) = state
        .locales
        .get(DEFAULT_LOCALE)
        .and_then(|locale| locale.messages.get(key))
    {
        return text;
    }
    key
}

/// 查一条带占位符的文案：把文案里的 `{name}` 替换成给定值。
pub fn tf(key: &'static str, args: &[(&str, &str)]) -> String {
    let mut text = t(key).to_string();
    for (name, value) in args {
        text = text.replace(&format!("{{{name}}}"), value);
    }
    text
}

/// 当前生效的语言标签。
pub fn current_locale() -> &'static str {
    state().read().unwrap().active.code
}

/// 切换界面语言（需对应语言包存在），返回是否切换成功。
pub fn set_locale(code: &str) -> bool {
    let mut state = state().write().unwrap();
    let Some(locale) = state.locales.get(code).copied() else {
        return false;
    };
    state.active = locale;
    true
}

/// 可用语言标签（按名称排序，来自 `assets/locales/*.json`）。
pub fn available_locales() -> Vec<&'static str> {
    let state = state().read().unwrap();
    let mut codes: Vec<&'static str> = state.locales.values().map(|locale| locale.code).collect();
    codes.sort_unstable();
    codes
}

/// 语言标签对应的本名（各语言包里的 `locale.native_name`，缺失时回退为标签本身）。
pub fn locale_native_name(code: &str) -> String {
    let state = state().read().unwrap();
    state
        .locales
        .get(code)
        .and_then(|locale| locale.messages.get("locale.native_name").copied())
        .unwrap_or(code)
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_locale_is_loaded() {
        assert!(available_locales().contains(&DEFAULT_LOCALE));
        assert_eq!(t("common.cancel"), "取消");
        assert_eq!(t("i18n.missing_key_probe"), "i18n.missing_key_probe");
        assert_eq!(
            tf("i18n.probe", &[("name", "csman"), ("count", "2")]),
            "i18n.probe"
        );
        assert_eq!(locale_native_name("zh-CN"), "简体中文");
        assert_eq!(locale_native_name("en-US"), "English");
        assert_eq!(locale_native_name("unknown"), "unknown");
    }

    /// 各语言包的键集合与非空值必须一致，且同一键的占位符名称相同（防止漏翻或参数错位）。
    #[test]
    fn locale_catalogs_stay_in_sync() {
        let zh = load_locale("zh-CN").expect("缺少 zh-CN 语言包");
        let en = load_locale("en-US").expect("缺少 en-US 语言包");
        let zh_keys: std::collections::BTreeSet<&String> = zh.messages.keys().collect();
        let en_keys: std::collections::BTreeSet<&String> = en.messages.keys().collect();
        assert_eq!(zh_keys, en_keys, "zh-CN 与 en-US 的键集合不一致");
        for (key, text) in &zh.messages {
            let other = en.messages[key];
            assert!(!text.trim().is_empty(), "zh-CN 文案为空：{key}");
            assert!(!other.trim().is_empty(), "en-US 文案为空：{key}");
            assert_eq!(
                placeholders(text),
                placeholders(other),
                "占位符不一致：{key}"
            );
        }
    }

    fn placeholders(text: &str) -> std::collections::BTreeSet<String> {
        let mut names = std::collections::BTreeSet::new();
        let mut rest = text;
        while let Some(start) = rest.find('{')
            && let Some(len) = rest[start + 1..].find('}')
        {
            names.insert(rest[start + 1..start + 1 + len].to_string());
            rest = &rest[start + 1 + len + 1..];
        }
        names
    }
}
