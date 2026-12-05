#!/bin/sh
# Builds Timetrace and installs it as ~/Applications/Timetrace.app.
#
#   scripts/install-app.sh                  release build, bundle, ad-hoc sign, launch
#   scripts/install-app.sh --debug          debug build (faster to build, slower to run)
#   scripts/install-app.sh --no-open        don't launch after installing
#   scripts/install-app.sh --no-updater     don't install the LaunchAgent that keeps the
#                                           bundle in step with this tree (see autoupdate.sh)
#   scripts/install-app.sh --keep-running   replace the bundle without quitting the running
#                                           copy; the new build takes over at its next launch.
#                                           Used by autoupdate.sh so an update never interrupts
#                                           a session.
set -eu
cd "$(dirname "$0")/.."
repo=$PWD

profile=release
launch=1
updater=1
keep_running=0
for arg in "$@"; do
  case "$arg" in
    --debug) profile=debug ;;
    --no-open) launch=0 ;;
    --no-updater) updater=0 ;;
    --keep-running) keep_running=1; launch=0 ;;
    *) echo "unknown flag: $arg" >&2; exit 2 ;;
  esac
done

if [ "$profile" = release ]; then
  cargo build --release -p timetrace-daemon -p timetrace-launcher
  engine=target/release/timetrace
  launcher=target/release/timetrace-launcher
  ( cd apps/desktop && cargo build --release )
  desktop=apps/desktop/target/release/timetrace-desktop
else
  cargo build -p timetrace-daemon -p timetrace-launcher
  engine=target/debug/timetrace
  launcher=target/debug/timetrace-launcher
  ( cd apps/desktop && cargo build )
  desktop=apps/desktop/target/debug/timetrace-desktop
fi

app_dir="${TIMETRACE_APP_DIR:-$HOME/Applications}"
app="$app_dir/Timetrace.app"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
version=${version:-0.1.0}

# Quit the copy that is running before replacing it. The launcher owns the engine and the
# desktop client, so stopping the client lets the launcher shut the engine down cleanly.
# `--keep-running` leaves everything alone: mv swaps the directory entry and the live process
# keeps its old inode, so an update never closes the window someone is reading.
if [ "$keep_running" = 0 ] && [ -x "$app/Contents/MacOS/Timetrace" ]; then
  pkill -f "$app/Contents/MacOS/timetrace-desktop" 2>/dev/null || true
  sleep 1
  pkill -f "$app/Contents/MacOS/Timetrace$" 2>/dev/null || true
  pkill -f "$app/Contents/MacOS/timetrace-engine" 2>/dev/null || true
  sleep 0.3
fi

if [ "$keep_running" = 1 ]; then
  mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
  # `mv` swaps the directory entry; the running process keeps the old inode. Truncating the
  # file it is executing would not be safe.
  for pair in "engine:timetrace-engine" "desktop:timetrace-desktop" "launcher:Timetrace"; do
    src_var=${pair%%:*}; dst=${pair#*:}
    eval "src=\$$src_var"
    cp "$src" "$app/Contents/MacOS/$dst.new"
    chmod +x "$app/Contents/MacOS/$dst.new"
    mv -f "$app/Contents/MacOS/$dst.new" "$app/Contents/MacOS/$dst"
  done
else
  rm -rf "$app"
  mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
  cp "$engine" "$app/Contents/MacOS/timetrace-engine"
  cp "$desktop" "$app/Contents/MacOS/timetrace-desktop"
  cp "$launcher" "$app/Contents/MacOS/Timetrace"
  chmod +x "$app/Contents/MacOS/Timetrace" \
    "$app/Contents/MacOS/timetrace-engine" \
    "$app/Contents/MacOS/timetrace-desktop"
fi

cp packaging/macos/Info.plist "$app/Contents/Info.plist"
/usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString $version" "$app/Contents/Info.plist" 2>/dev/null || true
/usr/libexec/PlistBuddy -c "Set :CFBundleVersion $version" "$app/Contents/Info.plist" 2>/dev/null || true

# The build stamp is how autoupdate.sh knows what the bundle was made from: the commit, the
# version, and a timestamp newer than every source file it was built from.
commit=$(git rev-parse --short HEAD 2>/dev/null || echo unknown)
printf 'version=%s\ncommit=%s\nprofile=%s\nbuilt=%s\n' \
  "$version" "$commit" "$profile" "$(date -u +%Y-%m-%dT%H:%M:%SZ)" \
  > "$app/Contents/Resources/build-stamp"

# TCC stores the app's designated requirement. An ad-hoc signature's default
# requirement is the build's cdhash, so every rebuild invalidates Accessibility
# and Screen Recording. Give each executable an explicit, identifier-based
# requirement instead: the requirement stays the same while the code changes.
# The native launcher is the responsible process, so its `com.rimgro.timetrace`
# requirement is the one TCC keeps.
if command -v codesign >/dev/null 2>&1; then
  codesign --force --sign - --identifier com.rimgro.timetrace.engine \
    --requirements '=designated => identifier "com.rimgro.timetrace.engine"' \
    "$app/Contents/MacOS/timetrace-engine" >/dev/null 2>&1 ||
    echo "codesign failed for timetrace-engine" >&2
  codesign --force --sign - --identifier com.rimgro.timetrace.desktop \
    --requirements '=designated => identifier "com.rimgro.timetrace.desktop"' \
    "$app/Contents/MacOS/timetrace-desktop" >/dev/null 2>&1 ||
    echo "codesign failed for timetrace-desktop" >&2
  # Sign the bundle last: this covers the launcher (the main executable) and seals
  # the resources without re-signing the nested binaries.
  codesign --force --sign - --identifier com.rimgro.timetrace \
    --requirements '=designated => identifier "com.rimgro.timetrace"' \
    "$app" >/dev/null 2>&1 ||
    echo "codesign failed for the app bundle; it may still run unsigned" >&2
  codesign --verify --deep --strict "$app" >/dev/null 2>&1 ||
    echo "warning: codesign verification failed; the app still runs" >&2
fi

# Follow this checkout from now on: a LaunchAgent rebuilds and relaunches the bundle when the
# tree moves ahead of it. The updater calls this script with --no-updater, so installing from
# the updater cannot boot itself out from under the rebuild.
if [ "$updater" = 1 ]; then
  "$repo/scripts/autoupdate.sh" --install-agent ||
    echo "could not install the updater agent; run scripts/autoupdate.sh --install-agent" >&2
fi

echo "Installed $app ($profile build, $commit)"
if [ "$launch" = 1 ]; then
  open "$app"
  echo "Timetrace is starting. The day view opens when the engine is healthy."
  echo "Logs: ~/Library/Logs/Timetrace/. Data: ~/Library/Application Support/Timetrace."
fi