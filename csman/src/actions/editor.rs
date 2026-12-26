use std::fs;

use crate::model::home_dir;

use super::*;
use crate::infra::i18n::{t, tf};

// ---------- 编辑器 ----------

fn expand_path(raw: &str) -> PathBuf {
    let raw = raw.trim();
    if raw == "~" {
        return home_dir();
    }
    if let Some(rest) = raw.strip_prefix("~/").or_else(|| raw.strip_prefix("~\\")) {
        return home_dir().join(rest);
    }
    PathBuf::from(expand_env(raw))
}

#[cfg(windows)]
fn resolve_lnk(path: &Path) -> Option<String> {
    let escaped = path.display().to_string().replace('\'', "''");
    let script =
        format!("(New-Object -ComObject WScript.Shell).CreateShortcut('{escaped}').TargetPath");
    let output = Command::new("powershell")
        .args(["-NoProfile", "-Command", &script])
        .output()
        .ok()?;
    let target = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if target.is_empty() {
        None
    } else {
        Some(target)
    }
}

#[cfg(not(windows))]
fn resolve_lnk(_path: &Path) -> Option<String> {
    None
}

/// 把用户给的路径解析成真实 exe：exe 原样、.lnk 解析目标、文件夹里找。
pub fn resolve_editor_path(raw: &str) -> Result<String, String> {
    let path = expand_path(raw);
    if path.is_file() {
        if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("lnk"))
        {
            let target = resolve_lnk(&path);
            if let Some(target) = target.filter(|t| Path::new(t).is_file()) {
                return Ok(target);
            }
            let missing = resolve_lnk(&path).unwrap_or_else(|| path.display().to_string());
            return Err(tf(
                "actions.editor.shortcut_target_missing",
                &[("path", &missing)],
            ));
        }
        return Ok(path.display().to_string());
    }
    if path.is_dir() {
        let mut shortcuts: Vec<PathBuf> = fs::read_dir(&path)
            .map_err(|e| {
                tf(
                    "actions.editor.read_dir_failed",
                    &[("error", &e.to_string())],
                )
            })?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|p| {
                p.extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("lnk"))
                    && !is_uninstaller(p)
            })
            .collect();
        shortcuts.sort();
        for shortcut in shortcuts {
            if let Some(target) = resolve_lnk(&shortcut)
                && target.to_ascii_lowercase().ends_with(".exe")
                && Path::new(&target).is_file()
            {
                return Ok(target);
            }
        }
        let mut executables: Vec<PathBuf> = fs::read_dir(&path)
            .map_err(|e| {
                tf(
                    "actions.editor.read_dir_failed",
                    &[("error", &e.to_string())],
                )
            })?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|p| {
                p.is_file()
                    && p.extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
                    && !is_uninstaller(p)
            })
            .collect();
        executables.sort();
        if let Some(exe) = executables.first() {
            return Ok(exe.display().to_string());
        }
        let dir = path.display().to_string();
        return Err(tf("actions.editor.no_exe_or_lnk", &[("path", &dir)]));
    }
    let missing = path.display().to_string();
    Err(tf("actions.editor.path_missing", &[("path", &missing)]))
}

fn is_uninstaller(path: &Path) -> bool {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();
    stem.contains("uninstall") || stem.contains("卸载")
}

fn editor_candidates() -> [&'static str; 4] {
    [
        r"%LOCALAPPDATA%\Programs\Microsoft VS Code\Code.exe",
        r"%LOCALAPPDATA%\Programs\cursor\Cursor.exe",
        r"%LOCALAPPDATA%\Programs\Sublime Text\sublime_text.exe",
        r"%ProgramFiles%\Notepad++\notepad++.exe",
    ]
}

/// 把编辑器名字解析成（可执行文件，附加参数）。
pub fn resolve_editor(name: &str, editors: &[Editor]) -> Result<(String, Vec<String>), String> {
    if let Some(editor) = editors.iter().find(|e| e.name.eq_ignore_ascii_case(name)) {
        let path = resolve_editor_path(&editor.path).map_err(|e| {
            tf(
                "actions.editor.editor_unavailable",
                &[("name", name), ("error", &e)],
            )
        })?;
        return Ok((path, split_args(&editor.args)));
    }
    if let Some(found) = which(name) {
        return Ok((found.display().to_string(), Vec::new()));
    }
    if expand_path(name).is_file() {
        return Ok((resolve_editor_path(name)?, Vec::new()));
    }
    for raw in editor_candidates() {
        let candidate = expand_env(raw);
        if Path::new(&candidate).is_file() {
            return Ok((candidate, Vec::new()));
        }
    }
    Err(t("actions.editor.editor_not_found").into())
}

fn split_args(args: &str) -> Vec<String> {
    args.split_whitespace().map(str::to_string).collect()
}

/// 支持 `--remote wsl+<发行版>` 的 VS Code 系编辑器。
fn supports_wsl_remote(exe: &str) -> bool {
    let stem = Path::new(exe)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(
        stem.as_str(),
        "code" | "code - insiders" | "cursor" | "codium" | "vscodium"
    )
}

pub fn open_editor(path: &Path, editor: &str, editors: &[Editor]) -> Result<(), String> {
    let (exe, args) = resolve_editor(editor, editors)?;
    let mut command = Command::new(&exe);
    command.args(args);
    if supports_wsl_remote(&exe)
        && let Some(wsl) = super::wsl::parse_wsl_unc(&path.to_string_lossy())
    {
        // 编辑器直接接收 WSL UNC 目录常无法打开，改走 WSL Remote。
        command.arg("--remote").arg(format!("wsl+{}", wsl.distro));
        command.arg(&wsl.linux_path);
    } else {
        command.arg(path);
    }
    command
        .spawn()
        .map(|_| ())
        .map_err(|e| tf("actions.editor.launch_failed", &[("error", &e.to_string())]))
}

pub(crate) fn open_target_path(project: &Project, target: &OpenTarget) -> PathBuf {
    let dir = target.dir.trim();
    if dir.is_empty() {
        return PathBuf::from(&project.path);
    }
    let path = Path::new(dir);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        Path::new(&project.path).join(path)
    }
}

// WSL 远程打开只存在于 Windows，非 Windows 平台不编译
#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn recognizes_vscode_family_editors() {
        assert!(supports_wsl_remote(
            r"C:\Program Files\Microsoft VS Code\Code.exe"
        ));
        assert!(supports_wsl_remote("code"));
        assert!(supports_wsl_remote("code.cmd"));
        assert!(supports_wsl_remote(
            r"C:\Users\me\AppData\Local\Programs\cursor\Cursor.exe"
        ));
        assert!(!supports_wsl_remote("notepad++.exe"));
        assert!(!supports_wsl_remote("sublime_text.exe"));
    }
}
