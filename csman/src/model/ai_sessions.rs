//! AI 会话持久化：`ai_sessions.yaml` 存历史对话（标题 + 消息），面板可多会话切换。
//!
//! 结构兼容：`role` / `messages` 等字段缺省时给空值；读取时做条数与单条长度
//! 截断，防止异常膨胀的文件拖慢启动。写入走共享写锁 + 原子替换。

use serde::{Deserialize, Serialize};

/// 单个会话最多保留的消息条数（超出丢最旧的）。
const MAX_MESSAGES: usize = 200;
/// 单条消息内容的最大字符数（超长截断，工具输出等大块文本为主）。
const MAX_CONTENT: usize = 20_000;
/// 最多保留的会话个数（超出丢最旧的）。
const MAX_SESSIONS: usize = 50;

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct AiSessionsFile {
    #[serde(default)]
    pub next_id: i64,
    #[serde(default)]
    pub sessions: Vec<AiSessionRecord>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct AiSessionRecord {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub title: String,
    /// 会话模式：agent（可用工具）/ chat（纯对话只读）。
    #[serde(default)]
    pub mode: String,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub updated_at: i64,
    #[serde(default)]
    pub messages: Vec<AiMessageRecord>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct AiMessageRecord {
    /// user / assistant / tool。
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub at: Option<i64>,
}

impl AiMessageRecord {
    /// 兼容读取：role 归一、内容截断。
    fn sanitized(mut self) -> Self {
        if !matches!(self.role.as_str(), "user" | "assistant" | "tool") {
            self.role = "assistant".into();
        }
        if self.content.chars().count() > MAX_CONTENT {
            self.content = self.content.chars().take(MAX_CONTENT).collect();
        }
        self
    }

    /// 转成界面层的消息结构。
    pub fn to_message(&self) -> crate::infra::ai::AiMessage {
        crate::infra::ai::AiMessage {
            role: match self.role.as_str() {
                "user" => crate::infra::ai::AiRole::User,
                "tool" => crate::infra::ai::AiRole::Tool,
                _ => crate::infra::ai::AiRole::Assistant,
            },
            content: self.content.clone(),
            at: self.at,
            // 展开状态只存在于界面内存视图，恢复会话一律收起
            expanded: false,
        }
    }

    /// 从界面层的消息结构转换（落盘用）。
    pub fn from_message(message: &crate::infra::ai::AiMessage) -> Self {
        Self {
            role: match message.role {
                crate::infra::ai::AiRole::User => "user".into(),
                crate::infra::ai::AiRole::Tool => "tool".into(),
                crate::infra::ai::AiRole::Assistant => "assistant".into(),
            },
            content: message.content.clone(),
            at: message.at,
        }
    }
}

impl AiSessionRecord {
    /// 兼容读取：标题截断、消息条数截断（保留最新）、模式归一。
    pub fn sanitized(mut self) -> Self {
        if self.title.chars().count() > 60 {
            self.title = self.title.chars().take(60).collect();
        }
        if self.mode != "agent" && self.mode != "chat" {
            self.mode = "agent".into();
        }
        if self.messages.len() > MAX_MESSAGES {
            self.messages = self.messages.split_off(self.messages.len() - MAX_MESSAGES);
        }
        self.messages = self
            .messages
            .into_iter()
            .map(AiMessageRecord::sanitized)
            .collect();
        self
    }
}

/// 读取全部会话（文件不存在 / 损坏时返回空表）。
pub fn load_ai_sessions() -> AiSessionsFile {
    let path = path();
    let file: AiSessionsFile = super::files::read_yaml(&path).unwrap_or_default();
    file.sanitized()
}

/// 写回全部会话（丢最旧的超出部分；写失败返回错误文本）。
pub fn save_ai_sessions(file: &AiSessionsFile) -> Result<(), String> {
    let _lock = super::write::lock_writes()?;
    let mut trimmed = file.clone().sanitized();
    if trimmed.sessions.len() > MAX_SESSIONS {
        let keep = trimmed
            .sessions
            .split_off(trimmed.sessions.len() - MAX_SESSIONS);
        trimmed.sessions = keep;
    }
    let value =
        serde_yaml::to_value(&trimmed).map_err(|e| format!("ai_sessions serialize failed: {e}"))?;
    super::write::write_value(&path(), &value)
}

/// 新建一条会话记录（标题空，发送首条消息时自动生成）。
pub fn new_session_record(id: i64, mode: &str, at: i64) -> AiSessionRecord {
    AiSessionRecord {
        id,
        title: String::new(),
        mode: mode.to_string(),
        created_at: at,
        updated_at: at,
        messages: Vec::new(),
    }
}

fn path() -> std::path::PathBuf {
    super::home_dir().join("ai_sessions.yaml")
}

impl AiSessionsFile {
    /// 兼容读取：next_id 至少大于现有最大 id，会话截断。
    fn sanitized(self) -> Self {
        let mut sessions: Vec<AiSessionRecord> = self
            .sessions
            .into_iter()
            .map(AiSessionRecord::sanitized)
            .collect();
        if sessions.len() > MAX_SESSIONS {
            sessions = sessions.split_off(sessions.len() - MAX_SESSIONS);
        }
        let mut next_id = self.next_id.max(1);
        if let Some(max_id) = sessions.iter().map(|s| s.id).max() {
            next_id = next_id.max(max_id + 1);
        }
        AiSessionsFile { next_id, sessions }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitized_trims_messages_and_normalizes_role() {
        let mut record = AiSessionRecord {
            id: 1,
            title: "长标题".repeat(40),
            mode: "weird".into(),
            created_at: 1,
            updated_at: 2,
            messages: (0..(MAX_MESSAGES + 10))
                .map(|i| AiMessageRecord {
                    // 未知 role 放最后一条（截断保留最新，最早一条会被丢弃）
                    role: if i == MAX_MESSAGES + 9 {
                        "unknown".into()
                    } else {
                        "user".into()
                    },
                    content: "x".repeat(MAX_CONTENT + 5),
                    at: Some(i as i64),
                })
                .collect(),
        };
        record = record.sanitized();
        assert_eq!(record.messages.len(), MAX_MESSAGES);
        assert_eq!(
            record
                .messages
                .last()
                .map(|message| message.role.as_str())
                .unwrap_or_default(),
            "assistant"
        );
        assert_eq!(record.messages[0].content.chars().count(), MAX_CONTENT);
        assert_eq!(record.title.chars().count(), 60);
    }

    #[test]
    fn sessions_file_sanitized_advances_next_id() {
        let file = AiSessionsFile {
            next_id: 1,
            sessions: vec![AiSessionRecord {
                id: 7,
                title: String::new(),
                mode: "agent".into(),
                created_at: 0,
                updated_at: 0,
                messages: Vec::new(),
            }],
        };
        let file = file.sanitized();
        assert_eq!(file.next_id, 8);
        assert_eq!(file.sessions.len(), 1);
    }

    #[test]
    fn message_record_converts_roles() {
        use crate::infra::ai::{AiMessage, AiRole};
        let record = AiMessageRecord {
            role: "user".into(),
            content: "你好".into(),
            at: Some(42),
        };
        let message = record.to_message();
        assert!(matches!(message.role, AiRole::User));
        assert_eq!(message.content, "你好");
        let back = AiMessageRecord::from_message(&message);
        assert_eq!(back.role, "user");
        assert_eq!(back.at, Some(42));
        let tool = AiMessage {
            role: AiRole::Tool,
            content: "ls".into(),
            at: None,
            expanded: false,
        };
        assert_eq!(AiMessageRecord::from_message(&tool).role, "tool");
    }

    #[test]
    fn sessions_yaml_round_trips_tool_messages() {
        use crate::infra::ai::AiRole;
        // 工具调用消息（含中文、多行输出）经 serde_yaml 落盘再读回：
        // role 不漂移、内容不丢，重启恢复会话依赖这一点
        let file = AiSessionsFile {
            next_id: 2,
            sessions: vec![AiSessionRecord {
                id: 1,
                title: "pkm项目帮我介绍一下".into(),
                mode: "agent".into(),
                created_at: 1,
                updated_at: 5,
                messages: vec![
                    AiMessageRecord {
                        role: "user".into(),
                        content: "pkm项目帮我介绍一下".into(),
                        at: Some(1),
                    },
                    AiMessageRecord {
                        role: "assistant".into(),
                        content: "我先看看项目结构".into(),
                        at: Some(2),
                    },
                    AiMessageRecord {
                        role: "tool".into(),
                        content: "list_dir \nREADME.md\nnotes/\n采集.md".into(),
                        at: Some(3),
                    },
                    AiMessageRecord {
                        role: "assistant".into(),
                        content: "pkm 是一个个人知识管理项目……".into(),
                        at: Some(4),
                    },
                ],
            }],
        };
        let text = serde_yaml::to_string(&file).expect("serialize");
        let back: AiSessionsFile = serde_yaml::from_str(&text).expect("deserialize");
        assert_eq!(back.sessions[0].messages.len(), 4);
        assert_eq!(back.sessions[0].messages[2].role, "tool");
        assert!(back.sessions[0].messages[2].content.contains("采集.md"));
        // 归一化后仍保持 tool 身份（sanitized 是启动读取的必经路径）
        let record = back.sessions.into_iter().next().unwrap().sanitized();
        let restored: Vec<_> = record
            .messages
            .iter()
            .map(AiMessageRecord::to_message)
            .collect();
        assert!(matches!(restored[2].role, AiRole::Tool));
        assert!(matches!(restored[0].role, AiRole::User));
        assert!(matches!(restored[3].role, AiRole::Assistant));
    }
}
