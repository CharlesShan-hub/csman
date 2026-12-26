//! 安装支持：判定当前 exe 是「已安装的」还是「裸的（未引导过）」，以及一键安装流程。
//!
//! 约定：
//! - exe 旁的 `install.json` 是安装标记；「安装到本机」和「先直接用」都会写它，
//!   所以用户只会看到一次安装引导。
//! - `install.json` 的 `data_dir` 记录自定义数据目录；`model::config_dir()`
//!   启动时优先读它，没有就用默认 `~/.csman`。
//! - 安装动作 = 复制自身到目标目录 + 建 `assets/custom/themes/`（自定义主题的落点）
//!   + 写标记（+ 可选加入用户 PATH）。资源已嵌入 exe，无需写出内置 assets。
//! - debug 构建（开发时）永远视为已安装，不弹安装引导。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::infra::i18n::tf;

/// exe 旁的安装标记。
#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct InstallMarker {
    #[serde(default)]
    pub version: String,
    /// 自定义数据目录；缺省 = 默认 ~/.csman。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data_dir: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub installed_at: Option<String>,
}

pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn marker_path() -> PathBuf {
    exe_dir().join("install.json")
}

pub fn read_marker() -> Option<InstallMarker> {
    let text = std::fs::read_to_string(marker_path()).ok()?;
    serde_json::from_str(&text).ok()
}

/// 写安装标记到指定目录（安装流程写到目标目录；「先直接用」写到当前 exe 旁）。
pub fn write_marker(dir: &Path, marker: &InstallMarker) -> Result<(), String> {
    std::fs::create_dir_all(dir)
        .map_err(|e| tf("install.err_create_dir", &[("error", &e.to_string())]))?;
    let text = serde_json::to_string_pretty(marker)
        .map_err(|e| tf("install.err_encode_marker", &[("error", &e.to_string())]))?;
    std::fs::write(dir.join("install.json"), text)
        .map_err(|e| tf("install.err_write_marker", &[("error", &e.to_string())]))
}

/// 自定义数据目录（install.json 的 data_dir）；目录不存在时忽略并回退默认，
/// 避免用户挪走目录后程序找不到数据。
pub fn data_dir_override() -> Option<PathBuf> {
    let dir = PathBuf::from(read_marker()?.data_dir?);
    if dir.is_dir() { Some(dir) } else { None }
}

pub fn is_installed() -> bool {
    if cfg!(debug_assertions) {
        return true;
    }
    // macOS 没有自安装流程：.app 拖进 Applications 即装，数据走默认 ~/.csman
    if cfg!(target_os = "macos") {
        return true;
    }
    marker_path().is_file()
}

/// 跨平台打开文件管理器：Windows explorer / macOS open / Linux xdg-open。
pub fn open_in_file_manager(dir: &Path) -> Result<(), String> {
    let cmd = if cfg!(target_os = "windows") {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    std::process::Command::new(cmd)
        .arg(dir)
        .spawn()
        .map(|_| ())
        .map_err(|e| tf("install.err_open_dir", &[("error", &e.to_string())]))
}

/// 建议的安装位置：%LOCALAPPDATA%\Programs\csman
pub fn suggested_install_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(|base| PathBuf::from(base).join("Programs").join("csman"))
        .unwrap_or_else(|| exe_dir().join("csman"))
}

/// 当前生效的数据目录（安装前调用；此时 override 通常还没有）。
pub fn current_data_dir() -> PathBuf {
    crate::model::config_dir()
}

/// 安装：复制自身 + 建 assets/custom/themes（自定义主题落点）+ 写标记（+ 可选加入用户 PATH）。
/// 返回安装后的 exe 路径。目标目录必须为空（本目录覆盖安装除外），避免把
/// 用户的目录搞得乱七八糟。
pub fn install_into(
    install_dir: &Path,
    data_dir: Option<&str>,
    add_path: bool,
) -> Result<PathBuf, String> {
    let current = std::env::current_exe()
        .map_err(|e| tf("install.err_locate_exe", &[("error", &e.to_string())]))?;
    ensure_empty_target(install_dir, current.parent())?;
    std::fs::create_dir_all(install_dir).map_err(|e| {
        tf(
            "install.err_create_install_dir",
            &[("error", &e.to_string())],
        )
    })?;

    let target_exe = install_dir.join("csman.exe");
    if target_exe != current {
        std::fs::copy(&current, &target_exe)
            .map_err(|e| tf("install.err_copy_exe", &[("error", &e.to_string())]))?;
    }
    copy_sibling_cli(current.parent(), install_dir)?;
    std::fs::create_dir_all(install_dir.join("assets").join("custom").join("themes")).map_err(
        |e| {
            tf(
                "install.err_create_assets_dir",
                &[("error", &e.to_string())],
            )
        },
    )?;

    write_marker(
        install_dir,
        &InstallMarker {
            version: env!("CARGO_PKG_VERSION").to_string(),
            data_dir: data_dir
                .filter(|s| !s.trim().is_empty())
                .map(str::to_string),
            installed_at: Some(timestamp()),
        },
    )?;

    if add_path {
        crate::infra::path_env::toggle_user_path(install_dir, true)?;
    }
    Ok(target_exe)
}

/// 安装时把同目录的命令行程序一起带过去（缺失时跳过，兼容旧包 / 测试环境）。
fn copy_sibling_cli(current_dir: Option<&Path>, install_dir: &Path) -> Result<(), String> {
    let Some(dir) = current_dir else {
        return Ok(());
    };
    let cli_name = if cfg!(target_os = "windows") {
        "csman-cli.exe"
    } else {
        "csman-cli"
    };
    let source = dir.join(cli_name);
    if !source.is_file() {
        return Ok(());
    }
    let target = install_dir.join(cli_name);
    if target == source {
        return Ok(());
    }
    std::fs::copy(&source, &target)
        .map(|_| ())
        .map_err(|e| tf("install.err_copy_cli", &[("error", &e.to_string())]))
}

/// 把旧数据目录的 yaml 搬到自定义数据目录（老用户选择自定义位置时）。
/// 返回复制的文件数；目标里已有的文件不覆盖。
pub fn copy_data_files(from: &Path, to: &Path) -> Result<usize, String> {
    let names = [
        "projects.yaml",
        "connections.yaml",
        "editors.yaml",
        "config.yaml",
    ];
    std::fs::create_dir_all(to)
        .map_err(|e| tf("install.err_create_data_dir", &[("error", &e.to_string())]))?;
    let mut copied = 0;
    for name in names {
        let source = from.join(name);
        if !source.is_file() {
            continue;
        }
        let target = to.join(name);
        if target.is_file() {
            continue;
        }
        std::fs::copy(&source, &target).map_err(|e| {
            tf(
                "install.err_copy_named_file",
                &[("name", name), ("error", &e.to_string())],
            )
        })?;
        copied += 1;
    }
    Ok(copied)
}

/// 启动安装后的程序并退出当前进程。
pub fn launch_and_exit(exe: &Path) -> Result<(), String> {
    std::process::Command::new(exe)
        .current_dir(exe.parent().unwrap_or(exe))
        .spawn()
        .map_err(|e| tf("install.err_launch_installed", &[("error", &e.to_string())]))?;
    std::process::exit(0);
}

/// 清理旧安装目录。Windows：起一个脱离的 cmd 后台任务，约 2 秒后 `rd /s /q`
/// 整个目录（运行中的 exe 删不掉，必须等退出；用 ping 做延迟，timeout 需要
/// 控制台 stdin，在无控制台的隐藏进程里会直接报错退出。各 token 分开传给
/// cmd：整串传会被 Rust 的 `\"` 转义搞坏，cmd 不认这种转义，`rd` 会拿不到
/// 正确路径而悄悄失败）。Unix：允许删除运行中的程序自己，直接同步删。
pub fn remove_dir_delayed(dir: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::process::Command::new("cmd")
            .args([
                "/C",
                "ping",
                "-n",
                "3",
                "127.0.0.1",
                ">nul",
                "&",
                "rd",
                "/s",
                "/q",
            ])
            .arg(dir)
            .creation_flags(DETACHED_PROCESS | CREATE_NO_WINDOW)
            .spawn()
            .map(|_| ())
            .map_err(|e| tf("install.err_schedule_cleanup", &[("error", &e.to_string())]))
    }
    #[cfg(not(target_os = "windows"))]
    {
        std::fs::remove_dir_all(dir)
            .map_err(|e| tf("install.err_cleanup_old_dir", &[("error", &e.to_string())]))
    }
}

/// 移动安装收尾：新位置程序启动成功 → 延迟删除旧目录 → 退出当前进程。
/// 新程序的工作目录设为它自己的位置，否则它会踩着旧目录，`rd` 删不掉。
pub fn move_and_replace(old_dir: &Path, exe: &Path) -> Result<(), String> {
    std::process::Command::new(exe)
        .current_dir(exe.parent().unwrap_or(exe))
        .spawn()
        .map_err(|e| tf("install.err_launch_new", &[("error", &e.to_string())]))?;
    remove_dir_delayed(old_dir)?;
    std::process::exit(0);
}

/// 目标目录必须是空文件夹（或还不存在）；exe 自己所在的目录豁免（就地覆盖安装）。
fn ensure_empty_target(target: &Path, current_dir: Option<&Path>) -> Result<(), String> {
    if current_dir == Some(target) {
        return Ok(());
    }
    match std::fs::read_dir(target) {
        Ok(mut entries) => {
            if entries.next().is_some() {
                return Err(tf(
                    "install.err_target_not_empty",
                    &[("path", &target.display().to_string())],
                ));
            }
            Ok(())
        }
        Err(_) => Ok(()), // 目录不存在 → 创建后即为空
    }
}

/// 移动安装：把整个旧文件夹复制到新位置（csman.exe、install.json、assets/custom
/// 和用户放进去的所有东西都随行），并把新标记里的数据目录改写为新位置。
/// 返回新 exe 路径。目标必须为空文件夹。
pub fn move_install_to(old_dir: &Path, target: &Path) -> Result<PathBuf, String> {
    let current = std::env::current_exe()
        .map_err(|e| tf("install.err_locate_exe", &[("error", &e.to_string())]))?;
    ensure_empty_target(target, current.parent())?;
    let mut copied = 0;
    copy_tree(old_dir, target, &mut copied)
        .map_err(|e| tf("install.err_copy_folder", &[("error", &e)]))?;

    // 数据目录如果就在旧文件夹里，随文件夹一起搬：改写新标记指向新位置，
    // 这样删掉旧目录时数据不会丢。
    let marker_path = target.join("install.json");
    let mut marker = std::fs::read_to_string(&marker_path)
        .ok()
        .and_then(|text| serde_json::from_str::<InstallMarker>(&text).ok())
        .unwrap_or_default();
    if let Some(data_dir) = &marker.data_dir
        && let Ok(rest) = Path::new(data_dir).strip_prefix(old_dir)
    {
        marker.data_dir = Some(target.join(rest).display().to_string());
        write_marker(target, &marker)?;
    }
    Ok(target.join("csman.exe"))
}

fn copy_tree(dir: &Path, to: &Path, count: &mut usize) -> Result<(), String> {
    std::fs::create_dir_all(to)
        .map_err(|e| tf("install.err_create_dir", &[("error", &e.to_string())]))?;
    let entries = std::fs::read_dir(dir).map_err(|e| {
        tf(
            "install.err_read_dir",
            &[
                ("path", &dir.display().to_string()),
                ("error", &e.to_string()),
            ],
        )
    })?;
    for entry in entries {
        let entry =
            entry.map_err(|e| tf("install.err_read_entry", &[("error", &e.to_string())]))?;
        let path = entry.path();
        let target = to.join(entry.file_name());
        if path.is_dir() {
            copy_tree(&path, &target, count)?;
        } else {
            std::fs::copy(&path, &target).map_err(|e| {
                tf(
                    "install.err_copy_path",
                    &[
                        ("path", &path.display().to_string()),
                        ("error", &e.to_string()),
                    ],
                )
            })?;
            *count += 1;
        }
    }
    Ok(())
}

fn timestamp() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // 不引入 chrono：ISO 风格的本地时间由前端展示时不需要，标记只用于排查
    format!("{secs}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "csman-install-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.subsec_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn marker_roundtrip_with_data_dir() {
        let dir = temp_dir();
        let marker = InstallMarker {
            version: "0.7.0".into(),
            data_dir: Some("D:\\csman-data".into()),
            installed_at: Some("42".into()),
        };
        write_marker(&dir, &marker).unwrap();
        let text = std::fs::read_to_string(dir.join("install.json")).unwrap();
        let parsed: InstallMarker = serde_json::from_str(&text).unwrap();
        assert_eq!(parsed.data_dir.as_deref(), Some("D:\\csman-data"));
        assert_eq!(parsed.version, "0.7.0");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn marker_roundtrip_without_data_dir() {
        let dir = temp_dir();
        let marker = InstallMarker {
            version: env!("CARGO_PKG_VERSION").into(),
            ..Default::default()
        };
        write_marker(&dir, &marker).unwrap();
        let text = std::fs::read_to_string(dir.join("install.json")).unwrap();
        // data_dir 缺省时不写字段，文件保持最小
        assert!(!text.contains("data_dir"));
        let parsed: InstallMarker = serde_json::from_str(&text).unwrap();
        assert!(parsed.data_dir.is_none());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn copy_data_files_skips_existing_and_missing() {
        let from = temp_dir();
        let to = temp_dir();
        std::fs::write(from.join("projects.yaml"), "projects: []").unwrap();
        std::fs::write(to.join("projects.yaml"), "projects: []").unwrap();
        std::fs::write(from.join("config.yaml"), "logo: 牛奶猫").unwrap();

        let copied = copy_data_files(&from, &to).unwrap();
        assert_eq!(copied, 1, "只复制目标里没有的 config.yaml");
        assert_eq!(
            std::fs::read_to_string(to.join("projects.yaml")).unwrap(),
            "projects: []",
            "目标已有的文件不覆盖"
        );
        std::fs::remove_dir_all(&from).ok();
        std::fs::remove_dir_all(&to).ok();
    }

    #[test]
    fn move_install_to_rejects_non_empty_target() {
        let old = temp_dir();
        let target = temp_dir();
        std::fs::write(old.join("install.json"), r#"{"version":"0.8.0"}"#).unwrap();
        std::fs::write(target.join("occupied.txt"), "x").unwrap();

        let err = move_install_to(&old, &target).unwrap_err();
        assert!(err.contains("不是空的"));
        std::fs::remove_dir_all(&old).ok();
        std::fs::remove_dir_all(&target).ok();
    }

    #[test]
    fn move_install_to_copies_all_and_rewrites_inner_data_dir() {
        let old = temp_dir();
        let target = temp_dir();
        std::fs::write(old.join("csman.exe"), "fake").unwrap();
        std::fs::create_dir_all(old.join("assets").join("custom")).unwrap();
        std::fs::write(old.join("assets").join("custom").join("theme.json"), "{}").unwrap();
        let data_dir = old.join("mydata");
        std::fs::create_dir_all(&data_dir).unwrap();
        write_marker(
            &old,
            &InstallMarker {
                version: "0.8.0".into(),
                data_dir: Some(data_dir.display().to_string()),
                installed_at: None,
            },
        )
        .unwrap();

        let exe = move_install_to(&old, &target).unwrap();
        assert!(
            exe.file_name()
                .map(|name| name == "csman.exe")
                .unwrap_or(false)
        );
        assert!(target.join("csman.exe").is_file());
        assert!(
            target
                .join("assets")
                .join("custom")
                .join("theme.json")
                .is_file()
        );
        let marker = std::fs::read_to_string(target.join("install.json")).unwrap();
        let parsed: InstallMarker = serde_json::from_str(&marker).unwrap();
        let expected = target.join("mydata").display().to_string();
        assert_eq!(parsed.data_dir.as_deref(), Some(expected.as_str()));
        std::fs::remove_dir_all(&old).ok();
        std::fs::remove_dir_all(&target).ok();
    }

    #[test]
    fn move_install_to_keeps_external_data_dir() {
        let old = temp_dir();
        let target = temp_dir();
        let external = temp_dir();
        write_marker(
            &old,
            &InstallMarker {
                data_dir: Some(external.display().to_string()),
                ..Default::default()
            },
        )
        .unwrap();

        move_install_to(&old, &target).unwrap();
        let marker = std::fs::read_to_string(target.join("install.json")).unwrap();
        let parsed: InstallMarker = serde_json::from_str(&marker).unwrap();
        assert_eq!(
            parsed.data_dir.as_deref(),
            Some(external.display().to_string().as_str())
        );
        std::fs::remove_dir_all(&old).ok();
        std::fs::remove_dir_all(&target).ok();
        std::fs::remove_dir_all(&external).ok();
    }

    #[test]
    fn copy_sibling_cli_copies_when_present_and_skips_missing() {
        let source = temp_dir();
        let target = temp_dir();
        let cli_name = if cfg!(target_os = "windows") {
            "csman-cli.exe"
        } else {
            "csman-cli"
        };

        // 同目录没有 cli：不报错、不产生文件
        copy_sibling_cli(Some(&source), &target).unwrap();
        assert!(std::fs::read_dir(&target).unwrap().next().is_none());

        std::fs::write(source.join(cli_name), "cli-bytes").unwrap();
        copy_sibling_cli(Some(&source), &target).unwrap();
        assert_eq!(
            std::fs::read_to_string(target.join(cli_name)).unwrap(),
            "cli-bytes"
        );

        // 就地安装（源目录 = 目标目录）不报错
        copy_sibling_cli(Some(&target), &target).unwrap();
        assert_eq!(
            std::fs::read_to_string(target.join(cli_name)).unwrap(),
            "cli-bytes"
        );

        std::fs::remove_dir_all(&source).ok();
        std::fs::remove_dir_all(&target).ok();
    }

    #[test]
    fn remove_dir_delayed_deletes_dir_later() {
        let dir = temp_dir();
        std::fs::write(dir.join("a.txt"), "x").unwrap();
        remove_dir_delayed(&dir).unwrap();
        std::thread::sleep(std::time::Duration::from_secs(6));
        assert!(!dir.exists(), "延迟删除应当把整个目录清掉");
    }
}
