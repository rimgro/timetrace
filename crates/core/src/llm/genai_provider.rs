//! `genai`-backed provider: every supported vendor through one client.

use std::time::Instant;

use async_trait::async_trait;
use genai::adapter::AdapterKind;
use genai::chat::{ChatMessage, ChatOptions, ChatRequest, ChatResponseFormat, JsonSpec};
use genai::resolver::{AuthData, Endpoint, ServiceTargetResolver};
use genai::{Client, Headers, ServiceTarget};

use super::{LlmClient, LlmRequest, LlmResponse};
use crate::config::Config;
use crate::error::{CoreError, Result};

pub struct GenaiLlm {
    client: Client,
    model: String,
    ready: bool,
    detail: String,
    /// OpenCode Go routes requests by session. Without this header the gateway
    /// rejects otherwise valid chat calls (`MissingSessionID`).
    session_id: Option<String>,
}

impl GenaiLlm {
    pub fn from_config(config: &Config) -> std::result::Result<Self, String> {
        let model = config.model().trim().to_string();
        if model.is_empty() {
            return Err("empty model name".into());
        }
        let namespace = model.split("::").next().unwrap_or("");
        let key = config.api_key();
        let needs_key = needs_key(namespace);
        if needs_key && key.is_none() {
            return Err(format!(
                "missing API key: set {} (model {model})",
                config.key_env().unwrap_or("the provider's *_API_KEY")
            ));
        }

        let builder = Client::builder();
        let builder = if let Some(base) = config.llm.base_url.clone() {
            let auth = key
                .clone()
                .map(AuthData::from_single)
                .unwrap_or(AuthData::None);
            let resolver = ServiceTargetResolver::from_resolver_fn(
                move |target: ServiceTarget| -> std::result::Result<ServiceTarget, genai::resolver::Error> {
                    Ok(ServiceTarget {
                        endpoint: Endpoint::from_owned(base.clone()),
                        auth: auth.clone(),
                        model: target.model,
                    })
                },
            );
            builder.with_service_target_resolver(resolver)
        } else {
            builder
        };
        let client = builder.build().map_err(|e| e.to_string())?;
        let session_id = (namespace == "opencode_go" || namespace == "opencode")
            .then(|| uuid::Uuid::now_v7().to_string());
        Ok(Self {
            client,
            model,
            ready: true,
            detail: String::new(),
            session_id,
        })
    }

    pub fn detail(&self) -> &str {
        &self.detail
    }
}

fn needs_key(namespace: &str) -> bool {
    !matches!(namespace, "ollama" | "omlx" | "llamacpp" | "llm")
}

#[async_trait]
impl LlmClient for GenaiLlm {
    fn model(&self) -> &str {
        &self.model
    }

    fn ready(&self) -> bool {
        self.ready
    }

    async fn complete(&self, req: LlmRequest) -> Result<LlmResponse> {
        let started = Instant::now();
        use base64::Engine;
        use genai::chat::ContentPart;
        let mut parts = vec![ContentPart::from_text(req.user)];
        if let Some(bytes) = req.jpeg {
            parts.push(ContentPart::from_binary_base64(
                "image/jpeg",
                base64::engine::general_purpose::STANDARD.encode(bytes),
                None,
            ));
        }
        let chat_req = ChatRequest::new(vec![
            ChatMessage::system(req.system.clone()),
            ChatMessage::user(parts),
        ]);
        let mut options = ChatOptions::default()
            .with_temperature(req.temperature)
            .with_max_tokens(req.max_tokens);
        if let Some(session) = &self.session_id {
            options =
                options.with_extra_headers(Headers::from(("x-opencode-session", session.as_str())));
        }
        if let Some(schema) = req.schema.clone() {
            let spec = JsonSpec::new(sanitize_name(&req.schema_name), schema)
                .with_description("Structured journal output");
            options = options.with_response_format(ChatResponseFormat::JsonSpec(spec));
        }

        let call = self
            .client
            .exec_chat(self.model.as_str(), chat_req.clone(), Some(&options));
        let outcome =
            tokio::time::timeout(std::time::Duration::from_secs(req.timeout_secs), call).await;
        match outcome {
            Err(_) => Err(CoreError::llm(format!(
                "timed out after {}s",
                req.timeout_secs
            ))),
            Ok(Err(e)) => Err(CoreError::llm(e.to_string())),
            Ok(Ok(res)) => {
                let text = res
                    .first_text()
                    .map(|s| s.to_string())
                    .ok_or_else(|| CoreError::llm("provider returned no text"))?;
                Ok(LlmResponse {
                    text,
                    model: self.model.clone(),
                    latency_ms: started.elapsed().as_millis() as u64,
                })
            }
        }
    }
}

fn sanitize_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "journal".into()
    } else {
        cleaned
    }
}

/// Lists models known to a provider namespace (`opencode_go`, `openai`, ...).
pub async fn list_models(namespace: &str) -> Result<Vec<String>> {
    let kind = match namespace {
        "opencode_go" | "opencode" => AdapterKind::OpenCodeGo,
        "openai" => AdapterKind::OpenAI,
        "anthropic" | "claude" => AdapterKind::Anthropic,
        "gemini" => AdapterKind::Gemini,
        "deepseek" => AdapterKind::DeepSeek,
        "groq" => AdapterKind::Groq,
        "xai" => AdapterKind::Xai,
        "zai" => AdapterKind::Zai,
        "ollama" => AdapterKind::Ollama,
        "open_router" => AdapterKind::OpenRouter,
        other => {
            return Err(CoreError::llm(format!(
                "unknown provider namespace '{other}' (try opencode_go, openai, anthropic, gemini, deepseek, ollama)"
            )));
        }
    };
    let client = Client::new().map_err(|e| CoreError::llm(e.to_string()))?;
    let mut names = client
        .all_model_names(kind, None)
        .await
        .map_err(|e| CoreError::llm(e.to_string()))?;
    names.sort();
    Ok(names)
}
