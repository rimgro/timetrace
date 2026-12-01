//! Timetrace daemon: capture → SQLite → journal worker → local HTTP API.

use chrono::{NaiveDate, Utc};
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use tokio::time::MissedTickBehavior;
use tracing_subscriber::EnvFilter;

use timetrace_core::config::{self, Config};
use timetrace_core::journal::worker::run_day;
use timetrace_core::model::{CaptureSample, Frame};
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
        /// Capture backend: `mock` or `macos`.
        #[arg(long, default_value = "mock")]
        capture: String,
        /// Do not run the capture loop (API + journal only).
        #[arg(long)]
        no_capture: bool,
    },
    /// Take one capture and store it.
    Capture {
        #[arg(long, default_value = "mock")]
        backend: String,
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
    let mut config = match &cli.config {
        Some(path) => config::load_from(path)?,
        None => Config::load_or_create(cli.data_dir.clone())?,
    };
    if let Some(dir) = &cli.data_dir {
        config.data_dir = dir.clone();
        std::fs::create_dir_all(config.data_dir.join("data"))?;
    }

    match cli.cmd.unwrap_or(Cmd::Run {
        capture: "mock".into(),
        no_capture: false,
    }) {
        Cmd::Run {
            capture,
            no_capture,
        } => run(config, capture, no_capture).await,
        Cmd::Capture { backend } => capture_once(config, backend).await,
        Cmd::Journal { all } => journal(config, all).await,
        Cmd::Recap { day } => recap(config, day).await,
        Cmd::Demo { day, llm } => demo(config, day, llm).await,
        Cmd::Models { provider } => models(provider).await,
        Cmd::Doctor => doctor(config),
    }
}

async fn run(config: Config, capture: String, no_capture: bool) -> anyhow::Result<()> {
    let engine = Engine::open(config)?;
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

    // Capture loop
    let capture_task = if no_capture {
        None
    } else {
        let mut backend = timetrace_capture::build(&capture, &engine.config)?;
        let engine = engine.clone();
        Some(tokio::spawn(async move {
            let mut ticker = tokio::time::interval(std::time::Duration::from_secs(
                engine.config.capture.interval_secs.max(5),
            ));
            ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
            loop {
                ticker.tick().await;
                if engine.is_paused() || !engine.config.capture.enabled {
                    continue;
                }
                match backend.capture().await {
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
    if let Some(task) = capture_task {
        task.abort();
    }
    journal_task.abort();
    retention_task.abort();
    server.abort();
    Ok(())
}

async fn capture_once(config: Config, backend: String) -> anyhow::Result<()> {
    let engine = Engine::open(config)?;
    let mut backend = timetrace_capture::build(&backend, &engine.config)?;
    match backend.capture().await? {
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
    println!(
        "last frame : {:?}",
        status.last_frame_at.map(util::ts)
    );
    #[cfg(target_os = "macos")]
    {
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
        println!("capture    : macos (xcap + active window)");
    }
    #[cfg(not(target_os = "macos"))]
    {
        println!("capture    : mock only on this platform");
    }
    Ok(())
}
