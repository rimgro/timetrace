//! The API is the product contract; this keeps it honest without a UI.

use timetrace_core::config::Config;
use timetrace_core::model::*;
use timetrace_core::runtime::Engine;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn health_status_and_day_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let config = Config {
        data_dir: dir.path().to_path_buf(),
        api: timetrace_core::config::ApiConfig {
            token: Some("secret".into()),
            ..Default::default()
        },
        ..Config::default()
    };
    let engine = Engine::open(config).unwrap();

    // Seed one card through the public storage API.
    let day = engine.clock().day_of(chrono::Utc::now());
    let (start, _) = engine.clock().bounds(day);
    engine
        .db
        .insert_card(&ActivityCard {
            id: "card-1".into(),
            day,
            start,
            end: start + chrono::Duration::minutes(30),
            active_minutes: 30,
            title: "API contract".into(),
            summary: String::new(),
            detailed_summary: String::new(),
            category: "work".into(),
            subcategory: None,
            facts: vec![],
            conversations: vec![],
            distractions: vec![],
            apps: Apps::default(),
            relation: Relation::OtherWork,
            state: CardState::Final,
            producer: "test".into(),
            prompt_version: "v1".into(),
            user_title: None,
            user_category: None,
            user_locked: false,
            created_at: start,
            updated_at: start,
        })
        .unwrap();

    let app = timetrace_core::api::router(engine.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

    let health = ureq::get(&format!("http://{addr}/health"))
        .call()
        .unwrap()
        .body_mut()
        .read_to_string()
        .unwrap();
    assert!(health.contains("timetrace"));

    // Token is required for everything else.
    let unauthorized = ureq::get(&format!("http://{addr}/v1/status")).call();
    assert!(unauthorized.is_err());

    let status: serde_json::Value = serde_json::from_str(
        &ureq::get(&format!("http://{addr}/v1/status"))
            .header("authorization", "Bearer secret")
            .call()
            .unwrap()
            .body_mut()
            .read_to_string()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(status["cards"], 1);

    let day_body: DayJournal = serde_json::from_str(
        &ureq::get(&format!("http://{addr}/v1/journal/day?day={day}"))
            .header("authorization", "Bearer secret")
            .call()
            .unwrap()
            .body_mut()
            .read_to_string()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(day_body.cards.len(), 1);
    assert_eq!(day_body.cards[0].title, "API contract");
    assert_eq!(day_body.stats.active_minutes, 30);
    assert_eq!(day_body.stats.by_category[0].id, "work");

    let authed = |path: &str| {
        ureq::get(&format!("http://{addr}{path}"))
            .header("authorization", "Bearer secret")
            .call()
            .unwrap()
            .body_mut()
            .read_to_string()
            .unwrap()
    };

    let timeline: DayTimeline =
        serde_json::from_str(&authed(&format!("/v1/journal/timeline?day={day}"))).unwrap();
    assert!(timeline.spans.iter().any(|span| span.kind == "card"));

    let dashboard: WeekDashboard =
        serde_json::from_str(&authed(&format!("/v1/journal/week/dashboard?end={day}"))).unwrap();
    assert_eq!(dashboard.days.len(), 7);
    assert_eq!(dashboard.heatmap.len(), 7);

    let focus: FocusStatus = serde_json::from_str(&authed("/v1/focus")).unwrap();
    assert!(focus.intention.is_none());
    assert_eq!(focus.relation, Relation::Unknown);

    let settings: SettingsView = serde_json::from_str(&authed("/v1/settings")).unwrap();
    assert!(settings.categories.iter().any(|c| c.id == "work"));

    let meetings: Vec<Meeting> =
        serde_json::from_str(&authed(&format!("/v1/meetings?day={day}"))).unwrap();
    assert!(meetings.is_empty());

    server.abort();
}
