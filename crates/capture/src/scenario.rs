//! Replayable, hand-written days for journal experiments.
//!
//! A scenario is a list of non-overlapping segments. Each segment cycles through
//! one or more "screens" (app, window, URL, visible text) and expands into
//! capture frames at a fixed cadence. The output is ordinary [`CaptureSample`]s,
//! so a scenario goes through exactly the same ingestion, evidence and journal
//! pipeline as a real desktop.
//!
//! Times are either `HH:MM` on the scenario day (interpreted in
//! `utcOffsetMinutes`), or full RFC3339 timestamps. Segments may cross midnight.

use std::path::{Path, PathBuf};

use chrono::{DateTime, Duration, FixedOffset, NaiveDate, NaiveTime, TimeZone, Utc};
use serde::{Deserialize, Serialize};

use timetrace_core::Result;
use timetrace_core::error::CoreError;
use timetrace_core::model::{
    CaptureSample, CaptureTrigger, CapturedFrame, Element, TextSource, UiEventBucket,
};

const DEFAULT_INTERVAL_MINUTES: u64 = 3;
const MAX_LINES_PER_FRAME: usize = 4;
type ResolvedSegments<'a> = Vec<(DateTime<Utc>, DateTime<Utc>, &'a Segment)>;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Scenario {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// Wall-clock offset used by `HH:MM` times. Defaults to the machine's offset.
    #[serde(default)]
    pub utc_offset_minutes: Option<i32>,
    /// Optional day for `HH:MM` times; the `--day` argument wins.
    #[serde(default)]
    pub day: Option<NaiveDate>,
    pub segments: Vec<Segment>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Segment {
    pub start: String,
    pub end: String,
    /// Human label used by the experiment report, not by the engine.
    #[serde(default)]
    pub intent: String,
    /// Expected category, used by the experiment report.
    #[serde(default)]
    pub category: String,
    #[serde(default = "default_interval")]
    pub interval_minutes: u64,
    #[serde(default)]
    pub idle: bool,
    pub screens: Vec<Screen>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Screen {
    pub app: String,
    #[serde(default)]
    pub window: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub document: Option<String>,
    /// Visible text, one line per array entry.
    #[serde(default)]
    pub lines: Vec<String>,
    #[serde(default)]
    pub elements: Vec<Element>,
    #[serde(default)]
    pub clicks: Option<u32>,
    #[serde(default)]
    pub keys: Option<u32>,
    #[serde(default)]
    pub scroll: Option<u32>,
    /// Optional PNG path, relative to the scenario file.
    #[serde(default)]
    pub snapshot: Option<String>,
}

fn default_interval() -> u64 {
    DEFAULT_INTERVAL_MINUTES
}

impl Scenario {
    pub fn load(path: &Path) -> Result<Self> {
        let raw = std::fs::read_to_string(path)?;
        let scenario: Self = serde_json::from_str(&raw)
            .map_err(|e| CoreError::Invalid(format!("{}: {e}", path.display())))?;
        if scenario.segments.is_empty() {
            return Err(CoreError::Invalid(format!(
                "{} has no segments",
                path.display()
            )));
        }
        Ok(scenario)
    }

    /// Expands the scenario into capture samples. `day` overrides `scenario.day`
    /// for `HH:MM` times.
    pub fn samples(&self, day: Option<NaiveDate>, base_dir: &Path) -> Result<Vec<CaptureSample>> {
        let day = self.require_day(day)?;
        let offset = self.offset()?;
        let segments = self.resolved(day, offset)?;

        let mut out = Vec::new();
        for (start, end, segment) in segments {
            if segment.screens.is_empty() {
                return Err(CoreError::Invalid(format!(
                    "segment '{}' has no screens",
                    segment.intent
                )));
            }
            let step = Duration::minutes(segment.interval_minutes.max(1) as i64);
            let mut at = start;
            let mut tick = 0usize;
            while at < end {
                let screen = &segment.screens[tick % segment.screens.len()];
                out.push(self.sample(at, screen, tick, segment.idle, base_dir)?);
                at += step;
                tick += 1;
            }
        }
        Ok(out)
    }

    /// The scenario's own start and end, useful for a bounded replay.
    pub fn bounds(&self, day: Option<NaiveDate>) -> Result<(DateTime<Utc>, DateTime<Utc>)> {
        let day = self.require_day(day)?;
        let offset = self.offset()?;
        let segments = self.resolved(day, offset)?;
        let start = segments
            .first()
            .map(|(start, _, _)| *start)
            .ok_or_else(|| CoreError::Invalid("scenario has no segments".into()))?;
        let end = segments
            .iter()
            .map(|(_, end, _)| *end)
            .max()
            .unwrap_or(start);
        Ok((start, end))
    }

    /// Parses one `HH:MM` / RFC3339 moment in the scenario's timezone.
    pub fn moment(&self, raw: &str, day: Option<NaiveDate>) -> Result<DateTime<Utc>> {
        let day = self.require_day(day)?;
        self.parse_moment(raw, day, self.offset()?)
    }

    fn require_day(&self, day: Option<NaiveDate>) -> Result<NaiveDate> {
        day.or(self.day)
            .ok_or_else(|| CoreError::Invalid("scenario has no day (use --day)".into()))
    }

    fn offset(&self) -> Result<FixedOffset> {
        let offset = self.utc_offset_minutes.unwrap_or_else(local_offset_minutes);
        FixedOffset::east_opt(offset * 60)
            .ok_or_else(|| CoreError::Invalid(format!("bad utcOffsetMinutes {offset}")))
    }

    fn resolved(&self, day: NaiveDate, offset: FixedOffset) -> Result<ResolvedSegments<'_>> {
        let mut segments: ResolvedSegments<'_> = Vec::new();
        for segment in &self.segments {
            let start = self.parse_moment(&segment.start, day, offset)?;
            let mut end = self.parse_moment(&segment.end, day, offset)?;
            if end <= start {
                // `23:30` .. `01:30` means the next calendar day.
                end += Duration::days(1);
            }
            segments.push((start, end, segment));
        }
        segments.sort_by_key(|(start, _, _)| *start);
        for pair in segments.windows(2) {
            if pair[1].0 < pair[0].1 {
                return Err(CoreError::Invalid(format!(
                    "scenario segments overlap: {} and {}",
                    pair[0].2.intent, pair[1].2.intent
                )));
            }
        }
        Ok(segments)
    }

    fn parse_moment(
        &self,
        raw: &str,
        day: NaiveDate,
        offset: FixedOffset,
    ) -> Result<DateTime<Utc>> {
        let raw = raw.trim();
        if let Ok(parsed) = DateTime::parse_from_rfc3339(raw) {
            return Ok(parsed.with_timezone(&Utc));
        }
        let time = NaiveTime::parse_from_str(raw, "%H:%M")
            .or_else(|_| NaiveTime::parse_from_str(raw, "%H:%M:%S"))
            .map_err(|_| {
                CoreError::Invalid(format!("bad scenario time '{raw}' (use HH:MM or RFC3339)"))
            })?;
        offset
            .from_local_datetime(&day.and_time(time))
            .single()
            .map(|dt| dt.with_timezone(&Utc))
            .ok_or_else(|| CoreError::Invalid(format!("ambiguous scenario time '{raw}'")))
    }

    fn sample(
        &self,
        at: DateTime<Utc>,
        screen: &Screen,
        tick: usize,
        idle: bool,
        base_dir: &Path,
    ) -> Result<CaptureSample> {
        let text = compose_text(screen, tick);
        let elements = if screen.elements.is_empty() {
            default_elements(screen, &text)
        } else {
            screen.elements.clone()
        };
        let mut frame = CapturedFrame {
            captured_at: at,
            app: Some(screen.app.clone()),
            window: screen.window.clone(),
            url: screen.url.clone(),
            document: screen.document.clone(),
            focused: true,
            device: Some("scenario".into()),
            text: Some(text),
            text_source: TextSource::Accessibility,
            elements,
            snapshot_png: None,
            snapshot_path: None,
            snapshot_reuse: false,
            content_hash: String::new(),
            simhash: 0,
            idle,
            trigger: CaptureTrigger::Timer,
            visual_hash: 0,
        };
        if let Some(rel) = &screen.snapshot {
            let path = resolve(base_dir, rel);
            let bytes = std::fs::read(&path)
                .map_err(|e| CoreError::Invalid(format!("snapshot {}: {e}", path.display())))?;
            frame.snapshot_png = Some(bytes);
        }
        frame.seal();
        let events = vec![UiEventBucket {
            since_input_secs: None,
            at,
            clicks: if idle { 0 } else { screen.clicks.unwrap_or(2) },
            keys: if idle { 0 } else { screen.keys.unwrap_or(12) },
            scroll: if idle { 0 } else { screen.scroll.unwrap_or(1) },
        }];
        Ok(CaptureSample { frame, events })
    }
}

fn compose_text(screen: &Screen, tick: usize) -> String {
    let mut out = Vec::new();
    if let Some(window) = &screen.window {
        out.push(window.clone());
    }
    if let Some(url) = &screen.url {
        out.push(url.clone());
    }
    if let Some(document) = &screen.document {
        out.push(document.clone());
    }
    if screen.lines.is_empty() {
        return out.join("\n");
    }
    // Rotate a small window over the lines so consecutive observations differ
    // (the evidence pack will not collapse them into one frame) while each frame
    // still reads like a plausible screenshot.
    let len = screen.lines.len();
    let start = tick % len;
    for i in 0..len.min(MAX_LINES_PER_FRAME) {
        out.push(screen.lines[(start + i) % len].clone());
    }
    out.join("\n")
}

fn default_elements(screen: &Screen, text: &str) -> Vec<Element> {
    let mut elements = Vec::new();
    if let Some(window) = &screen.window {
        elements.push(Element {
            role: "AXWindow".into(),
            text: window.clone(),
            depth: 0,
            ..Default::default()
        });
    }
    for line in text
        .lines()
        .skip(if screen.window.is_some() { 1 } else { 0 })
    {
        if line.trim().is_empty() {
            continue;
        }
        elements.push(Element {
            role: "AXStaticText".into(),
            text: line.trim().to_string(),
            depth: 2,
            ..Default::default()
        });
    }
    elements
}

fn resolve(base_dir: &Path, rel: &str) -> PathBuf {
    let path = Path::new(rel);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        base_dir.join(path)
    }
}

fn local_offset_minutes() -> i32 {
    let now = chrono::Local::now();
    now.offset().local_minus_utc() / 60
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Timelike;

    fn scenario() -> Scenario {
        Scenario {
            name: "test".into(),
            description: String::new(),
            utc_offset_minutes: Some(180),
            day: None,
            segments: vec![
                Segment {
                    start: "09:00".into(),
                    end: "09:10".into(),
                    intent: "coding".into(),
                    category: "work".into(),
                    interval_minutes: 2,
                    idle: false,
                    screens: vec![Screen {
                        app: "Code".into(),
                        window: Some("src/main.rs".into()),
                        url: None,
                        document: None,
                        lines: vec!["fn main()".into(), "let x = 1;".into()],
                        elements: vec![],
                        clicks: None,
                        keys: None,
                        scroll: None,
                        snapshot: None,
                    }],
                },
                Segment {
                    start: "09:20".into(),
                    end: "10:00".into(),
                    intent: "meeting".into(),
                    category: "work".into(),
                    interval_minutes: 10,
                    idle: false,
                    screens: vec![Screen {
                        app: "Zoom".into(),
                        window: Some("Planning".into()),
                        url: None,
                        document: None,
                        lines: vec!["Алиса: покажу макет".into()],
                        elements: vec![],
                        clicks: None,
                        keys: None,
                        scroll: None,
                        snapshot: None,
                    }],
                },
            ],
        }
    }

    #[test]
    fn expands_segments_with_a_real_gap() {
        let day = NaiveDate::from_ymd_opt(2026, 12, 3).unwrap();
        let samples = scenario().samples(Some(day), Path::new(".")).unwrap();
        assert_eq!(samples.len(), 5 + 4);
        assert_eq!(samples[0].frame.captured_at.hour(), 6);
        let gap = samples[5].frame.captured_at - samples[4].frame.captured_at;
        assert!(gap >= Duration::minutes(5));
    }

    #[test]
    fn end_before_start_crosses_midnight() {
        let mut s = scenario();
        s.segments = vec![Segment {
            start: "23:30".into(),
            end: "01:30".into(),
            intent: "late".into(),
            category: "personal".into(),
            interval_minutes: 60,
            idle: false,
            screens: s.segments[0].screens.clone(),
        }];
        let day = NaiveDate::from_ymd_opt(2026, 12, 3).unwrap();
        let samples = s.samples(Some(day), Path::new(".")).unwrap();
        assert_eq!(samples.len(), 2);
        assert!(samples[1].frame.captured_at > samples[0].frame.captured_at);
    }
}
