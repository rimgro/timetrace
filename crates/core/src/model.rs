//! Domain types shared by the engine, the HTTP API and every client.

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

pub type Id = String;

/// Where the text of a frame came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TextSource {
    Accessibility,
    Ocr,
    Mixed,
    #[default]
    None,
}

impl TextSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Accessibility => "accessibility",
            Self::Ocr => "ocr",
            Self::Mixed => "mixed",
            Self::None => "none",
        }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Self {
        match s {
            "accessibility" => Self::Accessibility,
            "ocr" => Self::Ocr,
            "mixed" => Self::Mixed,
            _ => Self::None,
        }
    }
}

/// A flattened accessibility / OCR node. Coordinates are normalised to `0..1`
/// so the same element means the same thing on every platform.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Element {
    pub role: String,
    pub text: String,
    #[serde(default)]
    pub depth: u16,
    #[serde(default)]
    pub left: f32,
    #[serde(default)]
    pub top: f32,
    #[serde(default)]
    pub width: f32,
    #[serde(default)]
    pub height: f32,
}

/// One observation of the screen at a point in time.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CapturedFrame {
    pub captured_at: DateTime<Utc>,
    #[serde(default)]
    pub app: Option<String>,
    #[serde(default)]
    pub window: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub document: Option<String>,
    #[serde(default)]
    pub focused: bool,
    #[serde(default)]
    pub device: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub text_source: TextSource,
    #[serde(default)]
    pub elements: Vec<Element>,
    /// PNG bytes of the snapshot. `None` when the capture backend is text-only.
    #[serde(skip)]
    pub snapshot_png: Option<Vec<u8>>,
    /// Set by the engine after the PNG is written to the content-addressed store.
    #[serde(default)]
    pub snapshot_path: Option<String>,
    #[serde(default)]
    pub content_hash: String,
    #[serde(default)]
    pub simhash: u64,
    /// True when the frame was taken because the screen was idle rather than changed.
    #[serde(default)]
    pub idle: bool,
}

impl CapturedFrame {
    /// Fills `content_hash` / `simhash` if the capture backend did not.
    pub fn seal(&mut self) -> &mut Self {
        if self.content_hash.is_empty() {
            let basis = format!(
                "{}\u{1f}{}\u{1f}{}\u{1f}{}",
                self.app.as_deref().unwrap_or(""),
                self.window.as_deref().unwrap_or(""),
                self.url.as_deref().unwrap_or(""),
                self.text.as_deref().unwrap_or("")
            );
            self.content_hash = crate::util::hash_hex(basis.as_bytes());
        }
        if self.simhash == 0 {
            self.simhash = crate::util::simhash(self.text.as_deref().unwrap_or(""));
        }
        self
    }
}

/// Aggregated input activity for one observation bucket. Contents of keystrokes
/// are never stored, only counts.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UiEventBucket {
    pub at: DateTime<Utc>,
    #[serde(default)]
    pub clicks: u32,
    #[serde(default)]
    pub keys: u32,
    #[serde(default)]
    pub scroll: u32,
}

/// A stored frame row. `elements` is only loaded on demand.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Frame {
    pub id: Id,
    pub captured_at: DateTime<Utc>,
    pub app: Option<String>,
    pub window: Option<String>,
    pub url: Option<String>,
    pub document: Option<String>,
    pub focused: bool,
    pub device: Option<String>,
    pub text: Option<String>,
    pub text_source: TextSource,
    pub snapshot_path: Option<String>,
    pub content_hash: String,
    pub simhash: u64,
    pub idle: bool,
    #[serde(default)]
    pub elements: Vec<Element>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameQuery {
    pub from: DateTime<Utc>,
    pub to: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum WindowStatus {
    #[default]
    Pending,
    Processing,
    Done,
    Failed,
    SkippedShort,
    Idle,
}

impl WindowStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Processing => "processing",
            Self::Done => "done",
            Self::Failed => "failed",
            Self::SkippedShort => "skipped_short",
            Self::Idle => "idle",
        }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Self {
        match s {
            "processing" => Self::Processing,
            "done" => Self::Done,
            "failed" => Self::Failed,
            "skipped_short" => Self::SkippedShort,
            "idle" => Self::Idle,
            _ => Self::Pending,
        }
    }
}

/// A chunk of wall-clock the journal worker interprets as a unit.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JournalWindow {
    pub id: Id,
    pub start_at: DateTime<Utc>,
    pub end_at: DateTime<Utc>,
    pub status: WindowStatus,
    pub attempt: u32,
    pub evidence_hash: String,
    pub prompt_version: String,
    pub model: String,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum CardState {
    Provisional,
    #[default]
    Final,
}

impl CardState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Provisional => "provisional",
            Self::Final => "final",
        }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Self {
        if s == "provisional" {
            Self::Provisional
        } else {
            Self::Final
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Relation {
    SupportsIntention,
    OtherWork,
    Break,
    PossibleDistraction,
    #[default]
    Unknown,
}

impl Relation {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SupportsIntention => "supports_intention",
            Self::OtherWork => "other_work",
            Self::Break => "break",
            Self::PossibleDistraction => "possible_distraction",
            Self::Unknown => "unknown",
        }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Self {
        match s {
            "supports_intention" => Self::SupportsIntention,
            "other_work" => Self::OtherWork,
            "break" => Self::Break,
            "possible_distraction" => Self::PossibleDistraction,
            _ => Self::Unknown,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Distraction {
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Apps {
    #[serde(default)]
    pub primary: Option<String>,
    #[serde(default)]
    pub secondary: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ConversationRef {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub app: String,
}

/// A human-readable activity card.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityCard {
    pub id: Id,
    pub day: NaiveDate,
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub active_minutes: u32,
    pub title: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub detailed_summary: String,
    pub category: String,
    #[serde(default)]
    pub subcategory: Option<String>,
    #[serde(default)]
    pub facts: Vec<String>,
    #[serde(default)]
    pub conversations: Vec<ConversationRef>,
    #[serde(default)]
    pub distractions: Vec<Distraction>,
    #[serde(default)]
    pub apps: Apps,
    #[serde(default)]
    pub relation: Relation,
    pub state: CardState,
    pub producer: String,
    pub prompt_version: String,
    #[serde(default)]
    pub user_title: Option<String>,
    #[serde(default)]
    pub user_category: Option<String>,
    #[serde(default)]
    pub user_locked: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl ActivityCard {
    pub fn display_title(&self) -> &str {
        self.user_title.as_deref().unwrap_or(&self.title)
    }

    pub fn display_category(&self) -> &str {
        self.user_category.as_deref().unwrap_or(&self.category)
    }
}

/// Raw shape returned by the model. Dates stay strings until validated so a
/// broken response can be repaired instead of crashing the worker.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GeneratedCard {
    pub start: String,
    pub end: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub subcategory: Option<String>,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub detailed_summary: String,
    #[serde(default)]
    pub facts: Vec<String>,
    #[serde(default)]
    pub conversations: Vec<ConversationRef>,
    #[serde(default)]
    pub distractions: Vec<GeneratedDistraction>,
    #[serde(default)]
    pub apps: Apps,
    #[serde(default)]
    pub relation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GeneratedDistraction {
    #[serde(default)]
    pub start: String,
    #[serde(default)]
    pub end: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GeneratedDay {
    #[serde(default)]
    pub cards: Vec<GeneratedCard>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Category {
    pub id: String,
    pub name: String,
    pub color: String,
    #[serde(default)]
    pub description: String,
    pub is_idle: bool,
    pub is_system: bool,
    pub sort_order: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CardLines {
    #[serde(default)]
    pub day: String,
    #[serde(default)]
    pub focus: String,
    #[serde(default)]
    pub distraction: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Recap {
    pub day: NaiveDate,
    pub summary: String,
    #[serde(default)]
    pub done: Vec<String>,
    #[serde(default)]
    pub next: Vec<String>,
    pub focus_note: String,
    #[serde(default)]
    pub card_lines: CardLines,
    pub cards_hash: String,
    pub status: String,
    pub model: String,
    pub prompt_version: String,
    #[serde(default)]
    pub error: Option<String>,
    pub generated_at: DateTime<Utc>,
}

/// Raw recap shape returned by the model.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GeneratedRecap {
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub done: Vec<String>,
    #[serde(default)]
    pub next: Vec<String>,
    #[serde(default)]
    pub focus_note: String,
    #[serde(default)]
    pub card_lines: CardLines,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DayJournal {
    pub day: NaiveDate,
    pub cards: Vec<ActivityCard>,
    pub recap: Option<Recap>,
    pub categories: Vec<Category>,
    pub active_minutes: u32,
    pub distraction_minutes: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeekJournal {
    pub days: Vec<DayJournal>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunRecord {
    pub id: Id,
    pub kind: String,
    pub model: String,
    pub prompt_version: String,
    pub window_id: Option<Id>,
    pub input_chars: usize,
    pub output_chars: usize,
    pub latency_ms: u64,
    pub ok: bool,
    pub error: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineStatus {
    pub version: String,
    pub paused: bool,
    pub frames: i64,
    pub cards: i64,
    pub pending_windows: i64,
    pub failed_windows: i64,
    pub last_frame_at: Option<DateTime<Utc>>,
    pub last_journal_at: Option<DateTime<Utc>>,
    pub model: String,
    pub llm_ready: bool,
    pub data_dir: String,
}

/// A synthetic or real capture sample that has not been persisted yet.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureSample {
    pub frame: CapturedFrame,
    #[serde(default)]
    pub events: Vec<UiEventBucket>,
}
