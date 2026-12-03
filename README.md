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

Early. The core pipeline works end to end on synthetic data:

- capture → SQLite (frames, snapshots, FTS search)
- 15-minute windows → evidence pack → LLM → validated activity cards
- geometry validator with a repair loop
- day recap, categories, user edits, run telemetry
- local HTTP API used by every client
- macOS capture backend (screen + active window + OCR) behind a trait

![Day view](docs/screenshot-day.png)

The Rune desktop client lives in `apps/desktop` and is the next milestone:
it is a separate workspace because it pins a Rune `dev` revision. Render it
headlessly against a captured fixture:

```sh
cd apps/desktop
TIMETRACE_FIXTURE=fixtures/demo-snapshot.json cargo run -- --scene demo --snap day.png
```

## Layout

```
crates/core       engine: config, DB, evidence, journal, LLM, API
crates/capture    CaptureBackend: mock + macOS
crates/daemon     `timetrace` binary: capture loop, worker, API
apps/desktop      native client on Rune (anomalyco/rune)
prompts/ …        versioned prompt code (inside crates/core/prompts)
docs/             architecture and API contract
```

## Quick start (no model key, no screen permissions)

```sh
cargo run -p timetrace-daemon -- demo            # seed a synthetic day, build cards + recap
cargo run -p timetrace-daemon -- run             # API on http://127.0.0.1:7788
curl http://127.0.0.1:7788/v1/journal/day | jq .cards[0]
```

`demo` uses the deterministic offline model (`llm.provider = "mock"`): it groups
evidence by app and time and writes mechanical text. It exists to keep the whole
pipeline runnable in CI and to give the UI data without keys.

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
timetrace run --capture macos
```

Uses `xcap` for the screenshot, the accessibility API for the active app/window,
and `tesseract` (if installed) for text. Grant Screen Recording permission to
the terminal/app you launch it from. This backend is the v1 path; a
ScreenCaptureKit stream is tracked as a follow-up.

## macOS app

A universal `.app` (Apple Silicon + Intel) with the engine bundled is published
from the `macOS app` workflow (`.github/workflows/macos-app.yml`) to a GitHub
release. Unpack the zip, right-click → Open the first time (the build is ad-hoc
signed, not notarized), and the app seeds a demo day, starts the engine with
mock capture, and opens the day view.

The bundle is assembled from `packaging/macos`: the `Timetrace` launcher starts
the bundled `timetrace-engine` and `timetrace-desktop`, writes logs to
`~/Library/Logs/Timetrace/`, and keeps data in
`~/Library/Application Support/Timetrace`. Set `TIMETRACE_CAPTURE=macos` to try
real capture from the launcher.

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
