//! AI 侧边栏交互：面板开关、发送、流式事件轮询、停止与多会话管理。

use std::sync::mpsc::Receiver;
use std::time::Duration;

use gpui::{AppContext, Context, px};

use crate::infra::ai::{self, AiConfig, AiEvent, AiMessage, AiMode, AiRole, ProbeEvent};
use crate::infra::i18n::{t, tf};
use crate::model::{AiMessageRecord, AiProfile, AiSessionRecord};
use crate::ui::input::{InputSubmit, TextInput};

use super::{AiChat, AiSettingsInputs, ConfirmKind, CsmanApp, Overlay};

impl CsmanApp {
    /// 当前 AI 会话记录。
    pub fn active_session(&self) -> Option<&AiSessionRecord> {
        self.ai_sessions
            .sessions
            .iter()
            .find(|session| session.id == self.ai_active)
    }

    /// 当前 AI 会话记录（可变）。
    fn active_session_mut(&mut self) -> Option<&mut AiSessionRecord> {
        self.ai_sessions
            .sessions
            .iter_mut()
            .find(|session| session.id == self.ai_active)
    }

    /// 当前会话的模式（无会话按 Agent）。
    pub fn ai_mode(&self) -> AiMode {
        self.active_session()
            .map(|session| AiMode::from_str(&session.mode))
            .unwrap_or(AiMode::Agent)
    }

    /// 会话文件落盘（失败给 toast）。
    fn save_sessions(&mut self, cx: &mut Context<Self>) {
        if let Err(message) = crate::model::save_ai_sessions(&self.ai_sessions) {
            self.show_toast(false, message, cx);
        }
    }

    /// 确保至少有一个会话且 ai_active 指向有效会话；缺会话时新建并落盘。
    fn ensure_ai_session(&mut self, cx: &mut Context<Self>) {
        if self.ai_active != 0 && self.active_session().is_some() {
            return;
        }
        let id = self.ai_sessions.next_id.max(1);
        self.ai_sessions.next_id = id + 1;
        let record = crate::model::new_session_record(id, AiMode::Agent.as_str(), ai::now_ms());
        self.ai_sessions.sessions.push(record);
        self.ai_active = id;
        self.save_sessions(cx);
    }

    /// 切换 / 新建会话后刷新聊天视图：载入目标会话消息，清掉流式 / 错误 / 原文视图状态。
    fn reset_ai_chat_view(&mut self) {
        let messages = self
            .active_session()
            .map(|session| {
                session
                    .messages
                    .iter()
                    .map(AiMessageRecord::to_message)
                    .collect()
            })
            .unwrap_or_default();
        if let Some(chat) = self.ai_chat.as_mut() {
            chat.messages = messages;
            chat.pending.clear();
            chat.error = None;
            chat.raw_view.clear();
        }
    }

    /// 按当前模式刷新 AI 输入框占位提示（切模式 / 切语言共用）。
    pub fn refresh_ai_input_placeholder(&mut self, cx: &mut Context<Self>) {
        let key = match self.ai_mode() {
            AiMode::Agent => "ai.panel.input_placeholder",
            AiMode::Chat => "ai.panel.input_placeholder_chat",
        };
        if let Some(input) = self.ai_chat.as_ref().and_then(|chat| chat.input.clone()) {
            input.update(cx, |input, cx| input.set_placeholder(t(key), cx));
        }
    }

    /// 新建对话（Trae 式多会话）：沿用当前模式切到全新空会话。
    /// 当前已是没发过消息的空会话时不再动作；列表里已遗留空会话则复用最新的一个，
    /// 都没有才真正新建——保证任意时刻至多存在一个空对话，连点不会堆出空白记录。
    pub fn new_ai_session(&mut self, cx: &mut Context<Self>) {
        if self.ai_chat.as_ref().map(|chat| chat.busy).unwrap_or(false) {
            self.show_info_toast(t("ai.panel.busy_hint"), cx);
            return;
        }
        self.ensure_ai_session(cx);
        if self
            .active_session()
            .map(|session| session.messages.is_empty())
            .unwrap_or(false)
        {
            return;
        }
        let mode = self.ai_mode();
        // 复用列表里最新的空会话（模式改成当前模式，置顶显示），不额外新建
        if let Some(id) = self
            .ai_sessions
            .sessions
            .iter()
            .filter(|session| session.messages.is_empty())
            .max_by_key(|session| session.updated_at)
            .map(|session| session.id)
        {
            if let Some(session) = self
                .ai_sessions
                .sessions
                .iter_mut()
                .find(|session| session.id == id)
            {
                session.mode = mode.as_str().to_string();
                session.updated_at = ai::now_ms();
            }
            self.ai_active = id;
        } else {
            let id = self.ai_sessions.next_id.max(1);
            self.ai_sessions.next_id = id + 1;
            let record = crate::model::new_session_record(id, mode.as_str(), ai::now_ms());
            self.ai_sessions.sessions.push(record);
            self.ai_active = id;
        }
        self.reset_ai_chat_view();
        self.save_sessions(cx);
        cx.notify();
    }

    /// 切换到指定会话（会话列表菜单行点击）。
    pub fn switch_ai_session(&mut self, id: i64, cx: &mut Context<Self>) {
        if id == self.ai_active {
            return;
        }
        if !self
            .ai_sessions
            .sessions
            .iter()
            .any(|session| session.id == id)
        {
            return;
        }
        if self.ai_chat.as_ref().map(|chat| chat.busy).unwrap_or(false) {
            self.show_info_toast(t("ai.panel.busy_hint"), cx);
            return;
        }
        self.ai_active = id;
        self.reset_ai_chat_view();
        cx.notify();
    }

    /// 删除会话（确认弹窗后调用）：删的是活动会话时自动切到最近会话，全删光则新建。
    pub fn delete_ai_session(&mut self, id: i64, cx: &mut Context<Self>) {
        if self.ai_chat.as_ref().map(|chat| chat.busy).unwrap_or(false) {
            self.show_info_toast(t("ai.panel.busy_hint"), cx);
            return;
        }
        let Some(index) = self
            .ai_sessions
            .sessions
            .iter()
            .position(|session| session.id == id)
        else {
            return;
        };
        let was_active = self.ai_active == id;
        self.ai_sessions.sessions.remove(index);
        if was_active {
            self.ai_active = self
                .ai_sessions
                .sessions
                .iter()
                .max_by_key(|session| session.updated_at)
                .map(|session| session.id)
                .unwrap_or(0);
            if self.ai_active == 0 {
                self.ensure_ai_session(cx);
            } else {
                self.reset_ai_chat_view();
            }
        }
        self.save_sessions(cx);
        cx.notify();
    }

    /// 切换当前会话的 Agent / Chat 模式并落盘（在途请求不受影响，下一次发送生效）。
    pub fn set_ai_mode(&mut self, mode: AiMode, cx: &mut Context<Self>) {
        if self.ai_mode() == mode {
            return;
        }
        if let Some(session) = self.active_session_mut() {
            session.mode = mode.as_str().to_string();
        }
        self.save_sessions(cx);
        self.refresh_ai_input_placeholder(cx);
        cx.notify();
    }
    /// 配置的展示名：自定义名称 → 模型名 → 「未命名配置」。
    pub fn ai_profile_name(profile: &AiProfile) -> String {
        let name = profile.name.trim();
        if !name.is_empty() {
            return name.to_string();
        }
        if let Some(model) = profile
            .model
            .as_deref()
            .map(str::trim)
            .filter(|model| !model.is_empty())
        {
            return model.to_string();
        }
        t("settings.ai.profile_unnamed").to_string()
    }

    /// 切换当前生效的 AI 配置（在途请求不受影响，下一次发送生效）。
    pub fn switch_ai_profile(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(profile) = self.config.effective_ai_profiles().get(index).cloned() else {
            return;
        };
        if self.config.active_ai_profile().id == profile.id {
            return;
        }
        self.config.ensure_ai_profiles();
        self.config.ai_active_profile = Some(profile.id);
        self.config.sync_legacy_ai_fields();
        self.persist_config();
        self.ai_settings_inputs = None;
        self.ai_probe.running = false;
        self.ai_probe.result = None;
        cx.notify();
    }

    /// 设置页：新建一套 AI 配置并立即切为当前配置。
    pub fn create_ai_profile(&mut self, cx: &mut Context<Self>) {
        self.config.ensure_ai_profiles();
        let mut number = self.config.ai_profiles.len() + 1;
        let id = loop {
            let candidate = format!("p{number}");
            if !self.config.ai_profiles.iter().any(|profile| profile.id == candidate) {
                break candidate;
            }
            number += 1;
        };
        let name_index = (self.config.ai_profiles.len() + 1).to_string();
        let name = tf("settings.ai.new_profile_name", &[("index", &name_index)]);
        self.config.ai_profiles.push(AiProfile {
            id: id.clone(),
            name,
            provider: Some("openai".into()),
            base_url: None,
            model: None,
        });
        self.config.ai_active_profile = Some(id);
        self.config.sync_legacy_ai_fields();
        self.persist_config();
        self.ai_settings_inputs = None;
        self.ai_probe.running = false;
        self.ai_probe.result = None;
        self.show_toast(true, t("settings.ai.profile_created"), cx);
        cx.notify();
    }

    /// 设置页：更新当前配置的服务商。
    pub fn set_ai_provider(&mut self, provider: &str, cx: &mut Context<Self>) {
        self.config.ensure_ai_profiles();
        let index = self.config.active_ai_profile_index();
        self.config.ai_profiles[index].provider = Some(provider.to_string());
        self.config.sync_legacy_ai_fields();
        self.ai_probe.running = false;
        self.ai_probe.result = None;
        self.persist_config();
        self.show_toast(true, t("settings.ai.saved"), cx);
        cx.notify();
    }

    /// 设置页：删除指定 AI 配置及其凭据库 API key（至少保留一套）。
    pub fn delete_ai_profile(&mut self, index: usize, cx: &mut Context<Self>) {
        self.config.ensure_ai_profiles();
        if self.config.ai_profiles.len() <= 1 || index >= self.config.ai_profiles.len() {
            return;
        }
        let removed = self.config.ai_profiles.remove(index);
        ai::delete_key(&removed.id);
        if self.config.ai_active_profile.as_deref() == Some(removed.id.as_str()) {
            self.config.ai_active_profile =
                self.config.ai_profiles.first().map(|profile| profile.id.clone());
        }
        self.config.sync_legacy_ai_fields();
        self.persist_config();
        self.ai_settings_inputs = None;
        self.ai_probe.running = false;
        self.ai_probe.result = None;
        self.show_toast(true, t("settings.ai.profile_deleted"), cx);
        cx.notify();
    }

    /// 懒创建设置页 AI 卡片的输入框（按当前配置填充；key 不回填明文，只记存在快照）。
    pub fn ensure_ai_settings_inputs(&mut self, cx: &mut Context<Self>) {
        if self.ai_settings_inputs.is_some() {
            return;
        }
        let profile = self.config.active_ai_profile();
        let name = profile.name.clone();
        let model = profile.model.clone().unwrap_or_default();
        let base_url = profile.base_url.clone().unwrap_or_default();
        let has_key = ai::has_key(&profile.id);
        let name_input = cx.new(|cx| TextInput::new(t("settings.ai.name_placeholder"), name, cx));
        let model_input =
            cx.new(|cx| TextInput::new(t("ai.settings.model_placeholder"), model, cx));
        let base_url_input =
            cx.new(|cx| TextInput::new(t("ai.settings.base_url_placeholder"), base_url, cx));
        let key_input = cx.new(|cx| TextInput::new(t("ai.settings.key_placeholder"), "", cx));
        self.ai_settings_inputs = Some(AiSettingsInputs {
            name: name_input,
            model: model_input,
            base_url: base_url_input,
            key: key_input,
            has_key,
        });
    }

    /// 设置页 AI 卡片：保存配置名、模型名与自定义地址（留空字段 = 清除）。
    pub fn save_ai_model_settings(&mut self, cx: &mut Context<Self>) {
        let Some(inputs) = self.ai_settings_inputs.as_ref() else {
            return;
        };
        let name = inputs.name.read(cx).content().trim().to_string();
        let model = inputs.model.read(cx).content().trim().to_string();
        let base_url = inputs.base_url.read(cx).content().trim().to_string();
        // 两栏填反自动纠正（URL 填进模型栏 / 模型填进地址栏）；非法地址拒绝保存
        let (model, base_url) = ai::normalize_model_and_base(&model, &base_url);
        if !ai::is_usable_base_url(&base_url) {
            self.show_toast(false, t("settings.ai.bad_base_url"), cx);
            return;
        }
        self.config.ensure_ai_profiles();
        let index = self.config.active_ai_profile_index();
        let profile = &mut self.config.ai_profiles[index];
        profile.name = name;
        profile.model = (!model.is_empty()).then_some(model);
        profile.base_url = (!base_url.is_empty()).then_some(base_url);
        self.config.sync_legacy_ai_fields();
        self.persist_config();
        self.show_toast(true, t("settings.ai.saved"), cx);
    }

    /// 设置页 AI 卡片：保存当前配置的 API key（只写系统凭据库，保存后清空输入框）。
    pub fn save_ai_key(&mut self, cx: &mut Context<Self>) {
        let Some(value) = self.ai_settings_inputs.as_ref().and_then(|inputs| {
            let text = inputs.key.read(cx).content().trim().to_string();
            (!text.is_empty()).then_some(text)
        }) else {
            self.show_toast(false, t("settings.ai.key_empty"), cx);
            return;
        };
        let profile_id = AiConfig::from_config(&self.config).profile_id;
        if let Err(message) = ai::set_key(&profile_id, &value) {
            self.show_toast(false, message, cx);
            return;
        }
        if let Some(inputs) = self.ai_settings_inputs.as_mut() {
            inputs.has_key = true;
            let input = inputs.key.clone();
            input.update(cx, |input, cx| input.set_content("", cx));
        }
        self.show_toast(true, t("settings.ai.key_saved"), cx);
    }

    /// 设置页 AI 卡片：从系统凭据库删除当前配置的 API key。
    pub fn clear_ai_key(&mut self, cx: &mut Context<Self>) {
        let profile_id = AiConfig::from_config(&self.config).profile_id;
        ai::delete_key(&profile_id);
        self.ai_probe.running = false;
        self.ai_probe.result = None;
        if let Some(inputs) = self.ai_settings_inputs.as_mut() {
            inputs.has_key = false;
        }
        self.show_toast(true, t("settings.ai.key_removed"), cx);
    }

    /// 设置页「测试连接」：先落盘模型 / 地址，再用当前配置发一次极小请求。
    pub fn test_ai_connection(&mut self, cx: &mut Context<Self>) {
        if self.ai_probe.running {
            return;
        }
        // 输入框里的模型 / 地址先保存，保证测试的是界面上的最新值
        self.save_ai_model_settings(cx);
        let cfg = AiConfig::from_config(&self.config);
        if !cfg.ready(ai::has_key(&cfg.profile_id)) {
            self.ai_probe.running = false;
            self.ai_probe.result = Some((false, t("ai.panel.not_ready").to_string()));
            cx.notify();
            return;
        }
        self.ai_probe.running = true;
        self.ai_probe.result = None;
        let receiver = ai::spawn_probe(&cfg);
        self.poll_ai_probe(receiver, cx);
    }

    /// 探测结果轮询：一次成败即终态，循环退出。
    fn poll_ai_probe(&mut self, receiver: Receiver<ProbeEvent>, cx: &mut Context<Self>) {
        cx.spawn(async move |weak, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(120))
                    .await;
                let mut terminal = None;
                if let Ok(event) = receiver.try_recv() {
                    terminal = Some(event);
                }
                let alive = weak.update(cx, |app, cx| {
                    if !app.ai_probe.running {
                        return false; // 设置页已关：丢弃事件并退出
                    }
                    match terminal {
                        Some(ProbeEvent::Ok(reply)) => {
                            app.ai_probe.running = false;
                            let text = format!(
                                "{} · {}",
                                t("settings.ai.probe_ok"),
                                clip_probe_reply(&reply)
                            );
                            app.ai_probe.result = Some((true, text.clone()));
                            // 结果同步走右上角 toast（页内保留终态行便于持续查看 / 复制）
                            app.show_toast(true, text, cx);
                        }
                        Some(ProbeEvent::Err(message)) => {
                            app.ai_probe.running = false;
                            app.ai_probe.result = Some((false, message.clone()));
                            app.show_toast(false, message, cx);
                        }
                        None => {}
                    }
                    cx.notify();
                    app.ai_probe.running
                });
                if !alive.unwrap_or(false) {
                    return;
                }
            }
        })
        .detach();
    }

    /// 开关右侧 AI 面板；关闭时如有在途请求一并停止。
    pub fn toggle_ai_panel(&mut self) {
        self.ai_open = !self.ai_open;
        if !self.ai_open {
            self.stop_ai();
        }
    }

    /// 懒创建 AI 面板（首次打开时）：先确保有活动会话，并载入其历史消息。
    pub fn ensure_ai_panel(&mut self, cx: &mut Context<Self>) {
        self.ensure_ai_session(cx);
        if self.ai_chat.is_some() {
            return;
        }
        let placeholder = match self.ai_mode() {
            AiMode::Agent => t("ai.panel.input_placeholder"),
            AiMode::Chat => t("ai.panel.input_placeholder_chat"),
        };
        let input = cx.new(|cx| {
            let mut input = TextInput::new_multiline(placeholder, "", cx);
            input.set_multiline_height(px(72.));
            input.set_submit_on_enter(true);
            // 无外框：边框底色由面板输入容器统一绘制（Trae 式：模式 + 发送都在容器内）
            input.set_bare(true);
            input
        });
        let subscription = cx.subscribe(&input, |this: &mut CsmanApp, _, _: &InputSubmit, cx| {
            this.send_ai_message(cx);
        });
        let messages = self
            .active_session()
            .map(|session| {
                session
                    .messages
                    .iter()
                    .map(AiMessageRecord::to_message)
                    .collect()
            })
            .unwrap_or_default();
        self.ai_chat = Some(AiChat {
            messages,
            pending: String::new(),
            input: Some(input),
            input_subscription: Some(subscription),
            busy: false,
            error: None,
            raw_view: std::collections::HashSet::new(),
            decision: None,
        });
    }

    /// 发送输入框里的内容（Enter / 发送按钮共用）。
    pub fn send_ai_message(&mut self, cx: &mut Context<Self>) {
        let mode = self.ai_mode();
        let Some(chat) = self.ai_chat.as_mut() else {
            return;
        };
        if chat.busy {
            return;
        }
        let question = chat
            .input
            .as_ref()
            .map(|input| input.read(cx).content().trim().to_string())
            .unwrap_or_default();
        if question.is_empty() {
            return;
        }
        let cfg = AiConfig::from_config(&self.config);
        if !cfg.ready(ai::has_key(&cfg.profile_id)) {
            chat.error = Some(t("ai.panel.not_ready").to_string());
            cx.notify();
            return;
        }
        let input = chat.input.clone().expect("ai input exists");
        input.update(cx, |input, cx| {
            input.set_content("", cx);
            // 终端风格：上 / 下箭头可回溯已发送消息
            input.push_history(&question, cx);
        });
        let now = ai::now_ms();
        // 请求历史只取提问之前的内容：build_messages 会单独追加一次本次提问，
        // 这里若先 push 再克隆，问题会在请求里重复出现
        let history = chat.messages.clone();
        collapse_tool_blocks_in(chat);
        chat.messages.push(AiMessage {
            role: AiRole::User,
            content: question.clone(),
            at: Some(now),
            expanded: false,
        });
        chat.pending.clear();
        chat.error = None;
        chat.busy = true;

        // 工具工作目录：当前选中项目；未选中时回用户主目录
        let cwd = self
            .projects
            .get(self.selected.unwrap_or(usize::MAX))
            .map(|project| project.path.clone())
            .unwrap_or_else(|| crate::model::home_dir().to_string_lossy().to_string());
        let handle = ai::spawn_chat(&cfg, mode, &history, &question, &cwd);
        chat.decision = Some(handle.decisions);
        // 同步进会话记录（首条用户消息自动生成会话标题）并落盘
        record_session_message(self, AiRole::User, question.clone(), now, cx);
        self.poll_ai(handle.events, cx);
    }

    /// 后台流式事件轮询（120ms 节流；面板关闭 / 停止后丢弃事件并退出，
    /// events Receiver 随之释放，后台线程在下次发送时收尾）。
    fn poll_ai(&mut self, receiver: Receiver<AiEvent>, cx: &mut Context<Self>) {
        cx.spawn(async move |weak, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(120))
                    .await;
                let mut events = Vec::new();
                while let Ok(event) = receiver.try_recv() {
                    let terminal = matches!(event, AiEvent::Done | AiEvent::Fail(_));
                    events.push(event);
                    if terminal {
                        break;
                    }
                }
                let alive = weak.update(cx, |app, cx| {
                    let Some(chat) = app.ai_chat.as_mut() else {
                        return false;
                    };
                    if !chat.busy {
                        return false; // 已停止 / 面板已关：丢弃残余事件
                    }
                    for event in events {
                        handle_ai_event(app, event, cx);
                    }
                    cx.notify();
                    true
                });
                if alive.unwrap_or(false) {
                    continue;
                }
                return;
            }
        })
        .detach();
    }

    /// 停止在途请求（停止按钮 / 关闭面板）：丢弃确认通道让阻塞中的 AI 线程收尾。
    pub fn stop_ai(&mut self) {
        if let Some(chat) = self.ai_chat.as_mut() {
            chat.busy = false;
            chat.pending.clear();
            chat.decision = None;
        }
        self.ai_confirm_command = None;
        if matches!(
            self.overlay,
            Some(Overlay::Confirm(ConfirmKind::AiRunCommand))
        ) {
            self.close_overlay();
        }
    }

    /// 确认弹窗放行：AI 线程继续执行命令。
    /// 通道保留不丢弃：一次对话可能多次弹确认，Sender 被 take 掉会让后续确认
    /// 无处可发，AI 线程永远阻塞在 recv 上，busy 卡死连带新建 / 删除会话全被锁。
    pub fn allow_ai_tool(&mut self) {
        if let Some(chat) = self.ai_chat.as_mut()
            && let Some(decision) = chat.decision.as_ref()
        {
            let _ = decision.send(ai::AiDecision::Allow);
        }
        self.ai_confirm_command = None;
    }

    /// 确认弹窗拒绝：AI 线程把「用户拒绝」回传给模型继续对话（通道同样保留）。
    pub fn deny_ai_tool(&mut self) {
        if let Some(chat) = self.ai_chat.as_mut()
            && let Some(decision) = chat.decision.as_ref()
        {
            let _ = decision.send(ai::AiDecision::Deny);
        }
        self.ai_confirm_command = None;
    }

    /// 展开 / 收起一条工具输出块（点击块头部触发）。
    pub fn toggle_ai_tool_block(&mut self, index: usize) {
        let Some(chat) = self.ai_chat.as_mut() else {
            return;
        };
        let Some(message) = chat.messages.get_mut(index) else {
            return;
        };
        if message.role == AiRole::Tool {
            message.expanded = !message.expanded;
        }
    }
}

/// 探测回复展示截断：太长的只留开头（探测只关心“有没有响应”）。
fn clip_probe_reply(text: &str) -> String {
    let text = text.trim();
    let mut clipped: String = text.chars().take(60).collect();
    if clipped.len() < text.len() {
        clipped.push('…');
    }
    clipped
}

/// 把流式接收中的文本转成正式 assistant 消息（工具调用前的说明文字落屏）并落盘。
fn flush_pending(app: &mut CsmanApp, cx: &mut Context<CsmanApp>) {
    let at = ai::now_ms();
    let content = {
        let Some(chat) = app.ai_chat.as_mut() else {
            return;
        };
        let content = std::mem::take(&mut chat.pending);
        if content.trim().is_empty() {
            return;
        }
        chat.messages.push(AiMessage {
            role: AiRole::Assistant,
            content: content.clone(),
            at: Some(at),
            expanded: false,
        });
        content
    };
    record_session_message(app, AiRole::Assistant, content, at, cx);
}

fn handle_ai_event(app: &mut CsmanApp, event: AiEvent, cx: &mut Context<CsmanApp>) {
    match event {
        AiEvent::Chunk(text) => {
            if let Some(chat) = app.ai_chat.as_mut() {
                chat.pending.push_str(&text);
            }
        }
        AiEvent::Confirm(command) => {
            // 工具调用前的说明文字先落屏，再弹确认框；先前工具输出收起
            flush_pending(app, cx);
            collapse_tool_blocks(app);
            app.ai_confirm_command = Some(command);
            app.open_overlay(Overlay::Confirm(ConfirmKind::AiRunCommand));
        }
        AiEvent::Tool(display) => {
            flush_pending(app, cx);
            // 先前的工具输出收起，只保留最新一条展开
            collapse_tool_blocks(app);
            push_chat_message(app, AiRole::Tool, display, cx);
        }
        AiEvent::Done => {
            let content = flush_target(app);
            collapse_tool_blocks(app);
            chat_finished(app, content, cx);
        }
        AiEvent::Fail(message) => {
            if let Some(chat) = app.ai_chat.as_mut() {
                chat.pending.clear();
                chat.busy = false;
                chat.error = Some(message);
            }
            collapse_tool_blocks(app);
        }
    }
}

/// 收起全部工具输出块：新事件或对话结束时自动折叠，点击块头部可再展开。
fn collapse_tool_blocks(app: &mut CsmanApp) {
    if let Some(chat) = app.ai_chat.as_mut() {
        collapse_tool_blocks_in(chat);
    }
}

fn collapse_tool_blocks_in(chat: &mut AiChat) {
    for message in &mut chat.messages {
        if message.role == AiRole::Tool {
            message.expanded = false;
        }
    }
}

/// 消息入列：加进聊天视图 + 当前会话记录并落盘。
fn push_chat_message(
    app: &mut CsmanApp,
    role: AiRole,
    content: String,
    cx: &mut Context<CsmanApp>,
) {
    let at = ai::now_ms();
    if let Some(chat) = app.ai_chat.as_mut() {
        chat.messages.push(AiMessage {
            role,
            content: content.clone(),
            at: Some(at),
            // 工具块到达时展开（正在输出），其余消息块无折叠态
            expanded: role == AiRole::Tool,
        });
    }
    record_session_message(app, role, content, at, cx);
}

/// 同步一条消息进当前会话记录并落盘；首条用户消息自动生成会话标题。
fn record_session_message(
    app: &mut CsmanApp,
    role: AiRole,
    content: String,
    at: i64,
    cx: &mut Context<CsmanApp>,
) {
    let Some(session) = app.active_session_mut() else {
        return;
    };
    if role == AiRole::User && session.title.trim().is_empty() {
        session.title = content.chars().take(24).collect();
    }
    let message = AiMessage {
        role,
        content,
        at: Some(at),
        // 会话记录只存展示内容，展开状态不落盘
        expanded: false,
    };
    session
        .messages
        .push(AiMessageRecord::from_message(&message));
    session.updated_at = at;
    if let Err(message) = crate::model::save_ai_sessions(&app.ai_sessions) {
        app.show_toast(false, message, cx);
    }
}

/// Done 收尾：pending 转正式消息并结束 busy。
fn chat_finished(app: &mut CsmanApp, content: String, cx: &mut Context<CsmanApp>) {
    let Some(chat) = app.ai_chat.as_mut() else {
        return;
    };
    chat.busy = false;
    if content.trim().is_empty() {
        return;
    }
    let at = ai::now_ms();
    chat.messages.push(AiMessage {
        role: AiRole::Assistant,
        content: content.clone(),
        at: Some(at),
        expanded: false,
    });
    record_session_message(app, AiRole::Assistant, content, at, cx);
}

/// 便捷取出 pending（保留原 mem::take 语义）。
fn flush_target(app: &mut CsmanApp) -> String {
    app.ai_chat
        .as_mut()
        .map(|chat| std::mem::take(&mut chat.pending))
        .unwrap_or_default()
}
