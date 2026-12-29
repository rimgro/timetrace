//! The engine ties storage, capture ingestion, the journal worker and the API together.
//! It is UI-agnostic: desktop, web and mobile clients only see the HTTP contract.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::SystemTime;

use chrono::{DateTime, Duration, NaiveDate, Utc};

use crate::config::Config;
use crate::db::Db;
use crate::error::{CoreError, Result};
use crate::journal::{Journal, TickReport};
use crate::llm::{self, LlmClient};
use crate::model::*;
use crate::snapshot::SnapshotStore;
use crate::util::{self, DayClock};

pub struct Engine {
    pub config: Arc<Config>,
    pub db: Arc<Db>,
    pub llm: Arc<dyn LlmClient>,
    pub snapshots: SnapshotStore,
    pub journal: Journal,
    paused: AtomicBool,
    captured_backend: std::sync::Mutex<String>,
    permissions: std::sync::Mutex<Permissions>,
    ingested: AtomicU64,
    started_at: DateTime<Utc>,
}

impl Engine {
    pub fn open(config: Config) -> Result<Arc<Self>> {
        let config = Arc::new(config);
        let db = Arc::new(Db::open(&config.db_path())?);
        let llm = llm::build(&config);
        let journal = Journal::new(db.clone(), config.clone(), llm.clone());
        let snapshots = SnapshotStore::new(config.snapshots_dir());
        let paused = config.capture.paused;
        Ok(Arc::new(Self {
            config,
            db,
            llm,
            snapshots,
            journal,
            paused: AtomicBool::new(paused),
            captured_backend: std::sync::Mutex::new("off".into()),
            permissions: std::sync::Mutex::new(Permissions::default()),
            ingested: AtomicU64::new(0),
            started_at: Utc::now(),
        }))
    }

    pub fn clock(&self) -> DayClock {
        DayClock {
            day_start_hour: self.config.journal.day_start_hour,
            utc_offset_minutes: self.config.journal.utc_offset_minutes,
        }
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::Relaxed)
    }

    pub fn set_paused(&self, paused: bool) {
        let was = self.paused.swap(paused, Ordering::Relaxed);
        if was != paused {
            self.record_event(
                if paused {
                    "recording_paused"
                } else {
                    "recording_resumed"
                },
                "",
            );
        }
    }

    /// Records a point on the day timeline: recording state, screen lock or sleep.
    pub fn record_event(&self, kind: &str, detail: &str) {
        self.record_event_at(Utc::now(), kind, detail);
    }

    pub fn record_event_at(&self, at: DateTime<Utc>, kind: &str, detail: &str) {
        let event = CaptureEvent {
            at,
            kind: kind.to_string(),
            detail: detail.to_string(),
        };
        if let Err(err) = self.db.insert_capture_event(&event) {
            tracing::warn!("capture event {kind} was not stored: {err}");
        }
    }

    /// Records an app/window focus change. These are cheaper and more frequent
    /// than frames, so they live in `ui_events` and survive deduplication.
    pub fn record_focus_event(&self, kind: &str, app: &str, window: &str) {
        let event = FocusEvent {
            at: Utc::now(),
            kind: kind.to_string(),
            app: app.to_string(),
            window: window.to_string(),
        };
        if let Err(err) = self.db.insert_focus_event(&event) {
            tracing::warn!("focus event {kind} was not stored: {err}");
        }
    }

    /// The capture loop must not even record the name of an excluded app.
    pub fn is_excluded_app(&self, app: &str) -> bool {
        let app = app.to_lowercase();
        self.config
            .capture
            .excluded_apps
            .iter()
            .any(|a| !a.is_empty() && app.contains(&a.to_lowercase()))
    }

    /// Focus events only carry the app and window title, but a title can be as
    /// sensitive as a URL. Apply the same window filters the frame path uses.
    pub fn is_excluded_focus(&self, app: &str, window: &str) -> bool {
        if self.is_excluded_app(app) {
            return true;
        }
        let window = window.to_lowercase();
        self.config
            .capture
            .excluded_url_patterns
            .iter()
            .any(|p| wildcard_match(&p.to_lowercase(), &window))
    }

    pub fn set_capture_backend(&self, name: &str) {
        if let Ok(mut guard) = self.captured_backend.lock() {
            *guard = name.to_string();
        }
    }

    pub fn set_permissions(&self, permissions: Permissions) {
        if let Ok(mut guard) = self.permissions.lock() {
            *guard = permissions;
        }
    }

    pub fn permissions(&self) -> Permissions {
        self.permissions
            .lock()
            .map(|p| p.clone())
            .unwrap_or_default()
    }

    pub fn capture_backend(&self) -> String {
        self.captured_backend
            .lock()
            .map(|s| s.clone())
            .unwrap_or_else(|e| e.into_inner().to_string())
    }

    /// Persists a capture sample. Returns `None` when privacy filters or
    /// de-duplication drop it.
    pub fn ingest(&self, sample: CaptureSample) -> Result<Option<Frame>> {
        if self.is_paused() {
            return Ok(None);
        }
        let mut frame = sample.frame;
        if self.is_excluded(&frame) {
            return Ok(None);
        }
        frame.seal();

        let last = self.last_visible_frame()?;

        // Cheap duplicate guard: the capture backend may sample faster than the screen changes.
        // The pixel hash is part of it, or a visually different window with the
        // same title and text (two Finder windows, for example) would be lost.
        if let Some(last) = &last {
            let same_pixels = util::hamming(last.visual_hash, frame.visual_hash)
                <= self.config.capture.visual_change_threshold;
            if last.content_hash == frame.content_hash
                && last.app == frame.app
                && last.window == frame.window
                && same_pixels
                && sample.events.is_empty()
                && (frame.captured_at - last.captured_at) < Duration::seconds(30)
            {
                return Ok(None);
            }
        }

        if self.config.capture.keep_snapshots {
            // Text equality says nothing about pixels in players and canvas apps.
            if let Some(image) = frame.snapshot_png.take() {
                match self.snapshots.put(&image) {
                    Ok(rel) => frame.snapshot_path = Some(rel),
                    Err(err) => tracing::warn!("snapshot store failed: {err}"),
                }
            } else if frame.snapshot_reuse {
                // The screen only moved by a cursor blink or a clock digit; point
                // at the previous file instead of storing a near-duplicate.
                if let Some(last) = last.as_ref().filter(|l| {
                    l.app == frame.app
                        && l.window == frame.window
                        && util::hamming(l.visual_hash, frame.visual_hash) <= 3
                }) {
                    frame.snapshot_path = last.snapshot_path.clone();
                }
            }
        }

        let id = uuid::Uuid::now_v7().to_string();
        let stored = Frame {
            id: id.clone(),
            captured_at: frame.captured_at,
            app: frame.app,
            window: frame.window,
            url: frame.url,
            document: frame.document,
            focused: frame.focused,
            device: frame.device,
            text: frame
                .text
                .map(|t| util::clip(&t, self.config.capture.max_text_chars)),
            text_source: frame.text_source,
            snapshot_path: frame.snapshot_path,
            content_hash: frame.content_hash,
            simhash: frame.simhash,
            idle: frame.idle,
            trigger: frame.trigger,
            visual_hash: frame.visual_hash,
            elements: frame.elements,
        };
        self.db.insert_frame(&stored, &sample.events)?;
        self.ingested.fetch_add(1, Ordering::Relaxed);
        Ok(Some(stored))
    }

    fn last_visible_frame(&self) -> Result<Option<Frame>> {
        let now = Utc::now();
        let frames =
            self.db
                .frames_page(now - Duration::minutes(10), now + Duration::minutes(1), 1)?;
        Ok(frames.into_iter().next())
    }

    fn is_excluded(&self, frame: &CapturedFrame) -> bool {
        if self.is_excluded_app(frame.app.as_deref().unwrap_or("")) {
            return true;
        }
        let url = frame.url.as_deref().unwrap_or("").to_lowercase();
        let window = frame.window.as_deref().unwrap_or("").to_lowercase();
        self.config.capture.excluded_url_patterns.iter().any(|p| {
            let p = p.to_lowercase();
            wildcard_match(&p, &url) || wildcard_match(&p, &window)
        })
    }

    pub async fn tick(&self, now: DateTime<Utc>) -> Result<TickReport> {
        self.journal.tick(now).await
    }

    pub async fn recap(&self, day: NaiveDate) -> Result<Recap> {
        self.journal.generate_recap(day).await
    }

    pub fn day_journal(&self, day: NaiveDate) -> Result<DayJournal> {
        let cards = self.db.cards_for_day(day)?;
        let recap = self.db.recap(day)?;
        let categories = self.db.categories()?;
        let (active, distraction) = totals(&cards);
        let stats = stats_for(&cards, &categories, active, distraction);
        Ok(DayJournal {
            day,
            groups: self.journal.calendar_groups(day)?,
            cards,
            recap,
            categories,
            active_minutes: active,
            distraction_minutes: distraction,
            stats,
        })
    }

    pub fn week_journal(&self, end_day: NaiveDate) -> Result<WeekJournal> {
        let mut days = Vec::new();
        for i in (0..7).rev() {
            let day = end_day - chrono::Duration::days(i);
            days.push(self.day_journal(day)?);
        }
        Ok(WeekJournal { days })
    }

    pub fn week_dashboard(&self, end_day: NaiveDate) -> Result<WeekDashboard> {
        let mut days = Vec::new();
        let mut heatmap = Vec::new();
        let mut by_category: HashMap<String, CategoryTotal> = HashMap::new();
        let mut by_app: HashMap<String, AppTotal> = HashMap::new();
        let mut switches = 0;
        let mut longest = 0;
        let clock = self.clock();

        for i in (0..7).rev() {
            let day = end_day - chrono::Duration::days(i);
            let journal = self.day_journal(day)?;
            let stats = &journal.stats;
            days.push(DashboardDay {
                day,
                active_minutes: journal.active_minutes,
                distraction_minutes: journal.distraction_minutes,
                cards: journal.cards.len() as u32,
                first_at: stats.first_at,
                last_at: stats.last_at,
            });
            for c in &stats.by_category {
                let entry = by_category
                    .entry(c.id.clone())
                    .or_insert_with(|| CategoryTotal {
                        id: c.id.clone(),
                        name: c.name.clone(),
                        color: c.color.clone(),
                        ..Default::default()
                    });
                entry.minutes += c.minutes;
                entry.cards += c.cards;
            }
            for a in &stats.by_app {
                let entry = by_app.entry(a.app.clone()).or_insert_with(|| AppTotal {
                    app: a.app.clone(),
                    ..Default::default()
                });
                entry.minutes += a.minutes;
                entry.cards += a.cards;
            }
            switches += stats.switches;
            longest = longest.max(stats.longest_focus_minutes);

            let (start, end) = clock.bounds(day);
            let mut row = vec![0u32; 24];
            let frames = self.db.frames_between(start, end)?;
            let mut seen: std::collections::HashSet<i64> = std::collections::HashSet::new();
            for f in frames.iter().filter(|f| !f.idle) {
                let minute = f.captured_at.timestamp() / 60;
                if seen.insert(minute) {
                    row[clock.local_hour(f.captured_at) as usize % 24] += 1;
                }
            }
            heatmap.push(row);
        }

        let mut by_category: Vec<_> = by_category.into_values().collect();
        by_category.sort_by_key(|c| std::cmp::Reverse(c.minutes));
        let mut by_app: Vec<_> = by_app.into_values().collect();
        by_app.sort_by_key(|a| std::cmp::Reverse(a.minutes));
        by_app.truncate(12);

        Ok(WeekDashboard {
            days,
            by_category,
            by_app,
            heatmap,
            switches,
            longest_focus_minutes: longest,
        })
    }

    /// Cards plus the raw activity the journal has not interpreted yet, and
    /// real absences. This is what the day scale draws.
    pub fn day_timeline(&self, day: NaiveDate) -> Result<DayTimeline> {
        let (start, end) = self.clock().bounds(day);
        let frames = self.db.frames_between(start, end)?;
        let events = self.db.capture_events_between(start, end)?;
        let cards = self.db.cards_for_day(day)?;
        let first_at = frames.first().map(|f| f.captured_at);
        let last_at = frames.last().map(|f| f.captured_at);
        let mut spans: Vec<TimelineSpan> = Vec::new();
        let mut gaps: Vec<TimeSpan> = Vec::new();

        for card in &cards {
            spans.push(TimelineSpan {
                start: card.start,
                end: card.end,
                minutes: card.active_minutes,
                kind: "card".into(),
                title: card.display_title().to_string(),
                app: card.apps.primary.clone(),
                window: None,
                category: Some(card.display_category().to_string()),
                card_id: Some(card.id.clone()),
                idle: card.display_category() == "idle",
            });
        }

        // Use the journal's observation boundaries, including heartbeat delays
        // and lock/sleep events. Never invent a minute after the last frame.
        let mut runs: Vec<(DateTime<Utc>, DateTime<Utc>)> = Vec::new();
        let cutoff = end.min(Utc::now());
        for (i, f) in frames.iter().enumerate() {
            let until = crate::evidence::observation_end(
                f.captured_at,
                frames.get(i + 1).map(|n| n.captured_at),
                &events,
                &self.config.capture,
            )
            .min(cutoff);
            if until <= f.captured_at {
                continue;
            }
            match runs.last_mut() {
                Some((_, run_end)) if f.captured_at <= *run_end => {
                    *run_end = until;
                }
                _ => runs.push((f.captured_at, until)),
            }
        }

        for pair in runs.windows(2) {
            let (_, prev_end) = &pair[0];
            let (next_start, _) = &pair[1];
            if *next_start - *prev_end > Duration::minutes(5) {
                gaps.push(TimeSpan {
                    start: *prev_end,
                    end: *next_start,
                });
            }
        }

        for (run_start, run_end) in runs {
            let mut add_raw = |from, to| -> Result<()> {
                let first = frames
                    .partition_point(|f| f.captured_at <= from)
                    .saturating_sub(1);
                let last = frames.partition_point(|f| f.captured_at < to);
                let signals = self.db.signals_between(from, to)?;
                for (a, b, idle) in
                    crate::journal::preview(&frames[first..last], &signals, &self.config, from, to)
                {
                    let idx = frames
                        .partition_point(|f| f.captured_at < b)
                        .saturating_sub(1);
                    let latest = &frames[idx];
                    spans.push(raw_span(a, b, &latest.app, &latest.window, idle));
                }
                Ok(())
            };
            let mut cursor = run_start;
            let mut overlapping: Vec<&ActivityCard> = cards
                .iter()
                .filter(|c| c.start < run_end && c.end > run_start)
                .collect();
            overlapping.sort_by_key(|c| c.start);
            for card in overlapping {
                if card.start > cursor {
                    let raw_end = card.start.min(run_end);
                    if raw_end > cursor {
                        add_raw(cursor, raw_end)?;
                    }
                }
                cursor = cursor.max(card.end.min(run_end));
                if cursor >= run_end {
                    break;
                }
            }
            if cursor < run_end {
                add_raw(cursor, run_end)?;
            }
        }

        for gap in &gaps {
            spans.push(TimelineSpan {
                start: gap.start,
                end: gap.end,
                minutes: (gap.end - gap.start).num_minutes().max(0) as u32,
                kind: "gap".into(),
                title: "Нет наблюдений".into(),
                app: None,
                window: None,
                category: None,
                card_id: None,
                idle: false,
            });
        }

        spans.sort_by_key(|s| s.start);
        Ok(DayTimeline {
            day,
            spans,
            gaps,
            events,
            first_at,
            last_at,
        })
    }

    pub fn card_evidence(&self, id: &str) -> Result<Option<CardEvidence>> {
        let Some(card) = self.db.get_card(id)? else {
            return Ok(None);
        };
        let mut frames = self.db.frames_between(card.start, card.end)?;
        if frames.len() > 24 {
            let step = (frames.len() as f64 / 24.0).ceil() as usize;
            frames = frames
                .into_iter()
                .enumerate()
                .filter(|(i, _)| *i == 0 || i % step == 0)
                .map(|(_, f)| f)
                .take(24)
                .collect();
        }
        Ok(Some(CardEvidence { card, frames }))
    }

    pub async fn regenerate_card(&self, id: &str) -> Result<TickReport> {
        let card = self
            .db
            .get_card(id)?
            .ok_or_else(|| CoreError::NotFound(format!("card {id}")))?;
        if card.user_locked {
            return Err(CoreError::Invalid("card is locked".into()));
        }
        let (start, end) = self
            .db
            .window_span_for_card(id)?
            .unwrap_or((card.start, card.end));
        self.journal.process(start, end, Utc::now(), true).await
    }

    pub async fn regenerate_day(&self, day: NaiveDate) -> Result<usize> {
        let (start, end) = self.clock().bounds(day);
        let now = Utc::now();
        let mut cursor = start;
        let resume_key = format!("rebuild:{day}");
        let resume = self.db.state_get(&resume_key)?.as_deref() == Some("running");
        self.db.state_set(&resume_key, "running")?;
        let step = Duration::minutes(self.config.journal.window_minutes.max(1));
        while cursor < end.min(now) {
            let next = (cursor + step).min(end);
            let report = self.journal.process(cursor, next, now, !resume).await?;
            if let Some(error) = report.error {
                return Err(CoreError::journal(error));
            }
            cursor = next;
        }
        self.db.state_set(&resume_key, "done")?;
        Ok(self.db.cards_between(start, end)?.len())
    }

    pub fn search(
        &self,
        q: &str,
        day: Option<NaiveDate>,
        app: Option<&str>,
        limit: u32,
    ) -> Result<Vec<Frame>> {
        let (from, to) = match day {
            Some(day) => {
                let (a, b) = self.clock().bounds(day);
                (Some(a), Some(b))
            }
            None => (None, None),
        };
        self.db.search_frames_filtered(q, from, to, app, limit)
    }

    pub fn settings(&self) -> Result<SettingsView> {
        Ok(self.settings_from(&self.config, false))
    }

    fn settings_from(&self, cfg: &Config, restart_required: bool) -> SettingsView {
        SettingsView {
            data_dir: cfg.data_dir.display().to_string(),
            config_path: cfg.config_path().display().to_string(),
            api_bind: cfg.api.bind.clone(),
            model: cfg.model().to_string(),
            provider: cfg.llm.provider.clone(),
            llm_ready: self.llm.ready(),
            capture_enabled: cfg.capture.enabled,
            paused: self.is_paused() || cfg.capture.paused,
            interval_secs: cfg.capture.interval_secs,
            idle_interval_secs: cfg.capture.idle_interval_secs,
            keep_snapshots: cfg.capture.keep_snapshots,
            snapshot_max_width: cfg.capture.snapshot_max_width,
            snapshot_format: cfg.capture.snapshot_format.clone(),
            snapshot_quality: cfg.capture.snapshot_quality,
            allow_ocr: cfg.capture.allow_ocr,
            excluded_apps: cfg.capture.excluded_apps.clone(),
            excluded_url_patterns: cfg.capture.excluded_url_patterns.clone(),
            journal_enabled: cfg.journal.enabled,
            window_minutes: cfg.journal.window_minutes,
            trailing_minutes: cfg.journal.trailing_minutes,
            day_start_hour: cfg.journal.day_start_hour,
            media_days: cfg.retention.media_days,
            snapshot_max_gb: cfg.retention.snapshot_max_gb,
            categories: self.db.categories().unwrap_or_default(),
            apps: self.db.all_apps().unwrap_or_default(),
            frames: self.db.frame_count().unwrap_or(0),
            cards: self.db.card_count().unwrap_or(0),
            restart_required,
            permissions: self.permissions(),
        }
    }

    /// Writes new settings to disk. Pause is applied immediately; every other
    /// field is used the next time the daemon starts.
    pub fn update_settings(&self, patch: SettingsPatch) -> Result<SettingsView> {
        let mut cfg = (*self.config).clone();
        let mut restart = false;
        if let Some(v) = patch.capture_enabled {
            if cfg.capture.enabled != v {
                self.record_event(
                    if v {
                        "capture_enabled"
                    } else {
                        "capture_disabled"
                    },
                    "",
                );
            }
            cfg.capture.enabled = v;
            restart = true;
        }
        if let Some(v) = patch.interval_secs {
            cfg.capture.interval_secs = v.clamp(5, 600);
            restart = true;
        }
        if let Some(v) = patch.idle_interval_secs {
            cfg.capture.idle_interval_secs = v.clamp(30, 3600);
            restart = true;
        }
        if let Some(v) = patch.keep_snapshots {
            cfg.capture.keep_snapshots = v;
            restart = true;
        }
        if let Some(v) = patch.snapshot_max_width {
            cfg.capture.snapshot_max_width = v.min(8192);
            restart = true;
        }
        if let Some(v) = patch.snapshot_format {
            let v = v.trim().to_lowercase();
            if matches!(v.as_str(), "jpeg" | "jpg" | "png" | "webp") {
                cfg.capture.snapshot_format = if v == "jpg" { "jpeg".into() } else { v };
                restart = true;
            }
        }
        if let Some(v) = patch.snapshot_quality {
            cfg.capture.snapshot_quality = v.clamp(60, 95);
            restart = true;
        }
        if let Some(v) = patch.allow_ocr {
            cfg.capture.allow_ocr = v;
            restart = true;
        }
        if let Some(v) = patch.excluded_apps {
            cfg.capture.excluded_apps = clean_list(v);
            restart = true;
        }
        if let Some(v) = patch.excluded_url_patterns {
            cfg.capture.excluded_url_patterns = clean_list(v);
            restart = true;
        }
        if let Some(v) = patch.journal_enabled {
            cfg.journal.enabled = v;
            restart = true;
        }
        if let Some(v) = patch.trailing_minutes {
            cfg.journal.trailing_minutes = v.clamp(5, 240);
            restart = true;
        }
        if let Some(v) = patch.media_days {
            cfg.retention.media_days = v.min(3650);
            restart = true;
        }
        if let Some(v) = patch.snapshot_max_gb {
            cfg.retention.snapshot_max_gb = v.clamp(0.1, 500.0);
            restart = true;
        }
        if let Some(v) = patch.model {
            if !v.trim().is_empty() {
                cfg.llm.model = v.trim().to_string();
                cfg.journal.model.clear();
                restart = true;
            }
        }
        if let Some(v) = patch.provider {
            if matches!(
                v.as_str(),
                "mock" | "genai" | "none" | "zen" | "go" | "slava" | "responses"
            ) {
                cfg.llm.provider = v;
                restart = true;
            }
        }
        if let Some(paused) = patch.paused {
            cfg.capture.paused = paused;
            self.set_paused(paused);
        }
        cfg.save()?;
        Ok(self.settings_from(&cfg, restart))
    }

    pub fn focus_status(&self) -> Result<FocusStatus> {
        let intention = self.db.active_intention()?;
        let now = Utc::now();
        let cards = self
            .db
            .cards_between(now - Duration::hours(6), now + Duration::minutes(1))?;
        let current = cards
            .iter()
            .rev()
            .find(|c| c.start <= now && c.end >= now - Duration::minutes(30))
            .or_else(|| cards.last())
            .cloned();
        let mut recent: Vec<TimelineSpan> = cards
            .iter()
            .rev()
            .take(5)
            .map(|c| TimelineSpan {
                start: c.start,
                end: c.end,
                minutes: c.active_minutes,
                kind: "card".into(),
                title: c.display_title().to_string(),
                app: c.apps.primary.clone(),
                window: None,
                category: Some(c.display_category().to_string()),
                card_id: Some(c.id.clone()),
                idle: c.display_category() == "idle",
            })
            .collect();
        recent.reverse();

        let mut relation = Relation::Unknown;
        let mut confidence: f32 = 0.0;
        let mut reason = if intention.is_some() {
            "Пока мало наблюдений, чтобы оценить фокус.".to_string()
        } else {
            "Поставьте цель на день, и я начну сравнивать с ней активность.".to_string()
        };
        let mut observed_at = None;

        if let Some(card) = &current {
            observed_at = Some(card.end);
            let category = card.display_category();
            let (r, c, why) = match category {
                "work" => (
                    Relation::SupportsIntention,
                    0.74,
                    "Текущее занятие относится к рабочей категории.",
                ),
                "distraction" => (
                    Relation::PossibleDistraction,
                    0.86,
                    "Экран показывает отвлечение, а не рабочую задачу.",
                ),
                "personal" => (
                    Relation::OtherWork,
                    0.62,
                    "Сейчас личные дела, а не заявленная цель.",
                ),
                "idle" => (
                    Relation::Break,
                    0.7,
                    "Активности почти нет — похоже на паузу.",
                ),
                _ => (
                    Relation::Unknown,
                    0.3,
                    "Категорию пока не удалось определить.",
                ),
            };
            relation = r;
            confidence = c;
            reason = why.to_string();

            if let Some(intent) = &intention {
                let hay = format!(
                    "{} {}",
                    card.title.to_lowercase(),
                    card.summary.to_lowercase()
                );
                let words: Vec<String> = intent
                    .title
                    .split_whitespace()
                    .map(|w| {
                        w.trim_matches(|c: char| !c.is_alphanumeric())
                            .to_lowercase()
                    })
                    .filter(|w| w.chars().count() > 3)
                    .collect();
                if words.iter().any(|w| hay.contains(w)) {
                    relation = Relation::SupportsIntention;
                    confidence = confidence.max(0.9);
                    reason = format!("Экран совпадает с целью «{}».", intent.title);
                }
            }
        }

        if intention.is_none() {
            relation = Relation::Unknown;
            confidence = 0.0;
            reason = "Поставьте цель на день, и я начну сравнивать с ней активность.".to_string();
        }

        Ok(FocusStatus {
            intention,
            relation,
            confidence,
            reason,
            observed_at,
            current,
            recent,
        })
    }

    pub fn start_focus(&self, title: &str, project: Option<&str>) -> Result<FocusStatus> {
        let title = title.trim();
        if title.is_empty() {
            return Err(CoreError::Invalid("intention title is empty".into()));
        }
        self.db.start_intention(&util::clip(title, 160), project)?;
        self.focus_status()
    }

    pub fn end_focus(&self, id: Option<&str>) -> Result<FocusStatus> {
        let target = match id {
            Some(id) => Some(id.to_string()),
            None => self.db.active_intention()?.map(|i| i.id),
        };
        if let Some(id) = target {
            self.db.end_intention(&id)?;
        }
        self.focus_status()
    }

    pub fn meetings(&self, day: NaiveDate) -> Result<Vec<Meeting>> {
        self.detect_meetings(day)?;
        self.db.meetings_for_day(day)
    }

    pub fn update_meeting_note(&self, id: &str, note: &str) -> Result<Option<Meeting>> {
        self.db.update_meeting_note(id, note)
    }

    fn detect_meetings(&self, day: NaiveDate) -> Result<()> {
        type Session<'a> = (DateTime<Utc>, DateTime<Utc>, String, Vec<&'a Frame>);
        const APPS: &[&str] = &[
            "zoom",
            "google meet",
            "meet.google",
            "meet -",
            "meet —",
            "microsoft teams",
            "teams",
            "facetime",
            "webex",
            "whereby",
            "around",
            "discord",
            "slack huddle",
            "huddle",
            "gather",
            "jitsi",
            "bluejeans",
        ];
        let (start, end) = self.clock().bounds(day);
        let frames = self.db.frames_between(start, end)?;
        let matching: Vec<&Frame> = frames
            .iter()
            .filter(|f| {
                let hay = format!(
                    "{} {}",
                    f.app.as_deref().unwrap_or(""),
                    f.window.as_deref().unwrap_or("")
                )
                .to_lowercase();
                APPS.iter().any(|a| hay.contains(a))
            })
            .collect();
        if matching.is_empty() {
            return Ok(());
        }

        let mut sessions: Vec<Session<'_>> = Vec::new();
        for f in matching {
            let app = f.app.clone().unwrap_or_else(|| "Meeting".into());
            match sessions.last_mut() {
                Some((_, s_end, s_app, s_frames))
                    if f.captured_at - *s_end <= Duration::minutes(10)
                        && app.eq_ignore_ascii_case(s_app) =>
                {
                    *s_end = f.captured_at;
                    s_frames.push(f);
                }
                _ => sessions.push((f.captured_at, f.captured_at, app, vec![f])),
            }
        }

        for (s_start, s_end, app, frames) in sessions {
            let end_at = s_end + Duration::minutes(1);
            if (end_at - s_start).num_minutes() < 3 {
                continue;
            }
            let title = frames
                .iter()
                .filter_map(|f| f.window.clone())
                .map(|w| w.trim().to_string())
                .filter(|w| !w.is_empty() && !w.eq_ignore_ascii_case(&app))
                .max_by_key(|w| w.chars().count())
                .unwrap_or_else(|| format!("Встреча · {app}"));
            let id = util::hash_hex(format!("{}|{}", app, util::ts(s_start)).as_bytes());
            let meeting = Meeting {
                id,
                day: self.clock().day_of(s_start),
                start: s_start,
                end: end_at,
                title: util::clip(&title, 120),
                app,
                participants: vec![],
                note: String::new(),
                summary: String::new(),
                detected: true,
                updated_at: Utc::now(),
            };
            self.db.upsert_meeting(&meeting)?;
        }
        Ok(())
    }

    pub fn status(&self) -> Result<EngineStatus> {
        let (pending, failed) = self.db.window_counts()?;
        Ok(EngineStatus {
            version: env!("CARGO_PKG_VERSION").to_string(),
            paused: self.is_paused(),
            frames: self.db.frame_count()?,
            cards: self.db.card_count()?,
            pending_windows: pending,
            failed_windows: failed,
            last_frame_at: self.db.last_frame_at()?,
            last_journal_at: self.db.last_journal_at()?,
            model: self.llm.model().to_string(),
            llm_ready: self.llm.ready(),
            data_dir: self.config.data_dir.display().to_string(),
            capture_backend: self.capture_backend(),
            capture_enabled: self.config.capture.enabled,
            permissions: self.permissions(),
        })
    }

    /// Applies retention. Safe to call periodically.
    pub fn run_retention(&self) -> Result<()> {
        let days = self.config.retention.media_days as i64;
        if days > 0 {
            let cutoff = Utc::now() - chrono::Duration::days(days);
            let removed = self.db.delete_frames_before(cutoff)?;
            if removed > 0 {
                tracing::info!("retention: removed {removed} frames older than {days}d");
            }
        }
        let max_bytes =
            (self.config.retention.snapshot_max_gb.max(0.1) * 1024.0 * 1024.0 * 1024.0) as u64;
        let _ = self.snapshots.enforce_budget(max_bytes);
        let _ = self.snapshots.purge_before(
            SystemTime::now() - std::time::Duration::from_secs(60 * 60 * 24 * days.max(1) as u64),
        );
        Ok(())
    }

    pub fn started_at(&self) -> DateTime<Utc> {
        self.started_at
    }

    pub fn ingested(&self) -> u64 {
        self.ingested.load(Ordering::Relaxed)
    }
}

fn raw_span(
    start: DateTime<Utc>,
    end: DateTime<Utc>,
    app: &Option<String>,
    window: &Option<String>,
    idle: bool,
) -> TimelineSpan {
    TimelineSpan {
        start,
        end,
        minutes: (end - start).num_minutes().max(0) as u32,
        kind: "raw".into(),
        title: window
            .clone()
            .or_else(|| app.clone())
            .unwrap_or_else(|| "Наблюдение".into()),
        app: app.clone(),
        window: window.clone(),
        category: None,
        card_id: None,
        idle,
    }
}

fn stats_for(
    cards: &[ActivityCard],
    categories: &[Category],
    active: u32,
    distraction: u32,
) -> DayStats {
    let colors: HashMap<&str, (&str, &str)> = categories
        .iter()
        .map(|c| (c.id.as_str(), (c.name.as_str(), c.color.as_str())))
        .collect();
    let mut by_category: HashMap<String, CategoryTotal> = HashMap::new();
    let mut by_app: HashMap<String, AppTotal> = HashMap::new();
    let mut idle = 0;
    let mut system = 0;
    let mut switches = 0;
    let mut prev_category = "";
    let mut blocks: Vec<FocusBlock> = Vec::new();

    for card in cards {
        let cat = card.display_category();
        if prev_category != cat {
            switches += 1;
            prev_category = cat;
        }
        if cat == "idle" {
            idle += card.active_minutes;
        }
        if cat == "system" {
            system += card.active_minutes;
        }
        let (name, color) = colors.get(cat).copied().unwrap_or((cat, "#78786F"));
        let entry = by_category
            .entry(cat.to_string())
            .or_insert_with(|| CategoryTotal {
                id: cat.to_string(),
                name: name.to_string(),
                color: color.to_string(),
                ..Default::default()
            });
        entry.minutes += card.active_minutes;
        entry.cards += 1;

        if let Some(app) = &card.apps.primary {
            let entry = by_app.entry(app.clone()).or_insert_with(|| AppTotal {
                app: app.clone(),
                ..Default::default()
            });
            entry.minutes += card.active_minutes;
            entry.cards += 1;
        }
    }

    // Merge adjacent work cards into focus blocks (up to a five-minute switch).
    let mut open: Option<FocusBlock> = None;
    for card in cards.iter().filter(|c| c.display_category() == "work") {
        match open.as_mut() {
            Some(block) if card.start - block.end <= Duration::minutes(5) => {
                block.end = card.end;
                block.minutes = (block.end - block.start).num_minutes().max(0) as u32;
            }
            Some(block) => {
                blocks.push(FocusBlock {
                    start: block.start,
                    end: block.end,
                    minutes: block.minutes,
                    title: block.title.clone(),
                });
                *block = FocusBlock {
                    start: card.start,
                    end: card.end,
                    minutes: card.active_minutes,
                    title: card.display_title().to_string(),
                };
            }
            None => {
                open = Some(FocusBlock {
                    start: card.start,
                    end: card.end,
                    minutes: card.active_minutes,
                    title: card.display_title().to_string(),
                });
            }
        }
    }
    if let Some(block) = open {
        blocks.push(block);
    }
    let longest = blocks.iter().map(|b| b.minutes).max().unwrap_or(0);
    let first_at = cards.first().map(|c| c.start);
    let last_at = cards.last().map(|c| c.end);

    let mut by_category: Vec<_> = by_category.into_values().collect();
    by_category.sort_by_key(|c| std::cmp::Reverse(c.minutes));
    let mut by_app: Vec<_> = by_app.into_values().collect();
    by_app.sort_by_key(|c| std::cmp::Reverse(c.minutes));
    by_app.truncate(8);

    DayStats {
        active_minutes: active,
        distraction_minutes: distraction,
        idle_minutes: idle,
        system_minutes: system,
        cards: cards.len() as u32,
        switches,
        longest_focus_minutes: longest,
        first_at,
        last_at,
        by_category,
        by_app,
        focus_blocks: blocks,
    }
}

fn clean_list(values: Vec<String>) -> Vec<String> {
    let mut out = Vec::new();
    for v in values {
        let v = v.trim().to_string();
        if !v.is_empty() && !out.iter().any(|x: &String| x.eq_ignore_ascii_case(&v)) {
            out.push(v);
        }
    }
    out
}

fn totals(cards: &[ActivityCard]) -> (u32, u32) {
    let mut active = 0;
    let mut distraction = 0;
    for c in cards {
        if c.display_category() == "distraction" {
            distraction += c.active_minutes;
        } else if c.display_category() != "idle" {
            active += c.active_minutes;
        }
    }
    (active, distraction)
}

/// Minimal `*` wildcard matcher for privacy patterns.
pub fn wildcard_match(pattern: &str, text: &str) -> bool {
    if pattern.is_empty() {
        return false;
    }
    let (mut p, mut t) = (0usize, 0usize);
    let (mut star, mut mark) = (None::<usize>, 0usize);
    let pb = pattern.as_bytes();
    let tb = text.as_bytes();
    while t < tb.len() {
        if p < pb.len() && (pb[p] == b'?' || pb[p] == tb[t]) {
            p += 1;
            t += 1;
        } else if p < pb.len() && pb[p] == b'*' {
            star = Some(p);
            p += 1;
            mark = t;
        } else if let Some(s) = star {
            p = s + 1;
            mark += 1;
            t = mark;
        } else {
            return false;
        }
    }
    while p < pb.len() && pb[p] == b'*' {
        p += 1;
    }
    p == pb.len()
}

pub fn require_ready(engine: &Engine) -> Result<()> {
    if !engine.llm.ready() {
        return Err(CoreError::Llm("model provider is not configured".into()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wildcard_privacy_filters() {
        assert!(wildcard_match(
            "*/bank*",
            "https://example.com/bank/account"
        ));
        assert!(wildcard_match("*password*", "passwords.kdbx"));
        assert!(!wildcard_match("*password*", "https://example.com"));
        assert!(wildcard_match("*", "anything"));
    }
}
