//! 执行类命令：`run`（跑项目脚本）与 `ssh`（免密 SSH）。
//!
//! 执行时子进程继承 stdio、透传退出码，不新开终端窗口；`--print` 只输出最终命令。

use std::collections::BTreeMap;
use std::path::Path;
use std::process::{Command as ProcessCommand, ExitStatus};

use serde_json::json;

use super::Outcome;
use super::context::{ensure_project_dir, find_project, load};
use super::output::{CliError, Response};
use crate::actions;
use crate::infra::i18n::{t, tf};
use crate::model::{Connection, Project, Script};

fn parse_overrides(raw: &[String]) -> Result<BTreeMap<String, String>, CliError> {
    let mut overrides = BTreeMap::new();
    for item in raw {
        let Some((name, value)) = item.split_once('=') else {
            return Err(CliError::usage(tf(
                "cli.exec.arg_format",
                &[("item", item.as_str())],
            )));
        };
        let name = name.trim();
        if name.is_empty() {
            return Err(CliError::usage(tf(
                "cli.exec.arg_name_empty",
                &[("item", item.as_str())],
            )));
        }
        overrides.insert(name.to_string(), value.to_string());
    }
    Ok(overrides)
}

fn script_candidates(project: &Project) -> String {
    if project.scripts.is_empty() {
        return t("cli.exec.no_scripts").to_string();
    }
    let names: Vec<&str> = project
        .scripts
        .iter()
        .map(|script| script.name.as_str())
        .collect();
    tf(
        "cli.exec.available_scripts",
        &[("names", &names.join(t("cli.exec.list_separator")))],
    )
}

fn resolve_script<'a>(
    project: &'a Project,
    requested: Option<&str>,
) -> Result<&'a Script, CliError> {
    if let Some(name) = requested.map(str::trim).filter(|name| !name.is_empty()) {
        return project
            .scripts
            .iter()
            .find(|script| script.name == name)
            .or_else(|| {
                project
                    .scripts
                    .iter()
                    .find(|script| script.name.eq_ignore_ascii_case(name))
            })
            .ok_or_else(|| {
                CliError::failure(
                    "not_found",
                    tf(
                        "cli.exec.script_not_found",
                        &[
                            ("project", project.name.as_str()),
                            ("name", name),
                            ("candidates", &script_candidates(project)),
                        ],
                    ),
                )
            });
    }
    let Some(default) = project
        .default_script
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
    else {
        return Err(CliError::failure(
            "default_script_missing",
            tf(
                "cli.exec.default_script_missing",
                &[
                    ("project", project.name.as_str()),
                    ("candidates", &script_candidates(project)),
                ],
            ),
        ));
    };
    project
        .scripts
        .iter()
        .find(|script| script.name == default)
        .or_else(|| {
            project
                .scripts
                .iter()
                .find(|script| script.name.eq_ignore_ascii_case(default))
        })
        .ok_or_else(|| {
            CliError::failure(
                "not_found",
                tf(
                    "cli.exec.default_script_not_found",
                    &[
                        ("project", project.name.as_str()),
                        ("default", default),
                        ("candidates", &script_candidates(project)),
                    ],
                ),
            )
        })
}

fn connection_candidates(project: &Project) -> String {
    if project.connections.is_empty() {
        return t("cli.exec.no_connections").to_string();
    }
    let names: Vec<&str> = project
        .connections
        .iter()
        .map(|connection| connection.name.as_str())
        .collect();
    tf(
        "cli.exec.project_connections",
        &[("names", &names.join(t("cli.exec.list_separator")))],
    )
}

fn resolve_connection<'a>(
    project: &'a Project,
    requested: Option<&str>,
) -> Result<&'a Connection, CliError> {
    if let Some(name) = requested.map(str::trim).filter(|name| !name.is_empty()) {
        return project
            .connections
            .iter()
            .find(|connection| connection.name == name)
            .or_else(|| {
                project
                    .connections
                    .iter()
                    .find(|connection| connection.name.eq_ignore_ascii_case(name))
            })
            .ok_or_else(|| {
                CliError::failure(
                    "not_found",
                    tf(
                        "cli.exec.connection_not_found",
                        &[
                            ("project", project.name.as_str()),
                            ("name", name),
                            ("candidates", &connection_candidates(project)),
                        ],
                    ),
                )
            });
    }
    match project.connections.as_slice() {
        [only] => Ok(only),
        [] => Err(CliError::failure(
            "not_found",
            tf(
                "cli.exec.no_available_connection",
                &[
                    ("project", project.name.as_str()),
                    ("candidates", &connection_candidates(project)),
                ],
            ),
        )),
        _ => Err(CliError::failure(
            "ambiguous_connection",
            tf(
                "cli.exec.ambiguous_connection",
                &[
                    ("project", project.name.as_str()),
                    ("candidates", &connection_candidates(project)),
                ],
            ),
        )),
    }
}

fn exit_code(status: ExitStatus) -> i32 {
    if let Some(code) = status.code() {
        return code;
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        128 + status.signal().unwrap_or(0)
    }
    #[cfg(not(unix))]
    {
        1
    }
}

#[cfg(windows)]
fn run_shell_status(command: &str, cwd: &Path) -> std::io::Result<ExitStatus> {
    use std::os::windows::process::CommandExt;
    let mut process = ProcessCommand::new("cmd");
    process.args(["/S", "/C"]);
    process.raw_arg(command);
    process.current_dir(cwd).status()
}

#[cfg(not(windows))]
fn run_shell_status(command: &str, cwd: &Path) -> std::io::Result<ExitStatus> {
    ProcessCommand::new("sh")
        .arg("-c")
        .arg(command)
        .current_dir(cwd)
        .status()
}

pub(super) fn run(
    project_name: &str,
    script_name: Option<&str>,
    raw_args: &[String],
    print_only: bool,
    json_mode: bool,
) -> Result<Outcome, CliError> {
    let loaded = load()?;
    let project = find_project(&loaded.projects, project_name)?;
    let script = resolve_script(project, script_name)?;
    let overrides = parse_overrides(raw_args)?;
    let command = actions::build_run_command(project, script, &overrides)
        .map_err(|err| CliError::failure("script_error", err))?;

    if print_only {
        let data = json!({
            "project": project.name.as_str(),
            "script": script.name.as_str(),
            "command": command.as_str(),
            "cwd": project.path.as_str(),
            "executed": false,
        });
        return Ok(Outcome::Output(Response::new(data, command)));
    }
    if json_mode {
        return Err(CliError::usage(t("cli.exec.run_json_unsupported")));
    }
    let cwd = ensure_project_dir(project)?;
    let status = run_shell_status(&command, &cwd).map_err(|err| {
        CliError::failure(
            "io_error",
            tf("cli.exec.run_start_failed", &[("error", &err.to_string())]),
        )
    })?;
    Ok(Outcome::Exit(exit_code(status)))
}

pub(super) fn ssh(
    project_name: &str,
    connection_name: Option<&str>,
    remote: &[String],
    print_only: bool,
    json_mode: bool,
) -> Result<Outcome, CliError> {
    let loaded = load()?;
    let project = find_project(&loaded.projects, project_name)?;
    let connection = resolve_connection(project, connection_name)?;
    let invocation = actions::ssh_invocation(connection, remote);

    if print_only {
        let data = json!({
            "project": project.name.as_str(),
            "connection": connection.name.as_str(),
            "command": invocation.command.as_str(),
            "cwd": project.path.as_str(),
            "executed": false,
        });
        return Ok(Outcome::Output(Response::new(data, invocation.command)));
    }
    if json_mode {
        return Err(CliError::usage(t("cli.exec.ssh_json_unsupported")));
    }
    let cwd = ensure_project_dir(project)?;
    let status = ProcessCommand::new(invocation.program)
        .args(&invocation.args)
        .envs(
            invocation
                .env
                .iter()
                .map(|(key, value)| (key.as_str(), value.as_str())),
        )
        .current_dir(&cwd)
        .status()
        .map_err(|err| {
            CliError::failure(
                "io_error",
                tf("cli.exec.ssh_start_failed", &[("error", &err.to_string())]),
            )
        })?;
    Ok(Outcome::Exit(exit_code(status)))
}
