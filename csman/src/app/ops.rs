//! CsmanApp 的派生操作：行表单、动作顺序、终端路径、主题与外观。

use std::path::PathBuf;

use super::*;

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
                    self.status = "请选择终端 exe".into();
                    return;
                }
                let expanded = if let Some(rest) = trimmed
                    .strip_prefix("~/")
                    .or_else(|| trimmed.strip_prefix("~\\"))
                {
                    let home = std::env::var_os("USERPROFILE")
                        .or_else(|| std::env::var_os("HOME"))
                        .map(PathBuf::from)
                        .unwrap_or_else(|| PathBuf::from("."));
                    home.join(rest)
                } else {
                    PathBuf::from(trimmed)
                };
                if !expanded.is_file() {
                    self.status = format!("路径不存在：{trimmed}");
                    return;
                }
                if !expanded
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
                {
                    self.status = "请选择 .exe 文件".into();
                    return;
                }
                self.config
                    .terminal_paths
                    .insert(key.to_string(), expanded.display().to_string());
                self.status = format!("已指定 {key} 路径：{}", expanded.display());
            }
            None => {
                self.config.terminal_paths.remove(key);
                self.status = format!("已恢复自动检测：{key}");
            }
        }
        self.persist_config();
    }

    /// 把 config.yaml 写回磁盘；失败时只更新状态栏，不打断操作。
    pub fn persist_config(&mut self) {
        if let Err(err) = model::save_config(&self.config) {
            self.status = format!("保存设置失败：{err}");
        }
    }

    /// 切换主题：立即刷新全窗口颜色，并写回 config.yaml。
    pub fn apply_theme(&mut self, name: &str, mode: &str) {
        self.config.theme = Some(name.to_string());
        self.config.appearance = Some(mode.to_string());
        theme::apply(name);
        self.status = match model::save_config(&self.config) {
            Ok(()) => format!("已切换主题：{name}"),
            Err(err) => format!("主题已切换，但保存失败：{err}"),
        };
    }

    /// 设置 · 界面：打开用户自定义主题文件夹（首次会建目录并写入可改的模板）。
    pub fn open_theme_folder(&mut self, cx: &mut Context<Self>) {
        match theme::ensure_custom_themes_dir() {
            Ok(dir) => {
                self.status =
                    match crate::install::open_in_file_manager(&dir) {
                        Ok(()) => format!("已打开主题文件夹：{}", dir.display()),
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
            format!("已重新扫描主题：{} 套可选", theme::palettes().len())
        } else {
            format!("主题重扫完成：{}", warnings.join("；"))
        };
        cx.notify();
    }

    /// 切换外观模式（深色 / 浅色 / 跟随系统），主题会按模式自动归一。
    pub fn apply_appearance(&mut self, appearance: &str) {
        self.config.appearance = Some(appearance.to_string());
        let name = self.config.theme_name();
        self.config.theme = Some(name.clone());
        theme::apply(&name);
        self.status = match model::save_config(&self.config) {
            Ok(()) => format!("外观模式：{appearance} · {name}"),
            Err(err) => format!("外观已切换，但保存失败：{err}"),
        };
    }
}
