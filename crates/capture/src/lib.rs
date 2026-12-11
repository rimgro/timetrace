//! Platform capture.
//!
//! The engine only sees [`CaptureBackend::capture`], so a Linux or Windows
//! collector can be added without touching the journal. In v1 the real backend
//! is macOS (screen + active window + OCR); the mock backend keeps everything
//! runnable offline and powers the demo data.

pub mod demo;
pub mod encode;
pub mod mock;
pub mod scenario;

#[cfg(target_os = "macos")]
pub mod macos;

#[cfg(target_os = "windows")]
pub mod windows;

use async_trait::async_trait;

use timetrace_core::Result;
use timetrace_core::model::{CaptureSample, CaptureTrigger};

#[async_trait]
pub trait CaptureBackend: Send {
    fn name(&self) -> &str;

    /// Returns `None` when nothing meaningful changed since the previous call.
    /// `trigger` says why the daemon asked: the periodic timer, a focus change,
    /// or input. Backends may coalesce event triggers more tightly than the timer.
    async fn capture(&mut self, trigger: CaptureTrigger) -> Result<Option<CaptureSample>>;
}

/// One-time per-process setup before any capture API is touched. On Windows
/// this opts into per-monitor DPI awareness; the other platforms need nothing.
pub fn init_process() {
    #[cfg(target_os = "windows")]
    windows::init_process();
}

/// Builds the backend named by the config (`macos`, `windows`, `mock`).
pub fn build(name: &str, config: &timetrace_core::Config) -> Result<Box<dyn CaptureBackend>> {
    let _ = config;
    match name {
        "mock" => Ok(Box::new(mock::MockBackend::new())),
        #[cfg(target_os = "macos")]
        "macos" | "real" => Ok(Box::new(macos::MacBackend::new(config.capture.clone()))),
        #[cfg(target_os = "windows")]
        "windows" | "real" => Ok(Box::new(windows::WindowsBackend::new(
            config.capture.clone(),
        ))),
        other => Err(timetrace_core::CoreError::Capture(format!(
            "capture backend '{other}' is not available on this build; use 'mock'"
        ))),
    }
}
