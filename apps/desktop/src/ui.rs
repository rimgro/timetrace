//! The whole Timetrace desktop interface.

use chrono::{Datelike, Timelike};
use rune::color::hex;
use rune::{
    Align, Color, Cursor, Cx, Drag, El, Icon, Phase, ScrollSpec, TextEdit, TextStyle, Tx, col, el, icon,
    row, text, text_input,
};

use crate::api::{self, Action, CaptureEvent, Card, Day, Screen, Span};
use crate::prefs::Prefs;
use crate::state::{self, AppState, human_minutes, minutes_between, minutes_of_day, relative_age};
use crate::update::Phase as UpdatePhase;

pub const RAIL: f32 = 212.0;
pub const ASIDE: f32 = 380.0;

// One radius scale for the whole app: small controls and calendar cards,
// panels, and pills. Nothing in between.
const R_SM: f32 = 6.0;
const R_MD: f32 = 10.0;
const R_LG: f32 = 14.0;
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
    pub white: Color,
}

/// A warm charcoal with muted ink accents, after Kanagawa's sumi and autumn
/// tones. The neutrals stay grey; hue only marks a category or a real state.
pub fn palette() -> Palette {
    let c = |s: &str| hex(s).unwrap_or(Color::WHITE);
    Palette {
        bg: c("#111116"),
        rail: c("#14141A"),
        panel: c("#18181F"),
        panel2: c("#202029"),
        panel3: c("#2A2A34"),
        line: c("#2D2D38"),
        text: c("#E4DFD3"),
        muted: c("#A29D91"),
        faint: c("#857F73"),
        accent: c("#E4DFD3"),
        violet: c("#A88FC7"),
        blue: c("#819DD6"),
        green: c("#9DBE7F"),
        red: c("#D8747F"),
        amber: c("#D8B36A"),
        white: c("#FFFFFF"),
    }
}

const HERO: TextStyle = TextStyle::new(22.0, 600.0).tracking(-0.3);
const H3: TextStyle = TextStyle::new(14.5, 600.0).tracking(-0.1);
const BODY: TextStyle = TextStyle::new(13.0, 430.0).lh(19.0);
const SMALL: TextStyle = TextStyle::new(12.0, 430.0).lh(16.0);
const LABEL: TextStyle = TextStyle::new(11.0, 550.0).tracking(0.1);
const NUM: TextStyle = TextStyle::new(11.0, 500.0).features("'tnum' 1");

pub fn cat_color(id: &str, p: &Palette) -> Color {
    match id {
        "work" => p.green,
        "personal" => p.blue,
        "distraction" => p.red,
        "idle" => p.faint,
        "system" => p.faint.alpha(0.65),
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
            p.accent.mix(p.white, 0.10)
        } else {
            p.panel3
        })
        .press_fill(if primary {
            p.accent.mix(p.white, 0.18)
        } else {
            p.line
        })
        .press_scale(0.97)
}

fn icon_button(glyph: &'static Icon, label: &'static str, p: &Palette) -> El {
    el().size(28.0, 28.0)
        .center()
        .radius(R_MD)
        .fill(p.panel2.alpha(0.7))
        .hover_fill(p.panel3)
        .press_scale(0.94)
        .label(label)
        .help(label)
        .child(icon(glyph, 14.0).color(p.muted))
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
                        s.rail_w = next.clamp(168.0, 320.0).round();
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

pub fn view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let p = palette();
    let [top, right, bottom, left] = cx.safe_area();
    let body = match s.screen {
        Screen::Day => day_view(s, cx),
        Screen::Week => week_view(s, cx),
        Screen::Timeline => timeline_view(s, cx),
        Screen::Focus => focus_view(s, cx),
        Screen::Meetings => meetings_view(s, cx),
        Screen::Settings => settings_view(s, cx),
    };

    let mut main = col()
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .padding(24.0)
        .gap(16.0)
        .child(topbar(s, cx, &p));
    if let Some(banner) = banner(s, &p) {
        main = main.child(banner);
    }
    main = main.child(body);

    col()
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
                .child(sidebar(s, &p))
                .child(resize_handle("rail-resize", &p, false))
                .child(main),
        )
}

// ------------------------------------------------------------------- sidebar

fn sidebar(s: &AppState, p: &Palette) -> El {
    let status = s.snapshot.as_ref().map(|x| &x.status);
    let paused = status.map(|x| x.paused).unwrap_or(false);
    let pending = status.map(|x| x.pending_windows).unwrap_or(0);
    let last = status.and_then(|x| x.last_frame_at.as_deref());
    let perms = status.map(|x| x.permissions.clone()).unwrap_or_default();
    let capture_on = status.map(|x| x.capture_enabled).unwrap_or(false)
        && status.map(|x| x.capture_backend.as_str()) != Some("off");
    let (dot_color, state_text) = if !capture_on {
        (p.faint, "Захват выключен")
    } else if paused {
        (p.amber, "Пауза")
    } else if !perms.screen_recording || !perms.accessibility {
        (p.red, "Нужны разрешения")
    } else {
        (p.green, "Запись идёт")
    };

    // The window has no titlebar, so the wordmark sits beside the traffic
    // lights instead of under them.
    let brand = row().w_full().h(30.0).pl(64.0).center_y().child(
        text("timetrace")
            .font(TextStyle::new(11.5, 600.0).tracking(0.3))
            .color(p.muted),
    );

    let mut nav = col().w_full().gap(2.0);
    for (screen, title) in [
        (Screen::Day, "Дневник"),
        (Screen::Week, "Неделя"),
        (Screen::Timeline, "Таймлайн"),
        (Screen::Focus, "Фокус"),
        (Screen::Meetings, "Встречи"),
        (Screen::Settings, "Настройки"),
    ] {
        let active = s.screen == screen;
        nav = nav.child(
            row()
                .key(format!("nav-{:?}", screen))
                .w_full()
                .h(32.0)
                .px(9.0)
                .center_y()
                .radius(R_MD)
                .fill(if active { p.panel2 } else { p.rail })
                .hover_fill(p.panel2)
                .on_press(move |s: &mut AppState| s.go(screen))
                .child(
                    text(title)
                        .font(TextStyle::new(13.0, if active { 550.0 } else { 430.0 }))
                        .color(if active { p.text } else { p.muted }),
                ),
        );
    }

    let caption = if last.is_some() {
        format!("Последний кадр {}", relative_age(last))
    } else {
        "Кадров ещё не было".to_string()
    };
    let mut status_card = col()
        .w_full()
        .padding(10.0)
        .gap(6.0)
        .radius(R_MD)
        .fill(p.panel)
        .border(1.0, p.line)
        .child(
            row()
                .w_full()
                .gap(7.0)
                .center_y()
                .child(dot(dot_color, 6.0))
                .child(text(state_text).font(SMALL).color(p.text)),
        )
        .child(text(caption).font(NUM).color(p.faint).w_full().truncate());
    if pending > 0 {
        status_card = status_card.child(
            text(format!("В очереди: {pending}"))
                .font(NUM)
                .color(p.faint),
        );
    }
    status_card = status_card.child(
        row()
            .key("rail-pause")
            .w_full()
            .px(8.0)
            .py(6.0)
            .gap(6.0)
            .radius(R_SM)
            .center()
            .fill(if paused {
                p.green.alpha(0.13)
            } else {
                p.panel2
            })
            .hover_fill(if paused { p.green.alpha(0.2) } else { p.panel3 })
            .on_press(move |s: &mut AppState| {
                let paused = s
                    .snapshot
                    .as_ref()
                    .map(|x| x.status.paused)
                    .unwrap_or(false);
                s.begin(if paused {
                    Action::Resume
                } else {
                    Action::Pause
                });
            })
            .child(
                icon(if paused { &ICON_PLAY } else { &ICON_PAUSE }, 11.0).color(if paused {
                    p.green
                } else {
                    p.muted
                }),
            )
            .child(
                text(if paused {
                    "Продолжить"
                } else {
                    "Пауза"
                })
                .font(SMALL)
                .color(if paused { p.green } else { p.text }),
            ),
    );

    col()
        .w(s.rail_w)
        .h_full()
        .padding(12.0)
        .pt(0.0)
        .gap(6.0)
        .fill(p.rail)
        .child(brand)
        .child(nav)
        .child(el().grow(1.0))
        .child(status_card)
}

// -------------------------------------------------------------------- topbar

fn topbar(s: &AppState, _cx: &mut Cx<AppState>, p: &Palette) -> El {
    let day = s.snapshot.as_ref().map(|x| &x.day);
    let title = match s.screen {
        Screen::Day | Screen::Timeline | Screen::Meetings => state::day_title(&s.day),
        Screen::Week => "Неделя".to_string(),
        Screen::Focus => "Фокус".to_string(),
        Screen::Settings => "Настройки".to_string(),
    };
    let subtitle: Option<String> = match s.screen {
        Screen::Day => Some(match day {
            Some(d) => format!("{} активности", human_minutes(d.active_minutes)),
            None => "Загружаю день…".into(),
        }),
        Screen::Week => {
            let start = state::shift_day(&s.day, -6);
            Some(format!(
                "{} – {}",
                state::day_short(&start),
                state::day_short(&s.day)
            ))
        }
        _ => None,
    };

    let mut title_block = col()
        .gap(2.0)
        .min_h(44.0)
        .justify_center()
        .min_w(0.0)
        .child(text(title).font(HERO).color(p.text));
    if let Some(sub) = subtitle {
        title_block = title_block.child(text(sub).font(SMALL).color(p.muted).truncate());
    }

    let date_nav = row()
        .gap(2.0)
        .center_y()
        .child(
            icon_button(&ICON_CHEVRON_LEFT, "Предыдущий день", p)
                .on_press(|s: &mut AppState| s.shift_day(-1)),
        )
        .child(
            text("Сегодня")
                .font(SMALL)
                .px(9.0)
                .py(5.0)
                .radius(R_MD)
                .color(p.muted)
                .hover_fill(p.panel2)
                .on_press(|s: &mut AppState| s.today()),
        )
        .child(
            icon_button(&ICON_CHEVRON_RIGHT, "Следующий день", p)
                .on_press(|s: &mut AppState| s.shift_day(1)),
        )
        .child(icon_button(&ICON_REFRESH, "Обновить", p).on_press(|s: &mut AppState| s.refresh()));

    let day_tools = if s.multi_selected.is_empty() {
        row()
            .gap(2.0)
            .center_y()
            .child(
                icon_button(&ICON_MINUS, "Уменьшить масштаб", p)
                    .size(26.0, 26.0)
                    .on_press(|s: &mut AppState| s.zoom_by(0.9)),
            )
            .child(
                text(format!("{:.0}%", s.zoom * 100.0))
                    .font(NUM)
                    .color(p.faint)
                    .px(7.0)
                    .py(4.0)
                    .radius(R_SM)
                    .hover_fill(p.panel2)
                    .label("Сбросить масштаб")
                    .help("Сбросить масштаб")
                    .on_press(|s: &mut AppState| s.set_zoom(1.0)),
            )
            .child(
                icon_button(&ICON_PLUS, "Увеличить масштаб", p)
                    .size(26.0, 26.0)
                    .on_press(|s: &mut AppState| s.zoom_by(1.1)),
            )
    } else {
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

    let actions = match s.screen {
        Screen::Day => row()
            .gap(8.0)
            .center_y()
            .child(day_tools)
            .child(date_nav)
            .child(
                button("Разобрать", p, true)
                    .key("top-tick")
                    .on_press(|s: &mut AppState| s.begin(Action::Tick)),
            ),
        Screen::Week | Screen::Timeline | Screen::Meetings => {
            row().gap(8.0).center_y().child(date_nav)
        }
        _ => row()
            .gap(8.0)
            .center_y()
            .child(button("Обновить", p, false).on_press(|s: &mut AppState| s.refresh())),
    };

    let actions = match s.updates.available() {
        Some(release) if s.screen != Screen::Settings => row()
            .gap(10.0)
            .center_y()
            .child(
                text(format!("↑ {}", release.tag_name))
                    .key("update-chip")
                    .font(LABEL)
                    .px(9.0)
                    .py(5.0)
                    .radius(R_PILL)
                    .color(p.green.mix(p.bg, 0.45))
                    .fill(p.green.alpha(0.14))
                    .border(1.0, p.green.alpha(0.3))
                    .label("Доступно обновление")
                    .help("Открыть настройки и обновить Timetrace")
                    .on_press(|s: &mut AppState| s.go(Screen::Settings)),
            )
            .child(actions),
        _ => actions,
    };

    row()
        .w_full()
        .justify_between()
        .center_y()
        .gap(16.0)
        .child(title_block)
        .child(actions)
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

fn day_view(s: &AppState, _cx: &mut Cx<AppState>) -> El {
    let p = palette();
    let Some(snap) = &s.snapshot else {
        return loading_state(&p);
    };
    let day = &snap.day;

    let mut main = col().grow(1.0).h_full().min_w(0.0).min_h(0.0).gap(10.0);
    if let Some(panel) = onboarding_panel(&snap.status, &p) {
        main = main.child(panel);
    }
    main = main.child(activity_feed(s, day, &snap.timeline, &p));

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
        .child(aside)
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

pub const HOUR_H: f32 = 110.0;
const EMPTY_HOUR_H: f32 = 22.0;
const DAY_START_MIN: f32 = 4.0 * 60.0;

#[derive(Clone)]
struct EventPeriod {
    start: f32,
    end: Option<f32>,
    kind: String,
}

fn offset_minutes(raw: &str) -> f32 {
    (minutes_of_day(raw) - DAY_START_MIN).rem_euclid(1440.0)
}

fn event_meta(kind: &str, p: &Palette) -> (Color, &'static Icon, &'static str) {
    match kind {
        "recording_started" => (p.text, &ICON_RECORD, "Запись включена"),
        "recording_resumed" => (p.text, &ICON_PLAY, "Запись продолжена"),
        "capture_enabled" => (p.text, &ICON_RECORD, "Захват включён"),
        "recording_stopped" => (p.muted, &ICON_STOP, "Запись выключена"),
        "recording_paused" => (p.muted, &ICON_PAUSE, "Запись на паузе"),
        "capture_disabled" => (p.muted, &ICON_STOP, "Захват выключен"),
        "screen_locked" => (p.muted, &ICON_LOCK, "Экран заблокирован"),
        "screen_unlocked" => (p.muted, &ICON_LOCK, "Экран разблокирован"),
        "sleep" => (p.faint, &ICON_MOON, "Ноутбук ушёл в сон"),
        "wake" => (p.muted, &ICON_SUN, "Ноутбук проснулся"),
        _ => (p.faint, &ICON_RECORD, "Событие"),
    }
}

fn event_periods(events: &[CaptureEvent]) -> Vec<EventPeriod> {
    let mut out: Vec<EventPeriod> = Vec::new();
    let mut open: Option<(f32, String)> = None;
    for event in events {
        let at = offset_minutes(&event.at);
        match event.kind.as_str() {
            "screen_locked" | "sleep" | "recording_paused" | "recording_stopped"
            | "capture_disabled" => open = Some((at, event.kind.clone())),
            "screen_unlocked" | "wake" | "recording_resumed" | "recording_started"
            | "capture_enabled" => {
                if let Some((start, kind)) = open.take() {
                    out.push(EventPeriod {
                        start,
                        end: Some(at.max(start)),
                        kind,
                    });
                }
            }
            _ => {}
        }
    }
    if let Some((start, kind)) = open {
        out.push(EventPeriod {
            start,
            end: Some(1440.0),
            kind,
        });
    }
    out
}

/// Vertical positions for one day's calendar. An hour with nothing in it shrinks
/// to a thin row, so long quiet stretches do not take up the screen.
pub struct DayLayout {
    tops: [f32; 25],
    heights: [f32; 24],
}

impl DayLayout {
    pub fn total(&self) -> f32 {
        self.tops[24]
    }

    pub fn hour_top(&self, index: usize) -> f32 {
        self.tops[index]
    }

    /// `minutes` counted from 04:00, the first row of the day.
    pub fn y_at(&self, minutes: f32) -> f32 {
        let m = minutes.clamp(0.0, 1440.0);
        let i = ((m / 60.0) as usize).min(23);
        self.tops[i] + (m - i as f32 * 60.0) / 60.0 * self.heights[i]
    }
}

/// Spans short enough to be noise, such as a minute of gap, get no block.
fn visible_spans(timeline: &api::Timeline) -> impl Iterator<Item = &Span> {
    timeline
        .spans
        .iter()
        .filter(|span| span.kind != "card" && minutes_between(&span.start, &span.end) >= 5)
}

pub fn day_layout(day: &Day, timeline: &api::Timeline, zoom: f32) -> DayLayout {
    let z = zoom.clamp(0.6, 1.8);
    let mut busy = [false; 24];
    let mut mark = |from: f32, to: f32| {
        for (hour, slot) in busy.iter_mut().enumerate() {
            let lo = hour as f32 * 60.0;
            if from < lo + 60.0 && to > lo {
                *slot = true;
            }
        }
    };
    for period in event_periods(&timeline.events) {
        mark(period.start, period.end.unwrap_or(period.start));
    }
    for span in visible_spans(timeline) {
        let from = offset_minutes(&span.start);
        mark(from, from + minutes_between(&span.start, &span.end) as f32);
    }
    for card in &day.cards {
        let from = offset_minutes(&card.start);
        mark(from, from + minutes_between(&card.start, &card.end) as f32);
    }
    for event in &timeline.events {
        let at = offset_minutes(&event.at);
        mark(at, at + 1.0);
    }

    let mut tops = [0.0f32; 25];
    let mut heights = [0.0f32; 24];
    for (i, height) in heights.iter_mut().enumerate() {
        *height = if busy[i] { HOUR_H * z } else { EMPTY_HOUR_H * z };
        tops[i + 1] = tops[i] + *height;
    }
    DayLayout { tops, heights }
}

fn activity_feed(s: &AppState, day: &Day, timeline: &api::Timeline, p: &Palette) -> El {
    let now = chrono::Local::now();
    let is_today = state::current_day().to_string() == day.day;
    let now_hour = now.hour() % 24;
    let layout = day_layout(day, timeline, s.zoom);
    let total_h = layout.total();
    let gutter = 46.0;
    let lane = 16.0;
    let card_left = gutter + lane + 8.0;
    let now_offset = offset_minutes(&now.to_rfc3339());

    let line = |top: f32, p: &Palette| {
        el().pin(Some(gutter), Some(top), Some(10.0), None)
            .h(1.0)
            .fill(p.line.alpha(0.4))
    };

    let mut cal = el().key("day-calendar").w_full().h(total_h).min_h(total_h);

    for i in 0..24u32 {
        let hour = (i + 4) % 24;
        let top = layout.hour_top(i as usize);
        cal = cal.child(line(top, p));
        let is_now_hour = is_today && hour == now_hour;
        cal = cal.child(
            text(format!("{hour:02}:00"))
                .absolute(0.0, top - 7.0)
                .w(gutter - 8.0)
                .pr(6.0)
                .font(NUM)
                .color(if is_now_hour { p.text } else { p.faint }),
        );
    }
    cal = cal.child(line(total_h - 1.0, p));
    cal = cal.child(
        el().absolute(gutter + lane / 2.0, 0.0)
            .w(1.0)
            .h(total_h)
            .fill(p.line.alpha(0.55)),
    );

    // Recording / lock / sleep stretches sit behind the cards.
    for period in event_periods(&timeline.events) {
        let top = layout.y_at(period.start);
        let height = (layout.y_at(period.end.unwrap_or(period.start)) - top).max(1.0);
        let (color, _, _) = event_meta(&period.kind, p);
        cal = cal.child(
            el().pin(Some(card_left), Some(top), Some(10.0), None)
                .h(height)
                .fill(color.alpha(0.05)),
        );
        cal = cal.child(
            el().absolute(gutter + lane / 2.0 - 1.0, top)
                .w(2.0)
                .h(height)
                .radius(1.0)
                .fill(color.alpha(0.4)),
        );
    }

    for span in visible_spans(timeline) {
        let from = offset_minutes(&span.start);
        let minutes = minutes_between(&span.start, &span.end) as f32;
        let top = layout.y_at(from);
        let height = (layout.y_at(from + minutes) - top).max(4.0);
        let color = if span.kind == "gap" {
            p.faint
        } else if span.idle {
            p.faint
        } else {
            p.muted
        };
        let title = if span.kind == "gap" {
            "Нет наблюдений".to_string()
        } else if span.title.trim().is_empty() {
            "Не разобрано".to_string()
        } else {
            format!("Не разобрано · {}", span.title)
        };
        let span_for_press = span.clone();
        let active_span = s
            .selected_span
            .as_ref()
            .map(|selected| {
                selected.start == span.start
                    && selected.end == span.end
                    && selected.kind == span.kind
            })
            .unwrap_or(false);
        let mut block = el()
            .key(format!("span-{}-{}", span.start, span.kind))
            .pin(Some(card_left), Some(top), Some(10.0), None)
            .h(height)
            .radius(R_SM)
            .clip_rounded(R_SM)
            .fill(if active_span {
                p.panel2
            } else {
                Color::TRANSPARENT
            })
            .border(
                1.0,
                if active_span {
                    p.muted.alpha(0.5)
                } else {
                    p.line.alpha(0.55)
                },
            )
            .border_dash(3.0, 3.0)
            .hover_fill(p.panel)
            .help(format!(
                "{} · {} мин",
                title.clone(),
                state::hhmm(&span.start)
            ))
            .on_press(move |s: &mut AppState| s.select_span(&span_for_press));
        if height >= 20.0 {
            block = block.child(
                row()
                    .w_full()
                    .h_full()
                    .min_h(0.0)
                    .px(6.0)
                    .gap(6.0)
                    .center_y()
                    .child(dot(color, 4.0))
                    .child(text(title).font(NUM).color(p.faint).grow(1.0).truncate()),
            );
        }
        cal = cal.child(block);
    }

    for card in &day.cards {
        let from = offset_minutes(&card.start);
        let top = layout.y_at(from);
        let minutes = minutes_between(&card.start, &card.end) as f32;
        let height = (layout.y_at(from + minutes) - top - 1.0).max(5.0);
        cal = cal.child(calendar_card(
            card,
            day,
            card_left,
            top,
            height,
            s.selected_card.as_deref() == Some(card.id.as_str()),
            s.multi_selected.contains(&card.id),
            p,
        ));
    }

    // Event pins in the narrow rail between the clock and the cards.
    for event in &timeline.events {
        let y = layout.y_at(offset_minutes(&event.at));
        let (color, glyph, label) = event_meta(&event.kind, p);
        cal = cal.child(
            el().key(format!("event-{}", event.at))
                .absolute(gutter + lane / 2.0 - 7.0, y - 7.0)
                .size(14.0, 14.0)
                .radius(7.0)
                .center()
                .fill(p.panel)
                .border(1.0, color.alpha(0.55))
                .child(icon(glyph, 9.0).color(color))
                .help(format!("{} · {}", label, state::hhmm(&event.at))),
        );
        cal = cal.child(
            el().pin(Some(gutter + lane), Some(y), Some(10.0), None)
                .h(1.0)
                .fill(color.alpha(0.22)),
        );
    }

    if is_today && now_offset <= 1440.0 {
        let y = layout.y_at(now_offset);
        cal = cal.child(
            el().pin(Some(gutter), Some(y), Some(10.0), None)
                .h(1.0)
                .fill(p.accent.alpha(0.65)),
        );
        cal = cal.child(
            el().absolute(gutter + 1.0, y - 3.0)
                .size(6.0, 6.0)
                .radius(3.0)
                .fill(p.accent),
        );
    }

    cal.scroll(ScrollSpec {
        stick_bottom: false,
    })
    .key("day-feed")
    .grow(1.0)
    .min_h(0.0)
    .scroll_margin(10.0)
    .on_wheel(|s: &mut AppState, event, _| {
        if event.mods.cmd {
            let factor = 1.0 + (-event.dy * 0.01).clamp(-0.2, 0.2);
            s.zoom_by(factor);
            true
        } else {
            false
        }
    })
    .on_magnify(|s: &mut AppState, event, _| {
        s.zoom_by(1.0 + event.delta);
        true
    })
}

fn calendar_card(
    card: &Card,
    day: &Day,
    left: f32,
    top: f32,
    height: f32,
    active: bool,
    selected: bool,
    p: &Palette,
) -> El {
    let color = category_color(Some(day), card.display_category(), p);
    let id = card.id.clone();
    let title = card.display_title().to_string();
    let summary = if card.summary.trim().is_empty() {
        card.detailed_summary.clone()
    } else {
        card.summary.clone()
    };
    let compact = height < 34.0;
    let pad = if height < 18.0 {
        1.0
    } else if height < 34.0 {
        2.5
    } else {
        7.0
    };
    let mut body = col()
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .padding(pad)
        .gap(2.0);
    if height >= 14.0 {
        let time_font = if height < 20.0 {
            TextStyle::new(9.5, 500.0).features("'tnum' 1")
        } else {
            NUM
        };
        let title_font = if height < 20.0 {
            TextStyle::new(10.5, 600.0)
        } else if compact {
            TextStyle::new(11.5, 600.0)
        } else {
            TextStyle::new(12.5, 600.0)
        };
        body = body.child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(
                    text(format!(
                        "{}–{}",
                        state::hhmm(&card.start),
                        state::hhmm(&card.end)
                    ))
                    .font(time_font)
                    .color(p.muted),
                )
                .child(
                    text(title)
                        .font(title_font)
                        .color(p.text)
                        .grow(1.0)
                        .truncate(),
                ),
        );
    } else if height >= 10.0 {
        body = body.child(
            text(title)
                .font(TextStyle::new(9.5, 600.0))
                .color(p.text)
                .truncate()
                .w_full(),
        );
    }
    if height >= 44.0 {
        body = body.child(text(summary).font(SMALL).color(p.muted).truncate().w_full());
    }
    if height >= 60.0 {
        body = body.child(
            row().gap(5.0).center_y().child(dot(color, 4.0)).child(
                text(category_name(Some(day), card.display_category()))
                    .font(NUM)
                    .color(p.muted),
            ),
        );
    }

    let base = p.panel2;
    let fill = if selected {
        base.mix(color, 0.22)
    } else if active {
        base.mix(color, 0.17)
    } else {
        base.mix(color, 0.09)
    };
    let stroke = if selected {
        p.text.alpha(0.5)
    } else if active {
        color.alpha(0.55)
    } else {
        color.alpha(0.22)
    };
    let hover = base.mix(color, 0.17);

    el().key(format!("card-{}", card.id))
        .help(format!(
            "{} · {}–{} · {} мин",
            card.display_title(),
            state::hhmm(&card.start),
            state::hhmm(&card.end),
            minutes_between(&card.start, &card.end)
        ))
        .pin(Some(left), Some(top), Some(10.0), None)
        .h(height)
        .radius(R_SM)
        .clip_rounded(R_SM)
        .fill(fill)
        .border(1.0, stroke)
        .hover_fill(hover)
        .press_scale(0.997)
        .on_press_tx(move |s: &mut AppState, tx: &mut rune::Tx| {
            let mods = tx.mods();
            s.click_card(&id, mods.shift, mods.cmd);
        })
        .child(
            row()
                .w_full()
                .h_full()
                .min_h(0.0)
                .child(el().w(3.0).h_full().fill(color))
                .child(body),
        )
}
fn statistics_panel(s: &AppState, day: &Day, p: &Palette) -> El {
    let snap = s.snapshot.as_ref();
    let recorded = day.stats.active_minutes + day.distraction_minutes + day.stats.idle_minutes;
    let total_cat: u32 = day
        .stats
        .by_category
        .iter()
        .map(|c| c.minutes)
        .sum::<u32>()
        .max(1);

    let mut categories_bar = row().w_full().h(8.0).radius(4.0).clip_rounded(4.0);
    let mut legend = row().w_full().gap(12.0).flex_wrap();
    for cat in &day.stats.by_category {
        let color = category_color(Some(day), &cat.id, p);
        let name = category_name(Some(day), &cat.id);
        categories_bar = categories_bar.child(
            el().w_frac(cat.minutes as f32 / total_cat as f32)
                .h(8.0)
                .fill(color),
        );
        legend = legend.child(
            row()
                .center_y()
                .gap(5.0)
                .help(format!("{name} · {}", human_minutes(cat.minutes)))
                .child(dot(color, 5.0))
                .child(text(name).font(NUM).color(p.faint)),
        );
    }
    if day.stats.by_category.is_empty() {
        categories_bar = categories_bar.child(el().w_full().h(8.0).fill(p.panel2));
        legend = legend.child(text("Нет данных").font(NUM).color(p.faint));
    }

    let mut recent = row().w_full().gap(6.0);
    let mut has_recent = false;
    if let Some(frames) = snap.and_then(|x| x.frames.as_ref()) {
        for frame in frames.iter().take(4) {
            let Some(path) = frame.snapshot_path.as_deref() else {
                continue;
            };
            let Some(img) = s.images.get(path) else {
                continue;
            };
            has_recent = true;
            let fid = frame.id.clone();
            recent = recent.child(
                el().w(72.0)
                    .h(45.0)
                    .radius(R_SM)
                    .clip_rounded(R_SM)
                    .pixels_fit(img.pixels(), rune::SurfaceFit::Fill)
                    .border(1.0, p.line)
                    .on_press(move |s: &mut AppState| {
                        s.screen = Screen::Timeline;
                        s.selected_frame = Some(fid.clone());
                        s.begin(Action::Load);
                    }),
            );
        }
    }

    let mut body = col()
        .w_full()
        .gap(10.0)
        .child(
            col()
                .w_full()
                .padding(14.0)
                .gap(10.0)
                .radius(R_LG)
                .fill(p.panel)
                .border(1.0, p.line)
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .center_y()
                        .child(text("Статистика").font(H3).color(p.text))
                        .child(text(state::day_short(&day.day)).font(NUM).color(p.faint)),
                )
                .child(
                    row()
                        .gap(8.0)
                        .center_y()
                        .child(
                            text(human_minutes(recorded))
                                .font(TextStyle::new(24.0, 600.0).tracking(-0.4))
                                .color(p.text),
                        )
                        .child(text("на экране").font(NUM).color(p.faint)),
                )
                .child(categories_bar)
                .child(legend)
                .child(
                    row()
                        .w_full()
                        .gap(12.0)
                        .child(stat_block(
                            "Самый долгий фокус",
                            human_minutes(day.stats.longest_focus_minutes),
                            p.violet,
                            p,
                        ))
                        .child(stat_block(
                            "Отвлечения",
                            human_minutes(day.distraction_minutes),
                            if day.distraction_minutes > 0 {
                                p.red
                            } else {
                                p.green
                            },
                            p,
                        )),
                ),
        )
        .child(
            col()
                .w_full()
                .padding(14.0)
                .gap(10.0)
                .radius(R_LG)
                .fill(p.panel)
                .border(1.0, p.line)
                .child(text("По часам").font(LABEL).color(p.muted))
                .child(hour_grid(day, p)),
        );
    if has_recent {
        body = body.child(
            col()
                .w_full()
                .padding(14.0)
                .gap(10.0)
                .radius(R_LG)
                .fill(p.panel)
                .border(1.0, p.line)
                .child(text("Последние экраны").font(LABEL).color(p.muted))
                .child(recent),
        );
    }
    body = body.child(recap_panel(s, day, p));

    body.scroll(ScrollSpec {
        stick_bottom: false,
    })
    .w(s.aside_w)
    .h_full()
    .min_h(0.0)
    .scroll_margin(10.0)
}

fn stat_block(label: &str, value: String, color: Color, p: &Palette) -> El {
    col()
        .grow(1.0)
        .gap(2.0)
        .child(text(label).font(SMALL).color(p.faint))
        .child(text(value).font(TextStyle::new(15.0, 600.0)).color(color))
}

fn hour_grid(day: &Day, p: &Palette) -> El {
    let mut cells = row().w_full().gap(2.0);
    for index in 0..24u32 {
        let hour = (index + 4) % 24;
        let mut minutes = 0u32;
        for card in &day.cards {
            let start = state::minutes_of_day(&card.start);
            let end = state::minutes_of_day(&card.end).max(start + 1.0);
            let h_start = hour as f32 * 60.0;
            let h_end = h_start + 60.0;
            let overlap = end.min(h_end) - start.max(h_start);
            if overlap > 0.0 {
                minutes += overlap as u32;
            }
        }
        let ratio = (minutes as f32 / 60.0).min(1.0);
        cells = cells.child(
            el().grow(1.0)
                .h(20.0)
                .radius(2.5)
                .fill(if minutes == 0 {
                    p.panel2
                } else {
                    p.accent.alpha(0.1 + ratio * 0.72)
                })
                .help(format!("{hour:02}:00 · {minutes} мин")),
        );
    }
    col().w_full().gap(4.0).child(cells).child(
        row()
            .w_full()
            .justify_between()
            .child(text("04").font(NUM).color(p.faint))
            .child(text("10").font(NUM).color(p.faint))
            .child(text("16").font(NUM).color(p.faint))
            .child(text("22").font(NUM).color(p.faint))
            .child(text("03").font(NUM).color(p.faint)),
    )
}

// ---------------------------------------------------------------- overview

fn recap_panel(s: &AppState, day: &Day, p: &Palette) -> El {
    let has_cards = !day.cards.is_empty();
    let generated = day.recap.is_some();
    let mut block = col()
        .w_full()
        .padding(14.0)
        .gap(10.0)
        .radius(R_LG)
        .fill(p.panel)
        .border(1.0, p.line)
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .child(text("Сводка дня").font(H3).color(p.text))
                .child(
                    text(if generated {
                        "Обновить"
                    } else {
                        "Написать"
                    })
                    .font(SMALL)
                    .px(8.0)
                    .py(5.0)
                    .radius(R_SM)
                    .color(if has_cards { p.accent } else { p.faint })
                    .fill(if has_cards {
                        p.accent.alpha(0.1)
                    } else {
                        p.panel2
                    })
                    .hover_fill(if has_cards {
                        p.accent.alpha(0.18)
                    } else {
                        p.panel2
                    })
                    .disabled(!has_cards)
                    .on_press(move |s: &mut AppState| {
                        if has_cards {
                            s.begin(Action::GenerateRecap)
                        }
                    }),
                ),
        );

    if let Some(recap) = &day.recap {
        block = block.child(
            text(if recap.summary.trim().is_empty() {
                "Сводка пустая. Попробуйте обновить.".into()
            } else {
                recap.summary.clone()
            })
            .font(TextStyle::new(13.5, 450.0).lh(20.0))
            .color(p.text)
            .wrap()
            .w_full(),
        );
        if !recap.done.is_empty() {
            block = block.child(overline("Сделано", p));
            for item in recap.done.iter().take(4) {
                block = block.child(
                    row().w_full().gap(8.0).child(dot(p.green, 5.0)).child(
                        text(item.clone())
                            .font(SMALL)
                            .color(p.muted)
                            .wrap()
                            .grow(1.0),
                    ),
                );
            }
        }
        if !recap.next.is_empty() {
            block = block.child(overline("Осталось", p));
            for item in recap.next.iter().take(4) {
                block = block.child(
                    row().w_full().gap(8.0).child(dot(p.amber, 5.0)).child(
                        text(item.clone())
                            .font(SMALL)
                            .color(p.muted)
                            .wrap()
                            .grow(1.0),
                    ),
                );
            }
        }
        if !recap.focus_note.is_empty() {
            block = block.child(
                text(recap.focus_note.clone())
                    .font(SMALL)
                    .color(p.faint)
                    .wrap()
                    .w_full()
                    .padding(8.0)
                    .radius(R_SM)
                    .fill(p.panel2.alpha(0.6)),
            );
        }
        let lines = &recap.card_lines;
        let captions: Vec<&str> = [&lines.day, &lines.focus, &lines.distraction]
            .into_iter()
            .map(String::as_str)
            .filter(|line| !line.trim().is_empty())
            .collect();
        if !captions.is_empty() {
            block = block.child(divider(p));
            let mut list = col().w_full().gap(4.0);
            for line in captions {
                list = list.child(caption_line(line, p));
            }
            block = block.child(list);
        }
    } else {
        block = block.child(
            text(if has_cards {
                "Сводки пока нет. Нажмите «Написать»."
            } else {
                "Сводка появится, когда в дне будут финальные карточки."
            })
            .font(SMALL)
            .color(p.muted)
            .wrap()
            .w_full(),
        );
    }
    let _ = s;
    block
}

fn caption_line(value: &str, p: &Palette) -> El {
    text(value).font(SMALL).color(p.faint).wrap().w_full()
}

fn section(title: &str) -> El {
    let p = palette();
    text(title).font(LABEL).color(p.muted)
}

// ---------------------------------------------------------------- inspector

fn span_panel(s: &AppState, span: &Span, p: &Palette) -> El {
    let frames: Vec<&api::Frame> = s
        .snapshot
        .as_ref()
        .and_then(|x| x.frames.as_deref())
        .unwrap_or(&[])
        .iter()
        .filter(|frame| {
            frame.captured_at.as_str() >= span.start.as_str()
                && frame.captured_at.as_str() <= span.end.as_str()
        })
        .collect();
    let color = if span.kind == "gap" || span.idle {
        p.faint
    } else {
        p.muted
    };
    let title = if span.kind == "gap" {
        "Нет наблюдений".to_string()
    } else if span.title.trim().is_empty() {
        "Не разобрано".to_string()
    } else {
        span.title.clone()
    };

    let header = row()
        .w_full()
        .justify_between()
        .center_y()
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(dot(color, 7.0))
                .child(
                    text(format!(
                        "{} – {}",
                        state::hhmm(&span.start),
                        state::hhmm(&span.end)
                    ))
                    .font(NUM)
                    .color(p.muted),
                )
                .child(ghost_chip(human_minutes(span.minutes), p)),
        )
        .child(
            icon_button(&ICON_CLOSE, "Закрыть", p)
                .size(22.0, 22.0)
                .on_press(|s: &mut AppState| {
                    s.selected_span = None;
                    s.selected_frame = None;
                    s.begin(Action::Load);
                }),
        );

    let mut content = col()
        .w(s.aside_w)
        .h_full()
        .min_h(0.0)
        .gap(10.0)
        .padding(14.0)
        .radius(R_LG)
        .fill(p.panel)
        .border(1.0, p.line)
        .child(header)
        .child(
            text(title)
                .font(TextStyle::new(17.0, 600.0))
                .color(p.text)
                .wrap(),
        )
        .child(
            text(
                span.app
                    .clone()
                    .filter(|app| !app.trim().is_empty())
                    .unwrap_or_else(|| "без активного приложения".into()),
            )
            .font(SMALL)
            .color(p.muted),
        )
        .child(divider(p));

    if frames.is_empty() {
        content = content.child(
            text("За этот отрезок кадров нет.")
                .font(SMALL)
                .color(p.faint)
                .wrap()
                .w_full(),
        );
    } else {
        content = content.child(overline(format!("Кадры · {}", frames.len()), p));
        for frame in frames.iter().take(40) {
            let fid = frame.id.clone();
            let thumb = if let Some(path) = frame.snapshot_path.as_deref() {
                if let Some(image) = s.images.get(path) {
                    el().w(88.0)
                        .h(55.0)
                        .radius(R_SM)
                        .clip_rounded(R_SM)
                        .pixels_fit(image.pixels(), rune::SurfaceFit::Fill)
                } else {
                    el().w(88.0).h(55.0).radius(R_SM).fill(p.panel3)
                }
            } else {
                el().w(88.0).h(55.0).radius(R_SM).fill(p.panel3)
            };
            let label = format!(
                "{} · {}",
                state::hhmm(&frame.captured_at),
                frame
                    .app
                    .clone()
                    .filter(|app| !app.trim().is_empty())
                    .unwrap_or_else(|| "Desktop".into())
            );
            let detail = frame
                .window
                .clone()
                .filter(|w| !w.trim().is_empty())
                .or_else(|| frame.text.as_deref().map(|t| state::clip(t, 120)))
                .unwrap_or_default();
            content = content.child(
                row()
                    .w_full()
                    .padding(6.0)
                    .gap(10.0)
                    .center_y()
                    .radius(R_MD)
                    .fill(if s.selected_frame.as_deref() == Some(frame.id.as_str()) {
                        p.panel2
                    } else {
                        Color::TRANSPARENT
                    })
                    .hover_fill(p.panel2)
                    .on_press(move |s: &mut AppState| s.select_frame(&fid))
                    .child(thumb)
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(2.0)
                            .child(text(label).font(NUM).color(p.muted))
                            .child(text(detail).font(SMALL).color(p.faint).truncate().w_full()),
                    ),
            );
        }
    }

    if let Some(frame) = s
        .selected_frame
        .as_deref()
        .and_then(|id| s.frame(id))
        .filter(|frame| {
            frame.captured_at.as_str() >= span.start.as_str()
                && frame.captured_at.as_str() <= span.end.as_str()
        })
    {
        content = content.child(divider(p));
        content = content.child(
            text(
                frame
                    .window
                    .clone()
                    .unwrap_or_else(|| "Окно не определено".into()),
            )
            .font(SMALL)
            .color(p.muted)
            .wrap()
            .w_full(),
        );
        if let Some(image) = &s.frame_image {
            content = content.child(
                el().w_full()
                    .h(180.0)
                    .radius(R_MD)
                    .clip_rounded(R_MD)
                    .pixels_fit(image.pixels(), rune::SurfaceFit::Fill)
                    .border(1.0, p.line),
            );
        }
        if let Some(text_value) = &frame.text {
            content = content.child(
                text(state::clip(text_value, 900))
                    .font(NUM)
                    .color(p.faint)
                    .wrap()
                    .w_full(),
            );
        }
    }

    content
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .min_h(0.0)
}

fn inspector(s: &AppState, p: &Palette) -> El {
    let Some(card) = s.selected_card() else {
        return col().w(s.aside_w);
    };
    let day = s.snapshot.as_ref().map(|x| &x.day);
    let color = category_color(day, card.display_category(), p);
    let card_id = card.id.clone();
    let title_id = card.id.clone();

    let title_field = text_input(&s.title_edit, TextStyle::new(17.0, 600.0))
        .key("inspector-title")
        .single_line()
        .w_full()
        .label("Название карточки")
        .color(p.text)
        .placeholder("Название занятия", p.faint)
        .on_edit(|s: &mut AppState| &mut s.title_edit)
        .on_submit(move |s: &mut AppState, _| {
            let title = s.title_edit.text.trim().to_string();
            if !title.is_empty() {
                s.begin(Action::SaveCard {
                    id: title_id.clone(),
                    title: Some(title),
                    category: None,
                    locked: None,
                });
            }
        });

    let mut categories = row().w_full().gap(4.0).flex_wrap();
    for cat in day.map(|d| d.categories.as_slice()).unwrap_or(&[]) {
        let selected = cat.id == card.display_category();
        let ccolor = category_color(day, &cat.id, p);
        let cid_for_press = cat.id.clone();
        categories = categories.child(
            text(category_name(day, &cat.id))
                .font(TextStyle::new(11.5, 500.0))
                .px(7.0)
                .py(3.0)
                .radius(R_PILL)
                .fill(if selected {
                    ccolor.alpha(0.2)
                } else {
                    p.panel2
                })
                .border(
                    1.0,
                    if selected {
                        ccolor.alpha(0.5)
                    } else {
                        Color::TRANSPARENT
                    },
                )
                .color(if selected {
                    ccolor.mix(p.text, 0.25)
                } else {
                    p.muted
                })
                .on_press({
                    let id = card_id.clone();
                    move |s: &mut AppState| {
                        s.begin(Action::SaveCard {
                            id: id.clone(),
                            title: None,
                            category: Some(cid_for_press.clone()),
                            locked: None,
                        })
                    }
                }),
        );
    }

    let mut content = col()
        .w(s.aside_w)
        .h_full()
        .min_h(0.0)
        .gap(10.0)
        .padding(14.0)
        .radius(R_LG)
        .fill(p.panel)
        .border(1.0, p.line)
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .child(
                    row()
                        .gap(8.0)
                        .center_y()
                        .child(dot(color, 6.0))
                        .child(
                            text(format!(
                                "{} – {}",
                                state::hhmm(&card.start),
                                state::hhmm(&card.end)
                            ))
                            .font(NUM)
                            .color(p.muted),
                        )
                        .child(ghost_chip(format!("{} мин", card.active_minutes), p)),
                )
                .child(
                    icon_button(&ICON_CLOSE, "Закрыть", p)
                        .size(22.0, 22.0)
                        .on_press(|s: &mut AppState| s.close_inspector()),
                ),
        )
        .child(title_field)
        .child(
            text(
                card.apps
                    .primary
                    .clone()
                    .unwrap_or_else(|| "неизвестное приложение".into()),
            )
            .font(SMALL)
            .color(p.faint)
            .truncate()
            .w_full(),
        )
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .child(button("Сохранить", p, true).on_press({
                    let id = card_id.clone();
                    move |s: &mut AppState| {
                        let title = s.title_edit.text.trim().to_string();
                        if !title.is_empty() {
                            s.begin(Action::SaveCard {
                                id: id.clone(),
                                title: Some(title),
                                category: None,
                                locked: None,
                            });
                        }
                    }
                }))
                .child(
                    text(if card.user_locked {
                        "Закреплено"
                    } else {
                        "Закрепить"
                    })
                    .font(SMALL)
                    .px(8.0)
                    .py(5.0)
                    .radius(R_SM)
                    .color(if card.user_locked { p.green } else { p.muted })
                    .fill(if card.user_locked {
                        p.green.alpha(0.1)
                    } else {
                        p.panel2
                    })
                    .on_press({
                        let id = card.id.clone();
                        let locked = !card.user_locked;
                        move |s: &mut AppState| {
                            s.begin(Action::SaveCard {
                                id: id.clone(),
                                title: None,
                                category: None,
                                locked: Some(locked),
                            })
                        }
                    }),
                ),
        )
        .child(categories)
        .child(divider(p));

    if !card.summary.trim().is_empty() {
        content = content.child(section("Что происходило"));
        content = content.child(
            text(card.summary.clone())
                .font(BODY)
                .color(p.muted)
                .wrap()
                .w_full(),
        );
    }
    if !card.detailed_summary.trim().is_empty() {
        content = content.child(
            text(card.detailed_summary.clone())
                .font(NUM)
                .color(p.faint)
                .wrap()
                .w_full()
                .padding(8.0)
                .radius(R_SM)
                .fill(p.panel2.alpha(0.55)),
        );
    }
    if !card.facts.is_empty() {
        content = content.child(section("Факты"));
        for fact in card.facts.iter().take(6) {
            content = content.child(
                row().w_full().gap(8.0).child(dot(p.accent, 4.0)).child(
                    text(fact.clone())
                        .font(SMALL)
                        .color(p.muted)
                        .wrap()
                        .grow(1.0),
                ),
            );
        }
    }
    if !card.distractions.is_empty() {
        content = content.child(section("Отвлечения"));
        for d in card.distractions.iter().take(4) {
            content = content.child(
                row().w_full().gap(8.0).child(dot(p.red, 5.0)).child(
                    text(format!(
                        "{} – {} · {}",
                        state::hhmm(&d.start),
                        state::hhmm(&d.end),
                        if d.title.is_empty() {
                            "отвлечение".into()
                        } else {
                            d.title.clone()
                        }
                    ))
                    .font(SMALL)
                    .color(p.muted)
                    .grow(1.0)
                    .truncate(),
                ),
            );
        }
    }

    let regen = text("Перегенерировать")
        .font(SMALL)
        .px(8.0)
        .py(5.0)
        .radius(R_SM)
        .color(if card.user_locked { p.faint } else { p.accent })
        .fill(p.panel2)
        .disabled(card.user_locked)
        .on_press({
            let id = card.id.clone();
            let locked = card.user_locked;
            move |s: &mut AppState| {
                if !locked {
                    s.begin(Action::RegenerateCard(id.clone()))
                }
            }
        });

    if let Some(frames) = s
        .snapshot
        .as_ref()
        .and_then(|x| x.evidence.as_ref())
        .filter(|frames| !frames.is_empty())
    {
        content = content.child(section("Скриншоты"));
        let mut thumbs = row().w_full().gap(8.0);
        for frame in frames.iter().take(5) {
            let path = frame.snapshot_path.clone();
            let fid = frame.id.clone();
            let thumb = if let Some(path) = path.as_deref() {
                if let Some(img) = s.images.get(path) {
                    el().w(60.0)
                        .h(40.0)
                        .radius(R_SM)
                        .pixels_fit(img.pixels(), rune::SurfaceFit::Fill)
                } else {
                    el().w(60.0).h(40.0).radius(R_SM).fill(p.panel3)
                }
            } else {
                el().w(60.0).h(40.0).radius(R_SM).fill(p.panel3)
            };
            thumbs = thumbs.child(
                thumb
                    .border(
                        1.0,
                        if s.selected_frame.as_deref() == Some(frame.id.as_str()) {
                            p.accent
                        } else {
                            p.line
                        },
                    )
                    .on_press(move |s: &mut AppState| s.select_frame(&fid)),
            );
        }
        content = content.child(thumbs);
    }

    if let Some(frame) = s.selected_frame.as_deref().and_then(|id| s.frame(id)) {
        content = content.child(
            text(format!(
                "{} · {} · {}",
                state::hhmm(&frame.captured_at),
                frame.app.clone().unwrap_or_else(|| "Desktop".into()),
                frame.window.clone().unwrap_or_default()
            ))
            .font(SMALL)
            .color(p.muted)
            .truncate()
            .w_full(),
        );
        if let Some(img) = &s.frame_image {
            content = content.child(
                el().w_full()
                    .h(160.0)
                    .radius(R_MD)
                    .clip_rounded(R_MD)
                    .pixels_fit(img.pixels(), rune::SurfaceFit::Fill)
                    .border(1.0, p.line),
            );
        }
        if let Some(text_value) = &frame.text {
            content = content.child(
                text(crate::state::clip(text_value, 700))
                    .font(NUM)
                    .color(p.faint)
                    .wrap()
                    .w_full()
                    .max_h(110.0),
            );
        }
    }

    content = content.child(row().w_full().justify_end().center_y().child(regen));

    content
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .min_h(0.0)
}

// ----------------------------------------------------------------- week view

fn week_view(s: &AppState, _cx: &mut Cx<AppState>) -> El {
    let p = palette();
    let Some(snap) = &s.snapshot else {
        return loading_state(&p);
    };
    let Some(dash) = &snap.dashboard else {
        return loading_state(&p);
    };
    let max = dash
        .days
        .iter()
        .map(|d| d.active_minutes)
        .max()
        .unwrap_or(1)
        .max(1);
    let total: u32 = dash.days.iter().map(|d| d.active_minutes).sum();

    let mut bars = row().w_full().gap(10.0).items_end();
    for day in &dash.days {
        let is_today = day.day == snap.day.day;
        let ratio = day.active_minutes as f32 / max as f32;
        let h = (ratio * 112.0).max(if day.active_minutes > 0 { 5.0 } else { 2.0 });
        let d = day.day.clone();
        bars = bars.child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(8.0)
                .center()
                .on_press(move |s: &mut AppState| {
                    s.day = d.clone();
                    s.go(Screen::Day);
                })
                .child(
                    col()
                        .w(24.0)
                        .h(112.0)
                        .justify_end()
                        .radius(R_SM)
                        .fill(p.panel2.alpha(0.55))
                        .child(el().w_full().h(h).radius(R_SM).fill(if is_today {
                            p.accent
                        } else {
                            p.muted.alpha(0.55)
                        })),
                )
                .child(
                    text(state::weekday_short(
                        chrono::NaiveDate::parse_from_str(&day.day, "%Y-%m-%d")
                            .map(|d| d.weekday())
                            .unwrap_or(chrono::Weekday::Mon),
                    ))
                    .font(SMALL)
                    .color(if is_today { p.text } else { p.muted }),
                )
                .child(
                    text(format!("{:.1} ч", day.active_minutes as f32 / 60.0))
                        .font(NUM)
                        .color(if is_today { p.accent } else { p.faint })
                        .help(human_minutes(day.active_minutes)),
                ),
        );
    }

    let top = col()
        .w_full()
        .padding(16.0)
        .gap(14.0)
        .radius(R_LG)
        .fill(p.panel)
        .border(1.0, p.line)
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .child(
                    col()
                        .gap(2.0)
                        .child(text("За 7 дней").font(SMALL).color(p.faint))
                        .child(text(human_minutes(total)).font(HERO).color(p.text)),
                )
                .child(
                    row()
                        .gap(8.0)
                        .child(week_stat(
                            "Фокус",
                            human_minutes(dash.longest_focus_minutes),
                            p.violet,
                            &p,
                        ))
                        .child(week_stat(
                            "Переключения",
                            format!("{}", dash.switches),
                            p.amber,
                            &p,
                        ))
                        .child(week_stat(
                            "Карточки",
                            format!("{}", dash.days.iter().map(|d| d.cards).sum::<u32>()),
                            p.blue,
                            &p,
                        )),
                ),
        )
        .child(bars);

    let categories = category_totals(&dash.by_category, &p);
    let apps = app_totals(&dash.by_app, &p);
    let heat = heatmap(dash, &p);
    let days = days_list(dash, &snap.day.day, &p);

    col().w_full().grow(1.0).min_h(0.0).gap(10.0).child(
        col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(10.0)
            .child(top)
            .child(row().w_full().gap(10.0).child(categories).child(apps))
            .child(
                row()
                    .w_full()
                    .items_stretch()
                    .gap(10.0)
                    .child(heat)
                    .child(days),
            )
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .min_h(0.0)
            .scroll_margin(12.0),
    )
}

fn week_stat(label: &str, value: String, color: Color, p: &Palette) -> El {
    col()
        .padding(10.0)
        .gap(3.0)
        .radius(R_MD)
        .fill(p.panel2)
        .child(text(label).font(LABEL).color(p.muted))
        .child(text(value).font(TextStyle::new(14.0, 600.0)).color(color))
}

fn category_totals(cats: &[api::CategoryTotal], p: &Palette) -> El {
    let max = cats.iter().map(|c| c.minutes).max().unwrap_or(1).max(1);
    let mut block = col()
        .grow(1.0)
        .min_w(0.0)
        .padding(14.0)
        .gap(9.0)
        .radius(R_LG)
        .fill(p.panel)
        .border(1.0, p.line)
        .child(text("Категории").font(LABEL).color(p.muted));
    if cats.is_empty() {
        block = block.child(text("Нет данных").font(SMALL).color(p.faint));
    }
    for cat in cats.iter().take(6) {
        let color = category_total_color(cat, p);
        block = block.child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(dot(color, 6.0))
                .child(
                    text(category_total_name(cat))
                        .font(SMALL)
                        .color(p.muted)
                        .w(78.0),
                )
                .child(
                    el().grow(1.0).h(4.0).radius(2.0).fill(p.panel2).child(
                        el().w_frac(cat.minutes as f32 / max as f32)
                            .h(4.0)
                            .radius(2.0)
                            .fill(color),
                    ),
                )
                .child(text(human_minutes(cat.minutes)).font(NUM).color(p.faint)),
        );
    }
    block
}

fn app_totals(apps: &[api::AppTotal], p: &Palette) -> El {
    let mut block = col()
        .grow(1.0)
        .min_w(0.0)
        .padding(14.0)
        .gap(8.0)
        .radius(R_LG)
        .fill(p.panel)
        .border(1.0, p.line)
        .child(text("Приложения").font(LABEL).color(p.muted));
    if apps.is_empty() {
        block = block.child(text("Нет данных").font(SMALL).color(p.faint));
    }
    for app in apps.iter().take(7) {
        block = block.child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    text(app.app.clone())
                        .font(SMALL)
                        .color(p.text)
                        .grow(1.0)
                        .truncate(),
                )
                .child(text(human_minutes(app.minutes)).font(NUM).color(p.faint)),
        );
    }
    block
}

fn heatmap(dash: &api::Dashboard, p: &Palette) -> El {
    let max = dash
        .heatmap
        .iter()
        .flat_map(|r| r.iter())
        .copied()
        .max()
        .unwrap_or(1)
        .max(1);
    let mut grid = col().w_full().gap(6.0);
    grid = grid.child(
        row()
            .w_full()
            .gap(3.0)
            .child(el().w(62.0))
            .children((0..24).map(|h| {
                text(if h % 3 == 0 {
                    format!("{h:02}")
                } else {
                    String::new()
                })
                .font(NUM)
                .color(p.faint)
                .center()
                .grow(1.0)
            })),
    );
    for (i, row_data) in dash.heatmap.iter().enumerate() {
        let day = dash.days.get(i).map(|d| d.day.clone()).unwrap_or_default();
        let mut r = row().w_full().gap(3.0).center_y();
        r = r.child(
            text(state::day_short(&day))
                .font(NUM)
                .color(p.faint)
                .w(62.0),
        );
        for value in row_data.iter() {
            let ratio = *value as f32 / max as f32;
            r = r.child(
                el().grow(1.0)
                    .h(24.0)
                    .radius(2.5)
                    .fill(if *value == 0 {
                        p.panel2
                    } else {
                        p.accent.alpha(0.12 + ratio * 0.78)
                    })
                    .help(format!("{} · {value} мин", state::day_short(&day))),
            );
        }
        grid = grid.child(r);
    }
    col()
        .grow(1.0)
        .min_w(0.0)
        .padding(14.0)
        .gap(10.0)
        .radius(R_LG)
        .fill(p.panel)
        .border(1.0, p.line)
        .child(text("Часы недели").font(LABEL).color(p.muted))
        .child(grid)
}

fn days_list(dash: &api::Dashboard, selected: &str, p: &Palette) -> El {
    let mut block = col()
        .grow(1.0)
        .min_w(0.0)
        .padding(14.0)
        .gap(4.0)
        .radius(R_LG)
        .fill(p.panel)
        .border(1.0, p.line)
        .child(text("По дням").font(LABEL).color(p.muted));
    for day in dash.days.iter().rev() {
        let is_sel = day.day == selected;
        let d = day.day.clone();
        block = block.child(
            row()
                .w_full()
                .px(7.0)
                .py(6.0)
                .gap(8.0)
                .center_y()
                .radius(R_SM)
                .fill(if is_sel { p.panel2 } else { Color::TRANSPARENT })
                .hover_fill(p.panel2)
                .on_press(move |s: &mut AppState| {
                    s.day = d.clone();
                    s.go(Screen::Day);
                })
                .child(
                    text(state::day_short(&day.day))
                        .font(SMALL)
                        .color(if is_sel { p.text } else { p.muted })
                        .grow(1.0),
                )
                .child(
                    text(format!("{} карт.", day.cards))
                        .font(NUM)
                        .color(p.faint),
                )
                .help(format!(
                    "{} · {}",
                    human_minutes(day.active_minutes),
                    state::day_short(&day.day)
                )),
        );
    }
    block
}
// ------------------------------------------------------------- timeline view

fn timeline_view(s: &AppState, _cx: &mut Cx<AppState>) -> El {
    let p = palette();
    let Some(snap) = &s.snapshot else {
        return loading_state(&p);
    };
    let frames = snap.frames.as_deref().unwrap_or(&[]);
    let query = s.query.clone();
    let field = text_input(&s.search, TextStyle::new(13.5, 430.0))
        .key("timeline-search")
        .single_line()
        .label("Поиск по тексту экрана")
        .grow(1.0)
        .h(36.0)
        .align_y(Align::Center)
        .px(10.0)
        .radius(R_MD)
        .fill(p.panel)
        .border(1.0, p.line)
        .color(p.text)
        .placeholder("Поиск по тексту экрана", p.faint)
        .on_edit(|s: &mut AppState| &mut s.search)
        .on_submit(|s: &mut AppState, _| {
            s.query = s.search.text.trim().to_string();
            s.selected_frame = None;
            s.begin(Action::Load);
        });

    let mut list = col().w_full().gap(6.0);
    let mut last_hour = String::new();
    for frame in frames {
        let hour = state::hhmm(&frame.captured_at)
            .chars()
            .take(2)
            .collect::<String>();
        if hour != last_hour {
            last_hour = hour.clone();
            list = list.child(
                row()
                    .w_full()
                    .gap(8.0)
                    .center_y()
                    .child(text(format!("{hour}:00")).font(NUM).color(p.faint))
                    .child(el().grow(1.0).h(1.0).fill(p.line)),
            );
        }
        list = list.child(frame_row(s, frame, &p));
    }
    if frames.is_empty() {
        list = list.child(empty_card(
            if query.is_empty() {
                "Кадров нет"
            } else {
                "Ничего не найдено"
            },
            if query.is_empty() {
                "В этот день ещё не было кадров. Проверьте разрешения в настройках."
            } else {
                "Попробуйте другой запрос или снимите фильтр по дню."
            },
            &p,
        ));
    }

    let left = col()
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .min_h(0.0)
        .gap(10.0)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(field)
                .child(button("Найти", &p, true).on_press(|s: &mut AppState| {
                    s.query = s.search.text.trim().to_string();
                    s.selected_frame = None;
                    s.begin(Action::Load);
                }))
                .child(if query.is_empty() {
                    el().w(0.0)
                } else {
                    text("Сбросить")
                        .font(SMALL)
                        .px(8.0)
                        .py(5.0)
                        .radius(R_SM)
                        .color(p.muted)
                        .fill(p.panel2)
                        .on_press(|s: &mut AppState| {
                            s.query.clear();
                            s.search = TextEdit::new("");
                            s.begin(Action::Load);
                        })
                }),
        )
        .child(
            row()
                .w_full()
                .justify_between()
                .child(overline(
                    if query.is_empty() {
                        "Кадры"
                    } else {
                        "Найдено"
                    },
                    &p,
                ))
                .child(
                    text(format!("{} · {}", frames.len(), state::day_short(&s.day)))
                        .font(NUM)
                        .color(p.faint),
                ),
        )
        .child(
            list.scroll(ScrollSpec {
                stick_bottom: false,
            })
            .grow(1.0)
            .min_h(0.0)
            .scroll_margin(10.0),
        );

    row()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(12.0)
        .items_start()
        .child(left)
        .child(frame_detail(s, &p))
}

fn frame_row(s: &AppState, frame: &api::Frame, p: &Palette) -> El {
    let id = frame.id.clone();
    let active = s.selected_frame.as_deref() == Some(frame.id.as_str());
    let text_value = frame
        .text
        .as_deref()
        .map(|t| t.split_whitespace().collect::<Vec<_>>().join(" "))
        .unwrap_or_default();
    let source = match frame.text_source.as_str() {
        "accessibility" => "AX",
        "ocr" => "OCR",
        "mixed" => "AX+OCR",
        _ => "—",
    };
    row()
        .key(format!("frame-{}", frame.id))
        .w_full()
        .px(10.0)
        .py(9.0)
        .gap(10.0)
        .radius(R_MD)
        .fill(if active { p.panel2 } else { p.panel })
        .border(1.0, if active { p.text.alpha(0.28) } else { p.line })
        .hover_fill(p.panel2)
        .on_press(move |s: &mut AppState| s.select_frame(&id))
        .child(
            col()
                .w(42.0)
                .gap(2.0)
                .child(
                    text(state::hhmm(&frame.captured_at))
                        .font(NUM)
                        .color(p.text),
                )
                .child(text(source).font(NUM).color(p.faint)),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(4.0)
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(dot(if frame.idle { p.faint } else { p.green }, 5.0))
                        .child(
                            text(frame.app.clone().unwrap_or_else(|| "Desktop".into()))
                                .font(SMALL)
                                .color(p.text),
                        )
                        .child(
                            text(frame.window.clone().unwrap_or_default())
                                .font(SMALL)
                                .color(p.faint)
                                .truncate()
                                .grow(1.0),
                        ),
                )
                .child(
                    text(if text_value.is_empty() {
                        "без текста".into()
                    } else {
                        state::clip(&text_value, 190)
                    })
                    .font(SMALL)
                    .color(if text_value.is_empty() {
                        p.faint
                    } else {
                        p.muted
                    })
                    .truncate()
                    .w_full(),
                ),
        )
}

fn frame_detail(s: &AppState, p: &Palette) -> El {
    let Some(frame) = s.selected_frame.as_deref().and_then(|id| s.frame(id)) else {
        return col()
            .w(396.0)
            .padding(18.0)
            .gap(6.0)
            .radius(R_LG)
            .fill(p.panel)
            .border(1.0, p.line)
            .child(text("Выберите кадр").font(H3).color(p.text))
            .child(
                text("Скриншот и текст выбранного кадра появятся здесь.")
                    .font(SMALL)
                    .color(p.faint)
                    .wrap()
                    .w_full(),
            );
    };
    let mut info = col()
        .w(396.0)
        .h_full()
        .min_h(0.0)
        .padding(14.0)
        .gap(10.0)
        .radius(R_LG)
        .fill(p.panel)
        .border(1.0, p.line)
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .child(
                    text(state::hhmm(&frame.captured_at))
                        .font(NUM)
                        .color(p.accent),
                )
                .child(
                    text(format!(
                        "{} · {}",
                        frame.text_source,
                        frame.device.clone().unwrap_or_default()
                    ))
                    .font(NUM)
                    .color(p.faint),
                ),
        )
        .child(
            text(frame.app.clone().unwrap_or_else(|| "Desktop".into()))
                .font(H3)
                .color(p.text),
        )
        .child(
            text(frame.window.clone().unwrap_or_default())
                .font(SMALL)
                .color(p.muted)
                .wrap()
                .w_full(),
        );

    if let Some(img) = &s.frame_image {
        info = info.child(
            el().w_full()
                .h(210.0)
                .radius(R_MD)
                .clip_rounded(R_MD)
                .pixels_fit(img.pixels(), rune::SurfaceFit::Fill)
                .border(1.0, p.line),
        );
    } else {
        info = info.child(
            el().w_full()
                .h(150.0)
                .radius(R_MD)
                .fill(p.panel2)
                .center()
                .child(text("Загружаю скриншот…").font(SMALL).color(p.faint)),
        );
    }

    if let Some(url) = &frame.url {
        info = info.child(
            text(state::clip(url, 90))
                .font(NUM)
                .color(p.blue)
                .truncate()
                .w_full(),
        );
    }

    info = info.child(divider(p));
    info = info.child(
        text(
            frame
                .text
                .clone()
                .unwrap_or_else(|| "Кадр без текста".into()),
        )
        .font(NUM)
        .color(p.muted)
        .wrap()
        .w_full(),
    );

    info.scroll(ScrollSpec {
        stick_bottom: false,
    })
    .min_h(0.0)
}

// ---------------------------------------------------------------- focus view

fn relation_style(relation: &str, p: &Palette) -> (Color, &'static str) {
    match relation {
        "supports_intention" => (p.green, "В русле цели"),
        "other_work" => (p.blue, "Другая работа"),
        "break" => (p.amber, "Перерыв"),
        "possible_distraction" => (p.red, "Похоже на отвлечение"),
        _ => (p.faint, "Пока непонятно"),
    }
}

fn focus_view(s: &AppState, _cx: &mut Cx<AppState>) -> El {
    let p = palette();
    let Some(snap) = &s.snapshot else {
        return loading_state(&p);
    };
    let focus = snap.focus.as_ref();
    let active = focus.and_then(|f| f.intention.clone());
    let relation = focus.map(|f| f.relation.as_str()).unwrap_or("unknown");
    let (rcolor, rlabel) = relation_style(relation, &p);
    let confidence = focus.map(|f| f.confidence).unwrap_or(0.0);

    let goal = if let Some(intent) = &active {
        let mut card = col()
            .w(360.0)
            .padding(18.0)
            .gap(10.0)
            .radius(R_LG)
            .fill(p.panel)
            .border(1.0, p.line)
            .child(
                text(intent.title.clone())
                    .font(TextStyle::new(20.0, 600.0).tracking(-0.2))
                    .color(p.text)
                    .wrap()
                    .w_full(),
            );
        if let Some(project) = &intent.project {
            card = card.child(row().child(chip(project.clone(), p.violet, &p)));
        }
        card.child(
            text(format!("Начато в {}", state::hhmm(&intent.started_at)))
                .font(NUM)
                .color(p.faint),
        )
        .child(divider(&p))
        .child(
            row().child(
                button("Завершить фокус", &p, false)
                    .on_press(move |s: &mut AppState| s.begin(Action::StopFocus)),
            ),
        )
    } else {
        let field = text_input(&s.intention, TextStyle::new(15.0, 500.0))
            .key("intention-title")
            .single_line()
            .label("Цель фокуса")
            .w_full()
            .h(46.0)
            .align_y(Align::Center)
            .px(11.0)
            .radius(R_MD)
            .fill(p.panel2)
            .border(1.0, p.line)
            .color(p.text)
            .placeholder("Например: собрать главный экран", p.faint)
            .on_edit(|s: &mut AppState| &mut s.intention);
        let project = text_input(&s.project, TextStyle::new(13.0, 430.0))
            .key("intention-project")
            .single_line()
            .label("Проект")
            .w_full()
            .h(36.0)
            .align_y(Align::Center)
            .px(11.0)
            .radius(R_MD)
            .fill(p.panel)
            .border(1.0, p.line)
            .color(p.text)
            .placeholder("Проект (необязательно)", p.faint)
            .on_edit(|s: &mut AppState| &mut s.project)
            .on_submit(|s: &mut AppState, _| start_focus(s));
        col()
            .w(360.0)
            .padding(18.0)
            .gap(10.0)
            .radius(R_LG)
            .fill(p.panel)
            .border(1.0, p.line)
            .child(
                text("Новая цель")
                    .font(TextStyle::new(18.0, 600.0))
                    .color(p.text),
            )
            .child(field)
            .child(project)
            .child(
                row()
                    .gap(10.0)
                    .center_y()
                    .child(
                        button("Начать фокус", &p, true)
                            .on_press(|s: &mut AppState| start_focus(s)),
                    )
                    .child(text("Enter").font(NUM).color(p.faint)),
            )
    };

    let mut status = col()
        .grow(1.0)
        .min_w(0.0)
        .padding(16.0)
        .gap(12.0)
        .radius(R_LG)
        .fill(p.panel)
        .border(1.0, p.line);

    if active.is_some() {
        status = status
            .child(row().child(chip(rlabel, rcolor, &p)))
            .child(
                text(
                    focus
                        .map(|f| f.reason.clone())
                        .unwrap_or_else(|| "Наблюдаю…".into()),
                )
                .font(TextStyle::new(15.0, 500.0).lh(21.0))
                .color(p.text)
                .wrap()
                .w_full(),
            )
            .child(
                row()
                    .w_full()
                    .gap(10.0)
                    .center_y()
                    .child(text("Уверенность").font(NUM).color(p.faint))
                    .child(
                        el().grow(1.0).h(4.0).radius(2.0).fill(p.panel2).child(
                            el().w_frac(confidence.clamp(0.0, 1.0))
                                .h(4.0)
                                .radius(2.0)
                                .fill(rcolor),
                        ),
                    )
                    .child(
                        text(format!("{:.0}%", confidence * 100.0))
                            .font(NUM)
                            .color(rcolor),
                    ),
            )
            .child(divider(&p));
    } else {
        status = status
            .child(text("Нет активной цели").font(H3).color(p.text))
            .child(
                text("Начните фокус, чтобы видеть, совпадает ли экран с целью.")
                    .font(SMALL)
                    .color(p.muted)
                    .wrap()
                    .w_full(),
            )
            .child(divider(&p));
    }

    let mut left = col().w(360.0).gap(12.0).child(goal);
    if let Some(current) = focus.and_then(|f| f.current.as_ref()) {
        let color = category_color(Some(&snap.day), current.display_category(), &p);
        left = left.child(
            col()
                .w_full()
                .padding(16.0)
                .gap(10.0)
                .radius(R_LG)
                .fill(p.panel)
                .border(1.0, p.line)
                .child(overline("Сейчас на экране", &p))
                .child(
                    row()
                        .w_full()
                        .px(12.0)
                        .py(10.0)
                        .gap(10.0)
                        .radius(R_MD)
                        .fill(p.panel2)
                        .child(el().w(3.0).h_full().min_h(34.0).radius(2.0).fill(color))
                        .child(
                            col()
                                .grow(1.0)
                                .gap(4.0)
                                .child(
                                    text(current.display_title())
                                        .font(TextStyle::new(14.0, 600.0))
                                        .color(p.text)
                                        .truncate(),
                                )
                                .child(
                                    text(current.summary.clone())
                                        .font(SMALL)
                                        .color(p.muted)
                                        .truncate(),
                                )
                                .child(
                                    row()
                                        .gap(8.0)
                                        .child(chip(
                                            category_name(Some(&snap.day), current.display_category()),
                                            color,
                                            &p,
                                        ))
                                        .child(
                                            text(format!("{} мин", current.active_minutes))
                                                .font(NUM)
                                                .color(p.faint),
                                        ),
                                ),
                        ),
                ),
        );
    }

    let recent_spans = focus.map(|f| f.recent.as_slice()).unwrap_or(&[]);
    let has_recent = !recent_spans.is_empty();
    let mut recent = col().w_full().gap(4.0);
    for span in recent_spans {
        let color = category_color(Some(&snap.day), span.category.as_deref().unwrap_or(""), &p);
        recent = recent.child(
            row()
                .w_full()
                .px(8.0)
                .py(7.0)
                .gap(8.0)
                .center_y()
                .radius(R_SM)
                .fill(p.panel2.alpha(0.5))
                .child(dot(color, 5.0))
                .child(text(state::hhmm(&span.start)).font(NUM).color(p.faint))
                .child(
                    text(span.title.clone())
                        .font(SMALL)
                        .color(p.muted)
                        .grow(1.0)
                        .truncate(),
                )
                .child(text(human_minutes(span.minutes)).font(NUM).color(p.faint)),
        );
    }
    if has_recent {
        status = status
            .child(overline("Последние карточки", &p))
            .child(recent);
    }

    row()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .items_start()
        .gap(12.0)
        .child(left)
        .child(status)
}
fn start_focus(s: &mut AppState) {
    let title = s.intention.text.trim().to_string();
    if title.is_empty() {
        return;
    }
    let project = s.project.text.trim().to_string();
    s.begin(Action::StartFocus { title, project });
}

// ------------------------------------------------------------- meetings view

fn meetings_view(s: &AppState, _cx: &mut Cx<AppState>) -> El {
    let p = palette();
    let Some(snap) = &s.snapshot else {
        return loading_state(&p);
    };
    let meetings = snap.meetings.as_deref().unwrap_or(&[]);
    let selected = s
        .meeting_id
        .as_deref()
        .and_then(|id| meetings.iter().find(|m| m.id == id));

    let mut list = col().w_full().gap(6.0);
    if meetings.is_empty() {
        list = list.child(empty_card(
            "Встреч не найдено",
            "Ищем окна Zoom, Meet, Teams, FaceTime, Webex и похожих приложений. Если встреча была, проверьте, что запись шла в это время.",
            &p,
        ));
    }
    for meeting in meetings {
        let id = meeting.id.clone();
        let active = s.meeting_id.as_deref() == Some(meeting.id.as_str());
        let color = if meeting.note.trim().is_empty() {
            p.amber
        } else {
            p.green
        };
        list = list.child(
            col()
                .w_full()
                .padding(14.0)
                .gap(6.0)
                .radius(R_MD)
                .fill(if active { p.panel2 } else { p.panel })
                .border(1.0, if active { p.text.alpha(0.26) } else { p.line })
                .hover_fill(p.panel2)
                .on_press({
                    let note = meeting.note.clone();
                    move |s: &mut AppState| {
                        s.meeting_id = Some(id.clone());
                        s.meeting_note = TextEdit::new(&note);
                    }
                })
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .center_y()
                        .child(
                            text(meeting.title.clone())
                                .font(TextStyle::new(14.5, 600.0))
                                .color(p.text)
                                .truncate(),
                        )
                        .child(chip(meeting.app.clone(), p.blue, &p)),
                )
                .child(
                    row()
                        .gap(8.0)
                        .center_y()
                        .child(
                            text(format!(
                                "{} – {}",
                                state::hhmm(&meeting.start),
                                state::hhmm(&meeting.end)
                            ))
                            .font(NUM)
                            .color(p.muted),
                        )
                        .child(dot(color, 5.0))
                        .child(
                            text(if meeting.note.trim().is_empty() {
                                "без заметки"
                            } else {
                                "заметка есть"
                            })
                            .font(SMALL)
                            .color(p.faint),
                        ),
                ),
        );
    }

    let editor = if let Some(m) = selected {
        let id_for_save = m.id.clone();
        let field = text_input(&s.meeting_note, TextStyle::new(13.0, 430.0))
            .key("meeting-note")
            .label("Заметка о встрече")
            .w_full()
            .h(230.0)
            .px(11.0)
            .py(10.0)
            .radius(R_MD)
            .fill(p.panel2)
            .border(1.0, p.line)
            .color(p.text)
            .placeholder("Решения, договорённости, что сделать дальше…", p.faint)
            .on_edit(|s: &mut AppState| &mut s.meeting_note);
        col()
            .w(396.0)
            .h_full()
            .padding(16.0)
            .gap(10.0)
            .radius(R_LG)
            .fill(p.panel)
            .border(1.0, p.line)
            .child(text(m.title.clone()).font(H3).color(p.text).wrap().w_full())
            .child(
                row()
                    .gap(8.0)
                    .child(ghost_chip(m.app.clone(), &p))
                    .child(ghost_chip(
                        format!("{} мин", minutes_between(&m.start, &m.end)),
                        &p,
                    )),
            )
            .child(field)
            .child(row().child(button("Сохранить заметку", &p, true).on_press(
                move |s: &mut AppState| {
                    let note = s.meeting_note.text.clone();
                    s.begin(Action::SaveMeetingNote {
                        id: id_for_save.clone(),
                        note,
                    });
                },
            )))
            .child(
                text("Звук не записывается, транскрипта нет.")
                    .font(SMALL)
                    .color(p.faint)
                    .wrap()
                    .w_full(),
            )
    } else {
        col()
            .w(396.0)
            .padding(18.0)
            .gap(6.0)
            .radius(R_LG)
            .fill(p.panel)
            .border(1.0, p.line)
            .child(text("Выберите встречу").font(H3).color(p.text))
            .child(
                text("Заметка и итоги появятся здесь, когда откроете встречу из списка.")
                    .font(SMALL)
                    .color(p.faint)
                    .wrap()
                    .w_full(),
            )
    };

    row()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(12.0)
        .items_start()
        .child(
            col()
                .grow(1.0)
                .h_full()
                .min_w(0.0)
                .min_h(0.0)
                .gap(10.0)
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .center_y()
                        .child(overline("Встречи", &p))
                        .child(
                            text("Повторить поиск")
                                .font(SMALL)
                                .color(p.accent)
                                .on_press(|s: &mut AppState| s.refresh()),
                        ),
                )
                .child(
                    list.scroll(ScrollSpec {
                        stick_bottom: false,
                    })
                    .grow(1.0)
                    .min_h(0.0)
                    .scroll_margin(10.0),
                ),
        )
        .child(editor)
}

// ------------------------------------------------------------- settings view

fn settings_view(s: &AppState, _cx: &mut Cx<AppState>) -> El {
    let p = palette();
    let Some(snap) = &s.snapshot else {
        return loading_state(&p);
    };
    let Some(st) = &snap.settings else {
        return loading_state(&p);
    };
    let perms = &st.permissions;

    let permission_card = settings_card("Разрешения", &p)
        .child(permission_row(
            "Читать текст на экране",
            "Accessibility: основной источник текста карточек",
            perms.accessibility,
            &p,
        ))
        .child(permission_row(
            "Записывать экран",
            "Screen Recording: нужен для кадров и скриншотов",
            perms.screen_recording,
            &p,
        ))
        .child(
            row()
                .gap(8.0)
                .child(button("Accessibility", &p, false).on_press(|_s: &mut AppState| {
                    let _ = std::process::Command::new("open")
                        .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")
                        .spawn();
                }))
                .child(button("Screen Recording", &p, false).on_press(|_s: &mut AppState| {
                    let _ = std::process::Command::new("open")
                        .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture")
                        .spawn();
                })),
        )
        .child(
            text("После выдачи разрешения перезапустите Timetrace.")
                .font(NUM)
                .color(p.faint)
                .wrap()
                .w_full(),
        );

    let toggle = |label: &str, desc: &str, on: bool, action: Action, p: &Palette| {
        let action = action.clone();
        row()
            .w_full()
            .px(9.0)
            .py(7.0)
            .gap(10.0)
            .center_y()
            .radius(R_MD)
            .role("switch")
            .label(label)
            .fill(p.panel2.alpha(0.45))
            .child(
                col()
                    .grow(1.0)
                    .gap(2.0)
                    .child(text(label).font(SMALL).color(p.text))
                    .child(text(desc).font(SMALL).color(p.faint)),
            )
            .child(
                el().size(34.0, 20.0)
                    .radius(10.0)
                    .fill(if on { p.green } else { p.panel3 })
                    .on_press(move |s: &mut AppState| s.begin(action.clone()))
                    .child(
                        el().size(16.0, 16.0)
                            .radius(8.0)
                            .fill(if on { p.bg } else { p.faint })
                            .absolute(if on { 16.0 } else { 2.0 }, 2.0),
                    ),
            )
    };

    let capture_card = settings_card("Захват", &p)
        .child(toggle(
            "Запись экрана",
            "Снимать кадры, пока движок работает",
            st.capture_enabled,
            Action::SaveSettings(api::SettingsPatch {
                capture_enabled: Some(!st.capture_enabled),
                ..Default::default()
            }),
            &p,
        ))
        .child(toggle(
            "Пауза",
            "Остановить запись прямо сейчас",
            st.paused,
            Action::SaveSettings(api::SettingsPatch {
                paused: Some(!st.paused),
                ..Default::default()
            }),
            &p,
        ))
        .child(toggle(
            "OCR-фолбэк",
            "Tesseract, если Accessibility не вернул текст",
            st.allow_ocr,
            Action::SaveSettings(api::SettingsPatch {
                allow_ocr: Some(!st.allow_ocr),
                ..Default::default()
            }),
            &p,
        ))
        .child(toggle(
            "Хранить скриншоты",
            "Без скриншотов останутся текст и метаданные",
            st.keep_snapshots,
            Action::SaveSettings(api::SettingsPatch {
                keep_snapshots: Some(!st.keep_snapshots),
                ..Default::default()
            }),
            &p,
        ))
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(
                    text(format!("интервал {} с", st.interval_secs))
                        .font(NUM)
                        .color(p.faint),
                )
                .child(
                    text(format!("окно журнала {} мин", st.window_minutes))
                        .font(NUM)
                        .color(p.faint),
                ),
        );

    let model_field = text_input(&s.settings_model, TextStyle::new(13.0, 430.0))
        .key("settings-model")
        .single_line()
        .label("Модель дневника")
        .w_full()
        .h(36.0)
        .align_y(Align::Center)
        .px(10.0)
        .radius(R_MD)
        .fill(p.panel2)
        .border(1.0, p.line)
        .color(p.text)
        .placeholder("openai::gpt-6.2-sol", p.faint)
        .on_edit(|s: &mut AppState| &mut s.settings_model);
    let provider_field = text_input(&s.settings_provider, TextStyle::new(13.0, 430.0))
        .key("settings-provider")
        .single_line()
        .label("Провайдер")
        .w_full()
        .h(36.0)
        .align_y(Align::Center)
        .px(10.0)
        .radius(R_MD)
        .fill(p.panel2)
        .border(1.0, p.line)
        .color(p.text)
        .placeholder("mock | genai | none", p.faint)
        .on_edit(|s: &mut AppState| &mut s.settings_provider);

    let model_card = settings_card("Модель", &p)
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(chip(
                    if st.llm_ready {
                        "модель готова"
                    } else {
                        "нет ключа"
                    },
                    if st.llm_ready { p.green } else { p.amber },
                    &p,
                ))
                .child(
                    text(format!("провайдер: {}", st.provider))
                        .font(NUM)
                        .color(p.faint),
                ),
        )
        .child(text("Модель дневника").font(SMALL).color(p.muted))
        .child(model_field)
        .child(text("Провайдер").font(SMALL).color(p.muted))
        .child(provider_field)
        .child(row().child(
            button("Сохранить модель", &p, true).on_press(|s: &mut AppState| {
                let model = s.settings_model.text.trim().to_string();
                let provider = s.settings_provider.text.trim().to_string();
                s.begin(Action::SaveSettings(api::SettingsPatch {
                    model: (!model.is_empty()).then_some(model),
                    provider: (!provider.is_empty()).then_some(provider),
                    ..Default::default()
                }));
            }),
        ))
        .child(
            text("Смена модели применяется после перезапуска движка.")
                .font(SMALL)
                .color(p.faint),
        );

    let mut apps = row().gap(6.0).flex_wrap();
    for app in st.excluded_apps.iter().take(6) {
        apps = apps.child(ghost_chip(app.clone(), &p));
    }
    let privacy_card = settings_card("Приватность", &p)
        .child(
            text("Исключённые приложения и URL никогда не попадают в базу.")
                .font(SMALL)
                .color(p.muted)
                .wrap()
                .w_full(),
        )
        .child(apps)
        .child(
            row()
                .gap(6.0)
                .child(
                    text_input(&s.excluded_input, TextStyle::new(12.0, 430.0))
                        .key("excluded-input")
                        .single_line()
                        .label("Исключённое приложение")
                        .grow(1.0)
                        .h(32.0)
                        .align_y(Align::Center)
                        .px(8.0)
                        .radius(R_SM)
                        .fill(p.panel2)
                        .border(1.0, p.line)
                        .color(p.text)
                        .placeholder("Добавить приложение", p.faint)
                        .on_edit(|s: &mut AppState| &mut s.excluded_input),
                )
                .child(button("Добавить", &p, false).on_press(|s: &mut AppState| {
                    let app = s.excluded_input.text.trim().to_string();
                    if app.is_empty() {
                        return;
                    }
                    let mut list = s
                        .snapshot
                        .as_ref()
                        .and_then(|x| x.settings.as_ref())
                        .map(|x| x.excluded_apps.clone())
                        .unwrap_or_default();
                    list.push(app);
                    s.excluded_input = TextEdit::new("");
                    s.begin(Action::SaveSettings(api::SettingsPatch {
                        excluded_apps: Some(list),
                        ..Default::default()
                    }));
                })),
        );

    let mut cats = row().gap(6.0).flex_wrap();
    for cat in st.categories.iter() {
        let color = category_color(Some(&snap.day), &cat.id, &p);
        cats = cats.child(chip(category_name(Some(&snap.day), &cat.id), color, &p));
    }
    let retention_card = settings_card("Хранение", &p)
        .child(
            text(format!(
                "Хранить {} дней, до {:.0} ГБ",
                st.media_days, st.snapshot_max_gb
            ))
            .font(SMALL)
            .color(p.muted)
            .wrap()
            .w_full(),
        )
        .child(
            row()
                .gap(6.0)
                .child(button("7 дней", &p, false).on_press(|s: &mut AppState| {
                    s.begin(Action::SaveSettings(api::SettingsPatch {
                        media_days: Some(7),
                        ..Default::default()
                    }))
                }))
                .child(button("30 дней", &p, false).on_press(|s: &mut AppState| {
                    s.begin(Action::SaveSettings(api::SettingsPatch {
                        media_days: Some(30),
                        ..Default::default()
                    }))
                }))
                .child(button("90 дней", &p, false).on_press(|s: &mut AppState| {
                    s.begin(Action::SaveSettings(api::SettingsPatch {
                        media_days: Some(90),
                        ..Default::default()
                    }))
                }))
                .child(
                    button("Очистить сейчас", &p, false)
                        .on_press(|s: &mut AppState| s.begin(Action::Retention)),
                ),
        )
        .child(divider(&p))
        .child(overline("Категории", &p))
        .child(cats);

    let danger = settings_card("Пересборка", &p)
        .child(
            text("Удалит незакреплённые карточки и заново прогонит окна через модель.")
                .font(SMALL)
                .color(p.muted)
                .wrap()
                .w_full(),
        )
        .child(
            row()
                .gap(8.0)
                .child(
                    button("Перегенерировать день", &p, false)
                        .on_press(|s: &mut AppState| s.begin(Action::RegenerateDay)),
                )
                .child(
                    text(if st.restart_required {
                        "есть изменения, ждущие перезапуска"
                    } else {
                        "настройки применены"
                    })
                    .font(SMALL)
                    .color(if st.restart_required {
                        p.amber
                    } else {
                        p.faint
                    }),
                ),
        );

    let mut update_card = settings_card("Обновления", &p);
    update_card = update_card
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(
                    text(format!(
                        "Timetrace {}",
                        timetrace_updater::current_version()
                    ))
                    .font(NUM)
                    .color(p.faint),
                )
                .child(chip("GitHub Releases", p.panel3, &p)),
        )
        .child(
            text(s.updates.status_line())
                .font(SMALL)
                .color(match &s.updates.phase {
                    UpdatePhase::Failed { .. } => p.red,
                    UpdatePhase::Available(_) => p.green,
                    UpdatePhase::UpToDate => p.green,
                    _ => p.muted,
                })
                .wrap()
                .w_full(),
        );
    let release = s.updates.available().cloned();
    if let Some(release) = &release {
        update_card = update_card.child(
            text(release.title())
                .font(SMALL)
                .color(p.text)
                .wrap()
                .w_full(),
        );
        let notes = release.short_notes(360);
        if !notes.is_empty() {
            update_card = update_card.child(text(notes).font(SMALL).color(p.muted).wrap().w_full());
        }
    }
    let working = matches!(s.updates.phase, UpdatePhase::Working(_));
    let mut update_buttons = row()
        .gap(8.0)
        .child(button("Проверить", &p, false).on_press(|s: &mut AppState| s.check_updates()));
    if let Some(release) = &release
        && !working
    {
        if s.updates.support.is_supported() {
            update_buttons = update_buttons.child(
                button(format!("Установить {}", release.tag_name), &p, true)
                    .on_press(|s: &mut AppState| s.install_update()),
            );
        } else if !release.html_url.is_empty() {
            let url = release.html_url.clone();
            update_buttons = update_buttons.child(
                button("Скачать с GitHub", &p, true).on_press_tx_any(move |tx| {
                    let _ = tx.open_url(&url);
                }),
            );
        }
    }
    update_card = update_card.child(update_buttons);
    if let Some(reason) = s.updates.support.reason()
        && release.is_some()
        && !s.updates.support.is_supported()
    {
        update_card = update_card.child(text(reason).font(SMALL).color(p.faint).wrap().w_full());
    }

    let behavior_card = settings_card("Окно и трей", &p)
        .child(pref_toggle(
            "Закрывать в трей",
            "Кнопка закрытия прячет окно; приложение остаётся в трее",
            s.prefs.close_to_tray,
            |prefs| prefs.close_to_tray = !prefs.close_to_tray,
            &p,
        ))
        .child(pref_toggle(
            "Проверять обновления",
            "Раз в несколько часов, без участия пользователя",
            s.prefs.auto_check_updates,
            |prefs| prefs.auto_check_updates = !prefs.auto_check_updates,
            &p,
        ))
        .child(pref_toggle(
            "Предварительные релизы",
            "Показывать -rc и -beta сборки",
            s.prefs.allow_prerelease,
            |prefs| prefs.allow_prerelease = !prefs.allow_prerelease,
            &p,
        ));
    #[cfg(target_os = "macos")]
    let behavior_card = behavior_card.child(pref_toggle(
        "Скрывать иконку в Dock",
        "Свёрнутое окно живёт только в верхнем баре",
        s.prefs.hide_dock_icon,
        |prefs| prefs.hide_dock_icon = !prefs.hide_dock_icon,
        &p,
    ));

    let left = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(10.0)
        .child(permission_card)
        .child(capture_card)
        .child(privacy_card)
        .child(behavior_card);
    let right = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(10.0)
        .child(model_card)
        .child(update_card)
        .child(retention_card)
        .child(danger);

    row()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(10.0)
        .child(left)
        .child(right)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .scroll_margin(12.0)
}

fn settings_card(title: &str, p: &Palette) -> El {
    col()
        .w_full()
        .padding(14.0)
        .gap(9.0)
        .radius(R_LG)
        .fill(p.panel)
        .border(1.0, p.line)
        .child(text(title).font(H3).color(p.text))
}

/// A switch for a desktop preference, persisted on press.
fn pref_toggle(label: &str, desc: &str, on: bool, flip: fn(&mut Prefs), p: &Palette) -> El {
    row()
        .w_full()
        .px(9.0)
        .py(7.0)
        .gap(10.0)
        .center_y()
        .radius(R_MD)
        .role("switch")
        .label(label)
        .fill(p.panel2.alpha(0.45))
        .child(
            col()
                .grow(1.0)
                .gap(2.0)
                .child(text(label).font(SMALL).color(p.text))
                .child(text(desc).font(SMALL).color(p.faint)),
        )
        .child(
            el().size(34.0, 20.0)
                .radius(10.0)
                .fill(if on { p.green } else { p.panel3 })
                .on_press(move |s: &mut AppState| s.set_pref(flip))
                .child(
                    el().size(16.0, 16.0)
                        .radius(8.0)
                        .fill(if on { p.bg } else { p.faint })
                        .absolute(if on { 16.0 } else { 2.0 }, 2.0),
                ),
        )
}

fn permission_row(title: &str, desc: &str, ok: bool, p: &Palette) -> El {
    row()
        .w_full()
        .px(8.0)
        .py(7.0)
        .gap(9.0)
        .center_y()
        .radius(R_SM)
        .fill(p.panel2.alpha(0.45))
        .child(dot(if ok { p.green } else { p.red }, 7.0))
        .child(
            col()
                .grow(1.0)
                .gap(2.0)
                .child(text(title).font(SMALL).color(p.text))
                .child(text(desc).font(SMALL).color(p.faint)),
        )
        .child(
            text(if ok { "Выдано" } else { "Нет" })
                .font(SMALL)
                .color(if ok { p.green } else { p.red }),
        )
}
