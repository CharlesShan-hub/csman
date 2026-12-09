//! 应用更新：检查 GitHub Release、下载新版本 zip 并替换自身。
//!
//! 资源已全部嵌入 exe（`bundled.rs`），更新只需要替换这一个文件：
//!
//! 1. `GET releases/latest` 拿 `tag_name`，与 `CARGO_PKG_VERSION` 比较；
//! 2. 在 assets 里找 `csman-{tag}-win64.zip`（`build-rust.ps1` 产出，也是
//!    用户手动下载的同一份文件——Release 上只有一个发布物）；
//! 3. 流式下载 zip 到临时目录（带进度回调）；
//! 4. 应用更新：从 zip 里解出 `csman.exe`，当前 exe 先改名 `csman.exe.old`
//!    （Windows 允许改名运行中的 exe），再写入新 exe，失败自动回滚；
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
    format!(
        "csman/{} ({})",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS
    )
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
    pub download_url: String,
}

/// 当前平台的发布 zip 名（与 justfile / build-rust.ps1 的产物名一致）。
/// arch 用 Rust 的 ARCH 命名（aarch64 / x86_64），justfile 在 mac 打包时
/// 把 uname 的 arm64 换算成 aarch64，保证两侧一致。
fn release_zip_name(tag: &str) -> String {
    if cfg!(target_os = "windows") {
        format!("csman-{tag}-win64.zip")
    } else if cfg!(target_os = "macos") {
        format!("csman-{tag}-macos-{}.zip", std::env::consts::ARCH)
    } else {
        format!("csman-{tag}-linux-{}.zip", std::env::consts::ARCH)
    }
}

/// 平台 token：多平台发布时用于宽松回退匹配，避免拿到别的平台的包。
fn platform_token() -> &'static str {
    if cfg!(target_os = "windows") {
        "win64"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    }
}

fn find_zip_asset(release: &Release) -> Option<ReleaseInfo> {
    let expected = release_zip_name(&release.tag_name);
    let token = format!("-{}", platform_token());
    release
        .assets
        .iter()
        .find(|asset| asset.name == expected)
        .or_else(|| {
            release
                .assets
                .iter()
                .find(|asset| {
                    asset.name.starts_with("csman-")
                        && asset.name.ends_with(".zip")
                        && asset.name.contains(&token)
                })
        })
        .map(|asset| ReleaseInfo {
            tag: release.tag_name.clone(),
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
    find_zip_asset(&release)
        .map(Some)
        .ok_or_else(|| {
        format!(
            "发现新版本 {}，但发布页上还没有可用的 zip 更新包",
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

/// 更新包里的二进制名：Windows/Linux zip 是 csman.exe / csman，mac zip 是
/// csman.app/Contents/MacOS/csman——统一按「路径以 /<exe_name> 结尾」匹配。
fn binary_name() -> &'static str {
    if cfg!(target_os = "windows") { "csman.exe" } else { "csman" }
}

/// 当前二进制的备份文件名（更新失败回滚 + 启动时清理都靠它）。
fn backup_name() -> &'static str {
    if cfg!(target_os = "windows") { "csman.exe.old" } else { "csman.old" }
}

/// 从下载好的 zip 里解出主程序到 `to`，返回新程序的字节数。
/// 只认文件名（zip 根目录或任意层级都可以）。
pub fn extract_exe(zip_path: &Path, to: &Path) -> Result<u64, String> {
    let exe_name = binary_name();
    let file =
        std::fs::File::open(zip_path).map_err(|err| format!("打开更新包失败：{err}"))?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|err| format!("读取更新包失败：{err}"))?;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|err| format!("读取更新包条目失败：{err}"))?;
        let name = entry.name().replace('\\', "/");
        let is_exe = name == exe_name || name.ends_with(&format!("/{exe_name}"));
        if !entry.is_file() || !is_exe {
            continue;
        }
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|err| format!("创建临时目录失败：{err}"))?;
        }
        let mut out = std::fs::File::create(to)
            .map_err(|err| format!("创建临时文件失败：{err}"))?;
        std::io::copy(&mut entry, &mut out)
            .map_err(|err| format!("解压失败：{err}"))?;
        out.flush().map_err(|err| format!("解压失败：{err}"))?;
        let size = out
            .metadata()
            .map(|meta| meta.len())
            .map_err(|err| format!("读取解压结果失败：{err}"))?;
        return Ok(size);
    }
    Err(format!("更新包里没有找到 {exe_name}"))
}

/// 把下载好的 zip 应用到当前安装位置：解出主程序 → 备份旧版 → 替换。
/// 返回 (旧版本备份路径, 新程序字节数)。失败时自动回滚改名。
pub fn apply(downloaded_zip: &Path) -> Result<(PathBuf, u64), String> {
    let extracted = temp_dir().join("csman-new.bin");
    let _ = std::fs::remove_file(&extracted);
    let size = extract_exe(downloaded_zip, &extracted)?;
    if size < MIN_EXE_BYTES {
        return Err(format!("解压出的程序不完整（{size} 字节），已放弃替换"));
    }

    let current = std::env::current_exe().map_err(|err| format!("定位当前程序失败：{err}"))?;
    let backup = current.with_file_name(backup_name());
    let _ = std::fs::remove_file(&backup);
    std::fs::rename(&current, &backup).map_err(|err| format!("备份当前版本失败：{err}"))?;
    match std::fs::copy(&extracted, &current) {
        Ok(_) => {
            #[cfg(not(windows))]
            {
                // Unix 上写入的文件不一定保留可执行位，补上再交付
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(
                    &current,
                    std::fs::Permissions::from_mode(0o755),
                );
            }
            Ok((backup, size))
        }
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
        let _ = std::fs::remove_file(exe.with_file_name(backup_name()));
    }
}

/// 下载暂存路径（更新 zip）。
pub fn temp_zip_path() -> PathBuf {
    temp_dir().join("csman-update.zip")
}

/// 测 api.github.com 的往返延迟（更新检查与下载的实际依赖）。
/// 请求 /rate_limit：免鉴权、不计入 API 限额、响应极小。
pub fn ping_github() -> Result<u64, String> {
    let start = std::time::Instant::now();
    let response = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(5))
        .timeout(Duration::from_secs(5))
        .build()
        .get("https://api.github.com/rate_limit")
        .set("User-Agent", &user_agent())
        .call()
        .map_err(|err| format!("{err}"))?;
    let status = response.status();
    let _ = response.into_string();
    if status != 200 {
        return Err(format!("HTTP {status}"));
    }
    Ok(start.elapsed().as_millis() as u64)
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

/// 连通性测试状态（介绍页展示）；失败原因记在状态栏。
#[derive(Clone, Debug)]
pub enum PingPhase {
    /// 未测过。
    Idle,
    Testing,
    /// 往返延迟毫秒数。
    Done(u64),
    Failed(()),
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
        let info = find_zip_asset(&release).unwrap();
        assert_eq!(info.tag, "v0.8.0");
        assert_eq!(info.download_url, "https://x/zip");
    }

    #[test]
    fn find_asset_falls_back() {
        // 宽松回退只认本平台 token，别的平台的包不拿
        let other = if cfg!(target_os = "windows") { "linux" } else { "win64" };
        let release = Release {
            tag_name: "v0.8.0".into(),
            assets: vec![
                Asset {
                    name: format!("csman-v0.8.0-{}.zip", other),
                    browser_download_url: "https://x/other".into(),
                },
                Asset {
                    name: format!("csman-v0.8.0-{}-a.zip", platform_token()),
                    browser_download_url: "https://x/zip".into(),
                },
            ],
        };
        let info = find_zip_asset(&release).unwrap();
        assert_eq!(info.download_url, "https://x/zip");
    }

    #[test]
    fn find_asset_prefers_exact_name() {
        // 平台 token 相同但名字不精确的包（如别的 arch / 旧命名）不抢先，
        // 精确匹配本平台 zip 名优先；Windows 无 arch 段，直接用 release_zip_name
        let expected = release_zip_name("v0.9.0");
        let release = Release {
            tag_name: "v0.9.0".into(),
            assets: vec![
                Asset {
                    name: format!("csman-v0.9.0-{}-999.zip", platform_token()),
                    browser_download_url: "https://x/generic".into(),
                },
                Asset {
                    name: expected,
                    browser_download_url: "https://x/exact".into(),
                },
            ],
        };
        let info = find_zip_asset(&release).unwrap();
        assert_eq!(info.download_url, "https://x/exact");
    }

    #[test]
    fn extract_exe_pulls_exe_from_zip() {
        let exe_name = binary_name();
        let dir = std::env::temp_dir().join(format!(
            "csman-ut-zip-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let zip_path = dir.join("pkg.zip");
        let file = std::fs::File::create(&zip_path).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        let options: zip::write::FileOptions<'_, ()> =
            zip::write::FileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        // 任意层级的同名二进制都认（mac 的 csman.app/Contents/MacOS/csman）
        let entry_name = if cfg!(target_os = "macos") {
            format!("csman.app/Contents/MacOS/{exe_name}")
        } else {
            exe_name.to_string()
        };
        writer.start_file(&entry_name, options).unwrap();
        std::io::Write::write_all(&mut writer, &vec![7u8; 2_000_000]).unwrap();
        writer.finish().unwrap();

        let out = dir.join("extracted.bin");
        let size = extract_exe(&zip_path, &out).unwrap();
        assert_eq!(size, 2_000_000);
        assert_eq!(std::fs::metadata(&out).unwrap().len(), 2_000_000);

        // 缺主程序的 zip 报错
        let empty_zip = dir.join("empty.zip");
        let file = std::fs::File::create(&empty_zip).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        writer
            .start_file("readme.txt", options)
            .unwrap();
        std::io::Write::write_all(&mut writer, b"hi").unwrap();
        writer.finish().unwrap();
        assert!(extract_exe(&empty_zip, &dir.join("x.bin")).is_err());

        std::fs::remove_dir_all(&dir).ok();
    }
}
