use super::*;
use chrono::{DateTime, Local};
use std::collections::BTreeSet;

pub(crate) struct AttentionState {
    short_sec: u32,
    return_sec: u32,
    alert: u32,
    ignored: BTreeSet<String>,
    jumps_only: bool,
    visit_limit: usize,
    chain_limit: usize,
}

impl Default for AttentionState {
    fn default() -> Self {
        Self {
            short_sec: 45,
            return_sec: 180,
            alert: 20,
            ignored: BTreeSet::new(),
            jumps_only: false,
            visit_limit: 100,
            chain_limit: 8,
        }
    }
}

struct Visit<'a> {
    at: DateTime<Local>,
    app: &'a str,
    window: &'a str,
    seconds: u32,
    session: usize,
    short: bool,
    back: bool,
}

impl Visit<'_> {
    fn time(&self) -> String {
        self.at.format("%H:%M:%S").to_string()
    }

    fn jump(&self) -> bool {
        self.short || self.back
    }
}

#[derive(Default)]
struct Attention<'a> {
    apps: BTreeSet<&'a str>,
    visits: Vec<Visit<'a>>,
    hours: [u32; 24],
    buckets: [u32; 6],
    median: Option<u32>,
    short_count: usize,
    short_total: u32,
    chains: Vec<usize>,
    clusters: Vec<(usize, usize)>,
}

fn analyze<'a>(frames: &'a [api::Frame], query: &str, cfg: &AttentionState) -> Attention<'a> {
    let mut data = Attention::default();
    let mut samples: Vec<_> = frames
        .iter()
        .filter_map(|f| {
            let at = DateTime::parse_from_rfc3339(&f.captured_at).ok()?;
            Some((at.with_timezone(&Local), f))
        })
        .collect();
    samples.sort_unstable_by_key(|&(at, _)| at);
    let query = query.trim().to_lowercase();
    let mut session = 0;
    let visits = &mut data.visits;

    // Measure against the next raw sample, before excluding apps or searching.
    // As in core/evidence, a capture gap over five minutes breaks continuity.
    for (i, &(at, frame)) in samples.iter().enumerate() {
        let app = frame.app.as_deref().unwrap_or_default().trim();
        if frame.idle || app.is_empty() {
            session += 1;
            continue;
        }
        let window = frame.window.as_deref().unwrap_or_default().trim();
        data.apps.insert(app);
        let delta = samples
            .get(i + 1)
            .map(|(next, _)| next.timestamp() - at.timestamp());
        let gap = delta.is_some_and(|d| d > 300);
        let seconds = if gap {
            0
        } else {
            delta.unwrap_or_default() as u32
        };
        if !cfg.ignored.contains(app)
            && (query.is_empty() || format!("{app} {window}").to_lowercase().contains(&query))
        {
            if let Some(last) = visits
                .last_mut()
                .filter(|v| v.session == session && v.app == app)
            {
                last.seconds += seconds;
            } else {
                visits.push(Visit {
                    at,
                    app,
                    window,
                    seconds,
                    session,
                    short: false,
                    back: false,
                });
            }
        }
        if gap {
            session += 1;
        }
    }

    let mut dwells = Vec::new();
    for i in 1..visits.len() {
        if visits[i - 1].session != visits[i].session {
            continue;
        }
        data.hours[visits[i].at.hour() as usize] += 1;
        let seconds = visits[i - 1].seconds;
        dwells.push(seconds);
        let bucket = match seconds {
            0..=14 => 0,
            15..=45 => 1,
            46..=120 => 2,
            121..=300 => 3,
            301..=900 => 4,
            _ => 5,
        };
        data.buckets[bucket] += 1;
        if seconds <= cfg.short_sec {
            visits[i - 1].short = true;
            data.short_count += 1;
            data.short_total += seconds;
        }
        if i >= 2
            && visits[i - 2].session == visits[i].session
            && visits[i - 2].app == visits[i].app
            && seconds <= cfg.return_sec
        {
            visits[i - 1].back = true;
            data.chains.push(i - 1);
        }
    }
    dwells.sort_unstable();
    data.median = dwells.get(dwells.len() / 2).copied();

    let mut start = 0;
    let mut end = 0;
    while start < visits.len() {
        end = end.max(start);
        while end + 1 < visits.len()
            && visits[end + 1].session == visits[start].session
            && visits[end + 1].at - visits[start].at <= chrono::Duration::minutes(10)
        {
            end += 1;
        }
        if end - start >= 4 {
            data.clusters.push((start, end));
            start = end + 1;
        } else {
            start += 1;
        }
    }
    data
}

fn dwell(sec: u32) -> String {
    match sec {
        0..=59 => format!("{sec} с"),
        60..=3599 if !sec.is_multiple_of(60) => format!("{} мин {} с", sec / 60, sec % 60),
        _ => human_minutes(sec / 60),
    }
}

fn metrics(data: &Attention, cfg: &AttentionState, p: &Palette) -> El {
    let values = [
        ("Переключений", data.hours.iter().sum::<u32>().to_string()),
        ("Пик за час", data.hours.iter().max().unwrap().to_string()),
        (
            "Часов выше порога",
            data.hours
                .iter()
                .filter(|&&n| n > cfg.alert)
                .count()
                .to_string(),
        ),
        ("Коротких визитов", data.short_count.to_string()),
        ("Возвратов A → B → A", data.chains.len().to_string()),
        (
            "Медиана визита",
            data.median.map(dwell).unwrap_or_else(|| "—".into()),
        ),
    ];
    let mut cards = row().w_full().gap(8.0).flex_wrap();
    for (label, value) in values {
        cards = cards.child(
            col()
                .w(112.0)
                .grow(1.0)
                .padding(10.0)
                .gap(5.0)
                .radius(R_MD)
                .fill(p.panel)
                .border(1.0, p.line)
                .child(text(label).font(LABEL).color(p.muted).wrap().w_full())
                .child(text(value).font(TextStyle::new(17.0, 600.0)).color(p.text)),
        );
    }
    cards
}

fn hourly(data: &Attention, cfg: &AttentionState, p: &Palette) -> El {
    let max = cfg.alert.max(*data.hours.iter().max().unwrap()) as f32;
    let mut bars = row().w_full().gap(5.0).items_end();
    for (hour, &n) in data.hours.iter().enumerate() {
        if n == 0 {
            continue;
        }
        let color = if n > cfg.alert { p.red } else { p.muted };
        bars = bars.child(
            col()
                .w(0.0)
                .min_w(0.0)
                .grow(1.0)
                .gap(4.0)
                .center()
                .help(format!("{hour:02}:00 · переключений: {n}"))
                .child(text(n.to_string()).font(NUM).color(p.text))
                .child(
                    el().w_full()
                        .h((110.0 * n as f32 / max).max(3.0))
                        .fill(color.alpha(0.7))
                        .radius(3.0),
                )
                .child(text(format!("{hour:02}")).font(NUM).color(p.muted)),
        );
    }
    let mut card = settings_card("Переключения по часам", p).child(
        text(format!("Порог тревоги: {} в час", cfg.alert))
            .font(SMALL)
            .color(p.muted),
    );
    if data.median.is_none() {
        return card.child(caption_line("Переключений нет.", p));
    }
    let mut threshold = row()
        .absolute(0.0, 130.0 - 110.0 * cfg.alert as f32 / max)
        .w_full()
        .gap(4.0);
    for _ in 0..48 {
        threshold = threshold.child(el().grow(1.0).h(1.0).fill(p.red));
    }
    card = card.child(
        col()
            .h(148.0)
            .w_full()
            .justify_end()
            .child(bars)
            .child(threshold),
    );
    card
}

fn distribution(data: &Attention, p: &Palette) -> El {
    let mut card = settings_card("Лента скачков", p);
    let mut line = row()
        .w_full()
        .h(32.0)
        .center_y()
        .child(divider(p).absolute(0.0, 16.0));
    let mut labels = row().w_full().h(16.0);
    if let Some(first) = data.visits.first() {
        let start = first.at.timestamp() - (first.at.minute() * 60 + first.at.second()) as i64;
        let hours = (data.visits.last().unwrap().at.timestamp() - start) / 3600 + 1;
        let mut previous = start;
        for v in &data.visits {
            let time = v.at.timestamp();
            let color = if v.jump() { p.red } else { p.faint };
            line = line
                .child(el().w_frac((time - previous) as f32 / (hours * 3600) as f32))
                .child(
                    el().size(0.0, 0.0).child(
                        dot(color, 10.0)
                            .absolute(-5.0, -5.0)
                            .border(1.0, p.panel)
                            .help(format!(
                                "{} · {} · {} · {}",
                                v.time(),
                                v.app,
                                v.window,
                                dwell(v.seconds)
                            )),
                    ),
                );
            previous = time;
        }
        for i in 0..hours {
            let hour = (first.at + chrono::Duration::hours(i)).hour();
            labels = labels.child(
                text(format!("{hour:02}"))
                    .font(NUM)
                    .color(p.faint)
                    .w_frac(1.0 / hours as f32),
            );
        }
    }
    card = card.child(line).child(labels).child(divider(p)).child(
        text("Распределение длительности визитов")
            .font(H3)
            .color(p.text),
    );
    let max = (*data.buckets.iter().max().unwrap()).max(1);
    let names = [
        "< 15 с",
        "15–45 с",
        "45 с – 2 мин",
        "2–5 мин",
        "5–15 мин",
        "> 15 мин",
    ];
    for (name, n) in names.into_iter().zip(data.buckets) {
        card = card.child(
            row()
                .w_full()
                .center_y()
                .gap(10.0)
                .child(text(name).font(SMALL).color(p.muted).w(90.0))
                .child(
                    el().grow(1.0).h(7.0).radius(R_SM).fill(p.panel3).child(
                        el().h(7.0)
                            .w_frac(n as f32 / max as f32)
                            .radius(R_SM)
                            .fill(p.muted),
                    ),
                )
                .child(text(n.to_string()).font(NUM).color(p.text).w(36.0)),
        );
    }
    card
}

fn chains(data: &Attention, cfg: &AttentionState, p: &Palette) -> El {
    let mut card = settings_card(&format!("Цепочки A → B → A  ·  {}", data.chains.len()), p);
    if data.chains.is_empty() {
        card = card.child(caption_line("Возвратов в пределах порога не найдено.", p));
    }
    for &i in data.chains.iter().take(cfg.chain_limit) {
        let v = &data.visits[i];
        let app = data.visits[i - 1].app;
        card = card.child(
            col()
                .w_full()
                .gap(2.0)
                .child(
                    text(format!(
                        "{}   {app} → {} ({}) → {app}",
                        v.time(),
                        v.app,
                        dwell(v.seconds)
                    ))
                    .font(BODY)
                    .color(p.text)
                    .wrap()
                    .w_full(),
                )
                .child(
                    text(v.window)
                        .font(SMALL)
                        .color(p.muted)
                        .truncate()
                        .w_full()
                        .help_when_truncated(v.window),
                ),
        );
    }
    if data.chains.len() > cfg.chain_limit {
        card = card.child(
            button("Ещё цепочки", p, false)
                .on_press(|s: &mut AppState| s.attention.chain_limit += 20),
        );
    }
    if !data.clusters.is_empty() {
        card = card.child(divider(p)).child(
            text("Кластеры скачков (≥4 за 10 мин)")
                .font(H3)
                .color(p.text),
        );
        for &(i, j) in &data.clusters {
            let (a, b) = (&data.visits[i], &data.visits[j]);
            card = card.child(caption_line(
                &format!(
                    "{}–{} · переключений: {} · {} → … → {}",
                    a.time(),
                    b.time(),
                    j - i,
                    a.app,
                    b.app
                ),
                p,
            ));
        }
    }
    card.child(divider(p)).child(caption_line(
        &format!(
            "Коротких визитов (≤ {} с): {} · суммарно {}",
            cfg.short_sec,
            data.short_count,
            dwell(data.short_total)
        ),
        p,
    ))
}

fn slider(
    label: &'static str,
    field: fn(&mut AttentionState) -> &mut u32,
    value: u32,
    step: u32,
    max: u32,
    p: &Palette,
) -> El {
    let ratio = (value - step) as f32 / (max - step) as f32;
    let display = if max == 60 {
        value.to_string()
    } else {
        dwell(value)
    };
    col()
        .w_full()
        .gap(3.0)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(6.0)
                .child(
                    text(label)
                        .font(BODY)
                        .color(p.text)
                        .grow(1.0)
                        .min_w(0.0)
                        .wrap(),
                )
                .child(text(display).font(SMALL).color(p.muted)),
        )
        .child(
            el().w_full()
                .h(22.0)
                .px(7.0)
                .center()
                .key(label)
                .label(label)
                .role("slider")
                .on_drag(move |s: &mut AppState, g: &mut Drag, tx: &mut Tx| {
                    tx.instant();
                    let target = field(&mut s.attention);
                    if matches!(g.phase, Phase::Down) {
                        g.data = *target as f32;
                    }
                    if g.cancelled() {
                        *target = g.data as u32;
                    } else {
                        let t = ((g.x - 7.0) / (g.w - 14.0).max(1.0)).clamp(0.0, 1.0);
                        *target = step * (1 + (t * (max / step - 1) as f32).round() as u32);
                    }
                })
                .child(
                    row()
                        .w_full()
                        .h(4.0)
                        .radius(2.0)
                        .fill(p.panel3)
                        .child(el().w_frac(ratio).h(4.0).radius(2.0).fill(p.accent))
                        .child(el().w(0.0).child(dot(p.accent, 14.0).absolute(-7.0, -5.0))),
                ),
        )
}

fn controls(data: &Attention, cfg: &AttentionState, p: &Palette) -> El {
    let mut apps = row().w_full().flex_wrap().gap(5.0);
    for &app in &data.apps {
        let ignored = cfg.ignored.contains(app);
        let name = app.to_string();
        apps = apps.child(
            button(app, p, ignored)
                .radius(R_PILL)
                .max_w(190.0)
                .truncate()
                .on_press(move |s: &mut AppState| {
                    let set = &mut s.attention.ignored;
                    if !set.remove(&name) {
                        set.insert(name.clone());
                    }
                }),
        );
    }
    settings_card("Что считать отвлечением", p)
        .child(slider(
            "Короткий визит до",
            |c| &mut c.short_sec,
            cfg.short_sec,
            15,
            300,
            p,
        ))
        .child(slider(
            "Возврат в то же приложение за",
            |c| &mut c.return_sec,
            cfg.return_sec,
            30,
            600,
            p,
        ))
        .child(slider(
            "Порог переключений за час",
            |c| &mut c.alert,
            cfg.alert,
            5,
            60,
            p,
        ))
        .child(divider(p))
        .child(text("Не считать скачками").font(H3).color(p.text))
        .child(apps)
        .child(caption_line(
            "Выбранные приложения исключены из расчёта.",
            p,
        ))
        .child(divider(p))
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .role("switch")
                .label("Только скачки")
                .on_press(|s: &mut AppState| s.attention.jumps_only = !s.attention.jumps_only)
                .child(
                    text("Показать только скачки в визитах")
                        .font(SMALL)
                        .color(p.text)
                        .grow(1.0)
                        .min_w(0.0)
                        .wrap(),
                )
                .child(
                    el().size(34.0, 20.0)
                        .radius(10.0)
                        .fill(if cfg.jumps_only { p.accent } else { p.panel3 })
                        .child(
                            dot(if cfg.jumps_only { p.bg } else { p.faint }, 16.0)
                                .absolute(if cfg.jumps_only { 16.0 } else { 2.0 }, 2.0),
                        ),
                ),
        )
}

fn visit_list(data: &Attention, cfg: &AttentionState, p: &Palette) -> El {
    let mut card = settings_card("Визиты", p);
    let mut listed = data
        .visits
        .iter()
        .filter(|v| !cfg.jumps_only || v.jump())
        .peekable();
    if listed.peek().is_none() {
        card = card.child(caption_line("Нет визитов по выбранным условиям.", p));
    }
    for v in listed.by_ref().take(cfg.visit_limit) {
        let mut item = row()
            .w_full()
            .gap(10.0)
            .center_y()
            .child(text(v.time()).font(NUM).color(p.muted).w(64.0))
            .child(
                text(format!("{}  ·  {}", v.app, v.window))
                    .font(BODY)
                    .color(p.text)
                    .grow(1.0)
                    .min_w(0.0)
                    .truncate()
                    .help_when_truncated(v.window),
            );
        if v.jump() {
            item = item.child(chip("скачок", p.red, p));
        }
        card = card
            .child(divider(p))
            .child(item.child(text(dwell(v.seconds)).font(SMALL).color(p.muted).w(84.0)));
    }
    if listed.peek().is_some() {
        card = card.child(
            button("Ещё визиты", p, false)
                .on_press(|s: &mut AppState| s.attention.visit_limit += 100),
        );
    }
    card.child(divider(p)).child(caption_line("Визиты короче интервала между кадрами могут быть не видны. Соседние окна одного приложения объединены.",p))
}

pub(super) fn attention_view(s: &AppState, p: &Palette) -> El {
    let Some(frames) = s.snapshot.as_ref().and_then(|snap| snap.frames.as_deref()) else {
        return loading_state(p);
    };
    let cfg = &s.attention;
    let data = analyze(frames, &s.day_query, cfg);
    let mut body = col().w_full().grow(1.0).min_h(0.0).gap(14.0)
        .child(row().w_full().gap(10.0).center_y()
            .child(text("Переключения между окнами и приложениями по кадрам экрана. Карточки журнала здесь не считаются.")
                .font(BODY).color(p.muted).wrap().min_w(0.0).grow(1.0))
            .child(button("К кадрам →",p,false).on_press(|s: &mut AppState| s.go(Screen::Timeline))));
    if frames.len() == 500
        && s.snapshot
            .as_ref()
            .is_some_and(|x| x.timeline.first_at.is_none())
    {
        body = body.child(caption_line(
            "Загружено 500 кадров. Более ранние визиты могли не попасть в расчёт.",
            p,
        ));
    }
    if data.apps.is_empty() {
        return body.child(empty_card(
            "Нет визитов",
            "За этот день нет активных кадров с названием приложения.",
            p,
        ));
    }
    if data.visits.is_empty() {
        body = body
            .child(empty_card(
                "Визиты не найдены",
                "Измените запрос или список исключённых приложений.",
                p,
            ))
            .child(controls(&data, cfg, p));
    } else {
        body = body
            .child(metrics(&data, cfg, p))
            .child(hourly(&data, cfg, p))
            .child(distribution(&data, p))
            .child(
                row()
                    .w_full()
                    .gap(12.0)
                    .flex_wrap()
                    .child(chains(&data, cfg, p).w(305.0).grow(1.0).min_w(0.0))
                    .child(controls(&data, cfg, p).w(305.0).grow(1.0).min_w(0.0)),
            )
            .child(visit_list(&data, cfg, p));
    }
    body.scroll(ScrollSpec {
        stick_bottom: false,
    })
    .scroll_margin(12.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn returns_do_not_cross_capture_gaps() {
        let frame = |minute, app: &str| api::Frame {
            captured_at: format!("2026-12-03T09:{minute:02}:00Z"),
            app: Some(app.into()),
            ..Default::default()
        };
        let frames = [frame(12, "B"), frame(2, "A"), frame(1, "B"), frame(0, "A")];
        let data = analyze(&frames, "", &AttentionState::default());
        assert_eq!(data.chains, [1]);
        assert_eq!(data.hours.iter().sum::<u32>(), 2);
    }
}
