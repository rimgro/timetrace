//! GitHub Releases updates for Timetrace.
//!
//! The engine and the desktop client are shipped as one release archive per
//! platform. This crate finds the newest release, downloads the asset for the
//! running platform, checks it against the release's `SHA256SUMS.txt`, and
//! hands the archive to a small helper that replaces the installed app after it
//! has exited. No server of our own is involved: a GitHub release is the feed.
//!
//! The release contract is deliberately boring:
//!
//! * tags look like `v0.2.0` (a suffix such as `-rc.1` marks a prerelease);
//! * every release carries `Timetrace-macOS-universal.zip`,
//!   `Timetrace-Windows-x86_64.zip`, and `SHA256SUMS.txt`;
//! * the macOS zip holds `Timetrace.app` at its root;
//! * the Windows zip holds `Timetrace.exe`, `timetrace-engine.exe`,
//!   `timetrace-desktop.exe` and `install.ps1` at its root.
//!
//! Set `TIMETRACE_RELEASE_REPO` (default [`DEFAULT_REPO`]) to point at another
//! repository, and `TIMETRACE_UPDATE_TOKEN` (or `GITHUB_TOKEN`) for a private
//! repository or a higher rate limit.

#![forbid(unsafe_code)]

use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};

/// The repository releases are published to.
pub const DEFAULT_REPO: &str = "rimgro/timetrace";
/// The checksum file every release must carry.
pub const CHECKSUMS_ASSET: &str = "SHA256SUMS.txt";
/// The universal macOS app bundle archive.
pub const MACOS_ASSET: &str = "Timetrace-macOS-universal.zip";
/// The Windows x86_64 application folder archive.
pub const WINDOWS_ASSET: &str = "Timetrace-Windows-x86_64.zip";

const API: &str = "https://api.github.com";
const USER_AGENT: &str = concat!("Timetrace/", env!("CARGO_PKG_VERSION"));

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("GitHub returned HTTP {status} for {url}")]
    Http { status: u16, url: String },
    #[error("network error: {0}")]
    Network(String),
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Other(String),
}

/// A downloadable file attached to a release.
#[derive(Debug, Clone, Deserialize)]
pub struct Asset {
    pub name: String,
    #[serde(default)]
    pub size: u64,
    pub browser_download_url: String,
}

/// The subset of the GitHub release payload the updater needs.
#[derive(Debug, Clone, Deserialize)]
pub struct Release {
    pub tag_name: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub html_url: String,
    #[serde(default)]
    pub published_at: Option<String>,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub assets: Vec<Asset>,
}

impl Release {
    /// The version in the tag, without the leading `v`.
    pub fn version(&self) -> Option<Version> {
        Version::parse(self.tag_name.trim().trim_start_matches('v')).ok()
    }

    pub fn asset(&self, name: &str) -> Option<&Asset> {
        self.assets.iter().find(|asset| asset.name == name)
    }

    /// The archive for the running platform, if this release shipped one.
    pub fn platform_asset(&self) -> Option<&Asset> {
        self.asset(platform_asset_name())
    }

    pub fn title(&self) -> String {
        self.name
            .as_deref()
            .filter(|name| !name.trim().is_empty())
            .unwrap_or(&self.tag_name)
            .to_string()
    }

    /// Release notes trimmed for a compact settings card.
    pub fn short_notes(&self, max_chars: usize) -> String {
        let body = self.body.as_deref().unwrap_or_default().trim();
        if body.is_empty() {
            return String::new();
        }
        let mut out = String::new();
        for (index, ch) in body.chars().enumerate() {
            if index >= max_chars {
                out.push('…');
                break;
            }
            out.push(ch);
        }
        out
    }
}

/// The archive name this build updates from.
pub fn platform_asset_name() -> &'static str {
    #[cfg(target_os = "macos")]
    {
        MACOS_ASSET
    }
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        WINDOWS_ASSET
    }
    #[cfg(not(any(
        target_os = "macos",
        all(target_os = "windows", target_arch = "x86_64")
    )))]
    {
        ""
    }
}

/// The version of the running build.
///
/// `TIMETRACE_VERSION` overrides it, which lets a dev build exercise the
/// updater without reinstalling.
pub fn current_version() -> Version {
    runtime_version().unwrap_or_else(|| {
        Version::parse(env!("CARGO_PKG_VERSION")).expect("crate version is valid semver")
    })
}

fn runtime_version() -> Option<Version> {
    let raw = std::env::var("TIMETRACE_VERSION").ok()?;
    Version::parse(raw.trim().trim_start_matches('v')).ok()
}

/// Where this platform keeps Timetrace data (the same directory as the launcher).
pub fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("TIMETRACE_DATA_DIR") {
        return PathBuf::from(dir);
    }
    #[cfg(target_os = "windows")]
    {
        if let Some(dir) = std::env::var_os("LOCALAPPDATA") {
            return PathBuf::from(dir).join("Timetrace");
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join("Library/Application Support/Timetrace");
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        if let Some(dir) = std::env::var_os("XDG_DATA_HOME") {
            return PathBuf::from(dir).join("timetrace");
        }
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join(".local/share/timetrace");
        }
    }
    std::env::temp_dir().join("timetrace")
}

/// Downloads are staged here before the helper swaps the app.
pub fn updates_dir() -> PathBuf {
    data_dir().join("updates")
}

/// Talks to one GitHub repository.
pub struct Updater {
    pub owner: String,
    pub repo: String,
    pub current: Version,
    token: Option<String>,
}

impl Updater {
    pub fn new(owner: impl Into<String>, repo: impl Into<String>, current: Version) -> Self {
        let token = std::env::var("TIMETRACE_UPDATE_TOKEN")
            .ok()
            .filter(|token| !token.trim().is_empty())
            .or_else(|| {
                std::env::var("GITHUB_TOKEN")
                    .ok()
                    .filter(|token| !token.trim().is_empty())
            });
        Self {
            owner: owner.into(),
            repo: repo.into(),
            current,
            token,
        }
    }

    /// Reads `TIMETRACE_RELEASE_REPO` (`owner/repo`) and the running version.
    pub fn from_env() -> Self {
        let full = std::env::var("TIMETRACE_RELEASE_REPO")
            .ok()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_REPO.to_string());
        let (owner, repo) = match full.split_once('/') {
            Some((owner, repo)) if !owner.is_empty() && !repo.is_empty() => (owner, repo),
            _ => DEFAULT_REPO
                .split_once('/')
                .expect("default repo has an owner"),
        };
        Self::new(owner, repo, current_version())
    }

    fn request(&self, url: &str) -> ureq::RequestBuilder<ureq::typestate::WithoutBody> {
        let mut builder = ureq::get(url)
            .header("User-Agent", USER_AGENT)
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .config()
            .timeout_global(Some(Duration::from_secs(30)))
            .build();
        if let Some(token) = &self.token {
            builder = builder.header("Authorization", &format!("Bearer {token}"));
        }
        builder
    }

    fn get_text(&self, url: &str) -> Result<String, Error> {
        let mut response = self.request(url).call().map_err(|err| match err {
            ureq::Error::StatusCode(status) => Error::Http {
                status,
                url: url.to_string(),
            },
            other => Error::Network(other.to_string()),
        })?;
        response
            .body_mut()
            .read_to_string()
            .map_err(|err| Error::Network(err.to_string()))
    }

    /// Fetches the release list and returns the newest usable release, if it is
    /// newer than the running build.
    ///
    /// `allow_prerelease` also considers `-rc`/`-beta` tags. Without it only
    /// stable releases are offered, so a dev build stays on the stable train.
    pub fn check(&self, allow_prerelease: bool) -> Result<Option<Release>, Error> {
        let url = format!(
            "{API}/repos/{}/{}/releases?per_page=30",
            self.owner, self.repo
        );
        let releases: Vec<Release> =
            serde_json::from_str(&self.get_text(&url)?).map_err(|err| {
                Error::Other(format!("could not read the GitHub release list: {err}"))
            })?;
        Ok(newest(releases, &self.current, allow_prerelease))
    }

    pub fn check_nightly(&self) -> Result<Option<Release>, Error> {
        let url = format!(
            "{API}/repos/{}/{}/releases/tags/nightly",
            self.owner, self.repo
        );
        let release: Release = serde_json::from_str(&self.get_text(&url)?)
            .map_err(|err| Error::Other(err.to_string()))?;
        let build = release
            .name
            .as_deref()
            .and_then(|name| name.strip_prefix("Timetrace nightly "))
            .and_then(nightly_number)
            .ok_or_else(|| Error::Other("Нет номера nightly".into()))?;
        if release.tag_name != "nightly" || release.draft || release.platform_asset().is_none() {
            return Err(Error::Other("Сборка nightly недоступна".into()));
        }
        let current = NIGHTLY.and_then(nightly_number).unwrap_or_default();
        Ok((build > current).then_some(release))
    }

    /// Fetches the checksum file of a release.
    pub fn checksums(&self, release: &Release) -> Result<Option<String>, Error> {
        let Some(asset) = release.asset(CHECKSUMS_ASSET) else {
            return Ok(None);
        };
        self.get_text(&asset.browser_download_url).map(Some)
    }

    /// Streams an asset to `dest`, reporting `(downloaded, total)` bytes.
    pub fn download(
        &self,
        asset: &Asset,
        dest: &Path,
        mut progress: impl FnMut(u64, u64),
    ) -> Result<(), Error> {
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut response =
            self.request(&asset.browser_download_url)
                .call()
                .map_err(|err| match err {
                    ureq::Error::StatusCode(status) => Error::Http {
                        status,
                        url: asset.browser_download_url.clone(),
                    },
                    other => Error::Network(other.to_string()),
                })?;
        let total = response
            .headers()
            .get("content-length")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse::<u64>().ok())
            .filter(|value| *value > 0)
            .unwrap_or(asset.size);
        let mut reader = response.body_mut().as_reader();
        let mut file = std::fs::File::create(dest)?;
        let mut buffer = [0_u8; 64 * 1024];
        let mut done = 0_u64;
        loop {
            let read = reader.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            file.write_all(&buffer[..read])?;
            done += read as u64;
            progress(done, total.max(done));
        }
        file.flush()?;
        Ok(())
    }

    /// Downloads and verifies the archive for this platform, returning its path.
    ///
    /// A file that already matches the published checksum is reused, so a
    /// failed install does not download the same archive twice.
    pub fn stage(
        &self,
        release: &Release,
        progress: impl FnMut(u64, u64),
    ) -> Result<PathBuf, Error> {
        self.stage_verified(release, progress).map(|(path, _)| path)
    }

    pub fn stage_verified(
        &self,
        release: &Release,
        progress: impl FnMut(u64, u64),
    ) -> Result<(PathBuf, String), Error> {
        let asset = release.platform_asset().ok_or_else(|| {
            Error::Other(format!(
                "release {} has no {} asset",
                release.tag_name,
                platform_asset_name()
            ))
        })?;
        let sums = self.checksums(release)?.ok_or_else(|| {
            Error::Other(format!(
                "release {} has no {CHECKSUMS_ASSET}; refusing an unverified update",
                release.tag_name
            ))
        })?;
        let expected = parse_checksums(&sums).remove(&asset.name).ok_or_else(|| {
            Error::Other(format!("{CHECKSUMS_ASSET} has no entry for {}", asset.name))
        })?;
        let dir = updates_dir().join(release.tag_name.trim_start_matches('v'));
        let dest = dir.join(&asset.name);
        if dest.exists() && sha256_file(&dest).is_ok_and(|actual| actual == expected) {
            return Ok((dest, expected));
        }
        if dest.exists() {
            let _ = std::fs::remove_file(&dest);
        }
        self.download(asset, &dest, progress)?;
        let actual = sha256_file(&dest)?;
        if actual != expected {
            let _ = std::fs::remove_file(&dest);
            return Err(Error::Other(format!(
                "checksum mismatch for {}: expected {expected}, got {actual}",
                asset.name
            )));
        }
        Ok((dest, expected))
    }
}

/// GitHub Actions run number and attempt embedded in nightly builds.
pub const NIGHTLY: Option<&str> = option_env!("TIMETRACE_NIGHTLY");

fn nightly_number(raw: &str) -> Option<(u64, u64)> {
    let (run, attempt) = raw.split_once('.')?;
    Some((run.parse().ok()?, attempt.parse().ok()?))
}

fn newest(releases: Vec<Release>, current: &Version, allow_prerelease: bool) -> Option<Release> {
    releases
        .into_iter()
        .filter(|release| !release.draft)
        .filter(|release| allow_prerelease || !release.prerelease)
        .filter(|release| release.platform_asset().is_some())
        .filter_map(|release| release.version().map(|version| (version, release)))
        .filter(|(version, _)| version > current)
        .max_by(|left, right| left.0.cmp(&right.0))
        .map(|(_, release)| release)
}

/// Parses the output of `sha256sum`: `hex  name`, `hex *name`, or `hex name`.
pub fn parse_checksums(text: &str) -> HashMap<String, String> {
    let mut sums = HashMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.splitn(2, char::is_whitespace);
        let Some(hash) = parts.next() else { continue };
        let Some(name) = parts.next() else { continue };
        let name = name.trim().trim_start_matches('*').trim();
        if hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_hexdigit()) && !name.is_empty()
        {
            sums.insert(name.to_string(), hash.to_ascii_lowercase());
        }
    }
    sums
}

/// SHA-256 of a file, as lowercase hex.
pub fn sha256_file(path: &Path) -> Result<String, Error> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest.iter() {
        use std::fmt::Write as _;
        let _ = write!(hex, "{byte:02x}");
    }
    Ok(hex)
}

/// Whether this build can replace itself in place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallSupport {
    Supported,
    /// Why it cannot: usually a dev build or an unsupported platform.
    Unsupported(String),
}

impl InstallSupport {
    pub fn is_supported(&self) -> bool {
        matches!(self, Self::Supported)
    }

    pub fn reason(&self) -> Option<&str> {
        match self {
            Self::Supported => None,
            Self::Unsupported(reason) => Some(reason),
        }
    }
}

/// Where the running build lives, as an app bundle on macOS.
#[cfg(target_os = "macos")]
pub fn app_bundle() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    exe.ancestors()
        .find(|path| path.extension().is_some_and(|ext| ext == "app"))
        .map(Path::to_path_buf)
}

/// Where the running build lives, as the folder holding the launcher on Windows.
#[cfg(target_os = "windows")]
pub fn install_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?.to_path_buf();
    dir.join("Timetrace.exe").is_file().then_some(dir)
}

pub fn install_support() -> InstallSupport {
    #[cfg(target_os = "macos")]
    {
        let Some(app) = app_bundle() else {
            return InstallSupport::Unsupported(
                "this build is not inside Timetrace.app; download the release manually".into(),
            );
        };
        // `scripts/install-app.sh` writes a build stamp and a LaunchAgent keeps
        // that bundle in step with the source tree. Two updaters would fight.
        if app.join("Contents/Resources/build-stamp").is_file() {
            return InstallSupport::Unsupported(
                "this bundle follows a source checkout; use scripts/autoupdate.sh".into(),
            );
        }
        return InstallSupport::Supported;
    }
    #[cfg(target_os = "windows")]
    {
        if install_dir().is_none() {
            return InstallSupport::Unsupported(
                "this build is not the installed Timetrace folder; download the release manually"
                    .into(),
            );
        }
        return InstallSupport::Supported;
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        InstallSupport::Unsupported("in-place updates are supported on macOS and Windows".into())
    }
}

/// Replaces the installed app with the archive at `zip`.
///
/// The archive is unpacked first, so a corrupt download never touches the
/// running installation. A detached helper waits for every Timetrace process
/// of this installation to exit, swaps the app, and starts it again. The caller
/// is expected to quit right after this returns `Ok`.
pub fn install_zip(zip: &Path) -> Result<(), Error> {
    #[cfg(target_os = "macos")]
    {
        return install_zip_macos(zip);
    }
    #[cfg(target_os = "windows")]
    {
        return install_zip_windows(zip);
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = zip;
        Err(Error::Other(
            "in-place updates are supported on macOS and Windows".into(),
        ))
    }
}

#[cfg(target_os = "macos")]
fn install_zip_macos(zip: &Path) -> Result<(), Error> {
    let app = app_bundle().ok_or_else(|| Error::Other("no .app bundle to replace".into()))?;
    let parent = app
        .parent()
        .ok_or_else(|| Error::Other("the app bundle has no parent folder".into()))?;
    let staging = parent.join(format!(".Timetrace-update-{}", std::process::id()));
    if staging.exists() {
        std::fs::remove_dir_all(&staging)?;
    }
    std::fs::create_dir_all(&staging).map_err(|err| {
        Error::Other(format!(
            "cannot write next to {} ({err}); move Timetrace to a writable folder",
            app.display()
        ))
    })?;
    // A failed extraction leaves the running app untouched; only clear up here.
    if let Err(err) = extract_macos(zip, &staging) {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(err);
    }
    let Some(staged) = find_app(&staging, 0) else {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(Error::Other(format!(
            "{} does not contain a Timetrace.app",
            zip.display()
        )));
    };
    let script_path =
        std::env::temp_dir().join(format!("timetrace-update-{}.sh", std::process::id()));
    let script = macos_apply_script(&app, &staged, zip, std::process::id());
    std::fs::write(&script_path, script)?;
    let spawned = std::process::Command::new("/bin/sh")
        .arg(&script_path)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
    if let Err(err) = spawned {
        let _ = std::fs::remove_dir_all(&staging);
        let _ = std::fs::remove_file(&script_path);
        return Err(Error::Io(err));
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn extract_macos(zip: &Path, staging: &Path) -> Result<(), Error> {
    let ditto = std::process::Command::new("ditto")
        .args(["-x", "-k", "--noqtn"])
        .arg(zip)
        .arg(staging)
        .status();
    if ditto.is_ok_and(|status| status.success()) {
        return Ok(());
    }
    let unzip = std::process::Command::new("unzip")
        .arg("-q")
        .arg(zip)
        .arg("-d")
        .arg(staging)
        .status()
        .map_err(Error::Io)?;
    if unzip.success() {
        Ok(())
    } else {
        Err(Error::Other("could not unpack the update archive".into()))
    }
}

#[cfg(target_os = "macos")]
fn find_app(dir: &Path, depth: usize) -> Option<PathBuf> {
    if depth > 2 {
        return None;
    }
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path.extension().is_some_and(|ext| ext == "app")
                && path.join("Contents/MacOS/Timetrace").is_file()
            {
                return Some(path);
            }
            if let Some(found) = find_app(&path, depth + 1) {
                return Some(found);
            }
        }
    }
    None
}

#[cfg(target_os = "macos")]
fn macos_apply_script(app: &Path, staged: &Path, zip: &Path, pid: u32) -> String {
    format!(
        r#"#!/bin/sh
# Written by Timetrace's updater. Waits for the old app to exit, swaps the
# bundle, clears the download quarantine and opens the new build.
set -eu
APP={app}
SRC={staged}
ZIP={zip}
PID={pid}
tries=0
while kill -0 "$PID" 2>/dev/null; do
  tries=$((tries + 1))
  [ "$tries" -gt 600 ] && exit 1
  sleep 0.2
done
# The launcher and engine live under APP too; wait until both are gone.
while pgrep -f "$APP/Contents/MacOS/" >/dev/null 2>&1; do
  tries=$((tries + 1))
  [ "$tries" -gt 600 ] && exit 1
  sleep 0.2
done
sleep 0.5
rm -rf "$APP.old"
mv "$APP" "$APP.old"
if ! mv "$SRC" "$APP"; then
  mv "$APP.old" "$APP" 2>/dev/null || true
  open "$APP" 2>/dev/null || true
  exit 1
fi
rm -rf "$APP.old"
xattr -dr com.apple.quarantine "$APP" 2>/dev/null || true
rm -f "$ZIP"
rmdir "$(dirname "$SRC")" 2>/dev/null || true
open "$APP"
"#,
        app = sh_quote(app),
        staged = sh_quote(staged),
        zip = sh_quote(zip),
        pid = pid,
    )
}

#[cfg(target_os = "macos")]
fn sh_quote(value: &Path) -> String {
    format!("'{}'", value.to_string_lossy().replace('\'', r"'\''"))
}

#[cfg(target_os = "windows")]
fn install_zip_windows(zip: &Path) -> Result<(), Error> {
    let dir = install_dir()
        .ok_or_else(|| Error::Other("no installed Timetrace folder to replace".into()))?;
    let script_path =
        std::env::temp_dir().join(format!("timetrace-update-{}.ps1", std::process::id()));
    std::fs::write(&script_path, windows_apply_script(zip, &dir))?;
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    // DETACHED_PROCESS overrides CREATE_NO_WINDOW and can make Windows
    // PowerShell exit successfully without executing the script.
    let log_dir = data_dir().join("logs");
    std::fs::create_dir_all(&log_dir)?;
    let log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_dir.join("updater.log"))?;
    let spawned = std::process::Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(&script_path)
        .stdin(std::process::Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
    if let Err(err) = spawned {
        let _ = std::fs::remove_file(&script_path);
        return Err(Error::Io(err));
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn windows_apply_script(zip: &Path, install: &Path) -> String {
    format!(
        r#"# Written by Timetrace's updater. Waits for every Timetrace process of this
# installation to exit, unpacks the new build and runs its installer.
$ErrorActionPreference = "Stop"
$zip = {zip}
$install = {install}
Write-Output "$(Get-Date -Format o) Applying $zip"
$names = @("Timetrace", "timetrace-desktop", "timetrace-engine")
for ($i = 0; $i -lt 400; $i++) {{
    $running = Get-Process -Name $names -ErrorAction SilentlyContinue
    if (-not $running) {{ break }}
    Start-Sleep -Milliseconds 300
}}
Start-Sleep -Milliseconds 400
if (Get-Process -Name $names -ErrorAction SilentlyContinue) {{
    # The app did not quit; leave it alone rather than force a half-update.
    throw "Timed out waiting for Timetrace to exit"
}}
$tmp = Join-Path $env:TEMP ("timetrace-unpack-" + [guid]::NewGuid().ToString("N"))
try {{
    Expand-Archive -LiteralPath $zip -DestinationPath $tmp -Force
    & (Join-Path $tmp "install.ps1") -Dist $tmp -InstallDir $install -NoLaunch
    Start-Process -FilePath (Join-Path $install "Timetrace.exe") -WorkingDirectory $install
}} catch {{
    # Put the old build back in front of the user rather than leaving them
    # with nothing; the next manual launch will report the real problem.
    Start-Process -FilePath (Join-Path $install "Timetrace.exe") -WorkingDirectory $install -ErrorAction SilentlyContinue
    throw
}} finally {{
    Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue
}}
Remove-Item -LiteralPath $zip -Force -ErrorAction SilentlyContinue
Remove-Item -LiteralPath $PSCommandPath -Force -ErrorAction SilentlyContinue
"#,
        zip = ps_quote(zip),
        install = ps_quote(install),
    )
}

#[cfg(target_os = "windows")]
fn ps_quote(value: &Path) -> String {
    format!("'{}'", value.to_string_lossy().replace('\'', "''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release_json(tag: &str, prerelease: bool, assets: &[(&str, u64)]) -> String {
        let assets = assets
            .iter()
            .map(|(name, size)| {
                format!(
                    r#"{{"name":"{name}","size":{size},"browser_download_url":"https://example.test/{name}"}}"#
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        format!(
            r#"{{"tag_name":"{tag}","name":"Timetrace {tag}","body":"notes","html_url":"https://example.test/{tag}","draft":false,"prerelease":{prerelease},"assets":[{assets}]}}"#
        )
    }

    fn parse(json: &str) -> Vec<Release> {
        serde_json::from_str(json).expect("valid release json")
    }

    #[test]
    fn versions_come_from_tags() {
        let releases = parse(&format!(
            "[{}]",
            release_json("v1.2.3", false, &[(MACOS_ASSET, 10)])
        ));
        assert_eq!(releases[0].version().unwrap().to_string(), "1.2.3");
    }

    #[test]
    fn newest_skips_older_and_drafts() {
        let json = format!(
            "[{},{},{}]",
            release_json("v0.1.0", false, &[(platform_asset_name(), 1)]),
            release_json("v0.3.0", false, &[(platform_asset_name(), 1)]),
            release_json("v0.4.0", false, &[(platform_asset_name(), 1)])
                .replace(r#""draft":false"#, r#""draft":true"#),
        );
        let releases = parse(&json);
        let current = Version::parse("0.2.0").unwrap();
        let found = newest(releases, &current, false).expect("newer release");
        assert_eq!(found.tag_name, "v0.3.0");
    }

    #[test]
    fn prereleases_are_opt_in() {
        let json = format!(
            "[{}]",
            release_json("v0.3.0-rc.1", true, &[(platform_asset_name(), 1)])
        );
        let releases = parse(&json);
        let current = Version::parse("0.2.0").unwrap();
        assert!(newest(releases.clone(), &current, false).is_none());
        assert!(newest(releases, &current, true).is_some());
    }

    #[test]
    fn releases_without_this_platform_are_ignored() {
        let json = format!(
            "[{}]",
            release_json("v0.3.0", false, &[("Something-else.zip", 1)])
        );
        let current = Version::parse("0.2.0").unwrap();
        assert!(newest(parse(&json), &current, false).is_none());
    }

    #[test]
    fn checksums_accept_the_usual_shapes() {
        let hash = "a".repeat(64);
        let text = format!(
            "{hash}  Timetrace-macOS-universal.zip\n{} *Timetrace-Windows-x86_64.zip\nnot a line\n",
            "b".repeat(64)
        );
        let sums = parse_checksums(&text);
        assert_eq!(sums["Timetrace-macOS-universal.zip"], hash);
        assert_eq!(sums["Timetrace-Windows-x86_64.zip"], "b".repeat(64));
        assert_eq!(sums.len(), 2);
    }

    #[test]
    fn short_notes_stop_at_the_limit() {
        let release = parse(&format!("[{}]", release_json("v1.0.0", false, &[]))).remove(0);
        assert_eq!(release.short_notes(3), "not…");
    }

    #[test]
    fn sha256_matches_a_known_value() {
        let path = std::env::temp_dir().join(format!(
            "timetrace-updater-sha-{}-abc.txt",
            std::process::id()
        ));
        std::fs::write(&path, b"abc").unwrap();
        let digest = sha256_file(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(
            digest,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_script_quotes_paths() {
        let script = macos_apply_script(
            Path::new("/Applications/Timetrace.app"),
            Path::new("/Applications/.Timetrace-update-1/Timetrace.app"),
            Path::new(
                "/Users/me/Library/Application Support/Timetrace/updates/0.2.0/Timetrace-macOS-universal.zip",
            ),
            4242,
        );
        assert!(script.contains("APP='/Applications/Timetrace.app'"));
        assert!(script.contains("pgrep -f"));
        assert!(script.contains("open \"$APP\""));
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn windows_script_quotes_paths() {
        let script = windows_apply_script(
            Path::new(r"C:\Temp\Timetrace.zip"),
            Path::new(r"C:\Users\me\Timetrace"),
        );
        assert!(script.contains(r"$zip = 'C:\Temp\Timetrace.zip'"));
        assert!(script.contains("install.ps1"));
    }
}
