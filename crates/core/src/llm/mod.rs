//! One interface for every model provider.
//!
//! `genai` already speaks the native protocol of OpenAI, Anthropic, Gemini,
//! DeepSeek, Ollama and OpenCode Go, plus any OpenAI-compatible endpoint. The
//! engine only knows [`LlmClient`], so swapping providers never touches the
//! journal code. A deterministic [`mock::MockLlm`] keeps the whole pipeline
//! runnable offline (CI, demos, the Rune UI without keys).

pub mod genai_provider;
mod go;
pub mod mock;
mod responses;
pub use responses::slava_client;
mod zen;

use std::sync::Arc;

use async_trait::async_trait;
use serde_json::Value;

use crate::config::Config;
use crate::error::{CoreError, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LlmKind {
    Cards,
    TextPass,
    Recap,
}

#[derive(Debug, Clone)]
pub struct LlmRequest {
    pub jpeg: Option<Vec<u8>>,
    pub kind: LlmKind,
    pub system: String,
    pub user: String,
    /// Simplified JSON schema; providers that support structured output get it natively.
    pub schema: Option<Value>,
    pub schema_name: String,
    pub temperature: f64,
    pub max_tokens: u32,
    pub timeout_secs: u64,
}

impl LlmRequest {
    pub fn cards(system: String, user: String, schema: Value) -> Self {
        Self {
            kind: LlmKind::Cards,
            jpeg: None,
            system,
            user,
            schema: Some(schema),
            schema_name: "journal_cards".into(),
            temperature: 0.2,
            // Reasoning tokens count against the output budget on reasoning
            // models. 4096 was enough for the JSON but not always for the
            // reasoning that precedes it, which produced empty answers.
            max_tokens: 8192,
            timeout_secs: 120,
        }
    }

    pub fn recap(system: String, user: String, schema: Value) -> Self {
        Self {
            kind: LlmKind::Recap,
            schema_name: "journal_recap".into(),
            ..Self::cards(system, user, schema)
        }
    }

    pub fn text_pass(system: String, user: String) -> Self {
        Self {
            kind: LlmKind::TextPass,
            jpeg: None,
            system,
            user,
            schema: None,
            schema_name: "activity_text".into(),
            temperature: 0.3,
            max_tokens: 2048,
            timeout_secs: 90,
        }
    }
}

#[derive(Debug, Clone)]
pub struct LlmResponse {
    pub text: String,
    pub model: String,
    pub latency_ms: u64,
}

#[async_trait]
pub trait LlmClient: Send + Sync {
    async fn complete(&self, req: LlmRequest) -> Result<LlmResponse>;
    fn model(&self) -> &str;
    /// False when credentials are missing; the UI shows this as diagnostics.
    fn ready(&self) -> bool;
}

#[derive(Debug)]
pub struct UnavailableLlm {
    model: String,
    reason: String,
}

#[async_trait]
impl LlmClient for UnavailableLlm {
    async fn complete(&self, _req: LlmRequest) -> Result<LlmResponse> {
        Err(CoreError::Llm(self.reason.clone()))
    }
    fn model(&self) -> &str {
        &self.model
    }
    fn ready(&self) -> bool {
        false
    }
}

/// Builds the provider described by the config.
pub fn build(config: &Config) -> Arc<dyn LlmClient> {
    match config.llm.provider.as_str() {
        "mock" => Arc::new(mock::MockLlm::new("mock")),
        "zen" => Arc::new(zen::Zen::new(config.model())),
        "slava" | "responses" => responses::build(config),
        "go" => {
            let mut cfg = config.clone();
            cfg.llm.api_key_env = Some("OPENCODE_GO_API_KEY".into());
            let id = config.model().trim().trim_start_matches("opencode_go::");
            if matches!(
                id,
                "best-free" | "vision-free" | "text-free" | "subq-savant-1.4-free"
            ) {
                return Arc::new(go::FreeGo::new(id, cfg.api_key()));
            }
            if id.is_empty()
                || !id
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.'))
            {
                return Arc::new(UnavailableLlm {
                    model: id.into(),
                    reason: "Неверная модель Go".into(),
                });
            }
            cfg.journal.model.clear();
            cfg.llm.model = format!("opencode_go::{id}");
            cfg.llm.provider = "genai".into();
            cfg.llm.base_url = Some("https://opencode.ai/inference/go/openai/v1/".into());
            build(&cfg)
        }
        "none" | "off" => Arc::new(UnavailableLlm {
            model: config.model().to_string(),
            reason: "LLM provider disabled in config".into(),
        }),
        "genai" => match genai_provider::GenaiLlm::from_config(config) {
            Ok(llm) => Arc::new(llm),
            Err(err) => Arc::new(UnavailableLlm {
                model: config.model().to_string(),
                reason: format!("provider not ready: {err}"),
            }),
        },
        _ => Arc::new(UnavailableLlm {
            model: config.model().into(),
            reason: "Неизвестный провайдер".into(),
        }),
    }
}

/// Lists models for a provider namespace such as `opencode_go`.
pub async fn list_models(namespace: &str) -> Result<Vec<String>> {
    genai_provider::list_models(namespace).await
}
