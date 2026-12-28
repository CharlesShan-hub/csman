//! `csman-cli` 入口：参数解析、命令分发、输出与退出码。
//!
//! 约定：
//! - 只做参数解析与输出格式，业务逻辑一律调用 `model` / `actions` 等共享实现层；
//! - 不初始化 GPUI、不打开窗口，绝不依赖 `CsmanApp` / `Context`；
//! - stdout 只输出结果（`--json` 时是一个 JSON 信封），人类可读诊断走 stderr。

mod args;
mod backup;
mod context;
mod exec;
mod output;
mod read;
mod secret;
pub(crate) mod skill;
mod transfer;
mod write;

use std::ffi::OsString;

use clap::Parser;
use clap::error::ErrorKind;

use args::{
    BackupCommand, Cli, Command, GroupCommand, LanguageCommand, NoteCommand, ProjectCommand,
    ResourceCommand, SecretCommand, SettingCommand,
};
use output::{CliError, EXIT_OK, EXIT_USAGE, Response};

/// 命令执行结果：普通输出走 stdout；直接执行的子命令只返回透传的退出码。
enum Outcome {
    Output(Response),
    Exit(i32),
}

/// 从进程参数运行 CLI，返回退出码（由 `src/bin/csman-cli.rs` 交给 `process::exit`）。
pub fn run_from_env() -> i32 {
    // 帮助 / 报错文案在参数解析阶段就要输出，先按配置切语言
    crate::model::apply_language();
    let args: Vec<OsString> = std::env::args_os().collect();
    let want_json = args.iter().any(|arg| arg == "--json");
    let cli = match Cli::try_parse_from(&args) {
        Ok(cli) => cli,
        Err(err) => {
            let kind = err.kind();
            if matches!(kind, ErrorKind::DisplayHelp | ErrorKind::DisplayVersion) {
                print!("{err}");
                return EXIT_OK;
            }
            let rendered = err.to_string();
            if want_json {
                let error = CliError::usage(rendered.trim());
                return output::report_error(&error, true);
            }
            eprint!("{rendered}");
            if !rendered.ends_with('\n') {
                eprintln!();
            }
            eprintln!("{}", output::usage_hint());
            return EXIT_USAGE;
        }
    };
    let json_mode = cli.json;
    match execute(cli.command, json_mode) {
        Ok(Outcome::Output(response)) => match output::print_response(response, json_mode) {
            Ok(()) => EXIT_OK,
            Err(err) => output::report_error(&err, json_mode),
        },
        Ok(Outcome::Exit(code)) => code,
        Err(err) => output::report_error(&err, json_mode),
    }
}

fn execute(command: Command, json_mode: bool) -> Result<Outcome, CliError> {
    match command {
        Command::Version => Ok(Outcome::Output(read::version())),
        Command::Language { command } => match command {
            LanguageCommand::List => Ok(Outcome::Output(read::language_list())),
            LanguageCommand::Set { code } => write::language_set(&code).map(Outcome::Output),
        },
        Command::Project { command } => match command {
            ProjectCommand::List { group, search } => Ok(Outcome::Output(read::project_list(
                group.as_deref(),
                search.as_deref(),
            )?)),
            ProjectCommand::Show { project } => Ok(Outcome::Output(read::project_show(&project)?)),
            ProjectCommand::Add {
                name,
                path,
                group,
                description,
                dry_run,
            } => write::project_add(
                &name,
                &path,
                group.as_deref(),
                description.as_deref(),
                dry_run,
            )
            .map(Outcome::Output),
            ProjectCommand::Edit {
                project,
                name,
                path,
                group,
                description,
                default_script,
                dry_run,
            } => write::project_edit(
                &project,
                name.as_deref(),
                path.as_deref(),
                group.as_deref(),
                description.as_deref(),
                default_script.as_deref(),
                dry_run,
            )
            .map(Outcome::Output),
            ProjectCommand::Remove {
                project,
                yes,
                dry_run,
            } => write::project_remove(&project, yes, dry_run).map(Outcome::Output),
        },
        Command::Note { command } => match command {
            NoteCommand::List { project } => Ok(Outcome::Output(read::note_list(&project)?)),
            NoteCommand::Show { project, title } => {
                Ok(Outcome::Output(read::note_show(&project, &title)?))
            }
            NoteCommand::Set {
                project,
                title,
                file,
                dry_run,
            } => write::note_set(&project, &title, &file, dry_run).map(Outcome::Output),
            NoteCommand::Remove {
                project,
                title,
                yes,
                dry_run,
            } => write::note_remove(&project, &title, yes, dry_run).map(Outcome::Output),
        },
        Command::Doctor { project } => Ok(Outcome::Output(read::doctor(project.as_deref())?)),
        Command::Skill { dir, install } => {
            if install || dir.is_some() {
                skill::install(dir.as_deref()).map(Outcome::Output)
            } else {
                Ok(Outcome::Output(skill::print()))
            }
        }
        Command::Run {
            project,
            script,
            arg,
            print,
        } => exec::run(&project, script.as_deref(), &arg, print, json_mode),
        Command::Ssh {
            project,
            connection,
            print,
            remote,
        } => exec::ssh(&project, connection.as_deref(), &remote, print, json_mode),
        Command::Setting { command } => match command {
            SettingCommand::List => Ok(Outcome::Output(read::setting_list()?)),
            SettingCommand::Set {
                key,
                value,
                dry_run,
            } => write::setting_set(&key, &value, dry_run).map(Outcome::Output),
        },
        Command::Group { command } => match command {
            GroupCommand::List => Ok(Outcome::Output(read::group_list()?)),
            GroupCommand::Add { name } => write::group_add(&name).map(Outcome::Output),
            GroupCommand::Rename {
                name,
                new_name,
                dry_run,
            } => write::group_rename(&name, &new_name, dry_run).map(Outcome::Output),
            GroupCommand::Remove {
                name,
                yes,
                dry_run,
            } => write::group_remove(&name, yes, dry_run).map(Outcome::Output),
        },
        Command::Resource { command } => match *command {
            ResourceCommand::List { project, kind } => Ok(Outcome::Output(read::resource_list(
                project.as_deref(),
                kind.as_deref(),
            )?)),
            ResourceCommand::Add {
                kind,
                name,
                project,
                fields,
                dry_run,
            } => write::resource_add(&kind, &name, project.as_deref(), &fields, dry_run)
                .map(Outcome::Output),
            ResourceCommand::Edit {
                kind,
                name,
                project,
                new_name,
                fields,
                dry_run,
            } => write::resource_edit(
                &kind,
                &name,
                project.as_deref(),
                new_name.as_deref(),
                &fields,
                dry_run,
            )
            .map(Outcome::Output),
            ResourceCommand::Remove {
                kind,
                name,
                project,
                yes,
                dry_run,
            } => write::resource_remove(&kind, &name, project.as_deref(), yes, dry_run)
                .map(Outcome::Output),
        },
        Command::Secret { command } => match command {
            SecretCommand::Get {
                project,
                key,
                connection,
            } => secret::get(project.as_deref(), key.as_deref(), connection.as_deref())
                .map(Outcome::Output),
            SecretCommand::Set {
                project,
                key,
                connection,
                value_stdin,
                description,
                dry_run,
            } => write::secret_set(
                project.as_deref(),
                key.as_deref(),
                connection.as_deref(),
                value_stdin,
                description.as_deref(),
                dry_run,
            )
            .map(Outcome::Output),
            SecretCommand::Remove {
                project,
                key,
                connection,
                yes,
                dry_run,
            } => write::secret_remove(
                project.as_deref(),
                key.as_deref(),
                connection.as_deref(),
                yes,
                dry_run,
            )
            .map(Outcome::Output),
        },
        Command::Backup { command } => match command {
            BackupCommand::Create {
                output,
                hint,
                password_stdin,
            } => backup::create(output.as_deref(), hint.as_deref(), password_stdin)
                .map(Outcome::Output),
            BackupCommand::Info { file } => backup::info(&file).map(Outcome::Output),
            BackupCommand::Restore {
                file,
                password_stdin,
                yes,
            } => backup::restore(&file, password_stdin, yes).map(Outcome::Output),
        },
        Command::Export {
            project,
            kind,
            name,
            with_password,
        } => transfer::export(&project, &kind, &name, with_password).map(Outcome::Output),
        Command::Import { project, file, yes } => {
            transfer::import(&project, &file, yes).map(Outcome::Output)
        }
    }
}
