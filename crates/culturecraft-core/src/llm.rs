//! Local-first LLM backend for CultureCraft. Ollama today; the
//! `LlmTransport` trait keeps tests offline and leaves room for another backend.
//!
//! Resident-first default: `detect_model` prefers the model that is already
//! loaded (`GET /api/ps`) and falls back to the highest-preference installed
//! model (`GET /api/tags`). It never defaults to `tags[0]`, which would evict
//! the resident model and force a cold reload.
use crate::error::CultureError;
use serde::Serialize;
use serde_json::{json, Value};
use std::time::Duration;

/// Default chat model. Verified present on Goliath alongside the fleet
/// default; override with `CULTURECRAFT_MODEL`.
pub const DEFAULT_MODEL: &str = "gemma4:12b";
/// Default Ollama endpoint. Override with `CULTURECRAFT_OLLAMA_URL`.
pub const DEFAULT_OLLAMA_URL: &str = "http://127.0.0.1:11434";
/// Preferred chat models, highest preference first. All verified installed;
/// the detector picks the first one that is actually present.
pub const MODEL_PREFERENCE: &[&str] = &["gemma4:12b", "gemma4:e4b", "qwen3.8:27b", "llama3.1:8b"];
/// The skill that teaches an agent (or the studio chat) the tool surface.
pub const SKILL_MD: &str = include_str!("../skills/culture-ledger/SKILL.md");

/// One `/api/chat` turn takes seconds on a 12B model; a cold load can take
/// a minute. Five minutes is the outer bound before the model counts as offline.
const CHAT_TIMEOUT: Duration = Duration::from_secs(300);
const QUICK_TIMEOUT: Duration = Duration::from_secs(10);

pub trait LlmTransport {
    fn base_url(&self) -> String;
    /// `POST /api/show` for one model.
    fn show(&self, model: &str) -> Result<Value, CultureError>;
    /// `POST /api/chat`, non-streaming.
    fn chat(&self, body: &Value) -> Result<Value, CultureError>;
    /// `GET /api/version`.
    fn version(&self) -> Result<String, CultureError>;
    /// `GET /api/tags` (installed models).
    fn tags(&self) -> Result<Value, CultureError>;
    /// `GET /api/ps` (loaded models).
    fn ps(&self) -> Result<Value, CultureError>;
}

pub struct OllamaHttp {
    base: String,
    quick: reqwest::blocking::Client,
    slow: reqwest::blocking::Client,
}

impl OllamaHttp {
    /// `CULTURECRAFT_OLLAMA_URL` or the local default.
    pub fn from_env() -> Result<Self, CultureError> {
        let base = std::env::var("CULTURECRAFT_OLLAMA_URL")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| DEFAULT_OLLAMA_URL.to_string());
        Self::new(&base)
    }

    pub fn new(base: &str) -> Result<Self, CultureError> {
        let base = base.trim().trim_end_matches('/').to_string();
        if !(base.starts_with("http://") || base.starts_with("https://")) {
            return Err(CultureError::Validation(format!(
                "ollama url must start with http:// or https://, got '{base}'"
            )));
        }
        let client = |timeout: Duration| {
            reqwest::blocking::Client::builder()
                .connect_timeout(QUICK_TIMEOUT)
                .timeout(timeout)
                .build()
                .map_err(|e| CultureError::Offline(format!("http client: {e}")))
        };
        Ok(Self {
            quick: client(QUICK_TIMEOUT)?,
            slow: client(CHAT_TIMEOUT)?,
            base,
        })
    }

    fn finish(
        url: &str,
        sent: Result<reqwest::blocking::Response, reqwest::Error>,
    ) -> Result<Value, CultureError> {
        let resp = sent.map_err(|e| {
            if e.is_timeout() {
                CultureError::Offline(format!("ollama timed out at {url}: {e}"))
            } else {
                CultureError::Offline(format!("ollama unreachable at {url}: {e}"))
            }
        })?;
        let status = resp.status();
        let text = resp
            .text()
            .map_err(|e| CultureError::Protocol(format!("ollama read failed: {e}")))?;
        if !status.is_success() {
            let reason = serde_json::from_str::<Value>(&text)
                .ok()
                .and_then(|v| v.get("error").and_then(Value::as_str).map(str::to_string))
                .unwrap_or_else(|| text.chars().take(300).collect());
            return Err(if status.as_u16() == 404 {
                CultureError::Model(format!("ollama {status}: {reason}"))
            } else {
                CultureError::Protocol(format!("ollama {status}: {reason}"))
            });
        }
        serde_json::from_str(&text)
            .map_err(|e| CultureError::Protocol(format!("ollama sent invalid json: {e}")))
    }
}

impl LlmTransport for OllamaHttp {
    fn base_url(&self) -> String {
        self.base.clone()
    }

    fn show(&self, model: &str) -> Result<Value, CultureError> {
        let url = format!("{}/api/show", self.base);
        let sent = self
            .quick
            .post(&url)
            .json(&json!({ "model": model }))
            .send();
        Self::finish(&url, sent)
    }

    fn chat(&self, body: &Value) -> Result<Value, CultureError> {
        let url = format!("{}/api/chat", self.base);
        let sent = self.slow.post(&url).json(body).send();
        Self::finish(&url, sent)
    }

    fn version(&self) -> Result<String, CultureError> {
        let url = format!("{}/api/version", self.base);
        let sent = self.quick.get(&url).send();
        let v = Self::finish(&url, sent)?;
        v.get("version")
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| CultureError::Protocol("ollama /api/version has no version".into()))
    }

    fn tags(&self) -> Result<Value, CultureError> {
        let url = format!("{}/api/tags", self.base);
        let sent = self.quick.get(&url).send();
        Self::finish(&url, sent)
    }

    fn ps(&self) -> Result<Value, CultureError> {
        let url = format!("{}/api/ps", self.base);
        let sent = self.quick.get(&url).send();
        Self::finish(&url, sent)
    }
}

/// Effective LLM configuration: endpoint plus model name.
#[derive(Debug, Clone)]
pub struct LlmConfig {
    pub url: String,
    pub model: String,
}

impl LlmConfig {
    /// `CULTURECRAFT_OLLAMA_URL` / `CULTURECRAFT_MODEL`, else local defaults.
    /// The model is only a wish until `detect_model` confirms it is present.
    pub fn from_env() -> Self {
        let url = std::env::var("CULTURECRAFT_OLLAMA_URL")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| DEFAULT_OLLAMA_URL.to_string());
        let model = std::env::var("CULTURECRAFT_MODEL")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| DEFAULT_MODEL.to_string());
        Self { url, model }
    }
}

/// Backend probe result. `reachable` is false when Ollama is down; every
/// failure carries a typed message, never a canned answer.
#[derive(Debug, Clone, Serialize)]
pub struct LlmStatus {
    pub url: String,
    pub model: String,
    pub reachable: bool,
    pub version: Option<String>,
    pub resident: bool,
    pub detail: String,
}

fn model_names(doc: &Value) -> Vec<String> {
    doc.get("models")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|m| m.get("name").and_then(Value::as_str).map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// Resident-first model resolution: the running model wins; otherwise the
/// highest-preference installed model; otherwise an honest error.
pub fn detect_model(t: &dyn LlmTransport, wanted: &str) -> Result<String, CultureError> {
    let running = t.ps().map(|v| model_names(&v)).unwrap_or_default();
    if !running.is_empty() {
        if running.iter().any(|n| n == wanted) {
            return Ok(wanted.to_string());
        }
        if let Some(first) = running.into_iter().next() {
            return Ok(first);
        }
    }
    let installed = model_names(&t.tags()?);
    if installed.iter().any(|n| n == wanted) {
        return Ok(wanted.to_string());
    }
    for pref in MODEL_PREFERENCE {
        if installed.iter().any(|n| n == *pref) {
            return Ok((*pref).to_string());
        }
    }
    Err(CultureError::Model(format!(
        "no preferred chat model installed (wanted '{wanted}'); install one of: {}",
        MODEL_PREFERENCE.join(", ")
    )))
}

/// Probe the backend for the settings UI and `llm_status`.
pub fn status(t: &dyn LlmTransport, wanted: &str) -> LlmStatus {
    let url = t.base_url();
    let version = t.version().ok();
    let reachable = version.is_some();
    if !reachable {
        return LlmStatus {
            url,
            model: wanted.to_string(),
            reachable: false,
            version: None,
            resident: false,
            detail: "backend offline: start Ollama so the chat can answer".to_string(),
        };
    }
    match detect_model(t, wanted) {
        Ok(model) => {
            let running = t.ps().map(|v| model_names(&v)).unwrap_or_default();
            LlmStatus {
                url,
                resident: running.iter().any(|n| n == &model),
                model,
                reachable: true,
                version,
                detail: "backend ready".to_string(),
            }
        }
        Err(e) => LlmStatus {
            url,
            model: wanted.to_string(),
            reachable: true,
            version,
            resident: false,
            detail: e.to_string(),
        },
    }
}

/// One non-streaming chat turn. History is `[(role, content)]` with roles
/// `user` and `assistant`; the system prompt is prepended, never stored.
pub fn chat_once(
    t: &dyn LlmTransport,
    model: &str,
    system: &str,
    history: &[(String, String)],
    user: &str,
) -> Result<String, CultureError> {
    #[derive(Serialize)]
    struct Msg<'a> {
        role: &'a str,
        content: &'a str,
    }
    let mut messages = Vec::with_capacity(history.len() + 2);
    messages.push(Msg {
        role: "system",
        content: system,
    });
    for (role, content) in history {
        let role = if role == "assistant" {
            "assistant"
        } else {
            "user"
        };
        messages.push(Msg { role, content });
    }
    messages.push(Msg {
        role: "user",
        content: user,
    });
    let body = json!({ "model": model, "messages": messages, "stream": false });
    let v = t.chat(&body)?;
    v.get("message")
        .and_then(|m| m.get("content"))
        .and_then(Value::as_str)
        .map(str::to_string)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| {
            CultureError::Protocol("ollama /api/chat returned no message content".into())
        })
}

/// One tool call the model requested.
#[derive(Debug, Clone)]
pub struct ToolCall {
    pub name: String,
    pub arguments: Value,
}

fn parse_tool_calls(v: &Value) -> Vec<ToolCall> {
    v.get("message")
        .and_then(|m| m.get("tool_calls"))
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|c| {
                    let f = c.get("function")?;
                    let name = f.get("name").and_then(Value::as_str)?.to_string();
                    let arguments = match f.get("arguments") {
                        Some(Value::String(s)) => serde_json::from_str(s).unwrap_or(Value::Null),
                        Some(other) => other.clone(),
                        None => Value::Null,
                    };
                    Some(ToolCall { name, arguments })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn message_text(v: &Value) -> String {
    v.get("message")
        .and_then(|m| m.get("content"))
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_default()
}

/// Agentic chat loop: the model may call tools (same surface as the MCP
/// server) and sees each result before answering. `exec` runs one tool call
/// and returns its result text. Stops after `max_rounds` tool rounds and
/// returns the final answer plus the number of tool rounds used.
pub fn chat_with_tools(
    t: &dyn LlmTransport,
    model: &str,
    system: &str,
    history: &[(String, String)],
    user: &str,
    exec: &mut dyn FnMut(&str, &Value) -> Result<String, String>,
    max_rounds: usize,
) -> Result<(String, usize), CultureError> {
    let mut messages: Vec<Value> = Vec::new();
    messages.push(json!({ "role": "system", "content": system }));
    for (role, content) in history {
        let role = if role == "assistant" {
            "assistant"
        } else {
            "user"
        };
        messages.push(json!({ "role": role, "content": content }));
    }
    messages.push(json!({ "role": "user", "content": user }));
    let mut rounds = 0;
    loop {
        let body = json!({
            "model": model,
            "messages": messages,
            "tools": tool_definitions(),
            "stream": false,
        });
        let v = t.chat(&body)?;
        let calls = parse_tool_calls(&v);
        if calls.is_empty() {
            let text = message_text(&v);
            if text.trim().is_empty() {
                return Err(CultureError::Protocol(
                    "ollama /api/chat returned no message content".into(),
                ));
            }
            return Ok((text, rounds));
        }
        if rounds >= max_rounds {
            let text = message_text(&v);
            let text = if text.trim().is_empty() {
                format!(
                    "I used {rounds} tool rounds without a final answer; the last results are above."
                )
            } else {
                text
            };
            return Ok((text, rounds));
        }
        rounds += 1;
        messages.push(json!({
            "role": "assistant",
            "content": message_text(&v),
            "tool_calls": v.get("message").and_then(|m| m.get("tool_calls")).cloned().unwrap_or(Value::Null),
        }));
        for call in calls {
            let result = exec(&call.name, &call.arguments).unwrap_or_else(|e| e);
            messages.push(json!({ "role": "tool", "content": result }));
        }
    }
}

/// Tool definitions sent with every agentic chat request. Same surface as
/// `tools/list` on the MCP server; the server builds its list from here.
pub fn tool_definitions() -> Value {
    json!([
        { "type": "function", "function": { "name": "culture_status", "description": "Get CultureCraft engine status, catalog counts, and current ledger day.", "parameters": { "type": "object", "properties": {} } } },
        { "type": "function", "function": { "name": "culture_stats", "description": "Show catalog statistics: counts per venue and work kind, seen exhibition totals, average rating.", "parameters": { "type": "object", "properties": {} } } },
        { "type": "function", "function": { "name": "list_visits", "description": "List recorded visits, optionally filtered by venue id or tag.", "parameters": { "type": "object", "properties": { "venue": { "type": "string" }, "tag": { "type": "string" } } } } },
        { "type": "function", "function": { "name": "log_visit", "description": "Log a venue visit with title, rating 0-5, notes, and tags.", "parameters": { "type": "object", "properties": { "venue_id": { "type": "string" }, "title": { "type": "string" }, "day": { "type": "integer" }, "rating": { "type": "integer" }, "notes": { "type": "string" }, "tags": { "type": "array", "items": { "type": "string" } } }, "required": ["venue_id", "title"] } } },
        { "type": "function", "function": { "name": "rate_work", "description": "Rate a catalog work 0 (unrated) to 5.", "parameters": { "type": "object", "properties": { "artwork_id": { "type": "string" }, "rating": { "type": "integer" } }, "required": ["artwork_id", "rating"] } } },
        { "type": "function", "function": { "name": "add_note", "description": "Append a critique note to a recorded visit.", "parameters": { "type": "object", "properties": { "visit_id": { "type": "string" }, "text": { "type": "string" } }, "required": ["visit_id", "text"] } } },
        { "type": "function", "function": { "name": "checklist_status", "description": "Show seen-vs-total checklist for an exhibition.", "parameters": { "type": "object", "properties": { "exhibition_id": { "type": "string" } }, "required": ["exhibition_id"] } } },
        { "type": "function", "function": { "name": "mark_seen", "description": "Mark an exhibition item seen or unseen.", "parameters": { "type": "object", "properties": { "exhibition_id": { "type": "string" }, "artwork_id": { "type": "string" } }, "required": ["exhibition_id", "artwork_id"] } } },
        { "type": "function", "function": { "name": "quiz_due", "description": "Pick due review cards for the daily 2-minute quiz.", "parameters": { "type": "object", "properties": { "count": { "type": "integer" } } } } },
        { "type": "function", "function": { "name": "grade_card", "description": "Record a grade 1-4 for a review card and reschedule it.", "parameters": { "type": "object", "properties": { "card_id": { "type": "string" }, "grade": { "type": "integer" } }, "required": ["card_id", "grade"] } } },
        { "type": "function", "function": { "name": "move_pin", "description": "Move a floor-map pin for an artwork.", "parameters": { "type": "object", "properties": { "artwork_id": { "type": "string" }, "x": { "type": "number" }, "y": { "type": "number" }, "map_id": { "type": "string" } }, "required": ["artwork_id", "x", "y"] } } },
        { "type": "function", "function": { "name": "search_works", "description": "Search catalog works by title or creator.", "parameters": { "type": "object", "properties": { "query": { "type": "string" } }, "required": ["query"] } } },
        { "type": "function", "function": { "name": "list_venues", "description": "List all known venues.", "parameters": { "type": "object", "properties": {} } } },
        { "type": "function", "function": { "name": "list_exhibitions", "description": "List all exhibitions with seen-vs-total progress.", "parameters": { "type": "object", "properties": {} } } },
        { "type": "function", "function": { "name": "export_ledger", "description": "Export the whole ledger as one JSON document.", "parameters": { "type": "object", "properties": {} } } },
        { "type": "function", "function": { "name": "llm_status", "description": "Probe the Ollama backend.", "parameters": { "type": "object", "properties": {} } } },
        { "type": "function", "function": { "name": "clear_samples", "description": "Delete the seeded sample visits and reset checklist seen flags. Ask for confirmation first.", "parameters": { "type": "object", "properties": {} } } },
        { "type": "function", "function": { "name": "ensure_venues", "description": "Backfill seeded venues missing from an older database. Idempotent.", "parameters": { "type": "object", "properties": {} } } }
    ])
}

/// MCP `tools/list` entry shape derived from one definition.
fn tool_list_entry(def: &Value) -> Value {
    json!({
        "name": def.get("function").and_then(|f| f.get("name")).cloned().unwrap_or(Value::Null),
        "description": def.get("function").and_then(|f| f.get("description")).cloned().unwrap_or(Value::Null),
        "inputSchema": def.get("function").and_then(|f| f.get("parameters")).cloned().unwrap_or(json!({ "type": "object", "properties": {} })),
    })
}

/// The MCP server builds `tools/list` from here: one surface, no drift.
pub fn mcp_tools_schema() -> Value {
    Value::Array(
        tool_definitions()
            .as_array()
            .map(|arr| arr.iter().map(tool_list_entry).collect())
            .unwrap_or_default(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake {
        running: Vec<String>,
        installed: Vec<String>,
        answer: String,
    }

    impl LlmTransport for Fake {
        fn base_url(&self) -> String {
            "http://127.0.0.1:11434".to_string()
        }
        fn show(&self, _model: &str) -> Result<Value, CultureError> {
            Ok(json!({}))
        }
        fn chat(&self, _body: &Value) -> Result<Value, CultureError> {
            Ok(json!({ "message": { "content": self.answer.clone() } }))
        }
        fn version(&self) -> Result<String, CultureError> {
            Ok("0.0-test".to_string())
        }
        fn tags(&self) -> Result<Value, CultureError> {
            Ok(
                json!({ "models": self.installed.iter().map(|n| json!({ "name": n })).collect::<Vec<_>>() }),
            )
        }
        fn ps(&self) -> Result<Value, CultureError> {
            Ok(
                json!({ "models": self.running.iter().map(|n| json!({ "name": n })).collect::<Vec<_>>() }),
            )
        }
    }

    #[test]
    fn detect_prefers_running_model_over_wanted() {
        let t = Fake {
            running: vec!["qwen3.8:27b".to_string()],
            installed: vec!["gemma4:12b".to_string(), "qwen3.8:27b".to_string()],
            answer: String::new(),
        };
        assert_eq!(
            detect_model(&t, "gemma4:12b").unwrap_or_default(),
            "qwen3.8:27b"
        );
    }

    #[test]
    fn detect_falls_back_to_wanted_when_installed() {
        let t = Fake {
            running: vec![],
            installed: vec!["gemma4:12b".to_string()],
            answer: String::new(),
        };
        assert_eq!(
            detect_model(&t, "gemma4:12b").unwrap_or_default(),
            "gemma4:12b"
        );
    }

    #[test]
    fn detect_errors_honestly_when_nothing_matches() {
        let t = Fake {
            running: vec![],
            installed: vec!["llama3.2:3b".to_string()],
            answer: String::new(),
        };
        assert!(detect_model(&t, "gemma4:12b").is_err());
    }

    #[test]
    fn chat_once_returns_model_text() {
        let t = Fake {
            running: vec![],
            installed: vec![],
            answer: "Visit the KHM on Sunday.".to_string(),
        };
        let out = chat_once(&t, "gemma4:12b", "sys", &[], "plan?").unwrap_or_default();
        assert_eq!(out, "Visit the KHM on Sunday.");
    }

    struct Scripted {
        calls: std::cell::RefCell<usize>,
    }

    impl LlmTransport for Scripted {
        fn base_url(&self) -> String {
            "http://127.0.0.1:11434".to_string()
        }
        fn show(&self, _model: &str) -> Result<Value, CultureError> {
            Ok(json!({}))
        }
        fn chat(&self, _body: &Value) -> Result<Value, CultureError> {
            let mut n = self.calls.borrow_mut();
            *n += 1;
            if *n == 1 {
                Ok(json!({ "message": {
                    "content": "",
                    "tool_calls": [{ "function": { "name": "list_venues", "arguments": {} } }],
                } }))
            } else {
                Ok(json!({ "message": { "content": "You track khm and albertina." } }))
            }
        }
        fn version(&self) -> Result<String, CultureError> {
            Ok("0.0-test".to_string())
        }
        fn tags(&self) -> Result<Value, CultureError> {
            Ok(json!({ "models": [] }))
        }
        fn ps(&self) -> Result<Value, CultureError> {
            Ok(json!({ "models": [] }))
        }
    }

    #[test]
    fn chat_with_tools_runs_one_tool_round_then_answers() {
        let t = Scripted {
            calls: std::cell::RefCell::new(0),
        };
        let mut seen = Vec::new();
        let mut exec = |name: &str, _args: &Value| -> Result<String, String> {
            seen.push(name.to_string());
            Ok("venues: khm, albertina".to_string())
        };
        let (answer, rounds) =
            chat_with_tools(&t, "gemma4:12b", "sys", &[], "venues?", &mut exec, 8)
                .unwrap_or_default();
        assert_eq!(rounds, 1);
        assert_eq!(seen, vec!["list_venues".to_string()]);
        assert!(answer.contains("khm"));
    }

    #[test]
    fn tool_definitions_cover_the_catalog_reads() {
        let names: Vec<String> = tool_definitions()
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|d| {
                        d.get("function")
                            .and_then(|f| f.get("name"))
                            .and_then(Value::as_str)
                            .map(str::to_string)
                    })
                    .collect()
            })
            .unwrap_or_default();
        for needed in [
            "list_venues",
            "search_works",
            "quiz_due",
            "list_exhibitions",
        ] {
            assert!(names.iter().any(|n| n == needed), "missing {needed}");
        }
    }
}
