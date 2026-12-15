use super::*;

pub(super) fn visible_spans(timeline: &api::Timeline) -> impl Iterator<Item = &Span> {
    timeline
        .spans
        .iter()
        .filter(|span| span.kind != "card" && minutes_between(&span.start, &span.end) >= 5)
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
const MAX_SCALE: f32 = 5.0;
const CLOCK: TextStyle = TextStyle::new(12.0, 500.0).features("'tnum' 1");

#[derive(Clone, Copy)]
enum Item {
    Card(usize),
    Span(usize),
}

struct Block {
    item: Item,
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

fn gap_min(m: f32) -> f32 {
    if m >= 8.0 {
        20.0
    } else if m > 0.0 {
        2.0
    } else {
        0.0
    }
}

/// Time, event pins and the zoom anchor all use the same piecewise ruler.
pub struct DayLayout {
    points: Vec<(f32, f32)>,
    blocks: Vec<Block>,
    fit: f32,
}

impl DayLayout {
    pub fn total(&self) -> f32 {
        self.points.last().unwrap().1 + EDGE
    }
    pub fn y_at(&self, m: f32) -> f32 {
        self.interpolate(m, false)
    }
    pub fn minute_at(&self, y: f32) -> f32 {
        self.interpolate(y, true)
    }
    pub fn max_zoom(&self) -> f32 {
        MAX_SCALE / self.fit
    }
    fn interpolate(&self, v: f32, inverse: bool) -> f32 {
        let axes = |(m, y)| if inverse { (y, m) } else { (m, y) };
        let i = self.points.partition_point(|&pt| axes(pt).0 < v);
        if i == 0 {
            return axes(self.points[0]).1;
        }
        let (a, b) = axes(self.points[i - 1]);
        if i == self.points.len() {
            return b;
        }
        let (c, d) = axes(self.points[i]);
        b + (v - a) * (d - b) / (c - a)
    }
}

pub fn day_layout_for(day: &Day, timeline: &api::Timeline, zoom: f32, height: f32) -> DayLayout {
    let mut blocks: Vec<_> = day
        .cards
        .iter()
        .enumerate()
        .map(|(i, c)| Block::new(Item::Card(i), &c.start, &c.end))
        .chain(
            timeline
                .spans
                .iter()
                .enumerate()
                .filter(|(_, s)| s.kind != "card" && minutes_between(&s.start, &s.end) >= 5)
                .map(|(i, s)| Block::new(Item::Span(i), &s.start, &s.end)),
        )
        .collect();
    blocks.sort_by(|a, b| a.start.total_cmp(&b.start));
    // The overview folds adjacent slices of the same activity. Zooming in
    // restores every source card, including its original edit and batch ID.
    if zoom <= 1.0 {
        let mut overview: Vec<Block> = Vec::with_capacity(blocks.len());
        for block in blocks {
            if let Some(prev) = overview.last_mut()
                && let (Item::Card(a), Item::Card(b)) = (prev.item, block.item)
                && (0.0..=5.0).contains(&(block.start - prev.end))
            {
                let (left, right) = (&day.cards[a], &day.cards[b]);
                if left.display_title() == right.display_title()
                    && !left.display_title().is_empty()
                    && left.display_category() == right.display_category()
                    && left.apps.primary == right.apps.primary
                    && left.state == right.state
                    && left.user_locked == right.user_locked
                    && !timeline
                        .events
                        .iter()
                        .any(|e| (prev.end..=block.start).contains(&offset_minutes(&e.at)))
                {
                    prev.members.push(b);
                    prev.end = block.end;
                    continue;
                }
            }
            overview.push(block);
        }
        blocks = overview;
    }
    let mut start = blocks.first().map_or(1440.0, |b| b.start);
    let mut end = blocks.iter().map(|b| b.end).fold(0.0, f32::max);
    for event in &timeline.events {
        let m = offset_minutes(&event.at);
        start = start.min(m);
        end = end.max(m);
    }
    start = start.min(end);
    let mut cursor = start;
    let mut gaps = 0.0;
    for b in &blocks {
        gaps += gap_min(b.start - cursor);
        cursor = cursor.max(b.end);
    }
    gaps += gap_min(end - cursor);
    let row_min = ((height - 2.0 * EDGE - gaps) / blocks.len().max(1) as f32)
        .floor()
        .clamp(28.0, 33.0);
    let mut points = Vec::with_capacity(blocks.len() * 2 + 2);
    let mut place = |scale: f32, record: bool| {
        let mut cursor = start;
        let mut y = EDGE;
        if record {
            points.push((cursor, y));
        }
        for b in &mut blocks {
            if b.start > cursor {
                let gap = b.start - cursor;
                y += (gap * scale).max(gap_min(gap));
                cursor = b.start;
                if record {
                    points.push((cursor, y));
                }
            }
            // Keep even overlapping or zero-length records selectable.
            b.top = y;
            y += ((b.end - cursor) * scale).max(row_min);
            cursor = cursor.max(b.end);
            b.bottom = y;
            if record {
                points.push((cursor, y));
            }
        }
        if end > cursor {
            y += ((end - cursor) * scale).max(gap_min(end - cursor));
            if record {
                points.push((end, y));
            }
        }
        y + EDGE
    };
    // Derive the zoom factor from the overview, not the expanded list:
    // otherwise expanding a dense day can decrease pixels per minute.
    let mut lo = 0.2;
    if zoom > 1.0 {
        lo = day_layout_for(day, timeline, 1.0, height).fit;
    } else {
        let mut hi = MAX_SCALE;
        for _ in 0..20 {
            let mid = (lo + hi) * 0.5;
            if place(mid, false) <= height {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lo = lo.min(2.5);
    }
    place((lo * zoom.max(1.0)).min(MAX_SCALE), true);
    DayLayout {
        blocks,
        points,
        fit: lo,
    }
}

fn zoom_at(s: &mut AppState, factor: f32, pointer: f32, scroll: f32, tx: &mut Tx) {
    let Some(snap) = &s.snapshot else {
        return;
    };
    let height = s.day_viewport[1];
    let layout = |zoom| day_layout_for(&snap.day, &snap.timeline, zoom, height);
    let before = layout(s.zoom);
    let zoom = (s.zoom * factor).clamp(1.0, before.max_zoom());
    if zoom == s.zoom {
        return;
    }
    let minute = before.minute_at(scroll + pointer);
    let after = layout(zoom);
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
    let start = layout.points[0].0;
    let end = layout.points.last().unwrap().0;
    let mut last_tick = -20.0;
    for i in 0..24 {
        let m = i as f32 * 60.0;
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
        cal =
            cal.child(line(y, p.line))
                .child(clock(format!("{:02}:00", (i + 4) % 24), y, p.muted));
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
    let mut previous = EDGE;
    for b in &layout.blocks {
        let gap = b.top - previous;
        if gap >= 18.0 {
            let label = periods
                .iter()
                .find(|period| (layout.y_at(period.end.unwrap_or(end)) - b.top).abs() < 1.0)
                .map_or("Без данных", |period| {
                    event_meta(&period.kind, p).2
                });
            cal = cal.child(
                row()
                    .pin(Some(left), Some(previous), Some(right), None)
                    .h(gap - 2.0)
                    .center_y()
                    .gap(6.0)
                    .child(el().grow(1.0).h(1.0).fill(p.line))
                    .child(text(label).font(NUM).color(p.muted))
                    .child(el().grow(1.0).h(1.0).fill(p.line)),
            );
        }
        previous = b.bottom;
        let locked = periods.iter().any(|e| {
            e.kind == "screen_locked" && e.start <= b.start && e.end.unwrap_or(end) >= b.end
        });
        let (start_time, block) = match b.item {
            Item::Card(i) => {
                let card = &day.cards[i];
                (&card.start, calendar_card(s, day, b, locked, p))
            }
            Item::Span(i) => {
                let span = &timeline.spans[i];
                (&span.start, calendar_span(s, span, &tokens, p))
            }
        };
        if width <= 451.0 && (!today || (now_y - b.top).abs() >= 17.0) {
            cal = cal.child(clock(state::hhmm(start_time), b.top, p.muted));
        }
        cal = cal.child(
            block
                .pin(Some(left), Some(b.top), Some(right), None)
                .h(b.bottom - b.top - 4.0),
        );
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
                1.0 + (-event.dy * 0.01).clamp(-0.2, 0.2),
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
    let grouped = block.members.len() > 1;
    let active = members().find(|c| Some(&c.id) == s.selected_card.as_ref());
    let card = active
        .or_else(|| members().find(|c| matches_day(s, day, c)))
        .unwrap_or(&day.cards[block.members[0]]);
    let first = members().next().unwrap();
    let last = members().next_back().unwrap();
    let id = card.id.clone();
    let active = active.is_some();
    let selected = members().any(|c| s.multi_selected.contains(&c.id));
    let category = card.display_category();
    let color = category_color(Some(day), category, p);
    let name = category_name(Some(day), category);
    let title = card.display_title();
    let times = format!("{}–{}", state::hhmm(&first.start), state::hhmm(&last.end));
    let duration = human_minutes(minutes_between(&first.start, &last.end) as u32);
    let app = card.apps.primary.as_deref().unwrap_or_default();
    let matches = members().any(|c| matches_day(s, day, c));
    let narrow = s.day_viewport[0] <= 586.0;
    let mut header = row()
        .w_full()
        .gap(if narrow { 6.0 } else { 8.0 })
        .center_y()
        .child(
            text(title)
                .font(TextStyle::new(if narrow { 13.0 } else { 14.0 }, 550.0))
                .color(p.text)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        );
    if grouped {
        header = header.child(
            text(format!("×{}", block.members.len()))
                .font(NUM)
                .color(p.muted)
                .help("Приблизить и показать отдельные записи"),
        );
    }
    if locked || card.user_locked {
        header = header.child(icon(&ICON_LOCK, 13.0).color(p.muted));
    }
    if h < 50.0 && s.day_viewport[0] > 451.0 {
        header = header.child(text(&times).font(CLOCK).color(p.muted));
    }
    header = header.child(text(&duration).font(CLOCK).color(p.muted));
    let mut body = col()
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .justify_center()
        .px(if narrow { 10.0 } else { 13.0 })
        .gap(2.0)
        .child(header);
    if h >= 50.0 {
        let mut meta = times.clone();
        if !app.is_empty() && app != "—" {
            meta.push_str(" · ");
            meta.push_str(app);
        }
        if locked {
            meta.push_str(" · Экран заблокирован");
        }
        body = body.child(text(meta).font(CLOCK).color(p.muted).truncate().w_full());
    }
    if h >= 78.0 {
        let summary = if card.summary.trim().is_empty() {
            &card.detailed_summary
        } else {
            &card.summary
        };
        body = body.child(text(summary).font(SMALL).color(p.muted).truncate().w_full());
    }
    if h >= 110.0 {
        body = body.child(
            row()
                .center_y()
                .gap(5.0)
                .child(dot(color, 5.0))
                .child(text(&name).font(CLOCK).color(p.muted).truncate()),
        );
    }
    if h >= 150.0
        && let Some(note) = card.distractions.first()
    {
        body = body.child(
            text(format!("Отвлечение · {}", note.title))
                .font(SMALL)
                .color(p.muted)
                .truncate()
                .w_full(),
        );
    }
    let wash = if active || selected {
        0.20
    } else if p.bg.luminance() < 0.5 {
        0.16
    } else {
        0.10
    };
    let draft = card.state == "provisional";
    let stroke = if selected {
        p.text
    } else if active {
        color.mix(p.text, 0.15)
    } else if draft {
        color
    } else {
        p.bg.mix(color, 0.2)
    };
    let minute = minutes_of_day(&card.start);
    let mut block = el()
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
            if grouped {
                s.jump_to_minute(minute);
            }
        })
        .on_double_press(move |s: &mut AppState| {
            s.set_zoom(s.zoom.max(6.0));
            s.jump_to_minute(minute);
        });
    if draft {
        block = block.border_dash(3.0, 3.0);
    }
    block.child(
        row()
            .group_opacity(if matches { 1.0 } else { 0.32 }, 1.0)
            .w_full()
            .h_full()
            .min_h(0.0)
            .child(el().w(3.0).h_full().fill(color))
            .child(body),
    )
}

fn calendar_span(s: &AppState, span: &Span, tokens: &[&str], p: &Palette) -> El {
    let title = if span.kind == "gap" {
        "Нет наблюдений".to_string()
    } else if span.title.trim().is_empty() {
        "Не разобрано".to_string()
    } else {
        format!("Не разобрано · {}", span.title)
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
    el().key(format!("span-{}-{}", span.start, span.kind))
        .radius(R_SM)
        .clip_rounded(R_SM)
        .fill(if active { p.panel2 } else { Color::TRANSPARENT })
        .border(1.0, if active { p.muted } else { p.line })
        .border_dash(3.0, 3.0)
        .hover_fill(p.panel)
        .help(format!("{title} · {times} · {duration}"))
        .on_press(move |s: &mut AppState| s.select_span(&selected))
        .hover_group()
        .child(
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
        let detail = day_layout_for(&day, &timeline, 1.3, 620.0);
        assert_eq!(detail.blocks.len(), 3);
        assert_eq!(detail.blocks[1].members, [1]);
    }

    #[test]
    fn short_records_and_gaps_share_the_event_ruler() {
        let day = Day {
            cards: vec![card(540, 541, "A"), card(600, 680, "B")],
            ..Day::default()
        };
        let layout = day_layout_for(&day, &api::Timeline::default(), 1.0, 500.0);
        assert!(layout.total() <= 500.01);
        for b in &layout.blocks {
            assert!(b.bottom - b.top >= 28.0);
            let mid = (b.start + b.end) * 0.5;
            assert!((layout.minute_at(layout.y_at(mid)) - mid).abs() < 0.001);
        }
    }
}
