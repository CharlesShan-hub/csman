//! 资源动作：终端、编辑器、浏览器、剪贴板、SSH、隧道、脚本与 YAML 导入导出。
//!
//! 行为对齐 Python 版 `runner.py` / `gui/actions.py`，但直接操作本地数据，
//! 不再经过 `csman` 命令行。

mod editor;
mod export;
mod health;
mod icons;
mod import;
mod row;
mod script_run;
mod ssh;
mod terminal;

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
use serde_yaml::{Mapping, Value};

use crate::app::{CsmanApp, Overlay};
use crate::model::{
    self, ConfigFile, Connection, Database, Editor, OpenTarget, Project, RecipeParam, Script, Site,
    Tunnel,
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
        return Err(format!("目录不存在：{path}"));
    }
    cx.open_with_system(dir);
    Ok(())
}

pub fn open_url(cx: &mut Context<CsmanApp>, url: &str) -> Result<(), String> {
    if url.trim().is_empty() {
        return Err("网址为空".into());
    }
    let url = if url.contains("://") {
        url.to_string()
    } else {
        format!("http://{url}")
    };
    cx.open_url(&url);
    Ok(())
}
