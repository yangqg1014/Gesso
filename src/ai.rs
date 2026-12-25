// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: 2026 The Gesso Authors
//! AI 控件：对话面板 + 快捷入口，以及"零依赖接模型"的最小传输层。
//!
//! 分两半：
//!
//! 1. **画界面**：`Ui::ai_panel()`（消息气泡 / 思考中 / 流式光标 / 建议片 / 输入行）、
//!    `ui.ai_action()`、`ui.ai_suggestion()`、`ui.ai_badge()`。
//! 2. **接模型**：`ChatMessage` + `AiState`（应用侧状态机）+ `OpenAiCompat`（走 `curl`
//!    子进程的 HTTP 客户端，兼容 OpenAI / DeepSeek / Ollama / vLLM / 任何 OpenAI 协议端点）。
//!
//! ```no_run
//! # use gesso::prelude::*;
//! # use gesso::ai::{AiState, ChatMessage, OpenAiCompat};
//! let mut st = AiState::new("写一段介绍 Gesso 的文案");
//! st.push(ChatMessage::user("介绍一下自己"));
//! let body = st.request_body("gpt-4o-mini");
//! # let _ = body;
//! ```
//!
//! 为什么用 `curl` 而不是内置 HTTP：零依赖意味着没有 TLS。`curl` 在 Linux/macOS 自带、
//! Windows 10+ 自带 `curl.exe`，一句话就能通；如果你的宿主已经有 HTTP 客户端
//! （reqwest / ureq / 平台的 fetch），实现 [`Transport`] 就行，面板不需要改。

use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

use crate::element::{Align, Element, Justify};
use crate::icons;
use crate::paint::{Background, Paint};
use crate::text::{TextStyle, Weight};
use crate::theme::space;
use crate::widgets::Ui;

// ---------------------------------------------------------------- 数据

/// 消息角色
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    User,
    Assistant,
    System,
    Tool,
}

/// 一条消息
#[derive(Clone, Debug)]
pub struct ChatMessage {
    pub role: Role,
    pub text: String,
}

impl ChatMessage {
    pub fn user(text: impl Into<String>) -> ChatMessage {
        ChatMessage { role: Role::User, text: text.into() }
    }
    pub fn assistant(text: impl Into<String>) -> ChatMessage {
        ChatMessage { role: Role::Assistant, text: text.into() }
    }
    pub fn system(text: impl Into<String>) -> ChatMessage {
        ChatMessage { role: Role::System, text: text.into() }
    }
    pub fn tool(text: impl Into<String>) -> ChatMessage {
        ChatMessage { role: Role::Tool, text: text.into() }
    }
    fn role_str(&self) -> &'static str {
        match self.role {
            Role::User => "user",
            Role::Assistant => "assistant",
            Role::System => "system",
            Role::Tool => "tool",
        }
    }
}

/// 面板状态
#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    /// 空闲，可以发
    Idle,
    /// 已发送，等第一个 token
    Thinking,
    /// 正在流式输出
    Streaming,
    /// 出错（红色提示条）
    Error(String),
}

/// 应用侧状态机：消息 + 状态 + 草稿。
///
/// 它不带任何 IO，只负责"该显示什么"，所以能直接塞进 `State` 之外的自有状态里，
/// 也能在 `on_key` / 事件回调里安全地推进。
pub struct AiState {
    pub messages: Vec<ChatMessage>,
    pub status: Status,
    pub draft: String,
    /// 系统提示词
    pub system: Option<String>,
    /// 每次请求带上的建议片（点一下填进草稿）
    pub suggestions: Vec<String>,
    /// 本次会话累计 token（如果你的接口返回了就填）
    pub tokens: Option<u32>,
}

impl AiState {
    pub fn new(draft: impl Into<String>) -> AiState {
        AiState {
            messages: Vec::new(),
            status: Status::Idle,
            draft: draft.into(),
            system: None,
            suggestions: Vec::new(),
            tokens: None,
        }
    }

    pub fn system(mut self, s: impl Into<String>) -> Self {
        self.system = Some(s.into());
        self
    }

    pub fn suggestions(mut self, items: &[&str]) -> Self {
        self.suggestions = items.iter().map(|s| s.to_string()).collect();
        self
    }

    /// 用户发了一条：压进历史，状态转 Thinking，清空草稿
    pub fn push_user(&mut self, text: impl Into<String>) {
        let text = text.into();
        if text.trim().is_empty() {
            return;
        }
        self.messages.push(ChatMessage::user(text));
        self.draft.clear();
        self.status = Status::Thinking;
    }

    /// 收到第一个增量：把"思考中"换成一条空的 assistant 消息
    pub fn begin_assistant(&mut self) {
        if self.status != Status::Streaming {
            self.messages.push(ChatMessage::assistant(""));
            self.status = Status::Streaming;
        }
    }

    /// 追加一段增量（流式回调里调用）
    pub fn push_delta(&mut self, delta: &str) {
        self.begin_assistant();
        if let Some(last) = self.messages.last_mut() {
            last.text.push_str(delta);
        }
    }

    /// 一次性拿到完整回答
    pub fn push_reply(&mut self, text: impl Into<String>) {
        self.messages.push(ChatMessage::assistant(text));
        self.status = Status::Idle;
    }

    pub fn finish(&mut self) {
        self.status = Status::Idle;
    }

    pub fn fail(&mut self, msg: impl Into<String>) {
        self.status = Status::Error(msg.into());
    }

    pub fn busy(&self) -> bool {
        matches!(self.status, Status::Thinking | Status::Streaming)
    }

    /// 生成 OpenAI 兼容的请求体（不包含 `stream`，需要流式时自己拼）
    pub fn request_body(&self, model: &str) -> String {
        let mut msgs: Vec<String> = Vec::new();
        if let Some(sys) = &self.system {
            msgs.push(format!("{{\"role\":\"system\",\"content\":{}}}", json_str(sys)));
        }
        for m in &self.messages {
            msgs.push(format!(
                "{{\"role\":\"{}\",\"content\":{}}}",
                m.role_str(),
                json_str(&m.text)
            ));
        }
        format!("{{\"model\":{},\"messages\":[{}]}}", json_str(model), msgs.join(","))
    }
}

// ---------------------------------------------------------------- 传输层

/// 极简模型客户端接口：想接自己的 HTTP 栈就实现它。
pub trait Transport {
    /// 一次性返回完整回答
    fn complete(&self, state: &AiState) -> Result<String, String>;
}

/// OpenAI 协议客户端（OpenAI / DeepSeek / Ollama / vLLM / 任何兼容端点）。
///
/// 优先用 `curl` 子进程发请求——零依赖、能过 TLS、不占编译时间。
pub struct OpenAiCompat {
    /// 完整端点，如 `https://api.openai.com/v1/chat/completions`
    pub endpoint: String,
    /// 鉴权（`Authorization: Bearer ...`）；Ollama 这类本地服务传空串
    pub api_key: String,
    pub model: String,
    /// 额外请求头，如 `("HTTP-Referer", "https://...")`
    pub headers: Vec<(String, String)>,
}

impl OpenAiCompat {
    pub fn new(endpoint: impl Into<String>, api_key: impl Into<String>, model: impl Into<String>) -> Self {
        OpenAiCompat {
            endpoint: endpoint.into(),
            api_key: api_key.into(),
            model: model.into(),
            headers: Vec::new(),
        }
    }

    /// 本地 Ollama：`OpenAiCompat::ollama("http://127.0.0.1:11434", "qwen3:4b")`
    pub fn ollama(host: impl Into<String>, model: impl Into<String>) -> Self {
        let host = host.into();
        let endpoint = format!("{}/v1/chat/completions", host.trim_end_matches('/'));
        OpenAiCompat::new(endpoint, "", model)
    }

    /// 一次问答（阻塞）。返回完整文本。
    pub fn chat(&self, state: &AiState) -> Result<String, String> {
        let body = format!("{},\"stream\":false}}", self.request_prefix(state));
        let out = self.curl(&body, 120)?;
        json_pick(&out, "content").ok_or_else(|| format!("没有解析到 content：{}", truncate(&out, 240)))
    }

    /// 流式问答：每来一段调用 `on_delta`（阻塞，直到结束）。返回完整文本。
    ///
    /// 用 `curl -N` 读 SSE，按行切 `data: {...}` 取 `delta.content`。
    pub fn chat_stream<F: FnMut(&str)>(&self, state: &AiState, mut on_delta: F) -> Result<String, String> {
        let body = format!("{},\"stream\":true}}", self.request_prefix(state));
        let mut cmd = Command::new("curl");
        cmd.args(["-sS", "-N", "--max-time", "300", "-H", "Content-Type: application/json"])
            .arg("-d")
            .arg(body)
            .arg(&self.endpoint)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if !self.api_key.is_empty() {
            cmd.arg("-H").arg(format!("Authorization: Bearer {}", self.api_key));
        }
        // 注意：header 必须在 url 之前不行，curl 允许任意顺序，这里补在最前面
        for (k, v) in &self.headers {
            cmd.arg("-H").arg(format!("{k}: {v}"));
        }
        let mut child = cmd.spawn().map_err(|e| format!("启动 curl 失败：{e}"))?;
        let stdout = child.stdout.take().ok_or("没有 stdout")?;
        let mut full = String::new();
        for line in BufReader::new(stdout).lines() {
            let line = match line {
                Ok(l) => l,
                Err(e) => return Err(format!("读取流失败：{e}")),
            };
            if line.is_empty() || line.starts_with(':') {
                continue;
            }
            let payload = match line.strip_prefix("data:") {
                Some(p) => p.trim(),
                None => line.trim(),
            };
            if payload == "[DONE]" {
                break;
            }
            if let Some(d) = json_pick(payload, "content") {
                full.push_str(&d);
                on_delta(&d);
            }
        }
        let status = child.wait().map_err(|e| format!("等待 curl 失败：{e}"))?;
        if !status.success() && full.is_empty() {
            return Err(format!("curl 退出码 {:?}", status.code()));
        }
        Ok(full)
    }

    fn request_prefix(&self, state: &AiState) -> String {
        // request_body 形如 {"model":...,"messages":[...]}，这里去掉尾部 } 再补 stream
        let body = state.request_body(&self.model);
        body[..body.len() - 1].to_string()
    }

    fn curl(&self, body: &str, timeout_s: u32) -> Result<String, String> {
        let mut cmd = Command::new("curl");
        cmd.args(["-sS", "--max-time", &timeout_s.to_string(), "-H", "Content-Type: application/json"])
            .arg("-d")
            .arg(body)
            .arg(&self.endpoint);
        if !self.api_key.is_empty() {
            cmd.arg("-H").arg(format!("Authorization: Bearer {}", self.api_key));
        }
        for (k, v) in &self.headers {
            cmd.arg("-H").arg(format!("{k}: {v}"));
        }
        let out = cmd.output().map_err(|e| format!("启动 curl 失败：{e}"))?;
        if !out.status.success() {
            return Err(format!(
                "curl 失败（{}）：{}",
                out.status.code().unwrap_or(-1),
                truncate(&String::from_utf8_lossy(&out.stderr), 240)
            ));
        }
        Ok(String::from_utf8_lossy(&out.stdout).to_string())
    }
}

impl Transport for OpenAiCompat {
    fn complete(&self, state: &AiState) -> Result<String, String> {
        self.chat(state)
    }
}

// ---------------------------------------------------------------- JSON 小工具（够用就好）

/// 转义成 JSON 字符串字面量（带引号）
pub fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// 在 JSON 文本里找 `"key":"..."` 的第一个值（带反转义）。
///
/// 只处理字符串值，不建语法树——够用来取 `content` / `delta.content` / `message`。
pub fn json_pick(json: &str, key: &str) -> Option<String> {
    let pat = format!("\"{}\"", key);
    let mut from = 0usize;
    while let Some(i) = json[from..].find(&pat) {
        let mut p = from + i + pat.len();
        let bytes = json.as_bytes();
        while p < bytes.len() && (bytes[p] as char).is_whitespace() {
            p += 1;
        }
        if p >= bytes.len() || bytes[p] != b':' {
            from = p;
            continue;
        }
        p += 1;
        while p < bytes.len() && (bytes[p] as char).is_whitespace() {
            p += 1;
        }
        if p >= bytes.len() || bytes[p] != b'"' {
            from = p;
            continue;
        }
        // 读到未转义的收尾引号
        let mut out = String::new();
        let mut esc = false;
        let mut q = p + 1;
        while q < bytes.len() {
            let ch = bytes[q] as char;
            if esc {
                match ch {
                    'n' => out.push('\n'),
                    't' => out.push('\t'),
                    'r' => out.push('\r'),
                    'u' => {
                        if q + 4 < bytes.len() {
                            if let Ok(code) = u32::from_str_radix(&json[q + 1..q + 5], 16) {
                                if let Some(c) = char::from_u32(code) {
                                    out.push(c);
                                }
                            }
                            q += 4;
                        }
                    }
                    other => out.push(other),
                }
                esc = false;
            } else if ch == '\\' {
                esc = true;
            } else if ch == '"' {
                return Some(out);
            } else {
                out.push(ch);
            }
            q += 1;
        }
        return Some(out);
    }
    None
}

fn truncate(s: &str, n: usize) -> String {
    let s = s.trim();
    if s.chars().count() <= n {
        return s.to_string();
    }
    s.chars().take(n).collect::<String>() + "…"
}

// ---------------------------------------------------------------- 小组件

/// AI 快捷按钮：accent 渐变、闪光图标、自带 hover / press 反馈
pub fn ai_action(ui: Ui, key: &str, label: &str) -> Element {
    let t = ui.theme;
    let hovered = ui.scene.hovered(key);
    let pressed = ui.scene.pressed(key);
    let paint = Paint::linear(100.0, vec![
        crate::paint::stop(0.0, if hovered { t.accent.lighten(0.06) } else { t.accent }),
        crate::paint::stop(1.0, if hovered { t.accent_2.lighten(0.04) } else { t.accent_2 }),
    ]);
    let mut bg = Background::new(paint).radius(t.radius_md);
    bg = bg.shadow(t.shadow_2);
    let el = Element::row()
        .key(key)
        .h(if pressed { 34.0 } else { 36.0 })
        .pad_h(14.0)
        .gap(7.0)
        .align(Align::Center)
        .radius(t.radius_md)
        .bg(bg)
        .opacity(if pressed { 0.92 } else { 1.0 })
        .child(Element::icon(&icons::SPARKLE, 15.0, t.on_accent))
        .child(Element::text(
            label,
            TextStyle::new(13.0, Weight::Semibold, t.on_accent).line_height(36.0),
        ));
    el
}

/// 建议片：一行小胶囊，点一下把文案填进输入框
pub fn ai_suggestion(ui: Ui, key: &str, text: &str) -> Element {
    let t = ui.theme;
    let hovered = ui.scene.hovered(key);
    Element::row()
        .key(key)
        .h(26.0)
        .pad_h(10.0)
        .gap(5.0)
        .align(Align::Center)
        .radius(t.radius_pill)
        .bg(Background::new(Paint::Solid(if hovered { t.accent_soft } else { t.surface_2 })).radius(t.radius_pill))
        .border(1.0, if hovered { t.accent.alpha(0.35) } else { t.hairline() })
        .child(Element::icon(&icons::SPARKLE, 11.0, if hovered { t.accent } else { t.text_faint }))
        .child(Element::text(
            text,
            TextStyle::new(11.5, Weight::Medium, if hovered { t.accent } else { t.text_soft }).line_height(26.0),
        ))
}

/// 模型徽章：`● 本地 · qwen3:4b`
pub fn ai_badge(ui: Ui, model: &str, local: bool) -> Element {
    let t = ui.theme;
    let (dot, label) = if local { (t.success, format!("本地 · {model}")) } else { (t.info, model.to_string()) };
    Element::row()
        .h(24.0)
        .pad_h(9.0)
        .gap(6.0)
        .align(Align::Center)
        .radius(t.radius_pill)
        .bg(Background::new(Paint::Solid(t.surface_2)).radius(t.radius_pill))
        .border(1.0, t.hairline())
        .child(Element::stack().size(6.0, 6.0).radii(crate::geom::Radius::all(3.0)).fill(dot))
        .child(Element::text(&label, TextStyle::new(11.0, Weight::Medium, t.text_soft).line_height(24.0)))
}

// ---------------------------------------------------------------- 对话面板

/// AI 对话面板构造器
pub struct AiPanel<'a> {
    ui: Ui<'a>,
    title: String,
    model: String,
    local: bool,
    messages: Vec<ChatMessage>,
    status: Status,
    draft: String,
    suggestions: Vec<String>,
    input_key: String,
    send_key: String,
    width: f32,
    height: f32,
    show_header: bool,
    placeholder: String,
    auto_scroll: bool,
    offset: Option<f32>,
}

impl<'a> AiPanel<'a> {
    pub fn new(ui: Ui<'a>) -> AiPanel<'a> {
        AiPanel {
            ui,
            title: "AI 助手".to_string(),
            model: "gpt-4o-mini".to_string(),
            local: false,
            messages: Vec::new(),
            status: Status::Idle,
            draft: String::new(),
            suggestions: Vec::new(),
            input_key: "ai.input".to_string(),
            send_key: "ai.send".to_string(),
            width: 420.0,
            height: 520.0,
            show_header: true,
            placeholder: "问点什么，Enter 发送".to_string(),
            auto_scroll: true,
            offset: None,
        }
    }

    pub fn title(mut self, s: &str) -> Self {
        self.title = s.to_string();
        self
    }

    pub fn model(mut self, s: &str, local: bool) -> Self {
        self.model = s.to_string();
        self.local = local;
        self
    }

    pub fn messages(mut self, msgs: &[ChatMessage]) -> Self {
        self.messages = msgs.to_vec();
        self
    }

    /// 直接从 `AiState` 取消息 / 状态 / 草稿 / 建议
    pub fn state(mut self, st: &AiState) -> Self {
        self.messages = st.messages.clone();
        self.status = st.status.clone();
        self.draft = st.draft.clone();
        self.suggestions = st.suggestions.clone();
        self
    }

    pub fn status(mut self, s: Status) -> Self {
        self.status = s;
        self
    }

    pub fn draft(mut self, s: &str) -> Self {
        self.draft = s.to_string();
        self
    }

    pub fn suggestions(mut self, items: &[&str]) -> Self {
        self.suggestions = items.iter().map(|s| s.to_string()).collect();
        self
    }

    pub fn input_key(mut self, k: &str) -> Self {
        self.input_key = k.to_string();
        self
    }

    pub fn send_key(mut self, k: &str) -> Self {
        self.send_key = k.to_string();
        self
    }

    pub fn size(mut self, w: f32, h: f32) -> Self {
        self.width = w;
        self.height = h;
        self
    }

    pub fn header(mut self, on: bool) -> Self {
        self.show_header = on;
        self
    }

    /// 关掉"自动滚到底"，改为自己给位移
    pub fn auto_scroll(mut self, on: bool) -> Self {
        self.auto_scroll = on;
        self
    }

    /// 手动指定消息区滚动位移（负数无效，自动夹到 0）
    pub fn scroll(mut self, px: f32) -> Self {
        self.offset = Some(px.max(0.0));
        self
    }

    pub fn placeholder(mut self, s: &str) -> Self {
        self.placeholder = s.to_string();
        self
    }

    pub fn build(self) -> Element {
        let t = self.ui.theme;
        let ui = self.ui;
        let mut card = Element::col()
            .size(self.width, self.height)
            .radius(t.radius_xl)
            .bg(Background::new(Paint::Solid(t.surface)).radius(t.radius_xl).shadow(t.shadow_3))
            .border(1.0, t.hairline())
            .clip();

        // 头部
        if self.show_header {
            card = card.child(
                Element::row()
                    .h(52.0)
                    .pad_h(16.0)
                    .gap(10.0)
                    .align(Align::Center)

                    .child(
                        Element::stack()
                            .size(26.0, 26.0)
                            .radii(crate::geom::Radius::all(9.0))
                            .bg(Background::new(t.brand_paint()).radii(crate::geom::Radius::all(9.0)))
                            .child(Element::row().justify(Justify::Center).align(Align::Center).child(Element::icon(
                                &icons::SPARKLE,
                                14.0,
                                t.on_accent,
                            ))),
                    )
                    .child(ui.strong(&self.title))
                    .child(ui.spacer())
                    .child(ai_badge(ui, &self.model, self.local)),
            );
        }

        // 消息区（高度按面板固定：头 + 建议片 + 输入行之外都给它）
        let chrome = if self.show_header { 52.0 } else { 0.0 }
            + if self.suggestions.is_empty() { 0.0 } else { 34.0 }
            + 64.0;
        let list_h = (self.height - chrome).max(80.0);
        let mut list = Element::col().h(list_h).pad(16.0).gap(12.0).clip();
        let n = self.messages.len();
        for (i, m) in self.messages.iter().enumerate() {
            let streaming = matches!(self.status, Status::Streaming) && i + 1 == n;
            list = list.child(bubble(ui, m, streaming));
        }
        match &self.status {
            Status::Thinking => list = list.child(thinking(ui)),
            Status::Error(e) => list = list.child(error_row(ui, e)),
            _ => {}
        }
        if self.messages.is_empty() && self.status != Status::Thinking {
            list = list.child(empty_state(ui, &self.title));
        }
        let mut body = Element::col()
            .clip()
            .child(Element::stack().h(list_h).clip().child(list.scroll_y(self.offset.unwrap_or_else(|| {
                if self.auto_scroll {
                    scroll_offset(&self.messages, list_h)
                } else {
                    0.0
                }
            }))));

        // 建议片
        if !self.suggestions.is_empty() {
            let mut chips = Element::row().gap(6.0).pad_h(16.0).wrap();
            for (i, s) in self.suggestions.iter().enumerate() {
                chips = chips.child(ai_suggestion(ui, &format!("ai.sug{i}"), s));
            }
            body = body.child(chips);
        }

        // 输入行
        let typing = matches!(self.status, Status::Thinking | Status::Streaming);
        let input = Element::row()
            .key(&self.input_key)
            .h(40.0)
            .pad_h(12.0)
            .gap(8.0)
            .align(Align::Center)
            .radius(t.radius_md)
            .bg(Background::new(Paint::Solid(t.surface_2)).radius(t.radius_md))
            .border(
                1.0,
                if ui.scene.focused(&self.input_key) { t.accent.alpha(0.45) } else { t.hairline() },
            )
            .child(Element::icon(&icons::SPARKLE, 14.0, t.text_faint))
            .child(
                Element::row()
                    .grow(1.0)
                    .align(Align::Center)
                    .child(Element::text(
                        if self.draft.is_empty() { &self.placeholder } else { &self.draft },
                        TextStyle::new(
                            13.0,
                            Weight::Regular,
                            if self.draft.is_empty() { t.text_faint } else { t.text },
                        )
                        .line_height(40.0),
                    )),
            )
            // 光标
            .child(
                Element::stack()
                    .size(1.5, 16.0)
                    .fill(if ui.scene.focused(&self.input_key) { t.accent } else { crate::color::Color::TRANSPARENT }),
            );

        let send = {
            let hovered = ui.scene.hovered(&self.send_key);
            let disabled = self.draft.trim().is_empty() || typing;
            Element::stack()
                .key(&self.send_key)
                .size(40.0, 40.0)
                .radius(t.radius_md)
                .bg(Background::new(Paint::Solid(if disabled {
                    t.surface_3
                } else if hovered {
                    t.accent_2
                } else {
                    t.accent
                }))
                .radius(t.radius_md))
                .child(Element::row().justify(Justify::Center).align(Align::Center).child(Element::icon(
                    &icons::ARROW_RIGHT,
                    16.0,
                    if disabled { t.text_faint } else { t.on_accent },
                )))
        };

        body = body.child(
            Element::row()
                .pad(space::M)
                .gap(8.0)
                .align(Align::Center)

                .child(input)
                .child(send),
        );

        card = card.child(body);
        if let Some(_) = self.messages.first() {
            // 有内容时卡片高度由外层决定更自然；这里保持固定高度，交给调用方 .size()
        }
        card
    }
}

/// 估算消息区滚动到底部所需的位移（让最新一条可见）
///
/// 不做真正的排版测量：按气泡限宽（268px）折算行数，中文 13px/字、西文 6.8px/字。
/// 只是"滚到底"的近似值，多估少估几个像素看不出来；要精确就自己维护 offset
/// 并通过 `.offset()` 传进来（面板支持 `.auto_scroll(false)`）。
fn scroll_offset(msgs: &[ChatMessage], list_h: f32) -> f32 {
    let mut total = 0.0;
    for m in msgs {
        let (limit, lh, pad) = match m.role {
            Role::User => (268.0, 20.0, 18.0),
            Role::Assistant => (268.0, 20.0, 18.0),
            Role::Tool => (320.0, 17.0, 20.0),
            Role::System => (360.0, 16.0, 4.0),
        };
        let mut w = 0.0f32;
        for ch in m.text.chars() {
            w += if (ch as u32) > 0x2e80 { 13.0 } else { 6.8 };
        }
        let lines = (w / limit).ceil().max(1.0);
        total += lines * lh + pad + 12.0;
    }
    (total - list_h).max(0.0)
}

/// 一条消息气泡（user 右 / assistant 左 / system 居中 / tool 等宽块）
pub fn bubble(ui: Ui, m: &ChatMessage, streaming: bool) -> Element {
    let t = ui.theme;
    match m.role {
        Role::System => Element::row().justify(Justify::Center).child(Element::text(
            &m.text,
            TextStyle::new(11.5, Weight::Regular, t.text_faint),
        )),
        Role::Tool => Element::row().child(
            Element::col()
                .grow(1.0)
                .pad(10.0)
                .radius(t.radius_md)
                .bg(Background::new(Paint::Solid(t.surface_2)).radius(t.radius_md))
                .child(
                    Element::text(
                        &m.text,
                        TextStyle::new(11.5, Weight::Regular, t.text_muted).line_height(17.0).tracking(0.2),
                    )
                    .max_w(320.0)
                    .wrap(),
                ),
        ),
        Role::User => Element::row().justify(Justify::End).child(
            Element::stack()
                .max_w(300.0)
                .pad_xy(12.0, 9.0)
                .radii(crate::geom::Radius::new(13.0, 13.0, 4.0, 13.0))
                .bg(Background::new(Paint::Solid(t.accent)).radii(crate::geom::Radius::new(13.0, 13.0, 4.0, 13.0)))
                .child(
                    Element::text(&m.text, TextStyle::new(13.0, Weight::Regular, t.on_accent).line_height(20.0))
                        .max_w(268.0)
                        .wrap(),
                ),
        ),
        Role::Assistant => {
            let text = m.text.clone();
            let style = TextStyle::new(13.0, Weight::Regular, t.text).line_height(20.0);
            let mut bubble_el = Element::stack()
                .max_w(300.0)
                .pad_xy(12.0, 9.0)
                .radii(crate::geom::Radius::new(4.0, 13.0, 13.0, 13.0))
                .bg(Background::new(Paint::Solid(t.surface_2)).radii(crate::geom::Radius::new(4.0, 13.0, 13.0, 13.0)))
                .border(1.0, t.hairline())
                .child(
                    Element::text(&text, style.clone())
                        .max_w(268.0)
                        .wrap(),
                );
            if streaming {
                // 流式光标：换行与测宽在这里（构建期）算好，闭包里只捕获两个数字，
                // 这样不用把 Fonts 拖进 'static 闭包，也不会破坏字形缓存。
                let lines = ui.fonts.wrap(&text, &style, 268.0, 1.0);
                let last = lines.last().map(|x| x.as_str()).unwrap_or("");
                let caret_dx = 12.0 + ui.fonts.measure(last, &style, 1.0) + 1.5;
                let caret_dy = 9.0 + (lines.len().max(1) as f32 - 1.0) * 20.0 + 3.0;
                let phase = ui.scene.time;
                let accent = t.accent;
                bubble_el = bubble_el.shape(move |c: &mut crate::canvas::Canvas, r: crate::geom::Rect, _ctx: &crate::render::DrawCtx| {
                    let a = 0.3 + 0.7 * ((phase * 2.6).sin() * 0.5 + 0.5);
                    c.fill_round_rect(
                        crate::geom::Rect::new(r.x + caret_dx, r.y + caret_dy, 2.5, 14.0),
                        crate::geom::Radius::all(1.2),
                        &Paint::Solid(accent.alpha(a)),
                    );
                });
            }
            Element::row().gap(8.0).child(avatar_ai(ui)).child(bubble_el)
        }
    }
}

fn avatar_ai(ui: Ui) -> Element {
    let t = ui.theme;
    Element::stack()
        .size(24.0, 24.0)
        .radii(crate::geom::Radius::all(8.0))
        .bg(Background::new(t.brand_paint()).radii(crate::geom::Radius::all(8.0)))
        .child(Element::row().justify(Justify::Center).align(Align::Center).child(Element::icon(
            &icons::SPARKLE,
            12.0,
            t.on_accent,
        )))
}

/// "思考中"：三个呼吸的点（用 `scene.time` 驱动，不依赖外部动画帧）
///
/// 面板内部会自动用；单独用也行（例如嵌在自己的布局里）。
pub fn thinking(ui: Ui) -> Element {
    let t = ui.theme;
    let phase = ui.scene.time;
    Element::row().gap(8.0).child(avatar_ai(ui)).child(
        Element::row()
            .h(34.0)
            .pad_h(14.0)
            .gap(5.0)
            .align(Align::Center)
            .radii(crate::geom::Radius::new(4.0, 13.0, 13.0, 13.0))
            .bg(Background::new(Paint::Solid(t.surface_2)).radii(crate::geom::Radius::new(4.0, 13.0, 13.0, 13.0)))
            .border(1.0, t.hairline())
            .child(dot(t.text_faint, phase, 0.0))
            .child(dot(t.text_faint, phase, 0.18))
            .child(dot(t.text_faint, phase, 0.36)),
    )
}

fn dot(c: crate::color::Color, phase: f32, delay: f32) -> Element {
    let k = ((phase * 1.6 - delay) * std::f32::consts::TAU).sin() * 0.5 + 0.5;
    let a = 0.25 + 0.75 * k;
    Element::stack().size(6.0, 6.0).radii(crate::geom::Radius::all(3.0)).fill(c.alpha(a))
}

/// 出错条：红色底 + 一行说明（面板 `Status::Error` 时自动出现）
pub fn error_row(ui: Ui, msg: &str) -> Element {
    let t = ui.theme;
    Element::row()
        .pad_xy(12.0, 9.0)
        .gap(8.0)
        .align(Align::Start)
        .radius(t.radius_md)
        .bg(Background::new(Paint::Solid(t.danger_soft)).radius(t.radius_md))
        .child(Element::icon(&icons::BELL, 14.0, t.danger))
        .child(
            Element::col()
                .grow(1.0)
                .child(Element::text("请求失败", TextStyle::new(12.0, Weight::Semibold, t.danger)))
                .child(
                    Element::text(msg, TextStyle::new(11.5, Weight::Regular, t.text_muted).line_height(16.0))
                        .max_w(300.0)
                        .wrap(),
                ),
        )
}

/// 空态：闪光图标 + 一句引导
pub fn empty_state(ui: Ui, title: &str) -> Element {
    let t = ui.theme;
    Element::col()
        .grow(1.0)
        .justify(Justify::Center)
        .align(Align::Center)
        .gap(8.0)
        .child(
            Element::stack()
                .size(44.0, 44.0)
                .radii(crate::geom::Radius::all(15.0))
                .bg(Background::new(Paint::Solid(t.accent_soft)).radii(crate::geom::Radius::all(15.0)))
                .child(Element::row().justify(Justify::Center).align(Align::Center).child(Element::icon(
                    &icons::SPARKLE,
                    20.0,
                    t.accent,
                ))),
        )
        .child(ui.strong(title))
        .child(Element::text("问一句试试，回答会一段段流出来", TextStyle::new(11.5, Weight::Regular, t.text_faint)))
}
