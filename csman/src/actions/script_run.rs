//! 脚本运行：拼最终命令（参数拼接 + `just --set` 变量注入）并在新终端执行。

use super::terminal::spawn_terminal;
use super::*;
use crate::infra::i18n::{t, tf};

pub fn run_script(
    config: &ConfigFile,
    project: &Project,
    script_name: &str,
    cmd: &str,
) -> Result<(), String> {
    let command = if cmd.trim().is_empty() {
        format!("just {script_name}")
    } else {
        cmd.to_string()
    };
    // 项目变量覆盖：just --set 注入（YAML 手写脚本不是 just 命令，跳过）
    let command = with_just_sets(&command, project);
    spawn_terminal(config, Path::new(&project.path), &command)
}

/// 把用户在参数面板改过的 justfile 变量拼成 `just --set k v …` 插到命令最前。
/// 只对 `just …` 命令生效；变量名必须是合法标识符，值走 quote_arg 转义。
fn with_just_sets(command: &str, project: &Project) -> String {
    if project.just_values.is_empty() {
        return command.to_string();
    }
    let mut sets = String::new();
    for (name, value) in &project.just_values {
        let valid = name
            .chars()
            .next()
            .map(|c| c.is_ascii_alphabetic() || c == '_')
            .unwrap_or(false)
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if valid {
            sets.push_str(&format!(" --set {} {}", name, quote_arg(value)));
        }
    }
    if sets.is_empty() {
        return command.to_string();
    }
    match command.strip_prefix("just") {
        Some(rest) => format!("just{sets}{rest}"),
        None => command.to_string(),
    }
}

/// 参数输入框的标签，说明类型：必填 / 默认值 / 可多值。
pub fn param_label(param: &RecipeParam) -> String {
    if param.variadic {
        tf(
            "actions.script_run.param_variadic",
            &[("name", &param.name)],
        )
    } else if let Some(default) = &param.default {
        if default.is_empty() {
            tf(
                "actions.script_run.param_optional",
                &[("name", &param.name)],
            )
        } else {
            tf(
                "actions.script_run.param_default",
                &[("name", &param.name), ("default", default)],
            )
        }
    } else {
        tf(
            "actions.script_run.param_required",
            &[("name", &param.name)],
        )
    }
}

/// 脚本悬浮提示里的参数签名：`deploy <target> [env=dev] [*flags]`。
pub fn param_signature(params: &[RecipeParam]) -> String {
    let parts: Vec<String> = params
        .iter()
        .map(|param| {
            if param.variadic {
                format!("[*{}]", param.name)
            } else if let Some(default) = &param.default {
                if default.is_empty() {
                    format!("[{}]", param.name)
                } else {
                    format!("[{}={}]", param.name, default)
                }
            } else {
                format!("<{}>", param.name)
            }
        })
        .collect();
    if parts.is_empty() {
        String::new()
    } else {
        format!(" {}", parts.join(" "))
    }
}

/// 把脚本 cmd 与参数值拼成最终命令：`just deploy prod --xx`。
/// 已保存的值优先；没保存的参数交给 justfile 自己的默认值（不拼 token）。
pub fn build_script_cmd(
    script: &Script,
    saved: Option<&BTreeMap<String, String>>,
) -> Result<String, String> {
    let mut parts: Vec<String> = Vec::new();
    for param in &script.params {
        let value = saved
            .and_then(|map| map.get(&param.name))
            .map(|value| value.trim().to_string())
            .unwrap_or_default();
        if param.variadic {
            for token in value.split_whitespace() {
                parts.push(quote_arg(token));
            }
        } else if value.is_empty() {
            if param.default.is_none() {
                return Err(tf(
                    "actions.script_run.param_required_hint",
                    &[("name", &param.name)],
                ));
            }
        } else {
            parts.push(quote_arg(&value));
        }
    }
    let base = script.cmd.trim().to_string();
    if parts.is_empty() {
        Ok(base)
    } else {
        Ok(format!("{base} {}", parts.join(" ")))
    }
}

/// CLI 与 GUI 共用的最终执行命令：合并已存参数与临时覆盖，校验参数名，
/// 再拼接 just 变量注入；不落盘、不执行。
pub fn build_run_command(
    project: &Project,
    script: &Script,
    overrides: &BTreeMap<String, String>,
) -> Result<String, String> {
    for name in overrides.keys() {
        if !script.params.iter().any(|param| &param.name == name) {
            let signature = param_signature(&script.params);
            let hint = if signature.trim().is_empty() {
                t("actions.script_run.no_params").to_string()
            } else {
                tf(
                    "actions.script_run.signature",
                    &[("signature", signature.trim())],
                )
            };
            return Err(tf(
                "actions.script_run.unknown_param",
                &[("script", &script.name), ("name", name), ("hint", &hint)],
            ));
        }
    }
    let mut saved = project
        .script_args
        .get(&script.name)
        .cloned()
        .unwrap_or_default();
    for (name, value) in overrides {
        saved.insert(name.clone(), value.clone());
    }
    let command = build_script_cmd(script, Some(&saved)).map_err(|err| {
        let signature = param_signature(&script.params);
        if signature.trim().is_empty() {
            err
        } else {
            tf(
                "actions.script_run.error_with_signature",
                &[("error", &err), ("signature", signature.trim())],
            )
        }
    })?;
    Ok(with_just_sets(&command, project))
}

/// 参数值含空白或 shell 特殊字符时加引号包裹（防注入，也防拆参）。
pub(crate) fn quote_arg(value: &str) -> String {
    let plain = value.chars().all(|c| {
        c.is_ascii_alphanumeric()
            || matches!(c, '_' | '-' | '.' | '/' | ':' | '@' | '%' | '+' | '=')
    });
    if plain {
        return value.to_string();
    }
    #[cfg(windows)]
    {
        let mut out = String::from("\"");
        for ch in value.chars() {
            if ch == '"' || ch == '\\' {
                out.push('\\');
            }
            out.push(ch);
        }
        out.push('"');
        out
    }
    #[cfg(not(windows))]
    {
        format!("'{}'", value.replace('\'', "'\\''"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_script_cmd_quotes_and_defaults() {
        let params = |defs: &[(&str, Option<&str>, bool)]| -> Vec<RecipeParam> {
            defs.iter()
                .map(|(name, default, variadic)| RecipeParam {
                    name: (*name).into(),
                    default: default.map(|d| d.into()),
                    variadic: *variadic,
                })
                .collect()
        };
        let mut script = Script {
            name: "deploy".into(),
            cmd: "just deploy".into(),
            description: String::new(),
            hidden: false,
            confirm: true,
            params: params(&[("target", None, false), ("env", Some("dev"), false)]),
        };

        // 无保存值：必填参数直接报错，不悄悄跑空参数
        let err = build_script_cmd(&script, None).unwrap_err();
        assert!(err.contains("target"));

        // 保存值含空格时加引号；未保存的 env 落到 justfile 默认值，不拼 token
        let mut saved = std::collections::BTreeMap::new();
        saved.insert("target".into(), "my target".into());
        assert_eq!(
            build_script_cmd(&script, Some(&saved)).unwrap(),
            if cfg!(windows) {
                "just deploy \"my target\""
            } else {
                "just deploy 'my target'"
            }
        );

        // 可变参数按空格拆开逐个拼接
        script.params = params(&[("flags", None, true)]);
        let mut saved = std::collections::BTreeMap::new();
        saved.insert("flags".into(), "--verbose --dry-run".into());
        assert_eq!(
            build_script_cmd(&script, Some(&saved)).unwrap(),
            "just deploy --verbose --dry-run"
        );
    }

    #[test]
    fn param_signature_and_label() {
        let params = vec![
            RecipeParam {
                name: "target".into(),
                default: None,
                variadic: false,
            },
            RecipeParam {
                name: "env".into(),
                default: Some("dev".into()),
                variadic: false,
            },
            RecipeParam {
                name: "flags".into(),
                default: None,
                variadic: true,
            },
        ];
        assert_eq!(param_signature(&params), " <target> [env=dev] [*flags]");
        assert_eq!(param_label(&params[0]), "target（必填）");
        assert_eq!(param_label(&params[1]), "env（默认 dev）");
        assert_eq!(
            param_label(&params[2]),
            "flags（可变参数，多个值用空格分隔）"
        );
    }

    #[test]
    fn with_just_sets_injects_project_vars() {
        let mut project = Project::default();
        // 非 just 命令不注入
        assert_eq!(with_just_sets("python a.py", &project), "python a.py");

        project.just_values.insert("port".into(), "9090".into());
        project.just_values.insert("msg".into(), "a b".into());
        project.just_values.insert("bad-name".into(), "x".into());
        assert_eq!(
            with_just_sets("just build", &project),
            if cfg!(windows) {
                "just --set msg \"a b\" --set port 9090 build"
            } else {
                "just --set msg 'a b' --set port 9090 build"
            }
        );
    }
}
