//! The whole Timetrace desktop interface.

use chrono::{Datelike, Timelike};
use rune::color::hex;
use rune::{
    Align, Color, Cursor, Cx, Drag, El, Icon, Phase, ScrollSpec, TextEdit, TextStyle, Tx, col, el,
    icon, row, text, text_input,
};

use crate::api::{self, Action, CaptureEvent, Card, Day, Screen, Span};
use crate::prefs::Prefs;
use crate::state::{self, AppState, human_minutes, minutes_between, minutes_of_day, relative_age};
use crate::update::Phase as UpdatePhase;

pub const RAIL: f32 = 224.0;
pub const ASIDE: f32 = 340.0;

// One radius scale for the whole app: small controls and calendar cards,
// panels, and pills. Nothing in between.
const R_SM: f32 = 6.0;
const R_MD: f32 = 8.0;
const R_LG: f32 = 11.0;
const R_PILL: f32 = 999.0;

// ---------------------------------------------------------------- glyphs

const ICON_CHEVRON_LEFT: Icon = Icon {
    name: "tt-chevron-left",
    view: 16.0,
    body: r#"<path d="M9.5 4.5L6 8L9.5 11.5" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
const ICON_CHEVRON_RIGHT: Icon = Icon {
    name: "tt-chevron-right",
    view: 16.0,
    body: r#"<path d="M6.5 4.5L10 8L6.5 11.5" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
const ICON_REFRESH: Icon = Icon {
    name: "tt-refresh",
    view: 16.0,
    body: r#"<path d="M13 8a5 5 0 1 1-1.5-3.6M13 2.5V5H10.5" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
const ICON_CLOSE: Icon = Icon {
    name: "tt-close",
    view: 16.0,
    body: r#"<path d="M4.5 4.5L11.5 11.5M11.5 4.5L4.5 11.5" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/>"#,
};
const ICON_MINUS: Icon = Icon {
    name: "tt-minus",
    view: 16.0,
    body: r#"<path d="M3.5 8H12.5" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/>"#,
};
const ICON_PLUS: Icon = Icon {
    name: "tt-plus",
    view: 16.0,
    body: r#"<path d="M8 3.5V12.5M3.5 8H12.5" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/>"#,
};
const ICON_PLAY: Icon = Icon {
    name: "tt-play",
    view: 16.0,
    body: r#"<path d="M5.5 3.8L12 8L5.5 12.2V3.8Z" fill="currentColor"/>"#,
};
const ICON_PAUSE: Icon = Icon {
    name: "tt-pause",
    view: 16.0,
    body: r#"<rect x="4.2" y="3.5" width="2.4" height="9" rx="1" fill="currentColor"/><rect x="9.4" y="3.5" width="2.4" height="9" rx="1" fill="currentColor"/>"#,
};
const ICON_RECORD: Icon = Icon {
    name: "tt-record",
    view: 16.0,
    body: r#"<circle cx="8" cy="8" r="4" fill="currentColor"/>"#,
};
const ICON_STOP: Icon = Icon {
    name: "tt-stop",
    view: 16.0,
    body: r#"<rect x="5" y="5" width="6" height="6" rx="1.2" fill="currentColor"/>"#,
};
const ICON_LOCK: Icon = Icon {
    name: "tt-lock",
    view: 16.0,
    body: r#"<rect x="3.5" y="7" width="9" height="6.5" rx="1.5" stroke="currentColor"/><path d="M5.5 7V4.8a2.5 2.5 0 0 1 5 0V7" stroke="currentColor" stroke-linecap="round"/>"#,
};
const ICON_MOON: Icon = Icon {
    name: "tt-moon",
    view: 16.0,
    body: r#"<path d="M12.8 9.6A5.2 5.2 0 0 1 6.4 3.2a5.3 5.3 0 1 0 6.4 6.4Z" stroke="currentColor" stroke-linejoin="round"/>"#,
};
const ICON_SUN: Icon = Icon {
    name: "tt-sun",
    view: 16.0,
    body: r#"<circle cx="8" cy="8" r="2.6" stroke="currentColor"/><path d="M8 1.8V3.2M8 12.8V14.2M1.8 8H3.2M12.8 8H14.2M3.6 3.6L4.6 4.6M11.4 11.4L12.4 12.4M12.4 3.6L11.4 4.6M4.6 11.4L3.6 12.4" stroke="currentColor" stroke-linecap="round"/>"#,
};

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color,
    pub rail: Color,
    pub panel: Color,
    pub panel2: Color,
    pub panel3: Color,
    pub line: Color,
    pub text: Color,
    pub muted: Color,
    pub faint: Color,
    pub accent: Color,
    pub violet: Color,
    pub blue: Color,
    pub green: Color,
    pub red: Color,
    pub amber: Color,
}

const BRAND: Icon = Icon {
    name: "tt-BRAND",
    view: 24.0,
    body: r#"<path fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" d="M3 6v12M9 3v8m0 4v6M15 6v10M21 10v8"/>"#,
};
const SEARCH: Icon = Icon {
    name: "tt-SEARCH",
    view: 24.0,
    body: r#"<path fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" d="M18 10.5a7.5 7.5 0 1 1-15 0 7.5 7.5 0 0 1 15 0M16 16l5 5"/>"#,
};
const DAY: Icon = Icon {
    name: "tt-DAY",
    view: 24.0,
    body: r#"<path fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" d="M4 5h16v16H4zM4 10h16M8 3v4M16 3v4M8 14h.1M12 14h.1M16 14h.1M8 17h.1M12 17h.1"/>"#,
};
const WEEK: Icon = Icon {
    name: "tt-WEEK",
    view: 24.0,
    body: r#"<path fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" d="M4 5h16v16H4zM4 10h16M8 3v4M16 3v4M8 14h4M12 17h4"/>"#,
};
const BOLT: Icon = Icon {
    name: "tt-BOLT",
    view: 24.0,
    body: r#"<path fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" d="M14 2 3 14h8l-1 8 11-12h-8z"/>"#,
};
const TARGET: Icon = Icon {
    name: "tt-TARGET",
    view: 24.0,
    body: r#"<path fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" d="M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0M18 12a6 6 0 1 1-12 0 6 6 0 0 1 12 0M13 12a1 1 0 1 1-2 0 1 1 0 0 1 2 0"/>"#,
};
const FILM: Icon = Icon {
    name: "tt-FILM",
    view: 24.0,
    body: r#"<path fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" d="M3 3h18v18H3zM7 3v18M17 3v18M3 12h18M3 7h4M3 17h4M17 7h4M17 17h4"/>"#,
};
const VIDEO: Icon = Icon {
    name: "tt-VIDEO",
    view: 24.0,
    body: r#"<path fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" d="M4 6h10q2 0 2 2v8q0 2-2 2H4q-2 0-2-2V8q0-2 2-2M16 10l6-4v12l-6-4"/>"#,
};
const GEAR: Icon = Icon {
    name: "tt-GEAR",
    view: 24.0,
    body: r#"<path fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" d="M10 2h4l1 3 2 1 3-.5 2 3.5-2 2v2l2 2-2 3.5-3-.5-2 1-1 3h-4l-1-3-2-1-3 .5L2 15l2-2v-2L2 9l2-3.5L7 6l2-1zM15 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0"/>"#,
};
/// Neutral surfaces from web-prototype/src/index.css, in sRGB.
fn palette(s: &AppState) -> Palette {
    let c = |light: &str, dark: &str| hex(if s.prefs.dark { dark } else { light }).unwrap();
    Palette {
        bg: c("#ffffff", "#151519"),
        rail: c("#fbfbfb", "#1d1d21"),
        panel: c("#ffffff", "#1c1c21"),
        panel2: c("#f4f4f5", "#29292e"),
        panel3: c("#efeff1", "#2e2e33"),
        line: c("#e4e4e7", "#303036"),
        text: c("#1d1d20", "#efeff1"),
        muted: c("#70707b", "#9999a3"),
        faint: c("#686872", "#a0a0aa"),
        accent: c("#222225", "#efeff1"),
        violet: c("#7256cf", "#a897ff"),
        blue: c("#356ed0", "#79aaff"),
        green: c("#16754d", "#79d9af"),
        red: c("#c8283e", "#ff828c"),
        amber: c("#966416", "#eac06d"),
    }
}
const HERO: TextStyle = TextStyle::new(24.0, 600.0).tracking(-0.3);
const H3: TextStyle = TextStyle::new(14.5, 600.0).tracking(-0.1);
const BODY: TextStyle = TextStyle::new(13.0, 430.0).lh(19.0);
const SMALL: TextStyle = TextStyle::new(12.0, 430.0).lh(16.0);
const LABEL: TextStyle = TextStyle::new(11.0, 550.0).tracking(0.1);
const NUM: TextStyle = TextStyle::new(12.0, 500.0).features("'tnum' 1");

pub fn cat_color(id: &str, p: &Palette) -> Color {
    match id {
        "work" => hex("#8b7cf6").unwrap(),
        "personal" => hex("#6a9dff").unwrap(),
        "distraction" => hex("#ff6b61").unwrap(),
        "idle" => hex("#9aa3ad").unwrap(),
        "system" => hex("#8a8676").unwrap(),
        "entertainment" | "fun" | "media" => p.amber,
        "learning" | "study" => p.violet,
        "health" => p.red.mix(p.amber, 0.55),
        "social" => p.blue.mix(p.violet, 0.5),
        "" | "none" | "unprocessed" => p.faint,
        _ => p.muted,
    }
}

pub fn category_color(day: Option<&Day>, id: &str, p: &Palette) -> Color {
    match id {
        "work" | "personal" | "distraction" | "idle" | "system" | "entertainment" | "fun"
        | "media" | "learning" | "study" | "health" | "social" | "" | "none" | "unprocessed" => {
            cat_color(id, p)
        }
        _ => day
            .and_then(|d| d.categories.iter().find(|c| c.id == id))
            .and_then(|cat| hex(&cat.color))
            .unwrap_or(p.muted),
    }
}

/// The colour for a weekly total: the palette's hue for a built-in category,
/// the user's own colour for a custom one.
pub fn category_total_color(cat: &api::CategoryTotal, p: &Palette) -> Color {
    match cat.id.as_str() {
        "work" | "personal" | "distraction" | "idle" | "system" | "entertainment" | "fun"
        | "media" | "learning" | "study" | "health" | "social" => cat_color(&cat.id, p),
        _ => hex(&cat.color).unwrap_or(p.muted),
    }
}

fn default_category_name_en(id: &str) -> Option<&'static str> {
    match id {
        "work" => Some("Work"),
        "personal" => Some("Personal"),
        "distraction" => Some("Distraction"),
        "idle" => Some("Idle"),
        "system" => Some("System"),
        "entertainment" => Some("Entertainment"),
        "fun" => Some("Fun"),
        "media" => Some("Media"),
        "learning" => Some("Learning"),
        "study" => Some("Study"),
        "health" => Some("Health"),
        "social" => Some("Social"),
        _ => None,
    }
}

fn default_category_name_ru(id: &str) -> Option<&'static str> {
    match id {
        "work" => Some("Работа"),
        "personal" => Some("Личное"),
        "distraction" => Some("Отвлечение"),
        "idle" => Some("Простой"),
        "system" => Some("Система"),
        "entertainment" | "fun" | "media" => Some("Развлечение"),
        "learning" | "study" => Some("Учёба"),
        "health" => Some("Здоровье"),
        "social" => Some("Общение"),
        _ => None,
    }
}

/// Keep a name the user gave a category; only the engine's English defaults
/// get the interface's Russian label.
fn display_category_name(api_name: Option<&str>, id: &str) -> String {
    let api_name = api_name.map(str::trim).filter(|name| !name.is_empty());
    if let Some(name) = api_name {
        let is_default = default_category_name_en(id) == Some(name);
        if !is_default {
            return name.to_string();
        }
    }
    default_category_name_ru(id)
        .map(str::to_string)
        .or_else(|| api_name.map(str::to_string))
        .unwrap_or_else(|| "Другое".into())
}

/// A weekly row's label: the built-in names are localised, custom
/// categories keep the name the user gave them.
pub fn category_total_name(cat: &api::CategoryTotal) -> String {
    display_category_name(Some(&cat.name), &cat.id)
}

pub fn category_name(day: Option<&Day>, id: &str) -> String {
    if id.is_empty() || id == "none" || id == "unprocessed" {
        return "Не разобрано".into();
    }
    let api_name = day
        .and_then(|d| d.categories.iter().find(|c| c.id == id))
        .map(|cat| cat.name.as_str());
    display_category_name(api_name, id)
}

// ------------------------------------------------------------------- helpers

fn dot(color: Color, size: f32) -> El {
    el().size(size, size).radius(size / 2.0).fill(color)
}

fn overline(text_value: impl Into<String>, p: &Palette) -> El {
    let value: String = text_value.into();
    text(value).font(LABEL).color(p.muted)
}

fn chip(text_value: impl Into<String>, color: Color, p: &Palette) -> El {
    row()
        .center_y()
        .gap(5.0)
        .padding(8.0)
        .py(3.0)
        .radius(R_PILL)
        .fill(color.alpha(0.13))
        .child(dot(color, 5.0))
        .child(text(text_value).font(SMALL).color(color.mix(p.text, 0.3)))
}

fn ghost_chip(text_value: impl Into<String>, p: &Palette) -> El {
    text(text_value)
        .font(NUM)
        .padding(8.0)
        .py(3.0)
        .radius(R_PILL)
        .color(p.muted)
        .fill(p.panel2)
}

fn button(text_value: impl Into<String>, p: &Palette, primary: bool) -> El {
    let (bg, fg) = if primary {
        (p.accent, p.bg)
    } else {
        (p.panel2, p.text)
    };
    text(text_value)
        .font(SMALL)
        .padding(11.0)
        .py(7.0)
        .radius(R_MD)
        .fill(bg)
        .color(fg)
        .hover_fill(if primary {
            p.accent.mix(p.bg, 0.10)
        } else {
            p.panel3
        })
        .press_fill(if primary {
            p.accent.mix(p.bg, 0.18)
        } else {
            p.line
        })
        .press_scale(0.97)
}

fn icon_button(glyph: &'static Icon, label: &'static str, p: &Palette) -> El {
    el().size(28.0, 28.0)
        .center()
        .radius(R_MD)
        .hover_fill(p.panel3)
        .press_scale(0.94)
        .label(label)
        .help(label)
        .child(icon(glyph, 16.0).color(p.muted))
}

/// A thin divider that can be dragged to resize a side panel. `invert` is true
/// when the panel is to the right of the handle, so moving right shrinks it.
fn resize_handle(key: &'static str, p: &Palette, invert: bool) -> El {
    el().key(key)
        .w(6.0)
        .h_full()
        .cursor(Cursor::ResizeEw)
        .center()
        .label("Изменить ширину панели")
        .on_drag(move |s: &mut AppState, g: &mut Drag, tx: &mut Tx| {
            tx.instant();
            match g.phase {
                Phase::Down => {
                    g.data = if invert { s.aside_w } else { s.rail_w };
                    tx.live_only();
                }
                Phase::Move => {
                    let next = if invert { g.data - g.dx } else { g.data + g.dx };
                    if invert {
                        s.aside_w = next.clamp(300.0, 560.0).round();
                    } else {
                        s.rail_w = next.clamp(194.0, 320.0).round();
                    }
                }
                Phase::Up if g.cancelled() => {
                    if invert {
                        s.aside_w = g.data;
                    } else {
                        s.rail_w = g.data;
                    }
                }
                Phase::Up => tx.live_only(),
            }
        })
        .child(el().w(1.0).h_full().fill(p.line))
}

fn divider(p: &Palette) -> El {
    el().w_full().h(1.0).fill(p.line)
}

fn empty_card(title: &str, body: &str, p: &Palette) -> El {
    col()
        .w_full()
        .padding(24.0)
        .gap(6.0)
        .center()
        .radius(R_LG)
        .fill(p.panel)
        .border(1.0, p.line)
        .child(text(title).font(H3).color(p.text))
        .child(text(body).font(SMALL).color(p.muted).wrap().max_w(460.0))
}

// ---------------------------------------------------------------------- view

mod attention;
mod calendar;
mod details;
mod pages;
pub(crate) use attention::AttentionState;
pub use calendar::*;
use details::*;
use pages::*;
pub fn view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let p = palette(s);
    let [top, right, bottom, left] = cx.safe_area();
    let body = match s.screen {
        Screen::Day => day_view(s, cx),
        Screen::Attention => attention::attention_view(s, &p),
        Screen::Week => week_view(s, cx),
        Screen::Timeline => timeline_view(s, cx),
        Screen::Focus => focus_view(s, cx),
        Screen::Meetings => meetings_view(s, cx),
        Screen::Settings => settings_view(s, cx),
    };

    let mut main = col().grow(1.0).h_full().min_w(0.0).min_h(0.0);
    if s.screen != Screen::Day {
        main = main.px(32.0).py(28.0).gap(18.0).child(topbar(s, &p));
    }
    if let Some(banner) = banner(s, &p) {
        main = main.child(banner);
    }
    main = main.child(body);

    let mut root = col()
        .w_full()
        .h_full()
        .pt(top)
        .pr(right)
        .pb(bottom)
        .pl(left)
        .fill(p.bg)
        .child(
            row()
                .w_full()
                .h_full()
                .grow(1.0)
                .child(sidebar(s, &p, cx.window_size().1))
                .child(resize_handle("rail-resize", &p, false))
                .child(main),
        );
    if let Some(month) = s.picker_month {
        root = root
            .child(
                el().pin(Some(0.0), Some(28.0), Some(0.0), Some(0.0))
                    .on_press(|s: &mut AppState| s.picker_month = None),
            )
            .child(month_picker(s, month, &p).absolute(s.rail_w + 26.0, top + 58.0));
    }
    root
}

// ------------------------------------------------------------------- sidebar

fn sidebar(s: &AppState, p: &Palette, height: f32) -> El {
    let status = s.snapshot.as_ref().map(|x| &x.status);
    let paused = status.map(|x| x.paused).unwrap_or(false);
    let pending = status.map(|x| x.pending_windows).unwrap_or(0);
    let last = status.and_then(|x| x.last_frame_at.as_deref());
    let perms = status.map(|x| x.permissions.clone()).unwrap_or_default();
    let capture_on = status.map(|x| x.capture_enabled).unwrap_or(false)
        && status.map(|x| x.capture_backend.as_str()) != Some("off");
    let (dot_color, state_text) = if status.is_none() {
        (p.muted, "Нет связи")
    } else if !capture_on {
        (p.faint, "Захват выключен")
    } else if paused {
        (p.amber, "Пауза")
    } else if !perms.screen_recording || !perms.accessibility {
        (p.red, "Нужны разрешения")
    } else {
        (p.green, "Запись идёт")
    };

    let compact = height <= 810.0;
    let brand = row()
        .w_full()
        .h(42.0)
        .pl(if s.rail_w < 200.0 { 58.0 } else { 64.0 })
        .gap(7.0)
        .center_y()
        .child(icon(&BRAND, 20.0).color(p.text))
        .child(
            text("Timetrace")
                .font(TextStyle::new(16.0, 600.0).tracking(-0.4))
                .color(p.text),
        );

    let mut nav = col().w_full().gap(2.0);
    for (screen, title, glyph) in [
        (Screen::Day, "Сегодня", &DAY),
        (Screen::Week, "Неделя", &WEEK),
        (Screen::Attention, "Отвлечения", &BOLT),
        (Screen::Focus, "Фокус", &TARGET),
        (Screen::Timeline, "Кадры", &FILM),
        (Screen::Meetings, "Созвоны", &VIDEO),
        (Screen::Settings, "Настройки", &GEAR),
    ] {
        if screen == Screen::Timeline {
            nav = nav.child(
                col()
                    .w_full()
                    .py(if compact { 7.0 } else { 14.0 })
                    .child(divider(p)),
            );
        }
        let active = s.screen == screen;
        let ink = if active { p.text } else { p.muted };
        nav = nav.child(
            row()
                .key(format!("nav-{screen:?}"))
                .w_full()
                .h(if compact { 32.0 } else { 36.0 })
                .px(10.0)
                .center_y()
                .gap(10.0)
                .radius(R_MD)
                .fill(if active { p.panel3 } else { p.rail })
                .hover_fill(p.panel3)
                .on_press(move |s: &mut AppState| {
                    if screen == Screen::Day {
                        s.screen = Screen::Day;
                        s.today();
                    } else {
                        s.go(screen)
                    }
                })
                .child(icon(glyph, 16.0).color(ink))
                .child(
                    text(title)
                        .font(TextStyle::new(14.0, if active { 550.0 } else { 430.0 }))
                        .color(ink),
                ),
        );
    }
    let local = matches!(s.screen, Screen::Day | Screen::Attention);
    let input = if local { &s.day_search } else { &s.search };
    let mut search = row()
        .center_y()
        .w_full()
        .gap(6.0)
        .px(9.0)
        .h(32.0)
        .fill(p.bg)
        .radius(R_MD)
        .border(1.0, p.line)
        .child(icon(&SEARCH, 16.0).color(p.muted))
        .child(
            text_input(input, BODY)
                .key("rail-search")
                .single_line()
                .min_w(0.0)
                .grow(1.0)
                .h(30.0)
                .align_y(Align::Center)
                .color(p.text)
                .placeholder(
                    if local {
                        "Поиск"
                    } else {
                        "Поиск по кадрам"
                    },
                    p.muted,
                )
                .label("Поиск")
                .on_edit(move |s: &mut AppState| {
                    if local {
                        &mut s.day_search
                    } else {
                        &mut s.search
                    }
                })
                .on_input_change(move |s: &mut AppState, _| {
                    if local {
                        s.day_query = s.day_search.text.trim().to_lowercase();
                    }
                })
                .on_submit(move |s: &mut AppState, _| {
                    if !local {
                        s.query = s.search.text.trim().to_string();
                        s.selected_frame = None;
                        if s.screen == Screen::Timeline {
                            s.begin(Action::Load)
                        } else {
                            s.go(Screen::Timeline)
                        }
                    } else if s.screen == Screen::Day {
                        next_match(s);
                    }
                }),
        );
    if !input.text.is_empty() {
        search = search.child(
            icon_button(&ICON_CLOSE, "Очистить поиск", p)
                .size(20.0, 20.0)
                .on_press(move |s: &mut AppState| {
                    if local {
                        s.day_search = TextEdit::new("");
                        s.day_query.clear();
                    } else {
                        s.search = TextEdit::new("");
                        s.query.clear();
                        if s.screen == Screen::Timeline {
                            s.begin(Action::Load)
                        }
                    }
                }),
        );
    }

    let mut footer = col()
        .w_full()
        .gap(if compact { 7.0 } else { 12.0 })
        .child(divider(p));
    if s.screen != Screen::Focus {
        let active = s
            .snapshot
            .as_ref()
            .and_then(|x| x.focus.as_ref())
            .and_then(|f| f.intention.as_ref());
        footer = footer.child(text("Фокус").font(H3).color(p.text));
        if let Some(goal) = active {
            let elapsed = chrono::DateTime::parse_from_rfc3339(&goal.started_at)
                .map(|t| (chrono::Utc::now() - t.to_utc()).num_seconds().max(0))
                .unwrap_or(0);
            let progress = (elapsed as f32 / (60 * s.focus_minutes) as f32).min(1.0);
            footer = footer
                .child(
                    text(&goal.title)
                        .font(BODY)
                        .color(p.text)
                        .w_full()
                        .truncate()
                        .help(goal.title.clone()),
                )
                .child(
                    text(format!(
                        "{:02}:{:02} из {}:00",
                        elapsed / 60,
                        elapsed % 60,
                        s.focus_minutes
                    ))
                    .font(NUM)
                    .color(p.muted),
                )
                .child(
                    row()
                        .w_full()
                        .h(4.0)
                        .radius(R_SM)
                        .fill(p.line)
                        .child(el().h_full().w((s.rail_w - 34.0) * progress).fill(p.text)),
                )
                .child(
                    button("Завершить фокус", p, false)
                        .on_press(|s: &mut AppState| s.begin(Action::StopFocus)),
                );
        } else {
            let mut duration = row().w_full().gap(4.0);
            for minutes in [25, 50, 90] {
                let on = s.focus_minutes == minutes;
                duration = duration.child(
                    row()
                        .grow(1.0)
                        .h(26.0)
                        .center()
                        .radius(R_SM)
                        .fill(if on { p.accent } else { p.rail })
                        .hover_fill(if on { p.accent } else { p.panel3 })
                        .on_press(move |s: &mut AppState| s.focus_minutes = minutes)
                        .child(text(format!("{minutes} м")).font(SMALL).color(if on {
                            p.bg
                        } else {
                            p.muted
                        })),
                );
            }
            footer = footer
                .child(
                    text_input(&s.intention, BODY)
                        .key("rail-goal")
                        .w_full()
                        .h(if compact { 34.0 } else { 48.0 })
                        .single_line()
                        .align_y(Align::Center)
                        .px(9.0)
                        .radius(R_MD)
                        .fill(p.bg)
                        .border(1.0, p.line)
                        .color(p.text)
                        .label("Цель фокуса")
                        .placeholder("Цель сессии", p.muted)
                        .on_edit(|s: &mut AppState| &mut s.intention)
                        .on_submit(|s: &mut AppState, _| start_focus(s)),
                )
                .child(duration)
                .child(
                    row()
                        .w_full()
                        .h(32.0)
                        .radius(R_MD)
                        .center()
                        .fill(p.accent)
                        .hover_fill(p.accent.mix(p.bg, 0.1))
                        .on_press_tx(|s: &mut AppState, tx| {
                            if s.intention.text.trim().is_empty() {
                                tx.focus("rail-goal", false)
                            } else {
                                start_focus(s)
                            }
                        })
                        .child(text("Начать фокус").font(BODY).color(p.bg)),
                );
        }
    }
    let caption = last
        .map(|at| format!("Последний кадр {}", relative_age(Some(at))))
        .unwrap_or_else(|| "Кадров ещё не было".into());
    let capture = row()
        .w_full()
        .center_y()
        .gap(7.0)
        .child(dot(dot_color, 7.0))
        .child(
            text(state_text)
                .font(SMALL)
                .color(p.text)
                .grow(1.0)
                .min_w(0.0)
                .truncate()
                .help(caption.clone()),
        )
        .child(
            icon_button(
                if paused { &ICON_PLAY } else { &ICON_PAUSE },
                if paused {
                    "Продолжить запись"
                } else {
                    "Пауза записи"
                },
                p,
            )
            .key("rail-pause")
            .on_press(move |s: &mut AppState| {
                s.begin(if paused {
                    Action::Resume
                } else {
                    Action::Pause
                })
            }),
        );
    footer = footer.child(capture);
    if pending > 0 || !compact {
        footer = footer.child(
            text(if pending > 0 {
                format!("В очереди: {pending}")
            } else {
                caption
            })
            .font(SMALL)
            .color(p.muted)
            .truncate(),
        );
    }
    let mut tools = row().w_full().center_y().gap(2.0);
    if s.updates.available().is_some() && s.updates.support.is_supported() {
        tools = tools.child(
            button("Обновить и перезапустить", p, true)
                .key("update-chip")
                .on_press(|s: &mut AppState| s.install_update()),
        );
    } else if let Some(release) = s.updates.available() {
        tools = tools.child(
            text(format!("↑ {}", release.tag_name))
                .font(SMALL)
                .color(p.green)
                .truncate()
                .key("update-chip")
                .help("Доступно обновление")
                .on_press(|s: &mut AppState| s.go(Screen::Settings)),
        );
    }
    if s.screen == Screen::Day {
        tools = tools.child(
            button("Разобрать", p, false)
                .key("top-tick")
                .on_press(|s: &mut AppState| s.begin(Action::Tick)),
        );
    }
    tools = tools
        .child(el().grow(1.0))
        .child(icon_button(&ICON_REFRESH, "Обновить", p).on_press(|s: &mut AppState| s.refresh()))
        .child(
            icon_button(
                if s.prefs.dark { &ICON_SUN } else { &ICON_MOON },
                if s.prefs.dark {
                    "Светлая тема"
                } else {
                    "Тёмная тема"
                },
                p,
            )
            .key("theme")
            .on_press(|s: &mut AppState| s.set_pref(|prefs| prefs.dark = !prefs.dark)),
        );
    col()
        .w(s.rail_w)
        .h_full()
        .px(16.0)
        .pb(12.0)
        .gap(if compact { 10.0 } else { 18.0 })
        .fill(p.rail)
        .child(brand)
        .child(if s.screen == Screen::Timeline {
            el()
        } else {
            search
        })
        .child(nav)
        .child(el().grow(1.0))
        .child(footer)
        .child(tools)
}

fn topbar(s: &AppState, p: &Palette) -> El {
    let title = match s.screen {
        Screen::Week => "Неделя",
        Screen::Timeline => "Кадры",
        Screen::Focus => "Фокус",
        Screen::Meetings => "Созвоны",
        Screen::Settings => "Настройки",
        Screen::Attention => "Отвлечения",
        Screen::Day => unreachable!(),
    };
    let mut bar = row()
        .w_full()
        .center_y()
        .justify_between()
        .child(text(title).font(HERO).color(p.text));
    if matches!(s.screen, Screen::Focus | Screen::Settings) {
        return bar.child(button("Обновить", p, false).on_press(|s: &mut AppState| s.refresh()));
    }
    let date = if s.screen == Screen::Week {
        format!(
            "{} – {}",
            state::day_short(&state::shift_day(&s.day, -6)),
            state::day_short(&s.day)
        )
    } else {
        state::day_title(&s.day)
    };
    bar = bar.child(
        row()
            .gap(8.0)
            .center_y()
            .child(text(date).font(BODY).color(p.muted))
            .child(
                icon_button(&ICON_CHEVRON_LEFT, "Предыдущий день", p)
                    .on_press(|s: &mut AppState| s.shift_day(-1)),
            )
            .child(button("Сегодня", p, false).on_press(|s: &mut AppState| s.today()))
            .child(
                icon_button(&ICON_CHEVRON_RIGHT, "Следующий день", p)
                    .on_press(|s: &mut AppState| s.shift_day(1)),
            ),
    );
    bar
}

fn month_picker(s: &AppState, month: chrono::NaiveDate, p: &Palette) -> El {
    let months = [
        "Январь",
        "Февраль",
        "Март",
        "Апрель",
        "Май",
        "Июнь",
        "Июль",
        "Август",
        "Сентябрь",
        "Октябрь",
        "Ноябрь",
        "Декабрь",
    ];
    let mut picker = col()
        .padding(12.0)
        .gap(4.0)
        .radius(R_LG)
        .fill(p.panel)
        .border(1.0, p.line)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    icon_button(&ICON_CHEVRON_LEFT, "Предыдущий месяц", p).on_press(
                        move |s: &mut AppState| {
                            s.picker_month = month.checked_sub_months(chrono::Months::new(1))
                        },
                    ),
                )
                .child(
                    text(format!(
                        "{} {}",
                        months[month.month0() as usize],
                        month.year()
                    ))
                    .font(H3)
                    .color(p.text),
                )
                .child(
                    icon_button(&ICON_CHEVRON_RIGHT, "Следующий месяц", p).on_press(
                        move |s: &mut AppState| {
                            s.picker_month = month.checked_add_months(chrono::Months::new(1))
                        },
                    ),
                ),
        );
    let mut labels = row();
    for day in ["Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Вс"] {
        labels = labels.child(
            el().size(36.0, 24.0)
                .center()
                .child(text(day).font(SMALL).color(p.muted)),
        );
    }
    picker = picker.child(labels);
    let lead = month.weekday().num_days_from_monday() as i64;
    let today = state::current_day();
    for week in 0..6 {
        let start = month + chrono::Duration::days(week * 7 - lead);
        if start > month && start.month() != month.month() {
            break;
        }
        let mut line = row();
        for index in 0..7 {
            let date = start + chrono::Duration::days(index);
            let mut cell = el().size(36.0, 32.0).center().radius(R_MD);
            if date.month() == month.month() {
                let selected = date.to_string() == s.day;
                cell = cell
                    .fill(if selected { p.accent } else { p.panel })
                    .label(date.to_string())
                    .child(text(date.day().to_string()).font(BODY).color(if selected {
                        p.bg
                    } else if date > today {
                        p.muted.alpha(0.5)
                    } else {
                        p.text
                    }));
                if date <= today {
                    cell = cell
                        .hover_fill(if selected { p.accent } else { p.panel3 })
                        .on_press(move |s: &mut AppState| s.open_day(date.to_string()));
                }
            }
            line = line.child(cell);
        }
        picker = picker.child(line);
    }
    picker.child(
        row()
            .w_full()
            .center()
            .child(button("Сегодня", p, false).on_press(|s: &mut AppState| s.today())),
    )
}

fn next_match(s: &mut AppState) {
    let Some(snap) = s.snapshot.as_ref() else {
        return;
    };
    let mut matches: Vec<_> = snap
        .day
        .cards
        .iter()
        .filter(|c| matches_day(s, &snap.day, c))
        .collect();
    matches.sort_by_key(|c| &c.start);
    if matches.is_empty() {
        return;
    }
    let index = matches
        .iter()
        .position(|c| Some(&c.id) == s.selected_card.as_ref())
        .map_or(0, |i| (i + 1) % matches.len());
    let card = matches[index];
    let minute = minutes_of_day(&card.start);
    let id = card.id.clone();
    s.click_card(&id, false, false);
    s.jump_to_minute(minute);
}

const PANEL: Icon = Icon {
    name: "tt-panel",
    view: 24.0,
    body: r#"<path d="M3 4H21V20H3ZM15 4V20" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round"/>"#,
};

fn day_tools(s: &AppState, p: &Palette, narrow: bool) -> El {
    let group = || {
        row()
            .center_y()
            .gap(1.0)
            .padding(3.0)
            .radius(12.0)
            .border(1.0, p.line)
    };
    let date = group()
        .child(
            icon_button(&ICON_CHEVRON_LEFT, "Предыдущий день", p)
                .on_press(|s: &mut AppState| s.shift_day(-1)),
        )
        .child(
            row()
                .key("pick-date")
                .px(6.0)
                .h(28.0)
                .gap(6.0)
                .center_y()
                .radius(R_MD)
                .hover_fill(p.panel3)
                .on_press(|s: &mut AppState| {
                    s.picker_month = s
                        .day
                        .parse::<chrono::NaiveDate>()
                        .ok()
                        .and_then(|d| d.with_day(1))
                })
                .child(
                    text(if narrow {
                        state::day_short(&s.day)
                    } else {
                        state::day_title(&s.day)
                    })
                    .font(H3)
                    .color(p.text),
                )
                .child(text("⌄").font(BODY).color(p.muted)),
        )
        .child(
            icon_button(&ICON_CHEVRON_RIGHT, "Следующий день", p)
                .on_press(|s: &mut AppState| s.shift_day(1)),
        );
    let (level, next) = if s.zoom < 1.5 {
        ("День", 1.5)
    } else if s.zoom < 3. {
        ("Задачи", 3.)
    } else if s.zoom < 4.5 {
        ("Действия", 4.5)
    } else {
        ("Детали", 1.)
    };
    let zoom = group()
        .child(
            icon_button(&ICON_MINUS, "Уменьшить масштаб", p)
                .on_press(|s: &mut AppState| s.zoom_by(1.0 / 1.3)),
        )
        .child(
            text(level)
                .font(NUM)
                .color(p.muted)
                .px(4.0)
                .py(6.0)
                .radius(R_SM)
                .hover_fill(p.panel3)
                .help(format!(
                    "{:.0}% · День → Задачи → Действия → Детали",
                    s.zoom * 100.
                ))
                .on_press(move |s: &mut AppState| s.zoom_by(next / s.zoom)),
        )
        .child(
            icon_button(&ICON_PLUS, "Увеличить масштаб", p)
                .on_press(|s: &mut AppState| s.zoom_by(1.3)),
        )
        .child(
            icon_button(&TARGET, "К событию", p).on_press(|s: &mut AppState| {
                let minute = s
                    .selected_card()
                    .map(|c| minutes_of_day(&c.start))
                    .or_else(|| {
                        s.selected_span
                            .as_ref()
                            .map(|span| minutes_of_day(&span.start))
                    })
                    .unwrap_or_else(|| minutes_of_day(&chrono::Local::now().to_rfc3339()));
                s.set_zoom(s.zoom.max(1.8));
                s.jump_to_minute(minute);
            }),
        )
        .child(el().w(1.0).h(16.0).fill(p.line))
        .child(
            icon_button(
                &PANEL,
                if s.panel_hidden {
                    "Показать панель"
                } else {
                    "Скрыть панель"
                },
                p,
            )
            .key("toggle-panel")
            .on_press(|s: &mut AppState| s.panel_hidden = !s.panel_hidden),
        );
    let mut controls = col().w_full().gap(6.0).child(
        row()
            .w_full()
            .center_y()
            .justify_between()
            .child(date)
            .child(zoom),
    );
    if !s.multi_selected.is_empty() {
        let batch = {
            let ids: Vec<String> = s.multi_selected.iter().cloned().collect();
            row()
                .gap(6.0)
                .center_y()
                .child(chip(
                    format!("{} выбрано", s.multi_selected.len()),
                    p.text,
                    p,
                ))
                .child(
                    text("Перегенерировать")
                        .font(SMALL)
                        .px(8.0)
                        .py(4.0)
                        .radius(R_SM)
                        .color(p.text)
                        .fill(p.panel2)
                        .hover_fill(p.panel3)
                        .on_press(move |s: &mut AppState| {
                            s.clear_multi();
                            s.begin(Action::RegenerateCards(ids.clone()));
                        }),
                )
                .child(
                    text("Снять")
                        .font(SMALL)
                        .px(8.0)
                        .py(4.0)
                        .radius(R_SM)
                        .color(p.muted)
                        .fill(p.panel2)
                        .hover_fill(p.panel3)
                        .on_press(|s: &mut AppState| s.clear_multi()),
                )
        };
        controls = controls.child(batch);
    }
    if (!s.day_query.is_empty() || s.day_category.is_some())
        && let Some(snap) = &s.snapshot
    {
        let total = snap.day.cards.len();
        let count = snap
            .day
            .cards
            .iter()
            .filter(|c| matches_day(s, &snap.day, c))
            .count();
        let mut results = row().gap(10.0).center_y().child(
            text(format!("{count} из {total}"))
                .font(SMALL)
                .color(p.muted),
        );
        if count > 0 {
            results = results.child(button("К совпадению", p, false).on_press(next_match));
        }
        controls = controls.child(results.child(
            icon_button(&ICON_CLOSE, "Сбросить фильтры", p).on_press(|s: &mut AppState| {
                s.day_query.clear();
                s.day_search = TextEdit::new("");
                s.day_category = None;
            }),
        ));
    }
    controls
}

fn banner(s: &AppState, p: &Palette) -> Option<El> {
    if let Some(err) = &s.error {
        return Some(
            row()
                .w_full()
                .padding(10.0)
                .gap(8.0)
                .center_y()
                .radius(R_MD)
                .fill(p.red.alpha(0.1))
                .border(1.0, p.red.alpha(0.25))
                .child(dot(p.red, 6.0))
                .child(
                    text(err)
                        .font(SMALL)
                        .color(p.red.mix(p.text, 0.35))
                        .grow(1.0),
                )
                .child(
                    icon_button(&ICON_CLOSE, "Закрыть", p)
                        .size(22.0, 22.0)
                        .on_press(|s: &mut AppState| s.error = None),
                ),
        );
    }
    if let Some(note) = &s.notice {
        return Some(
            row()
                .w_full()
                .padding(10.0)
                .gap(8.0)
                .center_y()
                .radius(R_MD)
                .fill(p.green.alpha(0.08))
                .border(1.0, p.green.alpha(0.2))
                .child(dot(p.green, 6.0))
                .child(
                    text(note)
                        .font(SMALL)
                        .color(p.green.mix(p.text, 0.3))
                        .grow(1.0),
                )
                .child(
                    icon_button(&ICON_CLOSE, "Закрыть", p)
                        .size(22.0, 22.0)
                        .on_press(|s: &mut AppState| s.notice = None),
                ),
        );
    }
    None
}

// ----------------------------------------------------------------- day view

fn loading_state(p: &Palette) -> El {
    col()
        .w_full()
        .h_full()
        .center()
        .gap(10.0)
        .child(dot(p.accent, 8.0))
        .child(text("Загружаю день…").font(SMALL).color(p.muted))
}

fn day_view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let p = palette(s);
    let Some(snap) = &s.snapshot else {
        return loading_state(&p);
    };
    let day = &snap.day;

    let width = cx.window_size().0 - s.rail_w - if s.panel_hidden { 0.0 } else { s.aside_w };
    let narrow = width < 600.0;
    let mut main = col()
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .min_h(0.0)
        .gap(10.0)
        .pt(14.0)
        .px(if narrow { 10.0 } else { 18.0 })
        .child(day_tools(s, &p, narrow));
    if let Some(panel) = onboarding_panel(&snap.status, &p) {
        main = main.child(panel);
    }
    main = main.child(activity_feed(s, day, &snap.timeline, &p));

    if s.panel_hidden {
        return main;
    }
    let aside = if let Some(span) = &s.selected_span {
        span_panel(s, span, &p)
    } else if s.selected_card.is_some() {
        inspector(s, &p)
    } else {
        statistics_panel(s, day, &p)
    };

    row()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(main)
        .child(resize_handle("aside-resize", &p, true))
        .child(aside.max_w((cx.window_size().0 - s.rail_w - 405.0).max(300.0)))
}

fn onboarding_panel(status: &api::Status, p: &Palette) -> Option<El> {
    let missing_ax = !status.permissions.accessibility;
    let missing_screen = !status.permissions.screen_recording;
    if status.frames > 0 && !missing_screen {
        if !missing_ax {
            return None;
        }
        return Some(
            row()
                .w_full()
                .px(10.0)
                .py(8.0)
                .gap(8.0)
                .center_y()
                .radius(R_MD)
                .fill(p.amber.alpha(0.08))
                .border(1.0, p.amber.alpha(0.22))
                .child(dot(p.amber, 6.0))
                .child(
                    text("Нет доступа к Accessibility: текст только через OCR")
                        .font(SMALL)
                        .color(p.amber.mix(p.text, 0.3))
                        .grow(1.0),
                )
                .child(
                    text("Выдать")
                        .font(SMALL)
                        .px(8.0)
                        .py(4.0)
                        .radius(R_SM)
                        .color(p.amber)
                        .fill(p.amber.alpha(0.12))
                        .on_press(|_s: &mut AppState| {
                            let _ = std::process::Command::new("open")
                                .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")
                                .spawn();
                        }),
                ),
        );
    }
    if !missing_ax && !missing_screen {
        return None;
    }
    Some(
        col()
            .w_full()
            .padding(14.0)
            .gap(8.0)
            .radius(R_LG)
            .fill(p.amber.alpha(0.08))
            .border(1.0, p.amber.alpha(0.25))
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .center_y()
                    .child(
                        row()
                            .gap(8.0)
                            .center_y()
                            .child(dot(p.amber, 7.0))
                            .child(text("Timetrace пока не видит экран").font(H3).color(p.text)),
                    )
            )
            .child(
                text("Без них кадры не пишутся. Выдайте доступ и перезапустите Timetrace.")
                    .font(SMALL)
                    .color(p.muted)
                    .wrap()
                    .w_full(),
            )
            .child(
                row()
                    .gap(8.0)
                    .flex_wrap()
                    .child(if missing_screen {
                        chip("Screen Recording выключен", p.red, p)
                    } else {
                        chip("Screen Recording ок", p.green, p)
                    })
                    .child(if missing_ax {
                        chip("Accessibility выключен", p.red, p)
                    } else {
                        chip("Accessibility ок", p.green, p)
                    })
                    .child(if missing_screen {
                        button("Открыть Screen Recording", p, true).on_press(|_s: &mut AppState| {
                            let _ = std::process::Command::new("open")
                                .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture")
                                .spawn();
                        })
                    } else {
                        el()
                    })
                    .child(if missing_ax {
                        button("Открыть Accessibility", p, true).on_press(|_s: &mut AppState| {
                            let _ = std::process::Command::new("open")
                                .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")
                                .spawn();
                        })
                    } else {
                        el()
                    }),
            ),
    )
}
