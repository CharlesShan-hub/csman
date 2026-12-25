//! 解析 Windows 下指向 WSL 的 UNC 路径（`\\wsl.localhost\<发行版>\...` 等），
//! 供打开目录、编辑器和终端按场景选择 Windows 或 WSL 内的路径形式。

/// 解析后的 WSL 路径：发行版名与 Linux 内绝对路径。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WslPath {
    pub distro: String,
    pub linux_path: String,
}

fn strip_prefix_ignore_ascii_case<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    (text.len() >= prefix.len()
        && text.as_bytes()[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes()))
    .then(|| &text[prefix.len()..])
}

/// 解析 `\\wsl.localhost\<发行版>\...`、`\\wsl$\<发行版>\...` 与
/// `\\?\UNC\wsl.localhost\<发行版>\...`，也兼容 `/` 分隔。
pub(crate) fn parse_wsl_unc(raw: &str) -> Option<WslPath> {
    let normalized = raw.trim().replace('/', "\\");
    let rest = strip_prefix_ignore_ascii_case(&normalized, r"\\?\UNC\")
        .or_else(|| normalized.strip_prefix(r"\\"))?;
    let mut parts = rest.split('\\').filter(|part| !part.is_empty());
    let host = parts.next()?;
    if !(host.eq_ignore_ascii_case("wsl.localhost") || host.eq_ignore_ascii_case("wsl$")) {
        return None;
    }
    let distro = parts.next()?;
    let tail: Vec<&str> = parts.collect();
    let linux_path = if tail.is_empty() {
        "/".to_string()
    } else {
        format!("/{}", tail.join("/"))
    };
    Some(WslPath {
        distro: distro.to_string(),
        linux_path,
    })
}

/// 返回可直接交给 `explorer.exe` 的普通 UNC 路径（去掉 `\\?\` 前缀并统一分隔符）。
#[cfg(windows)]
pub(crate) fn unc_for_explorer(raw: &str) -> Option<String> {
    let normalized = raw.trim().replace('/', "\\");
    if let Some(rest) = strip_prefix_ignore_ascii_case(&normalized, r"\\?\UNC\") {
        return Some(format!(r"\\{rest}"));
    }
    if normalized.starts_with(r"\\") && !normalized.starts_with(r"\\?\") {
        return Some(normalized);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_wsl_localhost_path() {
        let parsed = parse_wsl_unc(
            r"\\wsl.localhost\Ubuntu\home\charles\project\playground\learn-java\learn-javase",
        )
        .unwrap();
        assert_eq!(parsed.distro, "Ubuntu");
        assert_eq!(
            parsed.linux_path,
            "/home/charles/project/playground/learn-java/learn-javase"
        );
    }

    #[test]
    fn parses_wsl_dollar_forward_slash_and_verbatim_forms() {
        let legacy = parse_wsl_unc("//wsl$/Ubuntu-22.04/home/charles").unwrap();
        assert_eq!(legacy.distro, "Ubuntu-22.04");
        assert_eq!(legacy.linux_path, "/home/charles");

        let verbatim =
            parse_wsl_unc(r"\\?\UNC\WSL.LOCALHOST\Ubuntu\home\Charles\Case").unwrap();
        assert_eq!(verbatim.distro, "Ubuntu");
        assert_eq!(verbatim.linux_path, "/home/Charles/Case");

        let root = parse_wsl_unc(r"\\wsl.localhost\Ubuntu").unwrap();
        assert_eq!(root.linux_path, "/");
    }

    #[test]
    fn rejects_non_wsl_paths() {
        assert!(parse_wsl_unc(r"C:\Users\charles").is_none());
        assert!(parse_wsl_unc(r"\\server\share\project").is_none());
        assert!(parse_wsl_unc(r"\\wsl.localhost").is_none());
        assert!(parse_wsl_unc("/home/charles").is_none());
    }

    #[cfg(windows)]
    #[test]
    fn prepares_explorer_unc_without_verbatim_prefix() {
        assert_eq!(
            unc_for_explorer(r"\\wsl.localhost\Ubuntu\home\charles").as_deref(),
            Some(r"\\wsl.localhost\Ubuntu\home\charles")
        );
        assert_eq!(
            unc_for_explorer(r"\\?\UNC\wsl.localhost\Ubuntu\home\charles").as_deref(),
            Some(r"\\wsl.localhost\Ubuntu\home\charles")
        );
        assert_eq!(
            unc_for_explorer("//wsl.localhost/Ubuntu/home/charles").as_deref(),
            Some(r"\\wsl.localhost\Ubuntu\home\charles")
        );
        assert!(unc_for_explorer(r"C:\Users\charles").is_none());
    }
}
