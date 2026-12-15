# Agent notes

## Builds and updates (user preference)

- Build on GitHub Actions, not locally in WSL. `.github/workflows/build.yml`
  builds on every push to `main` and publishes the Windows zip to the rolling
  `nightly` GitHub prerelease (plus a workflow artifact).
- The user downloads the ready zip himself and updates himself. Do not spend
  time on local `scripts/build-windows.sh` builds unless explicitly asked.
- Tagged releases (`v*`, `release.yml`) bump the version and publish
  `Timetrace-Windows-x86_64.zip` + `SHA256SUMS.txt` as before.
- Windows install target is the Windows host outside WSL:
  `C:\Users\rimgro\AppData\Local\Programs\Timetrace`
  (from WSL: `/mnt/c/Users/rimgro/AppData/Local/Programs/Timetrace`).
  Update by unzipping the nightly/release zip and running `install.ps1`.
