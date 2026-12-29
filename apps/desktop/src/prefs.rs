//! Desktop-only preferences: close-to-tray and update checks.
//!
//! These live next to the engine's data so the launcher, the desktop client and
//! the updater agree on one directory. The file is small and human readable; a
//! missing or corrupt file simply means "defaults".

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Prefs {
    pub dark: bool,
    /// The window close button hides the window instead of ending the app.
    pub close_to_tray: bool,
    /// macOS: drop the Dock icon while the window is hidden in the menu bar.
    pub hide_dock_icon: bool,
    /// Ask GitHub for a new release on start and every few hours.
    pub auto_check_updates: bool,
    /// Offer `-rc`/`-beta` releases as well.
    pub allow_prerelease: bool,
    pub nightly: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            dark: false,
            close_to_tray: true,
            hide_dock_icon: true,
            auto_check_updates: true,
            allow_prerelease: false,
            nightly: cfg!(windows) && timetrace_updater::NIGHTLY.is_some(),
        }
    }
}

impl Prefs {
    pub fn path() -> PathBuf {
        timetrace_updater::data_dir().join("desktop.json")
    }

    pub fn load() -> Self {
        std::fs::read_to_string(Self::path())
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let path = Self::path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(raw) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, raw + "\n");
        }
    }
}
