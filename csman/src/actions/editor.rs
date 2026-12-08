use std::fs;

use super::*;

// ---------- 编辑器 ----------

fn home_dir() -> PathBuf {
    env::var_os("USERPROFILE")
        .or_else(|| env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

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
    let script = format!(
        "(New-Object -ComObject WScript.Shell).CreateShortcut('{escaped}').TargetPath"
    );
    let output = Command::new("powershell")
        .args(["-NoProfile", "-Command", &script])
        .output()
        .ok()?;
    let target = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if target.is_empty() { None } else { Some(target) }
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
            return Err(format!(
                "快捷方式目标不存在：{}",
                resolve_lnk(&path).unwrap_or_else(|| path.display().to_string())
            ));
        }
        return Ok(path.display().to_string());
    }
    if path.is_dir() {
        let mut shortcuts: Vec<PathBuf> = fs::read_dir(&path)
            .map_err(|e| format!("读取目录失败：{e}"))?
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
            if let Some(target) = resolve_lnk(&shortcut) {
                if target.to_ascii_lowercase().ends_with(".exe") && Path::new(&target).is_file() {
                    return Ok(target);
                }
            }
        }
        let mut executables: Vec<PathBuf> = fs::read_dir(&path)
            .map_err(|e| format!("读取目录失败：{e}"))?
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
        return Err(format!("目录里没找到 exe 或 lnk：{}", path.display()));
    }
    Err(format!("路径不存在：{}", path.display()))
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
    if let Some(editor) = editors
        .iter()
        .find(|e| e.name.eq_ignore_ascii_case(name))
    {
        let path = resolve_editor_path(&editor.path)
            .map_err(|e| format!("编辑器「{name}」不可用：{e}"))?;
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
    Err("找不到编辑器，请先在设置里注册编辑器".into())
}

fn split_args(args: &str) -> Vec<String> {
    args.split_whitespace().map(str::to_string).collect()
}

pub fn open_editor(
    path: &Path,
    editor: &str,
    editors: &[Editor],
) -> Result<(), String> {
    let (exe, args) = resolve_editor(editor, editors)?;
    let mut command = Command::new(exe);
    command.args(args).arg(path);
    command
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("启动编辑器失败：{e}"))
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
