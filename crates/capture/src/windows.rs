//! Windows capture: screen via `xcap`, window text via UI Automation, active
//! window via `active-win-pos-rs`, OCR via `tesseract` as a fallback.
//!
//! UI Automation is the primary text source, mirroring the macOS AX path. For
//! browsers and modern apps the document itself exposes a `TextPattern`, which
//! returns the visible text in a single call; native apps fall back to a
//! bounded walk of the automation tree. OCR only runs when UIA returns nothing
//! useful (games, canvas apps, remote desktops).

use std::process::Command;

use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use uiautomation::UIAutomation;
use uiautomation::core::UICondition;
use uiautomation::patterns::{UITextPattern, UIValuePattern};
use uiautomation::types::{ControlType, Handle, TreeScope, UIProperty};

use timetrace_core::config::CaptureConfig;
use timetrace_core::model::{CaptureSample, CaptureTrigger, CapturedFrame, Element, TextSource};
use timetrace_core::util;
use timetrace_core::{CoreError, Result};

use crate::CaptureBackend;

/// How many automation nodes one capture may visit. Browsers expose thousands;
/// the journal only needs a readable sample, not the whole tree.
const WALK_BUDGET: usize = 450;
/// Smaller budget used when the document already gave us its text.
const SHALLOW_BUDGET: usize = 120;
const MAX_DEPTH: u16 = 22;

pub struct WindowsBackend {
    config: CaptureConfig,
    last_at: Option<DateTime<Utc>>,
    last_emit_at: Option<DateTime<Utc>>,
    last_hash: String,
    /// Perceptual hash of the previous capture, for change detection.
    last_visual_hash: u64,
    have_visual: bool,
    /// Perceptual hash of the last image that actually reached the store.
    last_visual: Option<Visual>,
}

struct Visual {
    hash: u64,
    app: Option<String>,
    window: Option<String>,
}

/// How many bits of the 9×8 difference hash may change before we consider the
/// screen different. Cursor blinks and clock digits stay below it; a new page,
/// dialog or app theme goes above it.
const VISUAL_DEDUPE_DISTANCE: u32 = 3;

impl WindowsBackend {
    pub fn new(config: CaptureConfig) -> Self {
        Self {
            config,
            last_at: None,
            last_emit_at: None,
            last_hash: String::new(),
            last_visual_hash: 0,
            have_visual: false,
            last_visual: None,
        }
    }
}

/// Whether the workstation is locked. The input desktop is Winlogon's while
/// the lock screen is up, so opening it with desktop rights fails; an unlocked
/// session opens it normally.
pub fn screen_locked() -> Option<bool> {
    use windows::Win32::System::StationsAndDesktops::{
        CloseDesktop, DESKTOP_CONTROL_FLAGS, DESKTOP_READOBJECTS, OpenInputDesktop,
    };
    match unsafe { OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS) } {
        Ok(desktop) => {
            let _ = unsafe { CloseDesktop(desktop) };
            Some(false)
        }
        Err(_) => Some(true),
    }
}

/// Makes the engine DPI-aware before it touches any window API. Without this
/// `GetWindowRect` returns virtualised coordinates while `xcap` reports
/// physical monitor geometry, so a 125–150 % display hands us the wrong
/// monitor (or none at all).
pub fn init_process() {
    use windows::Win32::UI::HiDpi::{
        DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
    };
    // A host process (or a debugger) may have set awareness already; the error
    // is harmless and only means the current mode stays.
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

pub mod signals;

#[async_trait]
impl CaptureBackend for WindowsBackend {
    fn name(&self) -> &str {
        "windows"
    }

    async fn capture(&mut self, trigger: CaptureTrigger) -> Result<Option<CaptureSample>> {
        let now = Utc::now();
        let since_input_secs = input_age();

        // The lock screen belongs to Winlogon's secure desktop: it is not user
        // activity, a normal process cannot read it reliably, and its clock
        // changes every minute so it would otherwise produce one stored frame
        // per minute forever. Skip it entirely and forget the last hash so the
        // first frame after unlock is stored immediately.
        if screen_locked() == Some(true) {
            self.last_hash.clear();
            return Ok(None);
        }

        let min_gap = if trigger == CaptureTrigger::Timer {
            Duration::seconds(self.config.interval_secs as i64)
        } else {
            Duration::milliseconds(500)
        };
        if let Some(last) = self.last_at {
            if now - last < min_gap {
                return Ok(None);
            }
        }

        let active = active_win_pos_rs::get_active_window().ok();
        let app = active
            .as_ref()
            .map(|w| w.app_name.clone())
            .filter(|s| !s.is_empty());
        let mut window = active
            .as_ref()
            .map(|w| w.title.clone())
            .filter(|s| !s.is_empty());
        let active_bounds = active.as_ref().map(|w| {
            (
                w.position.x,
                w.position.y,
                w.position.width,
                w.position.height,
            )
        });

        // Belt and braces: `screen_locked` can briefly miss the handover to the
        // secure desktop, but the lock UI still identifies itself by process.
        if is_secure_desktop(app.as_deref(), window.as_deref()) {
            self.last_hash.clear();
            return Ok(None);
        }

        let uia = uia_snapshot().unwrap_or_default();
        if window.is_none() {
            window = uia.window.clone();
        }
        let url = uia.url.clone();

        let mut text = uia.text.clone();
        let mut elements = uia.elements.clone();
        let mut source = if text
            .as_deref()
            .map(|t| t.chars().count() >= 40)
            .unwrap_or(false)
        {
            TextSource::Accessibility
        } else {
            TextSource::None
        };

        let image = capture_screen(active_bounds)?;
        let visual = crate::encode::visual_hash(&image);

        if source == TextSource::None && self.config.allow_ocr {
            if let Some(ocr_text) = ocr(&image, &self.config.ocr_languages) {
                text = Some(ocr_text.clone());
                source = TextSource::Ocr;
                for line in ocr_text.lines().take(40) {
                    if line.trim().chars().count() > 3 {
                        elements.push(Element {
                            role: "Text".into(),
                            text: util::clip(line.trim(), 240),
                            depth: 2,
                            ..Default::default()
                        });
                    }
                }
            }
        }

        if let Some(w) = &window {
            if !elements.iter().any(|e| e.role == "Window") {
                elements.insert(
                    0,
                    Element {
                        role: "Window".into(),
                        text: w.clone(),
                        depth: 0,
                        ..Default::default()
                    },
                );
            }
        }

        let mut frame = CapturedFrame {
            captured_at: now,
            app,
            window,
            url,
            document: uia.document,
            focused: true,
            device: Some("windows".into()),
            text: text.map(|t| util::clip(&t, self.config.max_text_chars)),
            text_source: source,
            elements,
            snapshot_png: None,
            snapshot_path: None,
            snapshot_reuse: false,
            content_hash: String::new(),
            simhash: 0,
            idle: false,
            trigger,
            visual_hash: visual,
        };
        frame.seal();

        let content_changed = frame.content_hash != self.last_hash;
        let visual_changed = self.have_visual
            && util::hamming(frame.visual_hash, self.last_visual_hash)
                > self.config.visual_change_threshold;
        let unchanged = !content_changed && !visual_changed;
        self.last_hash = frame.content_hash.clone();
        self.last_visual_hash = frame.visual_hash;
        self.have_visual = true;
        self.last_at = Some(now);

        // Bound the active tail after someone walks away. Static frames reuse
        // the previous snapshot, and media signals still cover playback.
        let idle_due = self
            .last_emit_at
            .map(|at| now - at >= Duration::seconds(self.config.idle_interval_secs.min(60) as i64))
            .unwrap_or(true);
        let recent =
            since_input_secs.is_some_and(|s| u64::from(s) <= self.config.interval_secs + 2);
        if unchanged && !idle_due && !recent {
            return Ok(None);
        }

        if self.config.keep_snapshots {
            let reuse = self.last_visual.as_ref().is_some_and(|last| {
                last.app == frame.app
                    && last.window == frame.window
                    && util::hamming(last.hash, visual) <= VISUAL_DEDUPE_DISTANCE
            });
            if reuse {
                frame.snapshot_reuse = true;
            } else {
                frame.snapshot_png = Some(crate::encode::encode(image, &self.config)?);
                self.last_visual = Some(Visual {
                    hash: visual,
                    app: frame.app.clone(),
                    window: frame.window.clone(),
                });
            }
        }

        frame.idle = unchanged && !recent;
        frame.trigger = if frame.idle {
            CaptureTrigger::Idle
        } else if trigger == CaptureTrigger::Timer && visual_changed && !content_changed {
            CaptureTrigger::Visual
        } else {
            trigger
        };
        self.last_emit_at = Some(now);

        Ok(Some(CaptureSample {
            frame,
            events: vec![timetrace_core::model::UiEventBucket {
                at: now,
                clicks: 0,
                keys: 0,
                scroll: 0,
                since_input_secs,
            }],
        }))
    }
}

fn input_age() -> Option<u32> {
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut info = LASTINPUTINFO {
        cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    // Both timestamps use the same wrapping 32-bit uptime clock.
    unsafe {
        GetLastInputInfo(&mut info)
            .as_bool()
            .then(|| GetTickCount().wrapping_sub(info.dwTime) / 1000)
    }
}

/// Process and window names used by the Windows lock/login UI. The English
/// names are what `active-win-pos-rs` reports from the executable's version
/// information, so the localized window title is not needed here.
fn is_secure_desktop(app: Option<&str>, window: Option<&str>) -> bool {
    let app = app.unwrap_or("").to_ascii_lowercase();
    let window = window.unwrap_or("").to_ascii_lowercase();
    app == "lockapp.exe"
        || app == "logonui.exe"
        || app.contains("lock screen")
        || app.contains("logon ui")
        || window == "windows default lock screen"
}

#[derive(Default)]
struct UiaSnapshot {
    text: Option<String>,
    elements: Vec<Element>,
    window: Option<String>,
    document: Option<String>,
    url: Option<String>,
}

/// Reads the foreground window through UI Automation.
///
/// The COM object is created per capture instead of being kept in the backend:
/// the capture loop is a Tokio task that may resume on a different worker
/// thread, and an apartment-bound interface pointer would not survive that.
/// One object per twenty-second tick is cheap next to the screenshot.
fn uia_snapshot() -> Option<UiaSnapshot> {
    let hwnd = unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() };
    if hwnd.0.is_null() {
        return None;
    }

    let automation = UIAutomation::new().ok()?;
    let root = automation
        .element_from_handle(Handle::from(hwnd.0 as isize))
        .ok()?;
    let walker = automation.create_tree_walker().ok()?;

    let mut snapshot = UiaSnapshot {
        window: clean(root.get_name().unwrap_or_default()),
        ..Default::default()
    };

    // One bounded walk collects readable labels, element roles, and the
    // browser address bar. It runs even when the document text is available,
    // because the address bar is not part of the document.
    let document_text = document_text(&automation, &root);
    let mut budget = if document_text.is_some() {
        SHALLOW_BUDGET
    } else {
        WALK_BUDGET
    };
    let condition = walker.get_condition().ok()?;
    let mut lines = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut url_candidates = Vec::new();
    walk(
        &root,
        0,
        &mut budget,
        &mut lines,
        &mut seen,
        &mut snapshot.elements,
        &mut url_candidates,
        &condition,
    );

    snapshot.url = pick_url(&url_candidates);

    let text = match document_text {
        Some(text) if text.chars().count() >= 40 => {
            if !snapshot
                .elements
                .iter()
                .any(|e| e.role.eq_ignore_ascii_case("Document"))
            {
                snapshot.elements.push(Element {
                    role: "Document".into(),
                    text: util::clip(&text, 500),
                    depth: 1,
                    ..Default::default()
                });
            }
            snapshot.document = snapshot.url.clone();
            Some(text)
        }
        // A short document ("Inbox", a dialog body) is still better than the
        // chrome around it; only fall back to tree labels when it is absent.
        Some(text) if lines.is_empty() => Some(text),
        _ => join_lines(lines),
    };
    snapshot.text = text;
    Some(snapshot)
}

/// Returns the visible text of the first document in the automation tree.
fn document_text(automation: &UIAutomation, root: &uiautomation::UIElement) -> Option<String> {
    let condition = automation
        .create_property_condition(
            UIProperty::ControlType,
            (ControlType::Document as i32).into(),
            None,
        )
        .ok()?;
    let document = root.find_first(TreeScope::Descendants, &condition).ok()?;
    let pattern = document.get_pattern::<UITextPattern>().ok()?;
    let range = pattern.get_document_range().ok()?;
    let text = range.get_text(12_000).ok()?;
    let text = text.trim().to_string();
    if text.is_empty() { None } else { Some(text) }
}

#[allow(clippy::too_many_arguments)]
fn walk(
    element: &uiautomation::UIElement,
    depth: u16,
    budget: &mut usize,
    lines: &mut Vec<String>,
    seen: &mut std::collections::HashSet<String>,
    elements: &mut Vec<Element>,
    url_candidates: &mut Vec<String>,
    condition: &UICondition,
) {
    if *budget == 0 || depth > MAX_DEPTH {
        return;
    }
    *budget -= 1;

    let control_type = element.get_control_type().ok();
    let role = control_type
        .map(|t| format!("{t:?}"))
        .unwrap_or_else(|| "Unknown".into());

    let mut texts: Vec<String> = Vec::new();
    if let Ok(name) = element.get_name() {
        let name = name.trim();
        if !name.is_empty() && name.chars().count() <= 1_200 {
            texts.push(name.to_string());
        }
    }

    // Edits and documents keep their payload in the value pattern rather than
    // in Name: that is where the browser address bar lives.
    let is_edit =
        control_type == Some(ControlType::Edit) && !element.is_password().unwrap_or(false);
    let is_document = control_type == Some(ControlType::Document);
    if is_edit || is_document {
        if let Ok(pattern) = element.get_pattern::<UIValuePattern>() {
            if let Ok(value) = pattern.get_value() {
                let value = value.trim();
                if !value.is_empty() && value.chars().count() <= 1_200 {
                    texts.push(value.to_string());
                    if is_edit {
                        url_candidates.push(value.to_string());
                    }
                }
            }
        }
    }

    let mut element_text = String::new();
    for text in texts {
        let clean = util::clean_text(&text, 600);
        if clean.is_empty() || seen.contains(&clean) {
            continue;
        }
        seen.insert(clean.clone());
        if !element_text.is_empty() {
            element_text.push_str(" · ");
        }
        element_text.push_str(&clean);
        if lines.len() < 600 {
            lines.push(clean);
        }
    }
    if !element_text.is_empty() {
        elements.push(Element {
            role,
            text: util::clip(&element_text, 500),
            depth,
            ..Default::default()
        });
    }

    if let Ok(children) = element.find_all(TreeScope::Children, condition) {
        for child in children {
            if *budget == 0 {
                break;
            }
            walk(
                &child,
                depth + 1,
                budget,
                lines,
                seen,
                elements,
                url_candidates,
                condition,
            );
        }
    }
}

fn join_lines(lines: Vec<String>) -> Option<String> {
    if lines.is_empty() {
        return None;
    }
    let mut text = String::new();
    for line in lines {
        if text.chars().count() >= 12_000 {
            break;
        }
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(&line);
    }
    Some(text)
}

fn clean(value: String) -> Option<String> {
    let value = value.trim();
    if value.is_empty() {
        None
    } else {
        Some(value.to_string())
    }
}

/// Chooses the most likely browser URL from edit controls. Prefers a value
/// with an explicit scheme; a bare `example.com/path` is accepted and gets
/// `https://` so the privacy filters and the UI see a real URL.
fn pick_url(candidates: &[String]) -> Option<String> {
    let mut bare = None;
    for candidate in candidates {
        if let Some(url) = plausible_url(candidate) {
            if url.contains("://") {
                return Some(url);
            }
            bare.get_or_insert(url);
        }
    }
    bare
}

fn plausible_url(value: &str) -> Option<String> {
    let value = value.trim();
    if value.is_empty() || value.chars().any(char::is_whitespace) {
        return None;
    }
    let lower = value.to_ascii_lowercase();
    for prefix in [
        "http://",
        "https://",
        "file://",
        "view-source:",
        "chrome://",
        "edge://",
        "brave://",
        "about:",
    ] {
        if lower.starts_with(prefix) {
            return Some(value.to_string());
        }
    }
    // A bare host: at least one dot, a 2+ letter alphabetic TLD, no spaces.
    // Search queries that happen to contain a dot ("node.js setup") fail the
    // TLD check and are not treated as URLs.
    let host = value.split('/').next().unwrap_or(value);
    let host = host.split(':').next().unwrap_or(host);
    if host == "localhost" || host.parse::<std::net::Ipv4Addr>().is_ok() || host.starts_with("127.")
    {
        return Some(format!("https://{value}"));
    }
    let (name, tld) = host.rsplit_once('.')?;
    let valid_host = !name.is_empty()
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-._~%".contains(c));
    if valid_host && tld.len() >= 2 && tld.chars().all(|c| c.is_ascii_alphabetic()) {
        return Some(format!("https://{value}"));
    }
    None
}

fn capture_screen(active_bounds: Option<(f64, f64, f64, f64)>) -> Result<image::DynamicImage> {
    let monitors =
        xcap::Monitor::all().map_err(|e| CoreError::Capture(format!("monitors: {e}")))?;
    if monitors.is_empty() {
        return Err(CoreError::Capture("no monitor found".into()));
    }

    // Use the display under the focused window, not the primary one. A window
    // can span displays; its centre is the display the person is looking at.
    let monitor = active_bounds
        .filter(|(_, _, w, h)| *w > 0.0 && *h > 0.0)
        .and_then(|(x, y, w, h)| {
            let cx = (x + w / 2.0) as i32;
            let cy = (y + h / 2.0) as i32;
            xcap::Monitor::from_point(cx, cy).ok()
        })
        .or_else(|| {
            monitors
                .iter()
                .find(|m| m.is_primary().unwrap_or(false))
                .cloned()
        })
        .or_else(|| monitors.into_iter().next())
        .ok_or_else(|| CoreError::Capture("no monitor found".into()))?;

    let image = monitor
        .capture_image()
        .map_err(|e| CoreError::Capture(format!("screen capture: {e}")))?;
    Ok(image::DynamicImage::ImageRgba8(image))
}

/// Runs `tesseract` if present. Absent OCR is not an error: the frame still
/// carries app/window metadata and UIA text when available. Tesseract wants a
/// file, so the native-resolution frame is written as a temporary PNG.
fn ocr(image: &image::DynamicImage, languages: &[String]) -> Option<String> {
    let path =
        std::env::temp_dir().join(format!("timetrace-{}.png", Utc::now().timestamp_millis()));
    image
        .write_to(
            &mut std::fs::File::create(&path).ok()?,
            image::ImageFormat::Png,
        )
        .ok()?;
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
