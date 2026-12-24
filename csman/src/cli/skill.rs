//! `skill` 命令：输出或安装给 AI 助手使用的 Skill 文档（`SKILL.md`）。

use std::path::{Path, PathBuf};

use serde_json::json;

use crate::cli::output::{CliError, Response};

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
    std::fs::create_dir_all(&target_dir)
        .map_err(|err| CliError::failure("io_error", format!("创建技能目录失败：{err}")))?;
    std::fs::write(&target, SKILL_MD)
        .map_err(|err| CliError::failure("io_error", format!("写入技能文件失败：{err}")))?;
    let display = target.display().to_string();
    Ok(Response::new(
        json!({ "name": SKILL_NAME, "path": display, "installed": true }),
        format!("已安装 csman Skill 到：{display}"),
    ))
}

/// 自动挑选技能根目录：优先已存在的 Trae / Claude 用户技能目录，
/// 都没有时按 Trae 新版目录创建。
fn default_skills_dir() -> Result<PathBuf, CliError> {
    let home = crate::model::home_dir_opt().ok_or_else(|| {
        CliError::failure("io_error", "无法确定用户目录，请用 --dir 指定技能目录")
    })?;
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
