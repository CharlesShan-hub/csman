//! AI 侧边栏基础设施：服务商配置、系统凭据存取与 genai 流式对话封装。
//!
//! 约定：
//! - 多套服务商 / 模型 / 自定义地址存 config.yaml；API key 按配置 id 只进系统凭据库
//!   （service = `csman/_ai`，默认配置沿用 `api-key`，其余为 `api-key-<id>`），任何输出前先脱敏。
//! - 对话在专用线程内自建 tokio runtime 跑 genai 流式请求，
//!   事件经 `std::sync::mpsc` 回传 GUI；UI 丢弃 Receiver 后线程自动收尾。

use std::sync::mpsc::{Receiver, Sender, channel};

use futures_util::StreamExt;
use genai::Client;
use genai::ServiceTarget;
use genai::adapter::AdapterKind;
use genai::chat::{ChatMessage, ChatRequest, ChatRole, ChatStreamEvent};
use genai::resolver::{AuthData, Endpoint};

use crate::infra::i18n::t;
use crate::model::{ConfigFile, DEFAULT_AI_PROFILE_ID};

/// 可选服务商标识（配置里保存的就是这些字符串，不翻译）。
pub const PROVIDERS: &[&str] = &[
    "openai",
    "anthropic",
    "gemini",
    "deepseek",
    "kimi",
    "moonshot",
    "ollama",
];

/// 凭据库命名空间：与连接 / 项目密钥同库不同 service。
const SERVICE_ID: &str = "_ai";
const KEY_ID: &str = "api-key";

// ---------- 凭据 ----------

fn key_service() -> String {
    crate::infra::secrets::service(SERVICE_ID)
}

/// 默认配置沿用旧版 `api-key`，其余配置各自独立，避免切换时互相覆盖。
fn key_id(profile_id: &str) -> String {
    let id = profile_id.trim();
    if id.is_empty() || id == DEFAULT_AI_PROFILE_ID {
        KEY_ID.to_string()
    } else {
        format!("{KEY_ID}-{id}")
    }
}

/// 读取指定配置的 AI API key（明文，仅在发起请求 / 保存表单时使用）。
pub fn get_key(profile_id: &str) -> Option<String> {
    crate::infra::secrets::get(&key_service(), &key_id(profile_id))
}

pub fn has_key(profile_id: &str) -> bool {
    crate::infra::secrets::exists(&key_service(), &key_id(profile_id))
}

pub fn set_key(profile_id: &str, value: &str) -> Result<(), String> {
    crate::infra::secrets::set(&key_service(), &key_id(profile_id), value)
}

pub fn delete_key(profile_id: &str) -> bool {
    crate::infra::secrets::delete(&key_service(), &key_id(profile_id))
}

// ---------- 配置 ----------

/// 侧边栏对话需要的服务商配置（不含凭据值，发送前从凭据库现取）。
#[derive(Clone, Debug)]
pub struct AiConfig {
    /// 对应当前 AI 配置的 id，用于定位凭据库里的 API key。
    pub profile_id: String,
    pub provider: String,
    pub base_url: Option<String>,
    pub model: String,
}

impl AiConfig {
    /// 从 config.yaml 的当前配置读取；provider 未配置时按 openai（OpenAI 兼容协议）处理。
    pub fn from_config(config: &ConfigFile) -> Self {
        let profile = config.active_ai_profile();
        Self {
            profile_id: profile.id,
            provider: profile
                .provider
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "openai".into()),
            base_url: profile.base_url.filter(|s| !s.trim().is_empty()),
            model: profile
                .model
                .map(|s| s.trim().to_string())
                .unwrap_or_default(),
        }
    }

    /// 配置是否就绪：需要服务商与模型名，且除 ollama 外都要已保存 API key。
    pub fn ready(&self, has_key: bool) -> bool {
        !self.provider.is_empty()
            && !self.model.is_empty()
            && (self.provider == "ollama" || has_key)
    }
}

/// 服务商标识 → genai 适配器；未识别的标识按 OpenAI 兼容协议走（配合自定义地址）。
pub fn adapter_kind(provider: &str) -> AdapterKind {
    match provider.trim().to_ascii_lowercase().as_str() {
        "anthropic" => AdapterKind::Anthropic,
        "gemini" => AdapterKind::Gemini,
        "deepseek" => AdapterKind::DeepSeek,
        "kimi" => AdapterKind::Kimi,
        "moonshot" => AdapterKind::Moonshot,
        "ollama" => AdapterKind::Ollama,
        _ => AdapterKind::OpenAI,
    }
}

// ---------- 会话 ----------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AiRole {
    User,
    Assistant,
    /// 工具调用记录（仅界面展示；发送给模型的消息序列在 AI 线程内维护）。
    Tool,
}

/// 会话模式：Agent 可调用工具（读写文件、执行命令）；Chat 纯对话只读。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AiMode {
    Agent,
    Chat,
}

impl AiMode {
    /// 配置里存储的字符串标识（不翻译）。
    pub fn as_str(self) -> &'static str {
        match self {
            AiMode::Agent => "agent",
            AiMode::Chat => "chat",
        }
    }

    /// 从存储标识解析；未知值按 Agent 处理（与旧数据兼容）。
    pub fn from_str(value: &str) -> Self {
        if value == "chat" {
            AiMode::Chat
        } else {
            AiMode::Agent
        }
    }
}

#[derive(Clone, Debug)]
pub struct AiMessage {
    pub role: AiRole,
    pub content: String,
    /// Unix 毫秒时间戳：提问为发送时刻，回答为流结束时刻。
    pub at: Option<i64>,
    /// 工具块的展开状态：新输出到达时展开，后续事件或对话结束自动收起，点击头部可再展开。
    /// 仅内存视图状态，不进会话记录（重启恢复后一律收起）。
    pub expanded: bool,
}

/// 后台线程回传给 UI 的事件。
pub enum AiEvent {
    Chunk(String),
    /// AI 请求执行命令（run_command），等待用户在确认弹窗放行。
    Confirm(String),
    /// 一个工具调用完成；UI 先落盘流式文本再追加工具记录。
    Tool(String),
    Done,
    Fail(String),
}

/// 用户对 run_command 确认弹窗的决定（UI → AI 线程）。
#[derive(Debug)]
pub enum AiDecision {
    Allow,
    Deny,
}

/// 一次对话的通道句柄：events 收流式事件，decisions 回传工具确认结果。
pub struct ChatHandle {
    pub events: Receiver<AiEvent>,
    pub decisions: Sender<AiDecision>,
}

/// 工具调用轮数上限：超过后最后一次请求不再携带工具，强制模型用文字收尾。
const MAX_TOOL_ROUNDS: usize = 12;

/// 连通性探测的结果事件（一次成败即终态）。
pub enum ProbeEvent {
    Ok(String),
    Err(String),
}

/// 当前 Unix 毫秒时间戳。
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// 时间戳格式化为本地 HH:MM:SS（消息时间显示用）。
pub fn format_message_time(at_ms: i64) -> String {
    use chrono::TimeZone;
    chrono::Local
        .timestamp_millis_opt(at_ms)
        .single()
        .map(format_time_hms)
        .unwrap_or_default()
}

fn format_time_hms<Tz: chrono::TimeZone>(dt: chrono::DateTime<Tz>) -> String
where
    Tz::Offset: std::fmt::Display,
{
    dt.format("%H:%M:%S").to_string()
}

/// 内置系统提示：助手角色说明 +（Agent 模式追加）工具使用规则 + 项目 SKILL.md。
pub fn system_prompt(mode: AiMode) -> String {
    let tools_section = match mode {
        AiMode::Agent => format!("{}\n\n", t("ai.system_prompt_tools")),
        AiMode::Chat => String::new(),
    };
    format!(
        "{}\n\n{}---\n\n{}",
        t("ai.system_prompt"),
        tools_section,
        crate::cli::skill::SKILL_MD
    )
}

/// 把历史与最新提问组装成 genai 消息序列（系统提示置首，空内容跳过）。
///
/// 工具记录不丢弃：旧会话只保存了展示文本、没有 call_id，无法还原成协议层的
/// `role: tool`，因此带标签并入相邻的 assistant 消息作为上下文，让后续提问能引用
/// 上一轮真实的命令与输出；同一轮内的工具结果仍由 `push_tool_round` 按原生格式回灌。
/// 相邻同角色消息统一合并，保证 user / assistant 交替（兼容要求严格交替的接口）。
pub fn build_messages(history: &[AiMessage], question: &str, mode: AiMode) -> Vec<ChatMessage> {
    let mut messages = vec![ChatMessage::system(system_prompt(mode))];
    let tool_label = t("ai.history.tool_record_label");
    for message in history {
        let text = message.content.trim();
        if text.is_empty() {
            continue;
        }
        match message.role {
            AiRole::User => push_merged(&mut messages, ChatRole::User, text),
            AiRole::Assistant => push_merged(&mut messages, ChatRole::Assistant, text),
            AiRole::Tool => {
                let folded = format!("{tool_label}\n{text}");
                push_merged(&mut messages, ChatRole::Assistant, &folded);
            }
        }
    }
    push_merged(&mut messages, ChatRole::User, question);
    messages
}

/// 追加一条消息；与上一条同角色（system 除外）时合并，避免连续同角色消息。
fn push_merged(messages: &mut Vec<ChatMessage>, role: ChatRole, text: &str) {
    if role != ChatRole::System
        && let Some(last) = messages.last_mut()
        && last.role == role
    {
        let merged = match last.content.first_text() {
            Some(previous) if !previous.is_empty() => format!("{previous}\n\n{text}"),
            _ => text.to_string(),
        };
        *last = match role {
            ChatRole::User => ChatMessage::user(merged),
            _ => ChatMessage::assistant(merged),
        };
        return;
    }
    messages.push(match role {
        ChatRole::User => ChatMessage::user(text),
        _ => ChatMessage::assistant(text),
    });
}

/// 启动一次流式对话：专用线程内跑 tokio runtime，事件经 mpsc 回传；
/// run_command 类工具经 `ChatHandle.decisions` 等待 UI 确认。
/// UI 侧 drop 返回的 events Receiver 后，线程在下一次发送 / 结束时退出。
pub fn spawn_chat(
    cfg: &AiConfig,
    mode: AiMode,
    history: &[AiMessage],
    question: &str,
    cwd: &str,
) -> ChatHandle {
    let (tx, rx) = channel();
    let (decision_tx, decision_rx) = channel();
    let messages = build_messages(history, question, mode);
    let conn = AiConn {
        provider: cfg.provider.clone(),
        base_url: cfg.base_url.clone(),
        key: get_key(&cfg.profile_id),
    };
    let model = cfg.model.clone();
    let cwd = cwd.to_string();
    let spawned = std::thread::Builder::new()
        .name("csman-ai".into())
        .spawn(move || run_chat(tx, decision_rx, conn, model, cwd, messages, mode));
    match spawned {
        Ok(_) => ChatHandle {
            events: rx,
            decisions: decision_tx,
        },
        // 线程创建失败极罕见：新开通道立即回报错误
        Err(_) => {
            let (tx, rx) = channel();
            let _ = tx.send(AiEvent::Fail(t("ai.error.thread_failed").to_string()));
            let (dead_tx, _) = channel();
            ChatHandle {
                events: rx,
                decisions: dead_tx,
            }
        }
    }
}

/// 自定义 API 地址规范化：genai 用 `Url::join` 拼 "chat/completions"（RFC 3986 语义），
/// base 不以 '/' 结尾时最后一段（如 `/v1`）会被替换掉，因此统一补尾斜杠。
fn normalize_base_url(url: &str) -> String {
    let trimmed = url.trim();
    if trimmed.ends_with('/') {
        trimmed.to_string()
    } else {
        format!("{trimmed}/")
    }
}

/// 模型名与自定义地址纠偏：两栏容易填反（URL 填进模型栏、模型填进地址栏），保存前自动交换。
/// 仅在"模型像 URL 而地址不像"时交换；两者都像或都不像时保持原样。
pub fn normalize_model_and_base(model: &str, base_url: &str) -> (String, String) {
    let looks_url = |s: &str| s.starts_with("http://") || s.starts_with("https://");
    if looks_url(model) && !looks_url(base_url) {
        (base_url.to_string(), model.to_string())
    } else {
        (model.to_string(), base_url.to_string())
    }
}

/// 自定义地址可用性：留空走服务商官方地址；非空必须是绝对 URL（genai 会整体当 URL 解析）。
pub fn is_usable_base_url(url: &str) -> bool {
    url.is_empty() || url.starts_with("http://") || url.starts_with("https://")
}

/// 组装 genai 客户端：按服务商选适配器，覆盖自定义地址与 key（打开设置页的配置）。
fn build_client(
    provider: &str,
    base_url: Option<&str>,
    key: Option<&str>,
) -> Result<Client, String> {
    let base_owned = base_url.map(normalize_base_url);
    let key_owned = key.map(str::to_string);
    Client::builder()
        .with_adapter_kind(adapter_kind(provider))
        .with_service_target_resolver_fn(move |mut target: ServiceTarget| {
            if let Some(url) = base_owned.clone() {
                target.endpoint = Endpoint::from_owned(url);
            }
            if let Some(key) = key_owned.clone() {
                target.auth = AuthData::from_single(key);
            }
            Ok(target)
        })
        .build()
        .map_err(|err| err.to_string())
}

/// 启动一次连通性探测：单条 `ping` 消息（不带助手系统提示），结果一次性回传。
pub fn spawn_probe(cfg: &AiConfig) -> Receiver<ProbeEvent> {
    let (tx, rx) = channel();
    let provider = cfg.provider.clone();
    let base_url = cfg.base_url.clone();
    let model = cfg.model.clone();
    let key = get_key(&cfg.profile_id);
    let spawned = std::thread::Builder::new()
        .name("csman-ai-probe".into())
        .spawn(move || {
            let messages = vec![ChatMessage::user("ping")];
            let model_iden = genai::ModelIden::new(adapter_kind(&provider), &model);
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build();
            let outcome = match runtime {
                Ok(runtime) => match build_client(&provider, base_url.as_deref(), key.as_deref()) {
                    Ok(client) => runtime.block_on(probe_once(&client, model_iden, messages)),
                    Err(err) => Err(err),
                },
                Err(err) => Err(err.to_string()),
            };
            let event = match outcome {
                Ok(text) => ProbeEvent::Ok(text),
                Err(message) => ProbeEvent::Err(sanitize(message, key.as_deref())),
            };
            let _ = tx.send(event);
        });
    match spawned {
        Ok(_) => rx,
        Err(_) => {
            let (tx, rx) = channel();
            let _ = tx.send(ProbeEvent::Err(t("ai.error.thread_failed").to_string()));
            rx
        }
    }
}

/// 一次对话的连接参数：服务商、可选自定义地址与 key（线程内移动，避免长参数表）。
struct AiConn {
    provider: String,
    base_url: Option<String>,
    key: Option<String>,
}

fn run_chat(
    tx: Sender<AiEvent>,
    decision_rx: Receiver<AiDecision>,
    conn: AiConn,
    model: String,
    cwd: String,
    messages: Vec<ChatMessage>,
    mode: AiMode,
) {
    let model_iden = genai::ModelIden::new(adapter_kind(&conn.provider), &model);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build();
    let outcome = match runtime {
        Ok(runtime) => {
            let client = build_client(
                &conn.provider,
                conn.base_url.as_deref(),
                conn.key.as_deref(),
            );
            match client {
                Ok(client) => runtime.block_on(chat_loop(
                    &client,
                    model_iden,
                    messages,
                    &cwd,
                    &tx,
                    &decision_rx,
                    mode,
                )),
                Err(err) => Err(err),
            }
        }
        Err(err) => Err(err.to_string()),
    };
    let fail = match outcome {
        Ok(()) => None,
        Err(message) => Some(sanitize(message, conn.key.as_deref())),
    };
    if let Some(message) = fail {
        let _ = tx.send(AiEvent::Fail(message));
    }
    let _ = tx.send(AiEvent::Done);
}

/// 工具调用主循环：流式一轮 → 有工具调用就执行（run_command 走确认）→ 回灌结果再流。
/// Chat 模式不携带工具，模型只能用文字回答（只读）。
async fn chat_loop(
    client: &Client,
    model: genai::ModelIden,
    messages: Vec<ChatMessage>,
    cwd: &str,
    tx: &Sender<AiEvent>,
    decision_rx: &Receiver<AiDecision>,
    mode: AiMode,
) -> Result<(), String> {
    let tools = crate::infra::ai_tools::tool_defs();
    let options = genai::chat::ChatOptions {
        capture_content: Some(true),
        capture_tool_calls: Some(mode == AiMode::Agent),
        ..Default::default()
    };
    let mut messages = messages;
    let mut round = 0usize;
    loop {
        let request = build_round_request(&messages, round, &tools, mode);
        round += 1;
        let end = match stream_round(client, model.clone(), request, options.clone(), tx).await? {
            Some(end) => end,
            // UI 丢弃接收端（停止 / 清空 / 关面板）：立即收尾
            None => return Ok(()),
        };
        let calls: Vec<_> = end
            .captured_tool_calls()
            .map(|refs| refs.into_iter().cloned().collect())
            .unwrap_or_default();
        if calls.is_empty() {
            return Ok(());
        }
        // 先执行全部工具（run_command 逐个走确认通道），再统一回灌；事件顺序与消息顺序一致
        let mut outcomes = Vec::new();
        for call in &calls {
            let Some(outcome) = execute_tool(call, cwd, tx, decision_rx) else {
                return Ok(());
            };
            if tx.send(AiEvent::Tool(outcome.display)).is_err() {
                return Ok(());
            }
            outcomes.push((call.clone(), outcome.content));
        }
        push_tool_round(&mut messages, &end, &outcomes);
    }
}

/// 组装一轮请求：必须携带完整对话（系统提示、用户提问与之前所有工具轮回灌）。
/// 每轮克隆 `messages` 而不是 take 走，否则下一轮只剩下刚回灌的 assistant + tool，
/// 模型会丢掉用户原始请求和更早的工具结果而跑偏；轮数上限后不再带工具逼模型文字收尾。
fn build_round_request(
    messages: &[ChatMessage],
    round: usize,
    tools: &[genai::chat::Tool],
    mode: AiMode,
) -> ChatRequest {
    let mut request = ChatRequest::new(messages.to_vec());
    if round < MAX_TOOL_ROUNDS && mode == AiMode::Agent {
        request = request.with_tools(tools.to_vec());
    }
    request
}

/// 执行一次工具调用；返回 None 表示 UI 已放弃（确认通道关闭），调用方立即收尾。
fn execute_tool(
    call: &genai::chat::ToolCall,
    cwd: &str,
    tx: &Sender<AiEvent>,
    decision_rx: &Receiver<AiDecision>,
) -> Option<crate::infra::ai_tools::ToolOutcome> {
    use crate::infra::ai_tools as tools;
    if tools::needs_confirm(&call.fn_name) {
        let command = tools::arg_str(&call.fn_arguments, "command").unwrap_or_default();
        // 只读白名单（ls / cat / git status 等查看类）直接执行不弹窗；其余走确认通道放行
        if tools::is_readonly_shell_command(&command) {
            return Some(tools::run_command_outcome(&command, cwd));
        }
        if tx.send(AiEvent::Confirm(command.clone())).is_err() {
            return None;
        }
        return match decision_rx.recv() {
            Ok(AiDecision::Allow) => Some(tools::run_command_outcome(&command, cwd)),
            Ok(AiDecision::Deny) => Some(tools::denied_outcome(&command)),
            // 停止 / 关面板 / 清空：确认通道已断，结束本轮
            Err(_) => None,
        };
    }
    Some(
        tools::execute(&call.fn_name, &call.fn_arguments, cwd)
            .unwrap_or_else(|| tools::unknown_outcome(&call.fn_name)),
    )
}

/// 工具轮回灌：assistant 消息（genai 的 captured_content 已合并说明文字与工具调用 parts）
/// 与按调用顺序排列的工具结果依次入列。
/// 这条序列是各适配器线格式的输入前提：OpenAI 系要求 tool 消息紧跟携带对应
/// tool_calls 的 assistant 消息，缺了会被整单拒掉（表现为工具调用后对话中断）。
fn push_tool_round(
    messages: &mut Vec<ChatMessage>,
    end: &genai::chat::StreamEnd,
    outcomes: &[(genai::chat::ToolCall, String)],
) {
    if let Some(content) = &end.captured_content {
        messages.push(ChatMessage::assistant(content.clone()));
    }
    for (call, content) in outcomes {
        messages.push(genai::chat::ToolResponse::from_tool_call(call, content.clone()).into());
    }
}

/// 流式拉一轮；返回 End 捕获内容，UI 丢弃接收端时返回 None。
async fn stream_round(
    client: &Client,
    model: genai::ModelIden,
    request: ChatRequest,
    options: genai::chat::ChatOptions,
    tx: &Sender<AiEvent>,
) -> Result<Option<genai::chat::StreamEnd>, String> {
    let response = client
        .exec_chat_stream(model, request, Some(&options))
        .await
        .map_err(|err| err.to_string())?;
    let mut stream = response.stream;
    while let Some(event) = stream.next().await {
        match event {
            Ok(ChatStreamEvent::Chunk(chunk)) => {
                if chunk.content.is_empty() {
                    continue;
                }
                // UI 丢弃接收端（停止 / 清空 / 关面板）后立即收尾，不继续拉流
                if tx.send(AiEvent::Chunk(chunk.content)).is_err() {
                    return Ok(None);
                }
            }
            Ok(ChatStreamEvent::End(end)) => return Ok(Some(end)),
            Ok(_) => {}
            Err(err) => return Err(err.to_string()),
        }
    }
    // 服务端没给 End 就断流：等同正常结束
    Ok(Some(genai::chat::StreamEnd::default()))
}

/// 连通性探测：走同一流式链路，聚合回复文本后一次性返回。
async fn probe_once(
    client: &Client,
    model: genai::ModelIden,
    messages: Vec<ChatMessage>,
) -> Result<String, String> {
    let request = ChatRequest::new(messages);
    let response = client
        .exec_chat_stream(model, request, None)
        .await
        .map_err(|err| err.to_string())?;
    let mut stream = response.stream;
    let mut text = String::new();
    while let Some(event) = stream.next().await {
        match event {
            Ok(ChatStreamEvent::Chunk(chunk)) => text.push_str(&chunk.content),
            Ok(ChatStreamEvent::End(_)) => break,
            Ok(_) => {}
            Err(err) => return Err(err.to_string()),
        }
    }
    Ok(text)
}
fn sanitize(message: String, key: Option<&str>) -> String {
    match key {
        Some(key) if key.len() >= 8 && message.contains(key) => message.replace(key, "***"),
        _ => message,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ai_mode_parses_and_serializes() {
        assert_eq!(AiMode::from_str("chat"), AiMode::Chat);
        assert_eq!(AiMode::from_str("agent"), AiMode::Agent);
        // 未知 / 旧数据缺省按 Agent
        assert_eq!(AiMode::from_str(""), AiMode::Agent);
        assert_eq!(AiMode::from_str("other"), AiMode::Agent);
        assert_eq!(AiMode::Agent.as_str(), "agent");
        assert_eq!(AiMode::Chat.as_str(), "chat");
    }

    #[test]
    fn provider_maps_to_adapter() {
        assert!(matches!(adapter_kind("openai"), AdapterKind::OpenAI));
        assert!(matches!(adapter_kind("OpenAI"), AdapterKind::OpenAI));
        assert!(matches!(adapter_kind("anthropic"), AdapterKind::Anthropic));
        assert!(matches!(adapter_kind("gemini"), AdapterKind::Gemini));
        assert!(matches!(adapter_kind("deepseek"), AdapterKind::DeepSeek));
        assert!(matches!(adapter_kind("kimi"), AdapterKind::Kimi));
        assert!(matches!(adapter_kind("moonshot"), AdapterKind::Moonshot));
        assert!(matches!(adapter_kind("ollama"), AdapterKind::Ollama));
        // 未知标识按 OpenAI 兼容协议走
        assert!(matches!(adapter_kind("my-gateway"), AdapterKind::OpenAI));
        assert!(matches!(adapter_kind(""), AdapterKind::OpenAI));
    }

    #[test]
    fn base_url_normalization_adds_trailing_slash() {
        // 无尾斜杠：Url::join 会把 /v1 当作最后一段替换掉，必须补
        assert_eq!(
            normalize_base_url("https://tokenhub.tencentmaas.com/v1"),
            "https://tokenhub.tencentmaas.com/v1/"
        );
        // 已有尾斜杠原样保留
        assert_eq!(
            normalize_base_url("https://api.example.com/v1/"),
            "https://api.example.com/v1/"
        );
        // 首尾空白去除
        assert_eq!(normalize_base_url("  https://a.b/v1  "), "https://a.b/v1/");
    }

    #[test]
    fn model_and_base_fields_swap_when_reversed() {
        // URL 填进模型栏、模型填进地址栏：自动交换
        let (model, base) =
            normalize_model_and_base("https://tokenhub.tencentmaas.com/v1/", "deepseek-v4-flash");
        assert_eq!(model, "deepseek-v4-flash");
        assert_eq!(base, "https://tokenhub.tencentmaas.com/v1/");
        // 正常填写（或只填模型）不交换
        let (model, base) = normalize_model_and_base("gpt-4o-mini", "");
        assert_eq!(model, "gpt-4o-mini");
        assert_eq!(base, "");
        // 两者都像 URL：保持原样，由地址校验兜底
        let (model, base) = normalize_model_and_base("https://a.b/v1/", "https://c.d/v1/");
        assert_eq!(model, "https://a.b/v1/");
        assert_eq!(base, "https://c.d/v1/");
    }

    #[test]
    fn usable_base_url_requires_absolute_scheme() {
        assert!(is_usable_base_url(""));
        assert!(is_usable_base_url("https://tokenhub.tencentmaas.com/v1/"));
        assert!(is_usable_base_url("http://localhost:11434/v1/"));
        assert!(!is_usable_base_url("deepseek-v4-flash"));
        assert!(!is_usable_base_url("tokenhub.tencentmaas.com/v1"));
    }

    #[test]
    fn config_defaults_and_ready() {
        let config = ConfigFile::default();
        let cfg = AiConfig::from_config(&config);
        assert_eq!(cfg.provider, "openai");
        assert!(cfg.base_url.is_none());
        // 没模型名不就绪
        assert!(!cfg.ready(true));
        assert_eq!(cfg.profile_id, DEFAULT_AI_PROFILE_ID);
        let cfg = AiConfig {
            profile_id: "p2".into(),
            provider: "openai".into(),
            base_url: None,
            model: "gpt-4o-mini".into(),
        };
        assert!(!cfg.ready(false));
        assert!(cfg.ready(true));
        // ollama 不需要 key
        let cfg = AiConfig {
            profile_id: "p3".into(),
            provider: "ollama".into(),
            base_url: None,
            model: "qwen3".into(),
        };
        assert!(cfg.ready(false));
    }

    #[test]
    fn profile_keys_use_isolated_ids() {
        assert_eq!(key_id(""), "api-key");
        assert_eq!(key_id(DEFAULT_AI_PROFILE_ID), "api-key");
        assert_eq!(key_id("p2"), "api-key-p2");
    }

    #[test]
    fn messages_place_system_first_and_keep_order() {
        let history = vec![
            AiMessage {
                role: AiRole::User,
                content: "你好".into(),
                at: None,
                expanded: false,
            },
            AiMessage {
                role: AiRole::Assistant,
                content: "你好！有什么可以帮你？".into(),
                at: None,
                expanded: false,
            },
            AiMessage {
                role: AiRole::User,
                content: "  ".into(), // 空内容应被跳过
                at: None,
                expanded: false,
            },
        ];
        let messages = build_messages(&history, "看看 config.yaml", AiMode::Agent);
        assert_eq!(messages.len(), 4); // system + 2 条有效历史 + 提问
        assert!(matches!(messages[0], ChatMessage { .. }));
        assert_eq!(messages[0].role, genai::chat::ChatRole::System);
        assert_eq!(messages[1].role, genai::chat::ChatRole::User);
        assert_eq!(messages[2].role, genai::chat::ChatRole::Assistant);
        assert_eq!(messages[3].role, genai::chat::ChatRole::User);
    }

    #[test]
    fn messages_fold_tool_records_into_assistant_context() {
        // 历史工具记录不丢弃：改写成带标签的 assistant 上下文，让后续提问能引用真实结果；
        // 不能直接发成 role: tool（缺少对应的 tool_call_id 会被接口拒绝）
        let history = vec![
            AiMessage {
                role: AiRole::User,
                content: "帮我把界面换成中文".into(),
                at: None,
                expanded: false,
            },
            AiMessage {
                role: AiRole::Assistant,
                content: "我先执行切换命令。".into(),
                at: None,
                expanded: false,
            },
            AiMessage {
                role: AiRole::Tool,
                content: "$ csman-cli setting set language zh-CN\n已把设置 language 改为 zh-CN"
                    .into(),
                at: None,
                expanded: false,
            },
            AiMessage {
                role: AiRole::Tool,
                content: "list_dir .\nsrc/\nCargo.toml".into(),
                at: None,
                expanded: false,
            },
            AiMessage {
                role: AiRole::Assistant,
                content: "已切到 zh-CN，重启 csman 后生效。".into(),
                at: None,
                expanded: false,
            },
        ];
        let messages = build_messages(&history, "你刚才执行了什么？", AiMode::Agent);
        // system + user + 合并后的 assistant + 新提问：同角色合并，保证交替
        assert_eq!(messages.len(), 4);
        assert_eq!(messages[1].role, ChatRole::User);
        assert_eq!(messages[2].role, ChatRole::Assistant);
        assert_eq!(messages[3].role, ChatRole::User);
        let folded = messages[2].content.first_text().expect("assistant 上下文文本");
        assert!(folded.contains(t("ai.history.tool_record_label")));
        assert!(folded.contains("我先执行切换命令。"));
        assert!(folded.contains("csman-cli setting set language zh-CN"));
        assert!(folded.contains("已把设置 language 改为 zh-CN"));
        assert!(folded.contains("list_dir ."));
        assert!(folded.contains("已切到 zh-CN，重启 csman 后生效。"));
        assert!(
            messages
                .windows(2)
                .all(|pair| pair[0].role != pair[1].role),
            "历史中不应出现连续同角色消息"
        );
        assert!(
            messages
                .iter()
                .all(|message| message.role != ChatRole::Tool),
            "旧历史没有 call_id，不应直接发 role: tool"
        );
    }

    #[test]
    fn tool_rounds_keep_system_user_and_earlier_results() {
        // 回归：工具循环不能每轮把 messages take 空，否则后续请求丢失系统提示、用户提问
        // 和更早的工具结果，模型会只看到最近一轮输出而跑偏。
        let tools = crate::infra::ai_tools::tool_defs();
        let mut messages = vec![
            ChatMessage::system("系统提示"),
            ChatMessage::user("帮我把界面换成中文"),
        ];
        let call1 = genai::chat::ToolCall {
            call_id: "call-set-lang".into(),
            fn_name: crate::infra::ai_tools::RUN_COMMAND.into(),
            fn_arguments: serde_json::json!({ "command": "csman-cli setting set language zh-CN" }),
            thought_signatures: None,
        };
        let end1 = genai::chat::StreamEnd {
            captured_content: Some(genai::chat::MessageContent::from_tool_calls(vec![
                call1.clone(),
            ])),
            ..Default::default()
        };
        push_tool_round(
            &mut messages,
            &end1,
            &[(call1, "已把设置 language 改为 zh-CN".into())],
        );
        let request2 = build_round_request(&messages, 1, &tools, AiMode::Agent);
        let payload2 = serde_json::to_string(&request2).expect("request2 serializes");
        for expected in [
            "系统提示",
            "帮我把界面换成中文",
            "call-set-lang",
            "已把设置 language 改为 zh-CN",
        ] {
            assert!(payload2.contains(expected), "第二轮请求缺少：{expected}");
        }

        let call2 = genai::chat::ToolCall {
            call_id: "call-list".into(),
            fn_name: crate::infra::ai_tools::LIST_DIR.into(),
            fn_arguments: serde_json::json!({ "path": "." }),
            thought_signatures: None,
        };
        let end2 = genai::chat::StreamEnd {
            captured_content: Some(genai::chat::MessageContent::from_tool_calls(vec![
                call2.clone(),
            ])),
            ..Default::default()
        };
        push_tool_round(&mut messages, &end2, &[(call2, "list_dir .\nREADME.md".into())]);
        assert_eq!(messages.len(), 6); // system + user + 两轮 assistant/tool
        let request3 = build_round_request(&messages, 2, &tools, AiMode::Agent);
        let payload3 = serde_json::to_string(&request3).expect("request3 serializes");
        for expected in [
            "系统提示",
            "帮我把界面换成中文",
            "call-set-lang",
            "已把设置 language 改为 zh-CN",
            "call-list",
            "README.md",
        ] {
            assert!(payload3.contains(expected), "第三轮请求缺少：{expected}");
        }
    }

    #[test]
    fn build_messages_appends_question_exactly_once() {
        // 约定：history 只含本次提问之前的消息，question 由 build_messages 统一追加一次。
        // 发送方若把提问也塞进 history，问题会在请求里重复出现（浪费上下文，工具流易跑偏）
        let question = "pkm项目帮我介绍一下";
        let messages = build_messages(&[], question, AiMode::Agent);
        assert_eq!(messages.len(), 2); // system + 提问
        let user_texts: Vec<String> = messages
            .iter()
            .filter(|message| message.role == genai::chat::ChatRole::User)
            .filter_map(|message| message.content.first_text().map(str::to_string))
            .collect();
        assert_eq!(user_texts, vec![question.to_string()]);
    }

    #[test]
    fn tool_round_refeed_keeps_calls_with_responses() {
        // 模拟「问 pkm 项目 → 模型带说明文字连发两个工具调用 → 执行 → 回灌」的完整一轮。
        // OpenAI 系接口要求 tool 消息紧跟携带对应 tool_calls 的 assistant 消息，
        // 回灌序列一旦丢掉调用，下一轮请求会被整单拒绝（表现为工具调用后对话中断）。
        let calls = vec![
            genai::chat::ToolCall {
                call_id: "call-list".into(),
                fn_name: crate::infra::ai_tools::LIST_DIR.into(),
                fn_arguments: serde_json::json!({ "path": "" }),
                thought_signatures: None,
            },
            genai::chat::ToolCall {
                call_id: "call-read".into(),
                fn_name: crate::infra::ai_tools::READ_FILE.into(),
                fn_arguments: serde_json::json!({ "path": "README.md" }),
                thought_signatures: None,
            },
        ];
        // genai StreamEnd 的 captured_content：说明文字在前、工具调用在后（与真实流一致）
        let end = genai::chat::StreamEnd {
            captured_content: Some(genai::chat::MessageContent::from_parts(
                std::iter::once(genai::chat::ContentPart::Text("我先看看项目结构".into()))
                    .chain(
                        calls
                            .iter()
                            .cloned()
                            .map(genai::chat::ContentPart::ToolCall),
                    )
                    .collect::<Vec<_>>(),
            )),
            ..Default::default()
        };
        let outcomes: Vec<_> = calls
            .into_iter()
            .map(|call| (call, "list_dir \nREADME.md\nnotes/".to_string()))
            .collect();
        let mut messages = vec![
            ChatMessage::system(system_prompt(AiMode::Agent)),
            ChatMessage::user("pkm项目帮我介绍一下"),
        ];
        push_tool_round(&mut messages, &end, &outcomes);

        // assistant（说明文字 + 调用）在前，两条 tool 消息按调用顺序在后，call_id 一一对应
        assert_eq!(messages.len(), 5); // system + user + assistant + 2 条工具结果
        assert_eq!(messages[2].role, genai::chat::ChatRole::Assistant);
        assert_eq!(messages[2].content.first_text(), Some("我先看看项目结构"));
        let refed_ids: Vec<&str> = messages[2]
            .content
            .tool_calls()
            .into_iter()
            .map(|call| call.call_id.as_str())
            .collect();
        assert_eq!(refed_ids, vec!["call-list", "call-read"]);
        for (index, call_id) in ["call-list", "call-read"].iter().enumerate() {
            let tool = &messages[3 + index];
            assert_eq!(tool.role, genai::chat::ChatRole::Tool);
            let responses = tool.content.tool_responses();
            assert_eq!(responses.len(), 1);
            assert_eq!(responses[0].call_id, *call_id);
        }
        // 整段请求可 JSON 序列化且调用与结果都在（发送路径的真实载荷形态）
        let round = ChatRequest::new(messages);
        let text = serde_json::to_string(&round).expect("round serializes");
        assert!(text.contains("call-list"));
        assert!(text.contains("call-read"));
        assert!(text.contains("我先看看项目结构"));
    }

    #[test]
    fn tool_round_refeed_without_text_still_carries_calls() {
        // 模型不带说明文字直接调用工具：captured_content 只有 ToolCall parts，
        // 回灌后 assistant 仍必须携带调用（OpenAI 系同一条约束）
        let call = genai::chat::ToolCall {
            call_id: "call-only".into(),
            fn_name: crate::infra::ai_tools::RUN_COMMAND.into(),
            fn_arguments: serde_json::json!({ "command": "csman-cli --version" }),
            thought_signatures: None,
        };
        let end = genai::chat::StreamEnd {
            captured_content: Some(genai::chat::MessageContent::from_tool_calls(vec![
                call.clone(),
            ])),
            ..Default::default()
        };
        let mut messages = vec![ChatMessage::user("csman-cli 存在吗")];
        push_tool_round(&mut messages, &end, &[(call, "command not found".into())]);

        assert_eq!(messages.len(), 3); // user + assistant（调用）+ 工具结果
        assert_eq!(messages[1].role, genai::chat::ChatRole::Assistant);
        assert_eq!(messages[1].content.tool_calls().len(), 1);
        assert_eq!(messages[2].role, genai::chat::ChatRole::Tool);
        assert_eq!(messages[2].content.tool_responses()[0].call_id, "call-only");
    }

    #[test]
    fn message_time_formats_hms() {
        use chrono::TimeZone;
        let dt = chrono::Utc.timestamp_millis_opt(0).single().unwrap();
        assert_eq!(format_time_hms(dt), "00:00:00");
        let dt = chrono::Utc
            .timestamp_millis_opt(3_600_000 + 120_000 + 45_000)
            .single()
            .unwrap();
        assert_eq!(format_time_hms(dt), "01:02:45");
    }

    #[test]
    fn sanitize_masks_key_in_errors() {
        let key = "sk-abcdef123456";
        assert_eq!(sanitize(format!("bad key {key}"), Some(key)), "bad key ***");
        // 短 key 不做替换（避免误伤正常文本）
        assert_eq!(
            sanitize("bad key 123".to_string(), Some("123")),
            "bad key 123"
        );
        assert_eq!(sanitize("no key".to_string(), None), "no key");
    }
}
