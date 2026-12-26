//! YAML 导入的实现层：解析 → 变更计划 → 落盘。
//!
//! 不依赖 gpui / CsmanApp，GUI 与 CLI 都走这三个函数；
//! 确认弹窗、状态栏提示、重新加载界面等由入口层负责。

use serde_yaml::{Mapping, Value};

use super::export::{insert_if, mapping, text};
use crate::infra::i18n::{t, tf};
use crate::model;

fn import_alias(kind: &str) -> Option<&'static str> {
    match kind {
        "ssh-connection" | "connection" | "ssh" => Some("ssh-connection"),
        "database" | "db" => Some("database"),
        "secret" | "key" => Some("secret"),
        "site" | "link" => Some("site"),
        "tunnel" => Some("tunnel"),
        "open" => Some("open"),
        _ => None,
    }
}

fn str_field(map: &Mapping, key: &str) -> String {
    map.get(Value::String(key.to_string()))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

/// 解析后的 YAML 原文：已确认顶层映射与 type，其余语义留给 `plan_import`。
pub struct ParsedImport {
    pub kind: &'static str,
    pub name: String,
    map: Mapping,
}

/// 变更计划要写入的目标。
pub enum ImportTarget {
    /// 全局连接：`fields` 写入 connections.yaml；可选密码与引用项目。
    Connection {
        fields: Value,
        password: Option<String>,
        attach_to: Option<String>,
    },
    /// 项目内命名条目：`value` 写入 projects.yaml 对应段；
    /// `secret` 为要写入凭据库的 (service, account, value)。
    ProjectRow {
        project: String,
        attr: &'static str,
        key: String,
        value: Value,
        secret: Option<(String, String, String)>,
    },
}

/// 一次导入的完整计划（解析校验已完成，落盘前可预览）。
pub struct ImportPlan {
    pub kind: &'static str,
    pub name: String,
    pub target: ImportTarget,
}

/// 第一步：解析 YAML 与顶层 `type`。
pub fn parse_import(raw: &str) -> Result<ParsedImport, String> {
    let parsed: Value = serde_yaml::from_str(raw).map_err(|err| {
        tf(
            "actions.import.yaml_parse_failed",
            &[("error", &err.to_string())],
        )
    })?;
    let Value::Mapping(map) = parsed else {
        return Err(t("actions.import.top_level_mapping_required").into());
    };
    let kind = str_field(&map, "type");
    let Some(kind) = import_alias(kind.trim()) else {
        return Err(t("actions.import.unknown_type").into());
    };
    let name = str_field(&map, "name").trim().to_string();
    Ok(ParsedImport { kind, name, map })
}

/// 第二步：生成本次导入的变更计划。`project` 为当前项目名（连接类可不填）。
pub fn plan_import(parsed: &ParsedImport, project: Option<&str>) -> Result<ImportPlan, String> {
    let map = &parsed.map;
    let name = &parsed.name;
    let target = match parsed.kind {
        "ssh-connection" => {
            if name.is_empty() {
                return Err(t("actions.import.connection_name_required").into());
            }
            let mut fields = Vec::new();
            insert_if(&mut fields, "host", &str_field(map, "host"));
            insert_if(&mut fields, "port", &str_field(map, "port"));
            insert_if(&mut fields, "user", &str_field(map, "user"));
            insert_if(&mut fields, "url", &str_field(map, "url"));
            let password = Some(str_field(map, "password")).filter(|p| !p.is_empty());
            ImportTarget::Connection {
                fields: mapping(fields),
                password,
                attach_to: project.map(str::to_string),
            }
        }
        _ => {
            let Some(project) = project else {
                return Err(t("actions.import.project_required").into());
            };
            let key = match parsed.kind {
                "secret" => str_field(map, "key"),
                _ => name.clone(),
            };
            if key.trim().is_empty() {
                return Err(t("actions.import.name_required").into());
            }
            let value = match parsed.kind {
                "site" => {
                    let description = str_field(map, "description");
                    let url = str_field(map, "url");
                    if description.is_empty() {
                        text(&url)
                    } else {
                        mapping(vec![
                            ("url", text(&url)),
                            ("description", text(&description)),
                        ])
                    }
                }
                "tunnel" => text(&str_field(map, "config")),
                "database" => {
                    let mut fields = Vec::new();
                    insert_if(&mut fields, "kind", &str_field(map, "kind"));
                    insert_if(&mut fields, "host", &str_field(map, "host"));
                    insert_if(&mut fields, "port", &str_field(map, "port"));
                    insert_if(&mut fields, "database", &str_field(map, "database"));
                    insert_if(&mut fields, "username", &str_field(map, "username"));
                    insert_if(&mut fields, "note", &str_field(map, "note"));
                    mapping(fields)
                }
                "secret" => text(&str_field(map, "description")),
                "open" => {
                    let editor = str_field(map, "editor");
                    let dir = str_field(map, "dir");
                    if editor.is_empty() {
                        text(&dir)
                    } else {
                        mapping(vec![("editor", text(&editor)), ("dir", text(&dir))])
                    }
                }
                _ => text(""),
            };
            let attr = match parsed.kind {
                "site" => "sites",
                "tunnel" => "tunnels",
                "database" => "databases",
                "secret" => "secrets",
                _ => "opens",
            };
            let service = crate::infra::secrets::service(project);
            let secret = match parsed.kind {
                "database" => {
                    let password = str_field(map, "password");
                    (!password.is_empty())
                        .then(|| (service, crate::infra::secrets::db_key(&key), password))
                }
                "secret" => {
                    let value = str_field(map, "value");
                    let value = if value.is_empty() {
                        str_field(map, "password")
                    } else {
                        value
                    };
                    (!value.is_empty()).then(|| (service, key.clone(), value))
                }
                _ => None,
            };
            ImportTarget::ProjectRow {
                project: project.to_string(),
                attr,
                key,
                value,
                secret,
            }
        }
    };
    Ok(ImportPlan {
        kind: parsed.kind,
        name: name.clone(),
        target,
    })
}

/// 第三步：把计划写入 YAML 与凭据库。凭据写入失败按既有行为忽略（不阻断数据导入）。
pub fn apply_import(plan: &ImportPlan) -> Result<(), String> {
    match &plan.target {
        ImportTarget::Connection {
            fields,
            password,
            attach_to,
        } => {
            model::put_connection(&plan.name, fields.clone())?;
            if let Some(password) = password {
                let _ = crate::infra::secrets::set(
                    &crate::infra::secrets::global_service(),
                    &plan.name,
                    password,
                );
            }
            if let Some(project) = attach_to {
                let _ = model::attach_connection_ref(project, &plan.name);
            }
            Ok(())
        }
        ImportTarget::ProjectRow {
            project,
            attr,
            key,
            value,
            secret,
        } => {
            model::project_put_named(project, attr, key, value.clone())?;
            if let Some((service, account, value)) = secret {
                let _ = crate::infra::secrets::set(service, account, value);
            }
            Ok(())
        }
    }
}

/// 导入完成后的统一提示文案。
pub fn import_message(plan: &ImportPlan) -> String {
    let name = if !plan.name.is_empty() {
        plan.name.as_str()
    } else if let ImportTarget::ProjectRow { key, .. } = &plan.target {
        key.as_str()
    } else {
        plan.kind
    };
    tf("actions.import.imported", &[("name", name)])
}
