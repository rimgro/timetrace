# Releases and auto-updates

Timetrace ships from GitHub Releases and updates itself from the same place.
There is no separate update server: a published release is the feed.

## Cutting a release

Three ways, all through `.github/workflows/release.yml`:

1. **Label a pull request.** Add one of these labels before merging:

   | Label | Version |
   |---|---|
   | `release:patch` | `0.2.0` → `0.2.1` (default) |
   | `release:minor` | `0.2.0` → `0.3.0` |
   | `release:major` | `0.2.0` → `1.0.0` |

   When the PR is merged, the workflow bumps the version, commits
   `chore(release): vX.Y.Z` to `main`, tags it, and builds the release.

2. **Run the workflow by hand.** Actions → **Release** → **Run workflow**.
   Leave the version empty to bump the patch component, or type `0.3.0` (with or
   without the `v`). A typed version is used as-is; it does not have to be a bump.

3. **Push a tag.** The manifests must already say the same version:

   ```sh
   scripts/release.py set 0.3.0
   git add Cargo.toml crates/launcher/Cargo.toml apps/desktop/Cargo.toml \
           Cargo.lock apps/desktop/Cargo.lock packaging/macos/Info.plist
   git commit -m "chore(release): v0.3.0"
   git push origin main
   git tag v0.3.0
   git push origin v0.3.0
   ```

Create the labels once:

```sh
gh label create release:patch -c BFD4F2 -d "Publish a patch release when merged"
gh label create release:minor -c FBCA04 -d "Publish a minor release when merged"
gh label create release:major -c D93F0B -d "Publish a major release when merged"
```

Tags with a prerelease suffix (`v0.3.0-rc.1`) become GitHub prereleases and are
only offered to users who opt into them (see below).

## What a release contains

| Asset | Contents |
|---|---|
| `Timetrace-macOS-universal.zip` | `Timetrace.app`, universal (arm64 + x86_64), ad-hoc signed |
| `Timetrace-Windows-x86_64.zip` | `Timetrace.exe`, `timetrace-engine.exe`, `timetrace-desktop.exe`, `install.ps1` |
| `SHA256SUMS.txt` | SHA-256 of both archives |

The updater refuses a release without `SHA256SUMS.txt` or an entry for its
archive. The macOS bundle is signed with identifier-based designated
requirements (`com.rimgro.timetrace`), so the Accessibility and Screen Recording
grants survive updates just as they survive local rebuilds.

## Version bookkeeping

`scripts/release.py` is the single place that knows where the version lives:

```sh
scripts/release.py latest        # newest v* tag, without the v
scripts/release.py next minor    # the version `bump minor` would write
scripts/release.py set 0.3.0     # manifests, lockfiles and Info.plist
scripts/release.py bump patch    # write and print the next patch version
```

It updates `Cargo.toml` (`[workspace.package]`), `crates/launcher/Cargo.toml`,
`apps/desktop/Cargo.toml`, both lockfiles and `packaging/macos/Info.plist`.

## The in-app updater

The desktop client checks `repos/<owner>/<repo>/releases` on start and every six
hours, and from the tray menu or Settings → **Обновления**. A newer release shows
a chip in the toolbar and a line in Settings. **Установить** downloads the
archive, verifies it against `SHA256SUMS.txt`, unpacks it, and starts a detached
helper that waits for every Timetrace process to exit, swaps the app and
relaunches it. The window closes for a moment; nothing is replaced before the
download and its checksum are good.

Environment variables:

| Variable | Meaning |
|---|---|
| `TIMETRACE_RELEASE_REPO` | `owner/repo` to read releases from (default `rimgro/timetrace`) |
| `TIMETRACE_UPDATE_TOKEN` | token for a private repository or a higher rate limit |
| `GITHUB_TOKEN` | used when `TIMETRACE_UPDATE_TOKEN` is absent |
| `TIMETRACE_VERSION` | pretend to be another version (useful for testing) |
| `TIMETRACE_NO_TRAY` | do not create a tray icon; also skips automatic update checks (screenshot modes set it too) |

For a private repository, distributed builds have no token and cannot read the
API anonymously. Either publish the repository (or a releases-only mirror) or
provide a read-only token through `TIMETRACE_UPDATE_TOKEN` in the launcher's
environment. Public repositories need no token.

A bundle produced by `scripts/install-app.sh` carries
`Contents/Resources/build-stamp` and is kept current by `scripts/autoupdate.sh`
instead; Settings reports that it follows a source checkout and does not offer
GitHub updates. Release bundles built by the workflow have no stamp and update
in place.

Preview the check without changing anything:

```sh
TIMETRACE_VERSION=0.0.1 cargo run -p timetrace-updater --example check
TIMETRACE_UPDATE_TOKEN=$(gh auth token) TIMETRACE_VERSION=0.0.1 \
  cargo run -p timetrace-updater --example check
```

## Tray and close-to-tray

The desktop client adds a notification-area icon on Windows, an `NSStatusItem`
in the macOS menu bar, and a StatusNotifierItem on Linux. Its menu opens the
window, runs a journal tick, checks for updates, opens Settings, and quits.

Settings → **Окно и трей** controls:

- **Закрывать в трей** (default on): the close button hides the window and the
  app keeps recording. Turn it off if closing should end Timetrace.
- **Скрывать иконку в Dock** (macOS): while the window is hidden, the app lives
  only in the menu bar. The Dock icon returns with the window.
- **Проверять обновления** and **Предварительные релизы**.

Preferences live in `<data dir>/desktop.json`
(`~/Library/Application Support/Timetrace` on macOS,
`%LOCALAPPDATA%\Timetrace` on Windows).
