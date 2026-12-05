//! macOS capture: screen via `xcap`, accessibility text via the AX API,
//! active window via `active-win-pos-rs`, OCR via `tesseract` as a fallback.
//!
//! Accessibility is the primary text source: it is fast, gives semantic
//! elements and privacy-respecting text without pixels. OCR only runs when AX
//! returns nothing useful (games, canvas apps, remote desktops).

use std::io::Cursor;
use std::process::Command;

use accessibility::{AXAttribute, AXUIElement};
use accessibility_sys::AXIsProcessTrustedWithOptions;
use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use core_foundation::base::{CFType, TCFType};
use core_foundation::boolean::CFBoolean;
use core_foundation::dictionary::CFDictionary;
use core_foundation::string::CFString;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    /// Cheap permission query: does *this* process hold Screen Recording?
    fn CGPreflightScreenCaptureAccess() -> bool;
    /// Shows the system prompt, adds the app to System Settings and returns
    /// whether access is granted. Safe to call when access already exists.
    fn CGRequestScreenCaptureAccess() -> bool;
    /// The current login session, or null when no one is logged in.
    fn CGSessionCopyCurrentDictionary() -> *const std::ffi::c_void;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFDictionaryGetValue(
        dict: *const std::ffi::c_void,
        key: *const std::ffi::c_void,
    ) -> *const std::ffi::c_void;
    fn CFStringCreateWithCString(
        alloc: *const std::ffi::c_void,
        c_str: *const std::ffi::c_char,
        encoding: u32,
    ) -> *const std::ffi::c_void;
    fn CFBooleanGetValue(boolean: *const std::ffi::c_void) -> u8;
    fn CFRelease(cf: *const std::ffi::c_void);
}

use timetrace_core::config::CaptureConfig;
use timetrace_core::model::{CaptureSample, CapturedFrame, Element, TextSource};
use timetrace_core::util;
use timetrace_core::{CoreError, Result};

use crate::CaptureBackend;

pub struct MacBackend {
    config: CaptureConfig,
    last_at: Option<DateTime<Utc>>,
    last_emit_at: Option<DateTime<Utc>>,
    last_hash: String,
}

impl MacBackend {
    pub fn new(config: CaptureConfig) -> Self {
        Self {
            config,
            last_at: None,
            last_emit_at: None,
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

        // Screen Recording is what makes a capture contain windows at all. A
        // denied process still gets a desktop-wallpaper image from CoreGraphics,
        // which is worse than no frame: it looks like a real screenshot. Refuse
        // to store that and let the permission banner explain what to grant.
        if !screen_recording_trusted() {
            return Err(CoreError::Capture(
                "Screen Recording is not granted to Timetrace — grant it in System Settings, then restart the app"
                    .into(),
            ));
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
        let pid = active.as_ref().map(|w| w.process_id as i32);
        // Pick the display the active window sits on. Capturing the primary
        // monitor regardless of focus is how a second-monitor setup ends up
        // storing nothing but wallpaper.
        let active_bounds = active.as_ref().map(|w| {
            (
                w.position.x,
                w.position.y,
                w.position.width,
                w.position.height,
            )
        });

        // AX first. With permission this replaces a slow full-screen OCR pass
        // for almost every native and browser window.
        let ax = pid
            .filter(|pid| *pid > 0)
            .and_then(accessibility_snapshot)
            .unwrap_or_default();
        if window.is_none() {
            window = ax.window.clone();
        }
        let url = ax
            .url
            .clone()
            .or_else(|| app.as_deref().and_then(browser_url));

        let mut text = ax.text.clone();
        let mut elements = ax.elements.clone();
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
        let mut png = Vec::new();
        image
            .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
            .map_err(|e| CoreError::Capture(format!("png encode: {e}")))?;

        if source == TextSource::None && self.config.allow_ocr {
            if let Some(ocr_text) = ocr(&png, &self.config.ocr_languages) {
                text = Some(ocr_text.clone());
                source = TextSource::Ocr;
                for line in ocr_text.lines().take(40) {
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
        }

        if let Some(w) = &window {
            if !elements.iter().any(|e| e.role == "AXWindow") {
                elements.insert(
                    0,
                    Element {
                        role: "AXWindow".into(),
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
            document: ax.document,
            focused: true,
            device: Some("macos".into()),
            text: text.map(|t| util::clip(&t, self.config.max_text_chars)),
            text_source: source,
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

        // A static screen still proves presence. Emit an idle frame once per
        // idle interval so the journal can cover long reading/browsing stretches.
        let idle_due = self
            .last_emit_at
            .map(|at| now - at >= Duration::seconds(self.config.idle_interval_secs as i64))
            .unwrap_or(true);
        if unchanged && !idle_due {
            return Ok(None);
        }
        frame.idle = unchanged;
        self.last_emit_at = Some(now);

        Ok(Some(CaptureSample {
            frame,
            events: vec![],
        }))
    }
}

#[derive(Default)]
struct AxSnapshot {
    text: Option<String>,
    elements: Vec<Element>,
    window: Option<String>,
    document: Option<String>,
    url: Option<String>,
}

/// True when this process holds the Accessibility permission.
pub fn accessibility_trusted(prompt: bool) -> bool {
    let key = CFString::from_static_string("AXTrustedCheckOptionPrompt");
    let value = CFBoolean::true_value();
    let pairs = [(key.as_CFType(), value.as_CFType())];
    let options = CFDictionary::from_CFType_pairs(&pairs);
    let options = options.as_concrete_TypeRef();
    if prompt {
        unsafe { AXIsProcessTrustedWithOptions(options) }
    } else {
        unsafe { AXIsProcessTrustedWithOptions(std::ptr::null()) }
    }
}

/// True when this process can capture the screen (Screen Recording granted).
///
/// This asks CoreGraphics instead of taking a full screenshot: the probe runs
/// from the permission poll every 30 seconds and must stay cheap.
pub fn screen_recording_trusted() -> bool {
    unsafe { CGPreflightScreenCaptureAccess() }
}

/// Asks macOS for Screen Recording. The system shows its own prompt while the
/// permission is still missing and puts the responsible app (Timetrace) in
/// System Settings, so the user can flip the switch there too.
pub fn request_screen_recording() -> bool {
    unsafe { CGRequestScreenCaptureAccess() }
}

/// Whether the login session is currently locked. `None` when the session
/// dictionary is unavailable (no graphical login, or a remote-only session).
pub fn screen_locked() -> Option<bool> {
    /// `kCFStringEncodingUTF8`.
    const UTF8: u32 = 0x0800_0100;
    unsafe {
        let session = CGSessionCopyCurrentDictionary();
        if session.is_null() {
            return None;
        }
        let key =
            CFStringCreateWithCString(std::ptr::null(), c"CGSSessionScreenIsLocked".as_ptr(), UTF8);
        if key.is_null() {
            CFRelease(session);
            return None;
        }
        let value = CFDictionaryGetValue(session, key);
        let locked = if value.is_null() {
            Some(false)
        } else {
            Some(CFBooleanGetValue(value) != 0)
        };
        CFRelease(key);
        CFRelease(session);
        locked
    }
}

fn accessibility_snapshot(pid: i32) -> Option<AxSnapshot> {
    let app = AXUIElement::application(pid);
    let focused = app
        .attribute(&AXAttribute::focused_window())
        .or_else(|_| app.attribute(&AXAttribute::main_window()))
        .ok();
    let window = focused.as_ref().and_then(|w| attr_string(w, "AXTitle"));
    let document = focused.as_ref().and_then(|w| attr_string(w, "AXDocument"));
    let url = focused
        .as_ref()
        .and_then(|w| attr_string(w, "AXURL").or_else(|| attr_string(w, "AXDocument")))
        .filter(|s| s.starts_with("http"));

    let root = focused.unwrap_or(app);
    let mut snapshot = AxSnapshot {
        window,
        document,
        url,
        ..Default::default()
    };
    let mut lines: Vec<String> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut budget = 420usize;
    walk(
        &root,
        0,
        &mut budget,
        &mut lines,
        &mut seen,
        &mut snapshot.elements,
    );

    if !lines.is_empty() {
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
        snapshot.text = Some(text);
    }
    Some(snapshot)
}

fn walk(
    element: &AXUIElement,
    depth: u16,
    budget: &mut usize,
    lines: &mut Vec<String>,
    seen: &mut std::collections::HashSet<String>,
    elements: &mut Vec<Element>,
) {
    if *budget == 0 || depth > 22 {
        return;
    }
    *budget -= 1;

    let role = attr_string(element, "AXRole").unwrap_or_default();
    let mut texts: Vec<String> = Vec::new();
    for name in [
        "AXTitle",
        "AXValue",
        "AXDescription",
        "AXLabelValue",
        "AXPlaceholderValue",
        "AXHelp",
    ] {
        if let Some(value) = attr_string(element, name) {
            let value = value.trim();
            if !value.is_empty() && value.chars().count() <= 1_200 {
                texts.push(value.to_string());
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
            role: if role.is_empty() {
                "AXUnknown".into()
            } else {
                role.clone()
            },
            text: util::clip(&element_text, 500),
            depth,
            ..Default::default()
        });
    }

    if let Ok(children) = element.attribute(&AXAttribute::children()) {
        for child in children.into_iter() {
            if *budget == 0 {
                break;
            }
            walk(&child, depth + 1, budget, lines, seen, elements);
        }
    }
}

fn attr_string(element: &AXUIElement, name: &str) -> Option<String> {
    let key = CFString::new(name);
    let attr = AXAttribute::<CFType>::new(&key);
    let value = element.attribute(&attr).ok()?;
    if let Some(s) = value.downcast::<CFString>() {
        let s = s.to_string();
        let s = s.trim();
        if s.is_empty() {
            None
        } else {
            Some(s.to_string())
        }
    } else {
        None
    }
}

fn capture_screen(active_bounds: Option<(f64, f64, f64, f64)>) -> Result<image::DynamicImage> {
    let monitors =
        xcap::Monitor::all().map_err(|e| CoreError::Capture(format!("monitors: {e}")))?;
    if monitors.is_empty() {
        return Err(CoreError::Capture(
            "no monitor found — Screen Recording is probably not granted to Timetrace".into(),
        ));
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
/// carries app/window metadata and AX text when available.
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
        "Google Chrome" | "Chromium" => {
            "tell application \"Google Chrome\" to get URL of active tab of front window"
        }
        "Arc" => "tell application \"Arc\" to get URL of active tab of front window",
        "Brave Browser" => {
            "tell application \"Brave Browser\" to get URL of active tab of front window"
        }
        "Microsoft Edge" => {
            "tell application \"Microsoft Edge\" to get URL of active tab of front window"
        }
        "Firefox" | "Firefox Developer Edition" => {
            "tell application \"Firefox\" to get URL of front document"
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
