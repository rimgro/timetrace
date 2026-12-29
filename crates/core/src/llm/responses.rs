use super::*;
use base64::Engine;
use serde_json::json;
use std::time::{Duration, Instant};

pub(super) async fn read(request: reqwest::RequestBuilder) -> Result<Value> {
    let response = request
        .send()
        .await
        .map_err(|e| CoreError::llm(format!("Responses: {}", e.without_url())))?;
    if !response.status().is_success() {
        return Err(CoreError::llm(format!(
            "Responses: HTTP {}",
            response.status()
        )));
    }
    response
        .json()
        .await
        .map_err(|_| CoreError::llm("Responses: неверный формат ответа"))
}

pub(super) fn body(id: &str, req: LlmRequest) -> Value {
    let mut content = vec![json!({"type":"input_text","text":req.user})];
    if let Some(bytes) = req.jpeg {
        let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
        content.push(
            json!({"type":"input_image","image_url":format!("data:image/jpeg;base64,{encoded}")}),
        );
    }
    json!({"model":id,"store":false,"instructions":req.system,
        "input":[{"role":"user","content":content}],"max_output_tokens":req.max_tokens,
        "reasoning":{"effort":"low"}})
}

pub(super) fn output(response: &Value) -> Result<String> {
    response["output"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|item| item["content"].as_array().into_iter().flatten())
        .find(|part| part["type"] == "output_text")
        .and_then(|part| part["text"].as_str())
        .filter(|s| !s.trim().is_empty())
        .map(str::to_owned)
        .ok_or_else(|| CoreError::llm("Responses: нет текста в ответе"))
}

const SLAVA_BASE: &str = "https://lgb.my.to:9443/v1";

pub fn slava_client(model: &str, key: String, http: reqwest::Client) -> impl LlmClient {
    Responses {
        model: model.into(),
        url: format!("{SLAVA_BASE}/responses"),
        key,
        slava: true,
        http,
    }
}

struct Responses {
    model: String,
    url: String,
    key: String,
    slava: bool,
    http: reqwest::Client,
}

pub(super) fn build(cfg: &Config) -> Arc<dyn LlmClient> {
    let model = cfg.model().trim();
    let unavailable = |reason: &str| -> Arc<dyn LlmClient> {
        Arc::new(UnavailableLlm {
            model: model.into(),
            reason: reason.into(),
        })
    };
    if model.is_empty() || model == "best-free" || model.contains("::") {
        return unavailable("Укажите ID модели без префикса провайдера");
    }
    let slava = cfg.llm.provider == "slava";
    let (base, key) = if slava {
        (SLAVA_BASE, std::env::var("SLAVA_API_KEY").ok())
    } else {
        let Some(base) = cfg.llm.base_url.as_deref() else {
            return unavailable("Укажите llm.baseUrl для Responses API");
        };
        (base, cfg.api_key())
    };
    let Some(key) = key.filter(|k| !k.trim().is_empty()) else {
        return unavailable(if slava {
            "Задайте SLAVA_API_KEY"
        } else {
            "Задайте ключ через llm.apiKeyEnv или llm.apiKey"
        });
    };
    Arc::new(Responses {
        model: model.into(),
        url: format!("{}/responses", base.trim().trim_end_matches('/')),
        key,
        slava,
        http: reqwest::Client::new(),
    })
}

#[async_trait]
impl LlmClient for Responses {
    fn ready(&self) -> bool {
        true
    }
    fn model(&self) -> &str {
        &self.model
    }
    async fn complete(&self, req: LlmRequest) -> Result<LlmResponse> {
        let started = Instant::now();
        let timeout = Duration::from_secs(req.timeout_secs);
        let mut payload = body(&self.model, req);
        if !self.slava {
            payload.as_object_mut().unwrap().remove("reasoning");
        }
        let response = read(
            self.http
                .post(&self.url)
                .bearer_auth(self.key.trim())
                .timeout(timeout)
                .json(&payload),
        )
        .await?;
        let usage = &response["usage"];
        tracing::info!(model=%self.model, input_tokens=%usage["input_tokens"], output_tokens=%usage["output_tokens"], cached_tokens=%usage["input_tokens_details"]["cached_tokens"], "Responses usage");
        Ok(LlmResponse {
            text: output(&response)?,
            model: self.model.clone(),
            latency_ms: started.elapsed().as_millis() as u64,
        })
    }
}
