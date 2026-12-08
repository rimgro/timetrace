//! Exercises the real `genai` path against a local OpenAI-compatible server.
//! No external key or network: this proves request shape, base-url override,
//! JSON parsing and the journal pipeline together.

use std::sync::Arc;

use axum::routing::post;
use axum::{Json, Router};
use chrono::{Duration, TimeZone, Utc};
use serde_json::{Value, json};

use timetrace_core::config::Config;
use timetrace_core::db::Db;
use timetrace_core::journal::Journal;
use timetrace_core::llm;
use timetrace_core::model::{Frame, TextSource};

fn frame(at: chrono::DateTime<Utc>, app: &str, text: &str) -> Frame {
    Frame {
        id: uuid_like(at, text),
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
        content_hash: timetrace_core::util::hash_hex(text.as_bytes()),
        simhash: timetrace_core::util::simhash(text) ^ (at.timestamp() as u64),
        idle: false,
        trigger: timetrace_core::model::CaptureTrigger::Timer,
        visual_hash: 0,
        elements: vec![],
    }
}

fn uuid_like(at: chrono::DateTime<Utc>, salt: &str) -> String {
    format!(
        "{}-{}",
        at.timestamp_millis(),
        timetrace_core::util::hash_hex(salt.as_bytes())
    )
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn openai_compatible_endpoint_produces_cards() {
    let t0 = Utc.with_ymd_and_hms(2026, 3, 1, 10, 0, 0).unwrap();
    let cards = json!({
        "cards": [{
            "start": timetrace_core::util::ts(t0),
            "end": timetrace_core::util::ts(t0 + Duration::minutes(12)),
            "title": "Разбор воркера",
            "category": "work",
            "summary": "Читал код воркера и правил валидатор.",
            "detailedSummary": "[10:00] - [10:12]: Code — timetrace-core",
            "facts": ["journal/worker.rs"],
            "apps": {"primary": "Code", "secondary": null},
            "relation": "other_work"
        }]
    })
    .to_string();

    let body = Arc::new(cards);
    let app = Router::new().route(
        "/v1/chat/completions",
        post({
            let body = body.clone();
            move |Json(_req): Json<Value>| {
                let content = (*body).clone();
                async move {
                    Json(json!({
                        "id": "chatcmpl-test",
                        "object": "chat.completion",
                        "created": 0,
                        "model": "test-model",
                        "choices": [{
                            "index": 0,
                            "message": {"role": "assistant", "content": content},
                            "finish_reason": "stop"
                        }],
                        "usage": {"prompt_tokens": 10, "completion_tokens": 10, "total_tokens": 20}
                    }))
                }
            }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

    let dir = tempfile::tempdir().unwrap();
    let config = Config {
        data_dir: dir.path().to_path_buf(),
        journal: timetrace_core::config::JournalConfig {
            text_pass: false,
            ..Default::default()
        },
        llm: timetrace_core::config::LlmConfig {
            provider: "genai".into(),
            model: "openai::test-model".into(),
            api_key: Some("test-key".into()),
            api_key_env: None,
            base_url: Some(format!("http://{addr}/v1/")),
            ..Default::default()
        },
        ..Config::default()
    };

    let db = Arc::new(Db::open(&dir.path().join("db.sqlite")).unwrap());
    for i in 0..5 {
        db.insert_frame(
            &frame(t0 + Duration::minutes(i * 2), "Code", "journal worker"),
            &[],
        )
        .unwrap();
    }
    let llm: Arc<dyn llm::LlmClient> =
        Arc::new(llm::genai_provider::GenaiLlm::from_config(&config).expect("provider config"));
    let journal = Journal::new(db.clone(), Arc::new(config), llm);
    let report = journal
        .process_window(t0, t0 + Duration::minutes(15), t0 + Duration::hours(1))
        .await
        .unwrap();
    assert_eq!(
        report.status,
        timetrace_core::model::WindowStatus::Done,
        "{report:?}"
    );
    let stored = db.cards_between(t0, t0 + Duration::minutes(15)).unwrap();
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].title, "Разбор воркера");
    assert_eq!(stored[0].category, "work");

    server.abort();
}
