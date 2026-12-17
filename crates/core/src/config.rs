//! Configuration: one JSON file plus environment overrides.
//!
//! The daemon never invents credentials. Keys are read from the environment
//! (`OPENCODE_GO_API_KEY`, `OPENAI_API_KEY`, `ANTHROPIC_API_KEY`, …) or from
//! the `llm.api_key_env` variable named in the config.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{CoreError, Result};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Config {
    pub data_dir: PathBuf,
    pub api: ApiConfig,
    pub capture: CaptureConfig,
    pub journal: JournalConfig,
    pub llm: LlmConfig,
    pub retention: RetentionConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ApiConfig {
    pub bind: String,
    /// When set, every request except `/health` needs `Authorization: Bearer <token>`.
    pub token: Option<String>,
    pub allow_cors: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CaptureConfig {
    pub enabled: bool,
    /// Minimum gap between captures while the screen changes.
    pub interval_secs: u64,
    /// Gap between captures when nothing changes.
    pub idle_interval_secs: u64,
    pub paused: bool,
    /// Skip a frame whose simhash is this close to the previous one.
    pub dedupe_hamming: u32,
    /// Store a frame when the screenshot's perceptual hash moved by more than
    /// this many bits, even if the accessibility text did not change. This is
    /// what notices video, canvas apps and animations.
    pub visual_change_threshold: u32,
    /// Keep capturing while the login session is locked. Off by default: the
    /// lock screen has no useful context and only makes the snapshot store grow.
    pub record_while_locked: bool,
    pub keep_snapshots: bool,
    /// Downscale stored screenshots so their width does not exceed this many
    /// pixels. `0` keeps the display's native resolution.
    pub snapshot_max_width: u32,
    /// `webp` (default, smallest), `jpeg`, or `png` (lossless).
    pub snapshot_format: String,
    /// Encoder quality, 60–95. Ignored by the lossless PNG format.
    pub snapshot_quality: u8,
    pub allow_ocr: bool,
    pub ocr_languages: Vec<String>,
    pub max_text_chars: usize,
    pub excluded_apps: Vec<String>,
    pub excluded_url_patterns: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct JournalConfig {
    pub vision_frames: usize,
    pub enabled: bool,
    pub window_minutes: i64,
    /// The newest `trailing_minutes` are written as provisional cards.
    pub trailing_minutes: i64,
    pub day_start_hour: u32,
    /// `None` uses the machine's local offset.
    pub utc_offset_minutes: Option<i32>,
    pub text_pass: bool,
    pub request_timeout_secs: u64,
    pub max_attempts: u32,
    pub model: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LlmConfig {
    /// `mock` (offline heuristic), `genai` (all providers), or `none`.
    pub provider: String,
    /// genai model spec, e.g. `opencode_go::deepseek-v4.1-flash`,
    /// `openai::gpt-6.2-sol`, `anthropic::claude-haiku-5-5`, `ollama::gemma4`.
    pub model: String,
    pub api_key_env: Option<String>,
    /// Inline key for tests and single-user setups. Environment wins.
    pub api_key: Option<String>,
    pub base_url: Option<String>,
    pub temperature: f64,
    pub max_tokens: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RetentionConfig {
    pub media_days: u32,
    pub snapshot_max_gb: f64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            data_dir: default_data_dir(),
            api: ApiConfig::default(),
            capture: CaptureConfig::default(),
            journal: JournalConfig::default(),
            llm: LlmConfig::default(),
            retention: RetentionConfig::default(),
        }
    }
}

impl Default for ApiConfig {
    fn default() -> Self {
        Self {
            bind: "127.0.0.1:7788".into(),
            token: None,
            allow_cors: true,
        }
    }
}

impl Default for CaptureConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            interval_secs: 20,
            idle_interval_secs: 300,
            paused: false,
            dedupe_hamming: 6,
            visual_change_threshold: 6,
            record_while_locked: false,
            keep_snapshots: true,
            snapshot_max_width: 1600,
            snapshot_format: "webp".into(),
            snapshot_quality: 80,
            allow_ocr: true,
            ocr_languages: vec!["eng".into(), "rus".into()],
            max_text_chars: 12_000,
            excluded_apps: vec!["1Password".into(), "Keychain Access".into()],
            excluded_url_patterns: vec!["*/bank*".into(), "*password*".into()],
        }
    }
}

impl Default for JournalConfig {
    fn default() -> Self {
        Self {
            vision_frames: 6,
            enabled: true,
            window_minutes: 15,
            trailing_minutes: 45,
            day_start_hour: 4,
            utc_offset_minutes: None,
            text_pass: true,
            request_timeout_secs: 120,
            max_attempts: 3,
            model: String::new(),
        }
    }
}

impl Default for LlmConfig {
    fn default() -> Self {
        Self {
            provider: "mock".into(),
            model: "best-free".into(),
            api_key_env: Some("OPENCODE_GO_API_KEY".into()),
            api_key: None,
            base_url: None,
            temperature: 0.2,
            max_tokens: 8192,
        }
    }
}

impl CaptureConfig {
    pub fn continuity(&self) -> chrono::Duration {
        // The heartbeat is only checked on the next timer tick, after capture/OCR.
        chrono::Duration::seconds(
            (self.idle_interval_secs.max(300) + self.interval_secs * 2 + 15) as i64,
        )
    }
}

impl Default for RetentionConfig {
    fn default() -> Self {
        Self {
            media_days: 30,
            snapshot_max_gb: 8.0,
        }
    }
}

pub fn default_data_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("TIMETRACE_DATA_DIR") {
        return PathBuf::from(dir);
    }
    #[cfg(target_os = "windows")]
    {
        // Windows has no HOME; LOCALAPPDATA is the per-user, non-roaming place
        // for local databases and snapshots.
        if let Ok(dir) = std::env::var("LOCALAPPDATA") {
            return PathBuf::from(dir).join("Timetrace");
        }
        if let Ok(dir) = std::env::var("USERPROFILE") {
            return PathBuf::from(dir).join("Timetrace");
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".timetrace")
}

impl Config {
    /// Loads `<data_dir>/config.json`, writing defaults on first run.
    pub fn load_or_create(data_dir: Option<PathBuf>) -> Result<Self> {
        let data_dir = data_dir.unwrap_or_else(default_data_dir);
        let path = data_dir.join("config.json");
        let mut cfg = if path.exists() {
            let raw = std::fs::read_to_string(&path)?;
            serde_json::from_str::<Config>(&raw)
                .map_err(|e| CoreError::Config(format!("{}: {e}", path.display())))?
        } else {
            Config {
                data_dir: data_dir.clone(),
                ..Config::default()
            }
        };
        cfg.data_dir = data_dir;
        cfg.apply_env();
        std::fs::create_dir_all(cfg.data_dir.join("data"))?;
        if !path.exists() {
            cfg.save()?;
        }
        Ok(cfg)
    }

    pub fn save(&self) -> Result<()> {
        std::fs::create_dir_all(&self.data_dir)?;
        let path = self.data_dir.join("config.json");
        let raw = serde_json::to_string_pretty(self)?;
        std::fs::write(path, raw)?;
        Ok(())
    }

    pub fn apply_env(&mut self) {
        if let Ok(v) = std::env::var("TIMETRACE_BIND") {
            self.api.bind = v;
        }
        if let Ok(v) = std::env::var("TIMETRACE_API_TOKEN") {
            self.api.token = Some(v);
        }
        if let Ok(v) = std::env::var("TIMETRACE_MODEL") {
            self.llm.model = v;
        }
        if let Ok(v) = std::env::var("TIMETRACE_LLM_PROVIDER") {
            self.llm.provider = v;
        }
        if let Ok(v) = std::env::var("TIMETRACE_PAUSED") {
            self.capture.paused = matches!(v.as_str(), "1" | "true" | "yes");
        }
    }

    pub fn config_path(&self) -> PathBuf {
        self.data_dir.join("config.json")
    }

    pub fn db_path(&self) -> PathBuf {
        self.data_dir.join("data").join("timetrace.sqlite")
    }

    pub fn snapshots_dir(&self) -> PathBuf {
        self.data_dir.join("data").join("snapshots")
    }

    pub fn model(&self) -> &str {
        if self.journal.model.is_empty() {
            &self.llm.model
        } else {
            &self.journal.model
        }
    }

    pub fn key_env(&self) -> Option<&str> {
        self.llm.api_key_env.as_deref()
    }

    pub fn api_key(&self) -> Option<String> {
        self.key_env()
            .and_then(|name| std::env::var(name).ok())
            .filter(|v| !v.trim().is_empty())
            .or_else(|| self.llm.api_key.clone().filter(|v| !v.trim().is_empty()))
    }
}

/// Loads a config from an explicit path (used by tests and `--config`).
pub fn load_from(path: &Path) -> Result<Config> {
    let raw = std::fs::read_to_string(path)?;
    let mut cfg: Config = serde_json::from_str(&raw)
        .map_err(|e| CoreError::Config(format!("{}: {e}", path.display())))?;
    cfg.apply_env();
    Ok(cfg)
}
