# Architecture

```
┌─────────────────────────┐        ┌──────────────────────────────────────┐
│ timetrace (daemon)      │        │ clients                              │
│                         │        │  apps/desktop  (Rune, macOS+Windows) │
│  capture ─┐             │  HTTP  │  future: web, Android companion      │
│           ▼             │◄──────►│                                      │
│  SQLite (frames, cards) │  JSON  └──────────────────────────────────────┘
│           │             │
│  journal worker ──► LLM │
└─────────────────────────┘
```

The daemon is the only process that touches the database or the screen. Clients
poll the API (the Rune app uses `rune::Latest`, i.e. blocking HTTP on a worker
pool, never on the UI thread). That split is what makes a native Android reader
possible later.

## Crates

| Crate | Responsibility |
|---|---|
| `timetrace-core` | config, SQLite schema, evidence packs, journal worker, validator, LLM providers, HTTP API, snapshots |
| `timetrace-capture` | `CaptureBackend` trait, deterministic mock/demo backend, macOS (AX) and Windows (UIA) backends |
| `timetrace-daemon` | `timetrace` binary: capture loop, worker loop, retention, `axum` server, CLI |
| `timetrace-updater` | GitHub Releases check, checksum verification, and the detached in-place installer |
| `apps/desktop` | Rune UI, separate workspace |

Every platform-specific piece sits behind a trait:

```rust
#[async_trait]
pub trait CaptureBackend: Send {
    fn name(&self) -> &str;
    async fn capture(&mut self) -> Result<Option<CaptureSample>>;
}
```

The Windows backend captures with `xcap`, reads the foreground window through
`active-win-pos-rs` and its text through UI Automation (a `TextPattern` when the
app exposes one, a bounded tree walk otherwise). A Linux backend (PipeWire +
AT-SPI) or a mobile uploader can be added by implementing one method.

## Desktop client

`apps/desktop` is a Rune app with six screens: Дневник, Неделя, Таймлайн,
Фокус, Встречи, Настройки. It talks to the daemon only through the HTTP API and
polls on Rune workers, so a slow request never stalls the frame loop. Card
inspector, filters and settings are all API-driven; the UI holds no source of
truth.

A day renders as a vertical hour rail from 04:00 to 03:00, with interpreted
cards, unprocessed observations and real gaps. A statistic sidebar mirrors the
reference product: category split, longest focus, distraction share, hourly
heat, recent screenshots and the recap.

The client also owns the tray icon (`rune::Tray`) and the update check. Closing
the window hides it and keeps the app in the notification area / menu bar; the
tray menu can reopen it, run a journal tick, check for updates, open Settings or
quit. Updates are just another `Latest` worker: GitHub is queried off the frame
loop, the archive is verified against `SHA256SUMS.txt`, and a detached shell or
PowerShell helper swaps the bundle after every Timetrace process of this
installation has exited. See [releasing.md](releasing.md).

## Capture → storage

`CaptureSample` = one frame (timestamp, app, window, url, document, text,
elements, optional encoded image) plus input buckets. The engine:

1. drops excluded apps / URL patterns before anything is written;
2. seals the frame (`content_hash`, `simhash`);
3. skips an identical observation within 30 s;
4. reuses the previous snapshot when the screen's 9×8 difference hash barely
   moved (cursor, clock) and the app/window stayed the same;
5. stores the image content-addressed (`aa/bb/<blake3>.<ext>`) — identical
   screens share one file, and the extension follows the encoded format;
6. inserts the row and its FTS entry in one transaction.

The capture backend downscales the screen before encoding: `snapshotMaxWidth`
(default 1600 px) bounds the width, and `snapshotFormat` / `snapshotQuality`
pick lossy WebP (default, quality 80), JPEG or lossless PNG. The journal model
reads text only, so native Retina pixels are pure storage and transfer cost; a
2880×1800 PNG becomes a ~60–120 KB WebP instead of several megabytes.

Snapshots are optional and can be evicted while keeping text. Retention has two
knobs: `mediaDays` and `snapshotMaxGb`.

## Evidence packs

A window never sends raw frames to the model. `evidence::build`:

- collapses consecutive near-identical frames (Hamming distance on simhash) into
  one entry with a `repeats` counter and the last observed `until` timestamp;
- samples down to 80 entries, always keeping the first and last;
- keeps at most four long text lines per frame (700 chars total);
- computes real `gaps[]` (observations more than 5 min apart) and
  `observedIntervals`;
- hashes the canonical JSON → `evidence_hash`.

If `evidence_hash` did not change, a finished window is not recomputed.

## Journal pipeline

```
cursor ─► window [start, start+15m]
          ├─ no frames          → idle, advance
          ├─ < 2 dense frames   → skipped_short, advance
          ├─ evidence pack      → LLM (JSON schema)
          ├─ parse              → validator
          │    └─ issues        → repair prompt (previous JSON + issues)
          ├─ build cards        → clamp to window, active minutes, provisional/final
          ├─ optional text pass → title/summary per card
          └─ save cards + window done, cursor = end
```

The validator enforces, in this order: parsable timestamps → inside window →
duration 30 s…60 min → known category → title → no overlaps → no card crossing a
real gap → coverage of each observed stretch (≤ 2 min uncovered tolerated).

Cards in the newest `trailingMinutes` (default 45) are stored as `provisional`.
User edits set `user_title` / `user_category` / `user_locked`; regeneration never
overwrites a locked card (`replace_window_cards` deletes only unlocked rows).

Recap is a separate call over final cards, with `cards_hash` so a stale recap can
be detected and regenerated.

## Focus and meetings

Focus is intentionally lightweight: one active intention, and a relation computed
from the current card's category plus a word match against the intention. The
reason and confidence are stored in the response so the UI can explain itself.
Meetings are detected from call-app windows in frames (Zoom, Meet, Teams,
FaceTime, Webex, Whereby, Discord, Slack huddle); notes are user-authored. Audio
is a separate subsystem and is not part of this build.

## LLM abstraction

```rust
#[async_trait]
pub trait LlmClient: Send + Sync {
    async fn complete(&self, req: LlmRequest) -> Result<LlmResponse>;
    fn model(&self) -> &str;
    fn ready(&self) -> bool;
}
```

`llm::genai_provider` wraps [`genai`](https://github.com/jeremychone/rust-genai),
which speaks native protocols for OpenAI, Anthropic, Gemini, DeepSeek, Ollama,
OpenCode Go and many gateways, plus any OpenAI-compatible endpoint. The engine
never sees a vendor type.

`llm::mock` is a deterministic grouping heuristic used by tests and `demo`. It is
not an LLM and is not meant to produce good prose.

Errors are recorded per call in `journal_runs` (kind, model, prompt version,
chars, latency, ok, error) — the basis for prompt A/B tests.

## Time

All timestamps are stored as RFC3339 UTC with milliseconds. A "day" starts at
`journal.dayStartHour` (default 04:00 local) so work after midnight belongs to
the previous day. `dayStartHour` and an optional fixed `utcOffsetMinutes` are the
only timezone inputs, which keeps tests deterministic.

## Why a separate daemon

- Permissions and screen capture are desktop-only; Android/iOS cannot do the same
  thing and should not try.
- The UI can crash or restart without losing capture.
- The API is the product contract; a native client is a consumer, not a fork.
- The engine can run headless (`--no-capture`, `journal` command) for tests and
  servers.
