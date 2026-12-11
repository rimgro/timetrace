#!/usr/bin/env python3
"""Compare a Timetrace scenario replay with its hand-written ground truth.

Usage:
    python3 scripts/evaluate-scenario.py fixtures/scenarios/office-day.json \
        /tmp/timetrace-lab/office-day-genai30.json --out /tmp/timetrace-lab/report.md
"""

from __future__ import annotations

import argparse
import statistics
from collections import defaultdict
from datetime import datetime, timedelta, timezone
from pathlib import Path

from dateutil import parser as dtparser  # type: ignore


def parse_dt(value: str, day, offset_minutes: int) -> datetime:
    value = value.strip()
    if "T" in value or value.endswith("Z") or "+" in value[10:]:
        dt = dtparser.isoparse(value)
        return dt
    hour, minute = (int(x) for x in value.split(":")[:2])
    return datetime(
        day.year, day.month, day.day, hour, minute, tzinfo=timezone.utc
    ) - timedelta(minutes=offset_minutes)


def iso(value: str) -> datetime:
    return dtparser.isoparse(value)


def minutes(delta: timedelta) -> float:
    return delta.total_seconds() / 60.0


def overlap(a_start, a_end, b_start, b_end) -> float:
    return max(0.0, minutes(min(a_end, b_end) - max(a_start, b_start)))


def union(intervals):
    if not intervals:
        return []
    ordered = sorted(intervals, key=lambda x: x[0])
    merged = [list(ordered[0])]
    for start, end in ordered[1:]:
        if start <= merged[-1][1]:
            merged[-1][1] = max(merged[-1][1], end)
        else:
            merged.append([start, end])
    return [(start, end) for start, end in merged]


def union_minutes(intervals) -> float:
    return sum(minutes(end - start) for start, end in union(intervals))


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("scenario", type=Path)
    ap.add_argument("report", type=Path)
    ap.add_argument("--out", type=Path)
    args = ap.parse_args()

    scenario = __import__("json").loads(args.scenario.read_text(encoding="utf-8"))
    report = __import__("json").loads(args.report.read_text(encoding="utf-8"))
    day = datetime.fromisoformat(report["day"]).date()
    offset = scenario.get("utcOffsetMinutes", 0)

    expected = []
    for segment in scenario["segments"]:
        start = parse_dt(segment["start"], day, offset)
        end = parse_dt(segment["end"], day, offset)
        if end <= start:
            end += timedelta(days=1)
        expected.append(
            {
                "start": start,
                "end": end,
                "intent": segment.get("intent", ""),
                "category": segment.get("category", ""),
                "idle": segment.get("idle", False),
            }
        )
    expected.sort(key=lambda x: x["start"])

    range_from = (report.get("range") or {}).get("from")
    range_to = (report.get("range") or {}).get("to")
    if range_from and range_to:
        low, high = iso(range_from), iso(range_to)
        clipped = []
        for segment in expected:
            start = max(segment["start"], low)
            end = min(segment["end"], high)
            if end > start:
                clipped.append({**segment, "start": start, "end": end})
        expected = clipped

    cards = [
        {
            "start": iso(c["start"]),
            "end": iso(c["end"]),
            "title": c.get("userTitle") or c["title"],
            "category": c.get("userCategory") or c.get("category", ""),
            "active": c.get("activeMinutes", 0),
            "apps": c.get("apps", {}),
            "distractions": c.get("distractions", []),
            "summary": c.get("summary", ""),
        }
        for c in report["journal"]["cards"]
    ]

    if range_from and range_to:
        cards = [c for c in cards if overlap(c["start"], c["end"], low, high) > 0]

    lines = []
    add = lines.append
    add(f"# Scenario replay: {scenario.get('name', args.scenario.stem)}")
    add("")
    add(f"- model: `{report['model']}`")
    add(f"- provider: `{report['provider']}`")
    add(f"- window: {report['windowMinutes']} min, text pass: {report['textPass']}")
    add(f"- frames: {report['frames']} (stored {report['stored']})")
    add(f"- cards: {len(cards)}")
    add(f"- expected segments: {len(expected)}")
    add("")

    # Telemetry.
    runs = report.get("runs", [])
    by_kind = defaultdict(list)
    for run in runs:
        by_kind[run["kind"]].append(run)
    add("## LLM telemetry")
    add("")
    add("| kind | calls | ok | failed | median ms | max ms |")
    add("|---|---|---|---|---|---|")
    for kind, rows in sorted(by_kind.items()):
        latencies = [r["latencyMs"] for r in rows if r["ok"]]
        add(
            f"| {kind} | {len(rows)} | {sum(1 for r in rows if r['ok'])} | "
            f"{sum(1 for r in rows if not r['ok'])} | "
            f"{int(statistics.median(latencies)) if latencies else 0} | "
            f"{max(latencies) if latencies else 0} |"
        )
    errors = [r for r in runs if not r["ok"]]
    if errors:
        add("")
        add("Errors:")
        for run in errors:
            add(f"- `{run['kind']}`: {run.get('error')}")
    add("")

    windows = report.get("windows", [])
    statuses = defaultdict(int)
    for window in windows:
        statuses[window["status"]] += 1
    add("## Windows")
    add("")
    add(", ".join(f"`{k}` {v}" for k, v in sorted(statuses.items())) or "none")
    failed = [w for w in windows if w["status"] == "failed"]
    if failed:
        add("")
        for window in failed:
            add(f"- FAILED {window['startAt']} .. {window['endAt']}: {window.get('error')}")
    add("")

    # Category and intent overlap.
    cat_minutes = defaultdict(float)
    expected_minutes = defaultdict(float)
    for segment in expected:
        expected_minutes[segment["category"]] += minutes(segment["end"] - segment["start"])
    for card in cards:
        for segment in expected:
            m = overlap(card["start"], card["end"], segment["start"], segment["end"])
            if m:
                cat_minutes[(segment["category"], card["category"])] += m

    add("## Expected category vs actual category (minutes of overlap)")
    add("")
    add("| expected | actual | minutes |")
    add("|---|---|---|")
    for (exp, act), m in sorted(cat_minutes.items(), key=lambda x: -x[1]):
        add(f"| {exp} | {act} | {m:.0f} |")
    add("")

    # Summary metrics.
    total_expected = sum(expected_minutes.values())
    correct = sum(m for (exp, act), m in cat_minutes.items() if exp == act)
    card_minutes = sum(minutes(c["end"] - c["start"]) for c in cards)
    system_cards = [c for c in cards if c["category"] == "system"]
    no_data_titles = [
        c
        for c in cards
        if any(
            marker in c["title"].lower()
            for marker in ("нечитаем", "без описания", "нет данных", "unreadable", "no data")
        )
    ]
    expected_union = union([(s["start"], s["end"]) for s in expected])
    card_union = union([(c["start"], c["end"]) for c in cards])
    covered = 0.0
    for a_start, a_end in card_union:
        for b_start, b_end in expected_union:
            covered += overlap(a_start, a_end, b_start, b_end)
    durations = [minutes(c["end"] - c["start"]) for c in cards]
    add("## Summary")
    add("")
    add(f"- expected activity: {total_expected:.0f} min in {len(expected)} segments")
    add(f"- cards: {len(cards)}, total card time: {card_minutes:.0f} min")
    add(f"- category accuracy (time-weighted): {correct / total_expected * 100:.0f}%")
    add(f"- coverage of expected activity: {covered / total_expected * 100:.0f}%")
    add(f"- system cards: {len(system_cards)} ({sum(minutes(c['end'] - c['start']) for c in system_cards):.0f} min)")
    add(f"- no-data / unreadable titles: {len(no_data_titles)}")
    if durations:
        add(f"- card duration: min {min(durations):.0f}, median {statistics.median(durations):.0f}, max {max(durations):.0f} min")
    add("")

    # Per-segment coverage.
    add("## Expected segments")
    add("")
    add("| start | end | expected | category | cards | covered | dominant card |")
    add("|---|---|---|---|---|---|---|")
    for segment in expected:
        covering = []
        for card in cards:
            m = overlap(card["start"], card["end"], segment["start"], segment["end"])
            if m > 0:
                covering.append((m, card))
        covering.sort(key=lambda x: -x[0])
        covered = sum(m for m, _ in covering)
        total = minutes(segment["end"] - segment["start"])
        dominant = covering[0][1]["title"] if covering else "—"
        add(
            f"| {segment['start']:%H:%M} | {segment['end']:%H:%M} | {segment['intent']} | "
            f"{segment['category']} | {len(covering)} | {covered:.0f}/{total:.0f} min | "
            f"{dominant} |"
        )
    add("")

    # Card purity: how much of each card sits inside its dominant expected segment.
    add("## Generated cards")
    add("")
    add("| start | end | min | category | title | dominant expected | purity |")
    add("|---|---|---|---|---|---|---|")
    for card in cards:
        best = None
        for segment in expected:
            m = overlap(card["start"], card["end"], segment["start"], segment["end"])
            if best is None or m > best[0]:
                best = (m, segment)
        duration = minutes(card["end"] - card["start"])
        purity = (best[0] / duration * 100) if best and duration else 0
        dominant = best[1]["intent"] if best and best[0] > 0 else "—"
        add(
            f"| {card['start']:%H:%M} | {card['end']:%H:%M} | {duration:.0f} | "
            f"{card['category']} | {card['title']} | {dominant} | {purity:.0f}% |"
        )
    add("")

    # Distractions that stayed inside cards.
    inline = []
    for card in cards:
        for distraction in card.get("distractions", []):
            inline.append((card["title"], distraction.get("title", "")))
    if inline:
        add("## Inline distractions")
        add("")
        for card_title, title in inline:
            add(f"- `{card_title}` → {title}")
        add("")

    recap = report.get("recap")
    if recap:
        add("## Recap")
        add("")
        add(recap.get("summary", ""))
        add("")
        for item in recap.get("done", []):
            add(f"- done: {item}")
        for item in recap.get("next", []):
            add(f"- next: {item}")
        add("")

    text = "\n".join(lines) + "\n"
    if args.out:
        args.out.parent.mkdir(parents=True, exist_ok=True)
        args.out.write_text(text, encoding="utf-8")
        print(args.out)
    else:
        print(text)


if __name__ == "__main__":
    main()
