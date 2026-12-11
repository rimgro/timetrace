#!/usr/bin/env python3
"""Render mock screenshots for a Timetrace scenario.

The journal model only sees text, but the desktop client and the inspector show
the PNGs. This script makes a scenario look like a real captured day without
recording anyone's screen.

Usage:
    python3 scripts/render-scenario.py fixtures/scenarios/office-day.json \
        --out /tmp/timetrace-lab/office-day.json \
        --screens /tmp/timetrace-lab/screens
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

W, H = 1440, 900
MONO = "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf"
MONO_BOLD = "/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf"
SANS = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"
SANS_BOLD = "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"

THEME = {
    "Code": ("#16181d", "#7ee787", "#2f81f7"),
    "Terminal": ("#101014", "#d2a8ff", "#3fb950"),
    "Chrome": ("#1b1d23", "#ffa657", "#58a6ff"),
    "Safari": ("#1b1d23", "#ffa657", "#58a6ff"),
    "GitHub": ("#0d1117", "#7ee787", "#58a6ff"),
    "Slack": ("#1a1025", "#e3b341", "#d2a8ff"),
    "Telegram": ("#17212b", "#6ab2f2", "#2b5278"),
    "Figma": ("#1e1e1e", "#f24e1e", "#a259ff"),
    "Notion": ("#191919", "#e6e6e6", "#9b9b9b"),
    "Zoom": ("#1c1c1e", "#4ea1ff", "#2d8cff"),
    "Mail": ("#1c1c1e", "#4ea1ff", "#ff453a"),
    "Calendar": ("#1c1c1e", "#4ea1ff", "#ff375f"),
    "YouTube": ("#181818", "#ff0000", "#ffffff"),
    "X": ("#000000", "#e7e9ea", "#1d9bf0"),
    "Spotify": ("#121212", "#1db954", "#ffffff"),
    "Maps": ("#1d2c22", "#8ab4f8", "#34a853"),
}


def font(path: str, size: int) -> ImageFont.FreeTypeFont:
    try:
        return ImageFont.truetype(path, size)
    except OSError:
        return ImageFont.load_default()


def accent_for(app: str) -> tuple[str, str, str]:
    return THEME.get(app, ("#16181d", "#c9d1d9", "#58a6ff"))


def screen_key(screen: dict) -> str:
    basis = json.dumps(
        {
            "app": screen.get("app"),
            "window": screen.get("window"),
            "url": screen.get("url"),
            "document": screen.get("document"),
            "lines": screen.get("lines", []),
        },
        ensure_ascii=False,
        sort_keys=True,
    )
    return hashlib.sha1(basis.encode("utf-8")).hexdigest()[:16]


def wrap(draw: ImageDraw.ImageDraw, text: str, fnt, width: int) -> list[str]:
    if not text:
        return [""]
    words = text.split(" ")
    lines: list[str] = []
    current = ""
    for word in words:
        candidate = f"{current} {word}".strip()
        if draw.textlength(candidate, font=fnt) <= width:
            current = candidate
        else:
            if current:
                lines.append(current)
            current = word
    if current:
        lines.append(current)
    return lines


def render(screen: dict, path: Path) -> None:
    app = screen.get("app") or "App"
    window = screen.get("window") or ""
    url = screen.get("url") or ""
    document = screen.get("document") or ""
    lines = [str(x) for x in screen.get("lines", [])]
    bg, fg, accent = accent_for(app)

    img = Image.new("RGB", (W, H), bg)
    d = ImageDraw.Draw(img)
    f_title = font(SANS_BOLD, 22)
    f_small = font(SANS, 16)
    f_mono = font(MONO, 20)
    f_mono_small = font(MONO, 17)

    # Window chrome.
    d.rectangle([0, 0, W, 64], fill="#0b0c0f")
    for i, color in enumerate(["#ff5f57", "#febc2e", "#28c840"]):
        d.ellipse([22 + i * 26, 24, 40 + i * 26, 42], fill=color)
    d.text((110, 18), app, font=f_title, fill=fg)
    d.text((110 + d.textlength(app, font=f_title) + 18, 22), window, font=f_small, fill="#8b949e")

    # Sidebar.
    d.rectangle([0, 64, 250, H], fill="#0d1015")
    nav = ["Search", "Files", "Recent", "Pinned", "Settings"]
    if app in {"Slack", "Telegram"}:
        nav = ["# design", "# backend", "# random", "DMs", "Threads"]
    elif app in {"Chrome", "Safari", "GitHub"}:
        nav = ["Back", "Forward", "Reload", "Bookmarks", "History"]
    elif app == "Figma":
        nav = ["Pages", "Layers", "Assets", "Comments", "History"]
    elif app == "Zoom":
        nav = ["Participants", "Chat", "Share", "Notes", "Apps"]
    y = 96
    for item in nav:
        d.rounded_rectangle([18, y, 232, y + 38], radius=8, fill="#161b22" if item != nav[0] else accent)
        d.text((36, y + 9), item, font=f_small, fill="#0b0c0f" if item == nav[0] else "#c9d1d9")
        y += 48

    # URL bar / document banner.
    top = 96
    if url:
        d.rounded_rectangle([280, 84, W - 40, 126], radius=10, fill="#0d1015")
        d.text((300, 94), url, font=f_mono_small, fill=accent)
        top = 150
    if document:
        d.text((280, top), document, font=f_small, fill="#8b949e")
        top += 30

    # Main content: editor-like lines with line numbers for Code/Terminal.
    x = 280
    y = top + 10
    line_no = 1
    for raw in lines:
        for wrapped in wrap(d, raw, f_mono, W - x - 80):
            if app in {"Code", "Terminal"}:
                d.text((x - 42, y + 2), f"{line_no:>3}", font=f_mono_small, fill="#484f58")
                line_no += 1
            color = fg
            lowered = wrapped.lower()
            if any(k in lowered for k in ("error", "failed", "ошибка", "не удалось")):
                color = "#ff7b72"
            elif any(k in lowered for k in ("ok", "passed", "done", "готово")):
                color = "#7ee787"
            elif any(k in lowered for k in ("warning", "todo", "deprecated")):
                color = "#d29922"
            elif wrapped.strip().startswith(("#", "//", "--")):
                color = "#8b949e"
            d.text((x, y), wrapped, font=f_mono, fill=color)
            y += 30
            if y > H - 100:
                break
        if y > H - 100:
            break

    # Bottom status bar.
    d.rectangle([0, H - 34, W, H], fill="#0b0c0f")
    status = f"{app}  ·  scenario replay  ·  {window[:90]}"
    d.text((18, H - 27), status, font=f_mono_small, fill="#6e7681")

    path.parent.mkdir(parents=True, exist_ok=True)
    img.save(path, "PNG", optimize=True)


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("scenario", type=Path)
    parser.add_argument("--out", type=Path, help="rendered scenario JSON")
    parser.add_argument("--screens", type=Path, required=True, help="directory for PNGs")
    args = parser.parse_args()

    scenario = json.loads(args.scenario.read_text(encoding="utf-8"))
    out = args.out or args.scenario.with_suffix(".rendered.json")
    screens = args.screens.resolve()
    screens.mkdir(parents=True, exist_ok=True)

    rendered = 0
    for segment in scenario.get("segments", []):
        for screen in segment.get("screens", []):
            key = screen_key(screen)
            path = screens / f"{key}.png"
            if not path.exists():
                render(screen, path)
                rendered += 1
            screen["snapshot"] = os.path.relpath(path, out.parent.resolve())

    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(scenario, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"rendered {rendered} new screens into {screens}")
    print(f"scenario: {out}")


if __name__ == "__main__":
    main()
