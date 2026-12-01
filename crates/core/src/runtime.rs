//! The engine ties storage, capture ingestion, the journal worker and the API together.
//! It is UI-agnostic: desktop, web and mobile clients only see the HTTP contract.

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
        self.paused.store(paused, Ordering::Relaxed);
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

        // Cheap duplicate guard: the capture backend may sample faster than the screen changes.
        if let Some(last) = self.last_visible_frame()? {
            if last.content_hash == frame.content_hash
                && last.app == frame.app
                && last.window == frame.window
                && (frame.captured_at - last.captured_at) < Duration::seconds(30)
            {
                return Ok(None);
            }
        }

        if let Some(png) = frame.snapshot_png.take() {
            if self.config.capture.keep_snapshots {
                match self.snapshots.put(&png) {
                    Ok(rel) => frame.snapshot_path = Some(rel),
                    Err(err) => tracing::warn!("snapshot store failed: {err}"),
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
        let app = frame.app.as_deref().unwrap_or("").to_lowercase();
        if self
            .config
            .capture
            .excluded_apps
            .iter()
            .any(|a| !a.is_empty() && app.contains(&a.to_lowercase()))
        {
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
        Ok(DayJournal {
            day,
            cards,
            recap,
            categories,
            active_minutes: active,
            distraction_minutes: distraction,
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
