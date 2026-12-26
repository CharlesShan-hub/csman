//! 项目体检：只查本地能否点得动，不发网络请求。

use std::path::{Path, PathBuf};

use super::*;
use crate::infra::i18n::{t, tf};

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
    pub fn as_text(&self) -> String {
        let projects = self.projects.to_string();
        let errors = self.errors.to_string();
        let warnings = self.warnings.to_string();
        let mut lines = vec![tf(
            "actions.health.summary",
            &[
                ("projects", &projects),
                ("errors", &errors),
                ("warnings", &warnings),
            ],
        )];
        for item in &self.items {
            let level = if item.level == Level::Error {
                t("actions.health.level_error")
            } else {
                t("actions.health.level_warn")
            };
            if item.project.is_empty() {
                lines.push(tf(
                    "actions.health.item_line_message",
                    &[("level", level), ("message", item.message.as_str())],
                ));
            } else {
                lines.push(tf(
                    "actions.health.item_line_project",
                    &[
                        ("level", level),
                        ("project", item.project.as_str()),
                        ("message", item.message.as_str()),
                    ],
                ));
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
    if raw == "~" {
        return crate::model::home_dir();
    }
    if let Some(rest) = raw.strip_prefix("~/").or_else(|| raw.strip_prefix("~\\"))
        && let Some(home) = crate::model::home_dir_opt()
    {
        return home.join(rest);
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
    [
        "%LOCALAPPDATA%\\Programs\\Microsoft VS Code\\Code.exe",
        "%LOCALAPPDATA%\\Programs\\cursor\\Cursor.exe",
        "%LOCALAPPDATA%\\Programs\\Sublime Text\\sublime_text.exe",
        "%ProgramFiles%\\Notepad++\\notepad++.exe",
    ]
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
            tf(
                "actions.health.err_project_missing",
                &[("path", project.path.as_str())],
            ),
        ));
    } else if !root.is_dir() {
        items.push(item(
            Level::Error,
            name,
            tf(
                "actions.health.err_project_not_dir",
                &[("path", project.path.as_str())],
            ),
        ));
    } else {
        if !has_justfile(root) {
            items.push(item(
                Level::Warn,
                name,
                t("actions.health.warn_no_justfile").into(),
            ));
        }
        for target in &project.opens {
            let folder = if target.dir.is_empty() {
                root.to_path_buf()
            } else {
                let dir = expand_tilde(&target.dir);
                if dir.is_absolute() {
                    dir
                } else {
                    root.join(dir)
                }
            };
            if !folder.is_dir() {
                let folder_path = folder.display().to_string();
                items.push(item(
                    Level::Error,
                    name,
                    tf(
                        "actions.health.err_open_dir_missing",
                        &[
                            ("name", target.name.as_str()),
                            ("path", folder_path.as_str()),
                        ],
                    ),
                ));
            }
            if !target.editor.is_empty() && !editor_usable(&target.editor, editors) {
                items.push(item(
                    Level::Error,
                    name,
                    tf(
                        "actions.health.err_open_editor_unavailable",
                        &[
                            ("name", target.name.as_str()),
                            ("editor", target.editor.as_str()),
                        ],
                    ),
                ));
            }
        }
        if !project.default_open.is_empty()
            && !project.opens.iter().any(|o| o.name == project.default_open)
        {
            items.push(item(
                Level::Error,
                name,
                tf(
                    "actions.health.err_default_open_missing",
                    &[("name", project.default_open.as_str())],
                ),
            ));
        }
    }

    for database in &project.databases {
        if database.host.trim().is_empty() {
            items.push(item(
                Level::Warn,
                name,
                tf(
                    "actions.health.warn_database_missing_host",
                    &[("name", database.name.as_str())],
                ),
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
                tf(
                    "actions.health.err_editor_missing",
                    &[
                        ("name", editor.name.as_str()),
                        ("path", editor.path.as_str()),
                    ],
                ),
            ));
        }
    }
    if let Some(default) = config
        .editor
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        && !editor_usable(default, editors)
    {
        items.push(item(
            Level::Warn,
            "",
            tf(
                "actions.health.warn_default_editor_unavailable",
                &[("editor", default)],
            ),
        ));
    }

    HealthReport {
        projects: projects.len(),
        errors: items.iter().filter(|i| i.level == Level::Error).count(),
        warnings: items.iter().filter(|i| i.level == Level::Warn).count(),
        items,
    }
}
