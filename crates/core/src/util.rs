//! Small helpers: time parsing, day boundaries, hashes, text trimming.

use chrono::{DateTime, Duration, Local, NaiveDate, Offset, TimeZone, Utc};

/// Canonical wire format for timestamps (UTC, millisecond precision).
pub fn ts(t: DateTime<Utc>) -> String {
    t.to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

pub fn now() -> DateTime<Utc> {
    let mut t = Utc::now();
    t = t.with_nanosecond_zero();
    t
}

trait Nano {
    fn with_nanosecond_zero(self) -> Self;
}

impl Nano for DateTime<Utc> {
    fn with_nanosecond_zero(self) -> Self {
        use chrono::Timelike;
        self.with_nanosecond(0).unwrap_or(self)
    }
}

/// Parses RFC3339, also accepting a trailing `Z` and space-separated timestamps
/// produced by SQLite's `datetime()`.
pub fn parse_ts(s: &str) -> Option<DateTime<Utc>> {
    if let Ok(t) = DateTime::parse_from_rfc3339(s) {
        return Some(t.with_timezone(&Utc));
    }
    for fmt in ["%Y-%m-%d %H:%M:%S%.f%:z", "%Y-%m-%d %H:%M:%S%.f"] {
        if let Ok(t) = DateTime::parse_from_str(s, fmt) {
            return Some(t.with_timezone(&Utc));
        }
        if let Ok(t) = chrono::NaiveDateTime::parse_from_str(s, fmt) {
            return Some(Utc.from_utc_datetime(&t));
        }
    }
    None
}

pub fn hash_hex(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

/// 64-bit simhash over whitespace tokens, used to collapse near-identical frames.
pub fn simhash(text: &str) -> u64 {
    let mut v = [0i32; 64];
    let mut any = false;
    for token in text.split_whitespace() {
        let h = u64::from_le_bytes(
            blake3::hash(token.as_bytes()).as_bytes()[..8]
                .try_into()
                .unwrap(),
        );
        any = true;
        for (i, slot) in v.iter_mut().enumerate() {
            if (h >> i) & 1 == 1 {
                *slot += 1;
            } else {
                *slot -= 1;
            }
        }
    }
    if !any {
        return 0;
    }
    let mut out = 0u64;
    for (i, slot) in v.iter().enumerate() {
        if *slot > 0 {
            out |= 1 << i;
        }
    }
    out
}

pub fn hamming(a: u64, b: u64) -> u32 {
    (a ^ b).count_ones()
}

/// Truncates on a character boundary.
pub fn clip(s: &str, max_chars: usize) -> String {
    let mut out = String::with_capacity(max_chars.min(s.len()));
    for (i, ch) in s.chars().enumerate() {
        if i >= max_chars {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}

/// Normalises whitespace and clips; used for evidence text samples.
pub fn clean_text(s: &str, max_chars: usize) -> String {
    let mut out = String::with_capacity(s.len().min(max_chars * 2));
    let mut last_space = false;
    for ch in s.chars() {
        if ch.is_whitespace() {
            if !last_space && !out.is_empty() {
                out.push(' ');
            }
            last_space = true;
        } else {
            out.push(ch);
            last_space = false;
        }
    }
    clip(out.trim(), max_chars)
}

/// A local "day" starts at `day_start_hour` (04:00 by default), so work after
/// midnight belongs to the previous day.
#[derive(Debug, Clone, Copy)]
pub struct DayClock {
    pub day_start_hour: u32,
    /// Fixed offset in minutes, or `None` for the machine's current local offset.
    pub utc_offset_minutes: Option<i32>,
}

impl Default for DayClock {
    fn default() -> Self {
        Self {
            day_start_hour: 4,
            utc_offset_minutes: None,
        }
    }
}

impl DayClock {
    fn offset_seconds(&self, at: DateTime<Utc>) -> i32 {
        self.utc_offset_minutes.map(|m| m * 60).unwrap_or_else(|| {
            Local
                .offset_from_utc_datetime(&at.naive_utc())
                .fix()
                .local_minus_utc()
        })
    }

    /// Local date label for the day containing `at`.
    pub fn day_of(&self, at: DateTime<Utc>) -> NaiveDate {
        let local = at + Duration::seconds(self.offset_seconds(at) as i64);
        let shifted = local - Duration::hours(self.day_start_hour as i64);
        shifted.date_naive()
    }

    /// UTC interval `[start, end)` for the local day starting at `day` 04:00.
    pub fn bounds(&self, day: NaiveDate) -> (DateTime<Utc>, DateTime<Utc>) {
        let naive = day
            .and_hms_opt(self.day_start_hour, 0, 0)
            .unwrap_or_else(|| day.and_hms_opt(0, 0, 0).unwrap());
        // Interpret `naive` in local offset for that instant.
        let approx = Utc.from_utc_datetime(&naive);
        let off = self.offset_seconds(approx);
        let start = approx - Duration::seconds(off as i64);
        (start, start + Duration::days(1))
    }

    /// Local clock hour (0–23) for `at`, used by dashboards and heatmaps.
    pub fn local_hour(&self, at: DateTime<Utc>) -> u32 {
        use chrono::Timelike;
        (at + Duration::seconds(self.offset_seconds(at) as i64)).hour()
    }

    /// Local wall-clock time for `at`.
    pub fn local_time(&self, at: DateTime<Utc>) -> DateTime<Utc> {
        at + Duration::seconds(self.offset_seconds(at) as i64)
    }

    /// The day label and its bounds for the instant `at`.
    pub fn day_bounds_at(&self, at: DateTime<Utc>) -> (NaiveDate, DateTime<Utc>, DateTime<Utc>) {
        let day = self.day_of(at);
        let (s, e) = self.bounds(day);
        (day, s, e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn simhash_is_stable_and_near_duplicates_are_close() {
        let a = simhash("figma design review with the team");
        let b = simhash("figma design review with the team!");
        let c = simhash("unrelated telegram conversation about lunch");
        assert_eq!(a, simhash("figma design review with the team"));
        assert!(hamming(a, b) < hamming(a, c));
    }

    #[test]
    fn day_boundary_is_four_am_local() {
        let clock = DayClock {
            day_start_hour: 4,
            utc_offset_minutes: Some(180),
        };
        let at = Utc.with_ymd_and_hms(2026, 3, 1, 2, 30, 0).unwrap(); // 05:30 local
        let (day, start, end) = clock.day_bounds_at(at);
        assert_eq!(day, NaiveDate::from_ymd_opt(2026, 3, 1).unwrap());
        assert_eq!(start, Utc.with_ymd_and_hms(2026, 3, 1, 1, 0, 0).unwrap());
        assert_eq!(end, Utc.with_ymd_and_hms(2026, 3, 2, 1, 0, 0).unwrap());
    }

    #[test]
    fn late_night_belongs_to_previous_day() {
        let clock = DayClock {
            day_start_hour: 4,
            utc_offset_minutes: Some(0),
        };
        let at = Utc.with_ymd_and_hms(2026, 3, 1, 2, 0, 0).unwrap();
        assert_eq!(
            clock.day_of(at),
            NaiveDate::from_ymd_opt(2026, 2, 28).unwrap()
        );
    }

    #[test]
    fn parses_sqlite_style_timestamps() {
        assert!(parse_ts("2026-03-01 12:00:00+00:00").is_some());
        assert!(parse_ts("2026-03-01T12:00:00.123Z").is_some());
    }
}
