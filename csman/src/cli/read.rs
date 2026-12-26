//! 只读命令实现：`version`、`project list/show`、`note list/show`、`doctor`。
//!
//! 只调用 `model` 与 `actions::health` 的纯实现，不初始化 GPUI、不写数据。

use std::collections::BTreeSet;

use serde_json::{Value, json};

use super::context::{find_project, load};
use super::output::{CliError, Response};
use crate::actions;
use crate::infra::i18n::{t, tf};
use crate::model::{self, ConfigFile, Project};

fn is_hidden(project: &Project, config: &ConfigFile) -> bool {
    config
        .hidden_projects
        .iter()
        .any(|name| name == &project.name)
}

pub fn version() -> Response {
    let version = env!("CARGO_PKG_VERSION");
    Response::new(
        json!({ "name": "csman-cli", "version": version }),
        tf("cli.read.version_banner", &[("version", version)]),
    )
}

// ---------- language list ----------

pub fn language_list() -> Response {
    let current = crate::infra::i18n::current_locale();
    let codes = crate::infra::i18n::available_locales();
    let locales: Vec<Value> = codes
        .iter()
        .map(|code| {
            json!({
                "code": code,
                "native_name": crate::infra::i18n::locale_native_name(code),
                "current": *code == current,
            })
        })
        .collect();
    let mut lines = vec![tf("cli.read.language_list_header", &[("current", current)])];
    for code in &codes {
        let marker = if *code == current { "*" } else { " " };
        lines.push(format!(
            "{marker} {code}  {}",
            crate::infra::i18n::locale_native_name(code)
        ));
    }
    Response::new(
        json!({ "current": current, "locales": locales }),
        lines.join("\n"),
    )
}

// ---------- project list ----------

/// 分组展示名：空分组显示「未分组」。
fn group_label(project: &Project) -> &str {
    if project.group.trim().is_empty() {
        t("common.ungrouped")
    } else {
        project.group.as_str()
    }
}

/// 路径状态文案。
fn path_label(project: &Project) -> &'static str {
    if project.path_exists {
        t("cli.read.path_exists")
    } else {
        t("cli.read.path_missing")
    }
}

/// 项目标记：归档 / 隐藏。
fn project_marks(project: &Project, config: &ConfigFile) -> Vec<&'static str> {
    let mut tags = Vec::new();
    if model::is_archive_group(&project.group) {
        tags.push(t("common.archive"));
    }
    if is_hidden(project, config) {
        tags.push(t("cli.read.mark_hidden"));
    }
    tags
}

fn project_row(project: &Project, config: &ConfigFile) -> Value {
    json!({
        "name": project.name.as_str(),
        "path": project.path.as_str(),
        "path_exists": project.path_exists,
        "group": project.group.as_str(),
        "description": project.description.as_str(),
        "default_script": project.default_script.as_deref(),
        "archived": model::is_archive_group(&project.group),
        "hidden": is_hidden(project, config),
    })
}

pub fn project_list(group: Option<&str>, search: Option<&str>) -> Result<Response, CliError> {
    let loaded = load()?;
    let group_filter = group.map(str::trim).filter(|value| !value.is_empty());
    let keyword = search
        .map(|value| value.trim().to_lowercase())
        .filter(|value| !value.is_empty());

    let rows: Vec<(Value, String)> = loaded
        .projects
        .iter()
        .filter(|project| {
            group_filter
                .map(|group| project.group.eq_ignore_ascii_case(group))
                .unwrap_or(true)
        })
        .filter(|project| {
            let Some(keyword) = keyword.as_deref() else {
                return true;
            };
            [
                project.name.as_str(),
                project.path.as_str(),
                project.group.as_str(),
                project.description.as_str(),
            ]
            .iter()
            .any(|field| field.to_lowercase().contains(keyword))
        })
        .map(|project| {
            let tags = project_marks(project, &loaded.config);
            let tag_text = if tags.is_empty() {
                String::new()
            } else {
                let joined = tags.join(t("cli.read.tag_separator"));
                tf("cli.read.tags_suffix", &[("tags", &joined)])
            };
            let mut lines = vec![format!("{}{}", project.name, tag_text)];
            lines.push(format!(
                "  {}",
                tf(
                    "cli.read.line_path",
                    &[
                        ("path", project.path.as_str()),
                        ("state", path_label(project)),
                    ],
                )
            ));
            let mut meta = vec![tf(
                "cli.read.line_group",
                &[("group", group_label(project))],
            )];
            if let Some(script) = project.default_script.as_deref() {
                meta.push(tf("cli.read.line_default_script", &[("script", script)]));
            }
            if !project.description.trim().is_empty() {
                meta.push(tf(
                    "cli.read.line_description",
                    &[("description", project.description.as_str())],
                ));
            }
            lines.push(format!("  {}", meta.join("  ")));
            (project_row(project, &loaded.config), lines.join("\n"))
        })
        .collect();

    let data = json!({
        "count": rows.len(),
        "projects": rows.iter().map(|(row, _)| row.clone()).collect::<Vec<_>>(),
    });
    let text = if rows.is_empty() {
        t("cli.read.no_projects").to_string()
    } else {
        rows.iter()
            .map(|(_, text)| text.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    };
    Ok(Response::new(data, text))
}

// ---------- project show ----------

fn project_payload(project: &Project, config: &ConfigFile) -> Value {
    let scripts: Vec<Value> = project
        .scripts
        .iter()
        .map(|script| {
            let params: Vec<Value> = script
                .params
                .iter()
                .map(|param| {
                    json!({
                        "name": param.name.as_str(),
                        "default": param.default.as_deref(),
                        "required": param.default.is_none(),
                        "variadic": param.variadic,
                    })
                })
                .collect();
            json!({
                "name": script.name.as_str(),
                "cmd": script.cmd.as_str(),
                "description": script.description.as_str(),
                "hidden": script.hidden,
                "confirm": script.confirm,
                "params": params,
                "saved_args": project.script_args.get(&script.name),
            })
        })
        .collect();
    let connections: Vec<Value> = project
        .connections
        .iter()
        .map(|connection| {
            json!({
                "name": connection.name.as_str(),
                "address": connection.address(),
                "has_password": connection.has_password,
            })
        })
        .collect();
    let opens: Vec<Value> = project
        .opens
        .iter()
        .map(|open| {
            json!({
                "name": open.name.as_str(),
                "editor": open.editor.as_str(),
                "dir": open.dir.as_str(),
                "default": !project.default_open.is_empty() && open.name == project.default_open,
            })
        })
        .collect();
    let sites: Vec<Value> = project
        .sites
        .iter()
        .map(|site| {
            json!({
                "name": site.name.as_str(),
                "url": site.url.as_str(),
                "description": site.description.as_str(),
            })
        })
        .collect();
    let tunnels: Vec<Value> = project
        .tunnels
        .iter()
        .map(|tunnel| {
            json!({
                "name": tunnel.name.as_str(),
                "config": tunnel.config.as_str(),
            })
        })
        .collect();
    let databases: Vec<Value> = project
        .databases
        .iter()
        .map(|database| {
            json!({
                "name": database.name.as_str(),
                "kind": database.kind.as_str(),
                "address": database.address(),
                "username": database.username.as_str(),
                "note": database.note.as_str(),
                "has_password": database.has_password,
            })
        })
        .collect();
    let secrets: Vec<Value> = project
        .secrets
        .iter()
        .map(|secret| {
            json!({
                "key": secret.key.as_str(),
                "description": secret.description.as_str(),
                "has_value": secret.has_value,
            })
        })
        .collect();
    let notes: Vec<&str> = project
        .notes
        .iter()
        .map(|note| note.title.as_str())
        .collect();

    let mut var_names: BTreeSet<&str> = BTreeSet::new();
    for name in project.just_vars.keys() {
        var_names.insert(name.as_str());
    }
    for name in project.just_values.keys() {
        var_names.insert(name.as_str());
    }
    let just_vars: Vec<Value> = var_names
        .into_iter()
        .map(|name| {
            let default = project.just_vars.get(name).cloned().flatten();
            let value = project
                .just_values
                .get(name)
                .map(|text| text.as_str())
                .filter(|text| !text.trim().is_empty());
            json!({
                "name": name,
                "default": default,
                "overridden": value.is_some(),
                "value": value,
            })
        })
        .collect();

    json!({
        "name": project.name.as_str(),
        "path": project.path.as_str(),
        "path_exists": project.path_exists,
        "group": project.group.as_str(),
        "archived": model::is_archive_group(&project.group),
        "hidden": is_hidden(project, config),
        "description": project.description.as_str(),
        "default_script": project.default_script.as_deref(),
        "scripts": scripts,
        "connections": connections,
        "opens": opens,
        "sites": sites,
        "tunnels": tunnels,
        "databases": databases,
        "secrets": secrets,
        "notes": notes,
        "just_vars": just_vars,
    })
}

fn push_items(lines: &mut Vec<String>, title: &str, items: Vec<String>) {
    let count = items.len().to_string();
    lines.push(tf(
        "cli.read.section_heading",
        &[("title", title), ("count", &count)],
    ));
    if items.is_empty() {
        lines.push(format!("  {}", t("cli.read.item_none")));
        return;
    }
    for item in items {
        lines.push(format!("  - {item}"));
    }
}

fn project_show_text(project: &Project, config: &ConfigFile) -> String {
    let mut lines = Vec::new();
    lines.push(tf(
        "cli.read.line_project",
        &[("name", project.name.as_str())],
    ));
    lines.push(tf(
        "cli.read.line_path",
        &[
            ("path", project.path.as_str()),
            ("state", path_label(project)),
        ],
    ));
    let tags = project_marks(project, config);
    let tag_text = if tags.is_empty() {
        String::new()
    } else {
        let joined = tags.join(t("cli.read.tag_separator"));
        tf("cli.read.tags_paren", &[("tags", &joined)])
    };
    lines.push(format!(
        "{}{tag_text}",
        tf("cli.read.line_group", &[("group", group_label(project))])
    ));
    if !project.description.trim().is_empty() {
        lines.push(tf(
            "cli.read.line_description",
            &[("description", project.description.as_str())],
        ));
    }
    if let Some(script) = project.default_script.as_deref() {
        lines.push(tf("cli.read.line_default_script", &[("script", script)]));
    }

    let script_count = project.scripts.len().to_string();
    lines.push(tf(
        "cli.read.section_heading",
        &[
            ("title", t("cli.read.section_scripts")),
            ("count", &script_count),
        ],
    ));
    if project.scripts.is_empty() {
        lines.push(format!("  {}", t("cli.read.item_none")));
    }
    for script in &project.scripts {
        let mut marks = Vec::new();
        if script.hidden {
            marks.push(t("cli.read.mark_hidden"));
        }
        if !script.confirm {
            marks.push(t("cli.read.mark_no_confirm"));
        }
        let mark_text = if marks.is_empty() {
            String::new()
        } else {
            let joined = marks.join(t("cli.read.tag_separator"));
            tf("cli.read.tags_suffix", &[("tags", &joined)])
        };
        lines.push(format!("  - {}{}", script.name, mark_text));
        if !script.description.is_empty() {
            lines.push(format!(
                "      {}",
                tf(
                    "cli.read.script_note",
                    &[("note", script.description.as_str())],
                )
            ));
        }
        if !script.params.is_empty() {
            let params: Vec<String> = script
                .params
                .iter()
                .map(|param| {
                    let mut text = param.name.clone();
                    if param.variadic {
                        text.push_str("...");
                    }
                    if let Some(default) = param.default.as_deref() {
                        text.push_str(&format!("={default}"));
                    }
                    text
                })
                .collect();
            let joined = params.join(", ");
            lines.push(format!(
                "      {}",
                tf("cli.read.script_params", &[("params", &joined)])
            ));
        }
        if let Some(saved) = project
            .script_args
            .get(&script.name)
            .filter(|args| !args.is_empty())
        {
            let pairs: Vec<String> = saved
                .iter()
                .map(|(key, value)| format!("{key}={value}"))
                .collect();
            let joined = pairs.join(", ");
            lines.push(format!(
                "      {}",
                tf("cli.read.script_saved_args", &[("args", &joined)])
            ));
        }
    }

    push_items(
        &mut lines,
        t("cli.read.section_connections"),
        project
            .connections
            .iter()
            .map(|connection| {
                let password = if connection.has_password {
                    t("cli.read.has_password")
                } else {
                    t("cli.read.no_password")
                };
                let address = connection.address();
                tf(
                    "cli.read.connection_item",
                    &[
                        ("name", connection.name.as_str()),
                        ("address", &address),
                        ("password", password),
                    ],
                )
            })
            .collect(),
    );
    push_items(
        &mut lines,
        t("cli.read.section_opens"),
        project
            .opens
            .iter()
            .map(|open| {
                let dir = if open.dir.is_empty() {
                    t("cli.read.open_root").to_string()
                } else {
                    open.dir.clone()
                };
                let mut text = format!("{}  {dir}", open.name);
                if !open.editor.is_empty() {
                    text.push_str(&format!("  ·  {}", open.editor));
                }
                if !project.default_open.is_empty() && open.name == project.default_open {
                    text.push_str(t("cli.read.open_default"));
                }
                text
            })
            .collect(),
    );
    push_items(
        &mut lines,
        t("cli.read.section_sites"),
        project
            .sites
            .iter()
            .map(|site| {
                let mut text = format!("{}  {}", site.name, site.url);
                if !site.description.is_empty() {
                    text.push_str(&format!("  ·  {}", site.description));
                }
                text
            })
            .collect(),
    );
    push_items(
        &mut lines,
        t("cli.read.section_tunnels"),
        project
            .tunnels
            .iter()
            .map(|tunnel| format!("{}  {}", tunnel.name, tunnel.config))
            .collect(),
    );
    push_items(
        &mut lines,
        t("cli.read.section_databases"),
        project
            .databases
            .iter()
            .map(|database| {
                let mut text = database.name.clone();
                let info = database.info();
                if !info.is_empty() {
                    text.push_str(&format!("  {info}"));
                }
                if database.has_password {
                    text.push_str(t("cli.read.db_has_password"));
                }
                text
            })
            .collect(),
    );
    push_items(
        &mut lines,
        t("cli.read.section_secrets"),
        project
            .secrets
            .iter()
            .map(|secret| format!("{}  {}", secret.key, secret.info()))
            .collect(),
    );
    push_items(
        &mut lines,
        t("cli.read.section_notes"),
        project
            .notes
            .iter()
            .map(|note| note.title.clone())
            .collect(),
    );
    let mut var_names: BTreeSet<&str> = BTreeSet::new();
    for name in project.just_vars.keys() {
        var_names.insert(name.as_str());
    }
    for name in project.just_values.keys() {
        var_names.insert(name.as_str());
    }
    push_items(
        &mut lines,
        t("cli.read.section_just_vars"),
        var_names
            .into_iter()
            .map(|name| {
                let overridden = project
                    .just_values
                    .get(name)
                    .filter(|value| !value.trim().is_empty());
                if let Some(value) = overridden {
                    tf(
                        "cli.read.just_var_overridden",
                        &[("name", name), ("value", value.as_str())],
                    )
                } else {
                    match project
                        .just_vars
                        .get(name)
                        .and_then(|value| value.as_deref())
                    {
                        Some(default) => tf(
                            "cli.read.just_var_default",
                            &[("name", name), ("default", default)],
                        ),
                        None => tf("cli.read.just_var_dynamic", &[("name", name)]),
                    }
                }
            })
            .collect(),
    );
    lines.join("\n")
}

pub fn project_show(project: &str) -> Result<Response, CliError> {
    let loaded = load()?;
    let found = find_project(&loaded.projects, project)?;
    Ok(Response::new(
        project_payload(found, &loaded.config),
        project_show_text(found, &loaded.config),
    ))
}

// ---------- note list / show ----------

pub fn note_list(project: &str) -> Result<Response, CliError> {
    let loaded = load()?;
    let found = find_project(&loaded.projects, project)?;
    let notes: Vec<Value> = found
        .notes
        .iter()
        .map(|note| {
            json!({
                "title": note.title.as_str(),
                "summary": note.summary(),
            })
        })
        .collect();
    let data = json!({
        "project": found.name.as_str(),
        "count": found.notes.len(),
        "notes": notes,
    });
    let text = if found.notes.is_empty() {
        tf("cli.read.notes_empty", &[("project", found.name.as_str())])
    } else {
        let count = found.notes.len().to_string();
        let mut lines = vec![tf(
            "cli.read.notes_count",
            &[("project", found.name.as_str()), ("count", &count)],
        )];
        for note in &found.notes {
            let summary = note.summary();
            if summary.is_empty() {
                lines.push(format!("- {}", note.title));
            } else {
                lines.push(tf(
                    "cli.read.note_with_summary",
                    &[
                        ("title", note.title.as_str()),
                        ("summary", summary.as_str()),
                    ],
                ));
            }
        }
        lines.join("\n")
    };
    Ok(Response::new(data, text))
}

pub fn note_show(project: &str, title: &str) -> Result<Response, CliError> {
    let loaded = load()?;
    let found = find_project(&loaded.projects, project)?;
    let key = title.trim();
    let note = found
        .notes
        .iter()
        .find(|note| note.title == key)
        .ok_or_else(|| {
            CliError::failure(
                "not_found",
                tf(
                    "cli.read.note_not_found",
                    &[("project", found.name.as_str()), ("title", key)],
                ),
            )
        })?;
    let data = json!({
        "project": found.name.as_str(),
        "title": note.title.as_str(),
        "content": note.content.as_str(),
    });
    Ok(Response::new(data, note.content.clone()))
}

// ---------- doctor ----------

fn level_name(level: actions::Level) -> &'static str {
    match level {
        actions::Level::Error => "error",
        actions::Level::Warn => "warn",
    }
}

pub fn doctor(project: Option<&str>) -> Result<Response, CliError> {
    let loaded = load()?;
    let projects: Vec<Project> = match project.map(str::trim).filter(|value| !value.is_empty()) {
        Some(name) => vec![find_project(&loaded.projects, name)?.clone()],
        None => loaded.projects.clone(),
    };
    let report = actions::check_all(&projects, &loaded.editors, &loaded.config);
    let items: Vec<Value> = report
        .items
        .iter()
        .map(|item| {
            json!({
                "level": level_name(item.level),
                "project": item.project.as_str(),
                "message": item.message.as_str(),
            })
        })
        .collect();
    let data = json!({
        "projects": report.projects,
        "errors": report.errors,
        "warnings": report.warnings,
        "items": items,
    });
    Ok(Response::new(data, report.as_text()))
}
