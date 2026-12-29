//! App state, navigation, API polling and image loading.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use chrono::{Datelike, Duration as ChronoDuration, Local, NaiveDate, NaiveTime, Timelike};
use rune::{AppHandle, Image, ImageCache, Latest, TextEdit, Waker};

use crate::api::{self, Action, Fetched, Frame, Request, Screen, Snapshot, Span};
use crate::prefs::Prefs;
use crate::update::UpdateState;

pub type ImageFetched = (String, Result<Vec<u8>, String>);

pub struct AppState {
    pub latest: Latest<Fetched>,
    pub image_latest: Latest<ImageFetched>,
    pub image_cache: Option<ImageCache>,
    pub image_jobs: HashSet<String>,
    pub images: HashMap<String, Image>,
    pub frame_image: Option<Image>,

    /// The native handle, for tray actions that must show the hidden window.
    pub app: Option<AppHandle<AppState>>,
    /// False when the tray icon could not be created (headless or no host), in
    /// which case closing the window must still be able to end the app.
    pub tray_ready: bool,
    pub prefs: Prefs,
    pub updates: UpdateState,

    pub screen: Screen,
    /// Width of the navigation rail and the right-hand panel, dragged by hand.
    pub rail_w: f32,
    pub aside_w: f32,
    /// Scroll the day calendar to the first activity (or now) on the next poll.
    pub day_scroll_pending: bool,
    // Day-relative minute and its intended position in the viewport.
    jump_minute: Option<(f32, f32)>,
    pub picker_month: Option<NaiveDate>,
    pub day_search: TextEdit,
    pub day_query: String,
    pub panel_hidden: bool,
    pub day_category: Option<String>,
    pub focus_minutes: u32,
    pub attention: crate::ui::AttentionState,
    pub day: String,
    pub snapshot: Option<Snapshot>,
    pub loading: bool,
    pub error: Option<String>,
    pub notice: Option<String>,
    pub last_fetch: Option<Instant>,

    pub selected_card: Option<String>,
    pub title_edit: TextEdit,
    pub title_edit_for: Option<String>,

    /// Day-view density. 1.0 is the default; Cmd+wheel, pinch and the toolbar
    /// buttons scale hour rows and cards without changing the data.
    pub zoom: f32,
    pub day_offset: std::rc::Rc<std::cell::Cell<f32>>,
    last_tick: Option<Instant>,
    pub day_viewport: [f32; 2],
    /// Cmd-clicked cards for batch actions. A plain click clears this set.
    pub multi_selected: HashSet<String>,
    /// Where a Shift-click range starts.
    pub selection_anchor: Option<String>,
    /// A raw timeline span (an uncarded or idle stretch) opened in the aside.
    pub selected_span: Option<Span>,
    /// True when the app is rendering the headless fixture; polling would replace
    /// it with the live day and make screenshots and click tests meaningless.
    pub fixture: bool,

    pub search: TextEdit,
    pub query: String,
    pub selected_frame: Option<String>,

    pub intention: TextEdit,
    pub project: TextEdit,
    pub meeting_note: TextEdit,
    pub meeting_id: Option<String>,
    pub settings_model: TextEdit,
    pub settings_provider: TextEdit,
    pub excluded_input: TextEdit,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            latest: Latest::default(),
            image_latest: Latest::default(),
            image_cache: None,
            image_jobs: HashSet::new(),
            images: HashMap::new(),
            frame_image: None,
            app: None,
            tray_ready: false,
            prefs: Prefs::load(),
            updates: UpdateState::default(),
            screen: Screen::Day,
            rail_w: crate::ui::RAIL,
            aside_w: crate::ui::ASIDE,
            day_scroll_pending: true,
            jump_minute: None,
            picker_month: None,
            day_search: TextEdit::new(""),
            day_query: String::new(),
            panel_hidden: false,
            day_category: None,
            focus_minutes: 50,
            attention: Default::default(),
            day: current_day().to_string(),
            snapshot: None,
            loading: false,
            error: None,
            notice: None,
            last_fetch: None,
            selected_card: None,
            title_edit: TextEdit::new(""),
            title_edit_for: None,
            zoom: 1.0,
            day_offset: Default::default(),
            last_tick: None,
            day_viewport: [700.0, 640.0],
            multi_selected: HashSet::new(),
            selection_anchor: None,
            selected_span: None,
            fixture: false,
            search: TextEdit::new(""),
            query: String::new(),
            selected_frame: None,
            intention: TextEdit::new(""),
            project: TextEdit::new(""),
            meeting_note: TextEdit::new(""),
            meeting_id: None,
            settings_model: TextEdit::new(""),
            settings_provider: TextEdit::new(""),
            excluded_input: TextEdit::new(""),
        }
    }
}

impl AppState {
    pub fn set_waker(&mut self, waker: Waker) {
        self.latest.set_waker(waker.clone());
        self.image_latest.set_waker(waker.clone());
        self.updates.set_waker(waker.clone());
        self.image_cache = Some(ImageCache::new(waker));
    }

    pub fn begin(&mut self, action: Action) {
        // A fixture is a frozen snapshot: talking to the live API would replace it
        // mid-test and make scene screenshots and scripted clicks meaningless.
        if self.fixture {
            self.loading = false;
            return;
        }
        self.loading = true;
        self.error = None;
        let req = Request {
            day: self.day.clone(),
            screen: self.screen,
            selected_card: self.selected_card.clone(),
            query: self.query.clone(),
            action,
            span: self
                .selected_span
                .as_ref()
                .map(|span| (span.start.clone(), span.end.clone())),
        };
        self.latest.request(req, api::fetch);
    }

    pub fn refresh(&mut self) {
        self.begin(Action::Load);
    }

    /// Asks GitHub for a newer release; the answer lands in `poll`.
    pub fn check_updates(&mut self) {
        self.updates
            .check(self.prefs.allow_prerelease, self.prefs.nightly);
    }

    /// Apply the verified download.
    pub fn install_update(&mut self) {
        self.updates.install();
    }

    /// Changes a desktop preference and writes it to disk.
    pub fn set_pref(&mut self, change: impl FnOnce(&mut Prefs)) {
        let channel = (self.prefs.nightly, self.prefs.allow_prerelease);
        change(&mut self.prefs);
        if !self.fixture {
            self.prefs.save();
            if channel != (self.prefs.nightly, self.prefs.allow_prerelease) {
                self.updates.channel_changed();
                self.check_updates();
            }
        }
    }

    pub fn go(&mut self, screen: Screen) {
        if self.screen == screen {
            return;
        }
        // Attention receives only lightweight visit samples; do not expose
        // them as searchable frames while the next request is in flight.
        if !self.fixture
            && (screen == Screen::Attention || self.screen == Screen::Attention)
            && let Some(snap) = self.snapshot.as_mut()
        {
            snap.frames = None;
        }
        self.screen = screen;
        self.picker_month = None;
        self.jump_minute = None;
        self.day_scroll_pending = screen == Screen::Day;
        self.selected_card = None;
        self.selected_frame = None;
        self.selected_span = None;
        self.clear_multi();
        self.notice = None;
        self.begin(Action::Load);
    }

    pub fn shift_day(&mut self, delta: i64) {
        self.open_day(shift_day(&self.day, delta));
    }

    pub fn today(&mut self) {
        self.open_day(current_day().to_string());
    }

    pub fn jump_to_minute(&mut self, minute: f32) {
        if self.zoom <= 1.0 {
            self.set_zoom(1.3);
        }
        self.jump_minute = Some(((minute - 240.).rem_euclid(1440.), 32.));
        self.day_scroll_pending = true;
    }

    pub fn open_day(&mut self, day: String) {
        self.day = day;
        self.day_category = None;
        self.jump_minute = None;
        self.picker_month = None;
        self.zoom = 1.0;
        self.meeting_id = None;
        self.day_scroll_pending = true;
        self.selected_card = None;
        self.selected_frame = None;
        self.selected_span = None;
        self.clear_multi();
        self.begin(Action::Load);
    }

    pub fn select_card(&mut self, id: &str) {
        self.selected_span = None;
        self.panel_hidden = false;
        if self.selected_card.as_deref() == Some(id) {
            return;
        }
        self.selected_card = Some(id.to_string());
        self.selection_anchor = Some(id.to_string());
        self.selected_frame = None;
        if let Some(card) = self.card(id) {
            self.title_edit = TextEdit::new(card.display_title());
            self.title_edit_for = Some(id.to_string());
        }
        self.begin(Action::Load);
    }

    pub fn close_inspector(&mut self) {
        self.selected_card = None;
        self.selected_frame = None;
        self.selected_span = None;
        self.begin(Action::Load);
    }

    /// A plain click opens the card. Cmd-click toggles it into the batch set;
    /// Shift-click extends from the previous card without opening the inspector.
    pub fn click_card(&mut self, id: &str, shift: bool, cmd: bool) {
        if cmd {
            // The first Cmd-click promotes the open single card into the batch;
            // otherwise it would look like Cmd replaced the selection.
            if let Some(active) = self.selected_card.take()
                && !self.multi_selected.contains(&active)
            {
                self.multi_selected.insert(active);
            }
            if !self.multi_selected.insert(id.to_string()) {
                self.multi_selected.remove(id);
            }
            self.selection_anchor = Some(id.to_string());
            self.selected_span = None;
            return;
        }
        if shift {
            let ids = self.ordered_card_ids();
            let anchor = self
                .selection_anchor
                .clone()
                .or_else(|| self.selected_card.clone())
                .or_else(|| ids.first().cloned());
            if let Some(anchor) = anchor {
                let target = id.to_string();
                if let (Some(a), Some(b)) = (
                    ids.iter().position(|candidate| candidate == &anchor),
                    ids.iter().position(|candidate| candidate == &target),
                ) {
                    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
                    self.multi_selected = ids[lo..=hi].iter().cloned().collect();
                    self.selection_anchor = Some(anchor);
                    self.selected_card = None;
                    self.selected_span = None;
                    return;
                }
            }
        }
        self.clear_multi();
        self.select_card(id);
    }

    pub fn clear_multi(&mut self) {
        self.multi_selected.clear();
        self.selection_anchor = self.selected_card.clone();
    }

    pub fn ordered_card_ids(&self) -> Vec<String> {
        let mut cards: Vec<&crate::api::Card> = self
            .snapshot
            .as_ref()
            .map(|s| s.day.cards.iter().collect())
            .unwrap_or_default();
        cards.sort_by(|a, b| a.start.cmp(&b.start));
        cards.into_iter().map(|card| card.id.clone()).collect()
    }

    pub fn select_span(&mut self, span: &Span) {
        self.selected_card = None;
        self.panel_hidden = false;
        self.selected_span = Some(span.clone());
        self.selected_frame = None;
        self.clear_multi();
        self.begin(Action::Load);
    }

    pub fn zoom_by(&mut self, factor: f32) {
        let height = self.day_viewport[1];
        let anchor = self.snapshot.as_ref().map(|snap| {
            let layout = crate::ui::day_layout_for(&snap.day, &snap.timeline, self.zoom, height);
            layout.minute_at(self.day_offset.get() + height * 0.5)
        });
        self.set_zoom(self.zoom * factor);
        if let Some(minute) = anchor {
            self.jump_minute = Some((minute, height * 0.5));
            self.day_scroll_pending = true;
        }
    }

    pub fn set_zoom(&mut self, value: f32) {
        let max = self.snapshot.as_ref().map_or(25.0, |snap| {
            crate::ui::day_layout_for(&snap.day, &snap.timeline, 1.0, self.day_viewport[1])
                .max_zoom()
        });
        self.zoom = value.clamp(1.0, max);
    }

    pub fn select_frame(&mut self, id: &str) {
        self.frame_image = None;
        self.selected_frame = Some(id.to_string());
        self.load_image_for_frame(id);
    }

    pub fn card(&self, id: &str) -> Option<&crate::api::Card> {
        self.snapshot
            .as_ref()
            .and_then(|s| s.day.cards.iter().find(|c| c.id == id))
    }

    pub fn selected_card(&self) -> Option<&crate::api::Card> {
        let id = self.selected_card.as_deref()?;
        self.card(id)
    }

    pub fn poll_landed(&mut self) -> bool {
        let Some((req, result)) = self.latest.take() else {
            return false;
        };
        self.loading = false;
        self.last_fetch = Some(Instant::now());
        match result {
            Ok(snapshot) => {
                let was_refresh = matches!(req.action, Action::Load);
                self.snapshot = Some(snapshot);
                self.error = None;
                if !was_refresh {
                    self.notice = Some(match req.action {
                        Action::Tick => "Окно разобрано".into(),
                        Action::Pause => "Запись на паузе".into(),
                        Action::Resume => "Запись продолжается".into(),
                        Action::GenerateRecap => "Сводка готова".into(),
                        Action::RegenerateDay => "День перестроен заново".into(),
                        Action::RegenerateCard(_) => "Карточка перегенерирована".into(),
                        Action::RegenerateCards(ids) => {
                            format!("Перегенерировано карточек: {}", ids.len())
                        }
                        Action::SaveCard { .. } => "Карточка сохранена".into(),
                        Action::StartFocus { .. } => "Цель поставлена".into(),
                        Action::StopFocus => "Фокус завершён".into(),
                        Action::SaveSettings(_) => "Настройки сохранены".into(),
                        Action::SaveMeetingNote { .. } => "Заметка сохранена".into(),
                        Action::Retention => "Очистка выполнена".into(),
                        Action::Load => String::new(),
                    });
                }
                if !was_refresh
                    && let Some(id) = self.title_edit_for.clone()
                    && self.selected_card.as_deref() == Some(id.as_str())
                    && let Some(card) = self.card(&id)
                    && self.title_edit.text != card.display_title()
                {
                    self.title_edit = TextEdit::new(card.display_title());
                }
                if self.meeting_id.is_none()
                    && let Some(list) = self.snapshot.as_ref().and_then(|s| s.meetings.as_ref())
                    && let Some(first) = list.first()
                {
                    self.meeting_id = Some(first.id.clone());
                    self.meeting_note = TextEdit::new(&first.note);
                }
                if self.settings_model.text.is_empty()
                    && let Some(st) = self.snapshot.as_ref().and_then(|s| s.settings.as_ref())
                {
                    self.settings_model = TextEdit::new(&st.model);
                    self.settings_provider = TextEdit::new(&st.provider);
                }
            }
            Err(err) => {
                self.error = Some(err);
            }
        }
        true
    }

    pub fn poll_images(&mut self) -> bool {
        let Some((key, result)) = self.image_latest.take() else {
            return false;
        };
        self.image_jobs.remove(&key);
        match result {
            Ok(bytes) => {
                if let Some(cache) = &self.image_cache {
                    let image = cache.load(bytes);
                    if self
                        .selected_frame
                        .as_deref()
                        .and_then(|id| self.frame(id))
                        .and_then(|f| f.snapshot_path.as_deref())
                        == Some(key.as_str())
                    {
                        self.frame_image = Some(image.clone());
                    }
                    self.images.insert(key, image);
                }
            }
            Err(err) => {
                self.error = Some(err);
            }
        }
        true
    }

    pub fn load_image_for_frame(&mut self, id: &str) {
        let path = self
            .snapshot
            .as_ref()
            .and_then(|s| {
                s.frames
                    .as_ref()
                    .and_then(|frames| frames.iter().find(|f| f.id == id))
                    .or_else(|| {
                        s.evidence
                            .as_ref()
                            .and_then(|frames| frames.iter().find(|f| f.id == id))
                    })
            })
            .and_then(|f| f.snapshot_path.clone());
        let Some(path) = path else { return };
        if let Some(image) = self.images.get(&path) {
            self.frame_image = Some(image.clone());
        }
        self.ensure_image(&path);
    }

    pub fn ensure_evidence_images(&mut self) {
        let evidence_paths: Vec<String> = self
            .snapshot
            .as_ref()
            .and_then(|s| s.evidence.as_ref())
            .map(|frames| {
                frames
                    .iter()
                    .filter_map(|f| f.snapshot_path.clone())
                    .take(8)
                    .collect()
            })
            .unwrap_or_default();
        let recent_take = if self.selected_span.is_some() { 40 } else { 4 };
        let recent_paths: Vec<String> = self
            .snapshot
            .as_ref()
            .and_then(|s| {
                if s.timeline.day.is_empty() {
                    None
                } else {
                    s.frames.as_ref()
                }
            })
            .map(|frames| {
                // Repeated observations can share one stored image now, so
                // collapse paths before requesting thumbnails.
                let mut seen = HashSet::new();
                frames
                    .iter()
                    .filter_map(|f| f.snapshot_path.clone())
                    .filter(|path| seen.insert(path.clone()))
                    .take(recent_take)
                    .collect()
            })
            .unwrap_or_default();
        for path in evidence_paths.into_iter().chain(recent_paths) {
            self.ensure_image(&path);
        }
    }

    fn ensure_image(&mut self, path: &str) {
        if self.images.contains_key(path) || self.image_jobs.contains(path) {
            return;
        }
        self.image_jobs.insert(path.to_string());
        let url = format!("{}/v1/snapshots/{}", api::api_base(), path);
        let key = path.to_string();
        let key_for_job = key.clone();
        self.image_latest
            .request(key, move |_| (key_for_job, api::get_bytes(&url)));
    }

    pub fn frame(&self, id: &str) -> Option<&Frame> {
        self.snapshot
            .as_ref()
            .and_then(|s| s.frames.as_ref())
            .and_then(|frames| frames.iter().find(|f| f.id == id))
    }

    pub fn poll(&mut self, tx: &mut rune::Tx) -> bool {
        let mut changed = false;
        if self.updates.poll(tx, &self.prefs) {
            if let Some(release) = self.updates.available() {
                self.notice = Some(format!("Доступно обновление {}", release.tag_name));
            }
            changed = true;
        }
        if !self.fixture
            && !crate::headless()
            && self.prefs.auto_check_updates
            && !self.updates.busy()
            && self.updates.due()
        {
            self.check_updates();
            changed = true;
        }
        if self.poll_landed() {
            self.ensure_evidence_images();
            if let Some(id) = self.selected_frame.clone() {
                self.load_image_for_frame(&id);
            }
            changed = true;
        }
        if self.poll_images() {
            changed = true;
        }
        let due = self
            .last_fetch
            .map(|t| t.elapsed() >= Duration::from_secs(20))
            .unwrap_or(true);
        if due && !self.loading && self.snapshot.is_some() && !self.fixture {
            self.begin(Action::Load);
        }
        if self.day_scroll_pending && self.screen == Screen::Day && self.snapshot.is_some() {
            self.day_scroll_pending = false;
            let y = match (self.jump_minute.take(), &self.snapshot) {
                (Some((minute, position)), Some(snap)) => {
                    let layout = crate::ui::day_layout_for(
                        &snap.day,
                        &snap.timeline,
                        self.zoom,
                        self.day_viewport[1],
                    );
                    (layout.y_at(minute) - position)
                        .clamp(0., (layout.total() - self.day_viewport[1]).max(0.))
                }
                _ => 0.0,
            };
            tx.scroll_to_instant("day-feed", 0.0, y);
            changed = true;
        }
        if self
            .snapshot
            .as_ref()
            .and_then(|snap| snap.focus.as_ref())
            .and_then(|focus| focus.intention.as_ref())
            .is_some()
        {
            tx.wake_after(Duration::from_secs(1));
            if self
                .last_tick
                .is_none_or(|t| t.elapsed() >= Duration::from_secs(1))
            {
                self.last_tick = Some(Instant::now());
                changed = true;
            }
        } else {
            tx.wake_after(Duration::from_secs(5));
        }
        if changed {
            tx.instant();
        }
        changed
    }
}

pub fn current_day() -> NaiveDate {
    let now = Local::now();
    if now.time() < NaiveTime::from_hms_opt(4, 0, 0).unwrap() {
        now.date_naive() - ChronoDuration::days(1)
    } else {
        now.date_naive()
    }
}

pub fn shift_day(day: &str, delta: i64) -> String {
    NaiveDate::parse_from_str(day, "%Y-%m-%d")
        .map(|d| (d + ChronoDuration::days(delta)).to_string())
        .unwrap_or_else(|_| day.to_string())
}

pub fn day_title(day: &str) -> String {
    NaiveDate::parse_from_str(day, "%Y-%m-%d")
        .map(|d| {
            let today = current_day();
            let label = match (d - today).num_days() {
                0 => "Сегодня".to_string(),
                -1 => "Вчера".to_string(),
                1 => "Завтра".to_string(),
                _ => weekday(d.weekday()),
            };
            format!("{label}, {} {}", d.day(), month_ru(d.month()))
        })
        .unwrap_or_else(|_| day.to_string())
}

pub fn day_short(day: &str) -> String {
    NaiveDate::parse_from_str(day, "%Y-%m-%d")
        .map(|d| format!("{} {}", weekday_short(d.weekday()), d.format("%d.%m")))
        .unwrap_or_else(|_| day.to_string())
}

pub fn weekday(d: chrono::Weekday) -> String {
    match d {
        chrono::Weekday::Mon => "Понедельник",
        chrono::Weekday::Tue => "Вторник",
        chrono::Weekday::Wed => "Среда",
        chrono::Weekday::Thu => "Четверг",
        chrono::Weekday::Fri => "Пятница",
        chrono::Weekday::Sat => "Суббота",
        chrono::Weekday::Sun => "Воскресенье",
    }
    .to_string()
}

pub fn weekday_short(d: chrono::Weekday) -> &'static str {
    match d {
        chrono::Weekday::Mon => "Пн",
        chrono::Weekday::Tue => "Вт",
        chrono::Weekday::Wed => "Ср",
        chrono::Weekday::Thu => "Чт",
        chrono::Weekday::Fri => "Пт",
        chrono::Weekday::Sat => "Сб",
        chrono::Weekday::Sun => "Вс",
    }
}

pub fn month_ru(m: u32) -> &'static str {
    match m {
        1 => "января",
        2 => "февраля",
        3 => "марта",
        4 => "апреля",
        5 => "мая",
        6 => "июня",
        7 => "июля",
        8 => "августа",
        9 => "сентября",
        10 => "октября",
        11 => "ноября",
        _ => "декабря",
    }
}

pub fn hhmm(raw: &str) -> String {
    chrono::DateTime::parse_from_rfc3339(raw)
        .map(|t| t.with_timezone(&Local).format("%H:%M").to_string())
        .unwrap_or_else(|_| raw.get(11..16).unwrap_or("--:--").to_string())
}

pub fn minutes_between(start: &str, end: &str) -> i64 {
    match (
        chrono::DateTime::parse_from_rfc3339(start),
        chrono::DateTime::parse_from_rfc3339(end),
    ) {
        (Ok(a), Ok(b)) => (b - a).num_minutes().max(0),
        _ => 0,
    }
}

/// Minutes since local midnight, used by the day scale.
pub fn minutes_of_day(raw: &str) -> f32 {
    chrono::DateTime::parse_from_rfc3339(raw)
        .map(|t| {
            let local = t.with_timezone(&Local);
            local.hour() as f32 * 60.0 + local.minute() as f32 + local.second() as f32 / 60.0
        })
        .unwrap_or(0.0)
}

pub fn human_minutes(minutes: u32) -> String {
    let m = minutes as i64;
    if m < 60 {
        format!("{m} мин")
    } else {
        format!("{} ч {} мин", m / 60, m % 60)
    }
}

pub fn relative_age(raw: Option<&str>) -> String {
    let Some(raw) = raw else {
        return "ещё не было".into();
    };
    let Ok(t) = chrono::DateTime::parse_from_rfc3339(raw) else {
        return "—".into();
    };
    let secs = (chrono::Utc::now() - t.with_timezone(&chrono::Utc))
        .num_seconds()
        .max(0);
    if secs < 60 {
        format!("{secs} сек назад")
    } else if secs < 3600 {
        format!("{} мин назад", secs / 60)
    } else if secs < 86_400 {
        format!("{} ч назад", secs / 3600)
    } else {
        format!("{} дн назад", secs / 86_400)
    }
}

pub fn clip(value: &str, max_chars: usize) -> String {
    let mut out = String::new();
    for (i, ch) in value.chars().enumerate() {
        if i >= max_chars {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}
