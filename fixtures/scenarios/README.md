# Scenario replays

Hand-written days for testing the journal pipeline without recording a real
screen. A scenario is expanded into ordinary `CaptureSample`s, so it goes
through the same evidence pack, LLM call, validator and repair loop as live
capture.

## Files

| File | What it covers |
|---|---|
| `office-day.json` | 09:00–17:30 workday: coding, standup, UI, research, admin, design review, short and long distractions, lunch gap, idle, personal time |
| `edge-cases.json` | Privacy-filtered apps and URLs, a 3-minute distraction, idle frames, an unreadable screen and a personal/work boundary |

Times are `HH:MM` in `utcOffsetMinutes` (or full RFC3339). Segments must not
overlap; `end` before `start` crosses midnight. A segment cycles through its
`screens` at `intervalMinutes` so app switches look natural.

`snapshot` is optional. The model only sees text, but the desktop client and
the inspector show the PNGs.

## Render mock screenshots

```sh
python3 scripts/render-scenario.py fixtures/scenarios/office-day.json \
    --out /tmp/timetrace-lab/office-day.json \
    --screens /tmp/timetrace-lab/screens
```

The rendered copy points every segment at a generated PNG.

## Replay through the real pipeline

```sh
export OPENCODE_GO_API_KEY=...
source ~/.cargo/env

cargo run -p timetrace-daemon -- \
    --data-dir /tmp/timetrace-lab/genai30 \
    scenario /tmp/timetrace-lab/office-day.json \
    --fresh --llm genai --model opencode_go::deepseek-v4.1-flash \
    --day 2026-12-03 --window-minutes 30 --no-text-pass \
    --out /tmp/timetrace-lab/office-day-genai30.json
```

Use `--from 09:00 --to 12:10` to process only a slice (the recap is skipped for
a partial day). `--window-minutes 15` reproduces the product default;
`--window-minutes 60` lets the model produce 30–60 minute cards, which is what
the prompt prefers.

With `--llm mock` the same command runs offline and checks seeding, filtering
and the validator without a key.

## Compare with the ground truth

```sh
python3 scripts/evaluate-scenario.py fixtures/scenarios/office-day.json \
    /tmp/timetrace-lab/office-day-genai30.json \
    --out /tmp/timetrace-lab/office-day-report.md
```

The report contains LLM telemetry, window statuses, expected-vs-actual
category minutes, per-segment coverage, and card purity against the handwritten
intent.

## Privacy test

`edge-cases.json` includes `1Password` and a URL matching `*/bank*`. Replay it
and verify that no frame with those markers reached SQLite:

```sh
cargo run -p timetrace-daemon -- --data-dir /tmp/timetrace-lab/privacy \
    scenario fixtures/scenarios/edge-cases.json --fresh --llm mock \
    --day 2026-12-04 --window-minutes 15 --no-text-pass \
    --out /tmp/timetrace-lab/edge-cases.json

python3 - <<'PY'
import json
report = json.load(open("/tmp/timetrace-lab/edge-cases.json"))
print("frames:", report["frames"])
PY
```
