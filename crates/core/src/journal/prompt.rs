//! Prompt templates. They live in `crates/core/prompts` and are versioned like code.

use serde_json::json;

use super::schema;
use super::validate::Issue;
use crate::config::Config;
use crate::evidence::EvidencePack;
use crate::llm::LlmRequest;
use crate::model::{ActivityCard, Category};
use crate::util;

pub const CARDS_SYSTEM: &str = include_str!("../../prompts/journal-cards.md");
pub const TEXT_SYSTEM: &str = include_str!("../../prompts/journal-text-pass.md");
pub const RECAP_SYSTEM: &str = include_str!("../../prompts/journal-recap.md");

pub fn cards_request(pack: &EvidencePack, config: &Config) -> LlmRequest {
    let mut req = LlmRequest::cards(
        cards_system(),
        serde_json::to_string(pack).unwrap_or_default(),
        schema::cards_schema(),
    );
    req.temperature = config.llm.temperature;
    req.max_tokens = config.llm.max_tokens;
    req.timeout_secs = config.journal.request_timeout_secs;
    req
}

fn cards_system() -> String {
    format!(
        "{CARDS_SYSTEM}\n{}",
        include_str!("../../prompts/signals.md").replace("поле parallel", "поле facts")
    )
}

pub fn repair_request(
    pack: &EvidencePack,
    previous: &str,
    issues: &[Issue],
    config: &Config,
) -> LlmRequest {
    let cats: Vec<Category> = pack
        .categories
        .iter()
        .map(|c| Category {
            id: c.id.clone(),
            name: c.name.clone(),
            color: "#000".into(),
            description: c.description.clone(),
            is_idle: false,
            is_system: true,
            sort_order: 0,
        })
        .collect();
    let user = super::validate::repair_user(pack, previous, issues, &cats);
    let mut req = LlmRequest::cards(cards_system(), user, schema::cards_schema());
    req.temperature = 0.0;
    req.max_tokens = config.llm.max_tokens;
    req.timeout_secs = config.journal.request_timeout_secs;
    req
}

pub fn text_request(card: &ActivityCard, pack: &EvidencePack, config: &Config) -> LlmRequest {
    let samples: Vec<String> = pack
        .frames
        .iter()
        .filter(|f| f.at >= card.start && f.at <= card.end)
        .flat_map(|f| f.text.iter().cloned())
        .take(8)
        .collect();
    let user = json!({
        "start": util::ts(card.start),
        "end": util::ts(card.end),
        "app": card.apps.primary,
        "window": card.title,
        "title": card.title,
        "category": card.category,
        "samples": samples,
    })
    .to_string();
    let mut req = LlmRequest::text_pass(TEXT_SYSTEM.to_string(), user);
    req.temperature = 0.3;
    req.timeout_secs = config.journal.request_timeout_secs;
    req
}

pub fn recap_request(
    day: chrono::NaiveDate,
    cards: &[ActivityCard],
    config: &Config,
) -> LlmRequest {
    let cards: Vec<serde_json::Value> = cards
        .iter()
        .map(|c| {
            json!({
                "start": util::ts(c.start),
                "end": util::ts(c.end),
                "title": c.display_title(),
                "category": c.display_category(),
                "summary": c.summary,
                "facts": c.facts,
                "apps": c.apps,
            })
        })
        .collect();
    let user = json!({"day": day.to_string(), "cards": cards}).to_string();
    let mut req = LlmRequest::recap(RECAP_SYSTEM.to_string(), user, schema::recap_schema());
    req.temperature = config.llm.temperature;
    req.max_tokens = 2048;
    req.timeout_secs = config.journal.request_timeout_secs;
    req
}
