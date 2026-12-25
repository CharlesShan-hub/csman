//! CLI 共享上下文：读取全部数据与按名查找项目。

use std::path::{Path, PathBuf};

use super::output::CliError;
use crate::infra::i18n::tf;
use crate::model::{self, ConfigFile, Connection, Editor, Project};

pub struct Loaded {
    pub projects: Vec<Project>,
    pub connections: Vec<Connection>,
    pub editors: Vec<Editor>,
    pub config: ConfigFile,
}

pub fn load() -> Result<Loaded, CliError> {
    let (projects, connections, editors, config) =
        model::load_all().map_err(|err| CliError::failure("config_error", err))?;
    Ok(Loaded {
        projects,
        connections,
        editors,
        config,
    })
}

pub fn find_project<'a>(projects: &'a [Project], name: &str) -> Result<&'a Project, CliError> {
    let key = name.trim();
    projects
        .iter()
        .find(|project| project.name == key)
        .or_else(|| {
            projects
                .iter()
                .find(|project| project.name.eq_ignore_ascii_case(key))
        })
        .ok_or_else(|| {
            CliError::failure(
                "not_found",
                tf("cli.context.project_not_found", &[("name", key)]),
            )
        })
}

/// 执行类命令需要真实存在的项目目录作为工作目录。
pub fn ensure_project_dir(project: &Project) -> Result<PathBuf, CliError> {
    let path = Path::new(&project.path);
    if !path.is_dir() {
        return Err(CliError::failure(
            "path_not_found",
            tf(
                "cli.context.project_dir_missing",
                &[("name", &project.name), ("path", &project.path)],
            ),
        ));
    }
    Ok(path.to_path_buf())
}
