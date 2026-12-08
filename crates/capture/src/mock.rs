//! Offline backend used by tests, demos and `--capture mock`.

use async_trait::async_trait;
use chrono::{DateTime, Timelike, Utc};

use timetrace_core::Result;
use timetrace_core::model::{CaptureSample, CaptureTrigger};

use crate::CaptureBackend;

pub struct MockBackend {
    started_at: DateTime<Utc>,
    last_minute: Option<u32>,
}

impl MockBackend {
    pub fn new() -> Self {
        Self {
            started_at: Utc::now(),
            last_minute: None,
        }
    }
}

impl Default for MockBackend {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl CaptureBackend for MockBackend {
    fn name(&self) -> &str {
        "mock"
    }

    async fn capture(&mut self, _trigger: CaptureTrigger) -> Result<Option<CaptureSample>> {
        let now = Utc::now();
        let minute = now.minute();
        if self.last_minute == Some(minute) {
            return Ok(None);
        }
        self.last_minute = Some(minute);
        Ok(Some(crate::demo::live_sample(self.started_at, now)))
    }
}
