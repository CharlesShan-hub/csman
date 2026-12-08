//! 应用更新：检查 GitHub Release、下载新 exe 并替换自身。
//!
//! 资源已全部嵌入 exe（`bundled.rs`），更新只需要替换这一个文件：
//!
//! 1. `GET releases/latest` 拿 `tag_name`，与 `CARGO_PKG_VERSION` 比较；
//! 2. 在 assets 里找 `csman-{tag}-win64.exe`（`build-rust.ps1` 产出）；
//! 3. 流式下载到临时目录（带进度回调）；
//! 4. 应用更新：当前 exe 先改名 `csman.exe.old`（Windows 允许改名运行中的
//!    exe），再复制新 exe 到位，失败自动回滚；提示重启后生效；
//! 5. 下次启动清理 `.old`。
//!
//! HTTP 用 ureq（同步阻塞）：检查与下载都跑在 GPUI 的后台线程上，
//! 不占 UI 线程；代理走 HTTP_PROXY / HTTPS_PROXY / ALL_PROXY 环境变量。

use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;

const RELEASE_API: &str = "https://api.github.com/repos/CharlesShan-hub/csman/releases/latest";

fn user_agent() -> String {
    format!("csman/{} (Windows)", env!("CARGO_PKG_VERSION"))
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout(Duration::from_secs(300))
        .build()
}

// ---------- GitHub API ----------

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
}

/// 介绍页展示用的发布信息（不保留完整 Release 结构）。
#[derive(Clone, Debug)]
pub struct ReleaseInfo {
    pub tag: String,
    pub asset_name: String,
    pub download_url: String,
}

fn find_exe_asset(release: &Release) -> Option<ReleaseInfo> {
    let expected = format!("csman-{}-win64.exe", release.tag_name);
    release
        .assets
        .iter()
        .find(|asset| asset.name == expected)
        .or_else(|| {
            release.assets.iter().find(|asset| {
                asset.name.starts_with("csman-") && asset.name.ends_with(".exe")
            })
        })
        .map(|asset| ReleaseInfo {
            tag: release.tag_name.clone(),
            asset_name: asset.name.clone(),
            download_url: asset.browser_download_url.clone(),
        })
}

/// 查询最新 release。有可用更新返回 `Some(ReleaseInfo)`。
pub fn latest_release() -> Result<Option<ReleaseInfo>, String> {
    let text = agent()
        .get(RELEASE_API)
        .set("Accept", "application/vnd.github+json")
        .set("User-Agent", &user_agent())
        .call()
        .map_err(|err| format!("连接 GitHub 失败：{err}"))?
        .into_string()
        .map_err(|err| format!("读取发布信息失败：{err}"))?;
    let release: Release = serde_json::from_str(&text)
        .map_err(|err| format!("解析发布信息失败：{err}"))?;

    if !version_is_newer(&release.tag_name, env!("CARGO_PKG_VERSION")) {
        return Ok(None);
    }
    find_exe_asset(&release)
        .map(Some)
        .ok_or_else(|| {
        format!(
            "发现新版本 {}，但发布页上还没有可用的 exe 更新包",
            release.tag_name
        )
    })
}

/// 三段数字版本比较：`v1.2.3` 与 `1.2.3` 等价；latest 必须「严格更大」才算有新版。
pub fn version_is_newer(latest: &str, current: &str) -> bool {
    let parse = |value: &str| -> Vec<u64> {
        value
            .trim()
            .trim_start_matches('v')
            .split('.')
            .map(|part| part.trim().parse().unwrap_or(0))
            .collect()
    };
    let (new, old) = (parse(latest), parse(current));
    for i in 0..3 {
        let a = new.get(i).copied().unwrap_or(0);
        let b = old.get(i).copied().unwrap_or(0);
        if a != b {
            return a > b;
        }
    }
    false
}

// ---------- 下载与替换 ----------

fn temp_dir() -> PathBuf {
    std::env::temp_dir().join("csman-update")
}

/// 流式下载（每收到一段就回调一次进度，单位字节）。
pub fn download(
    url: &str,
    to: &Path,
    progress: &mut dyn FnMut(u64, Option<u64>),
) -> Result<(), String> {
    let response = agent()
        .get(url)
        .set("User-Agent", &user_agent())
        .call()
        .map_err(|err| format!("下载失败：{err}"))?;
    let total: Option<u64> = response
        .header("Content-Length")
        .and_then(|value| value.parse().ok());

    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent).map_err(|err| format!("创建临时目录失败：{err}"))?;
    }
    let file = std::fs::File::create(to).map_err(|err| format!("创建临时文件失败：{err}"))?;
    let mut writer = BufWriter::new(file);
    let mut reader = response.into_reader();
    let mut buffer = [0u8; 64 * 1024];
    let mut received: u64 = 0;
    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(|err| format!("下载中断：{err}"))?;
        if read == 0 {
            break;
        }
        writer
            .write_all(&buffer[..read])
            .map_err(|err| format!("写入临时文件失败：{err}"))?;
        received += read as u64;
        progress(received, total);
    }
    writer
        .flush()
        .map_err(|err| format!("写入临时文件失败：{err}"))?;
    Ok(())
}

/// 下载文件大小下限（防止把错误页 / 空响应当成新版本）。
const MIN_EXE_BYTES: u64 = 1_000_000;

/// 把下载好的 exe 应用到当前安装位置。
/// 返回旧版本的备份路径（提示文案用）。失败时自动回滚改名。
pub fn apply(downloaded: &Path) -> Result<PathBuf, String> {
    let size = std::fs::metadata(downloaded)
        .map_err(|err| format!("读取下载文件失败：{err}"))?
        .len();
    if size < MIN_EXE_BYTES {
        return Err(format!("下载的文件不完整（{size} 字节），已放弃替换"));
    }

    let current = std::env::current_exe().map_err(|err| format!("定位当前程序失败：{err}"))?;
    let backup = current.with_extension("exe.old");
    let _ = std::fs::remove_file(&backup);
    std::fs::rename(&current, &backup).map_err(|err| format!("备份当前版本失败：{err}"))?;
    match std::fs::copy(downloaded, &current) {
        Ok(_) => Ok(backup),
        Err(err) => {
            let _ = std::fs::rename(&backup, &current);
            Err(format!("写入新版本失败：{err}"))
        }
    }
}

/// 启动新版本并退出当前进程。
pub fn restart() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|err| format!("定位当前程序失败：{err}"))?;
    std::process::Command::new(&exe)
        .spawn()
        .map_err(|err| format!("启动新版本失败：{err}"))?;
    std::process::exit(0);
}

/// 启动时清理上次更新留下的备份。
pub fn cleanup_old() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::fs::remove_file(exe.with_extension("exe.old"));
    }
}

/// 下载暂存路径。
pub fn temp_exe_path() -> PathBuf {
    temp_dir().join("csman-new.exe")
}

// ---------- 介绍页状态 ----------

#[derive(Clone, Debug)]
pub enum Phase {
    /// 未检查过。
    Idle,
    /// 正在查询 GitHub。
    Checking,
    /// 已是最新（带 latest 版本号）。
    UpToDate(String),
    /// 有新版本可下载。
    Available(ReleaseInfo),
    /// 下载中：已收字节 / 总字节。
    Downloading { received: u64, total: Option<u64> },
    /// 已应用更新，等待重启。
    Ready { tag: String, size: u64 },
    /// 失败信息。
    Failed(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_compare() {
        assert!(version_is_newer("v0.8.0", "0.7.0"));
        assert!(version_is_newer("0.7.1", "0.7.0"));
        assert!(version_is_newer("1.0.0", "0.9.9"));
        assert!(!version_is_newer("v0.7.0", "0.7.0"));
        assert!(!version_is_newer("0.6.9", "0.7.0"));
        assert!(!version_is_newer("0.7", "0.7.0"));
    }

    #[test]
    fn find_asset_matches_tag() {
        let release = Release {
            tag_name: "v0.8.0".into(),
            assets: vec![
                Asset {
                    name: "csman-v0.8.0-win64.zip".into(),
                    browser_download_url: "https://x/zip".into(),
                },
                Asset {
                    name: "csman-v0.8.0-win64.exe".into(),
                    browser_download_url: "https://x/exe".into(),
                },
            ],
        };
        let info = find_exe_asset(&release).unwrap();
        assert_eq!(info.tag, "v0.8.0");
        assert_eq!(info.download_url, "https://x/exe");
    }

    #[test]
    fn find_asset_falls_back() {
        let release = Release {
            tag_name: "v0.8.0".into(),
            assets: vec![Asset {
                name: "csman-somewhere.exe".into(),
                browser_download_url: "https://x/exe".into(),
            }],
        };
        assert!(find_exe_asset(&release).is_some());
    }
}
