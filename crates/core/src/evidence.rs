//! Turning raw frames into a small, trustworthy evidence pack for the model.
//!
//! The pack is the *only* thing the LLM sees. It is aggregated (repeated screens
//! collapse), sampled (a 15-minute window never becomes 200 frames) and bounded
//! (text is clipped), which keeps prompts cheap and stable.

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

use crate::model::{Category, Element, Frame, UiEventBucket};
use crate::util;

pub const GAP_MINUTES: i64 = 5;

pub fn interruption(kind: &str) -> Option<&'static str> {
    match kind {
        "screen_locked" => Some("Экран заблокирован"),
        "sleep" => Some("Сон"),
        "recording_paused" => Some("Запись на паузе"),
        "recording_stopped" | "capture_disabled" => Some("Запись остановлена"),
        _ => None,
    }
}

pub fn observation_end(
    at: DateTime<Utc>,
    next: Option<DateTime<Utc>>,
    events: &[crate::model::CaptureEvent],
    cfg: &crate::config::CaptureConfig,
) -> DateTime<Utc> {
    let tail = at + Duration::seconds(cfg.interval_secs.clamp(1, 600) as i64);
    let stop = events[events.partition_point(|e| e.at <= at)..]
        .iter()
        .take_while(|e| e.at <= at + cfg.continuity())
        .find(|e| interruption(&e.kind).is_some())
        .map(|e| e.at);
    next.filter(|t| *t - at <= cfg.continuity())
        .into_iter()
        .chain(stop)
        .min()
        .unwrap_or(tail)
}
pub const MAX_FRAMES: usize = 80;
const MAX_TEXT_PER_FRAME: usize = 700;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvidencePack {
    pub window: Span,
    pub categories: Vec<CategoryHint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intention: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub signals: Vec<crate::signals::Run>,
    pub frames: Vec<FrameEvidence>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gaps: Vec<Span>,
    #[serde(default)]
    pub observed_minutes: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Span {
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryHint {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameEvidence {
    pub at: DateTime<Utc>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub document: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub text: Vec<String>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub clicks: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub keys: u32,
    #[serde(default, skip_serializing_if = "is_false")]
    pub idle: bool,
    /// How many further unchanged observations this entry stands for.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub repeats: u32,
    /// End of a collapsed run: the last time this screen was still observed.
    /// Without it a repeated screen looks like a single instant and the model
    /// cannot tell that it stayed in front for twelve minutes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<DateTime<Utc>>,
}

fn is_zero(v: &u32) -> bool {
    *v == 0
}

fn is_false(v: &bool) -> bool {
    !*v
}

impl EvidencePack {
    pub fn hash(&self) -> String {
        let bytes = serde_json::to_vec(self).unwrap_or_default();
        util::hash_hex(&bytes)
    }

    /// Intervals whose observations are dense enough to require cards.
    pub fn observed_intervals(&self) -> Vec<(DateTime<Utc>, DateTime<Utc>)> {
        let mut out: Vec<(DateTime<Utc>, DateTime<Utc>)> = Vec::new();
        for f in &self.frames {
            let start = f.at;
            let end = f.until.unwrap_or(f.at);
            match out.last_mut() {
                Some((_, current_end))
                    if start - *current_end <= Duration::minutes(GAP_MINUTES) =>
                {
                    *current_end = (*current_end).max(end);
                }
                _ => out.push((start, end)),
            }
        }
        out
    }

    pub fn first(&self) -> Option<DateTime<Utc>> {
        self.frames.first().map(|f| f.at)
    }

    pub fn last(&self) -> Option<DateTime<Utc>> {
        self.frames.last().map(|f| f.at)
    }
}

/// Builds a pack. `events` are input buckets that fall inside the window.
pub fn build(
    start: DateTime<Utc>,
    end: DateTime<Utc>,
    frames: &[Frame],
    events: &[UiEventBucket],
    categories: &[Category],
    dedupe_hamming: u32,
) -> EvidencePack {
    let mut pack = EvidencePack {
        window: Span { start, end },
        categories: categories
            .iter()
            .map(|c| CategoryHint {
                id: c.id.clone(),
                name: c.name.clone(),
                description: c.description.clone(),
            })
            .collect(),
        intention: None,
        notes: vec![],
        signals: vec![],
        frames: vec![],
        gaps: vec![],
        observed_minutes: 0,
    };

    let mut kept: Vec<FrameEvidence> = Vec::new();
    let mut prev: Option<&Frame> = None;
    for f in frames
        .iter()
        .filter(|f| f.captured_at >= start && f.captured_at < end)
    {
        let duplicate = prev
            .map(|p| {
                p.idle == f.idle
                    && f.captured_at - p.captured_at <= Duration::minutes(GAP_MINUTES)
                    && util::hamming(p.visual_hash, f.visual_hash) <= dedupe_hamming
                    && util::hamming(p.simhash, f.simhash) <= dedupe_hamming
                    && p.app == f.app
                    && p.window == f.window
            })
            .unwrap_or(false);
        if duplicate {
            if let Some(last) = kept.last_mut() {
                last.repeats = last.repeats.saturating_add(1);
                last.until = Some(f.captured_at);
            }
            prev = Some(f);
            continue;
        }
        kept.push(frame_evidence(f, events));
        prev = Some(f);
    }

    // Bound the pack while always keeping the first and last observations.
    if kept.len() > MAX_FRAMES {
        let step = (kept.len() as f64 / MAX_FRAMES as f64).ceil() as usize;
        let mut sampled = Vec::with_capacity(MAX_FRAMES + 1);
        for (i, f) in kept.iter().enumerate() {
            if i == 0 || i + 1 == kept.len() || i % step == 0 {
                sampled.push(f.clone());
            }
        }
        kept = sampled;
    }

    pack.gaps = gaps_of(&kept);
    pack.observed_minutes = observed_minutes(&kept);
    pack.frames = kept;
    pack
}

fn frame_evidence(f: &Frame, events: &[UiEventBucket]) -> FrameEvidence {
    let bucket_start = f.captured_at - Duration::seconds(30);
    let at = f.captured_at;
    let mut clicks = 0;
    let mut keys = 0;
    for e in events {
        if e.at >= bucket_start && e.at <= at {
            clicks += e.clicks;
            keys += e.keys;
        }
    }
    FrameEvidence {
        at,
        app: f.app.clone(),
        window: f.window.clone(),
        url: f.url.clone(),
        document: f.document.clone(),
        open: open_element(&f.elements),
        text: text_samples(f.text.as_deref().unwrap_or("")),
        clicks,
        keys,
        idle: f.idle,
        repeats: 0,
        until: None,
    }
}

/// Picks the "open object" from a flattened tree: prefer a document/web-area
/// role, otherwise the longest text on the deepest node.
fn open_element(elements: &[Element]) -> Option<String> {
    let preferred = elements.iter().find(|e| {
        let r = e.role.to_lowercase();
        (r.contains("document")
            || r.contains("webarea")
            || r.contains("textarea")
            || r.contains("textfield"))
            && !e.text.trim().is_empty()
    });
    let chosen = preferred.or_else(|| {
        elements
            .iter()
            .filter(|e| !e.text.trim().is_empty())
            .max_by_key(|e| (e.depth, e.text.len()))
    })?;
    Some(util::clip(chosen.text.trim(), 160))
}

fn text_samples(text: &str) -> Vec<String> {
    let mut lines: Vec<&str> = text
        .lines()
        .map(|l| l.trim())
        .filter(|l| l.chars().count() > 3)
        .collect();
    if lines.is_empty() {
        return vec![];
    }
    // Longest lines carry the most signal; keep their original order.
    let mut ranked: Vec<(usize, usize)> = lines
        .iter()
        .enumerate()
        .map(|(i, l)| (l.chars().count(), i))
        .collect();
    ranked.sort_by_key(|(len, _)| std::cmp::Reverse(*len));
    ranked.truncate(4);
    ranked.sort_by_key(|(_, i)| *i);
    let mut used = 0usize;
    let mut out = Vec::new();
    for (_, i) in ranked {
        let line = util::clean_text(lines[i], 280);
        if line.is_empty() {
            continue;
        }
        if used + line.len() > MAX_TEXT_PER_FRAME {
            break;
        }
        used += line.len();
        out.push(line);
    }
    lines.clear();
    out
}

fn gaps_of(frames: &[FrameEvidence]) -> Vec<Span> {
    let mut gaps = Vec::new();
    for pair in frames.windows(2) {
        let previous_end = pair[0].until.unwrap_or(pair[0].at);
        if pair[1].at - previous_end > Duration::minutes(GAP_MINUTES) {
            gaps.push(Span {
                start: previous_end,
                end: pair[1].at,
            });
        }
    }
    gaps
}

fn observed_minutes(frames: &[FrameEvidence]) -> u32 {
    if frames.is_empty() {
        return 0;
    }
    let mut total = frames
        .iter()
        .map(|f| (f.until.unwrap_or(f.at) - f.at).num_seconds())
        .sum::<i64>();
    for pair in frames.windows(2) {
        let previous_end = pair[0].until.unwrap_or(pair[0].at);
        let d = (pair[1].at - previous_end).num_seconds();
        if d <= GAP_MINUTES * 60 {
            total += d.max(0);
        }
    }
    (total / 60) as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::TextSource;
    use chrono::TimeZone;

    fn mk(at: DateTime<Utc>, app: &str, text: &str) -> Frame {
        Frame {
            id: at.to_rfc3339(),
            captured_at: at,
            app: Some(app.into()),
            window: Some(format!("{app} window")),
            url: None,
            document: None,
            focused: true,
            device: None,
            text: Some(text.into()),
            text_source: TextSource::Accessibility,
            snapshot_path: None,
            content_hash: String::new(),
            simhash: util::simhash(text),
            idle: false,
            trigger: crate::model::CaptureTrigger::Timer,
            visual_hash: 0,
            elements: vec![],
        }
    }

    #[test]
    fn repeated_screens_collapse() {
        let t0 = Utc.with_ymd_and_hms(2026, 3, 1, 10, 0, 0).unwrap();
        let frames: Vec<Frame> = (0..10)
            .map(|i| mk(t0 + Duration::minutes(i), "Code", "same editor content"))
            .collect();
        let pack = build(t0, t0 + Duration::minutes(15), &frames, &[], &[], 6);
        assert_eq!(pack.frames.len(), 1);
        assert_eq!(pack.frames[0].repeats, 9);
        assert_eq!(pack.frames[0].until, Some(t0 + Duration::minutes(9)));
    }

    #[test]
    fn gaps_split_observed_intervals() {
        let t0 = Utc.with_ymd_and_hms(2026, 3, 1, 10, 0, 0).unwrap();
        let frames = vec![
            mk(t0, "Code", "a"),
            mk(t0 + Duration::minutes(2), "Code", "b"),
            mk(t0 + Duration::minutes(20), "Slack", "c"),
        ];
        let pack = build(t0, t0 + Duration::minutes(30), &frames, &[], &[], 0);
        let intervals = pack.observed_intervals();
        assert_eq!(intervals.len(), 2);
        assert_eq!(pack.gaps.len(), 1);
    }

    #[test]
    fn hash_is_stable() {
        let t0 = Utc.with_ymd_and_hms(2026, 3, 1, 10, 0, 0).unwrap();
        let frames = vec![mk(t0, "Code", "hello")];
        let a = build(t0, t0 + Duration::minutes(15), &frames, &[], &[], 0);
        let b = build(t0, t0 + Duration::minutes(15), &frames, &[], &[], 0);
        assert_eq!(a.hash(), b.hash());
    }
}
