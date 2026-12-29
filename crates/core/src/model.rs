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

/// Why the capture loop kept this frame. The reference product stores the same
/// idea in `frames.capture_trigger`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum CaptureTrigger {
    /// The periodic capture timer fired.
    #[default]
    Timer,
    /// The frontmost application or window changed.
    WindowChange,
    /// The user produced input after a pause.
    Input,
    /// The pixels changed while the text did not.
    Visual,
    /// A static screen, flushed once per idle interval.
    Idle,
    /// The engine just started.
    Startup,
}

impl CaptureTrigger {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Timer => "timer",
            Self::WindowChange => "window_change",
            Self::Input => "input",
            Self::Visual => "visual",
            Self::Idle => "idle",
            Self::Startup => "startup",
        }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Self {
        match s {
            "window_change" => Self::WindowChange,
            "input" => Self::Input,
            "visual" => Self::Visual,
            "idle" => Self::Idle,
            "startup" => Self::Startup,
            _ => Self::Timer,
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
    /// Encoded image bytes of the snapshot (JPEG, WebP or PNG). `None` when the
    /// capture backend is text-only or snapshots are disabled.
    #[serde(skip)]
    pub snapshot_png: Option<Vec<u8>>,
    /// Set by the engine after the image is written to the content-addressed store.
    #[serde(default)]
    pub snapshot_path: Option<String>,
    /// True when the screen looks like the previous stored snapshot, so the
    /// engine should reuse its path instead of writing nearly identical bytes.
    #[serde(skip)]
    pub snapshot_reuse: bool,
    #[serde(default)]
    pub content_hash: String,
    #[serde(default)]
    pub simhash: u64,
    /// True when the frame was taken because the screen was idle rather than changed.
    #[serde(default)]
    pub idle: bool,
    /// What caused this frame to be captured.
    #[serde(default)]
    pub trigger: CaptureTrigger,
    /// Perceptual hash of the screenshot (dHash, 64 bit). Zero when there is no
    /// snapshot; used to notice visual changes the text fingerprint misses.
    #[serde(default)]
    pub visual_hash: u64,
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

/// A focus change: a different app came to the front, or the focused window
/// changed inside the same app. Stored in `ui_events` so a short switch leaves
/// a trace even when no frame was kept.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FocusEvent {
    pub at: DateTime<Utc>,
    /// `app_switch` or `window_focus`.
    pub kind: String,
    pub app: String,
    #[serde(default)]
    pub window: String,
}

/// Aggregated input activity for one observation bucket. Contents of keystrokes
/// are never stored, only counts.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UiEventBucket {
    #[serde(default)]
    pub since_input_secs: Option<u32>,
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
    pub trigger: CaptureTrigger,
    #[serde(default)]
    pub visual_hash: u64,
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
pub struct TimeSpan {
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CategoryTotal {
    pub id: String,
    pub name: String,
    pub color: String,
    pub minutes: u32,
    pub cards: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AppTotal {
    pub app: String,
    pub minutes: u32,
    pub cards: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FocusBlock {
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub minutes: u32,
    pub title: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DayStats {
    pub active_minutes: u32,
    pub distraction_minutes: u32,
    pub idle_minutes: u32,
    pub system_minutes: u32,
    pub cards: u32,
    /// Number of category changes between adjacent cards.
    pub switches: u32,
    pub longest_focus_minutes: u32,
    pub first_at: Option<DateTime<Utc>>,
    pub last_at: Option<DateTime<Utc>>,
    pub by_category: Vec<CategoryTotal>,
    pub by_app: Vec<AppTotal>,
    pub focus_blocks: Vec<FocusBlock>,
}

/// One horizontal sliver of the day: interpreted card, detected raw activity,
/// or an absence between observations.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineSpan {
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub minutes: u32,
    /// "card", "raw" (observed but not interpreted yet) or "gap".
    pub kind: String,
    pub title: String,
    #[serde(default)]
    pub app: Option<String>,
    #[serde(default)]
    pub window: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub card_id: Option<Id>,
    #[serde(default)]
    pub idle: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DayJournal {
    pub day: NaiveDate,
    #[serde(default)]
    pub groups: Vec<CalendarGroup>,
    pub cards: Vec<ActivityCard>,
    pub recap: Option<Recap>,
    pub categories: Vec<Category>,
    pub active_minutes: u32,
    pub distraction_minutes: u32,
    #[serde(default)]
    pub stats: DayStats,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalendarGroup {
    pub ids: Vec<Id>,
    pub task: String,
    pub session: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DayTimeline {
    pub day: NaiveDate,
    pub spans: Vec<TimelineSpan>,
    pub gaps: Vec<TimeSpan>,
    /// Recording, capture, lock and sleep events that happened during the day.
    #[serde(default)]
    pub events: Vec<CaptureEvent>,
    pub first_at: Option<DateTime<Utc>>,
    pub last_at: Option<DateTime<Utc>>,
}

/// A point on the timeline where the machine's recording state changed.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureEvent {
    pub at: DateTime<Utc>,
    /// `recording_started`, `recording_stopped`, `recording_paused`, `recording_resumed`,
    /// `capture_enabled`, `capture_disabled`, `screen_locked`, `screen_unlocked`, `sleep`, `wake`.
    pub kind: String,
    #[serde(default)]
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeekJournal {
    pub days: Vec<DayJournal>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardDay {
    pub day: NaiveDate,
    pub active_minutes: u32,
    pub distraction_minutes: u32,
    pub cards: u32,
    pub first_at: Option<DateTime<Utc>>,
    pub last_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct WeekDashboard {
    pub days: Vec<DashboardDay>,
    pub by_category: Vec<CategoryTotal>,
    pub by_app: Vec<AppTotal>,
    /// Seven rows, each 24 cells, minutes of observed activity per hour.
    pub heatmap: Vec<Vec<u32>>,
    pub switches: u32,
    pub longest_focus_minutes: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CardEvidence {
    pub card: ActivityCard,
    pub frames: Vec<Frame>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FocusIntention {
    pub id: Id,
    pub title: String,
    #[serde(default)]
    pub project: Option<String>,
    pub started_at: DateTime<Utc>,
    #[serde(default)]
    pub ended_at: Option<DateTime<Utc>>,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FocusStatus {
    #[serde(default)]
    pub intention: Option<FocusIntention>,
    pub relation: Relation,
    pub confidence: f32,
    pub reason: String,
    pub observed_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub current: Option<ActivityCard>,
    #[serde(default)]
    pub recent: Vec<TimelineSpan>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Meeting {
    pub id: Id,
    pub day: NaiveDate,
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub title: String,
    pub app: String,
    #[serde(default)]
    pub participants: Vec<String>,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub detected: bool,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Permissions {
    pub accessibility: bool,
    pub screen_recording: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    pub data_dir: String,
    pub config_path: String,
    pub api_bind: String,
    pub model: String,
    pub provider: String,
    pub llm_ready: bool,
    pub capture_enabled: bool,
    pub paused: bool,
    pub interval_secs: u64,
    pub idle_interval_secs: u64,
    pub keep_snapshots: bool,
    pub snapshot_max_width: u32,
    pub snapshot_format: String,
    pub snapshot_quality: u8,
    pub allow_ocr: bool,
    pub excluded_apps: Vec<String>,
    pub excluded_url_patterns: Vec<String>,
    pub journal_enabled: bool,
    pub window_minutes: i64,
    pub trailing_minutes: i64,
    pub day_start_hour: u32,
    pub media_days: u32,
    pub snapshot_max_gb: f64,
    pub categories: Vec<Category>,
    pub apps: Vec<String>,
    pub frames: i64,
    pub cards: i64,
    pub restart_required: bool,
    pub permissions: Permissions,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SettingsPatch {
    pub capture_enabled: Option<bool>,
    pub paused: Option<bool>,
    pub interval_secs: Option<u64>,
    pub idle_interval_secs: Option<u64>,
    pub keep_snapshots: Option<bool>,
    pub snapshot_max_width: Option<u32>,
    pub snapshot_format: Option<String>,
    pub snapshot_quality: Option<u8>,
    pub allow_ocr: Option<bool>,
    pub excluded_apps: Option<Vec<String>>,
    pub excluded_url_patterns: Option<Vec<String>>,
    pub journal_enabled: Option<bool>,
    pub trailing_minutes: Option<i64>,
    pub media_days: Option<u32>,
    pub snapshot_max_gb: Option<f64>,
    pub model: Option<String>,
    pub provider: Option<String>,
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
    #[serde(default)]
    pub capture_backend: String,
    #[serde(default)]
    pub capture_enabled: bool,
    #[serde(default)]
    pub permissions: Permissions,
}

/// A synthetic or real capture sample that has not been persisted yet.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureSample {
    pub frame: CapturedFrame,
    #[serde(default)]
    pub events: Vec<UiEventBucket>,
}
