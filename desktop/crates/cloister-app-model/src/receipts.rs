//! What the cloister shows of a Friend's days: their Receipts (newest first), their latest
//! verdict and its playful line, their Streak and their week. The backend decides all of it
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

/// The wording of a verdict line key (`locked_in_1`..`locked_in_6`, `fell_off_1`..`fell_off_6`,
/// `rest_day_1`..`rest_day_4`). An unknown key still reads as a line of its kind.
pub fn verdict_line(key: &str) -> &'static str {
    match key {
        "locked_in_1" => "The plan held, start to finish.",
        "locked_in_2" => "A day that did what it said it would.",
        "locked_in_3" => "Deep work in, ritual done. Tidy.",
        "locked_in_4" => "That day ran on rails.",
        "locked_in_5" => "The plan showed up and the day kept it.",
        "locked_in_6" => "Planned, worked, closed. A good day's paperwork.",
        "fell_off_1" => "A slack day. It happens.",
        "fell_off_2" => "The plan and the day went separate ways.",
        "fell_off_3" => "That day wandered off somewhere.",
        "fell_off_4" => "A day with a leaky plan.",
        "fell_off_5" => "Not that day's finest hour.",
        "fell_off_6" => "The day slipped its leash.",
        "rest_day_1" => "A day off, fully off.",
        "rest_day_2" => "Rest, as planned.",
        "rest_day_3" => "The desk had the day off.",
        "rest_day_4" => "A recharging day.",
        k if k.starts_with("locked_in") => "The plan held.",
        k if k.starts_with("fell_off") => "That day got away.",
        k if k.starts_with("rest_day") => "A day of rest.",
        _ => "A day in the cloister.",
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
    pub line: &'static str,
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
    let line = verdict_line(&r.line);
    if r.rest_day {
        return ReceiptRow {
            day: r.date,
            bell: BellState::None,
            date,
            verdict: ReceiptVerdict::RestDay,
            line,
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
        line,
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
