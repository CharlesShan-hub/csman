//! 嵌入式资源：release 构建把仓库 assets/ 全部打进 exe，发布物只需单文件。
//!
//! debug 构建默认仍读磁盘（rust-embed 的默认行为），改图标 / 主题立即生效；
//! release 嵌入后 `Assets`（AssetSource）优先取内存，磁盘仅作开发回退。

use std::borrow::Cow;
use std::path::PathBuf;

#[derive(rust_embed::RustEmbed)]
#[folder = "../assets/"]
struct BundledAssets;

/// 取一个资源：先查嵌入包，再回退磁盘（覆盖 debug 构建与未打包目录的情况）。
pub fn asset(path: &str) -> Option<Cow<'static, [u8]>> {
    if let Some(file) = BundledAssets::get(path) {
        return Some(file.data);
    }
    if let Ok(bytes) = std::fs::read(asset_disk_root().join(path)) {
        return Some(Cow::Owned(bytes));
    }
    None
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
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let bundled = dir.join("assets");
            if bundled.is_dir() {
                return bundled;
            }
        }
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(|p| p.join("assets"))
        .unwrap_or_else(|| PathBuf::from("assets"))
}
