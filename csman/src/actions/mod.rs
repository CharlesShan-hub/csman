//! 资源动作：终端、编辑器、浏览器、剪贴板、SSH、隧道、脚本与 YAML 导入导出。
//!
//! 行为直接操作本地数据，不经过命令行。
//!
//! 约定：纯逻辑子模块（`export` / `import` 等）不依赖 gpui / `CsmanApp`，
//! GUI 胶水（剪贴板、浏览器、`import_yaml` 包装）留在本文件与 `row.rs`。

mod editor;
mod export;
mod health;
mod icons;
mod import;
mod row;
mod script_run;
mod ssh;
mod terminal;
mod wsl;

pub use editor::*;
pub use export::*;
pub use health::*;
pub use icons::{download_icon, search_icons};
pub use import::*;
pub use row::*;
pub use script_run::*;
pub use ssh::*;
pub use terminal::*;

use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

use gpui::{ClipboardItem, Context};

use crate::app::{CsmanApp, Overlay};
use crate::infra::i18n::{t, tf};
use crate::model::{
    self, ConfigFile, Connection, Editor, OpenTarget, Project, RecipeParam, Script, Tunnel,
};

use std::collections::BTreeMap;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;

// ---------- 剪贴板 / 浏览器 ----------

pub fn copy_text(cx: &mut Context<CsmanApp>, text: &str) {
    cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()));
}

pub fn open_folder(cx: &mut Context<CsmanApp>, path: &str) -> Result<(), String> {
    let dir = Path::new(path);
    if !dir.is_dir() {
        return Err(tf("actions.dir_not_found", &[("path", path)]));
    }
    #[cfg(windows)]
    if let Some(target) = wsl::unc_for_explorer(path) {
        // UNC（含 WSL）路径在 GPUI 后台线程的 ShellExecuteW 下可能静默失败，
        // 直接启动资源管理器并保留错误反馈。
        return Command::new("explorer.exe")
            .arg(target)
            .spawn()
            .map(|_| ())
            .map_err(|e| tf("actions.open_folder_failed", &[("error", &e.to_string())]));
    }
    cx.open_with_system(dir);
    Ok(())
}

pub fn open_url(cx: &mut Context<CsmanApp>, url: &str) -> Result<(), String> {
    if url.trim().is_empty() {
        return Err(t("actions.empty_url").into());
    }
    let url = if url.contains("://") {
        url.to_string()
    } else {
        format!("http://{url}")
    };
    cx.open_url(&url);
    Ok(())
}

// ---------- YAML 导入（GUI 薄包装） ----------

/// 解析 → 计划由 `import` 模块完成，这里只负责关菜单、刷新界面与状态文案。
pub fn import_yaml(
    app: &mut CsmanApp,
    raw: &str,
    cx: &mut Context<CsmanApp>,
) -> Result<String, String> {
    let parsed = import::parse_import(raw)?;
    let project = app.current_project().map(|p| p.name.clone());
    let plan = import::plan_import(&parsed, project.as_deref())?;
    app.close_menu();
    cx.notify();
    import::apply_import(&plan)?;
    app.reload_data();
    Ok(import::import_message(&plan))
}
