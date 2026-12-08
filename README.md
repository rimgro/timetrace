# Timetrace

A local-first personal time diary. Timetrace watches the screen, turns raw
observations into human activity cards with an LLM, and keeps everything in
SQLite on your machine. The desktop app is native Rust; the engine is a separate
process with an HTTP API, so an Android or web client can be added without
touching the capture pipeline.

This is a clean-room reimplementation inspired by the reverse-engineering notes
in [`rimgro/archivarius-reverse`](https://github.com/rimgro/archivarius-reverse).
No original code or assets are used.

## Status

Working end to end, with a real macOS capture path and a native desktop client.

- **Capture** — screen, active window, browser URL, and Accessibility text via the
  macOS AX API; OCR is a fallback when AX returns nothing. Focus changes trigger an
  immediate capture and are recorded as events; a perceptual pixel hash notices video
  and canvas updates the text fingerprint misses. Capture pauses while the screen is
  locked. Frames are de-duplicated, content-addressed and searchable.
- **Journal** — 15-minute windows, evidence packs, schema-constrained LLM calls,
  a geometry validator with a repair loop, a second text pass, provisional cards
  and a day recap.
- **Day view** — vertical activity timeline, category statistics, focus blocks,
  distraction split, per-hour density, recent screenshots, and an inspector with
  evidence, inline title editing, category overrides, locking and regeneration.
- **Week view** — seven-day bars, category and app breakdowns, an hourly heatmap.
- **Timeline / search** — raw frames, FTS over screen text, full screenshots.
- **Focus** — an explicit intention plus a live relation (supports / other work /
  break / possible distraction) with confidence and reason.
- **Meetings** — calls detected from Zoom/Meet/Teams/FaceTime/Webex windows, with
  notes. Audio capture is intentionally not part of this build.
- **Settings** — permissions, capture, model, privacy filters, retention, categories.
- **API** — every screen goes through the local HTTP API, so a web or Android reader
  can reuse it.

![Day view](docs/screenshot-day.png)

| Week | Timeline |
|---|---|
| ![Week view](docs/screenshot-week.png) | ![Timeline](docs/screenshot-timeline.png) |

| Focus | Card inspector |
|---|---|
| ![Focus](docs/screenshot-focus.png) | ![Inspector](docs/screenshot-inspector.png) |

The Rune desktop client lives in `apps/desktop` and is a separate workspace
because it pins a Rune `dev` revision. Render it headlessly against a captured
fixture:

```sh
cd apps/desktop
TIMETRACE_FIXTURE=fixtures/demo-snapshot.json cargo run -- --scene day --snap day.png
# scenes: day, inspector, week, timeline, focus, meetings, settings
```

## Parity with Архивариус

The reference product is a screen recorder plus a local journal. This build covers
the parts that make the daily loop useful; it deliberately leaves audio out.

| Area | Timetrace | Notes |
|---|---|---|
| Screen + AX text capture | yes | AX first, OCR fallback, de-duplicated |
| FTS over screen text | yes | frames and snapshots |
| Day journal cards | yes | 15-min windows, validator, repair loop |
| Day timeline | yes | vertical hours like the reference |
| Recap / done / next | yes | hash-aware, regenerate on change |
| Week dashboard + heatmap | yes | categories, apps, hourly density |
| Card inspector + edits | yes | title, category, lock, regenerate, evidence |
| Raw timeline + search | yes | screenshots and text |
| Focus intention | yes | relation + confidence + reason |
| Meetings | detected + notes | no audio, transcript or diarization |
| Pipes / chat agent / MCP | no | API is ready for a thin wrapper |
| Audio capture / ASR | no | not shipped in this build |

## Layout

```
crates/core       engine: config, DB, evidence, journal, LLM, API
crates/capture    CaptureBackend: mock + macOS
crates/daemon     `timetrace` binary: capture loop, worker, API
apps/desktop      native client on Rune (anomalyco/rune)
prompts/ …        versioned prompt code (inside crates/core/prompts)
scripts/          local install + autoupdate for the macOS bundle
docs/             architecture and API contract
```

## Quick start (no model key, no screen permissions)

```sh
cargo run -p timetrace-daemon -- demo            # seed a synthetic day, build cards + recap
cargo run -p timetrace-daemon -- run --capture mock  # API on http://127.0.0.1:7788
curl http://127.0.0.1:7788/v1/journal/day | jq .cards[0]
```

`demo` uses the deterministic offline model (`llm.provider = "mock"`): it groups
evidence by app and time and writes mechanical text. It exists to keep the whole
pipeline runnable in CI and to give the UI data without keys. `demo --day` can
seed any date, so a week of screenshots works offline.

## Real model

Any provider that `genai` supports, through one config knob:

```jsonc
// ~/.timetrace/config.json
{
  "llm": {
    "provider": "genai",
    "model": "opencode_go::deepseek-v4.1-flash",
    "apiKeyEnv": "OPENCODE_GO_API_KEY"
  }
}
```

```sh
export OPENCODE_GO_API_KEY=...
timetrace models opencode_go      # list what the gateway offers
timetrace run
```

Other examples: `openai::gpt-6.2-sol` + `OPENAI_API_KEY`,
`anthropic::claude-haiku-5-5` + `ANTHROPIC_API_KEY`, `ollama::gemma4` (no key),
or any OpenAI-compatible endpoint via `llm.baseUrl` and a `genai_N::` model.

## macOS capture

```sh
timetrace run              # defaults to the macos backend
timetrace run --capture macos
```

Uses `xcap` for the screenshot, the Accessibility API (`AXUIElement`) for the
focused window's text and the browser URL, and `tesseract` only as an OCR
fallback. The screen shot is taken from the display under the focused window,
not always the primary monitor. Grant **Screen Recording** and **Accessibility**
to **Timetrace** (the app, not Terminal) and restart it after granting Screen
Recording. A process without Screen Recording only gets the desktop wallpaper
from macOS, so Timetrace refuses to store that frame and shows the permission
banner instead. `timetrace doctor` reports both permissions.

A real capture on a live desktop stores the AX text, the window title and a
content-addressed PNG in one row:

```sh
timetrace capture --backend macos
timetrace doctor
```

## macOS app

A universal `.app` (Apple Silicon + Intel) with the engine bundled is published
from the `macOS app` workflow (`.github/workflows/macos-app.yml`) to a GitHub
release. Unpack the zip, right-click → Open the first time (the build is ad-hoc
signed, not notarized), starts the engine with real macOS capture, and opens
the day view. New installs show an onboarding panel until Screen Recording and
Accessibility are granted.

The bundle is assembled from `packaging/macos`: the native
`timetrace-launcher` (installed as `Contents/MacOS/Timetrace`) starts the
bundled `timetrace-engine` and `timetrace-desktop`, writes logs to
`~/Library/Logs/Timetrace/`, and keeps data in
`~/Library/Application Support/Timetrace`. A native main executable matters:
a shell script makes macOS attribute TCC permissions to `bash`, so the engine
never receives Accessibility or Screen Recording.

Real capture is the default; set `TIMETRACE_CAPTURE=mock` for the synthetic
demo backend, and `TIMETRACE_SEED_DEMO=1` to seed a demo day on first launch.

### Permissions that survive rebuilds

Ad-hoc signing normally pins TCC grants to the build's `cdhash`, so every
rebuild looks like a different app and silently loses Accessibility and Screen
Recording. The installer signs each executable with an explicit, stable
designated requirement based on its bundle identifier
(`com.rimgro.timetrace`). The requirement does not change when the code does, so
the grant persists across rebuilds without an Apple Developer certificate and
without any Keychain prompts. Rebuilding the app does not require re-granting.

### Local install that follows this tree

Build and install a release bundle in `~/Applications`:

```sh
scripts/install-app.sh            # build, bundle, stable-sign, launch
scripts/install-app.sh --debug --no-open
```

The script also registers a LaunchAgent,
`~/Library/LaunchAgents/com.rimgro.timetrace.updater.plist`, which runs
`scripts/autoupdate.sh` after a commit, after a build, and once a minute. If
the checkout is ahead of the bundle — a new commit, an edited `.rs` file — it
rebuilds, re-bundles and signs it. A running app is **not** quit: the
executables' directory entries are swapped under it
(`install-app.sh --keep-running`), so an open window is not interrupted. The
new build starts with its next launch. `--now` relaunches explicitly.

```sh
scripts/autoupdate.sh --status    # checkout vs. installed bundle, and why it is stale
scripts/autoupdate.sh --check     # exit 0 when the bundle is current, 1 when it is not
scripts/autoupdate.sh --now       # rebuild and reinstall right now
scripts/autoupdate.sh --remove-agent   # stop following this tree
```

A build that fails leaves the installed app alone, is logged to
`~/Library/Logs/Timetrace/autoupdate.log`, and is retried in half an hour
instead of on every tick. Set `TIMETRACE_REPO` or `TIMETRACE_APP_DIR` to point
the updater at another checkout or install location; `--no-updater` skips the
agent for an installation that should stay put.

## Privacy

- Everything stays in `~/.timetrace`: SQLite, snapshots, config.
- Snapshots are content-addressed and de-duplicated.
- Excluded apps and URL patterns never reach the database.
- The daemon binds `127.0.0.1`; set `api.token` to require a bearer token.
- Media retention is on by default (30 days); text stays until you delete it.

## Development

```sh
cargo test --workspace
cargo run -p timetrace-daemon -- doctor
```

The engine is intentionally UI-free: if a feature needs to be visible on both
macOS and Android, it belongs in the HTTP API, not in the desktop app.
