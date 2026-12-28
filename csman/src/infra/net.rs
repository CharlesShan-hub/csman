//! 网络请求代理解析（更新检查、下载、图标拉取共用）。
//!
//! 优先级：`config.yaml` 的 `proxy` > 环境变量 > Windows 系统代理（注册表）> 直连。
//!
//! 跨平台：
//! - Windows：自动读取当前用户 IE/系统代理（`ProxyEnable` + `ProxyServer`）；
//! - Linux / macOS：读取代理环境变量，或手动在 `config.yaml` 写 `proxy`；
//! - `config.yaml` 的 `proxy` 可写代理 URL（`http://host:port` / `socks5://host:port`），
//!   或 `none` / `off` / `direct` 强制直连，`env` 只看环境变量，`system` 只看系统代理。
//!
//! 说明：ureq 默认不读任何代理（环境变量也不读），这里统一显式构造。

use crate::model::{ConfigFile, config_path, read_yaml};

/// 代理环境变量读取顺序（大小写都兼容；均为 HTTPS 请求优先）。
const PROXY_ENV_KEYS: [&str; 6] = [
    "HTTPS_PROXY",
    "https_proxy",
    "ALL_PROXY",
    "all_proxy",
    "HTTP_PROXY",
    "http_proxy",
];

/// 把用户配置 / 环境变量 / 系统代理里的写入值规范成 ureq 可接受的代理 URL。
///
/// - 无 scheme 时默认 `http://`；
/// - scheme 统一小写（ureq 区分大小写）；
/// - `https://` 映射为 `http://`（代理本身走明文 HTTP CONNECT，不额外 TLS 握手）；
/// - `socks5h://` / `socks://` 映射为 `socks5://`；
/// - 未知 scheme、空主机、非法端口等返回 `None`。
fn parse_proxy_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let (scheme, rest) = match trimmed.split_once("://") {
        Some((scheme, rest)) => (scheme.to_ascii_lowercase(), rest),
        None => ("http".to_string(), trimmed),
    };
    let scheme = match scheme.as_str() {
        "http" | "https" => "http",
        "socks5" | "socks5h" | "socks" => "socks5",
        "socks4" | "socks4a" => "socks4",
        _ => return None,
    };
    let rest = rest.trim_start_matches('/').trim_end_matches('/');
    if rest.is_empty() {
        return None;
    }
    let normalized = format!("{scheme}://{rest}");
    ureq::Proxy::new(&normalized).ok().map(|_| normalized)
}

/// 校验 `config.yaml` 里 `proxy` 的写入值：关键字（none/off/direct/env/system）或可解析的代理地址。
pub fn valid_proxy_setting(raw: &str) -> bool {
    let lower = raw.trim().to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "none" | "off" | "direct" | "env" | "system" | "default"
    ) {
        return true;
    }
    parse_proxy_url(raw).is_some()
}

/// 解析 Windows 的 `ProxyServer` 值：
/// - 单地址 `127.0.0.1:7897`（按 HTTP 代理处理）；
/// - 分协议 `http=host:port;https=host:port;socks=host:port`（优先 https，其次 http，再 socks）。
#[cfg_attr(not(windows), allow(dead_code))]
fn parse_windows_proxy_server(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if !trimmed.contains('=') {
        return parse_proxy_url(trimmed);
    }
    let mut http = None;
    let mut https = None;
    let mut socks = None;
    for part in trimmed.split(';') {
        let Some((proto, addr)) = part.split_once('=') else {
            continue;
        };
        let addr = addr.trim();
        if addr.is_empty() {
            continue;
        }
        match proto.trim().to_ascii_lowercase().as_str() {
            "https" => https = Some(addr.to_string()),
            "http" => http = Some(addr.to_string()),
            "socks" => socks = Some(addr.to_string()),
            _ => {}
        }
    }
    if let Some(addr) = https {
        return parse_proxy_url(&addr);
    }
    if let Some(addr) = http {
        return parse_proxy_url(&addr);
    }
    socks.and_then(|addr| {
        if addr.contains("://") {
            parse_proxy_url(&addr)
        } else {
            parse_proxy_url(&format!("socks5://{addr}"))
        }
    })
}

/// 从可注入的读取器里按环境变量顺序取第一个可用的代理。
fn env_proxy_from(mut lookup: impl FnMut(&str) -> Option<String>) -> Option<String> {
    PROXY_ENV_KEYS
        .iter()
        .find_map(|key| lookup(key).and_then(|value| parse_proxy_url(&value)))
}

fn env_proxy() -> Option<String> {
    env_proxy_from(|key| std::env::var(key).ok())
}

#[cfg(windows)]
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
fn read_internet_setting(name: &str) -> Option<(u32, Vec<u8>)> {
    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_READ, RegCloseKey, RegOpenKeyExW, RegQueryValueExW,
    };

    let subkey = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings");
    let value_name = wide(name);
    unsafe {
        let mut key: HKEY = std::ptr::null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut key) != 0 {
            return None;
        }
        let mut ty: u32 = 0;
        let mut size: u32 = 0;
        let status = RegQueryValueExW(
            key,
            value_name.as_ptr(),
            std::ptr::null(),
            &mut ty,
            std::ptr::null_mut(),
            &mut size,
        );
        if status != 0 || size == 0 {
            RegCloseKey(key);
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        let mut got = size;
        let ok = RegQueryValueExW(
            key,
            value_name.as_ptr(),
            std::ptr::null(),
            &mut ty,
            buf.as_mut_ptr(),
            &mut got,
        ) == 0;
        RegCloseKey(key);
        ok.then_some((ty, buf))
    }
}

/// Windows 系统代理（当前用户）：`ProxyEnable` 开启时读取 `ProxyServer`。
#[cfg(windows)]
fn system_proxy() -> Option<String> {
    use windows_sys::Win32::System::Registry::{REG_DWORD, REG_EXPAND_SZ, REG_SZ};

    let (ty, bytes) = read_internet_setting("ProxyEnable")?;
    if ty != REG_DWORD || bytes.len() < 4 {
        return None;
    }
    let enable = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    if enable == 0 {
        return None;
    }
    let (ty, bytes) = read_internet_setting("ProxyServer")?;
    if ty != REG_SZ && ty != REG_EXPAND_SZ {
        return None;
    }
    parse_windows_proxy_server(&utf16_string(&bytes))
}

/// 非 Windows 平台没有统一的系统代理注册表，返回 None，由 config / 环境变量决定。
#[cfg(not(windows))]
fn system_proxy() -> Option<String> {
    None
}

/// Windows 注册表字符串（UTF-16LE，可能带结尾 NUL）转 String。
#[cfg_attr(not(windows), allow(dead_code))]
fn utf16_string(data: &[u8]) -> String {
    let units: Vec<u16> = (0..data.len() / 2)
        .map(|index| u16::from_le_bytes([data[index * 2], data[index * 2 + 1]]))
        .collect();
    String::from_utf16_lossy(&units)
        .trim_end_matches('\0')
        .to_string()
}

/// 合并配置、环境变量、系统代理三路来源。
///
/// `configured`：`config.yaml` 的 `proxy`；
/// `env` / `system` 由调用方先取好，便于纯函数测试。
fn resolve_proxy(
    configured: Option<&str>,
    env: Option<String>,
    system: impl FnOnce() -> Option<String>,
) -> Option<String> {
    let mode = configured.map(str::trim).filter(|value| !value.is_empty());
    if let Some(mode) = mode {
        match mode.to_ascii_lowercase().as_str() {
            "auto" => {}
            "none" | "off" | "direct" | "false" | "0" => return None,
            "env" => return env,
            "system" => return system(),
            _ => {
                if let Some(proxy) = parse_proxy_url(mode) {
                    return Some(proxy);
                }
            }
        }
    }
    env.or_else(system)
}

/// 当前生效的代理（每次构造客户端时重读配置，改完 `config.yaml` 无需重启）。
fn resolve_proxy_now() -> Option<String> {
    let config: ConfigFile = read_yaml(&config_path()).unwrap_or_default();
    resolve_proxy(config.proxy.as_deref(), env_proxy(), system_proxy)
}

/// 统一的 HTTP 客户端构造器（关闭 ureq 内置探测，改用上面的显式代理）。
pub(crate) fn agent_builder() -> ureq::AgentBuilder {
    let builder = ureq::AgentBuilder::new().try_proxy_from_env(false);
    match resolve_proxy_now().and_then(|url| ureq::Proxy::new(&url).ok()) {
        Some(proxy) => builder.proxy(proxy),
        None => builder,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_proxy_urls() {
        assert_eq!(
            parse_proxy_url("127.0.0.1:7897").as_deref(),
            Some("http://127.0.0.1:7897")
        );
        assert_eq!(
            parse_proxy_url("HTTP://127.0.0.1:7897/").as_deref(),
            Some("http://127.0.0.1:7897")
        );
        assert_eq!(
            parse_proxy_url("https://proxy.local:443").as_deref(),
            Some("http://proxy.local:443")
        );
        assert_eq!(
            parse_proxy_url("socks5://user:pass@127.0.0.1:1080").as_deref(),
            Some("socks5://user:pass@127.0.0.1:1080")
        );
        assert_eq!(
            parse_proxy_url("SOCKS5H://127.0.0.1:1080").as_deref(),
            Some("socks5://127.0.0.1:1080")
        );
        assert_eq!(parse_proxy_url(""), None);
        assert_eq!(parse_proxy_url("   "), None);
        assert_eq!(parse_proxy_url("ftp://127.0.0.1:21"), None);
    }

    #[test]
    fn windows_proxy_server_values() {
        assert_eq!(
            parse_windows_proxy_server("127.0.0.1:7897").as_deref(),
            Some("http://127.0.0.1:7897")
        );
        assert_eq!(
            parse_windows_proxy_server(
                "http=127.0.0.1:7890;https=127.0.0.1:7891;socks=127.0.0.1:1080"
            )
            .as_deref(),
            Some("http://127.0.0.1:7891")
        );
        assert_eq!(
            parse_windows_proxy_server("socks=127.0.0.1:1080").as_deref(),
            Some("socks5://127.0.0.1:1080")
        );
        assert_eq!(parse_windows_proxy_server("  "), None);
    }

    #[test]
    fn proxy_source_priority() {
        let env = || Some("http://env.proxy:8080".to_string());
        let system = || Some("http://sys.proxy:7897".to_string());

        // 显式配置的代理优先
        assert_eq!(
            resolve_proxy(Some("127.0.0.1:1080"), env(), system).as_deref(),
            Some("http://127.0.0.1:1080")
        );
        // 强制直连
        assert_eq!(resolve_proxy(Some("none"), env(), system), None);
        assert_eq!(resolve_proxy(Some("direct"), env(), system), None);
        // 只看环境变量
        assert_eq!(
            resolve_proxy(Some("env"), env(), || panic!("不应读取系统代理")).as_deref(),
            Some("http://env.proxy:8080")
        );
        assert_eq!(
            resolve_proxy(Some("env"), None, || panic!("不应读取系统代理")),
            None
        );
        // 只看系统代理
        assert_eq!(
            resolve_proxy(Some("system"), None, system).as_deref(),
            Some("http://sys.proxy:7897")
        );
        // 未配置：环境变量 > 系统代理
        assert_eq!(
            resolve_proxy(None, env(), system).as_deref(),
            Some("http://env.proxy:8080")
        );
        assert_eq!(resolve_proxy(None, None, system).as_deref(), {
            Some("http://sys.proxy:7897")
        });
        assert_eq!(resolve_proxy(None, None, || None), None);
    }

    #[test]
    fn env_lookup_order_and_skips_invalid() {
        let proxy = env_proxy_from(|key| match key {
            "HTTPS_PROXY" => Some("   ".to_string()),
            "https_proxy" => Some("ftp://bad".to_string()),
            "ALL_PROXY" => Some("127.0.0.1:7897".to_string()),
            "HTTP_PROXY" => Some("http://should-not-use:1".to_string()),
            _ => None,
        });
        assert_eq!(proxy.as_deref(), Some("http://127.0.0.1:7897"));
    }

    #[test]
    fn decode_utf16_registry_string() {
        let mut bytes = Vec::new();
        for unit in "127.0.0.1:7897\0".encode_utf16() {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        assert_eq!(utf16_string(&bytes), "127.0.0.1:7897");
    }
}
