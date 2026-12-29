//! Update checks and in-place install, driven through Rune's `Latest` worker.
//!
//! The UI thread never blocks on GitHub: requests run on Rune's worker pool and
//! land in `poll`, exactly like the engine's API calls in `state.rs`. Progress of
//! a download is published through atomics so the settings card can show it
//! without another request.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use rune::{Latest, Tx, Waker};
use timetrace_updater as updater;

use updater::{InstallSupport, Release};

/// How often the app checks on its own while it is running.
pub const CHECK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);

#[derive(Debug, Clone)]
pub enum Job {
    Check {
        allow_prerelease: bool,
        nightly: bool,
    },
    Download(Release),
    Install(std::path::PathBuf, String),
}

#[derive(Debug, Clone)]
pub enum Outcome {
    Checked(Option<Release>),
    Ready(Release, std::path::PathBuf, String),
    Installed,
}

#[derive(Debug, Clone)]
pub enum Phase {
    Idle,
    Checking,
    UpToDate,
    Available(Release),
    Working(Release),
    Installing,
    Failed { message: String },
}

#[derive(Default)]
pub struct Progress {
    done: AtomicU64,
    total: AtomicU64,
}

impl Progress {
    fn reset(&self) {
        self.done.store(0, Ordering::Relaxed);
        self.total.store(0, Ordering::Relaxed);
    }

    fn publish(&self, done: u64, total: u64) {
        self.done.store(done, Ordering::Relaxed);
        self.total.store(total, Ordering::Relaxed);
    }

    /// `Some(0.0..=1.0)` once the server has said how large the archive is.
    pub fn fraction(&self) -> Option<f32> {
        let total = self.total.load(Ordering::Relaxed);
        if total == 0 {
            return None;
        }
        let done = self.done.load(Ordering::Relaxed).min(total);
        Some(done as f32 / total as f32)
    }

    pub fn downloaded_mb(&self) -> f32 {
        self.done.load(Ordering::Relaxed) as f32 / (1024.0 * 1024.0)
    }
}

pub struct UpdateState {
    latest: Latest<Result<Outcome, String>>,
    pub phase: Phase,
    pub last_check: Option<Instant>,
    /// After a failure, wait until this moment instead of the full interval.
    pub retry_at: Option<Instant>,
    pub progress: Arc<Progress>,
    staged: Option<(std::path::PathBuf, String)>,
    recheck: bool,
    pub support: InstallSupport,
}

impl Default for UpdateState {
    fn default() -> Self {
        Self {
            latest: Latest::default(),
            phase: Phase::Idle,
            last_check: None,
            retry_at: None,
            progress: Arc::new(Progress::default()),
            staged: None,
            recheck: false,
            support: updater::install_support(),
        }
    }
}

impl UpdateState {
    pub fn set_waker(&mut self, waker: Waker) {
        self.latest.set_waker(waker);
    }

    pub fn busy(&self) -> bool {
        matches!(
            self.phase,
            Phase::Checking | Phase::Working(_) | Phase::Installing
        )
    }

    /// True on first use and once `CHECK_EVERY` has passed since the last try.
    pub fn due(&self) -> bool {
        if let Some(at) = self.retry_at {
            return Instant::now() >= at;
        }
        self.last_check
            .map(|last| last.elapsed() >= CHECK_EVERY)
            .unwrap_or(true)
    }

    pub fn available(&self) -> Option<&Release> {
        match &self.phase {
            Phase::Available(release) => Some(release),
            _ => None,
        }
    }

    pub fn channel_changed(&mut self) {
        self.recheck = self.busy();
    }

    /// Starts a release check. Returns false when one is already running.
    pub fn check(&mut self, allow_prerelease: bool, nightly: bool) -> bool {
        if self.busy() {
            return false;
        }
        self.staged = None;
        self.phase = Phase::Checking;
        self.last_check = Some(Instant::now());
        self.retry_at = None;
        self.progress.reset();
        let progress = self.progress.clone();
        self.latest.request(
            Job::Check {
                allow_prerelease,
                nightly,
            },
            move |job| run(job, progress),
        );
        true
    }

    pub fn install(&mut self) -> bool {
        let Some((path, digest)) = self.staged.take() else {
            return false;
        };
        self.phase = Phase::Installing;
        let progress = self.progress.clone();
        self.latest
            .request(Job::Install(path, digest), move |job| run(job, progress));
        true
    }

    /// Applies a landed worker result. Returns true when anything changed.
    pub fn poll(&mut self, tx: &mut Tx, prefs: &crate::prefs::Prefs) -> bool {
        let Some(result) = self.latest.take() else {
            return false;
        };
        if std::mem::take(&mut self.recheck) && !matches!(self.phase, Phase::Installing) {
            self.phase = Phase::Idle;
            return self.check(prefs.allow_prerelease, prefs.nightly);
        }
        match result {
            Ok(Outcome::Checked(Some(release))) if self.support.is_supported() => {
                self.phase = Phase::Working(release.clone());
                let progress = self.progress.clone();
                self.latest
                    .request(Job::Download(release), move |job| run(job, progress));
            }
            Ok(Outcome::Ready(release, path, digest)) => {
                self.staged = Some((path, digest));
                self.phase = Phase::Available(release);
            }
            Ok(Outcome::Checked(Some(release))) => {
                self.retry_at = None;
                self.phase = Phase::Available(release);
            }
            Ok(Outcome::Checked(None)) => {
                self.retry_at = None;
                self.phase = Phase::UpToDate;
            }
            Ok(Outcome::Installed) => {
                // The helper is waiting for this process to go away.
                self.phase = Phase::Idle;
                tx.quit();
            }
            Err(message) => {
                self.retry_at = Some(Instant::now() + Duration::from_secs(30 * 60));
                self.phase = Phase::Failed { message };
            }
        }
        true
    }

    pub fn status_line(&self) -> String {
        match &self.phase {
            Phase::Installing => "Устанавливаю обновление…".into(),
            Phase::Idle => "Обновления ещё не проверялись.".into(),
            Phase::Checking => "Проверяю релизы на GitHub…".into(),
            Phase::UpToDate => "Установлена последняя версия.".into(),
            Phase::Available(release) => {
                format!("Доступно обновление {}.", release.tag_name)
            }
            Phase::Working(release) => match self.progress.fraction() {
                Some(fraction) => format!(
                    "Скачиваю {} — {:.0}% ({:.1} МБ)…",
                    release.tag_name,
                    fraction * 100.0,
                    self.progress.downloaded_mb()
                ),
                None => format!("Готовлю {} к установке…", release.tag_name),
            },
            Phase::Failed { message, .. } => format!("Не удалось: {message}"),
        }
    }
}

fn run(job: Job, progress: Arc<Progress>) -> Result<Outcome, String> {
    let updater = updater::Updater::from_env();
    match job {
        Job::Check {
            allow_prerelease,
            nightly,
        } => {
            let result = if nightly {
                updater.check_nightly()
            } else {
                updater.check(allow_prerelease)
            };
            result.map(Outcome::Checked).map_err(friendly)
        }
        Job::Download(release) => {
            let (archive, digest) = updater
                .stage_verified(&release, |done, total| progress.publish(done, total))
                .map_err(friendly)?;
            Ok(Outcome::Ready(release, archive, digest))
        }
        Job::Install(archive, digest) => {
            if updater::sha256_file(&archive).map_err(friendly)? != digest {
                return Err("Архив изменился. Проверьте обновления ещё раз.".into());
            }
            updater::install_zip(&archive).map_err(friendly)?;
            Ok(Outcome::Installed)
        }
    }
}

fn friendly(err: updater::Error) -> String {
    match err {
        updater::Error::Http { status: 404, .. } => {
            "релизы не найдены: проверьте TIMETRACE_RELEASE_REPO; для приватного репозитория нужен TIMETRACE_UPDATE_TOKEN".into()
        }
        updater::Error::Http { status: 403, .. } => {
            "GitHub ограничил частоту запросов; попробуйте позже".into()
        }
        updater::Error::Http { status, .. } => format!("GitHub вернул HTTP {status}"),
        other => other.to_string(),
    }
}
