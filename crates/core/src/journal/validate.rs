//! Geometry validation and the repair contract.
//!
//! The model is never trusted with the timeline. A response either covers the
//! observed stretches without holes or overlaps, or it is sent back with a list
//! of issues. Text quality is secondary; geometry is correctness.

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::evidence::{EvidencePack, GAP_MINUTES};
use crate::model::{
    ActivityCard, Apps, CardState, Category, ConversationRef, Distraction, GeneratedCard, Relation,
};
use crate::util::{self, DayClock};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Issue {
    pub code: String,
    pub message: String,
}

impl Issue {
    fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }
}

/// Extracts a JSON object from a model answer, tolerating code fences and prose
/// before/after the payload.
pub fn parse_cards(raw: &str) -> crate::Result<Vec<GeneratedCard>> {
    let value = extract_json(raw)?;
    if value.get("cards").is_some() {
        let day: crate::model::GeneratedDay = serde_json::from_value(value)?;
        Ok(day.cards)
    } else if value.is_array() {
        Ok(serde_json::from_value(value)?)
    } else {
        Err(crate::CoreError::Journal(
            "response has no `cards` array".into(),
        ))
    }
}

pub fn extract_json(raw: &str) -> crate::Result<Value> {
    let mut text = raw.trim();
    if text.starts_with("```") {
        text = text.trim_start_matches("```json").trim_start_matches("```");
        text = text.trim_end_matches("```").trim();
    }
    if let Ok(v) = serde_json::from_str::<Value>(text) {
        return Ok(v);
    }
    let start = text
        .find('{')
        .ok_or_else(|| crate::CoreError::Journal("no JSON object in answer".into()))?;
    let end = text
        .rfind('}')
        .ok_or_else(|| crate::CoreError::Journal("unterminated JSON object".into()))?;
    if end <= start {
        return Err(crate::CoreError::Journal("empty JSON object".into()));
    }
    serde_json::from_str(&text[start..=end]).map_err(Into::into)
}

pub fn validate(
    cards: &[GeneratedCard],
    pack: &EvidencePack,
    categories: &[Category],
) -> Vec<Issue> {
    let mut issues = Vec::new();
    if pack.frames.is_empty() {
        return issues;
    }
    if cards.is_empty() {
        issues.push(Issue::new(
            "missing_cards",
            "the evidence contains activity but no cards were returned",
        ));
        return issues;
    }
    let valid_categories: Vec<&str> = categories.iter().map(|c| c.id.as_str()).collect();
    let mut spans: Vec<(DateTime<Utc>, DateTime<Utc>)> = Vec::new();
    for (i, card) in cards.iter().enumerate() {
        let start = util::parse_ts(&card.start);
        let end = util::parse_ts(&card.end);
        let (Some(start), Some(end)) = (start, end) else {
            issues.push(Issue::new(
                "invalid_timestamp",
                format!("card {i} has an unparsable start/end"),
            ));
            continue;
        };
        if end <= start {
            issues.push(Issue::new(
                "invalid_range",
                format!("card {i} ends before it starts"),
            ));
            continue;
        }
        if start < pack.window.start - Duration::seconds(60)
            || end > pack.window.end + Duration::seconds(60)
        {
            issues.push(Issue::new(
                "outside_window",
                format!("card {i} ({}) is outside the window", card.title),
            ));
        }
        let minutes = (end - start).num_minutes();
        if minutes > 60 {
            issues.push(Issue::new(
                "card_too_long",
                format!("card {i} lasts {minutes} minutes (max 60)"),
            ));
        }
        if (end - start).num_seconds() < 30 {
            issues.push(Issue::new(
                "card_too_short",
                format!("card {i} is shorter than 30 seconds"),
            ));
        }
        if card.title.trim().is_empty() {
            issues.push(Issue::new("empty_title", format!("card {i} has no title")));
        }
        if !valid_categories.contains(&card.category.as_str()) {
            issues.push(Issue::new(
                "invalid_category",
                format!(
                    "card {i} uses '{}', allowed: {}",
                    card.category,
                    valid_categories.join(", ")
                ),
            ));
        }
        spans.push((start, end));
    }

    spans.sort_by_key(|s| s.0);
    for pair in spans.windows(2) {
        if pair[1].0 + Duration::seconds(30) < pair[0].1 {
            issues.push(Issue::new(
                "overlap",
                format!(
                    "cards overlap: {} .. {} and {} .. {}",
                    pair[0].0, pair[0].1, pair[1].0, pair[1].1
                ),
            ));
        }
    }

    for gap in &pack.gaps {
        for (start, end) in &spans {
            if *start < gap.start && *end > gap.end {
                issues.push(Issue::new(
                    "card_crosses_gap",
                    format!("a card spans the real gap {} .. {}", gap.start, gap.end),
                ));
            }
        }
    }

    // Every observation must land inside a card. Time with no observation at
    // all (sampling cadence, a real break) is not a hole.
    for (obs_start, obs_end) in pack.observed_intervals() {
        let mut missing = 0usize;
        let mut first_missing: Option<DateTime<Utc>> = None;
        for frame in pack
            .frames
            .iter()
            .filter(|f| f.at >= obs_start && f.at <= obs_end)
        {
            let covered = spans.iter().any(|(s, e)| {
                frame.at >= *s - Duration::seconds(30) && frame.at <= *e + Duration::seconds(30)
            });
            if !covered {
                missing += 1;
                first_missing.get_or_insert(frame.at);
            }
        }
        if missing > 0 {
            issues.push(Issue::new(
                "gap",
                format!(
                    "{missing} observation(s) between {} .. {} are not covered, first at {}",
                    obs_start,
                    obs_end,
                    first_missing.unwrap_or(obs_start)
                ),
            ));
        }
    }

    // Dedupe identical issue texts so repair prompts stay short.
    issues.sort_by(|a, b| a.code.cmp(&b.code).then(a.message.cmp(&b.message)));
    issues.dedup_by(|a, b| a.code == b.code && a.message == b.message);
    issues
}

pub fn repair_user(
    pack: &EvidencePack,
    previous: &str,
    issues: &[Issue],
    categories: &[Category],
) -> String {
    let previous: Value =
        serde_json::from_str(previous).unwrap_or_else(|_| json!({"raw": previous}));
    let cats: Vec<Value> = categories
        .iter()
        .map(|c| json!({"id": c.id, "name": c.name, "description": c.description}))
        .collect();
    json!({
        "task": "Fix the previous cards. Return the complete corrected object, not a patch.",
        "previous": previous,
        "issues": issues,
        "categories": cats,
        "window": pack.window,
        "observedIntervals": pack.observed_intervals(),
        "gaps": pack.gaps,
        // A repair without the evidence turns missing intervals into guesses
        // ("no data"), so keep the same frames the first round saw.
        "frames": pack.frames,
        "observedMinutes": pack.observed_minutes,
    })
    .to_string()
}

/// Converts validated model cards into stored cards, clamping to the window and
/// computing active minutes from dense observations only.
pub fn build_cards(
    generated: &[GeneratedCard],
    pack: &EvidencePack,
    clock: &DayClock,
    producer: &str,
    prompt_version: &str,
    state: CardState,
) -> Vec<ActivityCard> {
    let now = Utc::now();
    let mut out = Vec::new();
    for g in generated {
        let (Some(mut start), Some(mut end)) = (util::parse_ts(&g.start), util::parse_ts(&g.end))
        else {
            continue;
        };
        start = start.max(pack.window.start);
        end = end.min(pack.window.end);
        if end <= start {
            continue;
        }
        let active = active_minutes(pack, start, end);
        let distractions = g
            .distractions
            .iter()
            .filter_map(|d| {
                let ds = util::parse_ts(&d.start)?;
                let de = util::parse_ts(&d.end)?;
                (de > ds).then_some(Distraction {
                    start: ds,
                    end: de,
                    title: d.title.clone(),
                    summary: d.summary.clone(),
                })
            })
            .collect();
        out.push(ActivityCard {
            id: uuid::Uuid::now_v7().to_string(),
            day: clock.day_of(start),
            start,
            end,
            active_minutes: active,
            title: if g.title.trim().is_empty() {
                "Activity".into()
            } else {
                g.title.trim().to_string()
            },
            summary: g.summary.trim().to_string(),
            detailed_summary: g.detailed_summary.trim().to_string(),
            category: if g.category.trim().is_empty() {
                "system".into()
            } else {
                g.category.trim().to_string()
            },
            subcategory: g.subcategory.clone(),
            facts: g
                .facts
                .iter()
                .map(|f| util::clip(f, 240))
                .take(16)
                .collect(),
            conversations: g
                .conversations
                .iter()
                .map(|c| ConversationRef {
                    name: c.name.clone(),
                    app: c.app.clone(),
                })
                .collect(),
            distractions,
            apps: Apps {
                primary: g.apps.primary.clone(),
                secondary: g.apps.secondary.clone(),
            },
            relation: Relation::from_str(&g.relation),
            state,
            producer: producer.to_string(),
            prompt_version: prompt_version.to_string(),
            user_title: None,
            user_category: None,
            user_locked: false,
            created_at: now,
            updated_at: now,
        });
    }
    out
}

fn active_minutes(pack: &EvidencePack, start: DateTime<Utc>, end: DateTime<Utc>) -> u32 {
    let frames: Vec<_> = pack
        .frames
        .iter()
        .filter(|f| f.at <= end && f.until.unwrap_or(f.at) >= start)
        .collect();
    let mut intervals: Vec<(DateTime<Utc>, DateTime<Utc>)> = Vec::new();
    // A collapsed run is continuous by definition; count the whole `until` span.
    for frame in &frames {
        let from = frame.at.max(start);
        let to = frame.until.unwrap_or(frame.at).min(end);
        if to > from {
            intervals.push((from, to));
        }
    }
    // Dense consecutive observations: assume the screen stayed until the next one.
    for pair in frames.windows(2) {
        let from = pair[0].at.max(start);
        let to = pair[1].at.min(end);
        if to > from && to - from <= Duration::minutes(GAP_MINUTES) {
            intervals.push((from, to));
        }
    }
    if intervals.is_empty() {
        return 1;
    }
    intervals.sort_by_key(|(from, _)| *from);
    let mut minutes = 0i64;
    let (mut current_from, mut current_to) = intervals[0];
    for (from, to) in intervals.into_iter().skip(1) {
        if from <= current_to {
            current_to = current_to.max(to);
        } else {
            minutes += (current_to - current_from).num_minutes();
            current_from = from;
            current_to = to;
        }
    }
    minutes += (current_to - current_from).num_minutes();
    if minutes <= 0 {
        ((end - start).num_minutes()).clamp(1, 60) as u32
    } else {
        minutes as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::evidence::{FrameEvidence, Span};
    use chrono::TimeZone;

    fn ev(at: DateTime<Utc>, app: &str) -> FrameEvidence {
        FrameEvidence {
            at,
            app: Some(app.into()),
            window: Some(format!("{app} window")),
            url: None,
            document: None,
            open: None,
            text: vec!["something".into()],
            clicks: 0,
            keys: 0,
            idle: false,
            repeats: 0,
            until: None,
        }
    }

    fn pack(t0: DateTime<Utc>) -> EvidencePack {
        EvidencePack {
            window: Span {
                start: t0,
                end: t0 + Duration::minutes(15),
            },
            categories: vec![],
            intention: None,
            notes: vec![],
            signals: vec![],
            frames: vec![
                ev(t0, "Code"),
                ev(t0 + Duration::minutes(5), "Code"),
                ev(t0 + Duration::minutes(10), "Code"),
            ],
            gaps: vec![],
            observed_minutes: 10,
        }
    }

    fn card(start: DateTime<Utc>, end: DateTime<Utc>, cat: &str) -> GeneratedCard {
        GeneratedCard {
            start: util::ts(start),
            end: util::ts(end),
            title: "Work".into(),
            category: cat.into(),
            summary: "s".into(),
            ..Default::default()
        }
    }

    fn cats() -> Vec<Category> {
        ["work", "personal", "distraction", "idle", "system"]
            .iter()
            .map(|id| Category {
                id: id.to_string(),
                name: id.to_string(),
                color: "#fff".into(),
                description: String::new(),
                is_idle: false,
                is_system: true,
                sort_order: 0,
            })
            .collect()
    }

    #[test]
    fn a_clean_day_has_no_issues() {
        let t0 = Utc.with_ymd_and_hms(2026, 3, 1, 10, 0, 0).unwrap();
        let cards = vec![
            card(t0, t0 + Duration::minutes(5), "work"),
            card(
                t0 + Duration::minutes(5),
                t0 + Duration::minutes(10),
                "work",
            ),
        ];
        assert!(validate(&cards, &pack(t0), &cats()).is_empty());
    }

    #[test]
    fn overlaps_and_gaps_are_reported() {
        let t0 = Utc.with_ymd_and_hms(2026, 3, 1, 10, 0, 0).unwrap();
        let cards = vec![
            card(t0, t0 + Duration::minutes(8), "work"),
            card(
                t0 + Duration::minutes(6),
                t0 + Duration::minutes(10),
                "work",
            ),
        ];
        let issues = validate(&cards, &pack(t0), &cats());
        assert!(issues.iter().any(|i| i.code == "overlap"));
        let cards = vec![card(t0, t0 + Duration::minutes(2), "work")];
        let issues = validate(&cards, &pack(t0), &cats());
        assert!(issues.iter().any(|i| i.code == "gap"));
    }

    #[test]
    fn bad_category_and_long_card_fail() {
        let t0 = Utc.with_ymd_and_hms(2026, 3, 1, 10, 0, 0).unwrap();
        let cards = vec![card(t0, t0 + Duration::minutes(70), "nonsense")];
        let issues = validate(&cards, &pack(t0), &cats());
        assert!(issues.iter().any(|i| i.code == "card_too_long"));
        assert!(issues.iter().any(|i| i.code == "invalid_category"));
    }

    #[test]
    fn parses_fenced_json() {
        let t0 = Utc.with_ymd_and_hms(2026, 3, 1, 10, 0, 0).unwrap();
        let raw = format!(
            "```json\n{{\"cards\":[{{\"start\":\"{}\",\"end\":\"{}\",\"title\":\"T\",\"category\":\"work\",\"summary\":\"s\"}}]}}\n```",
            util::ts(t0),
            util::ts(t0 + Duration::minutes(5))
        );
        assert_eq!(parse_cards(&raw).unwrap().len(), 1);
    }

    #[test]
    fn repair_prompt_keeps_the_evidence() {
        let t0 = Utc.with_ymd_and_hms(2026, 3, 1, 10, 0, 0).unwrap();
        let user = repair_user(&pack(t0), "{}", &[], &cats());
        assert!(user.contains("\"frames\""));
        assert!(user.contains("Code"));
    }

    #[test]
    fn active_minutes_counts_dense_frames_and_collapsed_runs() {
        let t0 = Utc.with_ymd_and_hms(2026, 3, 1, 10, 0, 0).unwrap();
        let mut p = pack(t0);
        assert_eq!(active_minutes(&p, t0, t0 + Duration::minutes(15)), 10);
        p.frames.truncate(1);
        p.frames[0].until = Some(t0 + Duration::minutes(7));
        assert_eq!(active_minutes(&p, t0, t0 + Duration::minutes(15)), 7);
    }

    #[test]
    fn cards_stay_inside_the_window() {
        let t0 = Utc.with_ymd_and_hms(2026, 3, 1, 10, 0, 0).unwrap();
        let p = pack(t0);
        let g = vec![card(
            t0 - Duration::minutes(5),
            t0 + Duration::minutes(20),
            "work",
        )];
        let built = build_cards(&g, &p, &DayClock::default(), "mock", "v1", CardState::Final);
        assert_eq!(built[0].start, p.window.start);
        assert_eq!(built[0].end, p.window.end);
    }
}
