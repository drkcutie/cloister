//! The Up next tile: the dark tile at the top left of Today's bento (doc 59). It answers "what
//! now?" and never goes empty. During the workday: the next deep Slot, else the next Slot of any
//! kind, else Shutdown Time, else the way to plan today. After Shutdown Time and on Rest Days
//! (R11 Q5): the Shutdown Ritual while it's due, else when the next Workday starts.

use chrono::{DateTime, Duration, NaiveDate, Utc};
use cloister_core::DayPlan;

use super::{RitualLink, ShutdownCountdown};
use crate::format::{clock, hours, Zone};

/// What Up next shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpNext {
    /// The next deep Slot, which starts its Deep Session on its own.
    DeepSlot {
        /// The Slot's label, or "Unlabelled".
        label: String,
        /// "1:00 – 3:00 PM · 2h".
        time: String,
        /// "1h 42m": a duration, never clock-like. Read with [`UpNext::UNTIL`].
        countdown: String,
    },
    /// No deep Slot left: the next Slot of any kind, "Supervisor call · 3:30 PM · in 45m".
    Slot { line: String },
    /// Nothing left today: "Shutdown Time at 5:00 PM", with a quieter Begin.
    NothingLeft { line: String },
    /// Nothing planned today: Plan today, or Begin.
    NothingPlanned,
    /// After Shutdown Time, while the Shutdown Ritual is due: the way into it. No Begin.
    Ritual,
    /// After Shutdown Time once the ritual is done, on Rest Days, and before Workday Start:
    /// when work starts again, "Tomorrow at 9:00 AM". No Begin.
    WorkdayStart { line: String },
}

impl UpNext {
    /// What follows a deep Slot's countdown.
    pub const UNTIL: &'static str = "until it starts on its own";

    /// The tile's main line: the deep Slot's label, or the line that stands in for it.
    pub fn text(&self) -> &str {
        match self {
            UpNext::DeepSlot { label, .. } => label,
            UpNext::Slot { line }
            | UpNext::NothingLeft { line }
            | UpNext::WorkdayStart { line } => line,
            UpNext::NothingPlanned => "Plan today, or begin a Deep Session",
            UpNext::Ritual => RitualLink::Due.text(),
        }
    }

    /// The Begin button's label.
    pub fn begin(&self) -> &'static str {
        match self {
            UpNext::DeepSlot { .. } => "Begin a Deep Session now",
            _ => "Begin a Deep Session",
        }
    }

    /// Whether Begin is the quieter button: with nothing left, and beside Plan today.
    pub fn quiet_begin(&self) -> bool {
        matches!(self, UpNext::NothingLeft { .. } | UpNext::NothingPlanned)
    }

    /// Whether the tile offers Begin: only during the workday.
    pub fn offers_begin(&self) -> bool {
        !matches!(self, UpNext::Ritual | UpNext::WorkdayStart { .. })
    }

    /// Whether the tile is the way into the Shutdown Ritual.
    pub fn opens_ritual(&self) -> bool {
        matches!(self, UpNext::Ritual)
    }

    /// Whether the tile offers "Plan today", which opens the plan editor.
    pub fn plan_today(&self) -> bool {
        matches!(self, UpNext::NothingPlanned)
    }
}

/// Up next at `now`, from today's plan and the countdown to Shutdown Time.
pub(super) fn up_next(
    plan: Option<&DayPlan>,
    shutdown: Option<&ShutdownCountdown>,
    now: DateTime<Utc>,
    zone: &Zone,
) -> UpNext {
    let Some(plan) = plan.filter(|p| !p.slots.is_empty()) else {
        return UpNext::NothingPlanned;
    };
    let mut ahead: Vec<_> = plan.slots.iter().filter(|s| s.starts_at > now).collect();
    ahead.sort_by_key(|s| (s.starts_at, s.id.clone()));
    if let Some(s) = ahead.iter().find(|s| s.deep) {
        return UpNext::DeepSlot {
            label: label(&s.label),
            time: format!(
                "{} · {}",
                span(s.starts_at, s.ends_at, zone),
                length(s.ends_at - s.starts_at)
            ),
            countdown: left(s.starts_at - now),
        };
    }
    if let Some(s) = ahead.first() {
        return UpNext::Slot {
            line: format!(
                "{} · {} · in {}",
                label(&s.label),
                clock(s.starts_at, zone),
                left(s.starts_at - now)
            ),
        };
    }
    UpNext::NothingLeft {
        line: match shutdown {
            Some(s) => format!("{} at {}", s.term, s.at),
            None => format!("Shutdown Time at {}", clock(plan.ends_at, zone)),
        },
    }
}

/// Up next after Shutdown Time, on Rest Days and before Workday Start: the Shutdown Ritual
/// while it's due, else when the next Workday starts, said from `today`.
pub(super) fn after_hours(
    ritual: Option<RitualLink>,
    next_start: Option<DateTime<Utc>>,
    today: NaiveDate,
    zone: &Zone,
) -> UpNext {
    if ritual == Some(RitualLink::Due) {
        return UpNext::Ritual;
    }
    let Some(start) = next_start else {
        return UpNext::WorkdayStart {
            line: "No Workday is set.".into(),
        };
    };
    let date = zone.date(start);
    let day = match (date - today).num_days() {
        0 => "Today".to_string(),
        1 => "Tomorrow".to_string(),
        2..=6 => date.format("%A").to_string(),
        _ => date.format("%a %-d %b").to_string(),
    };
    UpNext::WorkdayStart {
        line: format!("{day} at {}", clock(start, zone)),
    }
}

fn label(label: &str) -> String {
    if label.trim().is_empty() {
        "Unlabelled".into()
    } else {
        label.to_string()
    }
}

/// "1:00 – 3:00 PM": the shared AM or PM said once. "13:00 – 15:00" in 24-hour time.
fn span(from: DateTime<Utc>, to: DateTime<Utc>, zone: &Zone) -> String {
    let (a, b) = (clock(from, zone), clock(to, zone));
    for half in [" AM", " PM"] {
        if a.ends_with(half) && b.ends_with(half) {
            return format!("{} – {b}", a.trim_end_matches(half));
        }
    }
    format!("{a} – {b}")
}

/// "2h", "1h 30m", "45m": a Slot's length.
fn length(d: Duration) -> String {
    let mins = d.num_minutes().max(0);
    match (mins / 60, mins % 60) {
        (0, m) => format!("{m}m"),
        (h, 0) => format!("{h}h"),
        (h, m) => format!("{h}h {m}m"),
    }
}

/// "1h 42m", "45m": the time left, rounded up to the minute so it never reads "0m" early.
fn left(d: Duration) -> String {
    let secs = d.num_seconds().max(0);
    hours(Duration::minutes((secs + 59) / 60))
}
