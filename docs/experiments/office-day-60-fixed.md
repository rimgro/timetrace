# Scenario replay: office-day

- model: `opencode_go::deepseek-v4.1-flash`
- provider: `genai`
- window: 60 min, text pass: False
- frames: 139 (stored 139)
- cards: 22
- expected segments: 16

## LLM telemetry

| kind | calls | ok | failed | median ms | max ms |
|---|---|---|---|---|---|
| cards | 9 | 9 | 0 | 45655 | 77156 |
| recap | 1 | 1 | 0 | 16158 | 16158 |

## Windows

`done` 9

## Expected category vs actual category (minutes of overlap)

| expected | actual | minutes |
|---|---|---|
| work | work | 370 |
| personal | personal | 36 |
| distraction | distraction | 30 |
| idle | idle | 10 |
| distraction | work | 6 |

## Summary

- expected activity: 470 min in 16 segments
- cards: 22, total card time: 452 min
- category accuracy (time-weighted): 95%
- coverage of expected activity: 96%
- system cards: 0 (0 min)
- no-data / unreadable titles: 0
- card duration: min 4, median 16, max 60 min

## Expected segments

| start | end | expected | category | cards | covered | dominant card |
|---|---|---|---|---|---|---|
| 06:00 | 07:30 | journal worker: validation and repair loop | work | 2 | 90/90 min | Починка покрытия окон в journal |
| 07:30 | 07:45 | daily standup | work | 1 | 15/15 min | Дейли-стендап команды Timetrace |
| 07:45 | 08:06 | day view UI: timeline and inspector | work | 2 | 21/21 min | Дневной таймлайн в ui.rs |
| 08:06 | 08:12 | quick social media check | distraction | 1 | 6/6 min | Timetrace inspector UI |
| 08:12 | 08:30 | day view UI: timeline and inspector | work | 1 | 18/18 min | Timetrace inspector UI |
| 08:30 | 09:10 | researching Rust GUI and layout options | work | 2 | 34/40 min | Rust UI references |
| 09:50 | 10:20 | release checklist and inbox | work | 2 | 30/30 min | Подготовка релиза Timetrace |
| 10:20 | 10:35 | social media break | distraction | 1 | 15/15 min | Просмотр ленты X |
| 10:35 | 11:20 | design review of the day timeline | work | 2 | 42/45 min | Ревью таймлайна Timetrace |
| 11:20 | 11:40 | personal Telegram chat | personal | 1 | 20/20 min | Планы с Сашей на вечер |
| 11:40 | 12:30 | release notes and macOS packaging | work | 2 | 46/50 min | Сборка и релиз Timetrace 0.1.0 |
| 12:30 | 12:45 | YouTube break | distraction | 1 | 15/15 min | Видео о тихой клавиатуре |
| 12:45 | 13:30 | prompt and validator iteration on scenario data | work | 2 | 44/45 min | Промпт, схема и прогон сценария |
| 13:30 | 13:40 | away from keyboard | idle | 1 | 10/10 min | Экран без ввода в worker.rs |
| 13:40 | 14:10 | planning tomorrow and inbox cleanup | work | 2 | 30/30 min | План дня и календарь недели |
| 14:10 | 14:30 | personal trip planning | personal | 1 | 16/20 min | Жильё и маршрут в Тбилиси |

## Generated cards

| start | end | min | category | title | dominant expected | purity |
|---|---|---|---|---|---|---|
| 06:00 | 07:00 | 60 | work | Починка покрытия окон в journal | journal worker: validation and repair loop | 100% |
| 07:00 | 07:30 | 30 | work | Починка покрытия окон journal | journal worker: validation and repair loop | 100% |
| 07:30 | 07:45 | 15 | work | Дейли-стендап команды Timetrace | daily standup | 100% |
| 07:45 | 08:00 | 15 | work | Дневной таймлайн в ui.rs | day view UI: timeline and inspector | 100% |
| 08:00 | 08:30 | 30 | work | Timetrace inspector UI | day view UI: timeline and inspector | 60% |
| 08:30 | 09:00 | 30 | work | Rust UI references | researching Rust GUI and layout options | 100% |
| 09:02 | 09:06 | 4 | work | Rune rendering docs and examples | researching Rust GUI and layout options | 100% |
| 09:50 | 10:00 | 10 | work | Release checklist and inbox | release checklist and inbox | 100% |
| 10:00 | 10:20 | 20 | work | Подготовка релиза Timetrace | release checklist and inbox | 100% |
| 10:20 | 10:35 | 15 | distraction | Просмотр ленты X | social media break | 100% |
| 10:35 | 11:00 | 25 | work | Ревью таймлайна Timetrace | design review of the day timeline | 100% |
| 11:03 | 11:20 | 17 | work | Ревью таймлайна Timetrace | design review of the day timeline | 100% |
| 11:20 | 11:40 | 20 | personal | Планы с Сашей на вечер | personal Telegram chat | 100% |
| 11:40 | 11:56 | 16 | work | Сборка и релиз Timetrace 0.1.0 | release notes and macOS packaging | 100% |
| 12:00 | 12:30 | 30 | work | Сборка и релиз Timetrace 0.1.0 | release notes and macOS packaging | 100% |
| 12:30 | 12:45 | 15 | distraction | Видео о тихой клавиатуре | YouTube break | 100% |
| 12:45 | 13:00 | 15 | work | Отладка карточек журнала | prompt and validator iteration on scenario data | 100% |
| 13:01 | 13:30 | 29 | work | Промпт, схема и прогон сценария | prompt and validator iteration on scenario data | 100% |
| 13:30 | 13:40 | 10 | idle | Экран без ввода в worker.rs | away from keyboard | 100% |
| 13:40 | 14:00 | 20 | work | План дня и календарь недели | planning tomorrow and inbox cleanup | 100% |
| 14:00 | 14:10 | 10 | work | План дня и релиза | planning tomorrow and inbox cleanup | 100% |
| 14:10 | 14:26 | 16 | personal | Жильё и маршрут в Тбилиси | personal trip planning | 100% |

## Inline distractions

- `Timetrace inspector UI` → Лента Home / X

## Recap

День прошёл вокруг journal и релиза Timetrace: от падающего теста на покрытие окон и правок промпта до release-сборки и заметок к релизу, с ревью таймлайна посередине. Короткие провалы в ленту и видео не сбили линию, но утренний фокус-блок распался на почту, календарь и чек-лист.

- done: Timetrace journal — промпт и схема карточек доведены до cards-v1, сценарий office-day прогнан на 138 кадрах с отчётом по окну 30 минут
- done: Timetrace 0.1.0 — собрана release-сборка, оформлен релиз v0.1.0-macos-preview и release notes с известными ограничениями
- done: Ревью таймлайна — зафиксированы правки: карточки начинаются на границе часа, инспектор не перекрывает таймлайн, evidence уходит под заголовок
- done: Личное — договорённость с Сашей о столике на вечер и подобранные жильё с маршрутом в Тбилиси
- next: PR #41: замечания к repair prompt и тесту на разрыв между карточками; тест window_becomes_cards_and_is_idempotent падает на gap 10:04 .. 10:11
- next: Чек-лист релиза: публикация universal .app в GitHub release ещё не сделана, stable signing and TCC grants в работе
- next: Валидатор Бориса падает на окнах, где кадры идут с джиттером
- next: Саша обещал скинуть вариант места

