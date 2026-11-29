//! How times and lengths are written on screen. Figures are set in Source Code Pro, so
//! every digit has the same width and the countdown never shifts.

use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, NaiveTime, TimeZone, Utc};

/// The timezone the app shows times in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Zone {
    #[default]
    Local,
    Utc,
}

impl Zone {
    /// The start of the ISO week (Monday 00:00) containing `t`, in this zone.
    pub fn week_start(&self, t: DateTime<Utc>) -> DateTime<Utc> {
        match self {
            Zone::Local => week_start_in(&Local, t),
            Zone::Utc => week_start_in(&Utc, t),
        }
    }

    /// The date of `t` in this zone.
    pub fn date(&self, t: DateTime<Utc>) -> NaiveDate {
        match self {
            Zone::Local => t.with_timezone(&Local).date_naive(),
            Zone::Utc => t.date_naive(),
        }
    }

    /// The start (00:00) of the day containing `t`, in this zone.
    pub fn day_start(&self, t: DateTime<Utc>) -> DateTime<Utc> {
        match self {
            Zone::Local => day_start_in(&Local, t),
            Zone::Utc => day_start_in(&Utc, t),
        }
    }
}

/// The start of the day containing `t` in `zone`: local midnight, or where the clocks skip
/// midnight (a DST change at 00:00, as in Chile), the day's first minute that exists.
pub fn day_start_in<Z: TimeZone>(zone: &Z, t: DateTime<Utc>) -> DateTime<Utc> {
    first_moment(zone, t.with_timezone(zone).date_naive()).unwrap_or(t)
}

/// The start of the ISO week (Monday's first moment) containing `t` in `zone`.
pub fn week_start_in<Z: TimeZone>(zone: &Z, t: DateTime<Utc>) -> DateTime<Utc> {
    let local = t.with_timezone(zone);
    let days = i64::from(local.weekday().num_days_from_monday());
    first_moment(zone, local.date_naive() - Duration::days(days)).unwrap_or(t)
}

/// The first minute of `date` that exists in `zone`. A skipped stretch is at most a few
/// hours, so the day always has one.
fn first_moment<Z: TimeZone>(zone: &Z, date: NaiveDate) -> Option<DateTime<Utc>> {
    let midnight = date.and_time(NaiveTime::MIN);
    (0..24 * 60).find_map(|minute| {
        zone.from_local_datetime(&(midnight + Duration::minutes(minute)))
            .earliest()
            .map(|d| d.with_timezone(&Utc))
    })
}

/// "11:00": a time of day in `zone`, 24-hour.
pub fn clock(t: DateTime<Utc>, zone: &Zone) -> String {
    match zone {
        Zone::Local => cloister_core::hhmm(&t.with_timezone(&Local)),
        Zone::Utc => cloister_core::hhmm(&t),
    }
}

/// "Wed 4 Feb": a day in `zone`.
pub fn day(t: DateTime<Utc>, zone: &Zone) -> String {
    match zone {
        Zone::Local => t.with_timezone(&Local).format("%a %-d %b").to_string(),
        Zone::Utc => t.format("%a %-d %b").to_string(),
    }
}

/// "47:12" under an hour, "1:30:00" from an hour up. Rounded up to the second, so the
/// countdown reaches 0:00 exactly when the Block ends.
pub fn countdown(remaining: Duration) -> String {
    let millis = remaining.num_milliseconds().max(0);
    let secs = (millis + 999) / 1000;
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

/// "2h 15m", "45m": Deep Hours and Block lengths.
pub fn hours(d: Duration) -> String {
    let mins = d.num_minutes().max(0);
    match (mins / 60, mins % 60) {
        (0, m) => format!("{m}m"),
        (h, m) => format!("{h}h {m:02}m"),
    }
}
