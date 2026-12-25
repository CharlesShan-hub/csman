//! CsmanApp 的派生操作：行表单、动作顺序、终端路径、主题与外观。

use std::path::PathBuf;

use super::*;
use crate::infra::i18n::{t, tf};

impl CsmanApp {
    pub fn row_form(&self, kind: &str, target: usize) -> Overlay {
        match kind {
            "connection" => Overlay::Connection(Some(target)),
            "database" => Overlay::Database(Some(target)),
            "site" => Overlay::Site(Some(target)),
            "tunnel" => Overlay::Tunnel(Some(target)),
            "secret" => Overlay::Secret(Some(target)),
            "open" => Overlay::Open(Some(target)),
            _ => Overlay::Project(self.selected),
        }
    }

    pub fn row_confirm(&self, kind: &str, target: usize) -> Overlay {
        let confirm = match kind {
            "connection" => ConfirmKind::RemoveConnection(target),
            "database" => ConfirmKind::RemoveDatabase(target),
            "site" => ConfirmKind::RemoveSite(target),
            "tunnel" => ConfirmKind::RemoveTunnel(target),
            "secret" => ConfirmKind::RemoveSecret(target),
            "open" => ConfirmKind::RemoveOpen(target),
            _ => ConfirmKind::RemoveProject,
        };
        Overlay::Confirm(confirm)
    }

    /// 把 `dragged` 拖到 `target` 之前。
    pub fn reorder_action(&mut self, kind: &str, dragged: &str, target: &str) {
        let mut ids: Vec<String> = row_actions::ordered(&self.config, kind)
            .into_iter()
            .map(|a| a.id.to_string())
            .collect();
        let Some(from) = ids.iter().position(|id| id == dragged) else {
            return;
        };
        let Some(to) = ids.iter().position(|id| id == target) else {
            return;
        };
        if from == to {
            return;
        }
        let id = ids.remove(from);
        let insert_at = if from < to { to - 1 } else { to };
        ids.insert(insert_at, id);
        self.config
            .row_action_order
            .insert(kind.to_string(), ids);
        self.persist_config();
    }

    pub fn reset_row_actions(&mut self) {
        self.config.row_actions.clear();
        self.config.row_action_order.clear();
        self.persist_config();
    }

    /// 把 `dragged` 分组拖到 `target` 之前（分组页拖拽排序），并写回 config.yaml。
    pub fn reorder_group(&mut self, dragged: &str, target: &str) {
        let mut order = self.group_order();
        let Some(from) = order.iter().position(|g| g == dragged) else {
            return;
        };
        let Some(to) = order.iter().position(|g| g == target) else {
            return;
        };
        if from == to {
            return;
        }
        let name = order.remove(from);
        let insert_at = if from < to { to - 1 } else { to };
        order.insert(insert_at, name);
        self.config.groups = order;
        self.persist_config();
    }

    /// 设置某个终端类型的自定义路径；传 None 表示恢复自动检测。
    pub fn set_terminal_path(&mut self, key: &str, path: Option<String>) {
        match path {
            Some(path) => {
                let trimmed = path.trim();
                if trimmed.is_empty() {
                    self.status = t("app.status.terminal_exe_required").into();
                    return;
                }
                let expanded = if let Some(rest) = trimmed
                    .strip_prefix("~/")
                    .or_else(|| trimmed.strip_prefix("~\\"))
                {
                    crate::model::home_dir().join(rest)
                } else {
                    PathBuf::from(trimmed)
                };
                if !expanded.is_file() {
                    self.status = tf("app.status.path_not_found", &[("path", trimmed)]);
                    return;
                }
                if !expanded
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
                {
                    self.status = t("app.status.choose_exe_file").into();
                    return;
                }
                let expanded_path = expanded.display().to_string();
                self.config
                    .terminal_paths
                    .insert(key.to_string(), expanded_path.clone());
                self.status =
                    tf("app.status.terminal_path_set", &[("key", key), ("path", &expanded_path)]);
            }
            None => {
                self.config.terminal_paths.remove(key);
                self.status = tf("app.status.terminal_path_reset", &[("key", key)]);
            }
        }
        self.persist_config();
    }

    /// 把 config.yaml 写回磁盘；失败时只更新状态栏，不打断操作。
    pub fn persist_config(&mut self) {
        if let Err(err) = model::save_config(&self.config) {
            self.status = tf("app.status.save_config_failed", &[("error", &err)]);
        }
    }

    /// 切换主题：立即刷新全窗口颜色，并写回 config.yaml。
    pub fn apply_theme(&mut self, name: &str, mode: &str) {
        self.config.theme = Some(name.to_string());
        self.config.appearance = Some(mode.to_string());
        theme::apply(name);
        let display_name = theme::palette(name).display_name();
        self.status = match model::save_config(&self.config) {
            Ok(()) => tf("app.status.theme_switched", &[("theme", display_name)]),
            Err(err) => tf("app.status.theme_save_failed", &[("error", &err)]),
        };
    }

    /// 设置 · 界面：打开用户自定义主题文件夹（首次会建目录并写入可改的模板）。
    pub fn open_theme_folder(&mut self, cx: &mut Context<Self>) {
        match theme::ensure_custom_themes_dir() {
            Ok(dir) => {
                self.status =
                    match crate::infra::install::open_in_file_manager(&dir) {
                        Ok(()) => tf(
                            "app.status.theme_folder_opened",
                            &[("path", &dir.display().to_string())],
                        ),
                        Err(err) => err,
                    };
            }
            Err(err) => self.status = err,
        }
        cx.notify();
    }

    /// 设置 · 界面：重新扫描内置与自定义主题，并重新应用当前主题（改 JSON 即看即得）。
    pub fn rescan_themes(&mut self, cx: &mut Context<Self>) {
        let warnings = theme::rescan();
        theme::apply(&self.config.theme_name());
        self.status = if warnings.is_empty() {
            tf(
                "app.status.themes_rescanned",
                &[("count", &theme::palettes().len().to_string())],
            )
        } else {
            let joined = warnings.join(t("app.ops.warning_separator"));
            tf("app.status.themes_rescan_warnings", &[("warnings", &joined)])
        };
        cx.notify();
    }

    /// 切换外观模式（深色 / 浅色 / 跟随系统），主题会按模式自动归一。
    pub fn apply_appearance(&mut self, appearance: &str) {
        self.config.appearance = Some(appearance.to_string());
        let name = self.config.theme_name();
        let display_name = theme::palette(&name).display_name();
        self.config.theme = Some(name.clone());
        theme::apply(&name);
        self.status = match model::save_config(&self.config) {
            Ok(()) => tf(
                "app.status.appearance_mode",
                &[("appearance", appearance), ("theme", display_name)],
            ),
            Err(err) => tf("app.status.appearance_save_failed", &[("error", &err)]),
        };
    }

    /// 设置 · 界面：切换界面语言，写回 config.yaml 并立即重绘。
    pub fn apply_language(&mut self, code: &str, cx: &mut Context<Self>) {
        self.config.language = Some(code.to_string());
        crate::infra::i18n::set_locale(code);
        crate::apply_window_title(self.window, cx);
        // 已创建的输入框占位提示是快照，切语言时手动刷新
        if let Some(input) = self.search_input.clone() {
            input.update(cx, |input, cx| {
                input.set_placeholder(crate::infra::i18n::t("app.search_placeholder"), cx);
            });
        }
        if let Some(input) = self.note_title_input.clone() {
            input.update(cx, |input, cx| {
                input.set_placeholder(crate::infra::i18n::t("app.note_title_placeholder"), cx);
            });
        }
        if let Some(input) = self.note_content_input.clone() {
            input.update(cx, |input, cx| {
                input.set_placeholder(crate::infra::i18n::t("app.note_content_placeholder"), cx);
            });
        }
        if let Some(input) = self.settings.as_ref().and_then(|state| state.search.clone()) {
            input.update(cx, |input, cx| {
                input.set_placeholder(crate::infra::i18n::t("settings.connections.search_placeholder"), cx);
            });
        }
        self.status = match model::save_language(code) {
            Ok(()) => crate::infra::i18n::t("app.status.language_switched").to_string(),
            Err(err) => crate::infra::i18n::tf("app.status.language_save_failed", &[("error", &err)]),
        };
        cx.notify();
    }
}
