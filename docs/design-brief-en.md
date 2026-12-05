# Timetrace — Design Brief

**What it is:** a local-first personal time diary for macOS. It captures screen activity, turns it into LLM-generated activity cards, and keeps everything on your machine.

**Who it is for:** one person on a Mac who wants to understand where the day went without manual tracking, and values privacy and calm tools over productivity scores.

## Main functionality

- **Automatic capture** — screen, active window, URL and accessibility text; excluded apps and URLs are never stored.
- **Daily journal** — 15-minute windows become editable activity cards with category, summary, facts and distractions; cards can be locked or regenerated.
- **Day view** — 04:00–03:00 timeline of cards, raw observations and gaps, plus statistics, focus, distractions and a day recap.
- **Week view** — seven-day bars, category and app breakdowns, hourly heatmap.
- **Timeline and search** — raw frames with screenshots and full-text search over screen text.
- **Focus** — one active intention, with a live relation of the current screen (supports / other work / break / possible distraction) and confidence.
- **Meetings** — detected call windows and user notes; no audio or transcripts.
- **Settings** — permissions, capture, model, exclusions, retention and categories.
- **Architecture** — native client plus a local engine over HTTP; future web or Android clients can reuse the API.

## Goals

- Understand the day in under a minute.
- Show where time actually went, without manual tracking.
- Make correction effortless: rename, recategorize, lock.
- Build trust through evidence, transparency and local-first privacy.
- Stay calm, factual and non-judgmental.
- Keep dense data scannable and system states honest.
- Feel native to macOS and be ready for future clients.

## Non-goals

Team monitoring, billing or timesheets, productivity scores or gamification, audio capture or transcripts, cloud sync or social features.

## Scope

Six screens plus the app shell: **Day, Week, Timeline, Focus, Meetings, Settings**. macOS first, dark theme, minimum window 1080×680.