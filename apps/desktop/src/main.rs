//! Timetrace desktop — a native journal on Rune.
//!
//! The UI never touches the database. It polls the daemon (`TIMETRACE_API`,
//! default `http://127.0.0.1:7788`) on Rune workers through `Latest`, so the
//! frame loop never blocks on HTTP.

#![forbid(unsafe_code)]

mod api;
mod prefs;
mod state;
mod tray;
mod ui;
mod update;

use rune::{App, AppHandle, AppSpec, Key, KeyEvent, TextEdit, Tx};
use state::AppState;

fn load_fixture(s: &mut AppState) {
    let path =
        std::env::var("TIMETRACE_FIXTURE").unwrap_or_else(|_| "fixtures/demo-snapshot.json".into());
    match std::fs::read_to_string(&path)
        .ok()
        .and_then(|raw| serde_json::from_str::<api::Snapshot>(&raw).ok())
    {
        Some(snapshot) => {
            s.day = snapshot.day.day.clone();
            s.snapshot = Some(snapshot);
            s.error = None;
            s.fixture = true;
        }
        None => s.error = Some(format!("fixture not found: {path}")),
    }
}

fn key_capture(s: &mut AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if ev.key == Key::Escape {
        if s.picker_month.take().is_some() {
            return true;
        }
        if !s.multi_selected.is_empty() {
            s.clear_multi();
            return true;
        }
        if s.selected_card.is_some() && s.title_edit_for.is_none() {
            return false;
        }
        if s.selected_span.is_some() || s.selected_card.is_some() {
            s.close_inspector();
            return true;
        }
        if s.day_category.take().is_some() {
            return true;
        }
        return false;
    }
    if !ev.mods.cmd {
        return false;
    }
    match ev.key {
        Key::Command('=') | Key::Command('+') => {
            s.zoom_by(1.1);
            true
        }
        Key::Command('-') => {
            s.zoom_by(0.9);
            true
        }
        Key::Command('0') => {
            s.set_zoom(1.0);
            true
        }
        Key::Command('1') => {
            s.go(api::Screen::Day);
            true
        }
        Key::Command('2') => {
            s.go(api::Screen::Week);
            true
        }
        Key::Command('3') => {
            s.go(api::Screen::Timeline);
            true
        }
        Key::Command('4') => {
            s.go(api::Screen::Focus);
            true
        }
        Key::Command('5') => {
            s.go(api::Screen::Meetings);
            true
        }
        Key::Command('6') | Key::Command(',') => {
            s.go(api::Screen::Settings);
            true
        }
        Key::Command('7') => {
            s.go(api::Screen::Attention);
            true
        }
        Key::Command('r') => {
            s.refresh();
            true
        }
        Key::Command('k') => {
            s.search = TextEdit::new("");
            s.query.clear();
            s.go(api::Screen::Timeline);
            tx.focus("timeline-search", false);
            true
        }
        _ => false,
    }
}

fn on_close(s: &mut AppState, tx: &mut Tx) {
    // A macOS Quit, Cmd-Q or the Dock already decided to end the app.
    if rune::quitting() {
        return;
    }
    if !s.prefs.close_to_tray || !s.tray_ready {
        tx.quit();
        return;
    }
    if s.prefs.hide_dock_icon {
        #[cfg(target_os = "macos")]
        if let Some(app) = &s.app {
            app.set_dock_icon(false);
        }
    }
}

/// Screenshot and script modes are headless: no tray, no update checks.
fn headless() -> bool {
    if std::env::var_os("TIMETRACE_FIXTURE").is_some()
        || std::env::var_os("TIMETRACE_NO_TRAY").is_some()
    {
        return true;
    }
    std::env::args().any(|arg| {
        matches!(
            arg.as_str(),
            "--snap"
                | "--tree"
                | "--script"
                | "--list-scenes"
                | "--list-windows"
                | "--trace"
                | "--strip"
                | "--video"
                | "--html"
                | "--desktop"
        )
    })
}

fn main() {
    let spec = AppSpec::<AppState> {
        scenes: &[
            ("day", |s: &mut AppState| load_fixture(s)),
            ("inspector", |s: &mut AppState| {
                load_fixture(s);
                if let Some(card) = s
                    .snapshot
                    .as_ref()
                    .and_then(|x| x.day.cards.first())
                    .cloned()
                {
                    s.selected_card = Some(card.id.clone());
                    s.title_edit = TextEdit::new(card.display_title());
                    s.title_edit_for = Some(card.id.clone());
                }
            }),
            ("attention", |s: &mut AppState| {
                load_fixture(s);
                s.screen = api::Screen::Attention;
            }),
            ("week", |s: &mut AppState| {
                load_fixture(s);
                s.screen = api::Screen::Week;
            }),
            ("timeline", |s: &mut AppState| {
                load_fixture(s);
                s.screen = api::Screen::Timeline;
                if let Some(id) = s
                    .snapshot
                    .as_ref()
                    .and_then(|x| x.frames.as_ref())
                    .and_then(|f| f.first())
                    .map(|f| f.id.clone())
                {
                    s.selected_frame = Some(id);
                }
            }),
            ("focus", |s: &mut AppState| {
                load_fixture(s);
                s.screen = api::Screen::Focus;
            }),
            ("meetings", |s: &mut AppState| {
                load_fixture(s);
                s.screen = api::Screen::Meetings;
            }),
            ("settings", |s: &mut AppState| {
                load_fixture(s);
                s.screen = api::Screen::Settings;
            }),
        ],
        setup: Some(|s: &mut AppState, waker| s.set_waker(waker)),
        poll: Some(|s: &mut AppState, _, tx: &mut Tx| s.poll(tx)),
        min_size: Some((1080.0, 680.0)),
        ..AppSpec::new("Timetrace", (1380.0, 900.0), AppState::default, ui::view)
    };

    let app = App::new(spec)
        .keep_running()
        .on_close(on_close)
        .on_key_capture(key_capture);
    let handle: AppHandle<AppState> = app.handle();
    let state_handle = handle.clone();
    handle.update(move |s, _| s.app = Some(state_handle));

    // The menu-bar / tray icon lives for the whole run; dropping it removes it.
    let tray = if headless() {
        None
    } else {
        tray::install(handle.clone())
    };
    if tray.is_some() {
        handle.update(move |s, _| s.tray_ready = true);
    }

    let ready = handle.clone();
    app.init(AppState::default)
        .on_ready(move |_| {
            ready.update(|s, tx| {
                tx.instant();
                if std::env::var("TIMETRACE_FIXTURE").is_err() {
                    s.begin(api::Action::Load);
                }
            });
        })
        .run();
    drop(tray);
}
