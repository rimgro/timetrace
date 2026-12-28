//! Timetrace daemon: capture → SQLite → journal worker → local HTTP API.

use chrono::{NaiveDate, Utc};
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use tokio::time::MissedTickBehavior;
use tracing_subscriber::EnvFilter;

use timetrace_core::config::{self, Config};
use timetrace_core::journal::worker::{run_day, run_range};
use timetrace_core::model::{CaptureSample, CaptureTrigger, Frame};
use timetrace_core::runtime::Engine;
use timetrace_core::util;

#[derive(Parser)]
#[command(name = "timetrace", version, about = "Personal time diary engine")]
struct Cli {
    /// Path to config.json (default: <data-dir>/config.json).
    #[arg(long, global = true)]
    config: Option<PathBuf>,
    /// Data directory (default: ~/.timetrace or $TIMETRACE_DATA_DIR).
    #[arg(long, global = true)]
    data_dir: Option<PathBuf>,
    #[command(subcommand)]
    cmd: Option<Cmd>,
}

#[derive(Subcommand)]
enum Cmd {
    /// Capture, run the journal worker and serve the API (default).
    Run {
        /// Capture backend: `mock`, `macos` (macOS) or `windows` (Windows).
        #[arg(long)]
        capture: Option<String>,
        /// Do not run the capture loop (API + journal only).
        #[arg(long)]
        no_capture: bool,
    },
    /// Take one capture and store it.
    Capture {
        /// Capture backend: `mock`, `macos` (macOS) or `windows` (Windows).
        #[arg(long)]
        backend: Option<String>,
    },
    /// Process pending journal windows.
    Journal {
        /// Keep going until three idle windows in a row.
        #[arg(long)]
        all: bool,
    },
    /// Generate the recap for a day.
    Recap {
        #[arg(long)]
        day: Option<String>,
    },
    /// Seed a synthetic day, build its cards and recap (works with --llm mock).
    Demo {
        #[arg(long)]
        day: Option<String>,
        #[arg(long, default_value = "mock")]
        llm: String,
    },
    /// List models known to a provider namespace.
    Models {
        #[arg(default_value = "opencode_go")]
        provider: String,
    },
    /// Replay a hand-written scenario through the real pipeline.
    Scenario {
        /// Scenario JSON file.
        file: PathBuf,
        /// Remove the existing database and snapshots in the data directory first.
        #[arg(long)]
        fresh: bool,
        /// LLM provider override: `mock`, `genai`, `none`.
        #[arg(long)]
        llm: Option<String>,
        /// Model override, for example `opencode_go::deepseek-v4.1-flash`.
        #[arg(long)]
        model: Option<String>,
        /// Day for `HH:MM` segment times (YYYY-MM-DD).
        #[arg(long)]
        day: Option<String>,
        /// Window size override, in minutes.
        #[arg(long)]
        window_minutes: Option<i64>,
        /// Process only windows starting at or after this HH:MM / RFC3339 time.
        #[arg(long)]
        from: Option<String>,
        /// Process only windows ending at or before this HH:MM / RFC3339 time.
        #[arg(long)]
        to: Option<String>,
        /// Skip the second text pass.
        #[arg(long)]
        no_text_pass: bool,
        /// Write the experiment report here instead of stdout.
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Print configuration, paths and readiness.
    Doctor,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let cli = Cli::parse();
    timetrace_capture::init_process();
    let mut config = match &cli.config {
        Some(path) => config::load_from(path)?,
        None => Config::load_or_create(cli.data_dir.clone())?,
    };
    if let Some(dir) = &cli.data_dir {
        config.data_dir = dir.clone();
        std::fs::create_dir_all(config.data_dir.join("data"))?;
    }

    match cli.cmd.unwrap_or(Cmd::Run {
        capture: None,
        no_capture: false,
    }) {
        Cmd::Run {
            capture,
            no_capture,
        } => run(config, default_backend(capture), no_capture).await,
        Cmd::Capture { backend } => capture_once(config, default_backend(backend)).await,
        Cmd::Journal { all } => journal(config, all).await,
        Cmd::Recap { day } => recap(config, day).await,
        Cmd::Demo { day, llm } => demo(config, day, llm).await,
        Cmd::Models { provider } => models(provider).await,
        Cmd::Scenario {
            file,
            fresh,
            llm,
            model,
            day,
            window_minutes,
            from,
            to,
            no_text_pass,
            out,
        } => {
            scenario(
                config,
                file,
                fresh,
                llm,
                model,
                day,
                window_minutes,
                from,
                to,
                no_text_pass,
                out,
            )
            .await
        }
        Cmd::Doctor => doctor(config),
    }
}

fn default_backend(value: Option<String>) -> String {
    value.unwrap_or_else(|| {
        if cfg!(target_os = "macos") {
            "macos".into()
        } else if cfg!(target_os = "windows") {
            "windows".into()
        } else {
            "mock".into()
        }
    })
}

async fn run(config: Config, capture: String, no_capture: bool) -> anyhow::Result<()> {
    let engine = Engine::open(config)?;
    engine.set_capture_backend(if no_capture { "off" } else { &capture });
    if no_capture || !engine.config.capture.enabled || engine.is_paused() {
        engine.record_event("recording_stopped", "engine started without capture");
    } else {
        engine.record_event("recording_started", "engine started");
    }
    #[cfg(target_os = "macos")]
    {
        let accessibility = timetrace_capture::macos::accessibility_trusted(false);
        if !accessibility {
            // Ask once per launch. macOS remembers the answer and only shows the
            // alert while the permission is still missing.
            let _ = timetrace_capture::macos::accessibility_trusted(true);
        }
        let mut screen_recording = timetrace_capture::macos::screen_recording_trusted();
        if !screen_recording {
            // Register the app with the Screen Recording pane and show the
            // system prompt. Unlike AX, a fresh grant usually needs a restart
            // before the capture process sees windows.
            let _ = timetrace_capture::macos::request_screen_recording();
            screen_recording = timetrace_capture::macos::screen_recording_trusted();
        }
        tracing::info!(
            "permissions: accessibility={} screen_recording={}",
            if accessibility { "granted" } else { "missing" },
            if screen_recording {
                "granted"
            } else {
                "missing"
            }
        );
        if !accessibility || !screen_recording {
            tracing::warn!(
                "Timetrace is missing macOS privacy permissions; grant Accessibility and Screen Recording to Timetrace in System Settings, then restart it ({})",
                engine.config.data_dir.display()
            );
        }
        engine.set_permissions(timetrace_core::model::Permissions {
            accessibility,
            screen_recording,
        });
    }
    #[cfg(target_os = "windows")]
    engine.set_permissions(timetrace_core::model::Permissions {
        accessibility: true,
        screen_recording: true,
    });
    let addr = engine.config.api.bind.clone();
    tracing::info!(
        "timetrace {} — data {}, model {}, capture {}",
        env!("CARGO_PKG_VERSION"),
        engine.config.data_dir.display(),
        engine.llm.model(),
        if no_capture { "off" } else { capture.as_str() }
    );

    // API
    let app = timetrace_core::api::router(engine.clone());
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    tracing::info!("API listening on http://{addr} (health: /health)");
    let server_engine = engine.clone();
    let server = tokio::spawn(async move {
        if let Err(err) = axum::serve(listener, app).await {
            tracing::error!("API stopped: {err}");
        }
        let _ = server_engine;
    });

    // The focus watcher wakes the capture loop when the frontmost app or
    // window changes, so a short switch is caught between timer ticks.
    let focus_notify = std::sync::Arc::new(tokio::sync::Notify::new());

    // Capture loop
    let capture_task = if no_capture {
        None
    } else {
        let mut backend = timetrace_capture::build(&capture, &engine.config)?;
        #[cfg(target_os = "windows")]
        if backend.name() == "windows" && engine.config.capture.enabled {
            timetrace_capture::windows::signals::start(engine.clone(), focus_notify.clone());
        }
        let engine = engine.clone();
        let notify = focus_notify.clone();
        Some(tokio::spawn(async move {
            let step = std::time::Duration::from_secs(engine.config.capture.interval_secs.max(5));
            let mut ticker = tokio::time::interval(step);
            ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
            let mut last_tick = std::time::Instant::now();
            loop {
                let trigger = tokio::select! {
                    _ = ticker.tick() => CaptureTrigger::Timer,
                    _ = notify.notified() => CaptureTrigger::WindowChange,
                };
                let now = std::time::Instant::now();
                // A tick far later than the interval means the machine slept. Record
                // both ends so the day calendar can shade the absence.
                if now.duration_since(last_tick) > step * 2 {
                    let slept = now.duration_since(last_tick);
                    let sleep_start =
                        Utc::now() - chrono::Duration::from_std(slept).unwrap_or_default();
                    engine.record_event_at(sleep_start, "sleep", "");
                    engine.record_event_at(Utc::now(), "wake", "");
                }
                last_tick = now;
                if engine.is_paused() || !engine.config.capture.enabled {
                    continue;
                }
                #[cfg(target_os = "macos")]
                if !engine.config.capture.record_while_locked
                    && timetrace_capture::macos::screen_locked() == Some(true)
                {
                    continue;
                }
                match backend.capture(trigger).await {
                    Ok(Some(sample)) => match engine.ingest(sample) {
                        Ok(Some(_)) => {}
                        Ok(None) => {}
                        Err(err) => tracing::warn!("ingest failed: {err}"),
                    },
                    Ok(None) => {}
                    Err(err) => tracing::warn!("capture failed: {err}"),
                }
            }
        }))
    };

    // Focus watcher: records app/window switches as events even when the frame
    // behind them is deduplicated, and triggers an immediate capture.
    #[cfg(target_os = "macos")]
    let focus_task = if no_capture {
        tokio::spawn(async {})
    } else {
        let engine = engine.clone();
        let notify = focus_notify.clone();
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(std::time::Duration::from_millis(250));
            ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
            let mut last_app: Option<String> = None;
            let mut last_window_id = String::new();
            // A window id that changed once is not trusted yet: dialogs and
            // popovers come and go within a poll. It has to survive one more
            // tick before it becomes a focus event.
            let mut pending_window: Option<(String, String)> = None;
            loop {
                ticker.tick().await;
                if engine.is_paused() || !engine.config.capture.enabled {
                    continue;
                }
                if !engine.config.capture.record_while_locked
                    && timetrace_capture::macos::screen_locked() == Some(true)
                {
                    continue;
                }
                let Some(front) = timetrace_capture::macos::frontmost() else {
                    continue;
                };
                if engine.is_excluded_focus(&front.app, &front.window) {
                    last_app = Some(front.app);
                    continue;
                }
                if last_app.as_deref() != Some(front.app.as_str()) {
                    engine.record_focus_event("app_switch", &front.app, &front.window);
                    last_app = Some(front.app.clone());
                    last_window_id = front.window_id.clone();
                    pending_window = None;
                    notify.notify_one();
                    continue;
                }
                if front.window_id.is_empty() {
                    continue;
                }
                if last_window_id.is_empty() {
                    last_window_id = front.window_id.clone();
                    continue;
                }
                if front.window_id == last_window_id {
                    pending_window = None;
                    continue;
                }
                match &pending_window {
                    Some((id, _)) if id == &front.window_id => {
                        engine.record_focus_event("window_focus", &front.app, &front.window);
                        last_window_id = front.window_id.clone();
                        pending_window = None;
                        notify.notify_one();
                    }
                    _ => pending_window = Some((front.window_id.clone(), front.window.clone())),
                }
            }
        })
    };
    #[cfg(not(target_os = "macos"))]
    let focus_task = tokio::spawn(async {});

    // Journal loop
    let journal_engine = engine.clone();
    let journal_task = tokio::spawn(async move {
        let mut ticker = tokio::time::interval(std::time::Duration::from_secs(60));
        ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            ticker.tick().await;
            match journal_engine.tick(Utc::now()).await {
                Ok(report) if report.started => {
                    tracing::info!(
                        "journal {:?} {}..{} cards={} {:?}",
                        report.status,
                        report.window_start.format("%H:%M"),
                        report.window_end.format("%H:%M"),
                        report.cards,
                        report.error.unwrap_or_default()
                    );
                }
                Ok(_) => {}
                Err(err) => tracing::warn!("journal tick: {err}"),
            }
        }
    });

    // Permission state for the UI (and the doctor): refresh every half minute.
    #[cfg(target_os = "macos")]
    let permission_task = {
        let engine = engine.clone();
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(std::time::Duration::from_secs(30));
            loop {
                ticker.tick().await;
                engine.set_permissions(timetrace_core::model::Permissions {
                    accessibility: timetrace_capture::macos::accessibility_trusted(false),
                    screen_recording: timetrace_capture::macos::screen_recording_trusted(),
                });
            }
        })
    };
    #[cfg(not(target_os = "macos"))]
    let permission_task = tokio::spawn(async move {});

    // Screen lock state, so the day calendar can mark locked stretches.
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    let lock_task = {
        let engine = engine.clone();
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(std::time::Duration::from_secs(2));
            let mut last = None;
            loop {
                ticker.tick().await;
                #[cfg(target_os = "macos")]
                let locked = timetrace_capture::macos::screen_locked();
                #[cfg(target_os = "windows")]
                let locked = timetrace_capture::windows::screen_locked();
                if let Some(locked) = locked {
                    if last != Some(locked) {
                        engine.record_event(
                            if locked {
                                "screen_locked"
                            } else {
                                "screen_unlocked"
                            },
                            "",
                        );
                        last = Some(locked);
                    }
                }
            }
        })
    };
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let lock_task = tokio::spawn(async move {});

    // Retention once an hour.
    let retention_engine = engine.clone();
    let retention_task = tokio::spawn(async move {
        let mut ticker = tokio::time::interval(std::time::Duration::from_secs(3600));
        loop {
            ticker.tick().await;
            let _ = retention_engine.run_retention();
        }
    });

    tokio::signal::ctrl_c().await?;
    tracing::info!("shutting down");
    engine.record_event("recording_stopped", "engine stopped");
    if let Some(task) = capture_task {
        task.abort();
    }
    journal_task.abort();
    retention_task.abort();
    permission_task.abort();
    focus_task.abort();
    lock_task.abort();
    server.abort();
    Ok(())
}

async fn capture_once(config: Config, backend: String) -> anyhow::Result<()> {
    let engine = Engine::open(config)?;
    let mut backend = timetrace_capture::build(&backend, &engine.config)?;
    match backend.capture(CaptureTrigger::Startup).await? {
        Some(sample) => {
            println!(
                "{}  app={:?} window={:?} text={} chars",
                sample.frame.captured_at,
                sample.frame.app,
                sample.frame.window,
                sample
                    .frame
                    .text
                    .as_deref()
                    .map(|t| t.chars().count())
                    .unwrap_or(0)
            );
            let stored = engine.ingest(sample)?;
            println!("stored: {}", stored.is_some());
        }
        None => println!("nothing changed"),
    }
    Ok(())
}

async fn journal(config: Config, all: bool) -> anyhow::Result<()> {
    let engine = Engine::open(config)?;
    let mut idle = 0;
    loop {
        let report = engine.tick(Utc::now()).await?;
        println!(
            "{}..{} {:?} cards={} issues={} error={:?}",
            report.window_start.format("%Y-%m-%d %H:%M"),
            report.window_end.format("%H:%M"),
            report.status,
            report.cards,
            report.issues.len(),
            report.error
        );
        if !all || (!report.started && report.status == timetrace_core::model::WindowStatus::Idle) {
            idle += 1;
            if !all || idle >= 3 {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        } else {
            idle = 0;
        }
    }
    Ok(())
}

async fn recap(config: Config, day: Option<String>) -> anyhow::Result<()> {
    let engine = Engine::open(config)?;
    let day = match day {
        Some(d) => NaiveDate::parse_from_str(&d, "%Y-%m-%d")?,
        None => engine.clock().day_of(Utc::now()),
    };
    let recap = engine.recap(day).await?;
    println!("{}\n{}", recap.summary, recap.done.join("\n"));
    Ok(())
}

async fn demo(config: Config, day: Option<String>, llm: String) -> anyhow::Result<()> {
    let mut config = config;
    if llm != "config" {
        config.llm.provider = llm;
    }
    let engine = Engine::open(config)?;
    let day = match day {
        Some(d) => NaiveDate::parse_from_str(&d, "%Y-%m-%d")?,
        None => engine.clock().day_of(Utc::now()),
    };
    let samples = timetrace_capture::demo::day(&engine.clock(), day);
    let mut stored = 0;
    for sample in samples {
        if store_sample(&engine, sample).is_some() {
            stored += 1;
        }
    }
    println!("seeded {stored} frames for {day}");
    let cards = run_day(&engine.db, &engine.config, engine.llm.clone(), day).await?;
    println!("generated {cards} cards");
    match engine.recap(day).await {
        Ok(r) => println!("recap: {}", r.summary),
        Err(err) => println!("recap skipped: {err}"),
    }
    println!("start the API with `timetrace run` and open the desktop app");
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn scenario(
    mut config: Config,
    file: PathBuf,
    fresh: bool,
    llm: Option<String>,
    model: Option<String>,
    day: Option<String>,
    window_minutes: Option<i64>,
    from: Option<String>,
    to: Option<String>,
    no_text_pass: bool,
    out: Option<PathBuf>,
) -> anyhow::Result<()> {
    if let Some(provider) = llm {
        config.llm.provider = provider;
    }
    if let Some(model) = model {
        config.llm.model = model;
    }
    if let Some(minutes) = window_minutes {
        config.journal.window_minutes = minutes.max(1);
    }
    if no_text_pass {
        config.journal.text_pass = false;
    }
    // A scenario is a replay, not a live capture: it must not be filtered by
    // the pause switch even when the machine is paused.
    config.capture.enabled = true;
    config.capture.paused = false;

    let scenario = timetrace_capture::scenario::Scenario::load(&file)?;
    let day = match day {
        Some(d) => NaiveDate::parse_from_str(&d, "%Y-%m-%d")?,
        None => scenario
            .day
            .ok_or_else(|| anyhow::anyhow!("scenario has no day; pass --day YYYY-MM-DD"))?,
    };

    if fresh {
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{suffix}", config.db_path().display()));
        }
        let _ = std::fs::remove_dir_all(config.snapshots_dir());
    }
    std::fs::create_dir_all(config.data_dir.join("data"))?;
    config.save()?;

    let engine = Engine::open(config)?;
    let base_dir = file.parent().unwrap_or_else(|| std::path::Path::new("."));
    let samples = scenario.samples(Some(day), base_dir)?;
    let mut stored = 0usize;
    for sample in samples {
        if engine.ingest(sample)?.is_some() {
            stored += 1;
        }
    }
    println!(
        "scenario {}: seeded {stored} frames for {day} ({})",
        scenario.name, scenario.description
    );

    let (scenario_start, scenario_end) = scenario.bounds(Some(day))?;
    let range_start = match &from {
        Some(value) => scenario.moment(value, Some(day))?,
        None => scenario_start,
    };
    let range_end = match &to {
        Some(value) => scenario.moment(value, Some(day))?,
        None => scenario_end,
    };
    if range_end <= range_start {
        anyhow::bail!("--to must be after --from");
    }
    let full_scenario = from.is_none() && to.is_none();
    let cards = run_range(
        &engine.db,
        &engine.config,
        engine.llm.clone(),
        range_start,
        range_end,
    )
    .await?;
    let recap = if full_scenario {
        match engine.recap(day).await {
            Ok(recap) => Some(recap),
            Err(err) => {
                eprintln!("recap skipped: {err}");
                None
            }
        }
    } else {
        None
    };
    let journal = engine.day_journal(day)?;
    let windows = engine.db.recent_windows(1000)?;
    let runs = engine.db.recent_runs(1000)?;
    let report = serde_json::json!({
        "scenario": scenario.name,
        "description": scenario.description,
        "day": day.to_string(),
        "provider": engine.config.llm.provider,
        "model": engine.llm.model(),
        "windowMinutes": engine.config.journal.window_minutes,
        "textPass": engine.config.journal.text_pass,
        "range": { "from": util::ts(range_start), "to": util::ts(range_end) },
        "frames": engine.db.frame_count()?,
        "stored": stored,
        "generatedCards": cards,
        "journal": journal,
        "recap": recap,
        "meetings": engine.meetings(day)?,
        "windows": windows,
        "runs": runs,
    });
    let text = serde_json::to_string_pretty(&report)?;
    match out {
        Some(path) => {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&path, text)?;
            println!("report: {}", path.display());
        }
        None => println!("{text}"),
    }
    Ok(())
}

fn store_sample(engine: &Engine, sample: CaptureSample) -> Option<Frame> {
    let mut f = sample.frame;
    f.seal();
    let frame = Frame {
        id: uuid_like(),
        captured_at: f.captured_at,
        app: f.app,
        window: f.window,
        url: f.url,
        document: f.document,
        focused: f.focused,
        device: f.device,
        text: f.text,
        text_source: f.text_source,
        snapshot_path: None,
        content_hash: f.content_hash,
        simhash: f.simhash,
        idle: f.idle,
        trigger: f.trigger,
        visual_hash: f.visual_hash,
        elements: f.elements,
    };
    engine.db.insert_frame(&frame, &sample.events).ok()?;
    Some(frame)
}

fn uuid_like() -> String {
    // The daemon has no uuid dependency; v7-ish id from time + counter.
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    format!("{:013x}{:05x}", Utc::now().timestamp_millis(), n & 0xfffff)
}

async fn models(provider: String) -> anyhow::Result<()> {
    let names = timetrace_core::llm::list_models(&provider).await?;
    for name in names {
        println!("{name}");
    }
    Ok(())
}

fn doctor(config: Config) -> anyhow::Result<()> {
    let engine = Engine::open(config)?;
    let status = engine.status()?;
    println!("timetrace {}", status.version);
    println!("data dir   : {}", status.data_dir);
    println!("database   : {}", engine.db.path().display());
    println!("config     : {}", engine.config.config_path().display());
    println!("api        : http://{}", engine.config.api.bind);
    println!("model      : {}", status.model);
    println!("llm ready  : {}", status.llm_ready);
    println!("key env    : {}", engine.config.key_env().unwrap_or("-"));
    println!("frames     : {}", status.frames);
    println!("cards      : {}", status.cards);
    println!("pending    : {}", status.pending_windows);
    println!("last frame : {:?}", status.last_frame_at.map(util::ts));
    #[cfg(target_os = "macos")]
    {
        let trusted = timetrace_capture::macos::accessibility_trusted(false);
        println!(
            "accessibility: {}",
            if trusted {
                "granted"
            } else {
                "missing — grant Accessibility to Timetrace"
            }
        );
        let ocr = std::process::Command::new("tesseract")
            .arg("--version")
            .output();
        println!(
            "tesseract  : {}",
            if ocr.map(|o| o.status.success()).unwrap_or(false) {
                "ok"
            } else {
                "missing (OCR disabled)"
            }
        );
        println!("capture    : macos (xcap + AX text + OCR fallback)");
    }
    #[cfg(target_os = "windows")]
    {
        println!("capture    : windows (xcap + UI Automation text + OCR fallback)");
        let ocr = std::process::Command::new("tesseract")
            .arg("--version")
            .output();
        println!(
            "tesseract  : {}",
            if ocr.map(|o| o.status.success()).unwrap_or(false) {
                "ok"
            } else {
                "missing (OCR disabled)"
            }
        );
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        println!("capture    : mock only on this platform");
    }
    Ok(())
}
