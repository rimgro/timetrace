use super::*;

pub(super) fn details_panel(s: &AppState, p: &Palette, key: String, body: El) -> El {
    body.key(key)
        .w(s.aside_w)
        .h_full()
        .min_h(0.0)
        .padding(20.0)
        .fill(p.bg)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .scroll_margin(8.0)
}

pub(super) fn jump_action(minute: f32) -> impl Fn(&mut AppState) {
    move |s| {
        s.day_category = None;
        s.jump_to_minute(minute);
    }
}

pub(super) fn category_action(id: String) -> impl Fn(&mut AppState) {
    move |s| {
        s.day_category = (s.day_category.as_ref() != Some(&id)).then(|| id.clone());
    }
}

pub(super) fn metric(label: &str, value: String, p: &Palette) -> El {
    row()
        .w_full()
        .center_y()
        .justify_between()
        .gap(8.0)
        .child(text(label).font(BODY).color(p.muted))
        .child(text(value).font(BODY).color(p.text))
}

pub(super) fn statistics_panel(s: &AppState, day: &Day, p: &Palette) -> El {
    let snap = s.snapshot.as_ref();
    let timeline = snap.map(|x| &x.timeline);
    let stats = &day.stats;
    let recorded = stats.active_minutes + day.distraction_minutes + stats.idle_minutes;
    let count = day.cards.iter().filter(|c| active_card(day, c)).count()
        + timeline.map_or(0, |t| visible_spans(t).count());
    let noun = match (count % 100, count % 10) {
        (11..=14, _) => "записей",
        (_, 1) => "запись",
        (_, 2..=4) => "записи",
        _ => "записей",
    };
    let mut body = col().gap(20.0).child(
        row()
            .w_full()
            .h(40.0)
            .center_y()
            .justify_between()
            .child(
                text("Сводка дня")
                    .help(state::day_short(&day.day))
                    .font(H3)
                    .color(p.text),
            )
            .child(text(format!("{count} {noun}")).font(SMALL).color(p.faint)),
    );
    let total = stats
        .by_category
        .iter()
        .map(|cat| cat.minutes)
        .sum::<u32>()
        .max(1);
    let mut bar = row().w_full().h(6.0).clip_rounded(3.0);
    let mut legend = col().w_full();
    for cat in &stats.by_category {
        let color = category_color(Some(day), &cat.id, p);
        let name = category_name(Some(day), &cat.id);
        let selected = s.day_category.as_ref() == Some(&cat.id);
        let duration = human_minutes(cat.minutes);
        bar = bar.child(
            el().w_frac(cat.minutes as f32 / total as f32)
                .h(6.0)
                .fill(color)
                .help(format!("{name} · {duration}"))
                .on_press(category_action(cat.id.clone())),
        );
        let mut item = row()
            .w_full()
            .center_y()
            .gap(10.0)
            .padding(8.0)
            .radius(R_SM)
            .fill(if selected {
                p.panel2
            } else {
                Color::TRANSPARENT
            })
            .hover_fill(p.panel2)
            .help(if selected {
                "Снять выделение"
            } else {
                "Выделить в календаре"
            })
            .on_press(category_action(cat.id.clone()))
            .child(dot(color, 8.0))
            .child(
                text(name)
                    .font(BODY)
                    .color(p.text)
                    .grow(1.0)
                    .min_w(0.0)
                    .truncate(),
            );
        if selected {
            item = item.child(text("✓").font(BODY).color(p.text));
        }
        legend = legend.child(item.child(text(duration).font(BODY).color(p.text)));
    }
    if count == 0 && stats.by_category.is_empty() {
        body = body.child(text("За этот день нет записей.").font(BODY).color(p.muted));
    } else {
        body = body.child(
            col()
                .w_full()
                .gap(4.0)
                .child(text("Активное время").font(BODY).color(p.muted))
                .child(
                    text(human_minutes(stats.active_minutes))
                        .font(TextStyle::new(24.0, 600.0).tracking(-0.4))
                        .color(p.text),
                ),
        );
        if !stats.by_category.is_empty() {
            body = body.child(col().w_full().gap(12.0).child(bar).child(legend));
        }
    }
    let mut totals = col().w_full().gap(10.0);
    let mut locked = 0;
    let mut gaps = 0;
    if let Some(t) = timeline {
        gaps = t
            .gaps
            .iter()
            .map(|gap| minutes_between(&gap.start, &gap.end) as u32)
            .sum();
        let mut lock_at = None;
        for event in &t.events {
            match event.kind.as_str() {
                "screen_locked" => {
                    lock_at.get_or_insert(&event.at);
                }
                "screen_unlocked" => {
                    if let Some(start) = lock_at.take() {
                        locked += minutes_between(start, &event.at) as u32;
                    }
                }
                _ => {}
            }
        }
    }
    for (name, minutes) in [
        ("Без активности", stats.idle_minutes),
        ("Экран заблокирован", locked),
        ("Без данных", gaps),
    ] {
        if minutes > 0 {
            totals = totals.child(metric(name, human_minutes(minutes), p));
        }
    }
    totals = totals
        .child(metric(
            "Самый долгий фокус",
            human_minutes(stats.longest_focus_minutes),
            p,
        ))
        .child(metric(
            "Отвлечения",
            human_minutes(day.distraction_minutes),
            p,
        ));
    body = body.child(divider(p)).child(totals);
    if let Some(t) = timeline.filter(|t| !t.events.is_empty()) {
        let mut events = col().w_full();
        for event in &t.events {
            let (color, glyph, label) = event_meta(&event.kind, p);
            events = events.child(
                row()
                    .w_full()
                    .padding(8.0)
                    .gap(10.0)
                    .center_y()
                    .radius(R_SM)
                    .hover_fill(p.panel2)
                    .help(if event.detail.is_empty() {
                        "Показать на шкале времени".into()
                    } else {
                        event.detail.clone()
                    })
                    .on_press(jump_action(minutes_of_day(&event.at)))
                    .child(text(state::hhmm(&event.at)).font(NUM).color(p.muted))
                    .child(icon(glyph, 14.0).color(color))
                    .child(
                        text(label)
                            .font(BODY)
                            .color(p.text)
                            .grow(1.0)
                            .min_w(0.0)
                            .wrap(),
                    )
                    .child(text("↗").font(SMALL).color(p.faint)),
            );
        }
        body = body.child(divider(p)).child(
            col()
                .w_full()
                .gap(8.0)
                .child(text("События").font(H3).color(p.text))
                .child(events),
        );
    }
    let first = timeline
        .and_then(|t| t.first_at.as_deref())
        .or(stats.first_at.as_deref());
    let last = timeline
        .and_then(|t| t.last_at.as_deref())
        .or(stats.last_at.as_deref());
    let range = match (first, last) {
        (Some(a), Some(b)) => format!(
            "{}–{} · {}",
            state::hhmm(a),
            state::hhmm(b),
            human_minutes(recorded)
        ),
        _ => human_minutes(recorded),
    };
    body = body
        .child(divider(p))
        .child(metric("На экране", range, p))
        .child(
            col()
                .w_full()
                .gap(10.0)
                .child(text("По часам").font(H3).color(p.text))
                .child(hour_grid(day, p)),
        );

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
                el().w((s.aside_w - 58.0) / 4.0)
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

    if has_recent {
        body = body.child(
            col()
                .w_full()
                .gap(10.0)
                .child(text("Последние экраны").font(H3).color(p.text))
                .child(recent),
        );
    }
    body = body.child(divider(p)).child(recap_panel(day, p));
    details_panel(s, p, format!("summary-{}", day.day), body)
}

pub(super) fn hour_grid(day: &Day, p: &Palette) -> El {
    let mut cells = row().w_full().gap(2.0);
    for index in 0..24u32 {
        let hour = (index + 4) % 24;
        let mut minutes = 0u32;
        for card in &day.cards {
            let start = offset_minutes(&card.start);
            let end = start + minutes_between(&card.start, &card.end).max(1) as f32;
            let h_start = index as f32 * 60.0;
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
                .on_press(jump_action(hour as f32 * 60.0))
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

pub(super) fn recap_panel(day: &Day, p: &Palette) -> El {
    let has_cards = !day.cards.is_empty();
    let generated = day.recap.is_some();
    let mut block = col().w_full().gap(10.0).child(
        row()
            .w_full()
            .justify_between()
            .center_y()
            .child(text("Итоги дня").font(H3).color(p.text))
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
            for item in recap.done.iter() {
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
            for item in recap.next.iter() {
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
    block
}

pub(super) fn caption_line(value: &str, p: &Palette) -> El {
    text(value).font(SMALL).color(p.faint).wrap().w_full()
}

pub(super) fn section(title: &str, p: &Palette) -> El {
    text(title).font(H3).color(p.text)
}

pub(super) fn block_header(s: &AppState, start: &str, end: &str, minutes: u32, p: &Palette) -> El {
    let mut blocks = Vec::new();
    if let Some(snap) = &s.snapshot {
        for card in snap.day.cards.iter().filter(|c| active_card(&snap.day, c)) {
            blocks.push((offset_minutes(&card.start), Some(&card.id), None));
        }
        for span in visible_spans(&snap.timeline) {
            blocks.push((offset_minutes(&span.start), None, Some(span)));
        }
    }
    blocks.sort_by(|a, b| a.0.total_cmp(&b.0));
    let current = blocks.iter().position(|(_, id, span)| {
        if let Some(id) = id {
            s.selected_card.as_ref() == Some(*id)
        } else {
            span.is_some_and(|x| x.start == start && x.end == end && s.selected_span.is_some())
        }
    });
    let mut nav = row().center_y();
    for (delta, glyph, label) in [
        (-1, &ICON_CHEVRON_LEFT, "Предыдущий блок"),
        (1, &ICON_CHEVRON_RIGHT, "Следующий блок"),
    ] {
        let target = current
            .and_then(|i| i.checked_add_signed(delta))
            .and_then(|i| blocks.get(i));
        let mut button = icon_button(glyph, label, p).fill(Color::TRANSPARENT);
        if let Some((_, id, span)) = target {
            let id = id.cloned();
            let span = span.cloned();
            button = button.on_press(move |s: &mut AppState| {
                if let Some(id) = &id {
                    if let Some(card) = s.card(id) {
                        let minute = minutes_of_day(&card.start);
                        s.click_card(id, false, false);
                        s.jump_to_minute(minute);
                    }
                } else if let Some(span) = &span {
                    s.select_span(span);
                    s.jump_to_minute(minutes_of_day(&span.start));
                }
            });
        } else {
            button = button.disabled(true).opacity(0.35);
        }
        nav = nav.child(button);
    }
    col()
        .w_full()
        .gap(20.0)
        .child(
            row()
                .w_full()
                .h(40.0)
                .center_y()
                .justify_between()
                .child(text("Детали блока").font(H3).color(p.text))
                .child(
                    icon_button(&ICON_CLOSE, "Закрыть", p)
                        .fill(Color::TRANSPARENT)
                        .on_press(AppState::close_inspector),
                ),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    text(format!(
                        "{}–{} · {}",
                        state::hhmm(start),
                        state::hhmm(end),
                        human_minutes(minutes)
                    ))
                    .font(BODY)
                    .color(p.muted)
                    .on_press(jump_action(minutes_of_day(start))),
                )
                .child(nav),
        )
}

pub(super) fn reveal_block(start: &str, p: &Palette) -> El {
    row()
        .w_full()
        .center_y()
        .justify_between()
        .py(6.0)
        .radius(R_SM)
        .hover_fill(p.panel2)
        .on_press(jump_action(minutes_of_day(start)))
        .child(text("Показать на шкале времени").font(BODY).color(p.text))
        .child(text("↗").font(BODY).color(p.muted))
}

pub(super) fn finish_title(s: &mut AppState, save: bool) {
    let Some(id) = s.selected_card.clone() else {
        return;
    };
    let title = s.title_edit.text.trim();
    if save && (title.is_empty() || title.chars().count() > 180) {
        return;
    }
    let title = title.to_owned();
    s.title_edit_for = Some(id.clone());
    if save {
        s.begin(Action::SaveCard {
            id,
            title: Some(title),
            category: None,
            locked: None,
        });
    } else if let Some(card) = s.card(&id) {
        s.title_edit = TextEdit::new(card.display_title());
    }
}

pub(super) fn inspector_title(s: &AppState, card: &Card, p: &Palette) -> El {
    // While editing, detach the draft from poll_landed's snapshot refresh.
    if s.title_edit_for.is_some() {
        return row()
            .w_full()
            .gap(10.0)
            .radius(R_SM)
            .hover_fill(p.panel2)
            .help("Изменить название")
            .on_press_tx(|s: &mut AppState, tx| {
                if let Some(card) = s.selected_card() {
                    tx.select_all_text(format!("inspector-title-{}", card.id));
                    s.title_edit = TextEdit::new(card.display_title());
                    s.title_edit_for = None;
                }
            })
            .child(
                text(if card.display_title().trim().is_empty() {
                    "Название занятия"
                } else {
                    card.display_title()
                })
                .font(TextStyle::new(16.0, 600.0).lh(22.0))
                .color(p.text)
                .grow(1.0)
                .min_w(0.0)
                .wrap(),
            )
            .child(text("✎").font(H3).color(p.muted));
    }
    let title = s.title_edit.text.trim();
    let too_long = title.chars().count() > 180;
    let field = text_input(&s.title_edit, TextStyle::new(14.0, 500.0))
        .key(format!("inspector-title-{}", card.id))
        .autofocus()
        .single_line()
        .w_full()
        .min_w(0.0)
        .h(38.0)
        .align_y(Align::Center)
        .px(10.0)
        .radius(R_SM)
        .fill(p.panel)
        .border(1.0, if too_long { p.red } else { p.line })
        .label("Название карточки")
        .color(p.text)
        .placeholder("Название занятия", p.faint)
        .on_edit(|s: &mut AppState| &mut s.title_edit)
        .on_submit(|s: &mut AppState, _| finish_title(s, true));
    let mut form = col()
        .w_full()
        .gap(8.0)
        .on_escape(|s: &mut AppState, _| finish_title(s, false))
        .child(field);
    if too_long {
        form = form.child(text("Не более 180 символов").font(SMALL).color(p.red));
    }
    form.child(
        row()
            .gap(6.0)
            .child(
                button("Сохранить", p, true)
                    .disabled(title.is_empty() || too_long)
                    .on_press(|s: &mut AppState| finish_title(s, true)),
            )
            .child(
                button("Отменить", p, false).on_press(|s: &mut AppState| finish_title(s, false)),
            ),
    )
}

pub(super) fn span_panel(s: &AppState, span: &Span, p: &Palette) -> El {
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
    let title = if span.kind == "gap" {
        "Нет наблюдений".to_string()
    } else if span.title.trim().is_empty() {
        "Не разобрано".to_string()
    } else {
        span.title.clone()
    };

    let mut content = col()
        .gap(12.0)
        .child(block_header(s, &span.start, &span.end, span.minutes, p))
        .child(
            text(title)
                .font(TextStyle::new(16.0, 600.0))
                .color(p.text)
                .wrap()
                .w_full(),
        )
        .child(
            text(
                span.app
                    .clone()
                    .filter(|app| !app.trim().is_empty())
                    .unwrap_or_else(|| "без активного приложения".into()),
            )
            .font(SMALL)
            .color(p.muted)
            .wrap()
            .w_full(),
        )
        .child(reveal_block(&span.start, p))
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

    details_panel(s, p, format!("span-{}-{}", span.start, span.end), content)
}

pub(super) fn inspector(s: &AppState, p: &Palette) -> El {
    let Some(card) = s.selected_card() else {
        return details_panel(s, p, "empty-inspector".into(), col());
    };
    let day = s.snapshot.as_ref().map(|x| &x.day);
    let card_id = card.id.clone();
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
                .hover_fill(ccolor.alpha(0.15))
                .on_press({
                    let id = card_id.clone();
                    move |s: &mut AppState| {
                        s.day_category = None;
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

    let mut content = col().gap(12.0);
    if let Some(list) = group_sources(s, card, p) {
        content = content.child(section("Внутри блока", p)).child(list);
    }
    content = content
        .child(block_header(
            s,
            &card.start,
            &card.end,
            card.active_minutes,
            p,
        ))
        .child(inspector_title(s, card, p));
    let mut apps = vec![
        card.apps
            .primary
            .as_deref()
            .unwrap_or("неизвестное приложение"),
    ];
    if let Some(app) = card.apps.secondary.as_deref() {
        apps.push(app);
    }
    if card.state == "provisional" {
        apps.push("Предварительно");
    }
    content = content.child(
        text(apps.join(" · "))
            .font(SMALL)
            .color(p.muted)
            .wrap()
            .w_full(),
    );
    if !card.summary.trim().is_empty() {
        content = content.child(section("Что происходило", p));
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
    let locked = card.user_locked;
    content = content
        .child(divider(p))
        .child(section("Категория", p))
        .child(categories)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .py(6.0)
                .radius(R_SM)
                .hover_fill(p.panel2)
                .on_press(move |s: &mut AppState| {
                    s.begin(Action::SaveCard {
                        id: card_id.clone(),
                        title: None,
                        category: None,
                        locked: Some(!locked),
                    })
                })
                .child(
                    text(if locked {
                        "Открепить блок"
                    } else {
                        "Закрепить блок"
                    })
                    .font(BODY)
                    .color(p.text),
                )
                .child(icon(&ICON_LOCK, 15.0).color(if locked { p.green } else { p.muted })),
        )
        .child(reveal_block(&card.start, p))
        .child(divider(p));
    if !card.facts.is_empty() {
        content = content.child(section("Факты", p));
        for fact in card.facts.iter() {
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
        content = content.child(section("Отвлечения", p));
        for d in card.distractions.iter() {
            content = content.child(
                row()
                    .w_full()
                    .gap(8.0)
                    .on_press(jump_action(minutes_of_day(&d.start)))
                    .child(dot(p.red, 5.0))
                    .child(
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
                        .min_w(0.0)
                        .wrap(),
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
        content = content.child(section("Скриншоты", p));
        let mut thumbs = row().w_full().gap(8.0);
        for frame in frames.iter().take(5) {
            let width = (s.aside_w - 72.0) / 5.0;
            let path = frame.snapshot_path.clone();
            let fid = frame.id.clone();
            let thumb = if let Some(path) = path.as_deref() {
                if let Some(img) = s.images.get(path) {
                    el().w(width)
                        .h(40.0)
                        .radius(R_SM)
                        .pixels_fit(img.pixels(), rune::SurfaceFit::Fill)
                } else {
                    el().w(width).h(40.0).radius(R_SM).fill(p.panel3)
                }
            } else {
                el().w(width).h(40.0).radius(R_SM).fill(p.panel3)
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

    details_panel(s, p, format!("card-{}", card.id), content)
}
