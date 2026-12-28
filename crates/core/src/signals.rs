//! Five-second observations independent of screenshot deduplication.
use crate::{Result, db::Db, util};
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Input {
    pub keys: u32,
    pub clicks: u32,
    pub scroll: u32,
    pub moves: u32,
    pub switches: u32,
}

impl Input {
    pub fn add(&mut self, other: &Self) {
        self.keys += other.keys;
        self.clicks += other.clicks;
        self.scroll += other.scroll;
        self.moves += other.moves;
        self.switches += other.switches;
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Player {
    pub app: String,
    pub state: String,
    pub title: String,
    pub artist: String,
}

/// None means unavailable, distinct from a successful empty observation.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Media {
    pub sound: Option<Vec<String>>,
    pub mic: Option<Vec<String>>,
    pub players: Option<Vec<Player>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Sample {
    pub at: DateTime<Utc>,
    pub foreground: String,
    pub input: Option<Input>,
    pub media: Media,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Run {
    pub first: DateTime<Utc>,
    pub last: DateTime<Utc>,
    pub samples: u32,
    pub foreground: String,
    pub input: Option<Input>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input_last_60s: Option<Input>,
    pub media: Media,
}

/// Collapse consecutive equal states, preserving pauses, track changes and gaps.
/// Input totals are disjoint; rolling windows can be recomputed from samples.
pub fn runs(samples: &[Sample], start: DateTime<Utc>, end: DateTime<Utc>) -> Vec<Run> {
    let mut out: Vec<Run> = vec![];
    for s in &samples[samples.partition_point(|s| s.at < start)..] {
        if s.at >= end {
            break;
        }
        if let Some(r) = out.last_mut()
            && s.at - r.last <= Duration::seconds(8)
            && s.at - r.first < Duration::minutes(1)
            && r.foreground == s.foreground
            && r.media == s.media
            && r.input.is_some() == s.input.is_some()
        {
            r.last = s.at;
            r.samples += 1;
            if let (Some(total), Some(i)) = (&mut r.input, &s.input) {
                total.add(i);
            }
        } else {
            out.push(Run {
                first: s.at,
                last: s.at,
                samples: 1,
                foreground: s.foreground.clone(),
                input: s.input.clone(),
                input_last_60s: None,
                media: s.media.clone(),
            });
        }
    }
    for r in &mut out {
        let end = samples.partition_point(|s| s.at <= r.last);
        let mut cursor = r.last;
        let mut sum = Input::default();
        for s in samples[..end]
            .iter()
            .rev()
            .take_while(|s| r.last - s.at < Duration::minutes(1))
        {
            let Some(input) = &s.input else { break };
            if cursor - s.at > Duration::seconds(8) {
                break;
            }
            cursor = s.at;
            sum.add(input);
            if r.last - cursor >= Duration::seconds(55) {
                r.input_last_60s = Some(sum);
                break;
            }
        }
    }
    out
}

#[test]
fn disjoint_totals_and_rolling_input_survive_track_changes_but_not_gaps() {
    let db = Db::in_memory().unwrap();
    let start = util::parse_ts("2026-01-01T10:00:00Z").unwrap();
    for i in (0..13).chain([20]) {
        db.insert_signal(&Sample {
            at: start + Duration::seconds(i * 5),
            foreground: "Code".into(),
            input: Some(Input {
                keys: 1,
                ..Default::default()
            }),
            media: Media {
                sound: Some(if i < 6 { vec![] } else { vec!["player".into()] }),
                ..Default::default()
            },
        })
        .unwrap();
    }
    let end = start + Duration::minutes(2);
    let samples = db.signals_between(start, end).unwrap();
    let grouped = runs(&samples, start, end);
    assert_eq!(grouped.len(), 3);
    assert_eq!(grouped[1].input.as_ref().unwrap().keys, 7);
    assert_eq!(grouped[1].input_last_60s.as_ref().unwrap().keys, 12);
    assert!(grouped[2].input_last_60s.is_none());
    db.delete_frames_before(end).unwrap();
    assert!(db.signals_between(start, end).unwrap().is_empty());
}

impl Db {
    pub fn insert_signal(&self, sample: &Sample) -> Result<()> {
        self.lock().execute(
            "INSERT INTO activity_signals(at,sample) VALUES (?1,?2)",
            [util::ts(sample.at), serde_json::to_string(sample)?],
        )?;
        Ok(())
    }

    pub fn signals_between(&self, start: DateTime<Utc>, end: DateTime<Utc>) -> Result<Vec<Sample>> {
        let conn = self.lock();
        let mut stmt =
            conn.prepare("SELECT sample FROM activity_signals WHERE at>=?1 AND at<?2 ORDER BY at")?;
        let rows = stmt.query_map([util::ts(start), util::ts(end)], |r| r.get::<_, String>(0))?;
        rows.map(|row| Ok(serde_json::from_str(&row?)?)).collect()
    }
}
