//! 项目体检：只查本地能否点得动，不发网络请求。

use std::path::{Path, PathBuf};

use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Error,
    Warn,
}

pub struct HealthItem {
    pub level: Level,
    pub project: String,
    pub message: String,
}

pub struct HealthReport {
    pub projects: usize,
    pub errors: usize,
    pub warnings: usize,
    pub items: Vec<HealthItem>,
}

impl HealthReport {
    pub fn summary(&self) -> String {
        if self.items.is_empty() {
            return "没有发现失效项".into();
        }
        format!(
            "{} 个错误 · {} 个提示",
            self.errors, self.warnings
        )
    }

    pub fn as_text(&self) -> String {
        let mut lines = vec![format!(
            "csman 体检：{} 个项目，{} 个错误，{} 个提示",
            self.projects, self.errors, self.warnings
        )];
        for item in &self.items {
            let level = if item.level == Level::Error {
                "错误"
            } else {
                "提示"
            };
            if item.project.is_empty() {
                lines.push(format!("[{level}] {}", item.message));
            } else {
                lines.push(format!("[{level}] {}：{}", item.project, item.message));
            }
        }
        lines.join("\n")
    }
}

fn item(level: Level, project: &str, message: String) -> HealthItem {
    HealthItem {
        level,
        project: project.to_string(),
        message,
    }
}

fn expand_tilde(raw: &str) -> PathBuf {
    let raw = raw.trim();
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from);
    if raw == "~" {
        return home.unwrap_or_else(|| PathBuf::from("."));
    }
    if let Some(rest) = raw.strip_prefix("~/").or_else(|| raw.strip_prefix("~\\")) {
        if let Some(home) = home {
            return home.join(rest);
        }
    }
    PathBuf::from(raw)
}

fn expand_vars(raw: &str) -> PathBuf {
    PathBuf::from(expand_env(raw))
}

fn has_justfile(root: &Path) -> bool {
    root.join("justfile").is_file() || root.join("Justfile").is_file()
}

fn editor_usable(value: &str, editors: &[Editor]) -> bool {
    if editors
        .iter()
        .any(|editor| editor.name.eq_ignore_ascii_case(value))
    {
        return true;
    }
    if which(value).is_some() {
        return true;
    }
    if resolve_editor_path(value).is_ok() {
        return true;
    }
    ["%LOCALAPPDATA%\\Programs\\Microsoft VS Code\\Code.exe",
        "%LOCALAPPDATA%\\Programs\\cursor\\Cursor.exe",
        "%LOCALAPPDATA%\\Programs\\Sublime Text\\sublime_text.exe",
        "%ProgramFiles%\\Notepad++\\notepad++.exe"]
        .iter()
        .any(|raw| expand_vars(raw).is_file())
}

fn check_project(project: &Project, editors: &[Editor]) -> Vec<HealthItem> {
    let name = project.name.as_str();
    let root = Path::new(&project.path);
    let mut items = Vec::new();

    if !root.exists() {
        items.push(item(
            Level::Error,
            name,
            format!("项目目录不存在：{}", project.path),
        ));
    } else if !root.is_dir() {
        items.push(item(
            Level::Error,
            name,
            format!("项目路径不是目录：{}", project.path),
        ));
    } else {
        if !has_justfile(root) {
            items.push(item(Level::Warn, name, "没有 justfile，脚本列表为空".into()));
        }
        for target in &project.opens {
            let folder = if target.dir.is_empty() {
                root.to_path_buf()
            } else {
                let dir = expand_tilde(&target.dir);
                if dir.is_absolute() { dir } else { root.join(dir) }
            };
            if !folder.is_dir() {
                items.push(item(
                    Level::Error,
                    name,
                    format!("打开方式「{}」目录不存在：{}", target.name, folder.display()),
                ));
            }
            if !target.editor.is_empty() && !editor_usable(&target.editor, editors) {
                items.push(item(
                    Level::Error,
                    name,
                    format!("打开方式「{}」的编辑器不可用：{}", target.name, target.editor),
                ));
            }
        }
        if !project.default_open.is_empty()
            && !project.opens.iter().any(|o| o.name == project.default_open)
        {
            items.push(item(
                Level::Error,
                name,
                format!("默认打开方式「{}」已不存在", project.default_open),
            ));
        }
    }

    for database in &project.databases {
        if database.host.trim().is_empty() {
            items.push(item(
                Level::Warn,
                name,
                format!("数据库「{}」缺少地址", database.name),
            ));
        }
    }
    items
}

pub fn check_all(projects: &[Project], editors: &[Editor], config: &ConfigFile) -> HealthReport {
    let mut items = Vec::new();
    for project in projects {
        items.extend(check_project(project, editors));
    }
    for editor in editors {
        if resolve_editor_path(&editor.path).is_err() {
            items.push(item(
                Level::Error,
                "",
                format!("编辑器「{}」的路径不存在：{}", editor.name, editor.path),
            ));
        }
    }
    if let Some(default) = config
        .editor
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        if !editor_usable(default, editors) {
            items.push(item(
                Level::Warn,
                "",
                format!("全局默认编辑器不可用：{default}"),
            ));
        }
    }

    HealthReport {
        projects: projects.len(),
        errors: items.iter().filter(|i| i.level == Level::Error).count(),
        warnings: items.iter().filter(|i| i.level == Level::Warn).count(),
        items,
    }
}
