//! Types from the engine API and the blocking HTTP layer used on Rune workers.

use serde::{Deserialize, Serialize};

pub fn api_base() -> String {
    std::env::var("TIMETRACE_API").unwrap_or_else(|_| "http://127.0.0.1:7788".into())
}

fn auth_header() -> Option<String> {
    std::env::var("TIMETRACE_API_TOKEN")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(|s| format!("Bearer {}", s.trim()))
}

fn with_auth(
    builder: ureq::RequestBuilder<ureq::typestate::WithoutBody>,
) -> ureq::RequestBuilder<ureq::typestate::WithoutBody> {
    match auth_header() {
        Some(token) => builder.header("Authorization", &token),
        None => builder,
    }
}

fn with_auth_body(
    builder: ureq::RequestBuilder<ureq::typestate::WithBody>,
) -> ureq::RequestBuilder<ureq::typestate::WithBody> {
    match auth_header() {
        Some(token) => builder.header("Authorization", &token),
        None => builder,
    }
}

fn body_error(err: ureq::Error) -> String {
    match err {
        ureq::Error::StatusCode(code) => format!("HTTP {code}"),
        other => other.to_string(),
    }
}

pub fn get_json<T: for<'de> Deserialize<'de>>(url: &str) -> Result<T, String> {
    let mut res = with_auth(ureq::get(url)).call().map_err(body_error)?;
    let body = res
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("{url}: {e}"))?;
    serde_json::from_str(&body).map_err(|e| format!("{url}: {e}"))
}

pub fn get_json_query<T: for<'de> Deserialize<'de>>(
    path: &str,
    query: &[(&str, &str)],
) -> Result<T, String> {
    let base = api_base();
    let mut builder = with_auth(ureq::get(format!("{base}{path}")));
    for (k, v) in query {
        builder = builder.query(k, v);
    }
    let mut res = builder.call().map_err(body_error)?;
    let body = res
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("{path}: {e}"))?;
    serde_json::from_str(&body).map_err(|e| format!("{path}: {e}"))
}

// The frames endpoint is newest-first and caps each page at 500. Only keep
// the fields needed for window visits, not a day's worth of OCR and images.
fn attention_frames(day: &str, first: Option<&str>) -> Result<Vec<Frame>, String> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Sample {
        captured_at: String,
        app: Option<String>,
        window: Option<String>,
        #[serde(default)]
        idle: bool,
    }

    let mut frames = Vec::new();
    let mut before = String::new();
    loop {
        let page: Vec<Sample> = match first {
            Some(from) if !before.is_empty() => get_json_query(
                "/v1/frames",
                &[("from", from), ("to", &before), ("limit", "500")],
            )?,
            _ => get_json_query("/v1/frames", &[("day", day), ("limit", "500")])?,
        };
        let full = page.len() == 500;
        let oldest = page
            .last()
            .map(|f| f.captured_at.clone())
            .unwrap_or_default();
        frames.extend(page.into_iter().map(|f| Frame {
            captured_at: f.captured_at,
            app: f.app,
            window: f.window,
            idle: f.idle,
            ..Frame::default()
        }));
        if !full || first.is_none() || first == Some(oldest.as_str()) || oldest == before {
            break;
        }
        before = oldest;
    }
    Ok(frames)
}

pub fn get_bytes(url: &str) -> Result<Vec<u8>, String> {
    let mut res = with_auth(ureq::get(url)).call().map_err(body_error)?;
    res.body_mut()
        .read_to_vec()
        .map_err(|e| format!("{url}: {e}"))
}

pub fn post_empty(path: &str) -> Result<(), String> {
    let base = api_base();
    with_auth_body(ureq::post(format!("{base}{path}")))
        .send_empty()
        .map(|_| ())
        .map_err(body_error)
}

pub fn post_json<T: Serialize>(path: &str, value: &T) -> Result<(), String> {
    let base = api_base();
    with_auth_body(ureq::post(format!("{base}{path}")))
        .send_json(value)
        .map(|_| ())
        .map_err(body_error)
}

pub fn patch_json<T: Serialize>(path: &str, value: &T) -> Result<(), String> {
    let base = api_base();
    with_auth_body(ureq::patch(format!("{base}{path}")))
        .send_json(value)
        .map(|_| ())
        .map_err(body_error)
}

// ------------------------------------------------------------------ API types

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Permissions {
    pub accessibility: bool,
    pub screen_recording: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Status {
    pub version: String,
    pub paused: bool,
    pub frames: i64,
    pub cards: i64,
    pub pending_windows: i64,
    pub failed_windows: i64,
    pub last_frame_at: Option<String>,
    pub last_journal_at: Option<String>,
    pub model: String,
    pub llm_ready: bool,
    pub data_dir: String,
    pub capture_backend: String,
    pub capture_enabled: bool,
    pub permissions: Permissions,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Category {
    pub id: String,
    pub name: String,
    pub color: String,
    pub description: String,
    pub is_idle: bool,
    pub is_system: bool,
    pub sort_order: i64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CategoryTotal {
    pub id: String,
    pub name: String,
    pub color: String,
    pub minutes: u32,
    pub cards: u32,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AppTotal {
    pub app: String,
    pub minutes: u32,
    pub cards: u32,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FocusBlock {
    pub start: String,
    pub end: String,
    pub minutes: u32,
    pub title: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Stats {
    pub active_minutes: u32,
    pub distraction_minutes: u32,
    pub idle_minutes: u32,
    pub system_minutes: u32,
    pub cards: u32,
    pub switches: u32,
    pub longest_focus_minutes: u32,
    pub first_at: Option<String>,
    pub last_at: Option<String>,
    pub by_category: Vec<CategoryTotal>,
    pub by_app: Vec<AppTotal>,
    pub focus_blocks: Vec<FocusBlock>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Apps {
    pub primary: Option<String>,
    pub secondary: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Distraction {
    pub start: String,
    pub end: String,
    pub title: String,
    pub summary: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Card {
    pub id: String,
    pub day: String,
    pub start: String,
    pub end: String,
    pub active_minutes: u32,
    pub title: String,
    pub summary: String,
    pub detailed_summary: String,
    pub category: String,
    pub subcategory: Option<String>,
    pub facts: Vec<String>,
    pub conversations: Vec<ConversationRef>,
    pub distractions: Vec<Distraction>,
    pub apps: Apps,
    pub relation: String,
    pub state: String,
    pub producer: String,
    pub prompt_version: String,
    pub user_title: Option<String>,
    pub user_category: Option<String>,
    pub user_locked: bool,
    pub created_at: String,
    pub updated_at: String,
}

impl Card {
    pub fn display_title(&self) -> &str {
        self.user_title.as_deref().unwrap_or(&self.title)
    }
    pub fn display_category(&self) -> &str {
        self.user_category.as_deref().unwrap_or(&self.category)
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ConversationRef {
    pub name: String,
    pub app: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Recap {
    pub summary: String,
    pub done: Vec<String>,
    pub next: Vec<String>,
    pub focus_note: String,
    pub card_lines: CardLines,
    pub cards_hash: String,
    pub status: String,
    pub model: String,
    pub prompt_version: String,
    pub error: Option<String>,
    pub generated_at: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CardLines {
    pub day: String,
    pub focus: String,
    pub distraction: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Day {
    pub day: String,
    pub groups: Vec<CalendarGroup>,
    pub cards: Vec<Card>,
    pub recap: Option<Recap>,
    pub categories: Vec<Category>,
    pub active_minutes: u32,
    pub distraction_minutes: u32,
    pub stats: Stats,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CalendarGroup {
    pub ids: Vec<String>,
    pub task: String,
    pub session: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Span {
    pub start: String,
    pub end: String,
    pub minutes: u32,
    pub kind: String,
    pub title: String,
    pub app: Option<String>,
    pub window: Option<String>,
    pub category: Option<String>,
    pub card_id: Option<String>,
    pub idle: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Gap {
    pub start: String,
    pub end: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CaptureEvent {
    pub at: String,
    pub kind: String,
    pub detail: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Timeline {
    pub day: String,
    pub spans: Vec<Span>,
    pub gaps: Vec<Gap>,
    pub events: Vec<CaptureEvent>,
    pub first_at: Option<String>,
    pub last_at: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DashboardDay {
    pub day: String,
    pub active_minutes: u32,
    pub distraction_minutes: u32,
    pub cards: u32,
    pub first_at: Option<String>,
    pub last_at: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Dashboard {
    pub days: Vec<DashboardDay>,
    pub by_category: Vec<CategoryTotal>,
    pub by_app: Vec<AppTotal>,
    pub heatmap: Vec<Vec<u32>>,
    pub switches: u32,
    pub longest_focus_minutes: u32,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Intention {
    pub id: String,
    pub title: String,
    pub project: Option<String>,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub active: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Focus {
    pub intention: Option<Intention>,
    pub relation: String,
    pub confidence: f32,
    pub reason: String,
    pub observed_at: Option<String>,
    pub current: Option<Card>,
    pub recent: Vec<Span>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Meeting {
    pub id: String,
    pub day: String,
    pub start: String,
    pub end: String,
    pub title: String,
    pub app: String,
    pub participants: Vec<String>,
    pub note: String,
    pub summary: String,
    pub detected: bool,
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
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

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Frame {
    pub id: String,
    pub captured_at: String,
    pub app: Option<String>,
    pub window: Option<String>,
    pub url: Option<String>,
    pub document: Option<String>,
    pub focused: bool,
    pub device: Option<String>,
    pub text: Option<String>,
    pub text_source: String,
    pub snapshot_path: Option<String>,
    pub content_hash: String,
    pub idle: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Snapshot {
    pub status: Status,
    pub day: Day,
    pub timeline: Timeline,
    pub dashboard: Option<Dashboard>,
    pub focus: Option<Focus>,
    pub meetings: Option<Vec<Meeting>>,
    pub settings: Option<Settings>,
    pub frames: Option<Vec<Frame>>,
    pub evidence: Option<Vec<Frame>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Day,
    Week,
    Attention,
    Timeline,
    Focus,
    Meetings,
    Settings,
}

impl Screen {}

#[derive(Debug, Clone)]
pub enum Action {
    Load,
    Tick,
    Pause,
    Resume,
    GenerateRecap,
    RegenerateDay,
    RegenerateCard(String),
    RegenerateCards(Vec<String>),
    SaveCard {
        id: String,
        title: Option<String>,
        category: Option<String>,
        locked: Option<bool>,
    },
    StartFocus {
        title: String,
        project: String,
    },
    StopFocus,
    SaveSettings(SettingsPatch),
    SaveMeetingNote {
        id: String,
        note: String,
    },
    Retention,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsPatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capture_enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paused: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allow_ocr: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keep_snapshots: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub excluded_apps: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub excluded_url_patterns: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub journal_enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trailing_minutes: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub media_days: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub snapshot_max_gb: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Request {
    pub day: String,
    pub screen: Screen,
    pub selected_card: Option<String>,
    pub query: String,
    pub action: Action,
    /// A raw span's bounds. When set, the day request fetches frames from that
    /// window instead of the day's first few screenshots.
    pub span: Option<(String, String)>,
}

pub type Fetched = (Request, Result<Snapshot, String>);

pub fn fetch(req: Request) -> Fetched {
    let base = api_base();
    let result = (|| {
        match &req.action {
            Action::Load => {}
            Action::Tick => post_empty("/v1/journal/tick")?,
            Action::Pause => post_empty("/v1/capture/pause")?,
            Action::Resume => post_empty("/v1/capture/resume")?,
            Action::GenerateRecap => {
                post_json("/v1/journal/recap", &serde_json::json!({"day": req.day}))?
            }
            Action::RegenerateDay => post_json(
                "/v1/journal/regenerate",
                &serde_json::json!({"day": req.day}),
            )?,
            Action::RegenerateCard(id) => {
                post_empty(&format!("/v1/journal/cards/{id}/regenerate"))?
            }
            Action::RegenerateCards(ids) => {
                for id in ids {
                    post_empty(&format!("/v1/journal/cards/{id}/regenerate"))?;
                }
            }
            Action::SaveCard {
                id,
                title,
                category,
                locked,
            } => {
                let body = serde_json::json!({
                    "title": title,
                    "category": category,
                    "locked": locked,
                });
                patch_json(&format!("/v1/journal/cards/{id}"), &body)?;
            }
            Action::StartFocus { title, project } => post_json(
                "/v1/focus/start",
                &serde_json::json!({"title": title, "project": project}),
            )?,
            Action::StopFocus => post_json("/v1/focus/stop", &serde_json::json!({}))?,
            Action::SaveSettings(patch) => patch_json("/v1/settings", patch)?,
            Action::SaveMeetingNote { id, note } => patch_json(
                &format!("/v1/meetings/{id}"),
                &serde_json::json!({"note": note}),
            )?,
            Action::Retention => post_empty("/v1/retention/run")?,
        }

        let status: Status = get_json(&format!("{base}/v1/status"))?;
        let day: Day = get_json_query("/v1/journal/day", &[("day", &req.day)])?;
        let timeline: Timeline = get_json_query("/v1/journal/timeline", &[("day", &req.day)])?;

        let dashboard = if req.screen == Screen::Week {
            Some(get_json_query::<Dashboard>(
                "/v1/journal/week/dashboard",
                &[("end", &req.day)],
            )?)
        } else {
            None
        };
        let focus = if req.screen == Screen::Focus {
            Some(get_json::<Focus>(&format!("{base}/v1/focus"))?)
        } else {
            get_json::<Focus>(&format!("{base}/v1/focus")).ok()
        };
        let meetings = if req.screen == Screen::Meetings {
            Some(get_json_query::<Vec<Meeting>>(
                "/v1/meetings",
                &[("day", &req.day)],
            )?)
        } else {
            None
        };
        let settings = if req.screen == Screen::Settings {
            Some(get_json::<Settings>(&format!("{base}/v1/settings"))?)
        } else {
            None
        };
        let frames = if let Some((from, to)) = req.span.as_ref() {
            Some(
                get_json_query::<Vec<Frame>>(
                    "/v1/frames",
                    &[("from", from), ("to", to), ("limit", "80")],
                )
                .unwrap_or_default(),
            )
        } else if req.screen == Screen::Attention {
            Some(attention_frames(&req.day, timeline.first_at.as_deref())?)
        } else if req.screen == Screen::Timeline {
            Some(if req.query.trim().is_empty() {
                get_json_query::<Vec<Frame>>("/v1/frames", &[("day", &req.day), ("limit", "200")])
                    .unwrap_or_default()
            } else {
                get_json_query::<Vec<Frame>>(
                    "/v1/search",
                    &[("q", req.query.trim()), ("day", &req.day), ("limit", "80")],
                )
                .unwrap_or_default()
            })
        } else if req.screen == Screen::Day {
            Some(
                get_json_query::<Vec<Frame>>("/v1/frames", &[("day", &req.day), ("limit", "8")])
                    .unwrap_or_default(),
            )
        } else {
            None
        };
        let evidence = match (&req.screen, &req.selected_card) {
            (Screen::Day, Some(id)) => Some(
                get_json::<serde_json::Value>(&format!("{base}/v1/journal/cards/{id}/evidence"))
                    .ok()
                    .and_then(|v| v.get("frames").cloned())
                    .and_then(|v| serde_json::from_value::<Vec<Frame>>(v).ok())
                    .unwrap_or_default(),
            ),
            _ => None,
        };

        Ok(Snapshot {
            status,
            day,
            timeline,
            dashboard,
            focus,
            meetings,
            settings,
            frames,
            evidence,
        })
    })();
    (req, result)
}
