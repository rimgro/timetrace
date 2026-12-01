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
`GET /v1/snapshots/{aa}/{bb}/{hash}.png` → PNG with immutable caching.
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
