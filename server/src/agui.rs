//! AG-UI protocol bridge over Smidvi's own agent worker.
//!
//! One POST carries a RunAgentInput and gets an HTTP + SSE stream with AG-UI
//! lifecycle, text, reasoning, tool, activity, custom and interrupt events.
//! Smidvi keeps its own chat history and permissions; a threadId maps to one
//! deterministic Smidvi chat unless the caller names an existing chatId.

use std::collections::HashMap;
use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::http::{StatusCode, header};
use bytes::Bytes;
use futures_util::stream;
use serde_json::{Value, json};
use smidvi_shared::*;
use tokio::sync::mpsc;

use crate::hub::{Hub, db};
use crate::reply::{Reply, json as json_reply, reply, set, sha};
use crate::{clock, members, settings};

const PROTOCOL_VERSION: &str = "1.0";
const RUN_LIMIT: Duration = Duration::from_secs(30 * 60);
const KEEP_ALIVE: Duration = Duration::from_secs(15);

fn error_reply(status: StatusCode, message: &str) -> Reply {
    json_reply(status, &json!({ "error": message }))
}

fn text_of(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Array(parts) => {
            let mut text = String::new();
            for part in parts {
                if part.get("type").and_then(Value::as_str) == Some("text")
                    && let Some(chunk) = part.get("text").and_then(Value::as_str)
                {
                    if !text.is_empty() {
                        text.push('\n');
                    }
                    text.push_str(chunk);
                }
            }
            (!text.is_empty()).then_some(text)
        }
        _ => None,
    }
}

fn valid_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 200
        && !value.chars().any(char::is_control)
        && !value.trim().is_empty()
}

fn chat_id_for(thread: &str) -> String {
    format!("agui-{}", &sha(format!("ag-ui:{thread}").as_bytes())[..12])
}

fn send_id_for(run: &str) -> String {
    format!("agui-{}", &sha(run.as_bytes())[..12])
}

fn first_line(text: &str) -> String {
    text.trim()
        .lines()
        .next()
        .unwrap_or("")
        .chars()
        .take(60)
        .collect()
}

fn object<'a>(value: &'a Value, key: &str) -> Option<&'a serde_json::Map<String, Value>> {
    value.get(key).and_then(Value::as_object)
}

fn choice_from_payload(question: &Question, payload: Option<&Value>) -> Option<String> {
    let raw = match payload {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Object(o)) => o
            .get("choice")
            .or_else(|| o.get("id"))
            .or_else(|| o.get("value"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        Some(Value::Bool(true)) => "yes".into(),
        Some(Value::Bool(false)) => "no".into(),
        _ => return None,
    };
    let wanted = raw.trim().to_lowercase();
    if wanted.is_empty() {
        return None;
    }
    question
        .choices
        .iter()
        .find(|c| {
            c.id.eq_ignore_ascii_case(&wanted)
                || c.name.eq_ignore_ascii_case(&raw)
                || c.name.to_lowercase() == wanted
        })
        .map(|c| c.id.clone())
}

fn part_state_name(state: ToolState) -> &'static str {
    match state {
        ToolState::Pending => "pending",
        ToolState::Working => "working",
        ToolState::Done => "done",
        ToolState::Failed => "failed",
    }
}

struct OpenText {
    id: String,
    emitted: usize,
    open: bool,
}

struct OpenThought {
    span: String,
    id: String,
    emitted: usize,
    span_open: bool,
    open: bool,
}

struct OpenTool {
    call_id: String,
    args: String,
    ended: bool,
    result_sent: bool,
    result_len: usize,
}

async fn emit_to(tx: &mpsc::Sender<String>, event: Value) -> bool {
    tx.send(format!("data: {event}\n\n")).await.is_ok()
}

struct Bridge {
    tx: mpsc::Sender<String>,
    thread_id: String,
    run_id: String,
    chat: String,
    current: Option<String>,
    texts: HashMap<(String, usize), OpenText>,
    thoughts: HashMap<(String, usize), OpenThought>,
    tools: HashMap<(String, usize), OpenTool>,
    activities: HashMap<(String, usize), String>,
}

impl Bridge {
    fn new(
        tx: mpsc::Sender<String>,
        thread_id: &str,
        run_id: &str,
        chat: &str,
        seed: Option<&Message>,
    ) -> Bridge {
        let mut bridge = Bridge {
            tx,
            thread_id: thread_id.to_string(),
            run_id: run_id.to_string(),
            chat: chat.to_string(),
            current: None,
            texts: HashMap::new(),
            thoughts: HashMap::new(),
            tools: HashMap::new(),
            activities: HashMap::new(),
        };
        if let Some(message) = seed {
            bridge.seed(message);
        }
        bridge
    }

    /// Resuming an interrupted run continues the Smidvi message that was already
    /// being written before the interrupt. Stream only what was not sent yet.
    fn seed(&mut self, message: &Message) {
        self.current = Some(message.id.clone());
        for (at, part) in message.parts.iter().enumerate() {
            let key = (message.id.clone(), at);
            match part {
                Part::Text(text) => {
                    self.texts.insert(
                        key,
                        OpenText {
                            id: format!("{}-{at}", message.id),
                            emitted: text.len(),
                            open: false,
                        },
                    );
                }
                Part::Thought(text) => {
                    self.thoughts.insert(
                        key,
                        OpenThought {
                            span: format!("{}-{at}-span", message.id),
                            id: format!("{}-{at}", message.id),
                            emitted: text.len(),
                            span_open: false,
                            open: false,
                        },
                    );
                }
                Part::Tool(tool) => {
                    let terminal = matches!(tool.state, ToolState::Done | ToolState::Failed);
                    self.tools.insert(
                        key,
                        OpenTool {
                            call_id: if tool.id.is_empty() {
                                format!("{}-{at}-tool", message.id)
                            } else {
                                tool.id.clone()
                            },
                            args: tool.input.clone(),
                            ended: terminal,
                            result_sent: terminal && !tool.output.is_empty(),
                            result_len: tool.output.len(),
                        },
                    );
                }
                _ => {}
            }
        }
    }

    async fn open_text(&mut self, message: &str, at: usize, text: &str) -> bool {
        let key = (message.to_string(), at);
        let id = format!("{message}-{at}");
        let entry = self.texts.entry(key).or_insert_with(|| OpenText {
            id: id.clone(),
            emitted: 0,
            open: false,
        });
        if !entry.open {
            if !emit_to(
                &self.tx,
                json!({
                    "type": "TEXT_MESSAGE_START",
                    "messageId": entry.id,
                    "role": "assistant"
                }),
            )
            .await
            {
                return false;
            }
            entry.open = true;
        }
        let entity_id = entry.id.clone();
        let emitted = entry.emitted.min(text.len());
        let delta = text[emitted..].to_string();
        if !delta.is_empty() {
            if !emit_to(
                &self.tx,
                json!({
                    "type": "TEXT_MESSAGE_CONTENT",
                    "messageId": entity_id,
                    "delta": delta
                }),
            )
            .await
            {
                return false;
            }
            entry.emitted = text.len();
        }
        true
    }

    async fn open_thought(&mut self, message: &str, at: usize, text: &str) -> bool {
        let key = (message.to_string(), at);
        let span = format!("{message}-{at}-span");
        let id = format!("{message}-{at}");
        let entry = self.thoughts.entry(key).or_insert_with(|| OpenThought {
            span: span.clone(),
            id: id.clone(),
            emitted: 0,
            span_open: false,
            open: false,
        });
        if !entry.span_open {
            if !emit_to(
                &self.tx,
                json!({ "type": "REASONING_START", "messageId": entry.span }),
            )
            .await
            {
                return false;
            }
            entry.span_open = true;
        }
        if !entry.open {
            if !emit_to(
                &self.tx,
                json!({
                    "type": "REASONING_MESSAGE_START",
                    "messageId": entry.id,
                    "role": "reasoning"
                }),
            )
            .await
            {
                return false;
            }
            entry.open = true;
        }
        let entity_id = entry.id.clone();
        let emitted = entry.emitted.min(text.len());
        let delta = text[emitted..].to_string();
        if !delta.is_empty() {
            if !emit_to(
                &self.tx,
                json!({
                    "type": "REASONING_MESSAGE_CONTENT",
                    "messageId": entity_id,
                    "delta": delta
                }),
            )
            .await
            {
                return false;
            }
            entry.emitted = text.len();
        }
        true
    }

    async fn update_tool(&mut self, message: &str, at: usize, tool: &Tool) -> bool {
        let key = (message.to_string(), at);
        let call_id = if tool.id.is_empty() {
            format!("{message}-{at}-tool")
        } else {
            tool.id.clone()
        };
        let mut fresh_name = None;
        if !self.tools.contains_key(&key) {
            let name = if !tool.kind.is_empty() {
                tool.kind.clone()
            } else if !tool.title.is_empty() {
                tool.title.clone()
            } else {
                "tool".to_string()
            };
            fresh_name = Some(name);
            self.tools.insert(
                key.clone(),
                OpenTool {
                    call_id: call_id.clone(),
                    args: String::new(),
                    ended: false,
                    result_sent: false,
                    result_len: 0,
                },
            );
        }
        if let Some(name) = fresh_name
            && !emit_to(
                &self.tx,
                json!({
                    "type": "TOOL_CALL_START",
                    "toolCallId": call_id,
                    "toolCallName": name
                }),
            )
            .await
        {
            return false;
        }
        let entry = self.tools.get_mut(&key).expect("inserted above");
        if !tool.input.is_empty() && tool.input != entry.args {
            let delta = if entry.args.is_empty() {
                tool.input.clone()
            } else if tool.input.starts_with(&entry.args) {
                tool.input[entry.args.len()..].to_string()
            } else {
                format!("\n{}", tool.input)
            };
            if !emit_to(
                &self.tx,
                json!({
                    "type": "TOOL_CALL_ARGS",
                    "toolCallId": entry.call_id,
                    "delta": delta
                }),
            )
            .await
            {
                return false;
            }
            entry.args = tool.input.clone();
        }
        let terminal = matches!(tool.state, ToolState::Done | ToolState::Failed);
        if terminal && !entry.ended {
            if !emit_to(
                &self.tx,
                json!({
                    "type": "TOOL_CALL_END",
                    "toolCallId": entry.call_id
                }),
            )
            .await
            {
                return false;
            }
            entry.ended = true;
        }
        let has_result = !tool.output.is_empty() || terminal;
        if has_result && (!entry.result_sent || tool.output.len() != entry.result_len) && terminal {
            let content = if tool.output.is_empty() {
                if tool.state == ToolState::Failed {
                    "The tool failed."
                } else {
                    ""
                }
            } else {
                &tool.output
            };
            if !emit_to(
                &self.tx,
                json!({
                    "type": "TOOL_CALL_RESULT",
                    "messageId": format!("{}-result-{}", entry.call_id, tool.output.len()),
                    "toolCallId": entry.call_id,
                    "content": content
                }),
            )
            .await
            {
                return false;
            }
            entry.result_sent = true;
            entry.result_len = tool.output.len();
        }
        true
    }

    async fn handle_part(&mut self, message: &str, at: usize, part: &Part) -> bool {
        match part {
            Part::Text(text) => self.open_text(message, at, text).await,
            Part::Thought(text) => self.open_thought(message, at, text).await,
            Part::Tool(tool) => self.update_tool(message, at, tool).await,
            Part::Plan(steps) => {
                let value = serde_json::to_string(steps).unwrap_or_default();
                let key = (message.to_string(), at);
                if self.activities.get(&key) == Some(&value) {
                    return true;
                }
                self.activities.insert(key, value);
                let steps: Vec<Value> = steps
                    .iter()
                    .map(|s| {
                        json!({
                            "text": s.text,
                            "state": part_state_name(s.state)
                        })
                    })
                    .collect();
                emit_to(
                    &self.tx,
                    json!({
                        "type": "ACTIVITY_SNAPSHOT",
                        "messageId": format!("{message}-{at}-plan"),
                        "activityType": "plan",
                        "content": { "steps": steps }
                    }),
                )
                .await
            }
            Part::File(file) => {
                emit_to(
                    &self.tx,
                    json!({
                        "type": "CUSTOM",
                        "name": "smidvi.file",
                        "value": {
                            "id": file.id,
                            "name": file.name,
                            "mime": file.mime,
                            "size": file.size
                        }
                    }),
                )
                .await
            }
            Part::Notice { level, text } => {
                emit_to(
                    &self.tx,
                    json!({
                        "type": "CUSTOM",
                        "name": "smidvi.notice",
                        "value": {
                            "level": format!("{level:?}").to_lowercase(),
                            "text": text
                        }
                    }),
                )
                .await
            }
        }
    }

    async fn handle_more(&mut self, message: &str, at: usize, from: usize, text: &str) -> bool {
        let key = (message.to_string(), at);
        if let Some(entry) = self.texts.get_mut(&key) {
            if entry.open && entry.emitted == from && !text.is_empty() {
                let id = entry.id.clone();
                entry.emitted += text.len();
                return emit_to(
                    &self.tx,
                    json!({
                        "type": "TEXT_MESSAGE_CONTENT",
                        "messageId": id,
                        "delta": text
                    }),
                )
                .await;
            }
            return true;
        }
        if let Some(entry) = self.thoughts.get_mut(&key) {
            if entry.open && entry.emitted == from && !text.is_empty() {
                let id = entry.id.clone();
                entry.emitted += text.len();
                return emit_to(
                    &self.tx,
                    json!({
                        "type": "REASONING_MESSAGE_CONTENT",
                        "messageId": id,
                        "delta": text
                    }),
                )
                .await;
            }
            return true;
        }
        // A More can only arrive after its Part opened the entity.
        true
    }

    async fn reconcile(&mut self, message: &Message) -> bool {
        for (at, part) in message.parts.iter().enumerate() {
            if !self.handle_part(&message.id, at, part).await {
                return false;
            }
        }
        true
    }

    async fn close_open(&mut self) -> bool {
        let text_keys: Vec<(String, usize)> = self
            .texts
            .iter()
            .filter(|(_, v)| v.open)
            .map(|(k, _)| k.clone())
            .collect();
        for key in text_keys {
            if let Some(entry) = self.texts.get_mut(&key) {
                entry.open = false;
                if !emit_to(
                    &self.tx,
                    json!({
                        "type": "TEXT_MESSAGE_END",
                        "messageId": entry.id
                    }),
                )
                .await
                {
                    return false;
                }
            }
        }
        let thought_keys: Vec<(String, usize)> = self.thoughts.keys().cloned().collect();
        for key in thought_keys {
            let Some(entry) = self.thoughts.get_mut(&key) else {
                continue;
            };
            if entry.open {
                entry.open = false;
                if !emit_to(
                    &self.tx,
                    json!({
                        "type": "REASONING_MESSAGE_END",
                        "messageId": entry.id
                    }),
                )
                .await
                {
                    return false;
                }
            }
            if entry.span_open {
                entry.span_open = false;
                if !emit_to(
                    &self.tx,
                    json!({
                        "type": "REASONING_END",
                        "messageId": entry.span
                    }),
                )
                .await
                {
                    return false;
                }
            }
        }
        let tool_keys: Vec<(String, usize)> = self.tools.keys().cloned().collect();
        for key in tool_keys {
            if let Some(entry) = self.tools.get_mut(&key)
                && !entry.ended
            {
                entry.ended = true;
                if !emit_to(
                    &self.tx,
                    json!({
                        "type": "TOOL_CALL_END",
                        "toolCallId": entry.call_id
                    }),
                )
                .await
                {
                    return false;
                }
            }
        }
        true
    }

    async fn finish_interrupt(&mut self, question: &Question) -> bool {
        if !self.close_open().await {
            return false;
        }
        let choices: Vec<Value> = question
            .choices
            .iter()
            .map(|c| json!({ "id": c.id, "name": c.name }))
            .collect();
        let ids: Vec<Value> = question
            .choices
            .iter()
            .map(|c| Value::String(c.id.clone()))
            .collect();
        let reason = if question.kind == QuestionKind::Confirm {
            "approval"
        } else {
            "choice"
        };
        let message = if question.detail.trim().is_empty() {
            question.title.clone()
        } else {
            format!("{}\n{}", question.title, question.detail)
        };
        emit_to(
            &self.tx,
            json!({
                "type": "RUN_FINISHED",
                "threadId": self.thread_id,
                "runId": self.run_id,
                "outcome": {
                    "type": "interrupt",
                    "interrupts": [{
                        "id": question.id,
                        "reason": reason,
                        "message": message,
                        "responseSchema": {
                            "type": "object",
                            "properties": {
                                "choice": { "type": "string", "enum": ids }
                            },
                            "required": ["choice"]
                        },
                        "metadata": { "choices": choices }
                    }]
                }
            }),
        )
        .await
    }

    async fn finish_success(&mut self) -> bool {
        if !self.close_open().await {
            return false;
        }
        emit_to(
            &self.tx,
            json!({
                "type": "RUN_FINISHED",
                "threadId": self.thread_id,
                "runId": self.run_id,
                "outcome": { "type": "success" }
            }),
        )
        .await
    }

    async fn finish_cancelled(&mut self) -> bool {
        if !self.close_open().await {
            return false;
        }
        emit_to(
            &self.tx,
            json!({
                "type": "RUN_FINISHED",
                "threadId": self.thread_id,
                "runId": self.run_id,
                "outcome": { "type": "cancelled" }
            }),
        )
        .await
    }

    async fn finish_error(&mut self, message: &str, code: &str) -> bool {
        let _ = self.close_open().await;
        emit_to(
            &self.tx,
            json!({
                "type": "RUN_ERROR",
                "message": message,
                "code": code
            }),
        )
        .await
    }
}

fn error_from_parts(parts: &[Part]) -> String {
    for part in parts.iter().rev() {
        if let Part::Notice {
            level: Level::Error,
            text,
        } = part
        {
            let detail = text
                .split_once(' ')
                .map(|(_, rest)| rest.trim())
                .unwrap_or(text.as_str());
            if !detail.is_empty() {
                return detail.to_string();
            }
            return "The agent could not finish the run.".into();
        }
    }
    "The agent could not finish the run.".into()
}

pub async fn run(hub: Arc<Hub>, device: String, input: Value) -> Reply {
    let Some(root) = input.as_object() else {
        return error_reply(
            StatusCode::BAD_REQUEST,
            "RunAgentInput must be a JSON object.",
        );
    };
    let Some(thread_id) = root
        .get("threadId")
        .and_then(Value::as_str)
        .filter(|s| valid_id(s))
    else {
        return error_reply(StatusCode::BAD_REQUEST, "threadId is required.");
    };
    let Some(run_id) = root
        .get("runId")
        .and_then(Value::as_str)
        .filter(|s| valid_id(s))
    else {
        return error_reply(StatusCode::BAD_REQUEST, "runId is required.");
    };
    let Some(messages) = root.get("messages").and_then(Value::as_array) else {
        return error_reply(StatusCode::BAD_REQUEST, "messages is required.");
    };
    let resume = match root.get("resume") {
        None => None,
        Some(Value::Array(entries)) => Some(entries.clone()),
        Some(_) => return error_reply(StatusCode::BAD_REQUEST, "resume must be an array."),
    };
    let context = root.get("context").and_then(Value::as_array).cloned();
    let props = object(&input, "forwardedProps");

    let member = match members::for_device(&hub, &device) {
        Ok(m) => m,
        Err(Fault::Gone) => return error_reply(StatusCode::UNAUTHORIZED, "Sign in first."),
        Err(_) => {
            return error_reply(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not read the device.",
            );
        }
    };

    let mut chat_id = props
        .and_then(|p| p.get("chatId"))
        .and_then(Value::as_str)
        .filter(|s| valid_id(s))
        .map(str::to_string)
        .unwrap_or_else(|| chat_id_for(thread_id));
    if let Some(requested) = props
        .and_then(|p| p.get("chatId"))
        .and_then(Value::as_str)
        .filter(|s| !valid_id(s))
    {
        let _ = requested;
        return error_reply(
            StatusCode::BAD_REQUEST,
            "forwardedProps.chatId is not valid.",
        );
    }

    let resuming = resume.as_ref().is_some_and(|list| !list.is_empty());
    let mut chat: Option<Chat> = match db(hub.store.chat(&chat_id)) {
        Ok(c) => c,
        Err(_) => {
            return error_reply(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not read the chat.",
            );
        }
    };
    if let Some(m) = &member
        && m.role != "member"
    {
        return error_reply(StatusCode::FORBIDDEN, "This device may not use this chat.");
    }
    if let Some(current) = &chat {
        let allowed = match &member {
            None => members::chat_accessible(None, current),
            Some(m) => {
                hub.member_can_chat(m, current) && hub.member_chat_safe_for(&chat_id).is_ok()
            }
        };
        if !allowed {
            return error_reply(StatusCode::FORBIDDEN, "This device may not use this chat.");
        }
    }

    let mut prompt = String::new();
    if !resuming {
        let user = messages
            .iter()
            .rev()
            .find(|m| m.get("role").and_then(Value::as_str) == Some("user"));
        let Some(user) = user else {
            return error_reply(StatusCode::BAD_REQUEST, "messages needs a user message.");
        };
        let Some(content) = user.get("content").and_then(text_of) else {
            return error_reply(StatusCode::BAD_REQUEST, "The user message has no text.");
        };
        prompt = content.trim().to_string();
        if prompt.is_empty() {
            return error_reply(StatusCode::BAD_REQUEST, "The user message is empty.");
        }
        if let Some(items) = context {
            let lines: Vec<String> = items
                .iter()
                .filter_map(|item| {
                    let description = item.get("description").and_then(Value::as_str)?.trim();
                    let value = item.get("value").and_then(Value::as_str)?.trim();
                    (!description.is_empty() && !value.is_empty())
                        .then(|| format!("- {description}: {value}"))
                })
                .collect();
            if !lines.is_empty() {
                prompt.push_str("\n\nAG-UI context:\n");
                prompt.push_str(&lines.join("\n"));
            }
        }
    }

    if chat.is_none() {
        if resuming {
            return error_reply(
                StatusCode::BAD_REQUEST,
                "There is no interrupted thread to resume.",
            );
        }
        if member.is_some() {
            return error_reply(
                StatusCode::FORBIDDEN,
                "Only the owner can start a new AG-UI thread.",
            );
        }
        let agents: Vec<Agent> = match db(hub.store.all::<Agent>()) {
            Ok(a) => a,
            Err(_) => {
                return error_reply(StatusCode::INTERNAL_SERVER_ERROR, "Could not read agents.");
            }
        };
        let wanted = props.and_then(|p| {
            p.get("agentId")
                .or_else(|| p.get("agent"))
                .and_then(Value::as_str)
        });
        let agent = if let Some(wanted) = wanted {
            let lower = wanted.to_lowercase();
            agents
                .iter()
                .find(|a| a.id == wanted || a.handle() == lower || a.name.to_lowercase() == lower)
        } else {
            agents
                .iter()
                .find(|a| a.parent.is_none())
                .or_else(|| agents.first())
        };
        let Some(agent) = agent else {
            return error_reply(
                StatusCode::BAD_REQUEST,
                "Smidvi has no agent yet. Create one before using AG-UI.",
            );
        };
        match settings::agent_access(&hub, &agent.id) {
            Ok(RoleAccess::None) => {
                return error_reply(StatusCode::FORBIDDEN, "This agent has no access.");
            }
            Err(_) => {
                return error_reply(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Could not read agent access.",
                );
            }
            _ => {}
        }
        let created = Chat {
            id: chat_id.clone(),
            kind: ChatKind::Thread,
            title: first_line(&prompt),
            members: vec![agent.id.clone()],
            at: clock::now(),
            ..Default::default()
        };
        if db(hub.store.put(&created)).is_err() {
            return error_reply(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not create the chat.",
            );
        }
        hub.chat_cache_put(&created);
        let _ = hub.tell_chat(&created.id);
        chat = Some(created);
    }
    let chat = chat.expect("created or loaded above");
    chat_id = chat.id.clone();

    let (app_id, mut lines, _stop) = hub.join(device.clone(), member.clone());

    if resuming {
        let entries = resume.unwrap_or_default();
        let mut applied = 0usize;
        for entry in entries {
            let Some(interrupt_id) = entry.get("interruptId").and_then(Value::as_str) else {
                hub.leave(app_id);
                return error_reply(
                    StatusCode::BAD_REQUEST,
                    "resume entry needs an interruptId.",
                );
            };
            let status = entry.get("status").and_then(Value::as_str);
            if !matches!(status, Some("resolved" | "cancelled")) {
                hub.leave(app_id);
                return error_reply(
                    StatusCode::BAD_REQUEST,
                    "resume entry status must be resolved or cancelled.",
                );
            }
            let waiting = {
                let live = hub.live();
                live.questions.get(interrupt_id).map(|w| w.question.clone())
            };
            let Some(question) = waiting else {
                // An unrecognised interrupt is ignored by the producer.
                continue;
            };
            if question.chat != chat_id {
                hub.leave(app_id);
                return error_reply(
                    StatusCode::BAD_REQUEST,
                    "The interrupt belongs to another thread.",
                );
            }
            let choice = if status == Some("cancelled") {
                None
            } else {
                let Some(choice) = choice_from_payload(&question, entry.get("payload")) else {
                    hub.leave(app_id);
                    return error_reply(
                        StatusCode::BAD_REQUEST,
                        "The resume payload does not match an answer for this interrupt.",
                    );
                };
                Some(choice)
            };
            let call = Call {
                id: 1000 + applied as u32,
                ask: Ask::Decide {
                    question: interrupt_id.to_string(),
                    choice,
                    lang: "en".into(),
                },
            };
            hub.handle(app_id, &device, call, "").await;
            applied += 1;
        }
        let open: Vec<String> = {
            let live = hub.live();
            live.questions
                .values()
                .filter(|w| w.question.chat == chat_id)
                .map(|w| w.question.id.clone())
                .collect()
        };
        if applied == 0 && !open.is_empty() {
            hub.leave(app_id);
            return error_reply(
                StatusCode::BAD_REQUEST,
                "resume does not cover the open interrupts of this thread.",
            );
        }
        if applied > 0 && !open.is_empty() {
            hub.leave(app_id);
            return error_reply(
                StatusCode::BAD_REQUEST,
                "resume must cover every open interrupt of this thread.",
            );
        }
    } else {
        let send_id = send_id_for(run_id);
        let call = Call {
            id: 1,
            ask: Ask::Send {
                id: send_id,
                chat: chat_id.clone(),
                text: prompt,
                files: Vec::new(),
            },
        };
        hub.handle(app_id, &device, call, "").await;
    }

    let seed = if resuming {
        let live = hub.live();
        live.writing
            .values()
            .filter(|m| m.chat == chat_id && matches!(m.author, Author::Agent(_)))
            .max_by_key(|m| m.at)
            .cloned()
    } else {
        None
    };

    let (tx, rx) = mpsc::channel::<String>(256);
    let bridge = Bridge::new(tx.clone(), thread_id, run_id, &chat_id, seed.as_ref());
    let hub_task = hub.clone();
    let agent_ids: Vec<String> = chat.members.clone();
    tokio::spawn(async move {
        let mut bridge = bridge;
        if !emit_to(
            &bridge.tx,
            json!({
                "type": "RUN_STARTED",
                "threadId": bridge.thread_id,
                "runId": bridge.run_id,
                "protocolVersion": PROTOCOL_VERSION
            }),
        )
        .await
        {
            hub_task.leave(app_id);
            return;
        }
        let mut interval =
            tokio::time::interval_at(tokio::time::Instant::now() + KEEP_ALIVE, KEEP_ALIVE);
        let deadline = tokio::time::Instant::now() + RUN_LIMIT;
        loop {
            tokio::select! {
                _ = tx.closed() => break,
                _ = interval.tick() => {
                    if tx.send(": keep-alive\n\n".to_string()).await.is_err() {
                        break;
                    }
                }
                _ = tokio::time::sleep_until(deadline) => {
                    let _ = bridge.finish_error("The agent run timed out.", "timeout").await;
                    break;
                }
                line = lines.recv() => {
                    let Some(line) = line else {
                        let _ = bridge.finish_error("The connection to Smidvi closed.", "closed").await;
                        break;
                    };
                    let Ok(said) = serde_json::from_str::<Said>(&line) else {
                        continue;
                    };
                    match said {
                        Said::Refused { why, .. } => {
                            let detail = match why {
                                Fault::Other(text) => text,
                                other => format!("{other:?}"),
                            };
                            let _ = bridge.finish_error(&detail, "refused").await;
                            break;
                        }
                        Said::Answer { .. } => {}
                        Said::Event(event) => {
                            match event {
                                Event::Message(message) if message.chat == bridge.chat => {
                                    match &message.author {
                                        Author::Agent(id) if agent_ids.contains(id) => {
                                            if message.state == MessageState::Working {
                                                bridge.current = Some(message.id.clone());
                                            } else if bridge.current.as_deref() == Some(message.id.as_str())
                                                || bridge.current.is_none()
                                            {
                                                if !bridge.reconcile(&message).await {
                                                    break;
                                                }
                                                let finished = match message.state {
                                                    MessageState::Done => bridge.finish_success().await,
                                                    MessageState::Stopped => bridge.finish_cancelled().await,
                                                    MessageState::Failed => {
                                                        let why = error_from_parts(&message.parts);
                                                        bridge.finish_error(&why, "agent_error").await
                                                    }
                                                    MessageState::Working => true,
                                                };
                                                let _ = finished;
                                                break;
                                            }
                                        }
                                        _ => {}
                                    }
                                }
                                Event::Part { chat, message, at, part }
                                    if chat == bridge.chat =>
                                {
                                    if bridge.current.is_none() {
                                        bridge.current = Some(message.clone());
                                    }
                                    if bridge.current.as_deref() == Some(message.as_str())
                                        && !bridge.handle_part(&message, at, &part).await
                                    {
                                        break;
                                    }
                                }
                                Event::More { chat, message, at, from, text }
                                    if chat == bridge.chat =>
                                {
                                    if bridge.current.as_deref() == Some(message.as_str())
                                        && !bridge.handle_more(&message, at, from, &text).await
                                    {
                                        break;
                                    }
                                }
                                Event::Question(question)
                                    if question.chat == bridge.chat
                                        && agent_ids.contains(&question.agent) =>
                                {
                                    let _ = bridge.finish_interrupt(&question).await;
                                    break;
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }
        }
        hub_task.leave(app_id);
    });

    let body = stream::unfold(rx, |mut rx| async move {
        rx.recv()
            .await
            .map(|text| (Ok::<Bytes, Infallible>(Bytes::from(text)), rx))
    });
    let mut response = reply(
        StatusCode::OK,
        "text/event-stream; charset=utf-8",
        Body::from_stream(body),
    );
    set(
        &mut response,
        header::CACHE_CONTROL,
        "no-cache, no-transform",
    );
    set(
        &mut response,
        header::HeaderName::from_static("x-accel-buffering"),
        "no",
    );
    response
}

pub fn capabilities(hub: &Hub) -> Reply {
    let agents: Vec<Agent> = db(hub.store.all::<Agent>()).unwrap_or_default();
    let agent = agents
        .iter()
        .find(|a| a.parent.is_none())
        .or_else(|| agents.first());
    let mut identity = json!({
        "name": agent.map(|a| a.name.clone()).unwrap_or_else(|| "Smidvi".into()),
        "type": "smidvi",
        "description": "Smidvi agents exposed over the AG-UI protocol.",
        "version": env!("CARGO_PKG_VERSION"),
        "provider": "Muirvik",
        "documentationUrl": "https://github.com/Muirvik/smidvi"
    });
    if let Some(agent) = agent {
        identity["metadata"] = json!({
            "agentId": agent.id,
            "brain": agent.brain
        });
    }
    let capabilities = json!({
        "identity": identity,
        "transport": {
            "streaming": true,
            "websocket": false,
            "httpBinary": false,
            "pushNotifications": false,
            "resumable": false
        },
        "tools": {
            "supported": true,
            "clientProvided": false
        },
        "state": {
            "snapshots": false,
            "deltas": false,
            "memory": true,
            "persistentState": false
        },
        "multiAgent": {
            "supported": !agents.is_empty(),
            "delegation": true,
            "handoffs": false
        },
        "reasoning": {
            "supported": true,
            "streaming": true,
            "encrypted": false
        },
        "execution": {
            "codeExecution": true,
            "sandboxed": false
        },
        "humanInTheLoop": {
            "supported": true,
            "approvals": true,
            "interventions": false,
            "feedback": false,
            "interrupts": true,
            "approveWithEdits": false
        },
        "custom": {
            "smidvi": {
                "agentIds": agents.iter().map(|a| a.id.clone()).collect::<Vec<_>>(),
                "endpoint": "/ag-ui",
                "chatMapping": "threadId -> derived direct chat, or forwardedProps.chatId"
            }
        }
    });
    json_reply(StatusCode::OK, &capabilities)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thread_ids_map_to_stable_safe_chat_ids() {
        let a = chat_id_for("thread-123");
        let b = chat_id_for("thread-123");
        let c = chat_id_for("thread-456");
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert!(a.starts_with("agui-"));
        assert!(a.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'));
        let id = send_id_for("run/with spaces");
        assert!((8..=64).contains(&id.len()));
        assert!(id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'));
    }

    #[test]
    fn user_text_is_read_from_strings_and_content_parts() {
        assert_eq!(text_of(&json!("hello")), Some("hello".into()));
        assert_eq!(
            text_of(&json!([
                { "type": "text", "text": "one" },
                { "type": "image", "source": { "type": "url", "value": "https://example.test/a.png" } },
                { "type": "text", "text": "two" }
            ])),
            Some("one\ntwo".into())
        );
        assert_eq!(text_of(&json!([{ "type": "image" }])), None);
    }

    #[test]
    fn resume_payloads_map_to_smidvi_choices() {
        let question = Question {
            id: "q1".into(),
            chat: "c1".into(),
            agent: "a1".into(),
            title: "Continue?".into(),
            detail: String::new(),
            choices: vec![
                Choice {
                    id: "yes".into(),
                    name: "Yes".into(),
                    kind: "confirm".into(),
                },
                Choice {
                    id: "no".into(),
                    name: "No".into(),
                    kind: "confirm".into(),
                },
            ],
            kind: QuestionKind::Confirm,
        };
        assert_eq!(
            choice_from_payload(&question, Some(&json!("yes"))),
            Some("yes".into())
        );
        assert_eq!(
            choice_from_payload(&question, Some(&json!({ "choice": "No" }))),
            Some("no".into())
        );
        assert_eq!(
            choice_from_payload(&question, Some(&json!(true))),
            Some("yes".into())
        );
        assert_eq!(choice_from_payload(&question, Some(&json!("maybe"))), None);
    }

    #[test]
    fn random_ids_are_available_for_bridge_sessions() {
        assert!(crate::reply::random(4).len() == 8);
    }
}
