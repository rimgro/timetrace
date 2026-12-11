# HTTP API

Base: `http://127.0.0.1:7788`. All responses are JSON. `GET /health` is public;
when `api.token` is set, every other route requires
`Authorization: Bearer <token>`.

Errors use `{ "error": "..." }` with 400 (bad input), 401, 404, 502 (provider),
or 500.

## Status

`GET /v1/status`

```json
{
  "version": "0.1.0",
  "paused": false,
  "frames": 135,
  "cards": 30,
  "pendingWindows": 0,
  "failedWindows": 0,
  "lastFrameAt": "2026-11-30T15:56:00Z",
  "lastJournalAt": "2026-11-30T16:05:00Z",
  "model": "opencode_go::deepseek-v4.1-flash",
  "llmReady": true,
  "dataDir": "/Users/me/.timetrace"
}
```

## Journal

`GET /v1/journal/day?day=2026-11-30`

```json
{
  "day": "2026-11-30",
  "cards": [ /* ActivityCard */ ],
  "recap": { /* Recap | null */ },
  "categories": [ /* Category */ ],
  "activeMinutes": 332,
  "distractionMinutes": 45
}
```

`GET /v1/journal/week?end=2026-11-30` → `{ "days": [DayJournal × 7] }`.

`GET /v1/journal/cards/{id}` → `ActivityCard`.
`PATCH /v1/journal/cards/{id}` body `{ "title": "...", "category": "work", "locked": true }`.
Only `user*` fields change; regeneration keeps locked cards.

`POST /v1/journal/recap` body `{ "day": "2026-11-30" }` (or `{}` for today)
→ `Recap`. Regenerates only when `cardsHash` changed, unless called explicitly.

`GET /v1/journal/recap?day=...` → `Recap | null`.

`POST /v1/journal/tick` → processes one pending window now:

```json
{ "started": true, "status": "done", "cards": 3,
  "windowStart": "...", "windowEnd": "...", "issues": [], "error": null }
```

`GET /v1/journal/runs` → the last 50 LLM calls (model, prompt version, chars,
latency, ok, error).

## Cards

```json
{
  "id": "0195...",
  "day": "2026-11-30",
  "start": "2026-11-30T09:04:00Z",
  "end": "2026-11-30T10:30:00Z",
  "activeMinutes": 86,
  "title": "Journal worker и валидатор",
  "summary": "…",
  "detailedSummary": "[09:04] - [10:30]: Code — timetrace-core …",
  "category": "work",
  "subcategory": null,
  "facts": ["…"],
  "conversations": [],
  "distractions": [{ "start": "…", "end": "…", "title": "…", "summary": "…" }],
  "apps": { "primary": "Code", "secondary": "Figma" },
  "relation": "unknown",
  "state": "final",
  "producer": "opencode_go::deepseek-v4.1-flash",
  "promptVersion": "cards-v1",
  "userTitle": null,
  "userCategory": null,
  "userLocked": false,
  "createdAt": "…",
  "updatedAt": "…"
}
```

Clients should render `userTitle ?? title` and `userCategory ?? category`.

## Frames and search

`GET /v1/frames?from=<rfc3339>&to=<rfc3339>&limit=100` → newest first.
`GET /v1/frames/{id}`.
`GET /v1/snapshots/{aa}/{bb}/{hash}.{ext}` → the stored image (`image/jpeg`,
`image/webp` or `image/png`, matching the extension) with immutable caching.
`GET /v1/search?q=journal+worker&limit=20` → frames (FTS5, prefix match on the
last token).

## Categories

`GET /v1/categories` → seeded `work`, `personal`, `distraction`, `idle`,
`system`, plus user categories. `isIdle` marks categories excluded from active
minutes.

## Control

`POST /v1/capture/pause` and `POST /v1/capture/resume` → `{ "paused": bool }`.
Pause stops ingestion immediately; the journal and API keep running.

`POST /v1/retention/run` → applies frame deletion and snapshot budget.

## MCP

Not implemented yet. The API is the intended transport: an MCP server can be a
thin wrapper over `/v1/search`, `/v1/journal/day` and `/v1/journal/cards/*`.


## Timeline and evidence

`GET /v1/journal/timeline?day=2026-12-03` → the day scale:

```json
{
  "day": "2026-12-03",
  "spans": [
    { "start": "…", "end": "…", "minutes": 13, "kind": "card",
      "title": "…", "category": "work", "cardId": "…", "idle": false },
    { "start": "…", "end": "…", "minutes": 4, "kind": "raw",
      "title": "…", "app": "Code", "category": null, "cardId": null },
    { "start": "…", "end": "…", "minutes": 17, "kind": "gap", "title": "Нет наблюдений" }
  ],
  "gaps": [{ "start": "…", "end": "…" }],
  "events": [
    { "at": "…", "kind": "screen_locked", "detail": "" },
    { "at": "…", "kind": "screen_unlocked", "detail": "" }
  ],
  "firstAt": "…",
  "lastAt": "…"
}
```

`kind` is `card` (interpreted), `raw` (observed, not yet interpreted) or
`gap` (no observations). `events` are recording, capture, lock and sleep state
changes; a `screen_locked` / `sleep` / `recording_paused` event opens a stretch
that its `screen_unlocked` / `wake` / `recording_resumed` counterpart closes.

`GET /v1/journal/cards/{id}/evidence` → `{ card, frames }` with up to 24 sampled
frames inside the card. Frames include `snapshotPath`; fetch the image from
`/v1/snapshots/<snapshotPath>`.

`POST /v1/journal/cards/{id}/regenerate` → reprocesses that card's window. Locked
cards are refused. The response is the same shape as `/v1/journal/tick`.

`POST /v1/journal/regenerate` body `{ "day": "2026-12-03" }` → clears unlocked
cards and windows for the day and rebuilds them. Slow with a real model.

## Week dashboard

`GET /v1/journal/week/dashboard?end=2026-12-03`:

```json
{
  "days": [{ "day": "…", "activeMinutes": 342, "distractionMinutes": 32,
             "cards": 42, "firstAt": "…", "lastAt": "…" }],
  "byCategory": [{ "id": "work", "name": "Work", "color": "#B984FF",
                   "minutes": 2094, "cards": 238 }],
  "byApp": [{ "app": "Code", "minutes": 1183, "cards": 131 }],
  "heatmap": [[0, 0, 5, "… 24 cells per day"]],
  "switches": 49,
  "longestFocusMinutes": 209
}
```

`heatmap` has seven rows (oldest day first) and 24 cells per row; each cell is
minutes of observed non-idle screen activity in that local hour.

## Settings

`GET /v1/settings` → the effective config plus permissions and counts.
`PATCH /v1/settings` accepts any subset:

```json
{
  "captureEnabled": true,
  "paused": false,
  "allowOcr": true,
  "keepSnapshots": true,
  "snapshotMaxWidth": 1600,
  "snapshotFormat": "webp",
  "snapshotQuality": 80,
  "excludedApps": ["1Password"],
  "excludedUrlPatterns": ["*/bank*"],
  "journalEnabled": true,
  "trailingMinutes": 45,
  "mediaDays": 30,
  "snapshotMaxGb": 8.0,
  "model": "opencode_go::deepseek-v4.1-flash",
  "provider": "genai"
}
```

`paused` applies immediately. Everything else is written to `config.json` and
takes effect when the engine restarts; the response sets `restartRequired`.
The `permissions` object reports `accessibility` and `screenRecording` on macOS.

## Focus

- `GET /v1/focus` → current intention, relation, confidence, reason, current card.
- `POST /v1/focus/start` body `{ "title": "…", "project": "…" }`.
- `POST /v1/focus/stop` with no body (or `{ "id": "…" }`).

Relations: `supports_intention`, `other_work`, `break`,
`possible_distraction`, `unknown`. Confidence is 0…1. When no intention is
active, relation is `unknown` and confidence `0`.

## Meetings

- `GET /v1/meetings?day=2026-12-03` detects call windows (Zoom, Meet, Teams,
  FaceTime, Webex, Whereby, Discord, Slack huddle, …) from frames and returns
  sessions of at least three minutes.
- `PATCH /v1/meetings/{id}` body `{ "note": "…" }` saves your note.

Audio/transcripts are not recorded. Meetings are derived from what was on screen.
