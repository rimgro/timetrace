use super::*;

pub(super) fn page_stack(key: &'static str, width: f32, content: El) -> El {
    col()
        .key(key)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .items_center()
        .child(content.w_full().max_w(width))
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .scroll_margin(12.0)
}

pub(super) fn page_card(p: &Palette) -> El {
    col()
        .padding(20.0)
        .gap(12.0)
        .radius(R_LG)
        .fill(p.panel)
        .border(1.0, p.line)
}

pub(super) fn page_title(title: &str, p: &Palette) -> El {
    text(title).font(TextStyle::new(16.0, 600.0)).color(p.text)
}

pub(super) fn week_meter(value: u32, max: u32, color: Color, p: &Palette) -> El {
    el().grow(1.0)
        .min_w(0.0)
        .h(6.0)
        .radius(3.0)
        .fill(p.panel2)
        .child(
            el().w_frac(value as f32 / max.max(1) as f32)
                .h(6.0)
                .radius(3.0)
                .fill(color),
        )
}

pub(super) fn week_view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let p = palette(s);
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
    let cards: u32 = dash.days.iter().map(|d| d.cards).sum();
    let mut bars = row().w_full().gap(4.0);
    for day in &dash.days {
        let selected = day.day == snap.day.day;
        let h = (112.0 * day.active_minutes as f32 / max as f32).max(if day.active_minutes > 0 {
            4.0
        } else {
            0.0
        });
        let date = day.day.clone();
        let weekday = chrono::NaiveDate::parse_from_str(&date, "%Y-%m-%d")
            .map(|d| state::weekday_short(d.weekday()).to_string())
            .unwrap_or_else(|_| date.clone());
        bars = bars.child(
            col()
                .w(0.0)
                .grow(1.0)
                .min_w(0.0)
                .items_center()
                .gap(8.0)
                .py(8.0)
                .radius(R_MD)
                .fill(if selected {
                    p.panel2
                } else {
                    Color::TRANSPARENT
                })
                .border(
                    1.0,
                    if selected {
                        p.accent.alpha(0.7)
                    } else {
                        Color::TRANSPARENT
                    },
                )
                .hover_fill(p.panel2)
                .help(format!(
                    "{} · {} · отвлечения {} · карточек: {}",
                    state::day_short(&date),
                    human_minutes(day.active_minutes),
                    human_minutes(day.distraction_minutes),
                    day.cards
                ))
                .on_press(move |s: &mut AppState| {
                    s.screen = Screen::Day;
                    s.open_day(date.clone());
                })
                .child(
                    text(if day.active_minutes < 60 {
                        human_minutes(day.active_minutes)
                    } else {
                        format!(
                            "{} ч {:02}",
                            day.active_minutes / 60,
                            day.active_minutes % 60
                        )
                    })
                    .font(NUM)
                    .color(p.muted),
                )
                .child(
                    col()
                        .w(34.0)
                        .h(112.0)
                        .justify_end()
                        .radius(R_SM)
                        .fill(p.panel2)
                        .child(el().w_full().h(h).radius(R_SM).fill(if selected {
                            p.accent
                        } else {
                            p.muted.alpha(0.4)
                        })),
                )
                .child(
                    text(weekday)
                        .font(SMALL)
                        .color(if selected { p.text } else { p.muted }),
                ),
        );
    }
    let chart = page_card(&p)
        .padding(16.0)
        .child(text("Дни").font(H3).color(p.text))
        .child(bars);
    let wide = cx.window_size().0 - s.rail_w >= 920.0;
    let pair = |left: El, right: El, weight: f32| {
        if wide {
            row()
                .w_full()
                .gap(16.0)
                .items_stretch()
                .child(left.w(0.0).min_w(0.0).grow(weight))
                .child(right.w(0.0).min_w(0.0).grow(12.0 - weight))
        } else {
            col()
                .w_full()
                .gap(16.0)
                .child(left.w_full())
                .child(right.w_full())
        }
    };
    let summary = row()
        .w_full()
        .flex_wrap()
        .gap(20.0)
        .center_y()
        .child(week_stat("За 7 дней", human_minutes(total), p.text, &p))
        .child(week_stat(
            "Самый долгий фокус",
            human_minutes(dash.longest_focus_minutes),
            p.text,
            &p,
        ))
        .child(week_stat(
            "Переключения",
            dash.switches.to_string(),
            p.text,
            &p,
        ))
        .child(week_stat("Карточки", cards.to_string(), p.text, &p));
    col()
        .key("week-content")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(16.0)
        .child(summary)
        .child(pair(chart, category_totals(&dash.by_category, &p), 7.0))
        .child(pair(app_totals(&dash.by_app, &p), heatmap(dash, &p), 5.0))
        .child(days_list(dash, &snap.day.day, &p))
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .scroll_margin(12.0)
}

pub(super) fn week_stat(label: &str, value: String, color: Color, p: &Palette) -> El {
    col()
        .gap(3.0)
        .grow(1.0)
        .child(text(label).font(SMALL).color(p.muted))
        .child(text(value).font(HERO).color(color))
}

pub(super) fn category_totals(cats: &[api::CategoryTotal], p: &Palette) -> El {
    let mut cats: Vec<_> = cats.iter().collect();
    cats.sort_by_key(|c| std::cmp::Reverse(c.minutes));
    let max = cats.first().map_or(1, |c| c.minutes);
    let total = cats.iter().map(|c| c.minutes).sum::<u32>().max(1);
    let mut block = page_card(p)
        .padding(16.0)
        .child(text("Категории").font(H3).color(p.text));
    if cats.is_empty() {
        block = block.child(text("Нет данных").font(SMALL).color(p.muted));
    }
    for cat in cats {
        let color = category_total_color(cat, p);
        let name = category_total_name(cat);
        block = block.child(
            row()
                .w_full()
                .center_y()
                .gap(10.0)
                .child(dot(color, 8.0))
                .child(
                    text(name.clone())
                        .font(BODY)
                        .color(p.text)
                        .w(96.0)
                        .truncate()
                        .help(name),
                )
                .child(week_meter(cat.minutes, max, color, p))
                .child(text(human_minutes(cat.minutes)).font(NUM).color(p.muted))
                .child(
                    text(format!("{:.0}%", 100.0 * cat.minutes as f32 / total as f32))
                        .font(NUM)
                        .color(p.muted)
                        .w(32.0),
                ),
        );
    }
    block
}

pub(super) fn app_totals(apps: &[api::AppTotal], p: &Palette) -> El {
    let max = apps.iter().map(|app| app.minutes).max().unwrap_or(1);
    let mut block = page_card(p)
        .padding(16.0)
        .child(text("Приложения").font(H3).color(p.text));
    if apps.is_empty() {
        block = block.child(text("Нет данных").font(SMALL).color(p.muted));
    }
    for app in apps {
        block = block.child(
            row()
                .w_full()
                .center_y()
                .gap(12.0)
                .child(
                    text(app.app.clone())
                        .font(BODY)
                        .color(p.text)
                        .w(116.0)
                        .truncate()
                        .help(app.app.clone()),
                )
                .child(week_meter(app.minutes, max, p.text.alpha(0.6), p))
                .child(text(human_minutes(app.minutes)).font(NUM).color(p.muted)),
        );
    }
    block
}

pub(super) fn heatmap(dash: &api::Dashboard, p: &Palette) -> El {
    let max = dash
        .heatmap
        .iter()
        .flatten()
        .copied()
        .max()
        .unwrap_or(1)
        .max(1);
    let mut grid =
        col()
            .w_full()
            .gap(4.0)
            .child(
                row()
                    .w_full()
                    .gap(4.0)
                    .child(el().w(62.0))
                    .children((0..24).map(|h| {
                        el().w(0.0).grow(1.0).center().child(
                            text(if h % 3 == 0 {
                                format!("{h:02}")
                            } else {
                                String::new()
                            })
                            .font(TextStyle::new(10.0, 500.0))
                            .color(p.muted),
                        )
                    })),
            );
    for (i, values) in dash.heatmap.iter().enumerate() {
        let day = dash
            .days
            .get(i)
            .map(|d| state::day_short(&d.day))
            .unwrap_or_default();
        let mut line = row()
            .w_full()
            .gap(4.0)
            .center_y()
            .child(text(day.clone()).font(NUM).color(p.muted).w(62.0));
        for h in 0..24 {
            let value = values.get(h).copied().unwrap_or(0);
            let fill = if value == 0 {
                p.panel2
            } else {
                p.accent.alpha(0.12 + 0.78 * value as f32 / max as f32)
            };
            line = line.child(
                el().w(0.0)
                    .grow(1.0)
                    .h(14.0)
                    .radius(3.0)
                    .fill(fill)
                    .help(format!("{day} {h:02}:00 · {}", human_minutes(value))),
            );
        }
        grid = grid.child(line);
    }
    page_card(p)
        .padding(16.0)
        .child(text("Часы недели").font(H3).color(p.text))
        .child(grid)
        .child(
            row()
                .w_full()
                .justify_end()
                .center_y()
                .gap(8.0)
                .child(text(human_minutes(0)).font(NUM).color(p.muted))
                .child(
                    row()
                        .radius(3.0)
                        .clip_rounded(3.0)
                        .children((0..24).map(|i| {
                            el().w(4.0)
                                .h(6.0)
                                .fill(p.accent.alpha(0.12 + 0.78 * i as f32 / 23.0))
                        })),
                )
                .child(text(human_minutes(max)).font(NUM).color(p.muted)),
        )
}

pub(super) fn days_list(dash: &api::Dashboard, selected: &str, p: &Palette) -> El {
    let mut block = col()
        .w_full()
        .min_w(0.0)
        .padding(14.0)
        .gap(4.0)
        .radius(R_LG)
        .fill(p.panel)
        .border(1.0, p.line)
        .child(text("По дням").font(H3).color(p.text));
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
                    s.screen = Screen::Day;
                    s.open_day(d.clone());
                })
                .child(
                    text(state::day_short(&day.day))
                        .font(SMALL)
                        .color(if is_sel { p.text } else { p.muted })
                        .grow(1.0),
                )
                .child(
                    text(format!(
                        "{}   ·   отвлечения {}   ·   {} карт.",
                        human_minutes(day.active_minutes),
                        human_minutes(day.distraction_minutes),
                        day.cards
                    ))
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

pub(super) fn search_frames(s: &mut AppState) {
    s.query = s.search.text.trim().to_string();
    s.selected_frame = None;
    s.begin(Action::Load);
}

pub(super) fn timeline_view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let p = palette(s);
    let Some(snap) = &s.snapshot else {
        return loading_state(&p);
    };
    let frames = snap.frames.as_deref().unwrap_or(&[]);
    let field = text_input(&s.search, BODY)
        .key("timeline-search")
        .single_line()
        .label("Поиск по тексту экрана")
        .grow(1.0)
        .min_w(0.0)
        .max_w(384.0)
        .h(36.0)
        .align_y(Align::Center)
        .px(10.0)
        .radius(R_MD)
        .fill(p.panel)
        .border(1.0, p.line)
        .color(p.text)
        .placeholder("Поиск по тексту экрана", p.faint)
        .on_edit(|s: &mut AppState| &mut s.search)
        .on_submit(|s: &mut AppState, _| search_frames(s));
    let count = frames.len();
    let word = match (count % 10, count % 100) {
        (_, 11..=14) => "кадров",
        (1, _) => "кадр",
        (2..=4, _) => "кадра",
        _ => "кадров",
    };
    let mut controls = row()
        .w_full()
        .gap(12.0)
        .center_y()
        .child(field)
        .child(button("Найти", &p, true).on_press(search_frames));
    if !s.query.is_empty() {
        controls = controls.child(button("Сбросить", &p, false).on_press(|s: &mut AppState| {
            s.search = TextEdit::new("");
            search_frames(s);
        }));
    }
    controls = controls.child(text(format!("{count} {word}")).font(SMALL).color(p.muted));
    let selected = s
        .selected_frame
        .as_deref()
        .and_then(|id| frames.iter().find(|f| f.id == id))
        .or_else(|| frames.first());
    let mut list = col()
        .key("frame-list")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .radius(R_LG)
        .clip_rounded(R_LG)
        .fill(p.panel)
        .border(1.0, p.line);
    for (i, frame) in frames.iter().enumerate() {
        if i > 0 {
            list = list.child(divider(&p));
        }
        list = list.child(frame_row(
            frame,
            selected.is_some_and(|f| f.id == frame.id),
            &p,
        ));
    }
    let body = if let Some(frame) = selected {
        let width = ((cx.window_size().0 - s.rail_w) * 0.43).clamp(240.0, 380.0);
        row()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(20.0)
            .items_start()
            .child(
                list.scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .scroll_margin(10.0),
            )
            .child(frame_detail(s, frame, width, &p))
    } else if s.query.is_empty() {
        empty_card(
            "Кадров нет",
            "В этот день ещё не было кадров. Проверьте разрешения в настройках.",
            &p,
        )
    } else {
        empty_card(
            "Ничего не найдено",
            "Попробуйте другой запрос или выберите другой день.",
            &p,
        )
    };
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(16.0)
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(text("Поиск по экрану").font(BODY).color(p.text))
                .child(controls),
        )
        .child(body)
}

pub(super) fn frame_row(frame: &api::Frame, active: bool, p: &Palette) -> El {
    let id = frame.id.clone();
    let app = frame.app.as_deref().unwrap_or("Desktop");
    let title = frame
        .window
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .unwrap_or(app);
    let source = match frame.text_source.as_str() {
        "accessibility" => "AX",
        "ocr" => "OCR",
        "mixed" => "AX+OCR",
        _ => "—",
    };
    let preview = frame
        .text
        .as_deref()
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty());
    let mut label = col().grow(1.0).min_w(0.0).gap(2.0).child(
        text(title)
            .font(if active {
                TextStyle::new(13.0, 550.0)
            } else {
                BODY
            })
            .color(p.text)
            .w_full()
            .truncate(),
    );
    if let Some(line) = preview.filter(|line| *line != title) {
        label = label.child(
            text(state::clip(line, 190))
                .font(SMALL)
                .color(p.muted)
                .truncate()
                .w_full(),
        );
    }
    let mut item = row()
        .key(format!("frame-{id}"))
        .w_full()
        .px(12.0)
        .py(10.0)
        .center_y()
        .gap(10.0)
        .fill(if active { p.panel2 } else { p.panel })
        .hover_fill(p.panel2)
        .on_press(move |s: &mut AppState| s.select_frame(&id))
        .child(
            col()
                .w(40.0)
                .gap(2.0)
                .child(
                    text(state::hhmm(&frame.captured_at))
                        .font(NUM)
                        .color(if active { p.text } else { p.muted }),
                )
                .child(text(source).font(NUM).color(p.faint)),
        )
        .child(dot(if frame.idle { p.faint } else { p.green }, 5.0))
        .child(label);
    if title != app {
        item = item.child(text(app).max_w(96.0).font(SMALL).color(p.muted).truncate());
    }
    item
}

pub(super) fn frame_detail(s: &AppState, frame: &api::Frame, width: f32, p: &Palette) -> El {
    let time = state::hhmm(&frame.captured_at);
    let app = frame.app.as_deref().unwrap_or("Desktop");
    let mut preview = col()
        .w_full()
        .h((width - 34.0) * 9.0 / 16.0)
        .radius(R_MD)
        .clip_rounded(R_MD)
        .border(1.0, p.line)
        .fill(p.panel2)
        .center()
        .gap(4.0);
    if let Some(img) = frame
        .snapshot_path
        .as_ref()
        .and_then(|path| s.images.get(path))
    {
        preview = preview.pixels_fit(img.pixels(), rune::SurfaceFit::Fill);
    } else {
        preview = preview
            .child(text(time.clone()).font(HERO).color(p.text))
            .child(
                text(app)
                    .font(SMALL)
                    .color(p.muted)
                    .truncate()
                    .max_w(width - 48.0),
            );
        if frame.snapshot_path.is_some() {
            let id = frame.id.clone();
            preview = preview.child(
                button("Загрузить скриншот", p, false)
                    .on_press(move |s: &mut AppState| s.select_frame(&id)),
            );
        }
    }
    let meta = [
        time.as_str(),
        app,
        frame.text_source.as_str(),
        frame.device.as_deref().unwrap_or_default(),
    ]
    .into_iter()
    .filter(|v| !v.is_empty())
    .collect::<Vec<_>>()
    .join(" · ");
    let mut details = col().w_full().gap(4.0);
    if let Some(window) = frame.window.as_deref().filter(|w| !w.trim().is_empty()) {
        details = details.child(text(window).font(H3).color(p.text).wrap().w_full());
    }
    details = details.child(text(meta).font(SMALL).color(p.muted).wrap().w_full());
    if let Some(url) = &frame.url {
        details = details.child(text(url.clone()).font(SMALL).color(p.blue).wrap().w_full());
    }
    let body = frame
        .text
        .as_deref()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or("Текст не захвачен");
    page_card(p)
        .key(format!("frame-detail-{}", frame.id))
        .w(width)
        .h_full()
        .min_h(0.0)
        .padding(16.0)
        .gap(16.0)
        .child(preview)
        .child(details)
        .child(divider(p))
        .child(text(body).font(BODY).color(p.text).wrap().w_full())
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
}

pub(super) fn relation_style(relation: &str, p: &Palette) -> (Color, &'static str) {
    match relation {
        "supports_intention" => (p.green, "В русле цели"),
        "other_work" => (p.blue, "Другая работа"),
        "break" => (p.amber, "Перерыв"),
        "possible_distraction" => (p.red, "Похоже на отвлечение"),
        _ => (p.faint, "Пока непонятно"),
    }
}

pub(super) fn focus_view(s: &AppState, _cx: &mut Cx<AppState>) -> El {
    let p = palette(s);
    let Some(snap) = &s.snapshot else {
        return loading_state(&p);
    };
    let focus = snap.focus.as_ref();
    let mut goal = page_card(&p)
        .w_full()
        .child(page_title("Сессия фокуса", &p));
    let mut status = page_card(&p)
        .w_full()
        .child(page_title("Отношение к цели", &p));
    if let Some((f, intent)) = focus.and_then(|f| f.intention.as_ref().map(|intent| (f, intent))) {
        let mut meta = row().w_full().center_y().gap(12.0).flex_wrap();
        if let Some(observed) = &f.observed_at {
            let elapsed = minutes_between(&intent.started_at, observed);
            meta = meta.child(
                text(human_minutes(elapsed as u32))
                    .font(TextStyle::new(28.0, 600.0))
                    .color(p.text),
            );
        }
        meta = meta.child(
            text(format!("Начато в {}", state::hhmm(&intent.started_at)))
                .font(SMALL)
                .color(p.muted),
        );
        if let Some(project) = &intent.project {
            meta = meta.child(ghost_chip(project.clone(), &p));
        }
        goal = goal
            .child(meta)
            .child(
                text(intent.title.clone())
                    .font(H3)
                    .color(p.text)
                    .wrap()
                    .w_full(),
            )
            .child(
                row().child(
                    button("Завершить фокус", &p, false)
                        .on_press(|s: &mut AppState| s.begin(Action::StopFocus)),
                ),
            );
        let (color, label) = relation_style(&f.relation, &p);
        let confidence = f.confidence.clamp(0.0, 1.0);
        status = status
            .child(
                row()
                    .w_full()
                    .center_y()
                    .justify_between()
                    .child(text(label).font(H3).color(color))
                    .child(
                        text(format!("Уверенность: {:.0}%", confidence * 100.0))
                            .font(BODY)
                            .color(p.muted),
                    ),
            )
            .child(
                el().w_full()
                    .h(6.0)
                    .radius(3.0)
                    .fill(p.panel2)
                    .child(el().w_frac(confidence).h(6.0).radius(3.0).fill(color)),
            )
            .child(
                text(f.reason.clone())
                    .font(BODY)
                    .color(p.muted)
                    .wrap()
                    .w_full(),
            );
    } else {
        let title = text_input(&s.intention, BODY)
            .key("intention-title")
            .single_line()
            .label("Цель фокуса")
            .w_full()
            .h(38.0)
            .align_y(Align::Center)
            .px(11.0)
            .radius(R_MD)
            .fill(p.panel)
            .border(1.0, p.line)
            .color(p.text)
            .placeholder("Например: собрать главный экран", p.faint)
            .on_edit(|s: &mut AppState| &mut s.intention)
            .on_submit(|s: &mut AppState, _| start_focus(s));
        let project = text_input(&s.project, BODY)
            .key("intention-project")
            .single_line()
            .label("Проект")
            .w_full()
            .h(38.0)
            .align_y(Align::Center)
            .px(11.0)
            .radius(R_MD)
            .fill(p.panel)
            .border(1.0, p.line)
            .color(p.text)
            .placeholder("Проект (необязательно)", p.faint)
            .on_edit(|s: &mut AppState| &mut s.project)
            .on_submit(|s: &mut AppState, _| start_focus(s));
        goal = goal
            .child(text("Цель фокуса").font(BODY).color(p.text))
            .child(title)
            .child(project)
            .child(
                row()
                    .gap(10.0)
                    .center_y()
                    .child(button("Начать фокус", &p, true).on_press(start_focus))
                    .child(text("Enter").font(NUM).color(p.faint)),
            );
        status = status.child(
            text("Начните фокус, чтобы видеть, совпадает ли экран с целью.")
                .font(BODY)
                .color(p.muted)
                .wrap()
                .w_full(),
        );
    }
    if let Some(current) = focus.and_then(|f| f.current.as_ref()) {
        let category = current.display_category();
        status = status
            .child(divider(&p))
            .child(text("Текущий блок").font(H3).color(p.text))
            .child(
                text(current.display_title())
                    .font(BODY)
                    .color(p.text)
                    .wrap()
                    .w_full(),
            )
            .child(
                row()
                    .w_full()
                    .gap(10.0)
                    .center_y()
                    .flex_wrap()
                    .child(
                        text(format!(
                            "{}–{}",
                            state::hhmm(&current.start),
                            state::hhmm(&current.end)
                        ))
                        .font(SMALL)
                        .color(p.muted),
                    )
                    .child(
                        text(human_minutes(current.active_minutes))
                            .font(SMALL)
                            .color(p.muted),
                    )
                    .child(dot(category_color(Some(&snap.day), category, &p), 8.0))
                    .child(
                        text(category_name(Some(&snap.day), category))
                            .font(SMALL)
                            .color(p.muted),
                    ),
            )
            .child(
                text(current.summary.clone())
                    .font(BODY)
                    .color(p.muted)
                    .wrap()
                    .w_full(),
            );
    }
    let mut content = col().gap(20.0).child(goal).child(status);
    if let Some(f) = focus.filter(|f| !f.recent.is_empty()) {
        let mut recent = page_card(&p)
            .w_full()
            .child(page_title("Недавние блоки", &p));
        for (i, span) in f.recent.iter().enumerate() {
            if i > 0 {
                recent = recent.child(divider(&p));
            }
            let category = span.category.as_deref().unwrap_or("");
            recent = recent.child(
                row()
                    .w_full()
                    .center_y()
                    .gap(12.0)
                    .child(
                        text(format!(
                            "{}–{}",
                            state::hhmm(&span.start),
                            state::hhmm(&span.end)
                        ))
                        .font(NUM)
                        .color(p.muted)
                        .w(86.0),
                    )
                    .child(dot(category_color(Some(&snap.day), category, &p), 8.0))
                    .child(
                        text(span.title.clone())
                            .font(BODY)
                            .color(p.text)
                            .grow(1.0)
                            .min_w(0.0)
                            .truncate(),
                    )
                    .child(
                        text(category_name(Some(&snap.day), category))
                            .font(SMALL)
                            .color(p.muted)
                            .max_w(112.0)
                            .truncate(),
                    )
                    .child(text(human_minutes(span.minutes)).font(NUM).color(p.muted)),
            );
        }
        content = content.child(recent);
    }
    page_stack("focus-content", 768.0, content)
}

pub(super) fn start_focus(s: &mut AppState) {
    let title = s.intention.text.trim().to_string();
    if title.is_empty() {
        return;
    }
    let project = s.project.text.trim().to_string();
    s.begin(Action::StartFocus { title, project });
}

// ------------------------------------------------------------- meetings view

pub(super) fn meetings_view(s: &AppState, _cx: &mut Cx<AppState>) -> El {
    let p = palette(s);
    let Some(snap) = &s.snapshot else {
        return loading_state(&p);
    };
    let meetings = snap.meetings.as_deref().unwrap_or(&[]);
    let mut content = col().gap(20.0).child(
        row()
            .w_full()
            .center_y()
            .justify_between()
            .child(
                text("Звук не записывается, транскрипта нет.")
                    .font(SMALL)
                    .color(p.muted),
            )
            .child(button("Повторить поиск", &p, false).on_press(|s: &mut AppState| s.refresh())),
    );
    if meetings.is_empty() {
        content = content.child(empty_card("Встреч не найдено","Ищем окна Zoom, Meet, Teams, FaceTime, Webex и похожих приложений. Если встреча была, проверьте, что запись шла в это время.",&p));
    }
    for meeting in meetings {
        let id = meeting.id.clone();
        let active = s.meeting_id.as_deref() == Some(id.as_str());
        let mut card = page_card(&p)
            .key(format!("meeting-{id}"))
            .w_full()
            .child(
                row()
                    .w_full()
                    .items_start()
                    .gap(12.0)
                    .child(page_title(&meeting.title, &p).min_w(0.0).grow(1.0).wrap())
                    .child(ghost_chip(meeting.app.clone(), &p)),
            )
            .child(
                row()
                    .w_full()
                    .gap(12.0)
                    .center_y()
                    .child(
                        text(format!(
                            "{}–{}",
                            state::hhmm(&meeting.start),
                            state::hhmm(&meeting.end)
                        ))
                        .font(BODY)
                        .color(p.muted),
                    )
                    .child(
                        text(human_minutes(
                            minutes_between(&meeting.start, &meeting.end) as u32
                        ))
                        .font(BODY)
                        .color(p.muted),
                    )
                    .child(
                        text(if meeting.note.trim().is_empty() {
                            "Без заметки"
                        } else {
                            "Заметка есть"
                        })
                        .font(SMALL)
                        .color(p.muted),
                    ),
            )
            .child(divider(&p));
        if active {
            card = card
                .child(text("Заметка").font(BODY).color(p.text))
                .child(
                    text_input(&s.meeting_note, BODY)
                        .key(format!("meeting-note-{id}"))
                        .label("Заметка о встрече")
                        .w_full()
                        .h(100.0)
                        .px(11.0)
                        .py(10.0)
                        .radius(R_MD)
                        .fill(p.panel)
                        .border(1.0, p.line)
                        .color(p.text)
                        .placeholder("Решения, договорённости, что сделать дальше…", p.faint)
                        .on_edit(|s: &mut AppState| &mut s.meeting_note),
                )
                .child(row().w_full().justify_end().child(
                    button("Сохранить заметку", &p, true).on_press(move |s: &mut AppState| {
                        let note = s.meeting_note.text.clone();
                        s.begin(Action::SaveMeetingNote {
                            id: id.clone(),
                            note,
                        });
                    }),
                ));
        } else {
            let note = meeting.note.clone();
            let action = if note.is_empty() {
                "Добавить заметку"
            } else {
                "Редактировать заметку"
            };
            if !note.is_empty() {
                card = card.child(text(note.clone()).font(BODY).color(p.muted).w_full().wrap());
            }
            card = card
                .child(
                    row()
                        .w_full()
                        .justify_end()
                        .child(button(action, &p, false)),
                )
                .hover_fill(p.panel2)
                .on_press(move |s: &mut AppState| {
                    s.meeting_id = Some(id.clone());
                    s.meeting_note = TextEdit::new(&note);
                });
        }
        content = content.child(card);
    }
    page_stack("meetings-content", 768.0, content)
}

pub(super) fn settings_view(s: &AppState, _cx: &mut Cx<AppState>) -> El {
    let p = palette(s);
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
        settings_switch(label, desc, on, p, move |s| s.begin(action.clone()))
    };

    let capture_card = settings_card("Запись", &p)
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
        .fill(p.panel)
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
        .fill(p.panel)
        .border(1.0, p.line)
        .color(p.text)
        .placeholder(
            "slava | responses | mock | zen | go | genai | none",
            p.faint,
        )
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
                        "не готова"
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
        .child(text("slava + gpt-5.6-luna: ключ SLAVA_API_KEY. После сохранения перезапусти приложение.").font(SMALL).color(p.muted))
        .child(text("responses: llm.baseUrl и llm.apiKeyEnv в config.json.").font(SMALL).color(p.muted))
        .child(text("go + best-free: напрямую по OPENCODE_GO_API_KEY, без CLI.").font(SMALL).color(p.muted))
        .child(text("zen + best-free: скриншоты и текст через OpenCode CLI.").font(SMALL).color(p.muted))
        .child(text("zen + text-free: только текст. mock: локально.").font(SMALL).color(p.muted))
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
    for app in st.excluded_apps.iter().chain(&st.excluded_url_patterns) {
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
                        .fill(p.panel)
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

    let mut cats = col().w_full().gap(12.0);
    for cat in st.categories.iter() {
        let color = category_color(Some(&snap.day), &cat.id, &p);
        cats = cats.child(
            row()
                .w_full()
                .gap(12.0)
                .center_y()
                .child(dot(color, 10.0))
                .child(
                    text(category_name(Some(&snap.day), &cat.id))
                        .font(BODY)
                        .color(p.text)
                        .help(cat.description.clone()),
                )
                .child(el().grow(1.0))
                .child(text(cat.id.clone()).font(NUM).color(p.muted)),
        );
    }
    let retention_card = settings_card("Хранение", &p)
        .child(text("Папка данных").font(BODY).color(p.text))
        .child(
            text(st.data_dir.clone())
                .font(SMALL)
                .color(p.muted)
                .wrap()
                .w_full(),
        )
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
                .child(
                    button("7 дней", &p, st.media_days == 7).on_press(|s: &mut AppState| {
                        s.begin(Action::SaveSettings(api::SettingsPatch {
                            media_days: Some(7),
                            ..Default::default()
                        }))
                    }),
                )
                .child(
                    button("30 дней", &p, st.media_days == 30).on_press(|s: &mut AppState| {
                        s.begin(Action::SaveSettings(api::SettingsPatch {
                            media_days: Some(30),
                            ..Default::default()
                        }))
                    }),
                )
                .child(
                    button("90 дней", &p, st.media_days == 90).on_press(|s: &mut AppState| {
                        s.begin(Action::SaveSettings(api::SettingsPatch {
                            media_days: Some(90),
                            ..Default::default()
                        }))
                    }),
                )
                .child(
                    button("Очистить сейчас", &p, false)
                        .on_press(|s: &mut AppState| s.begin(Action::Retention)),
                ),
        );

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
                .child(ghost_chip(
                    &timetrace_updater::NIGHTLY
                        .map(|n| format!("Nightly {n}"))
                        .unwrap_or_else(|| "GitHub Releases".into()),
                    &p,
                )),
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
    #[cfg(windows)]
    {
        update_card = update_card.child(pref_toggle(
            "Nightly",
            "Получать свежие сборки из main вместо версионных релизов",
            s.prefs.nightly,
            |prefs| prefs.nightly = !prefs.nightly,
            &p,
        ));
    }
    let mut update_buttons = row()
        .gap(8.0)
        .child(button("Проверить", &p, false).on_press(|s: &mut AppState| s.check_updates()));
    if let Some(release) = &release {
        if s.updates.support.is_supported() {
            update_buttons = update_buttons.child(
                button("Обновить и перезапустить", &p, true)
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
            "Автозагрузка обновлений",
            "При запуске и каждые 6 часов. Установка по кнопке",
            s.prefs.auto_check_updates,
            |prefs| prefs.auto_check_updates = !prefs.auto_check_updates,
            &p,
        ))
        .child(pref_toggle(
            "Предварительные релизы",
            "Показывать -rc и -beta при выключенном Nightly",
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

    let sections = [
        ("Разрешения", permission_card),
        ("Запись", capture_card),
        ("Модель", model_card),
        ("Приватность", privacy_card),
        ("Хранение", retention_card),
        ("Категории", settings_card("Категории", &p).child(cats)),
        ("Окно и трей", behavior_card),
        ("Обновления", update_card),
        ("Пересборка", danger),
    ];
    let mut nav = row().w_full().flex_wrap().gap(6.0);
    let mut form = col().w_full().gap(24.0);
    for (title, section) in sections {
        let key = format!("settings-section-{title}");
        form = form.child(divider(&p)).child(section.key(key.clone()));
        nav = nav.child(
            text(title)
                .font(SMALL)
                .color(p.muted)
                .radius(R_PILL)
                .px(12.0)
                .py(5.0)
                .fill(p.panel2)
                .hover_fill(p.panel3)
                .on_press_tx_any(move |tx| tx.scroll_key_to(key.clone(), 8.0)),
        );
    }
    page_stack(
        "settings-content",
        672.0,
        col().gap(24.0).child(nav).child(form),
    )
}

pub(super) fn settings_card(title: &str, p: &Palette) -> El {
    col().w_full().gap(14.0).child(page_title(title, p))
}

pub(super) fn settings_switch(
    label: &str,
    desc: &str,
    on: bool,
    p: &Palette,
    press: impl Fn(&mut AppState) + 'static,
) -> El {
    row()
        .w_full()
        .gap(16.0)
        .center_y()
        .role("switch")
        .label(label)
        .on_press(press)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(text(label).font(BODY).color(p.text))
                .child(text(desc).font(SMALL).color(p.muted).w_full().wrap()),
        )
        .child(
            el().size(36.0, 20.0)
                .radius(R_PILL)
                .fill(if on { p.accent } else { p.panel3 })
                .child(
                    el().size(16.0, 16.0)
                        .radius(R_PILL)
                        .fill(p.bg)
                        .absolute(if on { 18.0 } else { 2.0 }, 2.0),
                ),
        )
}

pub(super) fn pref_toggle(
    label: &str,
    desc: &str,
    on: bool,
    flip: fn(&mut Prefs),
    p: &Palette,
) -> El {
    settings_switch(label, desc, on, p, move |s| s.set_pref(flip))
}

pub(super) fn permission_row(title: &str, desc: &str, ok: bool, p: &Palette) -> El {
    row()
        .w_full()
        .gap(12.0)
        .center_y()
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(text(title).font(BODY).color(p.text))
                .child(text(desc).font(SMALL).color(p.muted).w_full().wrap()),
        )
        .child(chip(
            if ok { "Выдано" } else { "Нет" },
            if ok { p.green } else { p.red },
            p,
        ))
}
