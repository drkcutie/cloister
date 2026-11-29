//! What the cloister shows of a Friend's days: their Receipts (newest first), their latest
//! verdict and its playful line (Workdays only), their Streak and their week. The backend decides all of it
//! (`fixtures/receipts`); this is the copy layer. Verdict lines are keyed by the backend's copy
//! keys and are about the day, never the person.

use chrono::{Duration, NaiveDate};
use cloister_sync::{Receipt, ReceiptRitual, Verdict, WeekFigures};

use crate::format::hours;

/// A Receipt's verdict as the screen shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReceiptVerdict {
    LockedIn,
    FellOff,
    RestDay,
}

impl ReceiptVerdict {
    pub fn label(self) -> &'static str {
        match self {
            ReceiptVerdict::LockedIn => "Locked In",
            ReceiptVerdict::FellOff => "Fell Off",
            ReceiptVerdict::RestDay => "Rest Day",
        }
    }
}

/// A Workday Receipt's playful line: the backend's copy key (`locked_in_1`..`locked_in_6`,
/// `fell_off_1`..`fell_off_6`), the same for every viewer. A Rest Day has no verdict, so no line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerdictLine {
    LockedIn(u8),
    FellOff(u8),
}

const LOCKED_IN_LINES: [&str; 6] = [
    "The plan held, start to finish.",
    "A day that did what it said it would.",
    "Deep work in, ritual done. Tidy.",
    "That day ran on rails.",
    "The plan showed up and the day kept it.",
    "Planned, worked, closed. A good day's paperwork.",
];

const FELL_OFF_LINES: [&str; 6] = [
    "A slack day. It happens.",
    "The plan and the day went separate ways.",
    "That day wandered off somewhere.",
    "A day with a leaky plan.",
    "Not that day's finest hour.",
    "The day slipped its leash.",
];

impl VerdictLine {
    /// The line a copy key names, or None for a key of no verdict.
    pub fn from_key(key: &str) -> Option<VerdictLine> {
        let (kind, n) = key.rsplit_once('_')?;
        let n = n.parse().ok()?;
        match kind {
            "locked_in" => Some(VerdictLine::LockedIn(n)),
            "fell_off" => Some(VerdictLine::FellOff(n)),
            _ => None,
        }
    }

    /// Its wording. A number this build doesn't know yet still reads as a line of its verdict.
    pub fn words(self) -> &'static str {
        let (lines, fallback, n) = match self {
            VerdictLine::LockedIn(n) => (&LOCKED_IN_LINES, "The plan held.", n),
            VerdictLine::FellOff(n) => (&FELL_OFF_LINES, "That day got away.", n),
        };
        usize::from(n)
            .checked_sub(1)
            .and_then(|i| lines.get(i))
            .copied()
            .unwrap_or(fallback)
    }
}

/// Whether you can ring the Bell on a Receipt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BellState {
    /// Not a Bell's Receipt: Locked In, a Rest Day, or your own.
    None,
    /// A Friend's Fell Off Receipt: you may ring it, once.
    Ring,
    /// You rang it.
    Rung,
}

/// One Receipt as a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceiptRow {
    /// The Friend's local date, for ringing the Bell.
    pub day: NaiveDate,
    pub bell: BellState,
    /// "Fri 9 Jan": the Friend's own date.
    pub date: String,
    pub verdict: ReceiptVerdict,
    /// The verdict's line; None on a Rest Day.
    pub line: Option<&'static str>,
    /// "1h 20m of 1h 40m deep", "Ritual done", "Used the Shutdown Delay"; empty on a Rest Day.
    pub details: Vec<String>,
}

/// A Friend's week, in counts only (no ranking: rows keep the cloister's order).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeekRow {
    /// "Week of Mon 5 Jan"
    pub week_of: String,
    /// "2 of 5 Workdays Locked In"
    pub locked_in: String,
    /// "1 Missed Ritual"
    pub missed_rituals: String,
    /// "0 Shutdown Delays"
    pub shutdown_delays: String,
    /// "3 Breaches"
    pub breaches: String,
}

fn minutes(n: u32) -> String {
    hours(Duration::minutes(i64::from(n)))
}

fn count(n: u32, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

pub fn receipt_row(r: &Receipt) -> ReceiptRow {
    let date = r.date.format("%a %-d %b").to_string();
    if r.rest_day {
        return ReceiptRow {
            day: r.date,
            bell: BellState::None,
            date,
            verdict: ReceiptVerdict::RestDay,
            line: None,
            details: vec![],
        };
    }
    let (done, planned) = (
        r.deep_minutes.unwrap_or(0),
        r.planned_deep_minutes.unwrap_or(0),
    );
    let mut details = vec![if planned == 0 {
        format!("{} deep, nothing planned", minutes(done))
    } else {
        format!("{} of {} deep", minutes(done), minutes(planned))
    }];
    details.push(match r.ritual {
        Some(ReceiptRitual::Completed) => "Ritual done".into(),
        _ => "Missed Ritual".into(),
    });
    if r.shutdown_delay {
        details.push("Used the Shutdown Delay".into());
    }
    ReceiptRow {
        day: r.date,
        bell: BellState::None,
        date,
        verdict: match r.verdict {
            Some(Verdict::LockedIn) => ReceiptVerdict::LockedIn,
            _ => ReceiptVerdict::FellOff,
        },
        line: r
            .line
            .as_deref()
            .and_then(VerdictLine::from_key)
            .map(VerdictLine::words),
        details,
    }
}

pub fn week_row(w: &WeekFigures) -> WeekRow {
    WeekRow {
        week_of: format!("Week of {}", w.week_start.format("%a %-d %b")),
        locked_in: format!(
            "{} of {} Locked In",
            w.locked_in,
            count(w.workdays, "Workday", "Workdays")
        ),
        missed_rituals: count(w.missed_rituals, "Missed Ritual", "Missed Rituals"),
        shutdown_delays: count(w.shutdown_delays, "Shutdown Delay", "Shutdown Delays"),
        breaches: count(w.breaches, "Breach", "Breaches"),
    }
}
