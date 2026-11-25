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
}
