//! Console free chat is only available inside OpenCode. Never accept arbitrary
//! model ids or let OpenCode choose a default (including its auxiliary model).
use super::*;
use std::{
    process::Stdio,
    time::{Duration, Instant},
};
use tokio::{io::AsyncWriteExt, process::Command, time::timeout};

const VISION: &[&str] = &[
    "muse-ember-1.1-free",
    "nemotron-3.5-super-vl-free",
    "mimo-v2.6-flash-free",
];
const TEXT: &[&str] = &[
    "deepseek-v4.1-flash-free",
    "muse-ember-1.1-free",
    "mimo-v2.6-flash-free",
];

pub struct Zen {
    strategy: String,
}
impl Zen {
    pub fn new(strategy: &str) -> Self {
        Self {
            strategy: strategy.into(),
        }
    }
    fn candidates(&self, image: bool) -> Vec<&str> {
        let pool = if image || self.strategy == "vision-free" {
            VISION
        } else {
            TEXT
        };
        match self.strategy.as_str() {
            "best-free" | "vision-free" | "text-free" => pool.to_vec(),
            id if pool.contains(&id) || (!image && VISION.contains(&id)) => vec![id],
            _ => vec![],
        }
    }
}

fn cli() -> std::path::PathBuf {
    std::env::var_os("TIMETRACE_OPENCODE")
        .map(Into::into)
        .unwrap_or_else(|| "opencode".into())
}

#[async_trait]
impl LlmClient for Zen {
    fn ready(&self) -> bool {
        let bin = cli();
        !self.candidates(false).is_empty()
            && (bin.is_file()
                || std::env::var_os("PATH").is_some_and(|path| {
                    std::env::split_paths(&path).any(|p| {
                        p.join(&bin).is_file() || p.join(&bin).with_extension("exe").is_file()
                    })
                }))
    }
    fn model(&self) -> &str {
        &self.strategy
    }
    async fn complete(&self, req: LlmRequest) -> Result<LlmResponse> {
        let started = Instant::now();
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("frames.jpg");
        if let Some(bytes) = &req.jpeg {
            std::fs::write(&path, bytes)?;
        }
        let mut last = "Нет доступной бесплатной модели OpenCode".to_string();
        for id in self.candidates(req.jpeg.is_some()) {
            let model = format!("opencode/{id}");
            let config = serde_json::json!({"model":model,"small_model":model,"permission":{"*":"deny"},"share":"disabled","enabled_providers":["opencode"]});
            let mut cmd = Command::new(cli());
            cmd.current_dir(dir.path())
                .env("OPENCODE_CONFIG_CONTENT", config.to_string())
                .env("OPENCODE_DISABLE_PROJECT_CONFIG", "1")
                .env("OPENCODE_DISABLE_CLAUDE_CODE", "1")
                .args([
                    "run",
                    "--standalone",
                    "--archived",
                    "--title",
                    "Timetrace",
                    "-m",
                    &model,
                ])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .kill_on_drop(true);
            if req.jpeg.is_some() {
                cmd.arg("--file").arg(&path);
            }
            let task = async {
                let mut child = cmd.spawn()?;
                let mut input = child.stdin.take().unwrap();
                let prompt = format!(
                    "Не вызывай инструменты. Только JSON.\n{}\n{}",
                    req.system, req.user
                );
                let (write, output) = tokio::join!(
                    async move { input.write_all(prompt.as_bytes()).await },
                    child.wait_with_output()
                );
                let output = output?;
                if output.status.success() {
                    write?;
                }
                Ok::<_, std::io::Error>(output)
            };
            let out = timeout(Duration::from_secs(req.timeout_secs), task)
                .await
                .map_err(|_| CoreError::llm("Таймаут OpenCode"))??;
            let text = String::from_utf8_lossy(&out.stdout).trim().to_owned();
            if out.status.success() && text.contains('{') {
                return Ok(LlmResponse {
                    text,
                    model,
                    latency_ms: started.elapsed().as_millis() as u64,
                });
            }
            let err = String::from_utf8_lossy(&out.stderr).to_lowercase();
            if ["429", "rate limit", "quota", "limit reached"]
                .iter()
                .any(|s| err.contains(s))
            {
                return Err(CoreError::llm(format!("429: лимит Zen ({id})")));
            }
            last = format!("OpenCode: {id} недоступна ({})", out.status);
            if ![
                "not found",
                "not available",
                "unavailable",
                "unsupported",
                "region",
                "modelnotfound",
            ]
            .iter()
            .any(|s| err.contains(s))
            {
                break;
            }
        }
        Err(CoreError::llm(last))
    }
}

#[test]
fn free_only() {
    for bad in [
        "auto",
        "go",
        "gpt-6",
        "typo-free",
        "opencode/deepseek-v4.1-flash",
    ] {
        assert!(Zen::new(bad).candidates(false).is_empty());
    }
    assert!(
        Zen::new("best-free")
            .candidates(true)
            .iter()
            .all(|s| s.ends_with("-free") && VISION.contains(s))
    );
}
