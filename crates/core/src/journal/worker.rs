//! The journal worker: windows in, validated cards out.

use std::sync::Arc;

use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde_json::Value;

use super::prompt;
use super::schema::{CARDS_PROMPT_VERSION, RECAP_PROMPT_VERSION, TEXT_PROMPT_VERSION};
use super::validate;
use crate::config::Config;
use crate::db::Db;
use crate::error::{CoreError, Result};
use crate::evidence;
use crate::llm::LlmClient;
use crate::model::*;
use crate::util::{self, DayClock};

#[derive(Debug, Clone)]
pub struct TickReport {
    pub started: bool,
    pub window_start: DateTime<Utc>,
    pub window_end: DateTime<Utc>,
    pub status: WindowStatus,
    pub cards: usize,
    pub issues: Vec<String>,
    pub error: Option<String>,
}

impl TickReport {
    fn idle(start: DateTime<Utc>, end: DateTime<Utc>) -> Self {
        Self {
            started: false,
            window_start: start,
            window_end: end,
            status: WindowStatus::Idle,
            cards: 0,
            issues: vec![],
            error: None,
        }
    }
}

pub struct Journal {
    pub(super) db: Arc<Db>,
    pub(super) config: Arc<Config>,
    pub(super) llm: Arc<dyn LlmClient>,
    gate: tokio::sync::Mutex<()>,
}

impl Journal {
    pub fn new(db: Arc<Db>, config: Arc<Config>, llm: Arc<dyn LlmClient>) -> Self {
        Self {
            db,
            config,
            llm,
            gate: Default::default(),
        }
    }

    pub fn clock(&self) -> DayClock {
        DayClock {
            day_start_hour: self.config.journal.day_start_hour,
            utc_offset_minutes: self.config.journal.utc_offset_minutes,
        }
    }

    fn window_len(&self) -> Duration {
        Duration::minutes(self.config.journal.window_minutes.max(1))
    }

    /// Processes at most one pending window.
    pub async fn tick(&self, now: DateTime<Utc>) -> Result<TickReport> {
        if !self.config.journal.enabled {
            return Ok(TickReport::idle(now, now));
        }
        self.db
            .finalize_before(now - Duration::minutes(self.config.journal.trailing_minutes))?;
        if matches!(
            self.config.llm.provider.as_str(),
            "zen" | "go" | "slava" | "responses"
        ) && self
            .db
            .state_get(&format!("{}_retry_after", self.config.llm.provider))?
            .and_then(|v| util::parse_ts(&v))
            .is_some_and(|until| until > now)
        {
            return Ok(TickReport::idle(now, now));
        }

        let len = self.window_len();
        let latest = align_down(now, len) - len;
        let mut start = self
            .db
            .state_get("cursor")?
            .and_then(|s| util::parse_ts(&s))
            .unwrap_or(latest);
        // Jump over sleep, retaining the tail of a frame crossing a window boundary.
        if start < latest {
            let next = self
                .db
                .next_frame(start - self.config.capture.continuity())?;
            start = start.max(next.map_or(latest, |t| align_down(t, len).min(latest)));
            self.db.state_set("cursor", &util::ts(start))?;
        }
        // Give the latest complete window one turn before retries and backlog.
        if start <= latest && self.db.window_by_span(latest, latest + len)?.is_none() {
            let report = self.process_window(latest, latest + len, now).await?;
            if start == latest {
                self.db.state_set("cursor", &util::ts(latest + len))?;
            }
            return Ok(report);
        }

        // A provider error or a crash must not leave a permanent hole. Retry the
        // oldest unfinished window first; after maxAttempts it is skipped.
        if let Some(window) = self
            .db
            .next_unfinished_window(self.config.journal.max_attempts)?
        {
            return self
                .process_window(window.start_at, window.end_at, now)
                .await;
        }

        let end = start + len;

        if end > now {
            if self.config.llm.provider != "mock" && self.llm.ready() {
                if let Err(e) = self.refresh_groups(now).await {
                    tracing::warn!("calendar groups: {e}");
                }
            }
            return Ok(TickReport::idle(start, end));
        }

        let report = self.process_window(start, end, now).await?;
        self.db.state_set("cursor", &util::ts(end))?;
        Ok(report)
    }

    pub async fn process_window(
        &self,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> Result<TickReport> {
        self.process(start, end, now, false).await
    }

    pub(crate) async fn process(
        &self,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
        now: DateTime<Utc>,
        force: bool,
    ) -> Result<TickReport> {
        let _guard = self.gate.lock().await;
        let use_scenes = matches!(
            self.config.llm.provider.as_str(),
            "mock" | "zen" | "go" | "slava" | "responses"
        );
        let from = if use_scenes {
            start - self.config.capture.continuity()
        } else {
            start
        };
        let mut frames = self.db.frames_between(from, end)?;
        let skip = frames
            .partition_point(|f| f.captured_at < start)
            .saturating_sub(1);
        frames.drain(..skip);
        let signals = self.db.signals_between(start, end)?;
        let scenes = if use_scenes && !frames.is_empty() {
            let first = frames[0].captured_at;
            let mut scenes = super::scenes::group(
                &frames,
                &self.db.capture_events_between(first, end)?,
                &self.db.input_between(first, end)?,
                &self.config,
                start,
                end,
                self.db.next_frame(end)?,
            );
            for scene in &mut scenes {
                scene.attach(&signals);
            }
            Some(scenes)
        } else {
            None
        };
        let mut report = TickReport {
            started: true,
            window_start: start,
            window_end: end,
            status: WindowStatus::Pending,
            cards: 0,
            issues: vec![],
            error: None,
        };
        if frames.is_empty() || scenes.as_ref().is_some_and(Vec::is_empty) {
            report.status = WindowStatus::Idle;
            self.save_window(start, end, WindowStatus::Idle, 0, "", None)?;
            return Ok(report);
        }

        let categories = self.db.categories()?;
        let mut pack = evidence::build(
            start,
            end,
            &frames,
            &self.db.input_between(start, end)?,
            &categories,
            self.config.capture.dedupe_hamming,
        );
        if !use_scenes {
            pack.signals = crate::signals::runs(&signals, start, end);
        }
        let hash = util::hash_hex(&serde_json::to_vec(&(
            pack.hash(),
            &scenes,
            &self.config.llm.provider,
            self.llm.model(),
            self.config.journal.vision_frames,
            CARDS_PROMPT_VERSION,
        ))?);
        let existing = self.db.window_by_span(start, end)?;
        if let Some(w) = &existing {
            if !force && w.status == WindowStatus::Done && w.evidence_hash == hash {
                report.status = WindowStatus::Done;
                report.cards = self.db.cards_between(start, end)?.len();
                return Ok(report);
            }
        }
        let attempt = existing.as_ref().map(|w| w.attempt).unwrap_or(0) + 1;

        if !use_scenes && pack.frames.len() < 2 && pack.observed_minutes < 1 {
            report.status = WindowStatus::SkippedShort;
            self.save_window(start, end, WindowStatus::SkippedShort, attempt, &hash, None)?;
            return Ok(report);
        }

        let mut model = self.llm.model().to_string();
        self.save_window(start, end, WindowStatus::Processing, attempt, &hash, None)?;
        let window_id = self
            .db
            .window_by_span(start, end)?
            .ok_or_else(|| CoreError::journal("Missing journal window"))?
            .id;

        let mut issues = Vec::new();
        let mut generated: Option<Vec<GeneratedCard>> = None;
        let mut last_raw = String::new();
        let mut last_error = String::new();
        let max_repairs = self.config.journal.max_attempts.saturating_sub(1).max(1);

        if let Some(scenes) = scenes {
            let timer = std::time::Instant::now();
            match super::scenes::analyze(&scenes, &self.config, self.llm.as_ref()).await {
                Ok((cards, producer)) => {
                    generated = Some(cards);
                    model = producer;
                }
                Err(err) => last_error = err.to_string(),
            }
            self.record_run(
                "scenes",
                &model,
                CARDS_PROMPT_VERSION,
                Some(window_id.clone()),
                serde_json::to_vec(&scenes)?.len(),
                serde_json::to_vec(&generated)?.len(),
                timer.elapsed().as_millis() as u64,
                generated.is_some(),
                generated.is_none().then_some(last_error.as_str()),
            )?;
        } else {
            for round in 0..=max_repairs {
                let request = if round == 0 {
                    prompt::cards_request(&pack, &self.config)
                } else {
                    prompt::repair_request(&pack, &last_raw, &issues, &self.config)
                };
                let input_chars = request.user.len() + request.system.len();
                match self.llm.complete(request).await {
                    Ok(resp) => {
                        last_raw = resp.text.clone();
                        self.record_run(
                            "cards",
                            &model,
                            CARDS_PROMPT_VERSION,
                            Some(existing_id(&existing, start)),
                            input_chars,
                            resp.text.len(),
                            resp.latency_ms,
                            true,
                            None,
                        )?;
                        match validate::parse_cards(&resp.text) {
                            Ok(cards) => {
                                issues = validate::validate(&cards, &pack, &categories);
                                if issues.is_empty() {
                                    generated = Some(cards);
                                    break;
                                }
                            }
                            Err(e) => {
                                issues = vec![validate::Issue {
                                    code: "bad_json".into(),
                                    message: e.to_string(),
                                }];
                                last_error = e.to_string();
                            }
                        }
                    }
                    Err(e) => {
                        last_error = e.to_string();
                        self.record_run(
                            "cards",
                            &model,
                            CARDS_PROMPT_VERSION,
                            Some(existing_id(&existing, start)),
                            input_chars,
                            0,
                            0,
                            false,
                            Some(&last_error),
                        )?;
                        issues = vec![validate::Issue {
                            code: "provider_error".into(),
                            message: last_error.clone(),
                        }];
                        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                    }
                }
            }
        }
        let Some(generated) = generated else {
            let msg = if last_error.is_empty() {
                format!(
                    "model output failed validation: {}",
                    issues
                        .iter()
                        .map(|i| format!("{} ({})", i.code, i.message))
                        .collect::<Vec<_>>()
                        .join("; ")
                )
            } else {
                last_error
            };
            report.status = WindowStatus::Failed;
            report.issues = issues
                .iter()
                .map(|i| format!("{}: {}", i.code, i.message))
                .collect();
            report.error = Some(msg.clone());
            if matches!(
                self.config.llm.provider.as_str(),
                "zen" | "go" | "slava" | "responses"
            ) && msg.contains("429")
            {
                self.db.state_set(
                    &format!("{}_retry_after", self.config.llm.provider),
                    &util::ts(Utc::now() + Duration::minutes(30)),
                )?;
            }
            self.save_window(start, end, WindowStatus::Failed, attempt, &hash, Some(&msg))?;
            return Ok(report);
        };

        let state = if end > now - Duration::minutes(self.config.journal.trailing_minutes) {
            CardState::Provisional
        } else {
            CardState::Final
        };
        let clock = self.clock();
        let mut cards = validate::build_cards(
            &generated,
            &pack,
            &clock,
            &model,
            CARDS_PROMPT_VERSION,
            state,
        );

        if use_scenes {
            for card in &mut cards {
                card.active_minutes = if card.category == "idle" {
                    0
                } else {
                    ((card.end - card.start).num_seconds() as f64 / 60.).round() as u32
                };
            }
        } else if self.config.journal.text_pass && !cards.is_empty() {
            for card in cards.iter_mut().take(8) {
                let req = prompt::text_request(card, &pack, &self.config);
                let input_chars = req.user.len() + req.system.len();
                if let Ok(resp) = self.llm.complete(req).await {
                    let _ = self.record_run(
                        "text",
                        &model,
                        TEXT_PROMPT_VERSION,
                        None,
                        input_chars,
                        resp.text.len(),
                        resp.latency_ms,
                        true,
                        None,
                    );
                    if let Ok(v) = validate::extract_json(&resp.text) {
                        apply_text(card, &v);
                    }
                }
            }
        }

        self.db.replace_window_cards(&window_id, &cards)?;
        report.status = WindowStatus::Done;
        report.cards = cards.len();
        report.issues = issues
            .iter()
            .map(|i| format!("{}: {}", i.code, i.message))
            .collect();
        Ok(report)
    }

    fn save_window(
        &self,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
        status: WindowStatus,
        attempt: u32,
        hash: &str,
        error: Option<&str>,
    ) -> Result<()> {
        let existing = self.db.window_by_span(start, end)?;
        let w = JournalWindow {
            id: existing
                .as_ref()
                .map(|w| w.id.clone())
                .unwrap_or_else(|| uuid::Uuid::now_v7().to_string()),
            start_at: start,
            end_at: end,
            status,
            attempt,
            evidence_hash: hash.to_string(),
            prompt_version: CARDS_PROMPT_VERSION.into(),
            model: self.llm.model().to_string(),
            error: error.map(|s| s.to_string()),
        };
        self.db.upsert_window(&w)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn record_run(
        &self,
        kind: &str,
        model: &str,
        prompt_version: &str,
        window_id: Option<String>,
        input_chars: usize,
        output_chars: usize,
        latency_ms: u64,
        ok: bool,
        error: Option<&str>,
    ) -> Result<()> {
        self.db.insert_run(&RunRecord {
            id: uuid::Uuid::now_v7().to_string(),
            kind: kind.into(),
            model: model.into(),
            prompt_version: prompt_version.into(),
            window_id,
            input_chars,
            output_chars,
            latency_ms,
            ok,
            error: error.map(|s| s.to_string()),
            created_at: Utc::now(),
        })
    }

    pub async fn generate_recap(&self, day: NaiveDate) -> Result<Recap> {
        let clock = self.clock();
        let (start, end) = clock.bounds(day);
        let cards = self.db.cards_between(start, end)?;
        if cards.is_empty() {
            return Err(CoreError::journal(format!("no cards for {day}")));
        }
        let cards_hash = cards_hash(&cards);
        if let Some(existing) = self.db.recap(day)? {
            if existing.cards_hash == cards_hash && existing.status == "ready" {
                return Ok(existing);
            }
        }
        let model = self.llm.model().to_string();
        let req = prompt::recap_request(day, &cards, &self.config);
        let input_chars = req.user.len() + req.system.len();
        let resp = self
            .llm
            .complete(req)
            .await
            .map_err(|e| CoreError::llm(e.to_string()))?;
        let value = validate::extract_json(&resp.text)?;
        let generated: GeneratedRecap = serde_json::from_value(value)
            .map_err(|e| CoreError::journal(format!("recap shape: {e}")))?;
        let recap = Recap {
            day,
            summary: generated.summary.trim().to_string(),
            done: generated.done.into_iter().take(4).collect(),
            next: generated.next.into_iter().take(4).collect(),
            focus_note: generated.focus_note.trim().to_string(),
            card_lines: generated.card_lines,
            cards_hash,
            status: "ready".into(),
            model: model.clone(),
            prompt_version: RECAP_PROMPT_VERSION.into(),
            error: None,
            generated_at: Utc::now(),
        };
        self.db.save_recap(&recap)?;
        self.record_run(
            "recap",
            &model,
            RECAP_PROMPT_VERSION,
            None,
            input_chars,
            resp.text.len(),
            resp.latency_ms,
            true,
            None,
        )?;
        Ok(recap)
    }
}

fn apply_text(card: &mut ActivityCard, v: &Value) {
    if let Some(title) = v.get("title").and_then(|t| t.as_str()) {
        if !title.trim().is_empty() {
            card.title = util::clip(title.trim(), 64);
        }
    }
    if let Some(summary) = v.get("summary").and_then(|t| t.as_str()) {
        if !summary.trim().is_empty() {
            card.summary = summary.trim().to_string();
        }
    }
    if let Some(detailed) = v.get("detailedSummary").and_then(|t| t.as_str()) {
        if !detailed.trim().is_empty() {
            card.detailed_summary = detailed.trim().to_string();
        }
    }
}

fn existing_id(w: &Option<JournalWindow>, _start: DateTime<Utc>) -> String {
    w.as_ref().map(|w| w.id.clone()).unwrap_or_default()
}

pub fn cards_hash(cards: &[ActivityCard]) -> String {
    let basis: Vec<Value> = cards
        .iter()
        .map(|c| {
            serde_json::json!({
                "start": util::ts(c.start),
                "end": util::ts(c.end),
                "title": c.display_title(),
                "category": c.display_category(),
            })
        })
        .collect();
    util::hash_hex(serde_json::to_vec(&basis).unwrap_or_default().as_slice())
}

fn align_down(at: DateTime<Utc>, step: Duration) -> DateTime<Utc> {
    let secs = step.num_seconds().max(1);
    let ts = at.timestamp();
    DateTime::from_timestamp(ts - ts.rem_euclid(secs), 0).unwrap_or(at)
}

/// Convenience for the daemon demo command: build a full synthetic day.
pub async fn run_day(
    db: &Db,
    config: &Config,
    llm: Arc<dyn LlmClient>,
    day: NaiveDate,
) -> Result<usize> {
    let clock = DayClock {
        day_start_hour: config.journal.day_start_hour,
        utc_offset_minutes: config.journal.utc_offset_minutes,
    };
    let (start, end) = clock.bounds(day);
    run_range(db, config, llm, start, end).await
}

/// Processes every journal window in `[start, end)`. Used by `run_day` and by
/// scenario experiments that only care about a slice of the day.
pub async fn run_range(
    db: &Db,
    config: &Config,
    llm: Arc<dyn LlmClient>,
    start: DateTime<Utc>,
    end: DateTime<Utc>,
) -> Result<usize> {
    let journal = Journal::new(Arc::new(db.try_clone()?), Arc::new(config.clone()), llm);
    let step = Duration::minutes(config.journal.window_minutes.max(1));
    let mut cursor = start;
    let mut total = 0;
    while cursor < end {
        let next = (cursor + step).min(end);
        // Treat the whole range as already in the past so cards are final, not provisional.
        let report = journal
            .process_window(cursor, next, end + Duration::hours(1))
            .await?;
        total += report.cards;
        cursor = next;
    }
    Ok(total)
}

impl Db {
    /// Cheap handle for background tasks that need `'static` ownership.
    pub fn try_clone(&self) -> Result<Db> {
        Db::open(self.path())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::llm;
    use crate::model::{Frame, TextSource};
    use crate::snapshot::SnapshotStore;
    use chrono::TimeZone;

    fn frame(at: DateTime<Utc>, app: &str, text: &str) -> Frame {
        Frame {
            id: uuid::Uuid::now_v7().to_string(),
            captured_at: at,
            app: Some(app.into()),
            window: Some(format!("{app} — project")),
            url: None,
            document: None,
            focused: true,
            device: None,
            text: Some(text.into()),
            text_source: TextSource::Accessibility,
            snapshot_path: None,
            content_hash: util::hash_hex(text.as_bytes()),
            simhash: util::simhash(text) ^ (at.timestamp() as u64), // force distinct frames
            idle: false,
            trigger: crate::model::CaptureTrigger::Timer,
            visual_hash: 0,
            elements: vec![],
        }
    }

    #[tokio::test]
    async fn wake_skips_empty_night_and_processes_latest_before_backlog() {
        let db = Arc::new(Db::in_memory().unwrap());
        let now = Utc.with_ymd_and_hms(2026, 12, 29, 10, 56, 0).unwrap();
        let wake = now - Duration::minutes(46);
        db.state_set("cursor", &util::ts(now - Duration::hours(12)))
            .unwrap();
        for at in [wake, now - Duration::minutes(15)] {
            db.insert_frame(&frame(at, "Code", "project"), &[]).unwrap();
        }
        let cfg = Config::default();
        let journal = Journal::new(db.clone(), Arc::new(cfg.clone()), llm::build(&cfg));
        let fresh = journal.tick(now).await.unwrap();
        assert_eq!(fresh.window_start, now - Duration::minutes(26));
        assert_eq!(fresh.cards, 1);
        let older = journal.tick(now).await.unwrap();
        assert_eq!(older.window_start, now - Duration::minutes(56));
        assert_eq!(older.cards, 1);
        journal.tick(now + Duration::hours(1)).await.unwrap();
        assert!(
            db.cards_between(wake, now)
                .unwrap()
                .iter()
                .all(|c| c.state == CardState::Final)
        );
    }

    #[tokio::test]
    async fn preview_keeps_one_run_across_app_changes_and_excludes_analyzed_time() {
        let dir = tempfile::tempdir().unwrap();
        let engine = crate::Engine::open(Config {
            data_dir: dir.path().to_owned(),
            ..Default::default()
        })
        .unwrap();
        let t = Utc.with_ymd_and_hms(2025, 1, 1, 10, 0, 0).unwrap();
        for (s, app) in [(0, "A"), (300, "B"), (620, "C"), (940, "D"), (1030, "E")] {
            engine
                .db
                .insert_frame(&frame(t + Duration::seconds(s), app, "work"), &[])
                .unwrap();
        }
        let day = engine.clock().day_of(t);
        let raw = || {
            engine
                .day_timeline(day)
                .unwrap()
                .spans
                .into_iter()
                .filter(|s| s.kind == "raw")
                .collect::<Vec<_>>()
        };
        assert_eq!(raw().len(), 1);
        let end = t + Duration::minutes(15);
        engine.journal.process_window(t, end, end).await.unwrap();
        let remaining = raw();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].start, end);
        assert_eq!(remaining[0].app.as_deref(), Some("E"));
    }

    #[tokio::test]
    async fn idle_player_is_visible_only_during_playback() {
        use crate::signals::{Media, Player, Sample};
        let db = Arc::new(Db::in_memory().unwrap());
        let cfg = Config::default();
        let journal = Journal::new(db.clone(), Arc::new(cfg.clone()), llm::build(&cfg));
        let start = Utc.with_ymd_and_hms(2026, 12, 29, 10, 0, 0).unwrap();
        for (i, state) in ["playing", "paused"].iter().enumerate() {
            let at = start + Duration::minutes(i as i64 * 3);
            let mut f = frame(at, "VLC", "movie");
            f.idle = true;
            db.insert_frame(&f, &[]).unwrap();
            db.insert_signal(&Sample {
                at,
                foreground: "VLC".into(),
                input: None,
                media: Media {
                    players: Some(vec![Player {
                        app: "VLC".into(),
                        state: state.to_string(),
                        title: "Movie".into(),
                        artist: String::new(),
                    }]),
                    ..Default::default()
                },
            })
            .unwrap();
        }
        let end = start + Duration::minutes(15);
        journal.process_window(start, end, end).await.unwrap();
        let cards = db.cards_between(start, end).unwrap();
        assert_eq!(cards.len(), 2);
        assert_eq!(cards[0].category, "personal");
        assert_eq!(cards[1].category, "idle");
    }

    #[tokio::test]
    async fn screenshot_reaches_vision_and_times_stay_local() {
        struct Vision;
        #[async_trait::async_trait]
        impl LlmClient for Vision {
            fn ready(&self) -> bool {
                true
            }
            fn model(&self) -> &str {
                "best-free"
            }
            async fn complete(&self, req: llm::LlmRequest) -> Result<llm::LlmResponse> {
                assert!(req.user.contains("#0"));
                assert!(!req.user.contains(".jpg"));
                let img = image::load_from_memory(&req.jpeg.unwrap()).unwrap();
                assert_eq!(img.width(), 512);
                Ok(llm::LlmResponse{model:"vision".into(),latency_ms:1,text:r#"{"blocks":[{"first":0,"last":0,"title":"Video","summary":"Demo","category":"personal"}]}"#.into()})
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = Config {
            data_dir: dir.path().to_owned(),
            ..Default::default()
        };
        cfg.llm.provider = "zen".into();
        let store = SnapshotStore::new(cfg.snapshots_dir());
        let mut bytes = vec![];
        image::codecs::jpeg::JpegEncoder::new(&mut bytes)
            .encode_image(&image::RgbImage::new(80, 45))
            .unwrap();
        let db = Arc::new(Db::open(&dir.path().join("db.sqlite")).unwrap());
        let t = Utc.with_ymd_and_hms(2026, 3, 1, 10, 0, 0).unwrap();
        let end = t + Duration::minutes(15);
        let mut f = frame(t, "VLC", "");
        f.snapshot_path = Some(store.put(&bytes).unwrap());
        db.insert_frame(&f, &[]).unwrap();
        let journal = Journal::new(db.clone(), Arc::new(cfg), Arc::new(Vision));
        journal.process_window(t, end, end).await.unwrap();
        let cards = db.cards_between(t, end).unwrap();
        assert_eq!(cards[0].title, "Video");
        assert_eq!(cards[0].start, t);
        assert_eq!(cards[0].end, t + Duration::seconds(20));
    }

    #[tokio::test]
    async fn rebuild_respects_lock_gaps_edits_and_provider_failure() {
        let dir = tempfile::tempdir().unwrap();
        let db = Arc::new(Db::open(&dir.path().join("db.sqlite")).unwrap());
        let t = Utc.with_ymd_and_hms(2026, 3, 1, 10, 0, 0).unwrap();
        let end = t + Duration::minutes(15);
        for i in [0, 3, 4] {
            db.insert_frame(&frame(t + Duration::minutes(i), "Code", "project"), &[])
                .unwrap();
        }
        db.insert_capture_event(&CaptureEvent {
            at: t + Duration::minutes(1),
            kind: "screen_locked".into(),
            detail: String::new(),
        })
        .unwrap();
        let mut cfg = Config::default();
        let journal = Journal::new(db.clone(), Arc::new(cfg.clone()), llm::build(&cfg));
        journal.process_window(t, end, end).await.unwrap();
        let old = db.cards_between(t, end).unwrap();
        assert_eq!(old.len(), 2);
        assert_eq!(old[0].end, t + Duration::minutes(1));
        assert_eq!(old[1].start, t + Duration::minutes(3));
        db.update_card_user(&old[0].id, Some("Edited".into()), None, None)
            .unwrap();
        cfg.llm.provider = "zen".into();
        cfg.llm.model = "invalid".into();
        let offline = Journal::new(db.clone(), Arc::new(cfg.clone()), llm::build(&cfg));
        assert!(
            offline
                .process(t, end, end, true)
                .await
                .unwrap()
                .error
                .is_some()
        );
        assert!(db.get_card(&old[1].id).unwrap().is_some());
        journal.process(t, end, end, true).await.unwrap();
        let new = db.cards_between(t, end).unwrap();
        assert_eq!(new.len(), 2);
        assert_eq!(new[0].display_title(), "Edited");
        assert_ne!(new[1].id, old[1].id);
        assert!(
            db.history(t, end)
                .unwrap()
                .iter()
                .any(|c| c.id == old[1].id)
        );
        assert_eq!(db.frame_count().unwrap(), 3);
    }

    #[tokio::test]
    async fn window_becomes_cards_and_is_idempotent() {
        let dir = tempfile::tempdir().unwrap();
        let config = Config {
            data_dir: dir.path().to_path_buf(),
            ..Config::default()
        };
        let db = Arc::new(Db::open(&dir.path().join("db.sqlite")).unwrap());
        let t0 = Utc.with_ymd_and_hms(2026, 3, 1, 10, 0, 0).unwrap();
        for i in 0..6 {
            db.insert_frame(
                &frame(
                    t0 + Duration::minutes(i * 2),
                    "Code",
                    "editing the journal worker",
                ),
                &[],
            )
            .unwrap();
        }
        let llm: Arc<dyn LlmClient> = Arc::new(llm::mock::MockLlm::new("mock"));
        let journal = Journal::new(db.clone(), Arc::new(config), llm);
        let report = journal
            .process_window(t0, t0 + Duration::minutes(15), t0 + Duration::hours(1))
            .await
            .unwrap();
        assert_eq!(report.status, WindowStatus::Done, "{:?}", report);
        assert!(report.cards >= 1);
        let cards = db.cards_between(t0, t0 + Duration::minutes(15)).unwrap();
        assert!(!cards.is_empty());
        // Same evidence → no new LLM run, cards unchanged.
        let report2 = journal
            .process_window(t0, t0 + Duration::minutes(15), t0 + Duration::hours(1))
            .await
            .unwrap();
        assert_eq!(report2.status, WindowStatus::Done);
        assert_eq!(report2.cards, cards.len());
        let _ = SnapshotStore::new(dir.path());
    }
}
