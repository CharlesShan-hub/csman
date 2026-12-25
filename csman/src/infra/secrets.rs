//! 密码存取：Windows 凭据管理器 / macOS 钥匙串（security CLI）。
//!
//! 沿用稳定的命名，保证旧版保存的凭据仍可读取，GUI 与 CLI 共用同一套：
//! - 全局连接：service = `csman/_connections`，key = 连接名
//! - 项目密钥：service = `csman/<项目>`，key = 密钥名
//! - 数据库：service = `csman/<项目>`，key = `db:<备忘名>`
//!
//! keyring 的 Windows 后端把凭据写成 `target = "<key>@<service>"`、
//! `UserName = key`、密码为 UTF-16LE，这里保持同样格式；
//! macOS 钥匙串沿用同构命名（service 标签 = key@service，account = key）。

const SERVICE_PREFIX: &str = "csman";

pub fn service(project: &str) -> String {
    format!("{SERVICE_PREFIX}/{project}")
}

pub fn global_service() -> String {
    format!("{SERVICE_PREFIX}/_connections")
}

pub fn db_key(name: &str) -> String {
    format!("db:{name}")
}

#[cfg(windows)]
mod platform {
    use std::ffi::c_void;

    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::Security::Credentials::{
        CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree,
        CredReadW, CredWriteW,
    };

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn read_blob(cred: &CREDENTIALW) -> Option<String> {
        if cred.CredentialBlob.is_null() || cred.CredentialBlobSize == 0 {
            return Some(String::new());
        }
        let units = (cred.CredentialBlobSize as usize) / 2;
        let slice = unsafe { std::slice::from_raw_parts(cred.CredentialBlob as *const u16, units) };
        Some(String::from_utf16_lossy(slice).trim_end_matches('\0').to_string())
    }

    fn read_target(target: &str, key: &str) -> Option<String> {
        let target_w = wide(target);
        let mut ptr: *mut CREDENTIALW = std::ptr::null_mut();
        let ok = unsafe { CredReadW(target_w.as_ptr(), CRED_TYPE_GENERIC, 0, &mut ptr) };
        if ok == 0 || ptr.is_null() {
            return None;
        }
        let cred = unsafe { &*ptr };
        let username = if cred.UserName.is_null() {
            String::new()
        } else {
            let mut len = 0;
            unsafe {
                while *cred.UserName.add(len) != 0 {
                    len += 1;
                }
                String::from_utf16_lossy(std::slice::from_raw_parts(cred.UserName, len))
            }
        };
        // 旧格式 target=service 时靠 UserName 区分；新格式 target=key@service。
        let matched = username.is_empty() || username == key;
        let value = if matched { read_blob(cred) } else { None };
        unsafe { CredFree(ptr as *const c_void) };
        value
    }

    pub fn get(service: &str, key: &str) -> Option<String> {
        let modern = format!("{key}@{service}");
        read_target(&modern, key).or_else(|| read_target(service, key))
    }

    pub fn exists(service: &str, key: &str) -> bool {
        get(service, key).is_some()
    }

    pub fn set(service: &str, key: &str, value: &str) -> Result<(), String> {
        let mut blob: Vec<u16> = value.encode_utf16().collect();
        let mut target = wide(&format!("{key}@{service}"));
        let mut username = wide(key);
        let credential = CREDENTIALW {
            Flags: 0,
            Type: CRED_TYPE_GENERIC,
            TargetName: target.as_mut_ptr(),
            Comment: std::ptr::null_mut(),
            LastWritten: FILETIME {
                dwLowDateTime: 0,
                dwHighDateTime: 0,
            },
            CredentialBlobSize: (blob.len() * 2) as u32,
            CredentialBlob: blob.as_mut_ptr() as *mut u8,
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            AttributeCount: 0,
            Attributes: std::ptr::null_mut(),
            TargetAlias: std::ptr::null_mut(),
            UserName: username.as_mut_ptr(),
        };
        let ok = unsafe { CredWriteW(&credential, 0) };
        if ok == 0 {
            let error = std::io::Error::last_os_error().to_string();
            Err(crate::infra::i18n::tf(
                "secrets.write_failed",
                &[("error", &error)],
            ))
        } else {
            Ok(())
        }
    }

    pub fn delete(service: &str, key: &str) -> bool {
        let mut removed = false;
        for target in [format!("{key}@{service}"), service.to_string()] {
            let target_w = wide(&target);
            let ok = unsafe { CredDeleteW(target_w.as_ptr(), CRED_TYPE_GENERIC, 0) };
            removed |= ok != 0;
        }
        removed
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use std::process::{Command, Stdio};

    /// 钥匙串条目的 service 标签，与 Windows 的 target 同构：`key@service`。
    fn modern_target(service: &str, key: &str) -> String {
        format!("{key}@{service}")
    }

    /// 同步执行 security 子命令；返回 stdout（trim 过），非 0 退出返回 Err。
    fn run(args: &[&str], stdin_text: Option<&str>) -> Result<String, String> {
        let mut command = Command::new("security");
        command.args(args);
        if stdin_text.is_some() {
            command.stdin(Stdio::piped());
        }
        let mut child = command
            .spawn()
            .map_err(|err| {
                crate::infra::i18n::tf(
                    "secrets.security_start_failed",
                    &[("error", &err.to_string())],
                )
            })?;
        if let Some(text) = stdin_text {
            use std::io::Write;
            let mut stdin = child.stdin.take().ok_or_else(|| {
                crate::infra::i18n::t("secrets.security_stdin_failed").to_string()
            })?;
            stdin.write_all(text.as_bytes()).map_err(|err| {
                crate::infra::i18n::tf("secrets.write_failed", &[("error", &err.to_string())])
            })?;
        }
        let output = child.wait_with_output().map_err(|err| {
            crate::infra::i18n::tf(
                "secrets.security_exec_failed",
                &[("error", &err.to_string())],
            )
        })?;
        if !output.status.success() {
            let detail = String::from_utf8_lossy(&output.stderr);
            return Err(crate::infra::i18n::tf(
                "secrets.security_command_failed",
                &[("detail", detail.trim())],
            ));
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    }

    fn read_target(target: &str, key: &str) -> Option<String> {
        run(
            &["find-generic-password", "-s", target, "-a", key, "-w"],
            None,
        )
        .ok()
    }

    pub fn get(service: &str, key: &str) -> Option<String> {
        read_target(&modern_target(service, key), key)
            .or_else(|| read_target(service, key))
    }

    pub fn exists(service: &str, key: &str) -> bool {
        get(service, key).is_some()
    }

    pub fn set(service: &str, key: &str, value: &str) -> Result<(), String> {
        // 密码走 stdin（-w 不带值时 security 从标准输入读两遍），避免出现在进程列表里。
        run(
            &[
                "add-generic-password",
                "-s",
                &modern_target(service, key),
                "-a",
                key,
                "-U",
                "-w",
            ],
            Some(&format!("{value}\n{value}\n")),
        )
        .map(|_| ())
    }

    pub fn delete(service: &str, key: &str) -> bool {
        let mut removed = false;
        for target in [modern_target(service, key), service.to_string()] {
            removed |= run(&["delete-generic-password", "-s", &target, "-a", key], None).is_ok();
        }
        removed
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
mod platform {
    pub fn get(_service: &str, _key: &str) -> Option<String> {
        None
    }
    pub fn exists(_service: &str, _key: &str) -> bool {
        false
    }
    pub fn set(_service: &str, _key: &str, _value: &str) -> Result<(), String> {
        Err(crate::infra::i18n::t("secrets.unsupported_platform").into())
    }
    pub fn delete(_service: &str, _key: &str) -> bool {
        false
    }
}

pub use platform::{delete, exists, get, set};
