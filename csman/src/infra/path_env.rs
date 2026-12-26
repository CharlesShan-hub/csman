//! 用户 PATH 的读取与修改（Windows 注册表 HKCU\Environment）。
//!
//! 直接操作注册表而不是起 PowerShell 子进程：打开设置页不能被几百毫秒的
//! 子进程卡住，也要保留 Path 原有的 REG_EXPAND_SZ 类型和 %变量% 引用。
//! 写完后广播 WM_SETTINGCHANGE，新开的终端即可拿到最新 PATH。

use std::env;
use std::path::Path;

#[cfg(windows)]
pub fn read_user_path() -> Option<String> {
    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_READ, RegCloseKey, RegOpenKeyExW, RegQueryValueExW,
    };

    unsafe {
        let mut key: HKEY = std::ptr::null_mut();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            wide("Environment").as_ptr(),
            0,
            KEY_READ,
            &mut key,
        ) != 0
        {
            return None;
        }
        let name = wide("Path");
        let mut ty: u32 = 0;
        let mut size: u32 = 0;
        let status = RegQueryValueExW(
            key,
            name.as_ptr(),
            std::ptr::null(),
            &mut ty,
            std::ptr::null_mut(),
            &mut size,
        );
        if status != 0 || size == 0 {
            RegCloseKey(key);
            return None;
        }
        let mut buf = vec![0u16; size as usize / 2];
        let mut got = size;
        let ok = RegQueryValueExW(
            key,
            name.as_ptr(),
            std::ptr::null(),
            &mut ty,
            buf.as_mut_ptr() as *mut u8,
            &mut got,
        ) == 0;
        RegCloseKey(key);
        if ok {
            Some(
                String::from_utf16_lossy(&buf)
                    .trim_end_matches('\0')
                    .to_string(),
            )
        } else {
            None
        }
    }
}

#[cfg(not(windows))]
// 非平台上的占位实现；调用方（设置页 PATH 区块）目前仅在 Windows 编译
#[allow(dead_code)]
pub fn read_user_path() -> Option<String> {
    None
}

/// 加入（add=true）或移除（add=false）一个目录。重复调用幂等。
#[cfg(windows)]
pub fn toggle_user_path(dir: &Path, add: bool) -> Result<(), String> {
    let current = read_user_path().unwrap_or_default();
    let target = dir.to_string_lossy().to_lowercase();
    // 保留原顺序与原写法（%变量% 不展开回写），只按展开后的值去重
    let mut entries: Vec<String> = current
        .split(';')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .filter(|entry| expand_entry(entry).to_lowercase() != target)
        .map(str::to_string)
        .collect();
    if add {
        entries.push(dir.display().to_string());
    }
    write_user_path(&entries.join(";"))
}

#[cfg(not(windows))]
pub fn toggle_user_path(_dir: &Path, _add: bool) -> Result<(), String> {
    Err(crate::infra::i18n::t("path_env.err_windows_only").into())
}

/// 渲染检测：PATH 字符串里是否已包含某目录（%变量% 条目按展开值比较）。
#[cfg_attr(not(windows), allow(dead_code))]
pub fn path_has_dir(path_value: &str, dir: &Path) -> bool {
    let target = dir.to_string_lossy().to_lowercase();
    path_value
        .split(';')
        .any(|entry| expand_entry(entry.trim()).to_lowercase() == target)
}

#[cfg(windows)]
fn write_user_path(value: &str) -> Result<(), String> {
    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_EXPAND_SZ, RegCloseKey, RegOpenKeyExW,
        RegQueryValueExW, RegSetValueExW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETTINGCHANGE,
    };

    unsafe {
        let mut key: HKEY = std::ptr::null_mut();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            wide("Environment").as_ptr(),
            0,
            KEY_READ | KEY_WRITE,
            &mut key,
        ) != 0
        {
            return Err(crate::infra::i18n::t("path_env.err_open_registry").into());
        }
        // 保持原有值类型（用户 Path 几乎总是 REG_EXPAND_SZ），没有原值则用 REG_EXPAND_SZ
        let mut ty: u32 = REG_EXPAND_SZ;
        let mut size: u32 = 0;
        let name = wide("Path");
        let _ = RegQueryValueExW(
            key,
            name.as_ptr(),
            std::ptr::null(),
            &mut ty,
            std::ptr::null_mut(),
            &mut size,
        );
        let data = wide(value);
        let status = RegSetValueExW(
            key,
            name.as_ptr(),
            0,
            ty,
            data.as_ptr() as *const u8,
            (data.len() * 2) as u32,
        );
        RegCloseKey(key);
        if status != 0 {
            let code = status.to_string();
            return Err(crate::infra::i18n::tf(
                "path_env.err_write_path",
                &[("code", code.as_str())],
            ));
        }
        // 通知 Explorer 广播环境变量变更，新开终端即可生效
        let param = wide("Environment");
        let mut result: usize = 0;
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            0,
            param.as_ptr() as isize,
            SMTO_ABORTIFHUNG,
            1000,
            &mut result,
        );
        Ok(())
    }
}

#[cfg(windows)]
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// 纯 Rust 的 %变量% 展开（PATH 条目比较用；找不到的变量原样保留）。
#[cfg_attr(not(windows), allow(dead_code))]
fn expand_entry(entry: &str) -> String {
    let mut out = String::with_capacity(entry.len());
    let mut rest = entry;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('%') {
            Some(end) => {
                match env::var(&after[..end]) {
                    Ok(value) => out.push_str(&value),
                    Err(_) => out.push_str(&rest[start..start + end + 2]),
                }
                rest = &after[end + 1..];
            }
            None => {
                out.push_str(&rest[start..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

// Windows 专属语义（%USERPROFILE% 与反斜杠路径），非 Windows 平台不编译
#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn expand_entry_keeps_unknown_vars() {
        assert_eq!(expand_entry("%USERPROFILE%\\.cargo\\bin"), {
            let home = env::var("USERPROFILE").unwrap_or_default();
            format!("{home}\\.cargo\\bin")
        });
        assert_eq!(expand_entry("%NOPE_NOT_SET%\\x"), "%NOPE_NOT_SET%\\x");
        assert_eq!(expand_entry("C:\\plain"), "C:\\plain");
    }

    #[cfg(windows)]
    #[test]
    fn path_has_dir_matches_expanded() {
        let home = env::var("USERPROFILE").unwrap_or_default();
        let value = format!("{home}\\Desktop;C:\\tools;%USERPROFILE%\\.cargo\\bin");
        assert!(path_has_dir(&value, Path::new("C:\\TOOLS")));
        assert!(path_has_dir(
            &value,
            Path::new(&format!("{home}\\.cargo\\bin"))
        ));
        assert!(!path_has_dir(&value, Path::new("C:\\missing")));
    }
}
