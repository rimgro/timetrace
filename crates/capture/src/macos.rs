//! macOS capture: screen via `xcap`, active window via the accessibility API,
//! OCR via the `tesseract` CLI when it is installed.
//!
//! This is the v1 "real" backend. ScreenCaptureKit is the next step (see the
//! roadmap issue); keeping the backend behind `CaptureBackend` means the rest of
//! the engine does not change when it lands.

use std::io::Cursor;
use std::process::Command;

use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};

use timetrace_core::config::CaptureConfig;
use timetrace_core::model::{CaptureSample, CapturedFrame, Element, TextSource};
use timetrace_core::util;
use timetrace_core::{CoreError, Result};

use crate::CaptureBackend;

pub struct MacBackend {
    config: CaptureConfig,
    last_at: Option<DateTime<Utc>>,
    last_hash: String,
}

impl MacBackend {
    pub fn new(config: CaptureConfig) -> Self {
        Self {
            config,
            last_at: None,
            last_hash: String::new(),
        }
    }
}

#[async_trait]
impl CaptureBackend for MacBackend {
    fn name(&self) -> &str {
        "macos"
    }

    async fn capture(&mut self) -> Result<Option<CaptureSample>> {
        let now = Utc::now();
        if let Some(last) = self.last_at {
            if now - last < Duration::seconds(self.config.interval_secs as i64) {
                return Ok(None);
            }
        }

        let active = active_win_pos_rs::get_active_window().ok();
        let app = active
            .as_ref()
            .map(|w| w.app_name.clone())
            .filter(|s| !s.is_empty());
        let window = active
            .as_ref()
            .map(|w| w.title.clone())
            .filter(|s| !s.is_empty());

        let image = capture_screen()?;
        let mut png = Vec::new();
        image
            .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
            .map_err(|e| CoreError::Capture(format!("png encode: {e}")))?;

        let text = if self.config.allow_ocr {
            ocr(&png, &self.config.ocr_languages)
        } else {
            None
        };

        let url = app.as_deref().and_then(browser_url);

        let mut elements = Vec::new();
        if let Some(w) = &window {
            elements.push(Element {
                role: "AXWindow".into(),
                text: w.clone(),
                depth: 0,
                ..Default::default()
            });
        }
        if let Some(t) = &text {
            for line in t.lines().take(40) {
                if line.trim().chars().count() > 3 {
                    elements.push(Element {
                        role: "AXStaticText".into(),
                        text: util::clip(line.trim(), 240),
                        depth: 2,
                        ..Default::default()
                    });
                }
            }
        }

        let mut frame = CapturedFrame {
            captured_at: now,
            app,
            window,
            url,
            document: None,
            focused: true,
            device: Some("macos".into()),
            text: text.map(|t| util::clip(&t, self.config.max_text_chars)),
            text_source: if text_produced(&elements) {
                TextSource::Ocr
            } else {
                TextSource::None
            },
            elements,
            snapshot_png: Some(png),
            snapshot_path: None,
            content_hash: String::new(),
            simhash: 0,
            idle: false,
        };
        frame.seal();

        let unchanged = frame.content_hash == self.last_hash;
        self.last_hash = frame.content_hash.clone();
        self.last_at = Some(now);
        if unchanged {
            return Ok(None);
        }

        Ok(Some(CaptureSample {
            frame,
            events: vec![],
        }))
    }
}

fn text_produced(elements: &[Element]) -> bool {
    elements
        .iter()
        .any(|e| e.role == "AXStaticText" && !e.text.is_empty())
}

fn capture_screen() -> Result<image::DynamicImage> {
    let monitors =
        xcap::Monitor::all().map_err(|e| CoreError::Capture(format!("monitors: {e}")))?;
    let monitor = monitors
        .into_iter()
        .find(|m| m.is_primary().unwrap_or(false))
        .or_else(|| {
            xcap::Monitor::all()
                .ok()
                .and_then(|mut v| v.drain(..).next())
        })
        .ok_or_else(|| CoreError::Capture("no monitor found".into()))?;
    let image = monitor
        .capture_image()
        .map_err(|e| CoreError::Capture(format!("screen capture: {e}")))?;
    Ok(image::DynamicImage::ImageRgba8(image))
}

/// Runs `tesseract` if present. Absent OCR is not an error: the frame still
/// carries app/window metadata.
fn ocr(png: &[u8], languages: &[String]) -> Option<String> {
    let path =
        std::env::temp_dir().join(format!("timetrace-{}.png", Utc::now().timestamp_millis()));
    std::fs::write(&path, png).ok()?;
    let langs = if languages.is_empty() {
        "eng".to_string()
    } else {
        languages.join("+")
    };
    let output = Command::new("tesseract")
        .arg(&path)
        .arg("stdout")
        .arg("-l")
        .arg(&langs)
        .arg("--psm")
        .arg("6")
        .output();
    let _ = std::fs::remove_file(&path);
    let output = output.ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if text.is_empty() { None } else { Some(text) }
}

/// Best-effort URL of the front document in common browsers.
fn browser_url(app: &str) -> Option<String> {
    let script = match app {
        "Safari" => "tell application \"Safari\" to get URL of front document",
        "Google Chrome" | "Chromium" | "Arc" | "Brave Browser" | "Microsoft Edge" => {
            "tell application \"Google Chrome\" to get URL of active tab of front window"
        }
        _ => return None,
    };
    let output = Command::new("osascript")
        .args(["-e", script])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let url = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if url.starts_with("http") {
        Some(url)
    } else {
        None
    }
}
