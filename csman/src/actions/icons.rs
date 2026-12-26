//! 图标下载：从 jsDelivr 拉取 lucide-static 的 SVG 存进用户数据目录，随用随下。

use std::sync::OnceLock;

use crate::infra::i18n::{t, tf};
use crate::infra::icon_names::{ICON_NAMES, LUCIDE_VERSION};

/// 共享 HTTP 客户端：连接池复用 keep-alive 连接，批量下载免掉每次 TLS 握手。
static AGENT: OnceLock<ureq::Agent> = OnceLock::new();

fn http_agent() -> ureq::Agent {
    AGENT
        .get_or_init(|| {
            crate::infra::net::agent_builder()
                .timeout(std::time::Duration::from_secs(6))
                .build()
        })
        .clone()
}

/// 图标搜索：按子串过滤全量名单（本地图标排前面），最多返回 `limit` 个。
pub fn search_icons(query: &str, limit: usize) -> Vec<String> {
    let query = query.trim().to_lowercase();
    let mut local = Vec::new();
    let mut remote = Vec::new();
    for name in ICON_NAMES {
        if !query.is_empty() && !name.contains(&query) {
            continue;
        }
        if crate::infra::bundled::icon_available(name) {
            local.push(name.to_string());
        } else {
            remote.push(name.to_string());
        }
    }
    local.into_iter().chain(remote).take(limit).collect()
}

/// 图标 CDN 候选：fastly 镜像在国内通常比主站快，失败再回退主站。
const ICON_CDNS: [&str; 2] = ["https://fastly.jsdelivr.net", "https://cdn.jsdelivr.net"];

/// 下载一个图标 SVG 到 ~/.csman/icons/svg/（CDN 依次回退）；已存在直接返回成功。
pub fn download_icon(name: &str) -> Result<(), String> {
    if crate::infra::bundled::icon_available(name) {
        return Ok(());
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(t("actions.icons.invalid_name").into());
    }
    let mut last_err = t("actions.icons.download_failed_hint").to_string();
    for base in ICON_CDNS {
        let url = format!("{base}/npm/lucide-static@{LUCIDE_VERSION}/icons/{name}.svg");
        let attempt = http_agent().get(&url).call();
        match attempt {
            Ok(response) => match response.into_string() {
                Ok(body) => {
                    let dir = crate::model::config_dir().join("icons").join("svg");
                    let written = std::fs::create_dir_all(&dir)
                        .and_then(|_| std::fs::write(dir.join(format!("{name}.svg")), body));
                    return match written {
                        Ok(()) => {
                            // 登记进内存缓存，下一帧渲染立即可见
                            crate::infra::bundled::register_user_icon(name);
                            Ok(())
                        }
                        Err(e) => Err(tf(
                            "actions.icons.save_failed",
                            &[("error", &e.to_string())],
                        )),
                    };
                }
                Err(e) => {
                    last_err = tf(
                        "actions.icons.read_body_failed",
                        &[("error", &e.to_string())],
                    )
                }
            },
            Err(e) => {
                last_err = tf(
                    "actions.icons.download_failed",
                    &[("error", &e.to_string())],
                )
            }
        }
    }
    Err(last_err)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_filters_and_limits() {
        let results = search_icons("chevron", 10);
        assert!(!results.is_empty());
        assert!(results.len() <= 10);
        assert!(results.iter().all(|name| name.contains("chevron")));
        // 无关键词时本地图标排最前（精选顺序已被字母序覆盖，但本地一定在前）
        let all = search_icons("", 5);
        assert_eq!(all.len(), 5);
        assert!(crate::infra::bundled::icon_available(&all[0]));
    }
}
