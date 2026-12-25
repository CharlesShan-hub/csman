//! `skill` 命令：输出或安装给 AI 助手使用的 Skill 文档（`SKILL.md`）。

use std::path::{Path, PathBuf};

use serde_json::json;

use crate::cli::output::{CliError, Response};
use crate::infra::i18n::{t, tf};

/// 技能名，同时用作技能目录名。
const SKILL_NAME: &str = "csman";

/// 内置技能文档（源文件 `skills/csman/SKILL.md`）。
pub const SKILL_MD: &str = include_str!("../../skills/csman/SKILL.md");

/// 打印技能文档；`--json` 时把正文放进统一信封。
pub fn print() -> Response {
    Response::new(
        json!({ "name": SKILL_NAME, "content": SKILL_MD }),
        SKILL_MD.to_string(),
    )
}

/// 把技能文档写进 `<技能根目录>/csman/SKILL.md`。
/// `dir` 为 None 时自动挑选当前用户已有的 AI 技能目录。
pub fn install(dir: Option<&Path>) -> Result<Response, CliError> {
    let root = match dir {
        Some(dir) => dir.to_path_buf(),
        None => default_skills_dir()?,
    };
    let target_dir = root.join(SKILL_NAME);
    let target = target_dir.join("SKILL.md");
    std::fs::create_dir_all(&target_dir).map_err(|err| {
        let error = err.to_string();
        CliError::failure(
            "io_error",
            tf("cli.skill.create_dir_failed", &[("error", &error)]),
        )
    })?;
    std::fs::write(&target, SKILL_MD).map_err(|err| {
        let error = err.to_string();
        CliError::failure(
            "io_error",
            tf("cli.skill.write_file_failed", &[("error", &error)]),
        )
    })?;
    let display = target.display().to_string();
    Ok(Response::new(
        json!({ "name": SKILL_NAME, "path": display, "installed": true }),
        tf("cli.skill.installed", &[("path", &display)]),
    ))
}

/// 自动挑选技能根目录：优先已存在的 Trae / Claude 用户技能目录，
/// 都没有时按 Trae 新版目录创建。
fn default_skills_dir() -> Result<PathBuf, CliError> {
    let home = crate::model::home_dir_opt()
        .ok_or_else(|| CliError::failure("io_error", t("cli.skill.home_dir_unknown")))?;
    let candidates: [PathBuf; 3] = [
        PathBuf::from(".trae-cn").join("skills"),
        PathBuf::from(".trae").join("skills"),
        PathBuf::from(".claude").join("skills"),
    ];
    if let Some(found) = candidates
        .iter()
        .map(|rel| home.join(rel))
        .find(|dir| dir.is_dir())
    {
        return Ok(found);
    }
    Ok(home.join(&candidates[0]))
}
