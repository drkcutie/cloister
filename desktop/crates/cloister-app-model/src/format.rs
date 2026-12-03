//! How times and lengths are written on screen. Figures are set in Source Code Pro, so
//! every digit has the same width and the countdown never shifts.

use std::sync::atomic::{AtomicBool, Ordering};

use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, NaiveTime, TimeZone, Timelike, Utc};
use serde::{Deserialize, Serialize};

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

/// How a time of day is written: "1:00 PM" (the default) or "13:00". A display choice kept
/// on each Device ([`crate::ClockSetting`]), never a rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HourCycle {
    #[default]
    Twelve,
    TwentyFour,
}

/// The app's choice, set once from this Device's [`crate::ClockSetting`] and again when it
/// changes. Every [`clock`] reads it, so each screen follows without passing it around.
static TWENTY_FOUR: AtomicBool = AtomicBool::new(false);

/// Write every time of day from now on in `cycle`.
pub fn set_hour_cycle(cycle: HourCycle) {
    TWENTY_FOUR.store(cycle == HourCycle::TwentyFour, Ordering::Relaxed);
}

/// The choice every [`clock`] follows now.
pub fn hour_cycle() -> HourCycle {
    if TWENTY_FOUR.load(Ordering::Relaxed) {
        HourCycle::TwentyFour
    } else {
        HourCycle::Twelve
    }
}

/// "1:00 PM" (or "13:00"): a time of day in `zone`, as this Device writes it.
pub fn clock(t: DateTime<Utc>, zone: &Zone) -> String {
    clock_in(t, zone, hour_cycle())
}

/// "1:00 PM" or "13:00": a time of day in `zone`, in `cycle`.
pub fn clock_in(t: DateTime<Utc>, zone: &Zone, cycle: HourCycle) -> String {
    let time = match zone {
        Zone::Local => t.with_timezone(&Local).time(),
        Zone::Utc => t.time(),
    };
    time_of_day(i64::from(time.hour() * 60 + time.minute()), cycle)
}

/// "5:00 PM" or "17:00": `minute` minutes after midnight, in `cycle`. A day's end (24:00)
/// reads as midnight.
pub fn time_of_day(minute: i64, cycle: HourCycle) -> String {
    let minute = minute.rem_euclid(24 * 60);
    let (h, m) = (minute / 60, minute % 60);
    match cycle {
        HourCycle::TwentyFour => format!("{h:02}:{m:02}"),
        HourCycle::Twelve => {
            let (h, half) = twelve_hour(h);
            format!("{h}:{m:02} {half}")
        }
    }
}

/// "1 PM" or "13": the hour `minute` falls in, for a ruler of hours.
pub fn hour_mark(minute: i64, cycle: HourCycle) -> String {
    let h = minute.rem_euclid(24 * 60) / 60;
    match cycle {
        HourCycle::TwentyFour => format!("{h:02}"),
        HourCycle::Twelve => {
            let (h, half) = twelve_hour(h);
            format!("{h} {half}")
        }
    }
}

/// Hour `h` (0 to 23) on a 12-hour clock: 0 is 12 AM, 13 is 1 PM.
fn twelve_hour(h: i64) -> (i64, &'static str) {
    let half = if h < 12 { "AM" } else { "PM" };
    match h % 12 {
        0 => (12, half),
        h => (h, half),
    }
}

/// "1:00 – 3:00 PM": from `from` to `to` in `zone`, the shared AM or PM said once.
/// "13:00 – 15:00" in 24-hour time.
pub fn span(from: DateTime<Utc>, to: DateTime<Utc>, zone: &Zone) -> String {
    let (a, b) = (clock(from, zone), clock(to, zone));
    for half in [" AM", " PM"] {
        if a.ends_with(half) && b.ends_with(half) {
            return format!("{} – {b}", a.trim_end_matches(half));
        }
    }
    format!("{a} – {b}")
}

/// A stored "17:30" (Workday Start, Shutdown Time, a Slot's edge) as this Device writes
/// times. Anything that isn't a time is shown as it is.
pub fn hhmm_text(hhmm: &str) -> String {
    match NaiveTime::parse_from_str(hhmm.trim(), "%H:%M") {
        Ok(t) => time_of_day(i64::from(t.hour() * 60 + t.minute()), hour_cycle()),
        Err(_) => hhmm.to_string(),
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
