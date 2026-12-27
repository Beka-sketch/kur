//! LLM providers. Bring your own key. Anything OpenAI-compatible works
//! (OpenAI, OpenRouter, DeepSeek, Groq, Together, Ollama, LM Studio), plus Anthropic.

use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::Path;
use std::sync::Mutex;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Msg {
    pub role: String, // "user" | "assistant"
    pub content: String,
}

impl Msg {
    pub fn user(s: impl Into<String>) -> Self {
        Self { role: "user".into(), content: s.into() }
    }
    pub fn assistant(s: impl Into<String>) -> Self {
        Self { role: "assistant".into(), content: s.into() }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProviderConfig {
    /// "openai" (any OpenAI-compatible API) | "anthropic"
    #[serde(default)]
    pub provider: String,
    #[serde(default)]
    pub base_url: String,
    #[serde(default)]
    pub model: String,
    /// Prefer env vars over storing keys in files.
    #[serde(default)]
    pub api_key: String,
    /// Output budget per reply (default 16000). Reasoning models spend part of it thinking;
    /// raise it for them (e.g. 64000 for deepseek-flash).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<u32>,
    /// For reasoning models on OpenAI-compatible APIs: "low" | "medium" | "high".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_effort: Option<String>,
}

impl ProviderConfig {
    /// Resolution order: project `.kur/config.toml`, then env vars
    /// KUR_PROVIDER, KUR_BASE_URL, KUR_MODEL, KUR_API_KEY (or OPENAI_API_KEY / ANTHROPIC_API_KEY).
    pub fn load(project: Option<&Path>) -> Self {
        let mut c: ProviderConfig = project
            .and_then(|p| std::fs::read_to_string(p.join(".kur").join("config.toml")).ok())
            .and_then(|s| toml::from_str(&s).ok())
            .unwrap_or_default();
        let env = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        if let Some(v) = env("KUR_PROVIDER") { c.provider = v; }
        if let Some(v) = env("KUR_BASE_URL") { c.base_url = v; }
        if let Some(v) = env("KUR_MODEL") { c.model = v; }
        if let Some(v) = env("KUR_API_KEY") { c.api_key = v; }
        if let Some(v) = env("KUR_MAX_TOKENS").and_then(|v| v.parse().ok()) { c.max_tokens = Some(v); }
        if let Some(v) = env("KUR_REASONING_EFFORT") { c.reasoning_effort = Some(v); }
        if c.provider.is_empty() {
            c.provider = if env("ANTHROPIC_API_KEY").is_some() && env("OPENAI_API_KEY").is_none() && c.api_key.is_empty() {
                "anthropic".into()
            } else {
                "openai".into()
            };
        }
        if c.api_key.is_empty() {
            c.api_key = match c.provider.as_str() {
                "anthropic" => env("ANTHROPIC_API_KEY"),
                _ => env("OPENAI_API_KEY"),
            }
            .unwrap_or_default();
        }
        if c.base_url.is_empty() {
            c.base_url = match c.provider.as_str() {
                "anthropic" => "https://api.anthropic.com/v1".into(),
                _ => "https://api.openai.com/v1".into(),
            };
        }
        if c.model.is_empty() {
            c.model = match c.provider.as_str() {
                "anthropic" => "claude-sonnet-5-5".into(),
                _ => "gpt-4o-mini".into(),
            };
        }
        c
    }

    pub fn is_local(&self) -> bool {
        self.base_url.contains("localhost") || self.base_url.contains("127.0.0.1")
    }
}

pub enum Provider {
    OpenAi { cfg: ProviderConfig, http: reqwest::Client },
    Anthropic { cfg: ProviderConfig, http: reqwest::Client },
    /// Scripted replies, for tests and offline demos.
    Mock(Mutex<Vec<String>>),
}

impl Provider {
    pub fn from_config(cfg: ProviderConfig) -> Result<Self> {
        if cfg.api_key.is_empty() && !cfg.is_local() {
            bail!(
                "no API key. Set KUR_API_KEY (or OPENAI_API_KEY / ANTHROPIC_API_KEY), \
                 or point KUR_BASE_URL at a local model like http://localhost:11434/v1"
            );
        }
        let http = reqwest::Client::builder().timeout(std::time::Duration::from_secs(600)).build()?;
        Ok(match cfg.provider.as_str() {
            "anthropic" => Provider::Anthropic { cfg, http },
            _ => Provider::OpenAi { cfg, http },
        })
    }

    pub fn mock(replies: Vec<&str>) -> Self {
        Provider::Mock(Mutex::new(replies.into_iter().rev().map(String::from).collect()))
    }

    pub fn describe(&self) -> String {
        match self {
            Provider::OpenAi { cfg, .. } | Provider::Anthropic { cfg, .. } => format!("{} via {}", cfg.model, cfg.base_url),
            Provider::Mock(_) => "mock".into(),
        }
    }

    pub async fn complete(&self, system: &str, messages: &[Msg]) -> Result<String> {
        match self {
            Provider::Mock(q) => q.lock().unwrap().pop().ok_or_else(|| anyhow!("mock provider ran out of replies")),
            Provider::OpenAi { cfg, http } => {
                let mut msgs = vec![json!({"role": "system", "content": system})];
                msgs.extend(messages.iter().map(|m| json!({"role": m.role, "content": m.content})));
                let mut payload = json!({"model": cfg.model, "messages": msgs, "temperature": 0.2, "max_tokens": cfg.max_tokens.unwrap_or(16000)});
                if let Some(e) = &cfg.reasoning_effort {
                    payload["reasoning_effort"] = json!(e);
                }
                let mut req = http.post(format!("{}/chat/completions", cfg.base_url.trim_end_matches('/'))).json(&payload);
                if !cfg.api_key.is_empty() {
                    req = req.bearer_auth(&cfg.api_key);
                }
                let resp = req.send().await.context("LLM request failed")?;
                let status = resp.status();
                let body: serde_json::Value = resp.json().await.context("LLM returned non-JSON")?;
                if !status.is_success() {
                    bail!("LLM error {status}: {}", body["error"]["message"].as_str().unwrap_or(&body.to_string()));
                }
                debug_log(&body);
                let content = body["choices"][0]["message"]["content"].as_str().unwrap_or_default();
                if content.trim().is_empty() && body["choices"][0]["finish_reason"] == "length" {
                    bail!(
                        "the model used its whole output budget ({} tokens) before answering{}. \
                         Raise `max_tokens` in .kur/config.toml (or KUR_MAX_TOKENS){}",
                        cfg.max_tokens.unwrap_or(16000),
                        if body["choices"][0]["message"]["reasoning_content"].is_string() { " (it was still thinking)" } else { "" },
                        if cfg.reasoning_effort.is_none() { ", or set reasoning_effort = \"low\"" } else { "" }
                    );
                }
                body["choices"][0]["message"]["content"]
                    .as_str()
                    .map(String::from)
                    .ok_or_else(|| anyhow!("unexpected LLM response: {body}"))
            }
            Provider::Anthropic { cfg, http } => {
                let resp = http
                    .post(format!("{}/messages", cfg.base_url.trim_end_matches('/')))
                    .header("x-api-key", &cfg.api_key)
                    .header("anthropic-version", "2023-06-01")
                    .json(&json!({
                        "model": cfg.model,
                        "max_tokens": cfg.max_tokens.unwrap_or(16000),
                        "system": system,
                        "messages": messages,
                    }))
                    .send()
                    .await
                    .context("LLM request failed")?;
                let status = resp.status();
                let body: serde_json::Value = resp.json().await.context("LLM returned non-JSON")?;
                if !status.is_success() {
                    bail!("LLM error {status}: {}", body["error"]["message"].as_str().unwrap_or(&body.to_string()));
                }
                debug_log(&body);
                let text: String = body["content"]
                    .as_array()
                    .map(|a| a.iter().filter_map(|b| b["text"].as_str()).collect())
                    .unwrap_or_default();
                if text.is_empty() {
                    bail!("unexpected LLM response: {body}");
                }
                Ok(text)
            }
        }
    }
}

/// Set KUR_LOG=/path/file to append every raw model response (for debugging prompts).
fn debug_log(body: &serde_json::Value) {
    if let Ok(path) = std::env::var("KUR_LOG") {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(f, "===== {}\n{}", crate_now(), serde_json::to_string_pretty(body).unwrap_or_default());
        }
    }
}

fn crate_now() -> String {
    kur_core::now()
}
