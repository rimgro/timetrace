#!/usr/bin/env python3
"""Export the desktop fixture snapshot from a running Timetrace API.

The Rune client can run headlessly against a frozen snapshot:
    TIMETRACE_FIXTURE=day.json cargo run -- --scene day --snap day.png

Usage:
    python3 scripts/export-snapshot.py --day 2026-12-03 --out /tmp/day.json
    python3 scripts/export-snapshot.py --day 2026-12-03 --screen week --out /tmp/week.json
"""

from __future__ import annotations

import argparse
import json
import urllib.request
from pathlib import Path


def get(base: str, path: str):
    with urllib.request.urlopen(base + path, timeout=30) as response:
        return json.load(response)


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--base", default="http://127.0.0.1:7788")
    ap.add_argument("--day", required=True)
    ap.add_argument("--screen", default="day", choices=["day", "week", "timeline", "focus", "meetings", "settings", "inspector"])
    ap.add_argument(
        "--granted",
        action="store_true",
        help="mark capture permissions granted so a fixture screenshot does not show the onboarding banner",
    )
    ap.add_argument("--out", type=Path, required=True)
    args = ap.parse_args()

    base = args.base.rstrip("/")
    day = get(base, f"/v1/journal/day?day={args.day}")
    status = get(base, "/v1/status")
    timeline = get(base, f"/v1/journal/timeline?day={args.day}")
    if args.granted:
        status["permissions"] = {"accessibility": True, "screenRecording": True}
        status["captureEnabled"] = True
        status["captureBackend"] = "scenario"
        status["paused"] = False
        if timeline.get("lastAt"):
            status["lastFrameAt"] = timeline["lastAt"]
            status["lastJournalAt"] = timeline["lastAt"]
    frames = get(base, f"/v1/frames?day={args.day}&limit=200")

    snapshot = {
        "status": status,
        "day": day,
        "timeline": timeline,
        "dashboard": get(base, f"/v1/journal/week/dashboard?end={args.day}")
        if args.screen == "week"
        else None,
        "focus": get(base, "/v1/focus") if args.screen == "focus" else None,
        "meetings": get(base, f"/v1/meetings?day={args.day}")
        if args.screen == "meetings"
        else None,
        "settings": get(base, "/v1/settings") if args.screen == "settings" else None,
        "frames": frames[:8] if args.screen in {"day", "inspector"} else frames,
        "evidence": None,
    }
    if args.screen == "inspector" and day.get("cards"):
        card_id = day["cards"][0]["id"]
        evidence = get(base, f"/v1/journal/cards/{card_id}/evidence")
        snapshot["evidence"] = evidence.get("frames", [])

    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(snapshot, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(args.out)


if __name__ == "__main__":
    main()
