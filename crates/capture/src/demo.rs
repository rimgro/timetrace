//! Deterministic demo timeline: a believable working day without a screen.

use chrono::{DateTime, Duration, NaiveDate, Utc};

use timetrace_core::model::{
    CaptureSample, CaptureTrigger, CapturedFrame, Element, TextSource, UiEventBucket,
};
use timetrace_core::util::{self, DayClock};

#[derive(Debug, Clone, Copy)]
pub struct Episode {
    pub app: &'static str,
    pub window: &'static str,
    pub lines: &'static [&'static str],
}

const EPISODES: &[Episode] = &[
    Episode {
        app: "Code",
        window: "timetrace-core — journal/worker.rs",
        lines: &[
            "fn process_window(...)",
            "cargo test -p timetrace-core journal",
            "model output failed validation",
        ],
    },
    Episode {
        app: "Telegram",
        window: "Рабочий чат",
        lines: &["Привет, посмотри PR с воркером", "Ок, гляну после тестов"],
    },
    Episode {
        app: "Figma",
        window: "Timetrace — day timeline",
        lines: &[
            "Day timeline / activity cards",
            "Auto layout, 12 columns",
            "Card states: provisional, final",
        ],
    },
    Episode {
        app: "YouTube",
        window: "Rust GUI frameworks in 2026",
        lines: &[
            "Recommended for you",
            "Rust UI frameworks comparison",
            "12:41",
        ],
    },
    Episode {
        app: "Code",
        window: "timetrace-core — evidence.rs",
        lines: &[
            "fn build(...) -> EvidencePack",
            "dedupe by simhash",
            "MAX_FRAMES",
        ],
    },
    Episode {
        app: "Notes",
        window: "Timetrace — release checklist",
        lines: &[
            "macOS capture permissions",
            "sign the app",
            "write migration notes",
        ],
    },
    Episode {
        app: "Code",
        window: "timetrace-desktop — src/main.rs",
        lines: &["Rune app skeleton", "day view", "API client"],
    },
    Episode {
        app: "Slack",
        window: "#design",
        lines: &[
            "Перенесли макет в компактный режим",
            "Выглядит лучше на 13 дюймах",
        ],
    },
];

/// Durations in minutes that line up with `EPISODES`.
const DURATIONS: &[i64] = &[90, 15, 90, 45, 60, 90, 60, 45];

fn sample(at: DateTime<Utc>, ep: &Episode) -> CaptureSample {
    let line = ep.lines[(at.timestamp() / 240) as usize % ep.lines.len()];
    let mut frame = CapturedFrame {
        captured_at: at,
        app: Some(ep.app.into()),
        window: Some(ep.window.into()),
        url: None,
        document: None,
        focused: true,
        device: Some("demo".into()),
        text: Some(format!("{line}\n{}", ep.window)),
        text_source: TextSource::Accessibility,
        elements: vec![
            Element {
                role: "AXWindow".into(),
                text: ep.window.into(),
                depth: 0,
                ..Default::default()
            },
            Element {
                role: "AXStaticText".into(),
                text: line.into(),
                depth: 2,
                ..Default::default()
            },
        ],
        snapshot_png: None,
        snapshot_path: None,
        snapshot_reuse: false,
        content_hash: String::new(),
        simhash: 0,
        idle: false,
        trigger: CaptureTrigger::Timer,
        visual_hash: 0,
    };
    frame.seal();
    CaptureSample {
        frame,
        events: vec![UiEventBucket {
            since_input_secs: None,
            at,
            clicks: 2,
            keys: 12,
            scroll: 1,
        }],
    }
}

/// A fixed 9-hour day starting at 09:00 local.
pub fn day(clock: &DayClock, day: NaiveDate) -> Vec<CaptureSample> {
    let (day_start, _) = clock.bounds(day);
    let start = day_start + Duration::hours(5);
    let mut out = Vec::new();
    let mut cursor = start;
    let mut ep_index = 0usize;
    let mut remaining = DURATIONS[0];
    let mut minute = 0i64;
    while minute < 540 {
        let ep = &EPISODES[ep_index % EPISODES.len()];
        out.push(sample(cursor, ep));
        cursor += Duration::minutes(4);
        minute += 4;
        remaining -= 4;
        if remaining <= 0 {
            ep_index += 1;
            remaining = DURATIONS[ep_index % DURATIONS.len()];
        }
    }
    out
}

/// One live sample, cycling through the same episodes every few minutes.
pub fn live_sample(started_at: DateTime<Utc>, now: DateTime<Utc>) -> CaptureSample {
    let elapsed = (now - started_at).num_minutes().max(0);
    let mut cursor = 0i64;
    let mut index = 0usize;
    let cycle: i64 = DURATIONS.iter().sum();
    let pos = elapsed % cycle;
    while cursor + DURATIONS[index % DURATIONS.len()] <= pos {
        cursor += DURATIONS[index % DURATIONS.len()];
        index += 1;
    }
    sample(now, &EPISODES[index % EPISODES.len()])
}

/// Useful for `doctor` and tests.
pub fn episode_count() -> usize {
    EPISODES.len()
}

/// Sanity check that durations and episodes stay aligned.
pub fn validate() -> bool {
    EPISODES.len() == DURATIONS.len() && util::parse_ts("2026-01-01T00:00:00Z").is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn demo_day_is_dense_and_varied() {
        let clock = DayClock {
            day_start_hour: 4,
            utc_offset_minutes: Some(0),
        };
        let d = NaiveDate::from_ymd_opt(2026, 3, 1).unwrap();
        let samples = day(&clock, d);
        assert!(samples.len() > 100);
        assert!(validate());
        let apps: std::collections::HashSet<_> =
            samples.iter().filter_map(|s| s.frame.app.clone()).collect();
        assert!(apps.len() >= 4);
    }

    #[test]
    fn live_sample_moves_between_apps() {
        let t0 = Utc.with_ymd_and_hms(2026, 3, 1, 9, 0, 0).unwrap();
        let a = live_sample(t0, t0 + Duration::minutes(1));
        let b = live_sample(t0, t0 + Duration::minutes(100));
        assert_ne!(a.frame.app, b.frame.app);
    }
}
