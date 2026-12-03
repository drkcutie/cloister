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
use crate::format::{clock, Zone};
use crate::receipts::{receipt_row, ReceiptVerdict};
use crate::scoreboard::deep_hours_figure;

/// Which tab the graph shows. It opens on Today; the app remembers the last one chosen on this
/// Device ([`crate::GraphSetting`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GraphPeriod {
    #[default]
    Today,
    Week,
    Month,
    Year,
}

impl GraphPeriod {
    /// In the tabs' order.
    pub const ALL: [GraphPeriod; 4] = [
        GraphPeriod::Today,
        GraphPeriod::Week,
        GraphPeriod::Month,
        GraphPeriod::Year,
    ];

    /// The tabs' words: "Today", "Week", "Month", "Year".
    pub fn label(self) -> &'static str {
        match self {
            GraphPeriod::Today => "Today",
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
    /// The same period as tally rows: a day each in the Week, a week each in the Month (from
    /// its first day in the month), a month each in the Year.
    pub rows: Vec<GraphRow>,
}

/// One tally row: its hours drawn as tally marks, its figure after them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphRow {
    /// "Mon", "12" (a week from the 12th), "Jan".
    pub label: String,
    pub minutes: i64,
    /// "4.5".
    pub figure: String,
    /// Holds today: highlighted.
    pub today: bool,
    /// All still to come: empty, with no figure or hover text.
    pub future: bool,
    /// A Rest Day (Week rows only).
    pub rest_day: bool,
    /// A day that reached the Daily Target (Week rows only): a brass mark.
    pub target_met: bool,
    pub hover: Option<String>,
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

/// The Today tab: today's Deep Hours against this Device's Daily Target (ADR 0012).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TodayGraph {
    /// The big figure's hours and minutes: "2" and "45" for 2h 45m.
    pub hours: String,
    pub minutes: String,
    /// Under it: "3h 15m to your 6h target."
    pub line: String,
    /// Today's Deep Hours have reached the Daily Target.
    pub met: bool,
    /// The bar: one segment per hour, up to the target or past it.
    pub segments: Vec<HourSegment>,
    /// Under the bar, at each whole hour from 0: "0", "1", ... "6h target".
    pub marks: Vec<HourMark>,
}

/// One hour of the Today bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HourSegment {
    /// Minutes of this hour worked, 0 to 60.
    pub filled: u8,
    /// An hour beyond the Daily Target: drawn in brass, with no empty track.
    pub past_target: bool,
}

/// A label under the Today bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HourMark {
    pub hour: u32,
    pub text: String,
    /// The Daily Target's hour, in brass.
    pub target: bool,
}

/// The graph tile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphTile {
    pub info: Info,
    pub today: TodayGraph,
    pub week: GraphView,
    pub month: GraphView,
    pub year: GraphView,
    pub streak: Option<StreakLine>,
    /// Hidden when you're in no cloister, or alone in one.
    pub cloister: Option<CloisterGlance>,
}

impl GraphTile {
    /// The Week, Month or Year; Today has its own view ([`GraphTile::today`]).
    pub fn view(&self, period: GraphPeriod) -> Option<&GraphView> {
        match period {
            GraphPeriod::Today => None,
            GraphPeriod::Week => Some(&self.week),
            GraphPeriod::Month => Some(&self.month),
            GraphPeriod::Year => Some(&self.year),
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
    target: i64,
    zone: &Zone,
    streak: Option<u32>,
    cloister: Option<&CloisterView>,
) -> GraphTile {
    let target_met = |m: i64| m >= target;
    let met_days = |days: &[NaiveDate], minutes: &dyn Fn(NaiveDate) -> i64| {
        days.iter()
            .filter(|d| **d <= today && target_met(minutes(**d)))
            .count()
    };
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
        rows: week_days
            .iter()
            .map(|&d| {
                let cell = day_cell(d, String::new());
                let m = minutes(d);
                GraphRow {
                    label: d.format("%a").to_string(),
                    minutes: if cell.future { 0 } else { m },
                    figure: deep_hours_figure(m),
                    today: cell.today,
                    future: cell.future,
                    rest_day: cell.rest_day,
                    target_met: !cell.future && target_met(m),
                    hover: cell.hover,
                }
            })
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
        rows: month_days
            .chunk_by(|a, b| week_start(*a) == week_start(*b))
            .map(|week| {
                let (first, last) = (week[0], week[week.len() - 1]);
                let future = first > today;
                let total: i64 = week
                    .iter()
                    .filter(|d| **d <= today)
                    .map(|d| minutes(*d))
                    .sum();
                GraphRow {
                    label: first.day().to_string(),
                    minutes: total,
                    figure: deep_hours_figure(total),
                    today: week.contains(&today),
                    future,
                    rest_day: false,
                    target_met: false,
                    hover: (!future).then(|| {
                        format!(
                            "{} to {} · {} Deep Hours · {}",
                            first.day(),
                            last.format("%-d %b"),
                            deep_hours_figure(total),
                            met_on(met_days(week, &minutes))
                        )
                    }),
                }
            })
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
    let days_of = |first: NaiveDate| -> Vec<NaiveDate> {
        first
            .iter_days()
            .take_while(|d| d.month() == first.month())
            .collect()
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
        rows: months
            .iter()
            .map(|&m| {
                let future = m > today;
                let total = month_total(m);
                GraphRow {
                    label: m.format("%b").to_string(),
                    minutes: total,
                    figure: deep_hours_figure(total),
                    today: m.month() == today.month(),
                    future,
                    rest_day: false,
                    target_met: false,
                    hover: (!future).then(|| {
                        format!(
                            "{} · {} Deep Hours · {}",
                            m.format("%B"),
                            deep_hours_figure(total),
                            met_on(met_days(&days_of(m), &minutes))
                        )
                    }),
                }
            })
            .collect(),
    };

    GraphTile {
        info: Info::Graph,
        today: today_graph(state, today, now, target, zone),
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

fn today_graph(
    state: &State,
    today: NaiveDate,
    now: DateTime<Utc>,
    target: i64,
    zone: &Zone,
) -> TodayGraph {
    let worked_by = |t: DateTime<Utc>| deep_minutes_by_day(state, today, today, t)[0];
    let worked = worked_by(now);
    let line = if worked >= target {
        let more = if worked > target {
            format!(" And {} more since.", hours_minutes(worked - target))
        } else {
            String::new()
        };
        format!(
            "Your {} target, met at {}.{more}",
            hours_minutes(target),
            clock(met_at(zone.day_start(now), now, target, worked_by), zone)
        )
    } else if worked == 0 {
        format!(
            "Nothing deep yet. Your target today is {}.",
            hours_minutes(target)
        )
    } else {
        format!(
            "{} to your {} target.",
            hours_minutes(target - worked),
            hours_minutes(target)
        )
    };
    let end = worked.max(target);
    let segments = (0..(end + 59) / 60)
        .map(|h| HourSegment {
            filled: (worked - h * 60).clamp(0, 60) as u8,
            past_target: h * 60 >= target,
        })
        .collect();
    let marks = (0..=end / 60)
        .map(|h| HourMark {
            hour: h as u32,
            text: if h * 60 == target {
                format!("{h}h target")
            } else {
                h.to_string()
            },
            target: h * 60 == target,
        })
        .collect();
    TodayGraph {
        hours: (worked / 60).to_string(),
        minutes: format!("{:02}", worked % 60),
        line,
        met: worked >= target,
        segments,
        marks,
    }
}

/// The first minute between `from` and `to` by which `worked_by` reached `target` (it only
/// grows with time).
fn met_at(
    from: DateTime<Utc>,
    to: DateTime<Utc>,
    target: i64,
    worked_by: impl Fn(DateTime<Utc>) -> i64,
) -> DateTime<Utc> {
    let (mut lo, mut hi) = (0, (to - from).num_minutes());
    while lo < hi {
        let mid = (lo + hi) / 2;
        if worked_by(from + Duration::minutes(mid)) >= target {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    from + Duration::minutes(lo)
}

/// "target met on 2 days", "target met on 1 day".
fn met_on(days: usize) -> String {
    match days {
        1 => "target met on 1 day".into(),
        n => format!("target met on {n} days"),
    }
}

/// "3h 15m", "6h", "45m".
fn hours_minutes(minutes: i64) -> String {
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m}m"),
        (h, 0) => format!("{h}h"),
        (h, m) => format!("{h}h {m}m"),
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
