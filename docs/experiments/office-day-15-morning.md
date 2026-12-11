# Scenario replay: office-day

- model: `opencode_go::deepseek-v4.1-flash`
- provider: `genai`
- window: 15 min, text pass: False
- frames: 139 (stored 139)
- cards: 13
- expected segments: 6

## LLM telemetry

| kind | calls | ok | failed | median ms | max ms |
|---|---|---|---|---|---|
| cards | 13 | 13 | 0 | 29077 | 59914 |

## Windows

`done` 13

## Expected category vs actual category (minutes of overlap)

| expected | actual | minutes |
|---|---|---|
| work | work | 175 |
| distraction | work | 6 |

## Summary

- expected activity: 190 min in 6 segments
- cards: 13, total card time: 181 min
- category accuracy (time-weighted): 92%
- coverage of expected activity: 95%
- system cards: 0 (0 min)
- no-data / unreadable titles: 0
- card duration: min 4, median 15, max 15 min

## Expected segments

| start | end | expected | category | cards | covered | dominant card |
|---|---|---|---|---|---|---|
| 06:00 | 07:30 | journal worker: validation and repair loop | work | 6 | 90/90 min | Покрытие окна в timetrace |
| 07:30 | 07:45 | daily standup | work | 1 | 15/15 min | Дейли-стендап и заметки |
| 07:45 | 08:06 | day view UI: timeline and inspector | work | 2 | 21/21 min | Дневной таймлайн Timetrace |
| 08:06 | 08:12 | quick social media check | distraction | 1 | 6/6 min | Правка интерфейса Timetrace |
| 08:12 | 08:30 | day view UI: timeline and inspector | work | 2 | 15/18 min | Панель инспектора Timetrace |
| 08:30 | 09:10 | researching Rust GUI and layout options | work | 3 | 34/40 min | Rust GUI framework review |

## Generated cards

| start | end | min | category | title | dominant expected | purity |
|---|---|---|---|---|---|---|
| 06:00 | 06:15 | 15 | work | Покрытие окна в timetrace | journal worker: validation and repair loop | 100% |
| 06:15 | 06:30 | 15 | work | Починка покрытия окон в timetrace | journal worker: validation and repair loop | 100% |
| 06:30 | 06:45 | 15 | work | Fixing window coverage in journal | journal worker: validation and repair loop | 100% |
| 06:45 | 07:00 | 15 | work | Отладка покрытия окон в тестах | journal worker: validation and repair loop | 100% |
| 07:00 | 07:15 | 15 | work | Отладка тестов timetrace-core | journal worker: validation and repair loop | 100% |
| 07:15 | 07:30 | 15 | work | Починка покрытия окон в timetrace | journal worker: validation and repair loop | 100% |
| 07:30 | 07:45 | 15 | work | Дейли-стендап и заметки | daily standup | 100% |
| 07:45 | 08:00 | 15 | work | Дневной таймлайн Timetrace | day view UI: timeline and inspector | 100% |
| 08:00 | 08:15 | 15 | work | Правка интерфейса Timetrace | day view UI: timeline and inspector | 40% |
| 08:15 | 08:27 | 12 | work | Панель инспектора Timetrace | day view UI: timeline and inspector | 100% |
| 08:30 | 08:45 | 15 | work | Rust GUI framework review | researching Rust GUI and layout options | 100% |
| 08:45 | 09:00 | 15 | work | Изучение Rust UI-библиотеки rune | researching Rust GUI and layout options | 100% |
| 09:02 | 09:06 | 4 | work | Изучение фреймворка Rune | researching Rust GUI and layout options | 100% |

## Inline distractions

- `Правка интерфейса Timetrace` → Лента X
- `Изучение Rust UI-библиотеки rune` → Сравнение Rust GUI на YouTube

