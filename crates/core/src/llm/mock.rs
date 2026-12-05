//! Deterministic offline "model".
//!
//! It is not an LLM and does not pretend to be one: it groups evidence by app
//! and time and writes honest, mechanical text. Its job is to keep the whole
//! pipeline — windows, validation, cards, recap, API, UI — runnable without a
//! provider key, and to make tests deterministic.

use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use serde_json::{Value, json};

use super::{LlmClient, LlmRequest, LlmResponse};
use crate::error::{CoreError, Result};
use crate::evidence::EvidencePack;
use crate::model::{ActivityCard, GeneratedCard, GeneratedDay, GeneratedRecap};
use crate::util;

pub struct MockLlm {
    model: String,
}

impl MockLlm {
    pub fn new(model: impl Into<String>) -> Self {
        Self {
            model: model.into(),
        }
    }
}

#[async_trait]
impl LlmClient for MockLlm {
    fn model(&self) -> &str {
        &self.model
    }

    fn ready(&self) -> bool {
        true
    }

    async fn complete(&self, req: LlmRequest) -> Result<LlmResponse> {
        let text = match req.kind {
            super::LlmKind::Cards => cards(&req.user)?,
            super::LlmKind::Recap => recap(&req.user)?,
            super::LlmKind::TextPass => text_pass(&req.user)?,
        };
        Ok(LlmResponse {
            text,
            model: self.model.clone(),
            latency_ms: 1,
        })
    }
}

fn cards(user: &str) -> Result<String> {
    let pack: EvidencePack = match serde_json::from_str(user) {
        Ok(pack) => pack,
        Err(_) => {
            // Repair prompts carry the previous answer instead of a fresh pack.
            // The mock cannot reason about issues, so it returns the answer as-is.
            if let Ok(value) = serde_json::from_str::<Value>(user) {
                if let Some(previous) = value.get("previous") {
                    if previous.get("cards").is_some() {
                        return Ok(previous.to_string());
                    }
                }
            }
            return Err(CoreError::llm("mock: unrecognised request shape"));
        }
    };
    let window_end = pack.window.end;
    let mut cards = Vec::new();
    let mut group: Vec<&crate::evidence::FrameEvidence> = Vec::new();

    let flush = |group: &mut Vec<&crate::evidence::FrameEvidence>, out: &mut Vec<GeneratedCard>| {
        if group.is_empty() {
            return;
        }
        let first = group.first().unwrap();
        let last = group.last().unwrap();
        let start = first.at;
        let mut end = last.at + Duration::minutes(1);
        if end <= start {
            end = start + Duration::minutes(1);
        }
        let app = first.app.clone().unwrap_or_else(|| "Desktop".into());
        let window = first.window.clone().unwrap_or_default();
        let text = first.text.first().cloned().unwrap_or_default();
        let title = title_for(&app, &window, &text);
        let category = category_for(&app, &window);
        let hhmm = |t: DateTime<Utc>| t.format("%H:%M").to_string();
        let facts: Vec<String> = group
            .iter()
            .flat_map(|f| f.text.iter())
            .take(3)
            .map(|t| util::clip(t, 90))
            .collect();
        let summary = if text.is_empty() {
            format!(
                "Работа в {app}: {}",
                if window.is_empty() {
                    "без названия окна"
                } else {
                    &window
                }
            )
        } else {
            format!("{}: {}.", app, util::clip(&text, 120))
        };
        out.push(GeneratedCard {
            start: util::ts(start),
            end: util::ts(end),
            title,
            category,
            subcategory: None,
            summary,
            detailed_summary: format!("[{}] - [{}]: {} — {}", hhmm(start), hhmm(end), app, window),
            facts,
            conversations: vec![],
            distractions: vec![],
            apps: crate::model::Apps {
                primary: Some(app.clone()),
                secondary: None,
            },
            relation: "unknown".into(),
        });
        group.clear();
    };

    for f in &pack.frames {
        if f.idle {
            continue;
        }
        let new_group = match group.last() {
            None => true,
            Some(prev) => {
                prev.app != f.app
                    || f.at - prev.at > Duration::minutes(5)
                    || f.at - group.first().map(|g| g.at).unwrap_or(f.at) > Duration::minutes(60)
            }
        };
        if new_group {
            flush(&mut group, &mut cards);
        }
        group.push(f);
    }
    flush(&mut group, &mut cards);

    // Mechanical geometry fix: keep cards inside the window and non-overlapping.
    let mut cursor: Option<DateTime<Utc>> = None;
    for card in &mut cards {
        if let (Some(start), Some(end)) = (util::parse_ts(&card.start), util::parse_ts(&card.end)) {
            let mut start = start.max(pack.window.start);
            let end = end.min(window_end);
            if let Some(prev) = cursor {
                if start < prev {
                    start = prev;
                }
            }
            if end <= start {
                card.start = String::new();
                card.end = String::new();
                continue;
            }
            // The validator rejects cards under 30 seconds. A tiny tail group can
            // land here after overlapping a previous card; extend it instead of
            // failing the whole window.
            if (end - start).num_seconds() < 30 {
                let extended = (start + Duration::seconds(30)).min(window_end);
                if extended <= start {
                    card.start = String::new();
                    card.end = String::new();
                    continue;
                }
                card.start = util::ts(start);
                card.end = util::ts(extended);
                cursor = Some(extended);
                continue;
            }
            card.start = util::ts(start);
            card.end = util::ts(end);
            cursor = Some(end);
        }
    }
    cards.retain(|c| !c.start.is_empty());

    let day = GeneratedDay { cards };
    Ok(serde_json::to_string(&day)?)
}

fn title_for(app: &str, window: &str, text: &str) -> String {
    let window = window.trim();
    if !window.is_empty() && window.to_lowercase() != app.to_lowercase() {
        let mut t = util::clip(window, 44);
        if t.chars().count() > 6 {
            return t;
        }
        t.clear();
    }
    let words: Vec<&str> = text.split_whitespace().take(5).collect();
    if words.len() >= 3 {
        return util::clip(&words.join(" "), 44);
    }
    format!("{app}: работа")
}

fn category_for(app: &str, window: &str) -> String {
    let hay = format!("{app} {window}").to_lowercase();
    const DISTRACTIONS: &[&str] = &[
        "youtube",
        "netflix",
        "twitch",
        "tiktok",
        "instagram",
        "twitter",
        "reddit",
        "shorts",
        "kinopoisk",
        "vk video",
        "steam",
    ];
    const PERSONAL: &[&str] = &[
        "telegram", "whatsapp", "mail", "messages", "discord", "slack",
    ];
    if DISTRACTIONS.iter().any(|d| hay.contains(d)) {
        "distraction".into()
    } else if PERSONAL.iter().any(|d| hay.contains(d)) {
        "personal".into()
    } else {
        "work".into()
    }
}

fn recap(user: &str) -> Result<String> {
    let v: Value = serde_json::from_str(user)?;
    let cards = v
        .get("cards")
        .and_then(|c| c.as_array())
        .cloned()
        .unwrap_or_default();
    let count = cards.len();
    let mut work_minutes = 0i64;
    let mut distraction_minutes = 0i64;
    let mut done = Vec::new();
    for c in &cards {
        let category = c.get("category").and_then(|x| x.as_str()).unwrap_or("");
        let start = c
            .get("start")
            .and_then(|x| x.as_str())
            .and_then(util::parse_ts);
        let end = c
            .get("end")
            .and_then(|x| x.as_str())
            .and_then(util::parse_ts);
        let mins = match (start, end) {
            (Some(a), Some(b)) => (b - a).num_minutes().max(0),
            _ => 0,
        };
        let title = c.get("title").and_then(|x| x.as_str()).unwrap_or("");
        if category == "distraction" {
            distraction_minutes += mins;
        } else {
            work_minutes += mins;
            if done.len() < 4 && !title.is_empty() {
                done.push(format!("{title} — {} мин", mins));
            }
        }
    }
    let summary = format!(
        "{count} карточек, {} ч {} мин в работе.",
        work_minutes / 60,
        work_minutes % 60
    );
    let lines = crate::model::CardLines {
        day: format!("{count} карточек за день"),
        focus: format!("{} ч в работе", work_minutes / 60),
        distraction: if distraction_minutes > 0 {
            format!("{} мин отвлечений", distraction_minutes)
        } else {
            "без заметных отвлечений".into()
        },
    };
    let out = GeneratedRecap {
        summary,
        done,
        next: vec![],
        focus_note: if distraction_minutes > 30 {
            "Отвлечения заняли заметную часть дня.".into()
        } else {
            "День прошёл ровно.".into()
        },
        card_lines: lines,
    };
    Ok(serde_json::to_string(&out)?)
}

fn text_pass(user: &str) -> Result<String> {
    let v: Value = serde_json::from_str(user)?;
    let app = v.get("app").and_then(|x| x.as_str()).unwrap_or("Desktop");
    let window = v.get("window").and_then(|x| x.as_str()).unwrap_or("");
    let title = v.get("title").and_then(|x| x.as_str()).unwrap_or("");
    let summary = v
        .get("samples")
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|s| s.as_str())
                .take(2)
                .map(|s| util::clip(s, 120))
                .collect::<Vec<_>>()
                .join(". ")
        })
        .unwrap_or_default();
    Ok(json!({
        "title": if title.is_empty() { app } else { title },
        "summary": if summary.is_empty() { format!("Работа в {app} — {window}") } else { summary },
        "detailedSummary": format!("{app}: {window}")
    })
    .to_string())
}

/// Used by tests: turns generated cards into stored cards.
pub fn to_activity(
    g: &GeneratedCard,
    day: chrono::NaiveDate,
    producer: &str,
    prompt_version: &str,
) -> Option<ActivityCard> {
    let start = util::parse_ts(&g.start)?;
    let end = util::parse_ts(&g.end)?;
    Some(ActivityCard {
        id: uuid::Uuid::now_v7().to_string(),
        day,
        start,
        end,
        active_minutes: (end - start).num_minutes().max(1) as u32,
        title: g.title.clone(),
        summary: g.summary.clone(),
        detailed_summary: g.detailed_summary.clone(),
        category: if g.category.is_empty() {
            "system".into()
        } else {
            g.category.clone()
        },
        subcategory: g.subcategory.clone(),
        facts: g.facts.clone(),
        conversations: g.conversations.clone(),
        distractions: vec![],
        apps: g.apps.clone(),
        relation: crate::model::Relation::from_str(&g.relation),
        state: crate::model::CardState::Final,
        producer: producer.into(),
        prompt_version: prompt_version.into(),
        user_title: None,
        user_category: None,
        user_locked: false,
        created_at: Utc::now(),
        updated_at: Utc::now(),
    })
}
