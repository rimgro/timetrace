use super::*;
mod grouping;
use grouping::Kind;

pub(super) fn visible_spans(timeline: &api::Timeline) -> impl Iterator<Item = &Span> {
    timeline
        .spans
        .iter()
        .filter(|span| span.kind == "raw" && !span.idle)
}

pub(super) fn active_card(day: &Day, c: &Card) -> bool {
    let id = c.display_category();
    id != "idle" && !day.categories.iter().any(|k| k.id == id && k.is_idle)
}

const DAY_START_MIN: f32 = 4.0 * 60.0;

#[derive(Clone)]
struct EventPeriod {
    start: f32,
    end: Option<f32>,
    kind: String,
}

pub fn offset_minutes(raw: &str) -> f32 {
    (minutes_of_day(raw) - DAY_START_MIN).rem_euclid(1440.0)
}

pub fn event_meta(kind: &str, p: &Palette) -> (Color, &'static Icon, &'static str) {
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

const EDGE: f32 = 20.0;
const MIN_BLOCK_HEIGHT: f32 = 30.0; // Includes the 2px gap between cards.
const MAX_SCALE: f32 = 32.0;
const CLOCK: TextStyle = TextStyle::new(12.0, 500.0).features("'tnum' 1");

#[derive(Clone, Copy)]
enum Item {
    Card(usize),
    Span(usize),
}

struct Block {
    item: Item,
    kind: Kind,
    children: Vec<Block>,
    weight: f32,
    members: Vec<usize>,
    start: f32,
    end: f32,
    top: f32,
    bottom: f32,
}

impl Block {
    fn new(item: Item, start: &str, end: &str) -> Self {
        let from = offset_minutes(start);
        let to = offset_minutes(end);
        let until = if to < from && minutes_between(start, end) > 0 {
            1440.0
        } else {
            to.max(from)
        };
        Self {
            item,
            kind: Kind::Activity,
            children: Vec::new(),
            weight: until - from,
            members: match item {
                Item::Card(i) => vec![i],
                Item::Span(_) => Vec::new(),
            },
            start: from,
            end: until,
            top: 0.0,
            bottom: 0.0,
        }
    }
}

/// A single linear ruler for cards, pins, gaps and the zoom anchor.
pub struct DayLayout {
    start: f32,
    end: f32,
    blocks: Vec<Block>,
    fit: f32,
    scale: f32,
}

impl DayLayout {
    pub fn total(&self) -> f32 {
        self.y_at(self.end) + EDGE
    }
    pub fn y_at(&self, m: f32) -> f32 {
        EDGE + (m.clamp(self.start, self.end) - self.start) * self.scale
    }
    pub fn minute_at(&self, y: f32) -> f32 {
        (self.start + (y - EDGE) / self.scale).clamp(self.start, self.end)
    }
    pub fn max_zoom(&self) -> f32 {
        MAX_SCALE / self.fit
    }
}

pub fn day_layout_for(day: &Day, timeline: &api::Timeline, zoom: f32, height: f32) -> DayLayout {
    let mut blocks: Vec<_> = day
        .cards
        .iter()
        .enumerate()
        .filter(|(_, c)| active_card(day, c))
        .map(|(i, c)| Block::new(Item::Card(i), &c.start, &c.end))
        .chain(
            timeline
                .spans
                .iter()
                .enumerate()
                .filter(|(_, s)| s.kind == "raw" && !s.idle)
                .map(|(i, s)| Block::new(Item::Span(i), &s.start, &s.end)),
        )
        .collect();
    // The day and timeline are fetched separately. A stale preview must
    // never paint over a card that finished between the two requests.
    let covered: Vec<_> = day
        .cards
        .iter()
        .map(|c| (offset_minutes(&c.start), offset_minutes(&c.end)))
        .collect();
    blocks.retain(|b| {
        !matches!(b.item, Item::Span(_))
            || !covered
                .iter()
                .any(|&(from, to)| from < b.end && (to > b.start || to < from))
    });
    blocks.sort_by(|a, b| a.start.total_cmp(&b.start));
    let mut cursor = 0_f32;
    blocks.retain_mut(|b| {
        b.start = b.start.max(cursor);
        cursor = cursor.max(b.end);
        b.weight = b.len();
        b.len() > 0.
    });
    let mut start = blocks.first().map_or(1440.0, |b| b.start);
    let mut end = blocks.iter().map(|b| b.end).fold(0.0, f32::max);
    for event in &timeline.events {
        let m = offset_minutes(&event.at);
        start = start.min(m);
        end = end.max(m);
    }
    start = start.min(end);
    let range = (end - start).max(1.);
    let fit = ((height - 2. * EDGE).max(1.) / range).min(2.5_f32.max(MIN_BLOCK_HEIGHT / range));
    let scale = (fit * zoom.max(1.)).min(MAX_SCALE);
    let candidates = grouping::visible(day, timeline, blocks, scale, zoom);
    let mut blocks = grouping::compact(candidates, timeline, scale);
    for b in &mut blocks {
        b.top = EDGE + (b.start - start) * scale;
        b.bottom = EDGE + (b.end - start) * scale;
    }
    DayLayout {
        start,
        end,
        blocks,
        fit,
        scale,
    }
}

fn zoom_at(s: &mut AppState, factor: f32, pointer: f32, scroll: f32, tx: &mut Tx) {
    let Some(snap) = &s.snapshot else {
        return;
    };
    let height = s.day_viewport[1];
    let before = day_layout_for(&snap.day, &snap.timeline, s.zoom, height);
    let zoom = (s.zoom * factor).clamp(1.0, before.max_zoom());
    if zoom == s.zoom {
        return;
    }
    let minute = before.minute_at(scroll + pointer);
    let after = DayLayout {
        scale: before.fit * zoom,
        ..before
    };
    let y = (after.y_at(minute) - pointer).clamp(0.0, (after.total() - height).max(0.0));
    s.zoom = zoom;
    tx.scroll_to_instant("day-feed", 0.0, y);
    tx.instant();
}

pub fn activity_feed(s: &AppState, day: &Day, timeline: &api::Timeline, p: &Palette) -> El {
    let [width, height] = s.day_viewport;
    let layout = day_layout_for(day, timeline, s.zoom, height);
    let total_h = layout.total();
    let narrow = width <= 586.0;
    let left = if narrow { 60.0 } else { 74.0 };
    let right = if narrow { 12.0 } else { 20.0 };
    let rail = left - 12.0;
    let now = chrono::Local::now();
    let today = state::current_day().to_string() == day.day;
    let now_y = layout.y_at(offset_minutes(&now.to_rfc3339()));
    let mut cal = el().key("day-calendar").w_full().h(total_h).min_h(total_h);
    let clock = |label: String, y: f32, color: Color| {
        text(label)
            .absolute(if narrow { 2.0 } else { 12.0 }, y - 8.0)
            .font(if narrow { NUM } else { CLOCK })
            .color(color)
    };
    let line = |y: f32, color: Color| {
        el().pin(Some(rail), Some(y), Some(right), None)
            .h(1.0)
            .fill(color)
    };
    let periods = event_periods(&timeline.events);
    let start = layout.start;
    let end = layout.end;
    let mut last_tick = -20.0;
    let step = if layout.scale >= 6. {
        5
    } else if layout.scale >= 2. {
        15
    } else {
        60
    };
    for i in (0..1440).step_by(step) {
        let m = i as f32;
        if m < start || m >= end {
            continue;
        }
        let y = layout.y_at(m);
        if y - last_tick < 17.0
            || (today && (y - now_y).abs() < 17.0)
            || (width <= 451.0 && layout.blocks.iter().any(|b| (b.top - y).abs() < 17.0))
        {
            continue;
        }
        last_tick = y;
        cal = cal.child(line(y, p.line)).child(clock(
            format!("{:02}:{:02}", (i / 60 + 4) % 24, i % 60),
            y,
            p.muted,
        ));
    }
    if !timeline.events.is_empty() {
        cal = cal.child(
            el().absolute(rail, EDGE)
                .w(1.0)
                .h(total_h - 2.0 * EDGE)
                .fill(p.line),
        );
    }
    for period in &periods {
        let top = layout.y_at(period.start);
        let height = (layout.y_at(period.end.unwrap_or(end)) - top).max(1.0);
        let (color, _, _) = event_meta(&period.kind, p);
        cal = cal
            .child(
                el().pin(Some(left), Some(top), Some(right), None)
                    .h(height)
                    .fill(color.alpha(0.05)),
            )
            .child(
                el().absolute(rail - 1.0, top)
                    .w(2.0)
                    .h(height)
                    .fill(color.alpha(0.4)),
            );
    }
    let query = s.day_query.to_lowercase();
    let tokens: Vec<_> = query.split_whitespace().collect();
    let mut last_label = -20.;
    let mut cards = Vec::new();
    for b in &layout.blocks {
        let locked = periods.iter().any(|e| {
            e.kind == "screen_locked" && e.start <= b.start && e.end.unwrap_or(end) >= b.end
        });
        let (start_time, block) = match b.item {
            Item::Card(_) => {
                let card = &day.cards[b.members[0]];
                (&card.start, calendar_card(s, day, b, locked, p))
            }
            Item::Span(i) => {
                let span = &timeline.spans[i];
                (&span.start, calendar_span(s, span, &tokens, p))
            }
        };
        if width <= 451.0 && b.top - last_label >= 17. && (!today || (now_y - b.top).abs() >= 17.0)
        {
            last_label = b.top;
            cal = cal.child(clock(state::hhmm(start_time), b.top, p.muted));
        }
        let placed = block
            .pin(Some(left), Some(b.top), Some(right), None)
            .h((b.bottom - b.top - 2.).max(0.0));
        if matches!(b.item, Item::Card(_)) {
            cards.push(placed);
        } else {
            cal = cal.child(placed);
        }
    }
    for card in cards {
        cal = cal.child(card);
    }
    if today && (!layout.blocks.is_empty() || !timeline.events.is_empty()) {
        cal = cal
            .child(line(now_y, p.red))
            .child(dot(p.red, 7.0).absolute(rail - 3.5, now_y - 3.5))
            .child(clock(now.format("%H:%M").to_string(), now_y, p.red));
    }
    for (i, event) in timeline.events.iter().enumerate() {
        let y = layout.y_at(offset_minutes(&event.at));
        let (color, glyph, label) = event_meta(&event.kind, p);
        cal = cal.child(
            el().key(format!("event-{i}-{}", event.at))
                .absolute(rail - 7.0, y - 7.0)
                .size(14.0, 14.0)
                .radius(7.0)
                .center()
                .fill(p.panel)
                .border(1.0, color.alpha(0.55))
                .child(icon(glyph, 9.0).color(color))
                .help(format!("{} · {}", label, state::hhmm(&event.at))),
        );
    }
    if layout.blocks.is_empty() && timeline.events.is_empty() {
        cal = col()
            .w_full()
            .h_full()
            .center()
            .child(text("За этот день нет данных").font(SMALL).color(p.muted));
    }
    let scroll = s.day_offset.clone();
    let observed = scroll.clone();
    let wheel = scroll.clone();
    col()
        .key("day-feed")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .scroll_margin(10.0)
        .child(cal)
        .on_layout(|s: &mut AppState, [_, _, w, h]| s.day_viewport = [w, h])
        .on_scroll_offset(move |pos| observed.set(pos.offset[1]))
        .on_wheel(move |s: &mut AppState, event, tx| {
            if !event.mods.cmd {
                return false;
            }
            zoom_at(
                s,
                (-event.dy * 0.006).clamp(-0.18, 0.18).exp(),
                event.y,
                wheel.get(),
                tx,
            );
            true
        })
        .on_magnify(move |s: &mut AppState, event, tx| {
            zoom_at(s, 1.0 + event.delta, event.y, scroll.get(), tx);
            true
        })
}

pub(super) fn group_sources(s: &AppState, card: &Card, p: &Palette) -> Option<El> {
    let snap = s.snapshot.as_ref()?;
    let day = &snap.day;
    let layout = day_layout_for(day, &snap.timeline, s.zoom, s.day_viewport[1]);
    let group = layout
        .blocks
        .iter()
        .find(|b| b.members.len() > 1 && b.members.iter().any(|&i| day.cards[i].id == card.id))?;
    let Item::Card(i) = group.item else {
        return None;
    };
    let main = &day.cards[i];
    let title = grouping::title(day, group, main);
    let mut list = col()
        .gap(4.)
        .child(text(title).font(SMALL).color(p.text).wrap());
    for &i in &group.members {
        let c = &day.cards[i];
        let id = c.id.clone();
        let label = if c.display_category() != main.display_category() {
            "↪ "
        } else {
            ""
        };
        list = list.child(
            text(format!(
                "{}  {label}{}",
                state::hhmm(&c.start),
                c.display_title()
            ))
            .font(SMALL)
            .color(if c.id == card.id { p.text } else { p.muted })
            .w_full()
            .truncate()
            .py(3.)
            .hover_fill(p.panel2)
            .help(format!(
                "{}–{} · {}",
                state::hhmm(&c.start),
                state::hhmm(&c.end),
                c.display_title()
            ))
            .on_press(move |s: &mut AppState| s.select_card(&id)),
        );
    }
    Some(list)
}

pub fn matches_day(s: &AppState, day: &Day, card: &Card) -> bool {
    if let Some(category) = s.day_category.as_deref() {
        if category != card.display_category() {
            return false;
        }
        if let Some(snap) = &s.snapshot {
            let start = offset_minutes(&card.start);
            let end = start + minutes_between(&card.start, &card.end) as f32;
            if event_periods(&snap.timeline.events).iter().any(|e| {
                e.kind == "screen_locked" && e.start <= start && e.end.unwrap_or(1440.0) >= end
            }) {
                return false;
            }
        }
    }
    if s.day_query.trim().is_empty() {
        return true;
    }
    let haystack = format!(
        "{} {} {} {} {} {} {} {} {}",
        card.display_title(),
        state::hhmm(&card.start),
        state::hhmm(&card.end),
        card.apps.primary.as_deref().unwrap_or_default(),
        card.apps.secondary.as_deref().unwrap_or_default(),
        category_name(Some(day), card.display_category()),
        card.summary,
        card.detailed_summary,
        card.facts.join(" ")
    )
    .to_lowercase();
    s.day_query
        .to_lowercase()
        .split_whitespace()
        .all(|t| haystack.contains(t))
}

fn calendar_card(s: &AppState, day: &Day, block: &Block, locked: bool, p: &Palette) -> El {
    let h = block.bottom - block.top;
    let members = || block.members.iter().map(|&i| &day.cards[i]);
    let active = members().find(|c| Some(&c.id) == s.selected_card.as_ref());
    let Item::Card(i) = block.item else {
        unreachable!()
    };
    let card = &day.cards[i];
    let target = if matches_day(s, day, card) {
        card
    } else {
        members().find(|c| matches_day(s, day, c)).unwrap_or(card)
    };
    let first = members().next().unwrap();
    let last = members().next_back().unwrap();
    let id = target.id.clone();
    let active = active.is_some();
    let selected = members().any(|c| s.multi_selected.contains(&c.id));
    let category = card.display_category();
    let color = category_color(Some(day), category, p);
    let name = category_name(Some(day), category);
    let title = grouping::title(day, block, card);
    let times = format!("{}–{}", state::hhmm(&first.start), state::hhmm(&last.end));
    let duration = if block.len() < 1. {
        "< 1 мин".into()
    } else {
        human_minutes(block.len().round() as u32)
    };
    let app = card.apps.primary.as_deref().unwrap_or_default();
    let matches = members().any(|c| matches_day(s, day, c));
    let narrow = s.day_viewport[0] <= 586.0;
    let mut header = row()
        .w_full()
        .gap(if narrow { 6.0 } else { 8.0 })
        .center_y()
        .child(
            text(&title)
                .font(TextStyle::new(if narrow { 13.0 } else { 14.0 }, 550.0))
                .color(p.text)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        );
    if locked || members().any(|c| c.user_locked) {
        header = header.child(icon(&ICON_LOCK, 13.0).color(p.muted));
    }
    header = header.child(text(&duration).font(CLOCK).color(p.muted));
    let body = col()
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .justify_center()
        .px(if narrow { 10.0 } else { 13.0 })
        .gap(2.0)
        .child(header);
    let wash = if active || selected {
        0.20
    } else if p.bg.luminance() < 0.5 {
        0.16
    } else {
        0.10
    };
    let stroke = if selected {
        p.text
    } else if active {
        color.mix(p.text, 0.15)
    } else {
        p.bg.mix(color, 0.2)
    };
    let minute = minutes_of_day(&first.start);
    let zoom_factor = (s.day_viewport[1] * 0.8 / h.max(1.)).max(1.3);
    let block = el()
        .key(format!("card-{id}"))
        .radius(R_SM)
        .clip_rounded(R_SM)
        .help(format!("{times} · {title} · {app} · {name} · {duration}"))
        .fill(p.bg.mix(color, if matches { wash } else { wash * 0.32 }))
        .border(
            if active || selected { 2.0 } else { 1.0 },
            if matches {
                stroke
            } else {
                p.bg.mix(stroke, 0.32)
            },
        )
        .hover_fill(p.bg.mix(color, 0.18))
        .hover_group()
        .press_scale(0.997)
        .on_press_tx(move |s: &mut AppState, tx: &mut Tx| {
            let mods = tx.mods();
            s.click_card(&id, mods.shift, mods.cmd);
        })
        .on_double_press(move |s: &mut AppState| {
            s.set_zoom(s.zoom * zoom_factor);
            s.jump_to_minute(minute);
        });
    block.child(
        row()
            .group_opacity(if matches { 1.0 } else { 0.32 }, 1.0)
            .w_full()
            .h_full()
            .min_h(0.0)
            .child(body),
    )
}

fn calendar_span(s: &AppState, span: &Span, tokens: &[&str], p: &Palette) -> El {
    let title = if span.title.trim().is_empty() {
        "Предпросмотр".to_string()
    } else {
        span.title.clone()
    };
    let active = s
        .selected_span
        .as_ref()
        .is_some_and(|x| x.start == span.start && x.end == span.end && x.kind == span.kind);
    let category =
        span.category
            .as_deref()
            .unwrap_or(if span.idle { "idle" } else { "unprocessed" });
    let times = format!("{}–{}", state::hhmm(&span.start), state::hhmm(&span.end));
    let haystack = format!(
        "{} {} {} {} {}",
        title,
        times,
        category,
        span.app.as_deref().unwrap_or_default(),
        span.window.as_deref().unwrap_or_default()
    )
    .to_lowercase();
    let matches = s.day_category.as_deref().is_none_or(|c| c == category)
        && tokens.iter().all(|t| haystack.contains(*t));
    let duration = human_minutes(minutes_between(&span.start, &span.end) as u32);
    let selected = span.clone();
    let frame = el()
        .key(format!("span-{}-{}", span.start, span.kind))
        .radius(R_SM)
        .clip_rounded(R_SM)
        .fill(if active { p.panel2 } else { Color::TRANSPARENT })
        .border(1.0, if active { p.muted } else { p.line })
        .border_dash(3.0, 3.0)
        .hover_fill(p.panel)
        .help(format!("{title} · {times} · {duration}"))
        .on_press(move |s: &mut AppState| s.select_span(&selected))
        .hover_group();
    frame.child(
        row()
            .group_opacity(if matches { 1.0 } else { 0.32 }, 1.0)
            .w_full()
            .h_full()
            .min_h(0.0)
            .px(10.0)
            .gap(6.0)
            .center_y()
            .child(dot(p.faint, 4.0))
            .child(
                text(title)
                    .font(SMALL)
                    .color(p.muted)
                    .grow(1.0)
                    .min_w(0.0)
                    .truncate(),
            )
            .child(text(duration).font(CLOCK).color(p.muted)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(start: u32, end: u32, title: &str) -> Card {
        use chrono::TimeZone;
        let at = |min| {
            chrono::Local
                .with_ymd_and_hms(2026, 12, 3, min / 60, min % 60, 0)
                .unwrap()
                .to_rfc3339()
        };
        Card {
            start: at(start),
            end: at(end),
            title: title.into(),
            ..Card::default()
        }
    }

    #[test]
    fn branches_reveal_independently_without_moving_time() {
        let mut day = Day {
            cards: vec![
                card(540, 550, "Макет"),
                card(550, 560, "Вёрстка"),
                card(600, 620, "Анализ"),
                card(620, 640, "Тесты"),
            ],
            ..Day::default()
        };
        for c in &mut day.cards {
            c.subcategory = Some("Разработка Timetrace".into());
        }
        let timeline = api::Timeline::default();
        for (z, count) in [(1., 2), (1.5, 3), (3., 4)] {
            let layout = day_layout_for(&day, &timeline, z, 190.);
            assert_eq!(layout.blocks.len(), count);
            assert_eq!(
                layout
                    .blocks
                    .iter()
                    .flat_map(|b| b.members.iter().copied())
                    .collect::<Vec<_>>(),
                [0, 1, 2, 3]
            );
            assert_eq!(layout.y_at(360.) - layout.y_at(300.), 90. * z);
        }
    }

    #[test]
    fn brief_switch_stays_inside_but_sustained_switch_survives_slicing() {
        for slices in [1, 7] {
            let mut day = Day::default();
            day.cards.push(card(540, 570, "Календарь Timetrace"));
            for i in 0..slices {
                let mut game = card(570 + i * 3, 573 + i * 3, "Игра");
                game.category = "distraction".into();
                day.cards.push(game);
            }
            day.cards
                .push(card(570 + slices * 3, 630, "Календарь Timetrace"));
            for z in [1., 3.] {
                let layout = day_layout_for(&day, &api::Timeline::default(), z, 620.);
                if slices == 1 {
                    assert_eq!(layout.blocks.len(), 1);
                    assert_eq!(layout.blocks[0].members, [0, 1, 2]);
                } else {
                    assert_eq!(layout.blocks.first().unwrap().members, [0]);
                    assert_eq!(layout.blocks.last().unwrap().members, [8]);
                }
            }
            let detail = day_layout_for(&day, &api::Timeline::default(), 12., 620.);
            assert_eq!(detail.blocks.len(), day.cards.len());
        }
    }

    #[test]
    fn model_session_expands_into_named_tasks_then_originals() {
        let mut day = Day::default();
        for i in 0..4 {
            let mut c = card(540 + i * 15, 555 + i * 15, "Исходник");
            c.id = i.to_string();
            day.cards.push(c);
        }
        for (i, name) in ["Макет", "Вёрстка"].iter().enumerate() {
            day.groups.push(api::CalendarGroup {
                ids: vec![(2 * i).to_string(), (2 * i + 1).to_string()],
                task: name.to_string(),
                session: "Календарь".into(),
            });
        }
        let titles = |zoom| {
            day_layout_for(&day, &api::Timeline::default(), zoom, 620.)
                .blocks
                .iter()
                .map(|b| grouping::title(&day, b, &day.cards[b.members[0]]))
                .collect::<Vec<_>>()
        };
        assert_eq!(titles(1.), ["Календарь"]);
        assert_eq!(titles(1.5), ["Макет", "Вёрстка"]);
        assert_eq!(titles(4.5), ["Исходник"; 4]);
    }

    #[test]
    fn no_idle_gaps_or_stale_previews_over_cards() {
        let mut day = Day {
            cards: vec![
                card(540, 570, "A"),
                card(565, 580, "B"),
                card(580, 620, "Idle"),
            ],
            ..Default::default()
        };
        day.cards[2].category = "idle".into();
        let mut timeline = api::Timeline::default();
        for kind in ["gap", "raw"] {
            timeline.spans.push(Span {
                kind: kind.into(),
                start: day.cards[0].start.clone(),
                end: day.cards[2].end.clone(),
                ..Default::default()
            });
        }
        for zoom in [1., 1.5, 3., 4.5] {
            let layout = day_layout_for(&day, &timeline, zoom, 620.);
            assert!(layout.blocks.windows(2).all(|p| p[0].bottom <= p[1].top));
            assert_eq!(
                layout
                    .blocks
                    .iter()
                    .flat_map(|b| b.members.clone())
                    .collect::<Vec<_>>(),
                [0, 1]
            );
            assert!(
                layout
                    .blocks
                    .iter()
                    .all(|b| matches!(b.item, Item::Card(_)))
            );
        }
    }

    #[test]
    fn overview_preserves_source_slices_and_category_changes() {
        let mut day = Day {
            cards: vec![
                card(540, 555, "A"),
                card(556, 570, "A"),
                card(570, 585, "A"),
            ],
            ..Day::default()
        };
        day.cards[2].user_category = Some("personal".into());
        let timeline = api::Timeline::default();
        let overview = day_layout_for(&day, &timeline, 1.0, 620.0);
        assert_eq!(overview.blocks.len(), 2);
        assert_eq!(overview.blocks[0].members, [0, 1]);
        let detail = day_layout_for(&day, &timeline, 2.0, 620.0);
        assert_eq!(detail.blocks.len(), 3);
        assert_eq!(detail.blocks[1].members, [1]);
    }

    #[test]
    fn fragments_merge_without_stretching_the_day() {
        let day = Day {
            cards: vec![
                card(540, 541, "A"),
                card(541, 571, "B"),
                card(571, 572, "C"),
            ],
            ..Day::default()
        };
        let timeline = api::Timeline::default();
        let layout = day_layout_for(&day, &timeline, 4.5, 500.);
        assert_eq!(layout.blocks.len(), 1);
        assert_eq!(layout.blocks[0].members, [0, 1, 2]);
        assert_eq!(layout.total(), 2. * EDGE + 32. * layout.scale);
        let detail = day_layout_for(&day, &timeline, layout.max_zoom(), 500.);
        assert_eq!(detail.blocks.len(), 3);
    }

    #[test]
    fn short_records_and_gaps_share_the_event_ruler() {
        let day = Day {
            cards: vec![card(540, 541, "A"), card(600, 680, "B")],
            ..Day::default()
        };
        let layout = day_layout_for(&day, &api::Timeline::default(), 1.0, 500.0);
        assert!(layout.total() <= 500.01);
        assert_eq!(layout.blocks.len(), 1);
        assert_eq!(layout.blocks[0].members, [1]);
        let layout = day_layout_for(&day, &api::Timeline::default(), layout.max_zoom(), 500.);
        assert_eq!(layout.blocks.len(), 2);
        for b in &layout.blocks {
            assert!(b.bottom - b.top >= MIN_BLOCK_HEIGHT);
            assert_eq!(layout.y_at(b.start), b.top);
            assert_eq!(layout.y_at(b.end), b.bottom);
            let mid = (b.start + b.end) * 0.5;
            assert!((layout.minute_at(layout.y_at(mid)) - mid).abs() < 0.001);
        }
    }
}
