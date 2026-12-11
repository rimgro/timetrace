# Scenario replay: a fabricated workday through the journal

Date: 2026-12-07. Upstream: `85def15` (`main` after `git pull`).
Model: `opencode_go::deepseek-v4.1-flash` through `genai`.
Text pass: off for all runs below (geometry and segmentation only).

## Why

The journal pipeline is easy to test on a handful of frames and hard to test on
a believable day: cross-app intent, short interruptions, long distractions,
idle stretches, privacy filters and real gaps all interact. This experiment
adds a replayable scenario format, a synthetic screenshot renderer, an
evaluator and a desktop fixture exporter, then runs several window sizes
through the real provider.

## What was added

- `timetrace scenario <file>` — expands a scenario into ordinary
  `CaptureSample`s, ingests them, runs the journal range, writes a report JSON.
  Supports `--from/--to`, `--window-minutes`, `--llm`, `--fresh`.
- `fixtures/scenarios/office-day.json` — a 09:00–17:30 day: coding, standup,
  UI work, research, admin, design review, short X check, 15-minute X break,
  lunch gap, YouTube break, idle, personal chat and trip planning.
- `fixtures/scenarios/edge-cases.json` — privacy-filtered apps/URLs, idle,
  an unreadable screen, a 3-minute distraction and a personal boundary.
- `scripts/render-scenario.py` — mock screenshots per screen.
- `scripts/evaluate-scenario.py` — expected-vs-actual categories, coverage,
  card purity and LLM telemetry.
- `scripts/export-snapshot.py` — turns the live API into a desktop fixture.

![Day view](office-day-day.png)

| Inspector | Week |
|---|---|
| ![Inspector](office-day-inspector.png) | ![Week](office-day-week.png) |

## Bugs found and fixed

1. **OpenCode Go rejected every chat call** with `MissingSessionID`. The
   gateway now requires `x-opencode-session`. `GenaiLlm` creates one session id
   per client and sends it on every request.
2. **The repair prompt dropped the evidence.** It sent only the previous JSON,
   issues and category list, so a geometry repair invented cards such as
   "Нечитаемый отрезок экрана" for intervals that had rich text. Repairs now
   include the same `frames` as the first round. This was the largest quality
   jump: 5 system cards / 56 minutes → 0.
3. **The output budget was too small for a reasoning model.** DeepSeek
   V4.1 Flash occasionally spent all 4096 tokens on reasoning and returned no
   content; the worker retried but one 30-minute window failed after all
   attempts. Cards now default to 8192 tokens, text pass to 2048, recap to 2048.
4. **Collapsed frames lost their duration.** A repeated screen became one frame
   with `repeats` but no end time, so a 15-minute YouTube break looked like a
   single instant. `FrameEvidence` now carries `until`; gaps and active minutes
   use it. The model can cover the whole run.
5. **`active_minutes` counted only frames with `until`.** The first version of
   fix 4 returned 1 minute per card. It now merges dense consecutive
   observations and collapsed runs.
6. **The last window could extend past the replay range.** `run_range` now
   clamps the final window to `end`.

## Results

The full-day runs use the same 139 frames and 16 expected segments, with no text
pass.

| Run | Window | Cards | Category accuracy | Coverage | System cards | Failed windows | Empty replies | Median latency |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| Baseline (before fixes) | 30 | 22 | 70% | 83% | 5 (56 min) | 1 | 4 | 33 s |
| Repair evidence + 8k tokens | 30 | 24 | 91% | 94% | 0 | 0 | 0 | 33 s |
| Plus `until` | 30 | 24 | 93% | 95% | 0 | 0 | 0 | 30 s |
| Plus `until` | 60 | 22 | **95%** | **96%** | 0 | 0 | 0 | 46 s* |
| Plus `until`, morning slice | 15 | 13 | 92% | 95% | 0 | 0 | 0 | 29 s |

\* The 60-minute run was executed concurrently with the 30-minute run, so its
latency is inflated. Category and coverage numbers are unaffected.

The 15-minute run covers only 09:00–12:10 (190 expected minutes); the others
cover the full 470-minute day.

## What the model gets right

- **Grouping by intent across apps.** Code + Terminal + GitHub became one
  "journal worker / PR #41" activity; Code + Figma + localhost became one day
  view activity; Figma + Slack + Zoom became one design review.
- **Distraction thresholds.** The 15-minute X break at 13:20 became its own
  `distraction` card. The 6-minute X check at 11:06 was kept as an inline
  distraction inside the surrounding work card. The 5-minute YouTube tail after
  the 60-minute boundary was also inline.
- **Idle and personal boundaries.** The 10-minute idle stretch became an `idle`
  card; the Telegram chat became `personal`.
- **Facts and naming.** Titles stay 3–6 words, facts copy exact names from the
  evidence, and Russian/English follows the evidence language.
- **Geometry.** No overlaps, no cards across the lunch gap, and every observed
  stretch is covered.

## What still hurts

- **Window boundaries split one intent.** Design review 13:35–14:20 was split at
  14:00; release notes 14:40–15:30 split at 15:00; planning split at 16:00.
  With 15-minute windows the coding block became six 12-minute cards instead of
  two or three. This is structural: cards cannot merge across windows.
- **The prompt asks for 30–60 minute cards while the default window is 15
  minutes.** The model can never satisfy that preference at the default
  setting.
- **A repeated screen still needs a little inference.** `until` fixes the
  duration, but the model still decides whether a long unchanged screen is
  work, a break or idle from the surrounding context.
- **Provider flakiness is real.** Empty replies disappeared after raising the
  token budget, but a production loop still benefits from a fallback (plain
  JSON mode or a second provider) and from retrying failed windows on later
  ticks.

## Edge cases

`edge-cases.json` was replayed with mock first: 23 samples generated, 19 stored;
the four `1Password` / `*bank*` frames were dropped before SQLite, and five idle
frames were kept.

A real-model run over 09:00–10:00 produced six cards from the 19 stored frames
with zero errors. The privacy gaps stayed uncovered, the 10-minute idle stretch
became an `idle` card, the 3-minute X check became an inline distraction inside
the surrounding work card, and the Telegram chat became `personal`. The
8-minute unreadable stretch was split into two short work cards from the known
app/window rather than a `system` card: it did not invent screen content, but
the boundary between "known app with no text" and "system" is softer than the
scenario's expectation.

## Recommendations

1. Raise the default `journal.windowMinutes` to 30 or 60. The 60-minute run is
   the best quality/cost point and matches the prompt.
2. Add a post-pass that merges adjacent cards with the same category, primary
   app and a near-identical title across a window boundary (up to 60 minutes).
   The design review and release notes are obvious candidates.
3. Keep the repair evidence and the `until` field; both are correctness fixes,
   not prompt polish.
4. Consider a provider fallback when `first_text()` is empty. The current retry
   is enough most of the time, but one full window was lost in the baseline.
5. Run the text pass separately before changing the segmentation prompt: the
   cards-pass text is already usable, and the text pass doubles call count.

## Reproduce

```sh
python3 scripts/render-scenario.py fixtures/scenarios/office-day.json \
    --out /tmp/timetrace-lab/office-day.json --screens /tmp/timetrace-lab/screens

OPENCODE_GO_API_KEY=... cargo run -p timetrace-daemon -- \
    --data-dir /tmp/timetrace-lab/run \
    scenario /tmp/timetrace-lab/office-day.json --fresh \
    --llm genai --model opencode_go::deepseek-v4.1-flash \
    --window-minutes 60 --no-text-pass \
    --out /tmp/timetrace-lab/report.json

python3 scripts/evaluate-scenario.py fixtures/scenarios/office-day.json \
    /tmp/timetrace-lab/report.json --out /tmp/timetrace-lab/report.md
```

Raw per-run reports: [`office-day-30-baseline.md`](office-day-30-baseline.md),
[`office-day-30-fixed.md`](office-day-30-fixed.md),
[`office-day-60-fixed.md`](office-day-60-fixed.md),
[`office-day-15-morning.md`](office-day-15-morning.md).
