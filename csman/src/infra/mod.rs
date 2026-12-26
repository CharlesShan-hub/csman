//! 共享基础设施与平台适配：
//!
//! - 资源与文案：`bundled`（内嵌资源读取）、`icon_names`（内置图标名单）、`i18n`（界面文案）；
//! - AI 侧边栏：`ai`（服务商配置、凭据存取与流式对话）、`ai_tools`（AI 工具调用）；
//! - 平台集成：`net`（网络代理）、`path_env`（用户 PATH）、`secrets`（系统凭据库）、`window_icon`（窗口图标）；
//! - 运行维护：`backup`（加密备份与恢复）、`install`（安装标记与数据目录）、`updater`（应用自更新）。

pub mod ai;
pub mod ai_tools;
pub mod backup;
pub mod bundled;
pub mod i18n;
pub mod icon_names;
pub mod install;
pub mod net;
pub mod path_env;
pub mod secrets;
pub mod updater;
pub mod window_icon;
