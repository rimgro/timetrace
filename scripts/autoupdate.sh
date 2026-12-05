#!/bin/sh
# Keeps the installed Timetrace.app in step with this checkout, on its own.
#
# The bundle in ~/Applications is the copy you open, and it is built from whatever the tree
# looked like the last time someone ran install-app.sh. Rebuilds therefore land in target/ and
# nowhere else, which reads exactly like "the update did not arrive". A LaunchAgent runs this
# script after a commit, after a cargo build, and every minute: if the checkout is newer than
# the installed copy, it rebuilds, re-bundles and signs it.
#
#   scripts/autoupdate.sh                  install the checkout if it is newer (launchd's entry)
#   scripts/autoupdate.sh --check          exit 0 if the bundle is current, 1 if it is stale
#   scripts/autoupdate.sh --status         installed vs. checkout, for a human
#   scripts/autoupdate.sh --now            rebuild and reinstall even if nothing changed, and
#                                          relaunch the app so the new build is the running one
#   scripts/autoupdate.sh --install-agent  write and load the LaunchAgent
#   scripts/autoupdate.sh --remove-agent   unload and delete it
#
# A tick that finds the app running installs with `install-app.sh --keep-running`: the bundle
# is replaced under the live process, so the open window is not closed just to pick up a
# rebuild. `--now` still relaunches, because a human asking for the update wants to see that
# build.
#
# Nothing here needs a server: the "update" is this working tree. Set TIMETRACE_REPO to point
# the agent at another checkout, TIMETRACE_APP_DIR to install elsewhere.
set -eu

repo=${TIMETRACE_REPO:-$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)}
repo=$(CDPATH= cd -- "$repo" && pwd)

app_dir=${TIMETRACE_APP_DIR:-$HOME/Applications}
app="$app_dir/Timetrace.app"
bin="$app/Contents/MacOS/Timetrace"
stamp="$app/Contents/Resources/build-stamp"
installer="$repo/scripts/install-app.sh"

state="${TIMETRACE_HOME:-$HOME/Library/Application Support/Timetrace}/updater"
log=${TIMETRACE_LOG:-$HOME/Library/Logs/Timetrace/autoupdate.log}
lock="$state/lock"
failed_file="$state/failed"
last_file="$state/last"
agent="$HOME/Library/LaunchAgents/com.rimgro.timetrace.updater.plist"
label=com.rimgro.timetrace.updater
# A tree that does not compile should not be rebuilt on every tick.
retry_seconds=1800

say() {
  mkdir -p "$(dirname "$log")"
  printf '%s %s\n' "$(date '+%Y-%m-%d %H:%M:%S')" "$*" >>"$log"
  if [ -t 1 ]; then printf '%s\n' "$*"; fi
  return 0
}

rotate() {
  [ -f "$log" ] || return 0
  size=$(wc -c <"$log" | tr -d ' ')
  if [ "$size" -gt 262144 ]; then
    tail -n 400 "$log" >"$log.tmp" && mv "$log.tmp" "$log"
  fi
  return 0
}

# The newest source file the bundle is built from: epoch and path, or nothing.
newest_source() {
  for root in \
    "$repo/Cargo.toml" "$repo/Cargo.lock" "$repo/rust-toolchain.toml" \
    "$repo/crates" "$repo/packaging/macos" \
    "$repo/apps/desktop/Cargo.toml" "$repo/apps/desktop/Cargo.lock" "$repo/apps/desktop/src"; do
    [ -e "$root" ] || continue
    find "$root" -type f \
      \( -name '*.rs' -o -name 'Cargo.toml' -o -name 'Cargo.lock' -o -name '*.sh' \
         -o -name 'Info.plist' -o -name 'Timetrace' -o -name '*.icns' -o -name '*.png' \) \
      -exec stat -f '%Fm %N' {} + 2>/dev/null
  done | sort -n | tail -1
}

newest_epoch() {
  newest_source | awk '{ print $1 }'
}

stamp_field() {
  [ -f "$stamp" ] || return 0
  sed -n "s/^$1=//p" "$stamp" | head -1
}

head_commit() {
  git -C "$repo" rev-parse --short HEAD 2>/dev/null || echo unknown
}

# {commit}:{newest source second} — changes when the tree changes, not when the clock moves.
fingerprint() {
  printf '%s:%s' "$(head_commit)" "$(newest_epoch)"
}

# Prints why the bundle is stale; returns non-zero when it is current.
stale_reason() {
  if [ ! -x "$bin" ]; then
    echo "Timetrace is not installed in $app_dir"
    return 0
  fi
  if [ ! -f "$stamp" ]; then
    echo "the installed copy has no build stamp"
    return 0
  fi
  installed_commit=$(stamp_field commit)
  current_commit=$(head_commit)
  if [ -n "$installed_commit" ] && [ "$installed_commit" != "$current_commit" ]; then
    echo "the checkout is at $current_commit, the bundle at $installed_commit"
    return 0
  fi
  built=$(stat -f %Fm "$stamp")
  newest=$(newest_epoch)
  # Fractional seconds: an edit in the same second as the build still counts.
  if [ -n "$newest" ] && [ "$(awk -v newest="$newest" -v built="$built" 'BEGIN { print (newest > built) ? 1 : 0 }')" = 1 ]; then
    echo "source is newer than the bundle"
    return 0
  fi
  return 1
}

recently_failed() {
  [ -f "$failed_file" ] || return 1
  read -r seen when <"$failed_file" || return 1
  [ "$seen" = "$1" ] || return 1
  now=$(date +%s)
  [ $((now - when)) -lt "$retry_seconds" ] || return 1
  say "this tree failed to build $(((now - when) / 60)) min ago; waiting before trying again"
  return 0
}

take_lock() {
  mkdir -p "$state"
  tries=0
  while ! mkdir "$lock" 2>/dev/null; do
    holder=$(cat "$lock/pid" 2>/dev/null || true)
    if [ -n "${holder:-}" ] && kill -0 "$holder" 2>/dev/null; then
      say "an update is already running (pid $holder); leaving it there"
      return 1
    fi
    rm -rf "$lock"
    tries=$((tries + 1))
    if [ "$tries" -gt 3 ]; then
      say "could not take the update lock at $lock"
      return 1
    fi
  done
  printf '%s\n' "$$" >"$lock/pid"
  trap 'rm -rf "$lock"' EXIT HUP INT TERM
  return 0
}

app_running() {
  pgrep -f "$app/Contents/MacOS/timetrace-desktop" >/dev/null 2>&1 && return 0
  pgrep -f "$app/Contents/MacOS/Timetrace$" >/dev/null 2>&1 && return 0
  return 1
}

stop_app() {
  pkill -f "$app/Contents/MacOS/timetrace-desktop" 2>/dev/null || true
  sleep 1
  pkill -f "$app/Contents/MacOS/Timetrace$" 2>/dev/null || true
  pkill -f "$app/Contents/MacOS/timetrace-engine" 2>/dev/null || true
  return 0
}

update() {
  reason=$1
  force=${2:-}
  relaunch=${3:-}
  fp=$(fingerprint)
  was_running=0
  if app_running; then was_running=1; fi
  was_installed=0
  if [ -x "$bin" ]; then was_installed=1; fi
  # A failed tree is left alone for half an hour, unless a human asked for this run.
  if [ "$force" != force ] && recently_failed "$fp"; then return 0; fi
  take_lock || return 0
  say "updating: $reason"
  # While the app is running, swap the bundle underneath it: no closed window, no lost state.
  # `--now` and a first install still relaunch, so a human sees the build they asked for.
  keep=
  if [ "$was_running" = 1 ] && [ "$relaunch" != relaunch ]; then
    keep=--keep-running
  fi
  if ! "$installer" --no-open --no-updater $keep >>"$log" 2>&1; then
    printf '%s %s\n' "$fp" "$(date +%s)" >"$failed_file"
    say "the build failed; the installed app is untouched (retrying in $((retry_seconds / 60)) min)"
    return 1
  fi
  rm -f "$failed_file"
  commit=$(stamp_field commit)
  if [ -n "${commit:-}" ]; then say "built $commit ($(stamp_field profile) profile)"; fi
  if [ -n "$keep" ]; then
    say "installed $(stamp_field version); the running copy keeps its window, the new build starts with its next launch"
    return 0
  fi
  # A first install or `--now`: start the new build here. Otherwise only where the app was
  # expected to be running (it was up before, or it starts at login).
  if [ "$was_running" = 1 ] || [ "$was_installed" = 0 ]; then
    if [ "$was_running" = 1 ]; then stop_app; fi
    open "$app"
    say "installed $(stamp_field version) and launched it"
  else
    say "installed $(stamp_field version); the next launch uses it"
  fi
}

note_current() {
  status="up to date at $(head_commit)"
  if [ -f "$last_file" ] && [ "$(cat "$last_file")" = "$status" ]; then return 0; fi
  mkdir -p "$state"
  printf '%s\n' "$status" >"$last_file"
  say "$status ($app)"
}

xml() {
  printf '%s' "$1" | sed -e 's/&/\&amp;/g' -e 's/</\&lt;/g' -e 's/>/\&gt;/g'
}

bootout_agent() {
  launchctl bootout "gui/$(id -u)/$label" 2>/dev/null || launchctl unload "$agent" 2>/dev/null || true
}

install_agent() {
  cargo_bin=$(command -v cargo 2>/dev/null || echo "$HOME/.cargo/bin/cargo")
  cargo_dir=$(dirname "$cargo_bin")
  path="$cargo_dir:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin"
  mkdir -p "$(dirname "$agent")"
  bootout_agent
  cat >"$agent" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>$label</string>
  <key>ProgramArguments</key>
  <array>
    <string>/bin/sh</string>
    <string>$(xml "$repo/scripts/autoupdate.sh")</string>
  </array>
  <key>EnvironmentVariables</key>
  <dict>
    <key>TIMETRACE_REPO</key><string>$(xml "$repo")</string>
    <key>TIMETRACE_APP_DIR</key><string>$(xml "$app_dir")</string>
    <key>PATH</key><string>$(xml "$path")</string>
  </dict>
  <key>RunAtLoad</key><true/>
  <key>StartInterval</key><integer>60</integer>
  <key>WatchPaths</key>
  <array>
    <string>$(xml "$repo/target/release/timetrace")</string>
    <string>$(xml "$repo/apps/desktop/target/release/timetrace-desktop")</string>
    <string>$(xml "$repo/Cargo.toml")</string>
    <string>$(xml "$repo/Cargo.lock")</string>
    <string>$(xml "$repo/apps/desktop/Cargo.toml")</string>
    <string>$(xml "$repo/apps/desktop/Cargo.lock")</string>
    <string>$(xml "$repo/.git/HEAD")</string>
    <string>$(xml "$repo/.git/index")</string>
  </array>
  <key>ThrottleInterval</key><integer>30</integer>
  <key>StandardOutPath</key><string>$(xml "$log")</string>
  <key>StandardErrorPath</key><string>$(xml "$log")</string>
  <key>LimitLoadToSessionType</key><string>Aqua</string>
  <key>ProcessType</key><string>Background</string>
</dict>
</plist>
PLIST
  if ! launchctl bootstrap "gui/$(id -u)" "$agent" 2>/dev/null; then
    launchctl load -w "$agent" 2>/dev/null ||
      say "could not load $agent; it starts checking at your next login"
  fi
  say "updater installed: $label checks $repo every minute, after commits and after builds"
}

remove_agent() {
  bootout_agent
  rm -f "$agent"
  say "updater removed; $app no longer follows $repo"
}

status() {
  installed_version=$(stamp_field version)
  installed_commit=$(stamp_field commit)
  installed_profile=$(stamp_field profile)
  newest=$(newest_source)
  printf 'checkout      %s (%s)\n' "$repo" "$(head_commit)"
  printf 'newest source %s\n' "${newest:-none}"
  printf 'bundle        %s\n' "$app"
  printf 'installed     %s at %s (%s)\n' "${installed_version:-unknown}" \
    "${installed_commit:-unknown}" "${installed_profile:-unknown}"
  printf 'agent         %s\n' "$([ -f "$agent" ] && echo "$agent" || echo 'not installed')"
  if reason=$(stale_reason); then
    printf 'state         stale: %s\n' "$reason"
  else
    printf 'state         current\n'
  fi
}

case "${1:-}" in
  --check)
    if reason=$(stale_reason); then
      echo "stale: $reason"
      exit 1
    fi
    echo "current: $app matches $(head_commit)"
    ;;
  --status) status ;;
  --now)
    rotate
    update "asked to update now" force relaunch
    ;;
  --install-agent) install_agent ;;
  --remove-agent) remove_agent ;;
  "")
    rotate
    if reason=$(stale_reason); then
      update "$reason"
    else
      note_current
    fi
    ;;
  *)
    echo "unknown flag: $1" >&2
    exit 2
    ;;
esac