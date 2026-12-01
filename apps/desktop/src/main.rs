//! Timetrace desktop — a native day view on Rune.
//!
//! The UI never touches the database. It polls the daemon (`TIMETRACE_API`,
//! default `http://127.0.0.1:7788`) on a Rune worker through `Latest`, so the
//! frame loop never blocks on HTTP.

#![forbid(unsafe_code)]

use chrono::{DateTime, Duration, Local, NaiveDate};
use rune::tok::{self, type_};
use rune::{
    App, AppHandle, AppSpec, Cx, El, Latest, ScrollSpec, Tx, col, el, row, text,
};
use serde::Deserialize;

// ------------------------------------------------------------------ API types

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Status {
    paused: bool,
    frames: i64,
    cards: i64,
    pending_windows: i64,
    model: String,
    llm_ready: bool,
    data_dir: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Day {
    day: String,
    cards: Vec<Card>,
    recap: Option<Recap>,
    active_minutes: u32,
    distraction_minutes: u32,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Card {
    id: String,
    start: String,
    end: String,
    title: String,
    summary: String,
    category: String,
    active_minutes: u32,
    state: String,
    user_title: Option<String>,
    user_locked: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Recap {
    summary: String,
    done: Vec<String>,
    next: Vec<String>,
    focus_note: String,
    status: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct Snapshot {
    status: Status,
    day: Day,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    Load,
    Tick,
    Pause,
    Resume,
}

#[derive(Debug, Clone)]
struct Request {
    day: String,
    action: Action,
}

type Fetched = (Request, Result<Snapshot, String>);

// --------------------------------------------------------------------- state

struct State {
    latest: Latest<Fetched>,
    snapshot: Option<Snapshot>,
    day: String,
    loading: bool,
    error: Option<String>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            latest: Latest::default(),
            snapshot: None,
            day: current_day().to_string(),
            loading: false,
            error: None,
        }
    }
}

impl State {
    /// Loads a captured API response so the UI can be rendered and reviewed
    /// headlessly (`TIMETRACE_FIXTURE=... --scene demo --snap out.png`).
    fn load_demo(&mut self) {
        let path = std::env::var("TIMETRACE_FIXTURE")
            .unwrap_or_else(|_| "fixtures/demo-snapshot.json".into());
        match std::fs::read_to_string(&path).ok().and_then(|raw| serde_json::from_str::<Snapshot>(&raw).ok()) {
            Some(snapshot) => {
                self.day = snapshot.day.day.clone();
                self.snapshot = Some(snapshot);
                self.error = None;
            }
            None => self.error = Some(format!("fixture not found: {path}")),
        }
    }
}

fn api_base() -> String {
    std::env::var("TIMETRACE_API").unwrap_or_else(|_| "http://127.0.0.1:7788".into())
}

fn current_day() -> NaiveDate {
    let now = Local::now();
    // A Timetrace day starts at 04:00; before that we are still in yesterday.
    if now.time() < chrono::NaiveTime::from_hms_opt(4, 0, 0).unwrap() {
        now.date_naive() - Duration::days(1)
    } else {
        now.date_naive()
    }
}

fn get_json<T: for<'de> Deserialize<'de>>(url: &str) -> Result<T, String> {
    let mut res = ureq::get(url)
        .call()
        .map_err(|e| format!("{url}: {e}"))?;
    let body = res
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("{url}: {e}"))?;
    serde_json::from_str(&body).map_err(|e| format!("{url}: {e}"))
}

fn post(url: &str) -> Result<(), String> {
    ureq::post(url)
        .send_empty()
        .map(|_| ())
        .map_err(|e| format!("{url}: {e}"))
}

fn fetch(req: Request) -> Fetched {
    let base = api_base();
    let result = (|| {
        match req.action {
            Action::Load => {}
            Action::Tick => post(&format!("{base}/v1/journal/tick"))?,
            Action::Pause => post(&format!("{base}/v1/capture/pause"))?,
            Action::Resume => post(&format!("{base}/v1/capture/resume"))?,
        }
        let status: Status = get_json(&format!("{base}/v1/status"))?;
        let day: Day = get_json(&format!("{base}/v1/journal/day?day={}", req.day))?;
        Ok(Snapshot { status, day })
    })();
    (req, result)
}

fn begin(s: &mut State, action: Action) {
    s.loading = true;
    s.error = None;
    let req = Request { day: s.day.clone(), action };
    s.latest.request(req, fetch);
}

fn shift_day(day: &str, delta: i64) -> String {
    NaiveDate::parse_from_str(day, "%Y-%m-%d")
        .map(|d| (d + Duration::days(delta)).to_string())
        .unwrap_or_else(|_| day.to_string())
}

fn hhmm(raw: &str) -> String {
    DateTime::parse_from_rfc3339(raw)
        .map(|t| t.with_timezone(&Local).format("%H:%M").to_string())
        .unwrap_or_else(|_| raw.get(11..16).unwrap_or("--:--").to_string())
}

fn minutes(start: &str, end: &str) -> i64 {
    match (DateTime::parse_from_rfc3339(start), DateTime::parse_from_rfc3339(end)) {
        (Ok(a), Ok(b)) => (b - a).num_minutes().max(0),
        _ => 0,
    }
}

fn day_title(day: &str) -> String {
    NaiveDate::parse_from_str(day, "%Y-%m-%d")
        .map(|d| {
            let today = current_day();
            if d == today {
                format!("Сегодня · {}", d.format("%d.%m"))
            } else if d == today - Duration::days(1) {
                format!("Вчера · {}", d.format("%d.%m"))
            } else {
                d.format("%d.%m.%Y").to_string()
            }
        })
        .unwrap_or_else(|_| day.to_string())
}

fn category_label(category: &str) -> &'static str {
    match category {
        "work" => "работа",
        "personal" => "личное",
        "distraction" => "отвлечение",
        "idle" => "простой",
        _ => "не разобрано",
    }
}

// ----------------------------------------------------------------------- view

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = tok::theme(cx.system_dark());
    let [top, right, bottom, left] = cx.safe_area();
    let status = s.snapshot.as_ref().map(|x| x.status.clone()).unwrap_or_default();
    let day = s.snapshot.as_ref().map(|x| x.day.clone()).unwrap_or_default();

    let header = row()
        .w_full()
        .justify_between()
        .center_y()
        .gap(12.0)
        .child(
            col()
                .gap(2.0)
                .child(text(day_title(&s.day)).font(type_::TITLE).color(t.text))
                .child(
                    text(if s.loading {
                        "загрузка…".to_string()
                    } else {
                        format!(
                            "{} мин активности · {} мин отвлечений · {} карточек",
                            day.active_minutes,
                            day.distraction_minutes,
                            day.cards.len()
                        )
                    })
                    .font(type_::LABEL)
                    .color(t.text_secondary),
                ),
        )
        .child(
            row()
                .gap(6.0)
                .center_y()
                .child(nav("←", "nav-prev", &t).on_press(|s: &mut State| {
                    s.day = shift_day(&s.day, -1);
                    begin(s, Action::Load);
                }))
                .child(nav("→", "nav-next", &t).on_press(|s: &mut State| {
                    s.day = shift_day(&s.day, 1);
                    begin(s, Action::Load);
                }))
                .child(nav("Обновить", "nav-refresh", &t).on_press(|s: &mut State| begin(s, Action::Load)))
                .child(nav("Разобрать окно", "nav-tick", &t).on_press(|s: &mut State| begin(s, Action::Tick))),
        );

    let mut list = col().key("cards").w_full().gap(8.0);
    for card in &day.cards {
        let title = card.user_title.clone().unwrap_or_else(|| card.title.clone());
        let time = format!("{}–{}", hhmm(&card.start), hhmm(&card.end));
        let meta = format!(
            "{} · {} мин{}{}",
            category_label(&card.category),
            if card.active_minutes > 0 { card.active_minutes } else { minutes(&card.start, &card.end) as u32 },
            if card.state == "provisional" { " · черновик" } else { "" },
            if card.user_locked { " · закреплено" } else { "" },
        );
        let bar = el()
            .w(3.0)
            .h(40.0)
            .radius(2.0)
            .fill(if card.category == "distraction" { t.text_secondary } else { tok::accent(0, true) });
        list = list.child(
            row()
                .key(format!("card-{}", card.id))
                .w_full()
                .padding(14.0)
                .gap(14.0)
                .radius(12.0)
                .fill(t.card)
                .child(text(time).font(type_::LABEL).color(t.text_secondary).w(82.0))
                .child(bar)
                .child(
                    col()
                        .grow(1.0)
                        .gap(3.0)
                        .child(text(title).font(type_::BODY).color(t.text).w_full())
                        .child(text(card.summary.clone()).font(type_::LABEL).color(t.text_secondary).w_full())
                        .child(text(meta).font(type_::LABEL).color(t.text_secondary)),
                ),
        );
    }

    let empty = if day.cards.is_empty() {
        text("Пока тихо. Нажмите «Разобрать окно» после записи нескольких минут.")
            .font(type_::BODY)
            .color(t.text_secondary)
            .w_full()
    } else {
        text("").font(type_::LABEL).color(t.text_secondary)
    };

    let main = col()
        .key("main")
        .h_full()
        .grow(1.0)
        .min_w(0.0)
        .padding(24.0)
        .gap(16.0)
        .child(header)
        .child(empty)
        .child(list.scroll(ScrollSpec { stick_bottom: false }).shrink().min_h(0.0));

    let aside = col()
        .w(340.0)
        .h_full()
        .padding(20.0)
        .gap(12.0)
        .fill(t.card)
        .child(text("Сводка дня").font(type_::TITLE).color(t.text))
        .child(recap_block(&day, &t))
        .child(
            col()
                .gap(4.0)
                .child(text("Модель").font(type_::LABEL).color(t.text_secondary))
                .child(text(status.model.clone()).font(type_::LABEL).color(t.text).w_full())
                .child(
                    text(if status.llm_ready { "готова" } else { "нет ключа — работает mock" })
                        .font(type_::LABEL)
                        .color(t.text_secondary),
                )
                .child(
                    text(format!("{} кадров · {} карточек в базе", status.frames, status.cards))
                        .font(type_::LABEL)
                        .color(t.text_secondary),
                ),
        );

    col()
        .w_full()
        .h_full()
        .pt(top)
        .pr(right)
        .pb(bottom)
        .pl(left)
        .gap(8.0)
        .fill(t.bg)
        .child(error_banner(s, &t))
        .child(
            row()
                .w_full()
                .h_full()
                .grow(1.0)
                .child(sidebar(&status, &t))
                .child(main)
                .child(aside),
        )
}

fn recap_block(day: &Day, t: &tok::Theme) -> El {
    let Some(recap) = &day.recap else {
        return text("Сводка появится, когда в дне будут финальные карточки.")
            .font(type_::LABEL)
            .color(t.text_secondary)
            .w_full();
    };
    let mut block = col()
        .w_full()
        .gap(8.0)
        .child(text(recap.summary.clone()).font(type_::BODY).color(t.text).w_full());
    if !recap.done.is_empty() {
        block = block.child(text("Сделано").font(type_::LABEL).color(t.text_secondary));
        for item in &recap.done {
            block = block.child(
                text(format!("• {item}")).font(type_::LABEL).color(t.text).w_full(),
            );
        }
    }
    if !recap.next.is_empty() {
        block = block.child(text("Осталось").font(type_::LABEL).color(t.text_secondary));
        for item in &recap.next {
            block = block.child(
                text(format!("• {item}")).font(type_::LABEL).color(t.text).w_full(),
            );
        }
    }
    if !recap.focus_note.is_empty() {
        block = block.child(text(recap.focus_note.clone()).font(type_::LABEL).color(t.text_secondary).w_full());
    }
    if recap.status != "ready" {
        block = block.child(text(format!("статус: {}", recap.status)).font(type_::LABEL).color(t.text_secondary));
    }
    block
}

fn error_banner(s: &State, t: &tok::Theme) -> El {
    let msg = s
        .error
        .clone()
        .unwrap_or_else(|| if s.snapshot.is_none() && !s.loading { "Демон не отвечает. Запустите `timetrace run`.".into() } else { String::new() });
    if msg.is_empty() {
        return el().h(0.0);
    }
    text(msg).font(type_::LABEL).color(t.text).w_full().padding(10.0).radius(8.0).fill(t.control_off)
}

fn sidebar(status: &Status, t: &tok::Theme) -> El {
    col()
        .w(220.0)
        .h_full()
        .padding(20.0)
        .gap(10.0)
        .child(text("Timetrace").font(type_::TITLE).color(t.text))
        .child(text("личный дневник времени").font(type_::LABEL).color(t.text_secondary))
        .child(el().h(8.0))
        .child(text("День").font(type_::BODY).color(tok::accent(0, true)))
        .child(text("Неделя · скоро").font(type_::BODY).color(t.text_secondary))
        .child(text("Поиск · скоро").font(type_::BODY).color(t.text_secondary))
        .child(text("Настройки · скоро").font(type_::BODY).color(t.text_secondary))
        .child(el().grow(1.0))
        .child(
            col()
                .gap(6.0)
                .child(
                    text(if status.paused { "Запись на паузе" } else { "Запись идёт" })
                        .font(type_::LABEL)
                        .color(t.text_secondary),
                )
                .child(nav(
                    if status.paused { "Продолжить" } else { "Пауза" },
                    "pause",
                    t,
                ).on_press(|s: &mut State| {
                    let paused = s.snapshot.as_ref().map(|x| x.status.paused).unwrap_or(false);
                    begin(s, if paused { Action::Resume } else { Action::Pause });
                }))
                .child(text(format!("{} в очереди", status.pending_windows)).font(type_::LABEL).color(t.text_secondary)),
        )
}

fn nav(label: &str, key: &str, t: &tok::Theme) -> El {
    text(label.to_string())
        .key(key)
        .font(type_::LABEL)
        .padding(8.0)
        .radius(8.0)
        .color(t.text)
        .fill(t.card)
}

// ----------------------------------------------------------------------- main

fn main() {
    let mut spec = AppSpec::<State> {
        scenes: &[("demo", |s: &mut State| s.load_demo())],
        ..AppSpec::new("Timetrace", (1180.0, 760.0), State::default, view)
    };
    spec.setup = Some(|s: &mut State, waker| s.latest.set_waker(waker));
    spec.poll = Some(|s: &mut State, _, tx: &mut Tx| {
        let Some((_req, result)) = s.latest.take() else {
            return false;
        };
        s.loading = false;
        match result {
            Ok(snapshot) => {
                s.snapshot = Some(snapshot);
                s.error = None;
            }
            Err(err) => s.error = Some(err),
        }
        tx.instant();
        true
    });

    let app = App::new(spec);
    let handle: AppHandle<State> = app.handle();
    app.init(State::default)
        .on_ready(move |_| {
            handle.update(|s, tx| {
                tx.instant();
                if std::env::var("TIMETRACE_FIXTURE").is_err() {
                    begin(s, Action::Load);
                }
            });
        })
        .run();
}
