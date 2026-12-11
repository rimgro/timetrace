# Scenario replay: office-day

- model: `opencode_go::deepseek-v4.1-flash`
- provider: `genai`
- window: 30 min, text pass: False
- frames: 139 (stored 139)
- cards: 22
- expected segments: 16

## LLM telemetry

| kind | calls | ok | failed | median ms | max ms |
|---|---|---|---|---|---|
| cards | 24 | 20 | 4 | 33186 | 66523 |
| recap | 1 | 1 | 0 | 17348 | 17348 |

Errors:
- `cards`: llm: provider returned no text
- `cards`: llm: provider returned no text
- `cards`: llm: provider returned no text
- `cards`: llm: provider returned no text

## Windows

`done` 16, `failed` 1, `idle` 31

- FAILED 2026-12-03T12:30:00Z .. 2026-12-03T13:00:00Z: llm: provider returned no text

## Expected category vs actual category (minutes of overlap)

| expected | actual | minutes |
|---|---|---|
| work | work | 289 |
| work | system | 55 |
| personal | personal | 30 |
| idle | idle | 10 |
| distraction | work | 5 |
| personal | system | 1 |

## Summary

- expected activity: 470 min in 16 segments
- cards: 22, total card time: 390 min
- category accuracy (time-weighted): 70%
- coverage of expected activity: 83%
- system cards: 5 (56 min)
- no-data / unreadable titles: 5
- card duration: min 1, median 16, max 30 min

## Expected segments

| start | end | expected | category | cards | covered | dominant card |
|---|---|---|---|---|---|---|
| 06:00 | 07:30 | journal worker: validation and repair loop | work | 3 | 87/90 min | Покрытие окон в timetrace |
| 07:30 | 07:45 | daily standup | work | 1 | 15/15 min | Стендап и заметки в Slack |
| 07:45 | 08:06 | day view UI: timeline and inspector | work | 2 | 21/21 min | Day view и инспектор карточек |
| 08:06 | 08:12 | quick social media check | distraction | 0 | 0/6 min | — |
| 08:12 | 08:30 | day view UI: timeline and inspector | work | 1 | 15/18 min | Нечитаемый отрезок экрана |
| 08:30 | 09:10 | researching Rust GUI and layout options | work | 2 | 34/40 min | Изучение rune и Rust GUI |
| 09:50 | 10:20 | release checklist and inbox | work | 2 | 28/30 min | Нечитаемый фрагмент экрана |
| 10:20 | 10:35 | social media break | distraction | 1 | 5/15 min | Timetrace design review |
| 10:35 | 11:20 | design review of the day timeline | work | 2 | 42/45 min | Timetrace design review |
| 11:20 | 11:40 | personal Telegram chat | personal | 2 | 11/20 min | Переписка с Сашей о столике |
| 11:40 | 12:30 | release notes and macOS packaging | work | 2 | 46/50 min | Сборка и релиз Timetrace |
| 12:30 | 12:45 | YouTube break | distraction | 0 | 0/15 min | — |
| 12:45 | 13:30 | prompt and validator iteration on scenario data | work | 1 | 30/45 min | Отладка карточек журнала |
| 13:30 | 13:40 | away from keyboard | idle | 1 | 10/10 min | Экран Code без ввода |
| 13:40 | 14:10 | planning tomorrow and inbox cleanup | work | 2 | 26/30 min | Планирование рабочего дня |
| 14:10 | 14:30 | personal trip planning | personal | 1 | 20/20 min | Планирование поездки в Тбилиси |

## Generated cards

| start | end | min | category | title | dominant expected | purity |
|---|---|---|---|---|---|---|
| 06:00 | 06:30 | 30 | work | Покрытие окон в timetrace | journal worker: validation and repair loop | 100% |
| 06:30 | 06:57 | 27 | work | Починка покрытия окон в PR #41 | journal worker: validation and repair loop | 100% |
| 07:00 | 07:30 | 30 | work | Покрытие окна в timetrace | journal worker: validation and repair loop | 100% |
| 07:30 | 07:45 | 15 | work | Стендап и заметки в Slack | daily standup | 100% |
| 07:45 | 08:00 | 15 | work | Day view и инспектор карточек | day view UI: timeline and inspector | 100% |
| 08:00 | 08:06 | 6 | system | Нечитаемый отрезок экрана | day view UI: timeline and inspector | 100% |
| 08:12 | 08:27 | 15 | system | Нечитаемый отрезок экрана | day view UI: timeline and inspector | 100% |
| 08:30 | 09:00 | 30 | work | Изучение rune и Rust GUI | researching Rust GUI and layout options | 100% |
| 09:02 | 09:06 | 4 | work | Изучение документации Rune | researching Rust GUI and layout options | 100% |
| 09:50 | 10:00 | 10 | work | Чек-лист релиза Timetrace | release checklist and inbox | 100% |
| 10:02 | 10:20 | 18 | system | Нечитаемый фрагмент экрана | release checklist and inbox | 100% |
| 10:30 | 11:00 | 30 | work | Timetrace design review | design review of the day timeline | 83% |
| 11:03 | 11:20 | 17 | work | Ревью таймлайна Timetrace | design review of the day timeline | 100% |
| 11:20 | 11:30 | 10 | personal | Переписка с Сашей о столике | personal Telegram chat | 100% |
| 11:31 | 11:32 | 1 | system | Момент без описания | personal Telegram chat | 100% |
| 11:40 | 11:56 | 16 | system | Интервал без описания | release notes and macOS packaging | 100% |
| 12:00 | 12:30 | 30 | work | Сборка и релиз Timetrace | release notes and macOS packaging | 100% |
| 13:00 | 13:30 | 30 | work | Отладка карточек журнала | prompt and validator iteration on scenario data | 100% |
| 13:30 | 13:40 | 10 | idle | Экран Code без ввода | away from keyboard | 100% |
| 13:40 | 13:56 | 16 | work | Планирование рабочего дня | planning tomorrow and inbox cleanup | 100% |
| 14:00 | 14:10 | 10 | work | Планирование рабочего дня | planning tomorrow and inbox cleanup | 100% |
| 14:10 | 14:30 | 20 | personal | Планирование поездки в Тбилиси | personal trip planning | 100% |

## Inline distractions

- `Timetrace design review` → Лента X

## Recap

День прошёл вокруг timetrace: утро ушло на падающий тест покрытия окон и PR #41, затем стендап, day view и ревью таймлайна, а после обеда — release-сборка и правка промпта карточек. Внимание часто дробилось между Code, терминалом и чатами, с несколькими нечитаемыми отрезками записи.

- done: timetrace-core: доведён цикл coverage/repair и схема journal в PR #41 — тест window_becomes_cards_and_is_idempotent пока падает на трёх непокрытых наблюдениях
- done: timetrace-desktop: собран day view с инспектором карточек и compact mode, ревью таймлайна в Figma дало конкретные правки раскладки
- done: Релиз Timetrace: release-сборка, установка через install-app.sh, Info.plist и Release notes 0.1.0 с Day view и ограничениями
- done: Карточки журнала: обновлены prompts/journal-cards.md и journal/schema.rs до cards-v1, прогон office-day.json даёт отрезки на одну-две карточки
- next: Починить покрытие окна в PR #41: карточки не покрывают наблюдения между 10:04 и 10:11
- next: Открыт пункт publish universal .app to GitHub release
- next: Довести правки ревью таймлайна: evidence ниже заголовка, пустое состояние дня без активности

