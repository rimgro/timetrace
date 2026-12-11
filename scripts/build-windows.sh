#!/usr/bin/env bash
# Cross-build the Windows app from Linux/WSL with the MSVC target.
#
# The result is a self-contained folder that carries the same three binaries
# the macOS bundle uses: the launcher, the engine and the Rune UI. No Visual
# Studio is required; cargo-xwin downloads the Windows SDK and drives clang.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

export PATH="$HOME/.cargo/bin:$PATH"
if ! command -v cargo-xwin >/dev/null 2>&1; then
    echo "cargo-xwin is missing: cargo install cargo-xwin --locked" >&2
    exit 1
fi

target=x86_64-pc-windows-msvc
out=${1:-dist/windows}

# libwebp's SSE4.1 sources include SSSE3 intrinsics; clang-cl only accepts them
# when the feature is requested explicitly.
export CFLAGS=${CFLAGS:-"-mssse3 -msse4.1"}
export PATH="$HOME/.cargo/bin:$PATH"

cargo xwin build --release --target "$target" \
    -p timetrace-daemon -p timetrace-launcher

(
    cd apps/desktop
    cargo xwin build --release --target "$target"
)

rm -rf "$out"
mkdir -p "$out"
cp "target/$target/release/timetrace.exe" "$out/timetrace-engine.exe"
cp "target/$target/release/timetrace-launcher.exe" "$out/Timetrace.exe"
cp "apps/desktop/target/$target/release/timetrace-desktop.exe" "$out/timetrace-desktop.exe"
cp packaging/windows/install.ps1 "$out/install.ps1"
cp README.md "$out/README.md"

echo "Windows build ready in $out"
ls -lh "$out"
