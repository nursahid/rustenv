//! Abstraksi provider LLM lokal (Ollama & llama.cpp `llama-server`).
//!
//! Kedua server menyediakan endpoint kompatibel OpenAI `/v1/chat/completions`
//! lengkap dengan *tool calling*, sehingga satu klien ringan berbasis `reqwest`
//! cukup untuk keduanya tanpa lapisan abstraksi tambahan.

pub mod agent_runner;

use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::config::{LlmConfig, Provider};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ChatMessage {
    pub role: String,
    #[serde(default)]
    pub content: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Vec<ToolCall>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

impl ChatMessage {
    pub fn system(text: impl Into<String>) -> Self {
        Self::plain("system", text)
    }
    pub fn user(text: impl Into<String>) -> Self {
        Self::plain("user", text)
    }
    pub fn assistant(text: impl Into<String>) -> Self {
        Self::plain("assistant", text)
    }
    pub fn tool(call_id: &str, name: &str, text: impl Into<String>) -> Self {
        Self {
            role: "tool".into(),
            content: Some(text.into()),
            tool_calls: None,
            tool_call_id: Some(call_id.into()),
            name: Some(name.into()),
        }
    }
    fn plain(role: &str, text: impl Into<String>) -> Self {
        Self {
            role: role.into(),
            content: Some(text.into()),
            tool_calls: None,
            tool_call_id: None,
            name: None,
        }
    }
    pub fn text(&self) -> &str {
        self.content.as_deref().unwrap_or("")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ToolCall {
    #[serde(default)]
    pub id: String,
    #[serde(rename = "type", default = "function_type")]
    pub kind: String,
    pub function: FunctionCall,
}

fn function_type() -> String {
    "function".into()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FunctionCall {
    pub name: String,
    /// OpenAI mengirim argumen sebagai string JSON; sebagian server mengirim objek.
    #[serde(default)]
    pub arguments: Value,
}

impl FunctionCall {
    /// Argumen tool sebagai objek JSON, apa pun format kirimannya.
    pub fn parsed_arguments(&self) -> Result<Value> {
        match &self.arguments {
            Value::String(s) if s.trim().is_empty() => Ok(json!({})),
            Value::String(s) => serde_json::from_str(s)
                .with_context(|| format!("argumen tool '{}' bukan JSON valid: {s}", self.name)),
            Value::Null => Ok(json!({})),
            other => Ok(other.clone()),
        }
    }
}

/// Definisi tool dalam format OpenAI `tools: [{type: function, function: {...}}]`.
#[derive(Debug, Clone, Serialize)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    pub parameters: Value,
}

impl ToolSpec {
    fn to_openai(&self) -> Value {
        json!({
            "type": "function",
            "function": {
                "name": self.name,
                "description": self.description,
                "parameters": self.parameters,
            }
        })
    }
}

#[derive(Debug, Clone, Default)]
pub struct ChatOptions {
    pub model: String,
    pub temperature: Option<f32>,
    pub max_tokens: Option<u32>,
    pub json_output: bool,
}

#[derive(Clone)]
pub struct LlmClient {
    http: reqwest::Client,
    cfg: LlmConfig,
}

impl LlmClient {
    pub fn new(cfg: LlmConfig) -> Result<Self> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(cfg.timeout_secs))
            .connect_timeout(Duration::from_secs(10))
            .build()?;
        Ok(Self { http, cfg })
    }

    pub fn config(&self) -> &LlmConfig {
        &self.cfg
    }

    pub async fn chat(
        &self,
        messages: &[ChatMessage],
        tools: &[ToolSpec],
        opts: &ChatOptions,
    ) -> Result<ChatMessage> {
        let mut body = json!({
            "model": opts.model,
            "messages": messages,
            "stream": false,
        });
        if !tools.is_empty() {
            body["tools"] = Value::Array(tools.iter().map(ToolSpec::to_openai).collect());
        }
        if let Some(t) = opts.temperature {
            body["temperature"] = json!(t);
        }
        if let Some(m) = opts.max_tokens.or(self.cfg.max_tokens) {
            body["max_tokens"] = json!(m);
        }
        if opts.json_output {
            body["response_format"] = json!({"type": "json_object"});
        }

        let url = self.cfg.chat_url();
        let resp = self
            .http
            .post(&url)
            .json(&body)
            .send()
            .await
            .with_context(|| {
                format!("tidak dapat terhubung ke LLM di {url} — apakah server sudah berjalan?")
            })?;
        let status = resp.status();
        let text = resp.text().await.context("gagal membaca respons LLM")?;
        if !status.is_success() {
            bail!("LLM mengembalikan HTTP {status}: {}", truncate(&text, 800));
        }
        let parsed: Value = serde_json::from_str(&text)
            .with_context(|| format!("respons LLM bukan JSON: {}", truncate(&text, 400)))?;
        let message = parsed
            .pointer("/choices/0/message")
            .cloned()
            .ok_or_else(|| {
                anyhow!(
                    "respons LLM tanpa choices[0].message: {}",
                    truncate(&text, 400)
                )
            })?;
        let mut msg: ChatMessage =
            serde_json::from_value(message).context("format message LLM tidak dikenali")?;
        // Beberapa server mengosongkan id tool call; buat id agar pesan tool dapat dirujuk.
        if let Some(calls) = msg.tool_calls.as_mut() {
            for (i, c) in calls.iter_mut().enumerate() {
                if c.id.is_empty() {
                    c.id = format!("call_{i}_{}", uuid::Uuid::new_v4().simple());
                }
            }
            if calls.is_empty() {
                msg.tool_calls = None;
            }
        }
        Ok(msg)
    }

    /// Mengecek apakah server LLM dapat dihubungi dan model tersedia.
    pub async fn health(&self) -> Result<String> {
        let base = self.cfg.resolved_base_url();
        let base = base.trim_end_matches("/v1");
        match self.cfg.provider {
            Provider::Ollama => {
                let v: Value = self.get_json(&format!("{base}/api/tags")).await?;
                let models: Vec<String> = v["models"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|m| m["name"].as_str().map(String::from))
                            .collect()
                    })
                    .unwrap_or_default();
                let has = models.iter().any(|m| {
                    m == &self.cfg.model || m.starts_with(&format!("{}:", self.cfg.model))
                });
                if has {
                    Ok(format!("Ollama OK, model '{}' tersedia", self.cfg.model))
                } else {
                    bail!(
                        "Ollama aktif, tetapi model '{}' belum di-pull. Jalankan: ollama pull {} (tersedia: {})",
                        self.cfg.model,
                        self.cfg.model,
                        models.join(", ")
                    )
                }
            }
            Provider::Llamacpp => {
                let v: Value = self.get_json(&format!("{base}/health")).await?;
                Ok(format!(
                    "llama-server OK ({})",
                    v["status"].as_str().unwrap_or("ok")
                ))
            }
            Provider::Openai => {
                self.get_json(&format!("{base}/v1/models")).await?;
                Ok("endpoint OpenAI-compatible OK".into())
            }
        }
    }

    async fn get_json(&self, url: &str) -> Result<Value> {
        let resp = self
            .http
            .get(url)
            .timeout(Duration::from_secs(10))
            .send()
            .await
            .with_context(|| format!("tidak dapat terhubung ke {url}"))?;
        let status = resp.status();
        if !status.is_success() {
            bail!("{url} mengembalikan HTTP {status}");
        }
        Ok(resp.json().await?)
    }
}

pub fn truncate(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    let cut: String = s.chars().take(max_chars).collect();
    format!("{cut}… [dipotong, total {} karakter]", s.chars().count())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_string_and_object_arguments() {
        let a = FunctionCall {
            name: "x".into(),
            arguments: json!("{\"p\":1}"),
        };
        assert_eq!(a.parsed_arguments().unwrap(), json!({"p": 1}));
        let b = FunctionCall {
            name: "x".into(),
            arguments: json!({"p": 2}),
        };
        assert_eq!(b.parsed_arguments().unwrap(), json!({"p": 2}));
        let c = FunctionCall {
            name: "x".into(),
            arguments: json!(""),
        };
        assert_eq!(c.parsed_arguments().unwrap(), json!({}));
    }

    #[test]
    fn truncate_is_char_safe() {
        assert_eq!(truncate("halo", 10), "halo");
        assert!(truncate("ééééé", 2).starts_with("éé…"));
    }
}
