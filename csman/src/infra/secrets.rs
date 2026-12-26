//! 密码存取：Windows 凭据管理器 / macOS 钥匙串。
//!
//! macOS 全部走 `security` CLI 子进程（读取 `find-generic-password`、写入 / 删除
//! `add-generic-password -A` / `delete-generic-password`）：Login 钥匙串按二进制签名
//! 记录授权，framework 直写的条目每次 `cargo run` 重编译后都会弹授权窗，且实测
//! framework 直读 `-A` 条目仍会被 securityd 拦下弹窗；只有 Apple 签名的 security
//! 工具能静默访问。子进程输出全部捕获，`-w` 必须带值、禁止交互提示读 `/dev/tty`
//! （GUI 调用会卡死）。存储值统一 `b16:` 前缀编码（工具会把非 ASCII 的 `-w` 值
//! 静默 hex 编码，读取无从还原），读取解码并兼容历史条目。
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
        Some(
            String::from_utf16_lossy(slice)
                .trim_end_matches('\0')
                .to_string(),
        )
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
    /// 钥匙串条目的 service 标签，与 Windows 的 target 同构：`key@service`。
    fn modern_target(service: &str, key: &str) -> String {
        format!("{key}@{service}")
    }

    fn keychain_error(code: i32) -> String {
        crate::infra::i18n::tf("secrets.keychain_failed", &[("code", &code.to_string())])
    }

    /// 运行 security 子命令并捕获全部输出（诊断不进终端 / --json 信封），返回退出码。
    fn run_security(args: &[&str]) -> i32 {
        std::process::Command::new("security")
            .args(args)
            .output()
            .map(|out| out.status.code().unwrap_or(-1))
            .unwrap_or(-1)
    }

    pub fn get(service: &str, key: &str) -> Option<String> {
        // 读取也走 security CLI：实测 framework 直读 security 建立的条目仍会被 securityd
        // 拦下弹授权框，只有 Apple 签名的 security 工具能静默访问（条目创建者被信任）。
        let read = |target: &str| -> Option<String> {
            let out = std::process::Command::new("security")
                .args(["find-generic-password", "-s", target, "-a", key, "-w"])
                .output()
                .ok()?;
            if !out.status.success() {
                return None;
            }
            let raw = String::from_utf8_lossy(&out.stdout);
            // find -w 在值后补一个换行
            Some(raw.trim_end_matches(['\r', '\n']).to_string())
        };
        read(&modern_target(service, key))
            .or_else(|| read(service))
            .map(decode_stored)
    }

    pub fn exists(service: &str, key: &str) -> bool {
        get(service, key).is_some()
    }

    /// 存储编码：值 hex 化并加 `b16:` 前缀，保证经 security CLI 全程 ASCII。
    /// 工具会把非 ASCII 的 `-w` 值静默 hex 编码存储（读取无从还原），先编码规避。
    fn encode_stored(value: &str) -> String {
        let mut encoded = String::with_capacity(4 + value.len() * 2);
        encoded.push_str("b16:");
        for byte in value.as_bytes() {
            encoded.push_str(&format!("{byte:02x}"));
        }
        encoded
    }

    pub fn set(service: &str, key: &str, value: &str) -> Result<(), String> {
        // 写入走 security CLI 并带 -A（条目 ACL = 允许所有应用）；csman 二进制不经
        // Security.framework 访问钥匙串，避免按二进制签名记录 ACL 导致每次
        // cargo run 重编译后反复弹授权窗。-w 必须带值：security 的交互式密码提示
        // 读 /dev/tty，GUI 调用会永久卡死。
        let target = modern_target(service, key);
        let encoded = encode_stored(value);
        let add = [
            "add-generic-password",
            "-A",
            "-s",
            &target,
            "-a",
            key,
            "-w",
            &encoded,
        ];
        let mut code = run_security(&add);
        if code != 0 {
            // security 不覆盖已存在条目：先删后写。旧 ACL 条目删除时可能弹最后一次授权，
            // 确认后新条目即为 -A，之后读写删除全部静默。
            run_security(&["delete-generic-password", "-s", &target, "-a", key]);
            code = run_security(&add);
        }
        if code != 0 {
            return Err(keychain_error(code));
        }
        Ok(())
    }

    pub fn delete(service: &str, key: &str) -> bool {
        let mut removed = false;
        for target in [modern_target(service, key), service.to_string()] {
            removed |= run_security(&["delete-generic-password", "-s", &target, "-a", key]) == 0;
        }
        removed
    }

    /// 读取值解码：`b16:` 前缀 + 合法 hex 才解码；其余原样返回（兼容旧的无前缀条目）。
    fn decode_stored(raw: String) -> String {
        let Some(hex) = raw.strip_prefix("b16:") else {
            return raw;
        };
        let bytes = hex.as_bytes();
        if hex.len() % 2 != 0 || !bytes.iter().all(u8::is_ascii_hexdigit) {
            return raw;
        }
        (0..hex.len())
            .step_by(2)
            .map(|index| u8::from_str_radix(&hex[index..index + 2], 16).ok())
            .collect::<Option<Vec<u8>>>()
            .and_then(|decoded| String::from_utf8(decoded).ok())
            .unwrap_or(raw)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn hex_encode(bytes: &[u8]) -> String {
            let mut out = String::with_capacity(bytes.len() * 2);
            for byte in bytes {
                out.push_str(&format!("{byte:02x}"));
            }
            out
        }

        #[test]
        fn decode_stored_round_trips_prefixed_hex() {
            let value = "迁移秘密";
            let encoded = format!("b16:{}", hex_encode(value.as_bytes()));
            assert_eq!(decode_stored(encoded), value);
            // encode → decode 回环：中文、ASCII、含换行的值都无损
            for value in ["sk-abc123", "密钥值&\n带符号", ""] {
                assert_eq!(decode_stored(encode_stored(value)), value);
            }
            // 无前缀的旧条目原样返回
            assert_eq!(decode_stored("plain-ascii".into()), "plain-ascii");
            // 前缀后不是合法 hex / 奇数长度 / 解不出合法 UTF-8：原样返回
            assert_eq!(decode_stored("b16:zz".into()), "b16:zz");
            assert_eq!(decode_stored("b16:abc".into()), "b16:abc");
            assert_eq!(decode_stored("b16:ff".into()), "b16:ff");
        }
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
