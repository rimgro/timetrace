//! macOS capture: screen via `xcap`, accessibility text via the AX API,
//! active window via `active-win-pos-rs`, OCR via `tesseract` as a fallback.
//!
//! Accessibility is the primary text source: it is fast, gives semantic
//! elements and privacy-respecting text without pixels. OCR only runs when AX
//! returns nothing useful (games, canvas apps, remote desktops).

use std::process::Command;

use accessibility::{AXAttribute, AXUIElement};
use accessibility_sys::AXIsProcessTrustedWithOptions;
use appkit_nsworkspace_bindings::{
    INSRunningApplication, INSWorkspace, NSString_NSStringExtensionMethods, NSWorkspace,
};
use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use core_foundation::base::{CFGetTypeID, CFType, CFTypeRef, TCFType};
use core_foundation::boolean::CFBoolean;
use core_foundation::dictionary::{
    CFDictionary, CFDictionaryGetTypeID, CFDictionaryGetValueIfPresent, CFDictionaryRef,
};
use core_foundation::number::{
    CFNumberGetTypeID, CFNumberGetValue, CFNumberRef, kCFNumberSInt64Type,
};
use core_foundation::string::{CFString, CFStringGetTypeID, CFStringRef};
use core_graphics::base::boolean_t;
use core_graphics::display::{
    CFArrayGetCount, CFArrayGetValueAtIndex, CGWindowListCopyWindowInfo, CGWindowListOption,
    kCGNullWindowID, kCGWindowListExcludeDesktopElements, kCGWindowListOptionOnScreenOnly,
};
use core_graphics::geometry::CGRect;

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
use timetrace_core::model::{CaptureSample, CaptureTrigger, CapturedFrame, Element, TextSource};
use timetrace_core::util;
use timetrace_core::{CoreError, Result};

use crate::CaptureBackend;

pub struct MacBackend {
    config: CaptureConfig,
    last_at: Option<DateTime<Utc>>,
    last_emit_at: Option<DateTime<Utc>>,
    last_hash: String,
    /// Perceptual hash of the previous capture, for change detection.
    last_visual_hash: u64,
    have_visual: bool,
    /// Perceptual hash of the last image that actually reached the store.
    /// Comparing against this (not the previous capture) lets slow visual drift
    /// accumulate instead of reusing one stale screenshot forever.
    last_stored_visual: Option<Visual>,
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

impl MacBackend {
    pub fn new(config: CaptureConfig) -> Self {
        Self {
            config,
            last_at: None,
            last_emit_at: None,
            last_hash: String::new(),
            last_visual_hash: 0,
            have_visual: false,
            last_stored_visual: None,
        }
    }
}

/// The frontmost app and window. `active-win` occasionally fails to match the
/// frontmost app to an on-screen window (notably after lock/unlock and
/// full-screen transitions); the NSWorkspace fallback still gives the app and
/// its pid so accessibility text is not lost.
#[derive(Debug, Clone)]
pub struct Frontmost {
    pub app: String,
    pub window: String,
    pub window_id: String,
    pub pid: i32,
    pub bounds: Option<(f64, f64, f64, f64)>,
}

pub fn frontmost() -> Option<Frontmost> {
    // The WindowServer's on-screen list is ordered front to back and is live for
    // any process. NSWorkspace (and therefore the active-win crate) caches the
    // frontmost app in a daemon without a Cocoa run loop: it keeps returning the
    // app that was in front when the engine started. That was the silent
    // metadata outage. Ask the WindowServer directly first.
    if let Some(front) = cg_frontmost() {
        return Some(front);
    }
    let (app, pid) = match ns_frontmost() {
        Some(app) => Some(app),
        None => active_win_pos_rs::get_active_window()
            .ok()
            .filter(|w| !w.app_name.is_empty())
            .map(|w| (w.app_name, w.process_id as i32)),
    }?;
    let win = active_win_pos_rs::get_active_window()
        .ok()
        .filter(|w| w.process_id as i32 == pid);
    Some(Frontmost {
        app,
        window: win
            .as_ref()
            .map(|w| w.title.clone())
            .filter(|s| !s.is_empty())
            .unwrap_or_default(),
        window_id: win
            .as_ref()
            .map(|w| w.window_id.clone())
            .unwrap_or_default(),
        pid,
        bounds: win.as_ref().map(|w| {
            (
                w.position.x,
                w.position.y,
                w.position.width,
                w.position.height,
            )
        }),
    })
}

/// The frontmost visible window, straight from the WindowServer. The first
/// layer-0 window in the on-screen list is the one the user is looking at.
fn cg_frontmost() -> Option<Frontmost> {
    const OPTIONS: CGWindowListOption =
        kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements;
    let list = unsafe { CGWindowListCopyWindowInfo(OPTIONS, kCGNullWindowID) };
    if list.is_null() {
        return None;
    }
    let count = unsafe { CFArrayGetCount(list) };
    let mut front = None;
    for i in 0..count {
        let dict = unsafe { CFArrayGetValueAtIndex(list, i) as CFDictionaryRef };
        if dict.is_null() {
            continue;
        }
        if dict_i64(dict, "kCGWindowLayer") != Some(0) {
            continue;
        }
        if dict_i64(dict, "kCGWindowAlpha").unwrap_or(1) <= 0 {
            continue;
        }
        let Some(rect) = dict_rect(dict, "kCGWindowBounds") else {
            continue;
        };
        if rect.size.width < 50.0 || rect.size.height < 50.0 {
            continue;
        }
        let Some(pid) = dict_i64(dict, "kCGWindowOwnerPID") else {
            continue;
        };
        let Some(app) = dict_string(dict, "kCGWindowOwnerName") else {
            continue;
        };
        if app.is_empty() {
            continue;
        }
        front = Some(Frontmost {
            app,
            window: dict_string(dict, "kCGWindowName").unwrap_or_default(),
            window_id: dict_i64(dict, "kCGWindowNumber")
                .map(|n| n.to_string())
                .unwrap_or_default(),
            pid: pid as i32,
            bounds: Some((
                rect.origin.x,
                rect.origin.y,
                rect.size.width,
                rect.size.height,
            )),
        });
        break;
    }
    unsafe { CFRelease(list as CFTypeRef) };
    front
}

fn dict_value(dict: CFDictionaryRef, key: &str) -> Option<*const std::ffi::c_void> {
    let cf_key = CFString::new(key);
    let mut value: *const std::ffi::c_void = std::ptr::null();
    let found = unsafe {
        CFDictionaryGetValueIfPresent(dict, cf_key.as_CFTypeRef() as *const _, &mut value)
    };
    if found != 0 { Some(value) } else { None }
}

fn dict_i64(dict: CFDictionaryRef, key: &str) -> Option<i64> {
    let value = dict_value(dict, key)?;
    if unsafe { CFGetTypeID(value) } != unsafe { CFNumberGetTypeID() } {
        return None;
    }
    let number = value as CFNumberRef;
    let mut out = 0i64;
    let ok =
        unsafe { CFNumberGetValue(number, kCFNumberSInt64Type, (&mut out as *mut i64).cast()) };
    if ok { Some(out) } else { None }
}

fn dict_string(dict: CFDictionaryRef, key: &str) -> Option<String> {
    let value = dict_value(dict, key)?;
    if unsafe { CFGetTypeID(value) } != unsafe { CFStringGetTypeID() } {
        return None;
    }
    let string = unsafe { CFString::wrap_under_get_rule(value as CFStringRef) };
    Some(string.to_string())
}

fn dict_rect(dict: CFDictionaryRef, key: &str) -> Option<CGRect> {
    let value = dict_value(dict, key)?;
    if unsafe { CFGetTypeID(value) } != unsafe { CFDictionaryGetTypeID() } {
        return None;
    }
    let mut rect: CGRect = unsafe { std::mem::zeroed() };
    unsafe { CGRectMakeWithDictionaryRepresentation(value as CFDictionaryRef, &mut rect) };
    Some(rect)
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGRectMakeWithDictionaryRepresentation(
        dict: CFDictionaryRef,
        rect: *mut CGRect,
    ) -> boolean_t;
}

fn ns_frontmost() -> Option<(String, i32)> {
    unsafe {
        let app = NSWorkspace::sharedWorkspace().frontmostApplication();
        let pid = app.processIdentifier();
        let name = app.localizedName();
        let cstr = name.UTF8String();
        if cstr.is_null() {
            return None;
        }
        let name = std::ffi::CStr::from_ptr(cstr)
            .to_string_lossy()
            .into_owned();
        if name.is_empty() {
            None
        } else {
            Some((name, pid))
        }
    }
}

#[async_trait]
impl CaptureBackend for MacBackend {
    fn name(&self) -> &str {
        "macos"
    }

    async fn capture(&mut self, trigger: CaptureTrigger) -> Result<Option<CaptureSample>> {
        let now = Utc::now();
        // A focus change should be caught immediately instead of waiting for
        // the timer, but a burst of switches still needs coalescing.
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

        let front = frontmost();
        let app = front
            .as_ref()
            .map(|f| f.app.clone())
            .filter(|s| !s.is_empty());
        let mut window = front
            .as_ref()
            .map(|f| f.window.clone())
            .filter(|s| !s.is_empty());
        let pid = front.as_ref().map(|f| f.pid);
        // Pick the display the active window sits on. Capturing the primary
        // monitor regardless of focus is how a second-monitor setup ends up
        // storing nothing but wallpaper.
        let active_bounds = front.as_ref().and_then(|f| f.bounds);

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
        let visual = crate::encode::visual_hash(&image);

        if source == TextSource::None && self.config.allow_ocr {
            if let Some(ocr_text) = ocr(&image, &self.config.ocr_languages) {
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

        // A static screen still proves presence. Emit an idle frame once per
        // idle interval so the journal can cover long reading/browsing stretches.
        let idle_due = self
            .last_emit_at
            .map(|at| now - at >= Duration::seconds(self.config.idle_interval_secs as i64))
            .unwrap_or(true);
        if unchanged && !idle_due {
            return Ok(None);
        }

        // Compression happens after OCR, which wants the native pixels, and only
        // for frames that will actually be emitted. A screen that looks like the
        // last stored one reuses its path: no new file, no encode.
        if self.config.keep_snapshots {
            let reuse = self.last_stored_visual.as_ref().is_some_and(|last| {
                last.app == frame.app
                    && last.window == frame.window
                    && util::hamming(last.hash, visual) <= VISUAL_DEDUPE_DISTANCE
            });
            if reuse {
                frame.snapshot_reuse = true;
            } else {
                frame.snapshot_png = Some(crate::encode::encode(image, &self.config)?);
                self.last_stored_visual = Some(Visual {
                    hash: visual,
                    app: frame.app.clone(),
                    window: frame.window.clone(),
                });
            }
        }

        frame.idle = unchanged;
        frame.trigger = if unchanged {
            CaptureTrigger::Idle
        } else if trigger == CaptureTrigger::Timer && visual_changed && !content_changed {
            CaptureTrigger::Visual
        } else {
            trigger
        };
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
/// carries app/window metadata and AX text when available. Tesseract wants a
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
    // A GUI app started by LaunchServices gets launchd's PATH, which does not
    // include Homebrew. Absolute candidates keep the OCR fallback alive in the
    // packaged bundle; the bare name still works for terminal runs.
    let program = ["/opt/homebrew/bin/tesseract", "/usr/local/bin/tesseract"]
        .into_iter()
        .find(|p| std::path::Path::new(p).exists())
        .unwrap_or("tesseract");
    let mut command = Command::new(program);
    command
        .arg(&path)
        .arg("stdout")
        .arg("-l")
        .arg(&langs)
        .arg("--psm")
        .arg("6");
    if std::env::var_os("TESSDATA_PREFIX").is_none() {
        for dir in ["/opt/homebrew/share/tessdata", "/usr/local/share/tessdata"] {
            if std::path::Path::new(dir).is_dir() {
                command.env("TESSDATA_PREFIX", dir);
                break;
            }
        }
    }
    let output = command.output();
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visual_hash_is_stable_and_notices_a_screen_change() {
        let flat = image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
            64,
            32,
            image::Rgba([20, 20, 20, 255]),
        ));
        let mut split = image::RgbaImage::new(64, 32);
        for (x, _y, p) in split.enumerate_pixels_mut() {
            let v = if x < 32 { 220 } else { 20 };
            *p = image::Rgba([v, v, v, 255]);
        }
        let split = image::DynamicImage::ImageRgba8(split);
        assert_eq!(
            crate::encode::visual_hash(&flat),
            crate::encode::visual_hash(&flat.clone())
        );
        assert_ne!(
            crate::encode::visual_hash(&flat),
            crate::encode::visual_hash(&split)
        );
    }
}
