//! CLI 分享导入导出：`export` 导出单条资源为 YAML，`import` 预览并写入 YAML。
//!
//! 约定：
//! - 解析 / 计划 / 落盘一律复用 `actions::export` / `actions::import` 与 `model`；
//! - `export` 默认不读取密钥库，只有 `--with-password` 才带密码 / 密钥值；
//! - `import` 不带 `--yes` 时只输出导入计划预览（不写盘），预览不含任何密码 / 密钥值。

use serde_json::{Value, json};

use super::context::{Loaded, find_project, load};
use super::output::{CliError, Response};
use super::write::{read_source, required_arg, write_failure};
use crate::actions::{
    ImportPlan, ImportTarget, apply_import, canonical_kind, export_named_yaml, import_message,
    names_for_kind, parse_import, plan_import,
};
use crate::model::Project;

fn import_failure(err: String) -> CliError {
    CliError::failure("invalid_import", err)
}

fn preview_kind(kind: &str) -> &'static str {
    match kind {
        "ssh-connection" => "connection",
        "database" => "database",
        "secret" => "secret",
        "site" => "site",
        "tunnel" => "tunnel",
        "open" => "open",
        _ => "unknown",
    }
}

fn kind_label(kind: &str) -> &'static str {
    match kind {
        "connection" | "ssh-connection" => "全局连接",
        "database" => "数据库",
        "site" => "站点",
        "tunnel" => "隧道",
        "secret" => "密钥",
        "open" => "打开方式",
        _ => "资源",
    }
}

/// 项目内某类命名条目是否已有同名 / 同键条目（与 `project_put_named` 的覆盖语义一致）。
fn named_exists(project: &Project, attr: &str, key: &str) -> bool {
    match attr {
        "sites" => project.sites.iter().any(|item| item.name == key),
        "tunnels" => project.tunnels.iter().any(|item| item.name == key),
        "databases" => project.databases.iter().any(|item| item.name == key),
        "secrets" => project.secrets.iter().any(|item| item.key == key),
        "opens" => project.opens.iter().any(|item| item.name == key),
        _ => false,
    }
}

/// 把 `ImportPlan` 转成不含任何凭据值的预览（JSON 数据 + 人类可读文本）。
fn plan_preview(loaded: &Loaded, plan: &ImportPlan) -> (Value, String) {
    let kind = preview_kind(plan.kind);
    match &plan.target {
        ImportTarget::Connection {
            password, attach_to, ..
        } => {
            let overwrite = loaded.connections.iter().any(|item| item.name == plan.name);
            let writes_password = password.is_some();
            let data = json!({
                "type": kind,
                "name": plan.name,
                "scope": "global",
                "project": Value::Null,
                "section": "connections",
                "key": plan.name,
                "overwrite": overwrite,
                "writes_password": writes_password,
                "attach_to": attach_to,
            });
            let mut text = format!("导入计划：{} · {}\n", kind_label(kind), plan.name);
            text.push_str(&format!("  目标：全局连接 {}\n", plan.name));
            if let Some(project) = attach_to {
                text.push_str(&format!("  关联项目：{project}\n"));
            }
            text.push_str(&format!(
                "  写入方式：{}\n",
                if overwrite {
                    "覆盖已有条目"
                } else {
                    "新增条目"
                }
            ));
            text.push_str(&format!(
                "  凭据：{}",
                if writes_password {
                    "会写入连接密码"
                } else {
                    "不含密码，不写入凭据"
                }
            ));
            (data, text)
        }
        ImportTarget::ProjectRow {
            project,
            attr,
            key,
            secret,
            ..
        } => {
            let overwrite = loaded
                .projects
                .iter()
                .find(|item| item.name == *project)
                .map(|item| named_exists(item, attr, key))
                .unwrap_or(false);
            let writes_password = secret.is_some();
            let data = json!({
                "type": kind,
                "name": key,
                "scope": "project",
                "project": project,
                "section": attr,
                "key": key,
                "overwrite": overwrite,
                "writes_password": writes_password,
                "attach_to": Value::Null,
            });
            let text = format!(
                "导入计划：{} · {}\n  目标：项目「{}」/ {} / {}\n  写入方式：{}\n  凭据：{}",
                kind_label(kind),
                key,
                project,
                attr,
                key,
                if overwrite {
                    "覆盖已有条目"
                } else {
                    "新增条目"
                },
                if writes_password {
                    "会写入凭据"
                } else {
                    "不含密码，不写入凭据"
                }
            );
            (data, text)
        }
    }
}

/// `export <项目> <类型> <名字> [--with-password]`：导出单条资源为可分享 YAML。
pub fn export(
    project: &str,
    kind: &str,
    name: &str,
    with_password: bool,
) -> Result<Response, CliError> {
    let Some(canonical) = canonical_kind(kind) else {
        return Err(CliError::usage(format!(
            "无法识别类型：{}（可用：connection / database / site / tunnel / secret / open）",
            kind.trim()
        )));
    };
    let project_key = required_arg(project, "项目名")?;
    let name = name.trim();
    if name.is_empty() {
        return Err(CliError::usage("资源名不能为空"));
    }
    let loaded = load()?;
    let found = find_project(&loaded.projects, &project_key)?;
    let Some((_, exported_name, yaml)) = export_named_yaml(
        Some(found),
        &loaded.connections,
        canonical,
        name,
        with_password,
    ) else {
        let available = names_for_kind(Some(found), &loaded.connections, canonical)
            .unwrap_or_default();
        let list = if available.is_empty() {
            "（无）".to_string()
        } else {
            available.join("、")
        };
        let message = if canonical == "connection" {
            format!("未找到全局连接：{name}；可用连接：{list}")
        } else {
            format!(
                "项目「{}」没有{}：{name}；可用：{list}",
                found.name,
                kind_label(canonical)
            )
        };
        return Err(CliError::failure("not_found", message));
    };
    let text = yaml.clone();
    let data = json!({
        "project": found.name,
        "type": canonical,
        "name": exported_name,
        "with_password": with_password,
        "yaml": yaml,
    });
    Ok(Response::new(data, text))
}

/// `import <项目> --file <路径|-> [--yes]`：先输出导入计划预览，带 `--yes` 才落盘。
pub fn import(project: &str, file: &str, yes: bool) -> Result<Response, CliError> {
    let project_key = required_arg(project, "项目名")?;
    let loaded = load()?;
    let found = find_project(&loaded.projects, &project_key)?;
    let raw = read_source(file, "导入 YAML")?;
    let parsed = parse_import(&raw).map_err(import_failure)?;
    let plan = plan_import(&parsed, Some(&found.name)).map_err(import_failure)?;
    let (preview, preview_text) = plan_preview(&loaded, &plan);
    if yes {
        apply_import(&plan).map_err(write_failure)?;
    }
    let applied = yes;
    let data = json!({
        "project": found.name,
        "applied": applied,
        "needs_confirmation": !applied,
        "plan": preview,
    });
    let message = if applied {
        import_message(&plan)
    } else {
        "未写入（仅为计划预览）；确认后加 --yes 执行导入".to_string()
    };
    let text = format!("{preview_text}\n{message}");
    Ok(Response::new(data, text))
}
