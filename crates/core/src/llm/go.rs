//! Direct Go Responses API. Never resolve a free alias through a default model.
use super::*;
use base64::Engine;
use serde_json::json;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

const API: &str = "https://opencode.ai/inference/go/openai/v1";
const CATALOG: &str = "https://opencode.ai/inference/go/v1/models";

pub struct FreeGo {
    strategy: String,
    key: Option<String>,
    http: reqwest::Client,
    cached: Mutex<Option<(Instant, String)>>,
    session: String,
}

fn select(catalog: &Value, strategy: &str) -> Option<String> {
    catalog["data"]
        .as_array()?
        .iter()
        .filter(|m| {
            let id = m["id"].as_str().unwrap_or_default();
            let cost = &m["cost"]["text"];
            id.ends_with("-free")
                && (!strategy.starts_with("subq-") || id == strategy)
                && m["status"] != "deprecated"
                && m["go"]["training"] == false
                && cost["input"]["price"].as_f64() == Some(0.)
                && cost["output"]["price"].as_f64() == Some(0.)
                && m["api"]["responses"]["base_url"] == API
                && m["modalities"]["input"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|v| v == "image/jpeg"))
        })
        .max_by_key(|m| m["go"]["featured"] == true)
        .map(|m| m["id"].as_str().unwrap().to_owned())
}

impl FreeGo {
    pub fn new(strategy: &str, key: Option<String>) -> Self {
        Self {
            strategy: strategy.into(),
            key,
            http: reqwest::Client::new(),
            cached: Mutex::new(None),
            session: uuid::Uuid::now_v7().to_string(),
        }
    }

    async fn resolve(&self) -> Result<String> {
        let mut cache = self.cached.lock().await;
        if let Some((at, id)) = &*cache {
            if at.elapsed() < Duration::from_secs(300) {
                return Ok(id.clone());
            }
        }
        let catalog = read(self.http.get(CATALOG).timeout(Duration::from_secs(15))).await?;
        let id = select(&catalog, &self.strategy)
            .ok_or_else(|| CoreError::llm("Go: нет подходящей бесплатной модели"))?;
        *cache = Some((Instant::now(), id.clone()));
        Ok(id)
    }
}

async fn read(request: reqwest::RequestBuilder) -> Result<Value> {
    let response = request
        .send()
        .await
        .map_err(|e| CoreError::llm(format!("Go: {e}")))?;
    if !response.status().is_success() {
        return Err(CoreError::llm(format!("Go: HTTP {}", response.status())));
    }
    response
        .json()
        .await
        .map_err(|_| CoreError::llm("Go: неверный формат ответа"))
}

fn body(id: &str, req: LlmRequest) -> Value {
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

fn output(response: &Value) -> Result<String> {
    response["output"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|item| item["content"].as_array().into_iter().flatten())
        .find(|part| part["type"] == "output_text")
        .and_then(|part| part["text"].as_str())
        .filter(|s| !s.trim().is_empty())
        .map(str::to_owned)
        .ok_or_else(|| CoreError::llm("Go: нет текста в ответе"))
}

#[async_trait]
impl LlmClient for FreeGo {
    fn ready(&self) -> bool {
        self.key.is_some()
    }
    fn model(&self) -> &str {
        &self.strategy
    }
    async fn complete(&self, mut req: LlmRequest) -> Result<LlmResponse> {
        let key = self
            .key
            .as_ref()
            .ok_or_else(|| CoreError::llm("Задайте OPENCODE_GO_API_KEY"))?;
        let started = Instant::now();
        let id = self.resolve().await?;
        if self.strategy == "text-free" {
            req.jpeg = None
        }
        let response = read(
            self.http
                .post(format!("{API}/responses"))
                .bearer_auth(key)
                .header("x-opencode-session", &self.session)
                .timeout(Duration::from_secs(req.timeout_secs))
                .json(&body(&id, req)),
        )
        .await?;
        Ok(LlmResponse {
            text: output(&response)?,
            model: format!("opencode_go::{id}"),
            latency_ms: started.elapsed().as_millis() as u64,
        })
    }
}

#[test]
fn free_vision_only() {
    let mut catalog = json!({"data":[{"id":"subq-savant-1.4-free","go":{"training":false},
        "cost":{"text":{"input":{"price":0},"output":{"price":0}}},
        "api":{"responses":{"base_url":API}},"modalities":{"input":["text","image/jpeg"]}}]});
    let id = select(&catalog, "best-free").unwrap();
    let mut req = LlmRequest::text_pass("instructions".into(), "data".into());
    req.jpeg = Some(vec![1, 2, 3]);
    let payload = body(&id, req);
    assert_eq!(
        payload["input"][0]["content"][1]["image_url"],
        "data:image/jpeg;base64,AQID"
    );
    assert_eq!(output(&json!({"output":[{"type":"reasoning"},{"content":[{"type":"output_text","text":"ok"}]}]})).unwrap(),"ok");
    for path in [
        "/cost/text/input/price",
        "/cost/text/output/price",
        "/go/training",
        "/api/responses/base_url",
        "/modalities/input",
    ] {
        let mut invalid = catalog.clone();
        *invalid["data"][0].pointer_mut(path).unwrap() = json!(1);
        assert!(select(&invalid, "best-free").is_none());
    }
    catalog["data"][0]["id"] = json!("default");
    assert!(select(&catalog, "best-free").is_none());
}
