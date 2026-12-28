//! Local HTTP API. It is the only contract clients rely on.
//!
//! `GET /health` is public; when `api.token` is set every other route needs
//! `Authorization: Bearer <token>`.

use std::sync::Arc;

use axum::extract::{Path, Query, Request, State};
use axum::http::{StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::{DateTime, NaiveDate};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tower_http::cors::{Any, CorsLayer};
use tower_http::trace::TraceLayer;

use crate::error::CoreError;
use crate::model::*;
use crate::runtime::Engine;
use crate::util;

pub fn router(engine: Arc<Engine>) -> Router {
    let api = Router::new()
        .route("/v1/status", get(status))
        .route("/v1/journal/day", get(day))
        .route("/v1/journal/week", get(week))
        .route("/v1/journal/week/dashboard", get(week_dashboard))
        .route("/v1/journal/cards/{id}", get(card).patch(edit_card))
        .route("/v1/journal/cards/{id}/evidence", get(card_evidence))
        .route("/v1/journal/cards/{id}/regenerate", post(regenerate_card))
        .route("/v1/journal/regenerate", post(regenerate_day))
        .route("/v1/journal/recap", post(generate_recap).get(get_recap))
        .route("/v1/journal/tick", post(tick))
        .route("/v1/journal/runs", get(runs))
        .route("/v1/journal/timeline", get(timeline))
        .route("/v1/journal/signals", get(signals))
        .route("/v1/categories", get(categories))
        .route("/v1/settings", get(settings).patch(update_settings))
        .route("/v1/focus", get(focus))
        .route("/v1/focus/start", post(start_focus))
        .route("/v1/focus/stop", post(stop_focus))
        .route("/v1/meetings", get(meetings))
        .route("/v1/meetings/{id}", axum::routing::patch(update_meeting))
        .route("/v1/frames", get(frames))
        .route("/v1/frames/{id}", get(frame))
        .route("/v1/snapshots/{*path}", get(snapshot))
        .route("/v1/search", get(search))
        .route("/v1/capture/pause", post(pause))
        .route("/v1/capture/resume", post(resume))
        .route("/v1/retention/run", post(retention))
        .route_layer(middleware::from_fn_with_state(engine.clone(), auth))
        .with_state(engine.clone());

    let mut root = Router::new()
        .route("/health", get(health))
        .merge(api)
        .layer(TraceLayer::new_for_http())
        .with_state(engine.clone());

    if engine.config.api.allow_cors {
        root = root.layer(
            CorsLayer::new()
                .allow_origin(Any)
                .allow_methods(Any)
                .allow_headers(Any),
        );
    }
    root
}

async fn auth(State(engine): State<Arc<Engine>>, req: Request, next: Next) -> Response {
    if let Some(expected) = engine.config.api.token.as_deref() {
        let header = req
            .headers()
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        let got = header.strip_prefix("Bearer ").unwrap_or(header);
        if got != expected {
            return (
                StatusCode::UNAUTHORIZED,
                Json(json!({"error": "unauthorized"})),
            )
                .into_response();
        }
    }
    next.run(req).await
}

async fn health() -> Json<Value> {
    Json(json!({"ok": true, "version": env!("CARGO_PKG_VERSION"), "service": "timetrace"}))
}

async fn status(State(engine): State<Arc<Engine>>) -> Result<Json<EngineStatus>, CoreError> {
    Ok(Json(engine.status()?))
}

#[derive(Deserialize)]
struct DayQuery {
    day: Option<String>,
}

#[derive(Deserialize)]
struct WeekQuery {
    end: Option<String>,
}

#[derive(Deserialize)]
struct FramesQuery {
    from: Option<String>,
    to: Option<String>,
    day: Option<String>,
    limit: Option<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SearchQuery {
    #[serde(default)]
    q: String,
    #[serde(default)]
    day: Option<String>,
    #[serde(default)]
    app: Option<String>,
    limit: Option<u32>,
}

fn parse_day(raw: &str) -> Result<NaiveDate, CoreError> {
    NaiveDate::parse_from_str(raw, "%Y-%m-%d")
        .map_err(|_| CoreError::Invalid(format!("expected YYYY-MM-DD, got {raw}")))
}

fn day_or_today(engine: &Engine, raw: Option<&str>) -> Result<NaiveDate, CoreError> {
    match raw {
        Some(s) => parse_day(s),
        None => Ok(engine.clock().day_of(chrono::Utc::now())),
    }
}

async fn day(
    State(engine): State<Arc<Engine>>,
    Query(q): Query<DayQuery>,
) -> Result<Json<DayJournal>, CoreError> {
    let day = day_or_today(&engine, q.day.as_deref())?;
    Ok(Json(engine.day_journal(day)?))
}

async fn week(
    State(engine): State<Arc<Engine>>,
    Query(q): Query<WeekQuery>,
) -> Result<Json<WeekJournal>, CoreError> {
    let end = day_or_today(&engine, q.end.as_deref())?;
    Ok(Json(engine.week_journal(end)?))
}

async fn week_dashboard(
    State(engine): State<Arc<Engine>>,
    Query(q): Query<WeekQuery>,
) -> Result<Json<WeekDashboard>, CoreError> {
    let end = day_or_today(&engine, q.end.as_deref())?;
    Ok(Json(engine.week_dashboard(end)?))
}

async fn signals(
    State(engine): State<Arc<Engine>>,
    Query(q): Query<DayQuery>,
) -> Result<Json<Vec<crate::signals::Sample>>, CoreError> {
    let day = day_or_today(&engine, q.day.as_deref())?;
    let (start, end) = engine.clock().bounds(day);
    Ok(Json(engine.db.signals_between(start, end)?))
}

async fn timeline(
    State(engine): State<Arc<Engine>>,
    Query(q): Query<DayQuery>,
) -> Result<Json<DayTimeline>, CoreError> {
    let day = day_or_today(&engine, q.day.as_deref())?;
    Ok(Json(engine.day_timeline(day)?))
}

async fn card_evidence(
    State(engine): State<Arc<Engine>>,
    Path(id): Path<String>,
) -> Result<Json<CardEvidence>, CoreError> {
    engine
        .card_evidence(&id)?
        .map(Json)
        .ok_or_else(|| CoreError::NotFound(format!("card {id}")))
}

async fn regenerate_card(
    State(engine): State<Arc<Engine>>,
    Path(id): Path<String>,
) -> Result<Json<Value>, CoreError> {
    let report = engine.regenerate_card(&id).await?;
    Ok(Json(json!({
        "started": report.started,
        "status": report.status.as_str(),
        "cards": report.cards,
        "windowStart": util::ts(report.window_start),
        "windowEnd": util::ts(report.window_end),
        "issues": report.issues,
        "error": report.error,
    })))
}

#[derive(Deserialize)]
struct RegenerateBody {
    day: Option<String>,
}

async fn regenerate_day(
    State(engine): State<Arc<Engine>>,
    Json(body): Json<RegenerateBody>,
) -> Result<Json<Value>, CoreError> {
    let day = day_or_today(&engine, body.day.as_deref())?;
    let cards = engine.regenerate_day(day).await?;
    Ok(Json(json!({"day": day, "cards": cards})))
}

async fn card(
    State(engine): State<Arc<Engine>>,
    Path(id): Path<String>,
) -> Result<Json<ActivityCard>, CoreError> {
    engine
        .db
        .get_card(&id)?
        .map(Json)
        .ok_or_else(|| CoreError::NotFound(format!("card {id}")))
}

#[derive(Deserialize)]
struct EditCard {
    title: Option<String>,
    category: Option<String>,
    locked: Option<bool>,
}

async fn edit_card(
    State(engine): State<Arc<Engine>>,
    Path(id): Path<String>,
    Json(body): Json<EditCard>,
) -> Result<Json<ActivityCard>, CoreError> {
    if let Some(cat) = &body.category {
        let known = engine.db.categories()?.iter().any(|c| &c.id == cat);
        if !known {
            return Err(CoreError::Invalid(format!("unknown category {cat}")));
        }
    }
    engine
        .db
        .update_card_user(&id, body.title, body.category, body.locked)?
        .map(Json)
        .ok_or_else(|| CoreError::NotFound(format!("card {id}")))
}

#[derive(Deserialize)]
struct RecapBody {
    day: Option<String>,
}

async fn generate_recap(
    State(engine): State<Arc<Engine>>,
    Json(body): Json<RecapBody>,
) -> Result<Json<Recap>, CoreError> {
    let day = day_or_today(&engine, body.day.as_deref())?;
    Ok(Json(engine.recap(day).await?))
}

async fn get_recap(
    State(engine): State<Arc<Engine>>,
    Query(q): Query<DayQuery>,
) -> Result<Json<Option<Recap>>, CoreError> {
    let day = day_or_today(&engine, q.day.as_deref())?;
    Ok(Json(engine.db.recap(day)?))
}

async fn tick(State(engine): State<Arc<Engine>>) -> Result<Json<Value>, CoreError> {
    let report = engine.tick(chrono::Utc::now()).await?;
    Ok(Json(json!({
        "started": report.started,
        "status": report.status.as_str(),
        "cards": report.cards,
        "windowStart": util::ts(report.window_start),
        "windowEnd": util::ts(report.window_end),
        "issues": report.issues,
        "error": report.error,
    })))
}

async fn runs(State(engine): State<Arc<Engine>>) -> Result<Json<Vec<RunRecord>>, CoreError> {
    Ok(Json(engine.db.recent_runs(50)?))
}

async fn categories(State(engine): State<Arc<Engine>>) -> Result<Json<Vec<Category>>, CoreError> {
    Ok(Json(engine.db.categories()?))
}

async fn frames(
    State(engine): State<Arc<Engine>>,
    Query(q): Query<FramesQuery>,
) -> Result<Json<Vec<Frame>>, CoreError> {
    let (from, to) = match q.day.as_deref() {
        Some(raw) => engine.clock().bounds(parse_day(raw)?),
        None => {
            let now = chrono::Utc::now();
            let from = q
                .from
                .as_deref()
                .and_then(util::parse_ts)
                .unwrap_or(now - chrono::Duration::hours(1));
            let to = q.to.as_deref().and_then(util::parse_ts).unwrap_or(now);
            (from, to)
        }
    };
    Ok(Json(engine.db.frames_page(
        from,
        to,
        q.limit.unwrap_or(100),
    )?))
}

async fn frame(
    State(engine): State<Arc<Engine>>,
    Path(id): Path<String>,
) -> Result<Json<Frame>, CoreError> {
    engine
        .db
        .get_frame(&id)?
        .map(Json)
        .ok_or_else(|| CoreError::NotFound(format!("frame {id}")))
}

async fn snapshot(
    State(engine): State<Arc<Engine>>,
    Path(path): Path<String>,
) -> Result<Response, CoreError> {
    let bytes = engine.snapshots.get(&path)?;
    Response::builder()
        .header(header::CONTENT_TYPE, crate::snapshot::content_type(&path))
        .header(header::CACHE_CONTROL, "public, max-age=31536000, immutable")
        .body(axum::body::Body::from(bytes))
        .map_err(|e| CoreError::Invalid(e.to_string()))
}

async fn search(
    State(engine): State<Arc<Engine>>,
    Query(q): Query<SearchQuery>,
) -> Result<Json<Vec<Frame>>, CoreError> {
    let day = match q.day.as_deref() {
        Some(raw) if !raw.trim().is_empty() => Some(parse_day(raw)?),
        _ => None,
    };
    Ok(Json(engine.search(
        &q.q,
        day,
        q.app.as_deref(),
        q.limit.unwrap_or(30),
    )?))
}

#[derive(Serialize)]
struct Paused {
    paused: bool,
}

async fn pause(State(engine): State<Arc<Engine>>) -> Json<Paused> {
    engine.set_paused(true);
    Json(Paused { paused: true })
}

async fn resume(State(engine): State<Arc<Engine>>) -> Json<Paused> {
    engine.set_paused(false);
    Json(Paused { paused: false })
}

async fn retention(State(engine): State<Arc<Engine>>) -> Result<Json<Value>, CoreError> {
    engine.run_retention()?;
    Ok(Json(json!({"ok": true})))
}

async fn settings(State(engine): State<Arc<Engine>>) -> Result<Json<SettingsView>, CoreError> {
    Ok(Json(engine.settings()?))
}

async fn update_settings(
    State(engine): State<Arc<Engine>>,
    Json(body): Json<SettingsPatch>,
) -> Result<Json<SettingsView>, CoreError> {
    Ok(Json(engine.update_settings(body)?))
}

async fn focus(State(engine): State<Arc<Engine>>) -> Result<Json<FocusStatus>, CoreError> {
    Ok(Json(engine.focus_status()?))
}

#[derive(Deserialize)]
struct FocusBody {
    #[serde(default)]
    title: String,
    #[serde(default)]
    project: Option<String>,
}

async fn start_focus(
    State(engine): State<Arc<Engine>>,
    Json(body): Json<FocusBody>,
) -> Result<Json<FocusStatus>, CoreError> {
    Ok(Json(
        engine.start_focus(&body.title, body.project.as_deref())?,
    ))
}

#[derive(Deserialize)]
struct StopFocusBody {
    #[serde(default)]
    id: Option<String>,
}

async fn stop_focus(
    State(engine): State<Arc<Engine>>,
    Json(body): Json<StopFocusBody>,
) -> Result<Json<FocusStatus>, CoreError> {
    Ok(Json(engine.end_focus(body.id.as_deref())?))
}

async fn meetings(
    State(engine): State<Arc<Engine>>,
    Query(q): Query<DayQuery>,
) -> Result<Json<Vec<Meeting>>, CoreError> {
    let day = day_or_today(&engine, q.day.as_deref())?;
    Ok(Json(engine.meetings(day)?))
}

#[derive(Deserialize)]
struct MeetingPatch {
    #[serde(default)]
    note: String,
}

async fn update_meeting(
    State(engine): State<Arc<Engine>>,
    Path(id): Path<String>,
    Json(body): Json<MeetingPatch>,
) -> Result<Json<Meeting>, CoreError> {
    engine
        .update_meeting_note(&id, &body.note)?
        .map(Json)
        .ok_or_else(|| CoreError::NotFound(format!("meeting {id}")))
}

impl IntoResponse for CoreError {
    fn into_response(self) -> Response {
        let status = match &self {
            CoreError::NotFound(_) => StatusCode::NOT_FOUND,
            CoreError::Invalid(_) | CoreError::Config(_) => StatusCode::BAD_REQUEST,
            CoreError::Llm(_) => StatusCode::BAD_GATEWAY,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        };
        let body = json!({"error": self.to_string()});
        (status, Json(body)).into_response()
    }
}

/// Parses an RFC3339 instant from a query parameter.
pub fn parse_instant(raw: &str) -> Option<DateTime<chrono::Utc>> {
    util::parse_ts(raw)
}
