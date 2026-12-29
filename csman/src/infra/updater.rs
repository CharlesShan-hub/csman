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
//! 不占 UI 线程；代理由 `net` 模块统一解析（config.yaml 的 proxy >
//! 环境变量 > 系统代理（Windows 注册表 / macOS `scutil --proxy`），Linux 用配置或环境变量）。

use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;

use crate::infra::i18n::{t, tf};

const RELEASE_API: &str = "https://api.github.com/repos/CharlesShan-hub/csman/releases/latest";

fn user_agent() -> String {
    format!(
        "csman/{} ({})",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS
    )
}

fn agent() -> ureq::Agent {
    crate::infra::net::agent_builder()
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
            release.assets.iter().find(|asset| {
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
        .map_err(|err| {
            tf(
                "updater.connect_github_failed",
                &[("error", &err.to_string())],
            )
        })?
        .into_string()
        .map_err(|err| {
            tf(
                "updater.read_release_failed",
                &[("error", &err.to_string())],
            )
        })?;
    let release: Release = serde_json::from_str(&text).map_err(|err| {
        tf(
            "updater.parse_release_failed",
            &[("error", &err.to_string())],
        )
    })?;

    if !version_is_newer(&release.tag_name, env!("CARGO_PKG_VERSION")) {
        return Ok(None);
    }
    find_zip_asset(&release).map(Some).ok_or_else(|| {
        tf(
            "updater.no_update_package",
            &[("version", &release.tag_name)],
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
        .map_err(|err| tf("updater.download_failed", &[("error", &err.to_string())]))?;
    let total: Option<u64> = response
        .header("Content-Length")
        .and_then(|value| value.parse().ok());

    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent).map_err(|err| {
            tf(
                "updater.create_temp_dir_failed",
                &[("error", &err.to_string())],
            )
        })?;
    }
    let file = std::fs::File::create(to).map_err(|err| {
        tf(
            "updater.create_temp_file_failed",
            &[("error", &err.to_string())],
        )
    })?;
    let mut writer = BufWriter::new(file);
    let mut reader = response.into_reader();
    let mut buffer = [0u8; 64 * 1024];
    let mut received: u64 = 0;
    loop {
        let read = reader.read(&mut buffer).map_err(|err| {
            tf(
                "updater.download_interrupted",
                &[("error", &err.to_string())],
            )
        })?;
        if read == 0 {
            break;
        }
        writer.write_all(&buffer[..read]).map_err(|err| {
            tf(
                "updater.write_temp_file_failed",
                &[("error", &err.to_string())],
            )
        })?;
        received += read as u64;
        progress(received, total);
    }
    writer.flush().map_err(|err| {
        tf(
            "updater.write_temp_file_failed",
            &[("error", &err.to_string())],
        )
    })?;
    Ok(())
}

/// 主程序最小字节数（防止把错误页 / 空响应当成新版本）。
const MIN_GUI_BYTES: u64 = 1_000_000;

/// 命令行组件最小字节数（同样防错误页 / 半截文件；正常构建远大于此值）。
const MIN_CLI_BYTES: u64 = 100_000;

/// 随安装包同行的可执行组件：都在主程序旁（macOS 同在 csman.app/Contents/MacOS），
/// 更新解压 / 备份回滚 / 清理 `.old` / 启动自愈都按这份清单统一处理。
#[derive(Clone, Copy, Debug)]
pub struct Component {
    /// 界面显示名的文案键（按当前语言实时取，切语言即时生效）。
    label_key: &'static str,
    /// 安装目录中的文件名。
    pub file_name: &'static str,
    /// 发布 zip 里的预期完整路径。
    pub zip_path: &'static str,
    /// 有效文件的最小字节数。
    pub min_bytes: u64,
}

impl Component {
    /// 界面显示名（按当前语言）。
    pub fn label(&self) -> &'static str {
        t(self.label_key)
    }
}

#[cfg(target_os = "windows")]
static MANIFEST: [Component; 2] = [
    Component {
        label_key: "updater.component_gui",
        file_name: "csman.exe",
        zip_path: "csman/csman.exe",
        min_bytes: MIN_GUI_BYTES,
    },
    Component {
        label_key: "updater.component_cli",
        file_name: "csman-cli.exe",
        zip_path: "csman/csman-cli.exe",
        min_bytes: MIN_CLI_BYTES,
    },
];

#[cfg(target_os = "macos")]
static MANIFEST: [Component; 2] = [
    Component {
        label_key: "updater.component_gui",
        file_name: "csman",
        zip_path: "csman.app/Contents/MacOS/csman",
        min_bytes: MIN_GUI_BYTES,
    },
    Component {
        label_key: "updater.component_cli",
        file_name: "csman-cli",
        zip_path: "csman.app/Contents/MacOS/csman-cli",
        min_bytes: MIN_CLI_BYTES,
    },
];

#[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
static MANIFEST: [Component; 2] = [
    Component {
        label_key: "updater.component_gui",
        file_name: "csman",
        zip_path: "csman/csman",
        min_bytes: MIN_GUI_BYTES,
    },
    Component {
        label_key: "updater.component_cli",
        file_name: "csman-cli",
        zip_path: "csman/csman-cli",
        min_bytes: MIN_CLI_BYTES,
    },
];

/// 组件检查结果（设置 · 介绍页「组件检查」卡片展示）。
#[derive(Clone, Debug)]
pub struct ComponentState {
    pub component: &'static Component,
    /// 实际文件大小；缺失时为 None。
    pub size: Option<u64>,
    /// 是否就位（存在且不小于最小字节数）。
    pub ok: bool,
}

/// 组件补齐状态（介绍页卡片展示，启动自愈与拉取按钮共用）。
#[derive(Clone, Debug)]
pub enum RepairPhase {
    /// 未拉取过 / 组件齐全。
    Idle,
    /// 正在下载同版本发布包并补齐缺失组件。
    Repairing,
    /// 补齐成功（带结果说明）。
    Done(String),
    /// 补齐失败。
    Failed(String),
}

/// 当前程序所在目录：全部组件都在这里（安装目录 / macOS Contents/MacOS）。
fn install_dir() -> PathBuf {
    crate::infra::install::exe_dir()
}

fn inspect_in(dir: &Path) -> Vec<ComponentState> {
    MANIFEST
        .iter()
        .map(|component| {
            let size = std::fs::metadata(dir.join(component.file_name))
                .ok()
                .filter(|meta| meta.is_file())
                .map(|meta| meta.len());
            ComponentState {
                component,
                size,
                ok: size.is_some_and(|value| value >= component.min_bytes),
            }
        })
        .collect()
}

/// 检查安装目录里的全部组件。
pub fn inspect_components() -> Vec<ComponentState> {
    inspect_in(&install_dir())
}

fn missing_in(dir: &Path) -> Vec<&'static Component> {
    inspect_in(dir)
        .into_iter()
        .filter(|state| !state.ok)
        .map(|state| state.component)
        .collect()
}

#[derive(Debug)]
struct Staged {
    component: &'static Component,
    path: PathBuf,
    size: u64,
}

fn stage_dir(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    temp_dir().join(format!("stage-{tag}-{}-{nanos}", std::process::id()))
}

/// 条目匹配：优先清单里的预期完整路径，也接受任意层级的同名文件
/// （兼容用户用工具重新打包、顶层目录名不同的情况）。
fn find_entry(entries: &[(usize, String)], component: &Component) -> Option<usize> {
    let same_name = |name: &str| {
        name == component.file_name || name.ends_with(&format!("/{}", component.file_name))
    };
    entries
        .iter()
        .find(|(_, name)| name == component.zip_path)
        .or_else(|| entries.iter().find(|(_, name)| same_name(name)))
        .map(|(index, _)| *index)
}

/// 从 zip 里按清单解出指定组件到独立暂存目录并校验最小字节数。
/// 任一组件缺失或不完整都整体失败（已创建的暂存目录会被清理）。
fn extract_to_stage(
    zip_path: &Path,
    tag: &str,
    components: &[&'static Component],
) -> Result<(PathBuf, Vec<Staged>), String> {
    let stage = stage_dir(tag);
    let build = (|| -> Result<Vec<Staged>, String> {
        std::fs::create_dir_all(&stage).map_err(|err| {
            tf(
                "updater.create_temp_dir_failed",
                &[("error", &err.to_string())],
            )
        })?;
        let file = std::fs::File::open(zip_path).map_err(|err| {
            tf(
                "updater.open_package_failed",
                &[("error", &err.to_string())],
            )
        })?;
        let mut archive = zip::ZipArchive::new(file).map_err(|err| {
            tf(
                "updater.read_package_failed",
                &[("error", &err.to_string())],
            )
        })?;

        let mut entries = Vec::new();
        for index in 0..archive.len() {
            let entry = archive.by_index(index).map_err(|err| {
                tf(
                    "updater.read_package_entry_failed",
                    &[("error", &err.to_string())],
                )
            })?;
            if entry.is_file() {
                entries.push((index, entry.name().replace('\\', "/")));
            }
        }

        let mut staged = Vec::with_capacity(components.len());
        for component in components {
            let index = find_entry(&entries, component).ok_or_else(|| {
                tf(
                    "updater.package_missing_component",
                    &[("label", component.label()), ("file", component.file_name)],
                )
            })?;
            let mut entry = archive.by_index(index).map_err(|err| {
                tf(
                    "updater.read_package_entry_failed",
                    &[("error", &err.to_string())],
                )
            })?;
            let to = stage.join(component.file_name);
            let mut out = std::fs::File::create(&to).map_err(|err| {
                tf(
                    "updater.create_temp_file_failed",
                    &[("error", &err.to_string())],
                )
            })?;
            std::io::copy(&mut entry, &mut out).map_err(|err| {
                tf(
                    "updater.extract_failed",
                    &[("label", component.label()), ("error", &err.to_string())],
                )
            })?;
            out.flush().map_err(|err| {
                tf(
                    "updater.extract_failed",
                    &[("label", component.label()), ("error", &err.to_string())],
                )
            })?;
            let size = out.metadata().map(|meta| meta.len()).map_err(|err| {
                tf(
                    "updater.read_extracted_failed",
                    &[("error", &err.to_string())],
                )
            })?;
            if size < component.min_bytes {
                let size = size.to_string();
                return Err(tf(
                    "updater.extracted_incomplete",
                    &[("label", component.label()), ("size", &size)],
                ));
            }
            staged.push(Staged {
                component,
                path: to,
                size,
            });
        }
        Ok(staged)
    })();
    match build {
        Ok(staged) => Ok((stage, staged)),
        Err(err) => {
            let _ = std::fs::remove_dir_all(&stage);
            Err(err)
        }
    }
}

#[cfg(not(windows))]
fn mark_executable(path: &Path) {
    // Unix 上写入的文件不一定保留可执行位，补上再交付
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755));
}

#[cfg(windows)]
fn mark_executable(_path: &Path) {}

/// 把暂存的新组件装到 `dir`：先把现有组件改名为 `<文件名>.old` 备份，
/// 再逐个写入；任一步失败回滚全部已改动的组件。
/// 返回 (备份路径列表, 新组件总字节数)。
fn install_staged(staged: &[Staged], dir: &Path) -> Result<(Vec<PathBuf>, u64), String> {
    let mut backup_pairs: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut installed: Vec<PathBuf> = Vec::new();
    let mut backups: Vec<PathBuf> = Vec::new();

    for item in staged {
        let target = dir.join(item.component.file_name);
        if !target.exists() {
            continue;
        }
        let backup = dir.join(format!("{}.old", item.component.file_name));
        let _ = std::fs::remove_file(&backup);
        if let Err(err) = std::fs::rename(&target, &backup) {
            rollback(&installed, &backup_pairs);
            return Err(tf(
                "updater.backup_component_failed",
                &[
                    ("label", item.component.label()),
                    ("error", &err.to_string()),
                ],
            ));
        }
        backup_pairs.push((target, backup.clone()));
        backups.push(backup);
    }

    let mut total = 0u64;
    for item in staged {
        let target = dir.join(item.component.file_name);
        if let Err(err) = std::fs::copy(&item.path, &target) {
            let _ = std::fs::remove_file(&target);
            rollback(&installed, &backup_pairs);
            return Err(tf(
                "updater.write_new_component_failed",
                &[
                    ("label", item.component.label()),
                    ("error", &err.to_string()),
                ],
            ));
        }
        mark_executable(&target);
        installed.push(target);
        total += item.size;
    }
    Ok((backups, total))
}

/// 回滚：删掉本次写入的新文件，再把备份改名还原。
fn rollback(installed: &[PathBuf], backup_pairs: &[(PathBuf, PathBuf)]) {
    for target in installed.iter().rev() {
        let _ = std::fs::remove_file(target);
    }
    for (target, backup) in backup_pairs.iter().rev() {
        if backup.exists() {
            let _ = std::fs::rename(backup, target);
        }
    }
}

fn apply_in(downloaded_zip: &Path, dir: &Path) -> Result<(Vec<PathBuf>, u64), String> {
    let all: Vec<&'static Component> = MANIFEST.iter().collect();
    let (stage, staged) = extract_to_stage(downloaded_zip, "apply", &all)?;
    let result = install_staged(&staged, dir);
    let _ = std::fs::remove_dir_all(&stage);
    result
}

/// 把下载好的 zip 应用到当前安装位置：按组件清单解出全部组件 → 逐个备份旧版 →
/// 逐个替换。返回 (旧版本备份路径列表, 新组件总字节数)；失败时自动回滚全部组件。
pub fn apply(downloaded_zip: &Path) -> Result<(Vec<PathBuf>, u64), String> {
    let current = std::env::current_exe().map_err(|err| {
        tf(
            "updater.locate_program_failed",
            &[("error", &err.to_string())],
        )
    })?;
    let dir = current
        .parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| t("updater.locate_program_dir_missing").to_string())?;
    apply_in(downloaded_zip, &dir)
}

/// 启动新版本并退出当前进程。
pub fn restart() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|err| {
        tf(
            "updater.locate_program_failed",
            &[("error", &err.to_string())],
        )
    })?;
    std::process::Command::new(&exe).spawn().map_err(|err| {
        tf(
            "updater.launch_new_version_failed",
            &[("error", &err.to_string())],
        )
    })?;
    std::process::exit(0);
}

fn cleanup_old_in(dir: &Path) {
    for component in MANIFEST.iter() {
        let _ = std::fs::remove_file(dir.join(format!("{}.old", component.file_name)));
    }
}

/// 启动时清理上次更新留下的备份（覆盖清单里的全部组件）。
pub fn cleanup_old() {
    cleanup_old_in(&install_dir());
}

fn repair_zip_path() -> PathBuf {
    temp_dir().join("csman-repair.zip")
}

/// 同版本发布 zip 的下载地址（GitHub Release 资产命名约定与打包脚本一致）。
fn same_version_zip_url() -> String {
    let tag = format!("v{}", env!("CARGO_PKG_VERSION"));
    format!(
        "https://github.com/CharlesShan-hub/csman/releases/download/{tag}/{}",
        release_zip_name(&tag)
    )
}

/// 从同版本 zip 补齐指定目录里的缺失组件，返回已补齐的组件显示名。
/// 全部组件都在位时直接返回空列表（不打开 zip）。
fn repair_in(zip_path: &Path, dir: &Path) -> Result<Vec<String>, String> {
    let missing = missing_in(dir);
    if missing.is_empty() {
        return Ok(Vec::new());
    }
    let (stage, staged) = extract_to_stage(zip_path, "repair", &missing)?;
    let mut repaired = Vec::new();
    for item in &staged {
        let target = dir.join(item.component.file_name);
        let tmp = dir.join(format!("{}.tmp", item.component.file_name));
        let _ = std::fs::remove_file(&tmp);
        let placed = std::fs::copy(&item.path, &tmp)
            .map(|_| ())
            .map_err(|err| {
                tf(
                    "updater.write_component_failed",
                    &[
                        ("label", item.component.label()),
                        ("error", &err.to_string()),
                    ],
                )
            })
            .and_then(|()| {
                mark_executable(&tmp);
                let _ = std::fs::remove_file(&target);
                std::fs::rename(&tmp, &target).map_err(|err| {
                    tf(
                        "updater.place_component_failed",
                        &[
                            ("label", item.component.label()),
                            ("error", &err.to_string()),
                        ],
                    )
                })
            });
        if let Err(err) = placed {
            let _ = std::fs::remove_file(&tmp);
            let _ = std::fs::remove_dir_all(&stage);
            return Err(err);
        }
        repaired.push(item.component.label().to_string());
    }
    let _ = std::fs::remove_dir_all(&stage);
    Ok(repaired)
}

/// 启动自愈 / 介绍页拉取：组件缺失时下载同版本发布 zip 补齐。
/// 全都在位时不发网络请求；失败由调用方决定静默重试或展示在卡片里。
pub fn repair_components() -> Result<Vec<String>, String> {
    let dir = install_dir();
    if missing_in(&dir).is_empty() {
        return Ok(Vec::new());
    }
    let zip_path = repair_zip_path();
    download(&same_version_zip_url(), &zip_path, &mut |_, _| {})?;
    let result = repair_in(&zip_path, &dir);
    let _ = std::fs::remove_file(&zip_path);
    result
}

/// 下载暂存路径（更新 zip）。
pub fn temp_zip_path() -> PathBuf {
    temp_dir().join("csman-update.zip")
}

/// 测 api.github.com 的往返延迟（更新检查与下载的实际依赖）。
/// 请求 /rate_limit：免鉴权、不计入 API 限额、响应极小。
pub fn ping_github() -> Result<u64, String> {
    let start = std::time::Instant::now();
    let response = crate::infra::net::agent_builder()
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

    // win64 资产按目标平台匹配，只在 Windows 平台有效
    #[cfg(windows)]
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
        let other = if cfg!(target_os = "windows") {
            "linux"
        } else {
            "win64"
        };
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

    const GUI_SIZE: usize = 1_100_000;
    const CLI_SIZE: usize = 200_000;

    fn temp_test_dir(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir =
            std::env::temp_dir().join(format!("csman-ut-{tag}-{}-{nanos}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_zip(zip_path: &Path, items: &[(&str, u8, usize)]) {
        let file = std::fs::File::create(zip_path).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        let options: zip::write::FileOptions<'_, ()> =
            zip::write::FileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (name, fill, size) in items {
            writer.start_file(*name, options).unwrap();
            std::io::Write::write_all(&mut writer, &vec![*fill; *size]).unwrap();
        }
        writer.finish().unwrap();
    }

    fn full_zip(zip_path: &Path, gui_fill: u8, cli_fill: u8) {
        let gui = &MANIFEST[0];
        let cli = &MANIFEST[1];
        write_zip(
            zip_path,
            &[
                (gui.zip_path, gui_fill, GUI_SIZE),
                (cli.zip_path, cli_fill, CLI_SIZE),
            ],
        );
    }

    fn fill_byte(path: &Path) -> u8 {
        std::fs::read(path).unwrap()[0]
    }

    #[test]
    fn extract_all_components_from_zip() {
        let dir = temp_test_dir("extract");
        let zip_path = dir.join("pkg.zip");
        full_zip(&zip_path, 9, 8);

        let comps: Vec<&'static Component> = MANIFEST.iter().collect();
        let (stage, staged) = extract_to_stage(&zip_path, "test", &comps).unwrap();
        assert_eq!(staged.len(), 2);
        for item in &staged {
            assert_eq!(std::fs::metadata(&item.path).unwrap().len(), item.size);
            assert!(item.size >= item.component.min_bytes);
        }
        assert_eq!(fill_byte(&staged[0].path), 9);
        assert_eq!(fill_byte(&staged[1].path), 8);

        // 顶层目录名不同（裸文件名）也能按任意层级同名回退匹配
        let bare_zip = dir.join("bare.zip");
        let gui = &MANIFEST[0];
        let cli = &MANIFEST[1];
        write_zip(
            &bare_zip,
            &[(gui.file_name, 5, GUI_SIZE), (cli.file_name, 6, CLI_SIZE)],
        );
        let (bare_stage, bare) = extract_to_stage(&bare_zip, "bare", &comps).unwrap();
        assert_eq!(bare.len(), 2);
        assert_eq!(fill_byte(&bare[0].path), 5);
        assert_eq!(fill_byte(&bare[1].path), 6);

        // 缺命令行组件的 zip 报错，且不留暂存目录
        let missing_zip = dir.join("missing.zip");
        write_zip(&missing_zip, &[(gui.zip_path, 5, GUI_SIZE)]);
        let err = extract_to_stage(&missing_zip, "missing", &comps).unwrap_err();
        assert!(err.contains("命令行"), "错误应指出缺失组件：{err}");
        // 失败路径要清理暂存目录（以本次进程前缀识别，不碰真实环境的其它临时目录）
        let prefix = format!("stage-missing-{}-", std::process::id());
        let leftovers = std::fs::read_dir(temp_dir())
            .map(|entries| {
                entries
                    .filter_map(|entry| entry.ok())
                    .filter(|entry| entry.file_name().to_string_lossy().starts_with(&prefix))
                    .count()
            })
            .unwrap_or(0);
        assert_eq!(leftovers, 0, "失败时不应留下暂存目录");

        let _ = std::fs::remove_dir_all(&stage);
        let _ = std::fs::remove_dir_all(&bare_stage);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn apply_replaces_all_components_and_cleanup_covers_them() {
        let dir = temp_test_dir("apply");
        let gui = &MANIFEST[0];
        let cli = &MANIFEST[1];
        std::fs::write(dir.join(gui.file_name), vec![1u8; 128]).unwrap();
        std::fs::write(dir.join(cli.file_name), vec![2u8; 64]).unwrap();

        let zip_path = dir.join("pkg.zip");
        full_zip(&zip_path, 9, 8);
        let (backups, total) = apply_in(&zip_path, &dir).unwrap();
        assert_eq!(backups.len(), 2);
        assert_eq!(total, (GUI_SIZE + CLI_SIZE) as u64);

        // 两个组件都换成新版本，旧版备份都在
        assert_eq!(
            std::fs::metadata(dir.join(gui.file_name)).unwrap().len(),
            GUI_SIZE as u64
        );
        assert_eq!(fill_byte(&dir.join(gui.file_name)), 9);
        assert_eq!(
            std::fs::metadata(dir.join(cli.file_name)).unwrap().len(),
            CLI_SIZE as u64
        );
        assert_eq!(fill_byte(&dir.join(cli.file_name)), 8);
        assert_eq!(fill_byte(&dir.join(format!("{}.old", gui.file_name))), 1);
        assert_eq!(fill_byte(&dir.join(format!("{}.old", cli.file_name))), 2);

        // 启动清理覆盖全部组件的 .old
        cleanup_old_in(&dir);
        assert!(!dir.join(format!("{}.old", gui.file_name)).exists());
        assert!(!dir.join(format!("{}.old", cli.file_name)).exists());
        assert!(dir.join(gui.file_name).exists());
        assert!(dir.join(cli.file_name).exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn apply_rejects_incomplete_component_without_touching_old() {
        let dir = temp_test_dir("incomplete");
        let gui = &MANIFEST[0];
        let cli = &MANIFEST[1];
        std::fs::write(dir.join(gui.file_name), vec![1u8; 128]).unwrap();
        std::fs::write(dir.join(cli.file_name), vec![2u8; 64]).unwrap();

        // 命令行条目太小（按错误页 / 半截文件处理）
        let zip_path = dir.join("tiny-cli.zip");
        write_zip(
            &zip_path,
            &[(gui.zip_path, 9, GUI_SIZE), (cli.zip_path, 8, 50)],
        );
        let err = apply_in(&zip_path, &dir).unwrap_err();
        assert!(err.contains("命令行"), "错误应指出组件：{err}");
        assert_eq!(
            std::fs::metadata(dir.join(gui.file_name)).unwrap().len(),
            128
        );
        assert_eq!(fill_byte(&dir.join(gui.file_name)), 1);
        assert_eq!(
            std::fs::metadata(dir.join(cli.file_name)).unwrap().len(),
            64
        );
        assert_eq!(fill_byte(&dir.join(cli.file_name)), 2);
        assert!(!dir.join(format!("{}.old", gui.file_name)).exists());
        assert!(!dir.join(format!("{}.old", cli.file_name)).exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rollback_restores_backups_and_removes_new_files() {
        let dir = temp_test_dir("rollback");
        let gui = &MANIFEST[0];
        let cli = &MANIFEST[1];
        let gui_target = dir.join(gui.file_name);
        let gui_backup = dir.join(format!("{}.old", gui.file_name));
        let cli_target = dir.join(cli.file_name);
        std::fs::write(&gui_backup, b"old-gui").unwrap();
        std::fs::write(&gui_target, b"new-gui").unwrap();
        std::fs::write(&cli_target, b"new-cli").unwrap();

        rollback(
            &[gui_target.clone(), cli_target.clone()],
            &[(gui_target.clone(), gui_backup.clone())],
        );
        assert_eq!(std::fs::read(&gui_target).unwrap(), b"old-gui");
        assert!(!gui_backup.exists());
        assert!(!cli_target.exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn repair_fills_missing_and_tiny_components() {
        let dir = temp_test_dir("repair");
        let gui = &MANIFEST[0];
        let cli = &MANIFEST[1];
        // 主程序缺失；命令行是残缺小文件
        std::fs::write(dir.join(cli.file_name), vec![3u8; 10]).unwrap();
        let states = inspect_in(&dir);
        assert!(states.iter().all(|state| !state.ok));
        assert_eq!(states[0].size, None);
        assert_eq!(states[1].size, Some(10));

        let zip_path = dir.join("pkg.zip");
        full_zip(&zip_path, 9, 8);
        let repaired = repair_in(&zip_path, &dir).unwrap();
        assert_eq!(repaired, vec!["主程序".to_string(), "命令行".to_string()]);
        assert_eq!(
            std::fs::metadata(dir.join(gui.file_name)).unwrap().len(),
            GUI_SIZE as u64
        );
        assert_eq!(fill_byte(&dir.join(gui.file_name)), 9);
        assert_eq!(
            std::fs::metadata(dir.join(cli.file_name)).unwrap().len(),
            CLI_SIZE as u64
        );
        assert_eq!(fill_byte(&dir.join(cli.file_name)), 8);
        assert!(inspect_in(&dir).iter().all(|state| state.ok));
        assert!(!dir.join(format!("{}.tmp", cli.file_name)).exists());

        // 全部就位时不再读 zip（路径不存在也直接返回空）
        assert!(
            repair_in(Path::new("no-such.zip"), &dir)
                .unwrap()
                .is_empty()
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn repair_only_touches_missing_cli() {
        let dir = temp_test_dir("repair-cli");
        let gui = &MANIFEST[0];
        let cli = &MANIFEST[1];
        std::fs::write(dir.join(gui.file_name), vec![1u8; GUI_SIZE]).unwrap();

        let zip_path = dir.join("pkg.zip");
        full_zip(&zip_path, 9, 8);
        let repaired = repair_in(&zip_path, &dir).unwrap();
        assert_eq!(repaired, vec!["命令行".to_string()]);
        // 已有的主程序保持原样，不被动更新
        assert_eq!(fill_byte(&dir.join(gui.file_name)), 1);
        assert_eq!(fill_byte(&dir.join(cli.file_name)), 8);
        assert!(inspect_in(&dir).iter().all(|state| state.ok));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn same_version_zip_url_uses_release_naming() {
        let ver = env!("CARGO_PKG_VERSION");
        let asset = release_zip_name(&format!("v{ver}"));
        assert_eq!(
            same_version_zip_url(),
            format!("https://github.com/CharlesShan-hub/csman/releases/download/v{ver}/{asset}")
        );
    }
}
