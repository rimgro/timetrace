#!/usr/bin/env python3
"""Version bookkeeping for Timetrace releases.

The version lives in several files because the engine, the launcher, the Rune
client and the macOS bundle each have their own manifest. This script keeps
them, and the two Cargo lockfiles, in one line.

    scripts/release.py latest                 # newest v* tag, without the v
    scripts/release.py next patch             # print the next version
    scripts/release.py set 0.2.0              # write 0.2.0 everywhere
    scripts/release.py set 0.2.0 --check      # exit 1 when files differ
    scripts/release.py bump minor             # write and print the next version

`release.yml` calls this; so can a human before tagging by hand.
"""

from __future__ import annotations

import argparse
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

SEMVER = re.compile(
    r"^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)"
    r"(?:-([0-9A-Za-z.-]+))?(?:\+([0-9A-Za-z.-]+))?$"
)

# Manifest that holds the version outside the workspace inheritance.
MANIFESTS = [
    ("Cargo.toml", "workspace.package"),
    ("crates/launcher/Cargo.toml", "package"),
    ("apps/desktop/Cargo.toml", "package"),
]

LOCKS = ["Cargo.lock", "apps/desktop/Cargo.lock"]
LOCK_PACKAGES = {
    "timetrace-core",
    "timetrace-capture",
    "timetrace-daemon",
    "timetrace-launcher",
    "timetrace-updater",
    "timetrace-desktop",
}

INFO_PLIST = Path("packaging/macos/Info.plist")


def parse(value: str) -> re.Match[str]:
    value = value.strip().removeprefix("v")
    match = SEMVER.match(value)
    if not match:
        raise SystemExit(f"not a semver version: {value!r} (expected 1.2.3 or 1.2.3-rc.1)")
    return match


def latest_tag() -> str:
    try:
        tags = subprocess.run(
            ["git", "tag", "--list", "v*"],
            cwd=ROOT,
            check=True,
            capture_output=True,
            text=True,
        ).stdout.splitlines()
    except (subprocess.CalledProcessError, FileNotFoundError):
        tags = []
    versions = []
    for tag in tags:
        value = tag.strip().removeprefix("v")
        if SEMVER.match(value):
            versions.append(value)
    if not versions:
        return "0.0.0"
    versions.sort(key=version_key)
    return versions[-1]


def version_key(value: str) -> tuple:
    match = parse(value)
    major, minor, patch = (int(match.group(i)) for i in range(1, 4))
    pre = match.group(4)
    # A release sorts after every prerelease of the same number.
    return (major, minor, patch, 0 if pre else 1, pre or "")


def next_version(level: str, current: str) -> str:
    base = current.split("-", 1)[0]
    major, minor, patch = (int(part) for part in base.split("."))
    if level == "major":
        return f"{major + 1}.0.0"
    if level == "minor":
        return f"{major}.{minor + 1}.0"
    if level == "patch":
        return f"{major}.{minor}.{patch + 1}"
    raise SystemExit(f"unknown level: {level}")


def set_section_version(path: Path, section: str, version: str) -> str:
    text = path.read_text()
    header = f"[{section}]"
    start = text.find(header)
    if start < 0:
        raise SystemExit(f"{path}: no {header}")
    end = text.find("\n[", start + len(header))
    block = text[start:] if end < 0 else text[start:end]
    updated, count = re.subn(
        r'(?m)^version\s*=\s*"[^"]*"',
        f'version = "{version}"',
        block,
        count=1,
    )
    if count != 1:
        raise SystemExit(f"{path}: no version in {header}")
    return text[:start] + updated + ("" if end < 0 else text[end:])


def set_lock_versions(path: Path, version: str) -> str:
    if not path.exists():
        return ""
    text = path.read_text()
    pattern = re.compile(
        r'(\[\[package\]\]\nname = "([^"]+)"\nversion = ")[^"]+(")'
    )

    def replace(match: re.Match[str]) -> str:
        if match.group(2) in LOCK_PACKAGES:
            return f"{match.group(1)}{version}{match.group(3)}"
        return match.group(0)

    return pattern.sub(replace, text)


def set_plist_version(version: str) -> str:
    path = ROOT / INFO_PLIST
    if not path.exists():
        return ""
    text = path.read_text()
    numeric = version.split("-", 1)[0]
    text = re.sub(
        r"(<key>CFBundleShortVersionString</key>\s*<string>)[^<]*(</string>)",
        rf"\g<1>{version}\g<2>",
        text,
        count=1,
    )
    text = re.sub(
        r"(<key>CFBundleVersion</key>\s*<string>)[^<]*(</string>)",
        rf"\g<1>{numeric}\g<2>",
        text,
        count=1,
    )
    return text


def write_version(version: str, check: bool) -> None:
    parse(version)
    changed: list[Path] = []
    manifests_changed: list[Path] = []
    for relative, section in MANIFESTS:
        path = ROOT / relative
        before = path.read_text()
        after = set_section_version(path, section, version)
        if after != before:
            changed.append(path)
            manifests_changed.append(path)
            if not check:
                path.write_text(after)
    for relative in LOCKS:
        path = ROOT / relative
        before = path.read_text() if path.exists() else ""
        after = set_lock_versions(path, version)
        if after != before:
            changed.append(path)
            if not check:
                path.write_text(after)
    plist = set_plist_version(version)
    if plist:
        path = ROOT / INFO_PLIST
        if plist != path.read_text():
            changed.append(path)
            if not check:
                path.write_text(plist)
    # Lockfiles and Info.plist are derivable, and a tag can legitimately be cut
    # before the bundle metadata is bumped. Only manifests decide whether the
    # tree really is at `version`.
    if check and manifests_changed:
        listed = ", ".join(str(path.relative_to(ROOT)) for path in manifests_changed)
        raise SystemExit(f"version files are not at {version}: {listed}")
    if not check:
        for path in changed:
            print(f"updated {path.relative_to(ROOT)}", file=sys.stderr)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)

    sub.add_parser("latest")
    next_parser = sub.add_parser("next")
    next_parser.add_argument("level", choices=["major", "minor", "patch"])
    set_parser = sub.add_parser("set")
    set_parser.add_argument("version")
    set_parser.add_argument("--check", action="store_true")
    bump_parser = sub.add_parser("bump")
    bump_parser.add_argument("level", choices=["major", "minor", "patch"])

    args = parser.parse_args()
    if args.command == "latest":
        print(latest_tag())
    elif args.command == "next":
        print(next_version(args.level, latest_tag()))
    elif args.command == "set":
        write_version(args.version.removeprefix("v"), args.check)
        if not args.check:
            print(args.version.removeprefix("v"))
    elif args.command == "bump":
        version = next_version(args.level, latest_tag())
        write_version(version, check=False)
        print(version)


if __name__ == "__main__":
    main()
