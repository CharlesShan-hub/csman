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

/// 剪贴板读回比对前的归一化：对齐 GPUI 写 / 读剪贴板时的平台转换
/// （NUL 变成空格、CRLF 统一为 LF），避免把平台格式差异误判成复制失败。
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn normalize_clipboard_text(text: &str) -> String {
    text.replace('\0', " ").replace("\r\n", "\n")
}

/// 写入剪贴板并读回校验，失败时重试；返回是否确认写入成功。
///
/// GPUI 在 Windows 上写剪贴板时若 `OpenClipboard` 失败（如被其他程序临时占用）
/// 只记日志不报错，因此必须读回比对，避免界面提示「已复制」但剪贴板仍是旧内容。
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn copy_with_verify<F, S>(expected: &str, attempts: u32, mut attempt: F, mut wait: S) -> bool
where
    F: FnMut(&str) -> Option<String>,
    S: FnMut(),
{
    let want = normalize_clipboard_text(expected);
    let total = attempts.max(1);
    for i in 0..total {
        let actual = attempt(expected).unwrap_or_default();
        if normalize_clipboard_text(&actual) == want {
            return true;
        }
        if i + 1 < total {
            wait();
        }
    }
    false
}

/// 写入系统剪贴板并读回校验；返回是否确认写入成功。
pub fn copy_text(cx: &mut Context<CsmanApp>, text: &str) -> bool {
    #[cfg(target_os = "windows")]
    {
        const ATTEMPTS: u32 = 4;
        copy_with_verify(
            text,
            ATTEMPTS,
            |value| {
                cx.write_to_clipboard(ClipboardItem::new_string(value.to_string()));
                cx.read_from_clipboard().and_then(|item| item.text())
            },
            || std::thread::sleep(std::time::Duration::from_millis(8)),
        )
    }
    #[cfg(not(target_os = "windows"))]
    {
        cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()));
        true
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn clipboard_verify_handles_platform_line_endings_and_nul() {
        let content = "第一段\n\n```rust\nfn main() {}\n```\n\n最后一行";
        let expected = format!("a\0b\n{content}");
        let read_back = expected.replace('\0', " ").replace('\n', "\r\n");
        let ok = copy_with_verify(
            &expected,
            1,
            |_| Some(read_back.clone()),
            || panic!("成功时不应重试"),
        );
        assert!(ok);
    }

    #[test]
    fn clipboard_verify_rejects_truncated_content_after_fence() {
        let content = "第一段\n\n```bash\necho hello\n```\n\n```bash\necho world\n```\n结束后还要继续\n最后一行";
        let partial = "第一段\n\n```bash\necho hello\n```";
        let ok = copy_with_verify(content, 1, |_| Some(partial.to_string()), || {});
        assert!(!ok);
    }

    #[test]
    fn clipboard_verify_retries_until_content_written() {
        let content = "```\n围栏内容\n```\n围栏后的完整内容";
        let reads = [
            Some("旧剪贴板里的前几行".to_string()),
            None,
            Some(content.replace('\n', "\r\n")),
        ];
        let index = Cell::new(0usize);
        let waits = Cell::new(0u32);
        let ok = copy_with_verify(
            content,
            4,
            |_| {
                let value = reads.get(index.get()).cloned().unwrap_or(None);
                index.set(index.get() + 1);
                value
            },
            || waits.set(waits.get() + 1),
        );
        assert!(ok);
        assert_eq!(index.get(), 3);
        assert_eq!(waits.get(), 2);
    }

    #[test]
    fn clipboard_verify_reports_failure_after_all_attempts() {
        let content = "完整回答";
        let calls = Cell::new(0u32);
        let waits = Cell::new(0u32);
        let ok = copy_with_verify(
            content,
            4,
            |_| {
                calls.set(calls.get() + 1);
                Some("旧内容".to_string())
            },
            || waits.set(waits.get() + 1),
        );
        assert!(!ok);
        assert_eq!(calls.get(), 4);
        assert_eq!(waits.get(), 3);
    }
}
