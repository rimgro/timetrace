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
        .route("/v1/journal/cards/{id}", get(card).patch(edit_card))
        .route("/v1/journal/recap", post(generate_recap).get(get_recap))
        .route("/v1/journal/tick", post(tick))
        .route("/v1/journal/runs", get(runs))
        .route("/v1/categories", get(categories))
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
    limit: Option<u32>,
}

#[derive(Deserialize)]
struct SearchQuery {
    q: String,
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
    let now = chrono::Utc::now();
    let from = q
        .from
        .as_deref()
        .and_then(util::parse_ts)
        .unwrap_or(now - chrono::Duration::hours(1));
    let to = q.to.as_deref().and_then(util::parse_ts).unwrap_or(now);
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
        .header(header::CONTENT_TYPE, "image/png")
        .header(header::CACHE_CONTROL, "public, max-age=31536000, immutable")
        .body(axum::body::Body::from(bytes))
        .map_err(|e| CoreError::Invalid(e.to_string()))
}

async fn search(
    State(engine): State<Arc<Engine>>,
    Query(q): Query<SearchQuery>,
) -> Result<Json<Vec<Frame>>, CoreError> {
    Ok(Json(engine.db.search_frames(&q.q, q.limit.unwrap_or(20))?))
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
