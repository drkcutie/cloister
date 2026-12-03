//! The graph tile on Today (doc 59, R8 to R11): your Deep Hours as squares, This week · This
//! month · This year, with the period's total on top, the Streak under it, and a glance at your
//! cloister's closed days.
//!
//! Each square is shaded by its Deep Hours on fixed steps; Rest Days are outlined and today is
//! ringed. Locked In / Fell Off appear only in a square's hover text, and only for days the
//! backend has closed into a Receipt (the same Receipts the cloister shows): this model never
//! works a verdict out itself.

use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc};
use cloister_core::{deep_minutes_by_day, week_start, weekly_target_at, workday, State, Workday};
use cloister_sync::{CloisterView, Friend, Receipt};
use serde::{Deserialize, Serialize};

use super::Info;
use crate::receipts::{receipt_row, ReceiptVerdict};
use crate::scoreboard::deep_hours_figure;

/// Which period the graph shows. It opens on the Week; the app remembers the last one chosen
/// on this Device ([`crate::GraphSetting`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GraphPeriod {
    #[default]
    Week,
    Month,
    Year,
}

impl GraphPeriod {
    /// In the switch's order.
    pub const ALL: [GraphPeriod; 3] = [GraphPeriod::Week, GraphPeriod::Month, GraphPeriod::Year];

    /// The switch's words: "Week", "Month", "Year".
    pub fn label(self) -> &'static str {
        match self {
            GraphPeriod::Week => "Week",
            GraphPeriod::Month => "Month",
            GraphPeriod::Year => "Year",
        }
    }
}

/// How dark a square is: fixed steps of Deep Hours on the depth ramp (a day: none, under 1h,
/// 1 to 2h, 2 to 3h, 3h or more; a month in the Year by its total, on steps twenty times as
/// long, about a month of Workdays).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Shade {
    None,
    UnderOne,
    OneToTwo,
    TwoToThree,
    ThreePlus,
}

impl Shade {
    fn of(minutes: i64, step_minutes: i64) -> Shade {
        match minutes {
            m if m <= 0 => Shade::None,
            m if m < step_minutes => Shade::UnderOne,
            m if m < 2 * step_minutes => Shade::OneToTwo,
            m if m < 3 * step_minutes => Shade::TwoToThree,
            _ => Shade::ThreePlus,
        }
    }

    /// 0 (none) to 4 (3h or more), for the depth ramp.
    pub fn level(self) -> u8 {
        self as u8
    }
}

/// One square: a day (Week, Month) or a month (Year).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphCell {
    /// The day, or a month's first day.
    pub date: NaiveDate,
    /// "M" under a Week's square, "1" in a Month's, "Jan" in a Year's.
    pub name: String,
    pub shade: Shade,
    /// Outlined.
    pub rest_day: bool,
    /// Ringed in brass: today, or this month in the Year.
    pub today: bool,
    /// Still to come: empty, with no hover text.
    pub future: bool,
    /// "Tue 1 Dec · 2.5 Deep Hours · Locked In", "Sat 28 Nov · Rest Day".
    pub hover: Option<String>,
}

/// The graph for one period.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphView {
    pub period: GraphPeriod,
    /// The big figure: "6".
    pub figure: String,
    /// After it: "of 15 Deep Hours this week", "Deep Hours in December", "Deep Hours in 2026".
    pub label: String,
    /// Squares per row.
    pub columns: usize,
    /// Above the columns (a Month's weekday initials); empty otherwise.
    pub heading: Vec<&'static str>,
    /// Empty places before the first square (a Month starting mid-week).
    pub lead: usize,
    pub cells: Vec<GraphCell>,
}

/// "4 day Streak ⓘ", once there is one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreakLine {
    pub figure: String,
    pub label: &'static str,
    pub info: Info,
}

/// Your cloister at a glance: Friends' closed days only, never their live day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloisterGlance {
    /// Each Friend's initial, in the cloister's order (you are left out).
    pub initials: Vec<String>,
    /// "3 of 4 Locked In yesterday", "2 of 3 Locked In on Fri 2 Jan", or "No Receipts yet."
    pub text: String,
}

/// The graph tile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphTile {
    pub info: Info,
    pub week: GraphView,
    pub month: GraphView,
    pub year: GraphView,
    pub streak: Option<StreakLine>,
    /// Hidden when you're in no cloister, or alone in one.
    pub cloister: Option<CloisterGlance>,
}

impl GraphTile {
    pub fn view(&self, period: GraphPeriod) -> &GraphView {
        match period {
            GraphPeriod::Week => &self.week,
            GraphPeriod::Month => &self.month,
            GraphPeriod::Year => &self.year,
        }
    }
}

const WEEKDAYS: [&str; 7] = ["M", "T", "W", "T", "F", "S", "S"];

/// The graph tile at `now` (today being `today`): Deep Hours from `state` as the scoreboard
/// counts them, verdicts from your own Receipts in `cloister`.
pub(super) fn graph_tile(
    state: &State,
    today: NaiveDate,
    now: DateTime<Utc>,
    streak: Option<u32>,
    cloister: Option<&CloisterView>,
) -> GraphTile {
    let monday = week_start(today);
    let jan_1 = NaiveDate::from_ymd_opt(today.year(), 1, 1).expect("1 January");
    let dec_31 = NaiveDate::from_ymd_opt(today.year(), 12, 31).expect("31 December");
    let first = monday.min(jan_1);
    let last = (monday + Duration::days(6)).max(dec_31);
    let by_day = deep_minutes_by_day(state, first, last, now);
    let minutes = |d: NaiveDate| by_day[(d - first).num_days() as usize];

    let friends: &[Friend] = cloister
        .and_then(|v| v.cloister.as_ref())
        .map_or(&[], |c| c.friends.as_slice());
    let own: &[Receipt] = friends
        .iter()
        .find(|f| f.you)
        .map_or(&[], |f| f.receipts.as_slice());

    let day_cell = |date: NaiveDate, name: String| {
        let rest_day = workday(state, date, now) == Workday::RestDay;
        let future = date > today;
        let m = minutes(date);
        GraphCell {
            date,
            name,
            shade: if future {
                Shade::None
            } else {
                Shade::of(m, 60)
            },
            rest_day,
            today: date == today,
            future,
            hover: (!future).then(|| day_hover(date, m, rest_day, own)),
        }
    };

    let week_days: Vec<NaiveDate> = (0..7).map(|i| monday + Duration::days(i)).collect();
    let week_total: i64 = week_days.iter().map(|d| minutes(*d)).sum();
    let week = GraphView {
        period: GraphPeriod::Week,
        figure: deep_hours_figure(week_total),
        label: match weekly_target_at(state, now) {
            Some(target) => format!("of {target} Deep Hours this week"),
            None => "Deep Hours this week".into(),
        },
        columns: 7,
        heading: vec![],
        lead: 0,
        cells: week_days
            .iter()
            .zip(WEEKDAYS)
            .map(|(d, name)| day_cell(*d, name.into()))
            .collect(),
    };

    let month_first = today.with_day(1).expect("the first of the month");
    let month_days: Vec<NaiveDate> = month_first
        .iter_days()
        .take_while(|d| d.month() == today.month())
        .collect();
    let month = GraphView {
        period: GraphPeriod::Month,
        figure: deep_hours_figure(month_days.iter().map(|d| minutes(*d)).sum()),
        label: format!("Deep Hours in {}", today.format("%B")),
        columns: 7,
        heading: WEEKDAYS.to_vec(),
        lead: month_first.weekday().num_days_from_monday() as usize,
        cells: month_days
            .iter()
            .map(|d| day_cell(*d, d.day().to_string()))
            .collect(),
    };

    let months: Vec<NaiveDate> = (1..=12)
        .map(|m| NaiveDate::from_ymd_opt(today.year(), m, 1).expect("a month"))
        .collect();
    let month_total = |first: NaiveDate| -> i64 {
        first
            .iter_days()
            .take_while(|d| d.month() == first.month())
            .map(minutes)
            .sum()
    };
    let year = GraphView {
        period: GraphPeriod::Year,
        figure: deep_hours_figure(months.iter().map(|m| month_total(*m)).sum()),
        label: format!("Deep Hours in {}", today.year()),
        columns: 6,
        heading: vec![],
        lead: 0,
        cells: months
            .iter()
            .map(|&m| {
                let future = m > today;
                let total = month_total(m);
                GraphCell {
                    date: m,
                    name: m.format("%b").to_string(),
                    shade: if future {
                        Shade::None
                    } else {
                        Shade::of(total, 20 * 60)
                    },
                    rest_day: false,
                    today: m.month() == today.month(),
                    future,
                    hover: (!future).then(|| {
                        format!(
                            "{} · {} Deep Hours",
                            m.format("%B"),
                            deep_hours_figure(total)
                        )
                    }),
                }
            })
            .collect(),
    };

    GraphTile {
        info: Info::Graph,
        week,
        month,
        year,
        streak: streak.filter(|s| *s > 0).map(|s| StreakLine {
            figure: s.to_string(),
            label: "day Streak",
            info: Info::Streak,
        }),
        cloister: cloister
            .and_then(|v| v.cloister.as_ref())
            .and_then(|_| glance(friends, today)),
    }
}

/// "Tue 1 Dec · 2.5 Deep Hours · Locked In": the verdict only once the day's Receipt is out.
fn day_hover(date: NaiveDate, minutes: i64, rest_day: bool, own: &[Receipt]) -> String {
    let when = date.format("%a %-d %b").to_string();
    let hours = format!("{} Deep Hours", deep_hours_figure(minutes));
    if rest_day {
        return if minutes > 0 {
            format!("{when} · {hours} · Rest Day")
        } else {
            format!("{when} · Rest Day")
        };
    }
    match own.iter().find(|r| r.date == date).map(receipt_row) {
        Some(row) if row.verdict != ReceiptVerdict::RestDay => {
            format!("{when} · {hours} · {}", row.verdict.label())
        }
        _ => format!("{when} · {hours}"),
    }
}

/// Friends other than you, and how their latest closed Workday went.
fn glance(friends: &[Friend], today: NaiveDate) -> Option<CloisterGlance> {
    let others: Vec<&Friend> = friends.iter().filter(|f| !f.you).collect();
    if others.is_empty() {
        return None;
    }
    let initials = others
        .iter()
        .map(|f| {
            f.display_name
                .chars()
                .next()
                .map(|c| c.to_uppercase().to_string())
                .unwrap_or_default()
        })
        .collect();
    let workday = |f: &Friend, d: NaiveDate| {
        f.receipts
            .iter()
            .find(|r| r.date == d && !r.rest_day)
            .cloned()
    };
    let latest = others
        .iter()
        .flat_map(|f| f.receipts.iter().filter(|r| !r.rest_day).map(|r| r.date))
        .max();
    let text = match latest {
        None => "No Receipts yet.".to_string(),
        Some(d) => {
            let closed: Vec<Receipt> = others.iter().filter_map(|f| workday(f, d)).collect();
            let locked_in = closed
                .iter()
                .filter(|r| receipt_row(r).verdict == ReceiptVerdict::LockedIn)
                .count();
            let when = if d == today - Duration::days(1) {
                "yesterday".to_string()
            } else {
                format!("on {}", d.format("%a %-d %b"))
            };
            format!("{locked_in} of {} Locked In {when}", closed.len())
        }
    };
    Some(CloisterGlance { initials, text })
}
