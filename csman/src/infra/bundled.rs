//! 嵌入式资源：release 构建把仓库 assets/ 全部打进 exe，发布物只需单文件。
//!
//! debug 构建默认仍读磁盘（rust-embed 的默认行为），改图标 / 主题立即生效；
//! release 嵌入后 `Assets`（AssetSource）优先取内存，磁盘仅作开发回退。

use std::borrow::Cow;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Mutex;

#[derive(rust_embed::RustEmbed)]
#[folder = "../assets/"]
struct BundledAssets;

/// 已下载图标名的内存缓存：渲染循环每帧都要判断图标可用性，
/// 不能每次都对用户目录做 stat / read。首次查询时扫描一次目录，
/// 之后由下载流程增量登记。
static USER_ICONS: Mutex<Option<HashSet<String>>> = Mutex::new(None);

fn cached_user_icons() -> std::sync::MutexGuard<'static, Option<HashSet<String>>> {
    let mut guard = USER_ICONS.lock().unwrap();
    if guard.is_none() {
        let dir = crate::model::config_dir().join("icons").join("svg");
        let names: HashSet<String> = std::fs::read_dir(&dir)
            .map(|entries| {
                entries
                    .flatten()
                    .filter_map(|entry| {
                        entry
                            .file_name()
                            .to_string_lossy()
                            .strip_suffix(".svg")
                            .map(str::to_string)
                    })
                    .collect()
            })
            .unwrap_or_default();
        *guard = Some(names);
    }
    guard
}

/// 取一个资源：先查嵌入包，再回退磁盘，最后查用户数据目录（联网下载的图标）。
pub fn asset(path: &str) -> Option<Cow<'static, [u8]>> {
    if let Some(file) = BundledAssets::get(path) {
        return Some(file.data);
    }
    if let Ok(bytes) = std::fs::read(asset_disk_root().join(path)) {
        return Some(Cow::Owned(bytes));
    }
    user_asset(path).map(Cow::Owned)
}

/// 用户数据目录里的资源：目前只有下载的图标（icons/ 前缀），存 ~/.csman/icons/...。
pub fn user_asset(path: &str) -> Option<Vec<u8>> {
    if !path.starts_with("icons/") {
        return None;
    }
    std::fs::read(crate::model::config_dir().join(path)).ok()
}

/// 某图标是否可用（本地嵌入 / 磁盘 / 用户已下载），用于渲染前判断，避免空 SVG；
/// 用户目录部分走内存缓存，渲染循环里高频调用无 IO。
pub fn icon_available(name: &str) -> bool {
    let path = crate::theme::icon_asset(name);
    if BundledAssets::get(&path).is_some() || asset_disk_root().join(&path).is_file() {
        return true;
    }
    cached_user_icons()
        .as_ref()
        .is_some_and(|set| set.contains(name))
}

/// 下载成功后把图标名登记进缓存，之后无需重扫目录即可渲染。
pub fn register_user_icon(name: &str) {
    cached_user_icons()
        .get_or_insert_with(HashSet::new)
        .insert(name.to_string());
}

/// 列出某子目录下的资源名（嵌入包优先，磁盘上有而包里没有的也列出）。
pub fn asset_list(dir: &str) -> Vec<String> {
    let prefix = format!("{dir}/");
    let mut items: Vec<String> = BundledAssets::iter()
        .filter(|p| p.starts_with(&prefix))
        .map(|p| p.rsplit('/').next().unwrap_or(p.as_ref()).to_string())
        .collect();

    let disk = asset_disk_root().join(dir);
    if let Ok(entries) = std::fs::read_dir(&disk) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !items.contains(&name) {
                items.push(name);
            }
        }
    }
    items.sort();
    items
}

/// 磁盘回退根目录：发布包 exe 旁的 assets/，或仓库根 assets/（开发时）。
pub fn asset_disk_root() -> PathBuf {
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let bundled = dir.join("assets");
        if bundled.is_dir() {
            return bundled;
        }
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(|p| p.join("assets"))
        .unwrap_or_else(|| PathBuf::from("assets"))
}
