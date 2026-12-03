//! The Today page: home. What the day holds, what's done, what's left, and only what's wrong.
//!
//! During the workday it shows today's Day Plan to edit (or "Plan today" when there is none);
//! after Shutdown Time (Evening Lockdown, Rest Days) the next Workday's plan, read-only, with the
//! way into the Shutdown Ritual. Around the plan: Deep Hours today and this week against Planned
//! Deep Minutes, the time until Shutdown Time, a quiet Streak, and warnings only when something
//! is wrong.

use chrono::{DateTime, Duration, NaiveDate, NaiveTime, Utc};
use cloister_core::{
    day_plan, deep_minutes_by_day, lockdown, next_workday_start, ritual_due_at, ritual_screen,
    workday, Block, DayPlan, Length, RitualScreen, State, Workday,
};

use super::graph::graph_tile;
use cloister_sync::{Cat, Pose};

use super::biscuit::{biscuit, BiscuitDay, BiscuitTile, NextDeep, DEFAULT_NAME};
use super::up_next::{after_hours, up_next};
use super::{GraphTile, Info, LooseEndsTile, Today, UpNext, View, WorkdayEnded};
use cloister_sync::CloisterView;

use crate::day_plan::{DayPlanEditor, PlanBackend, DEFAULT_WORKDAY};
use crate::enforcer::Enforcer;
use crate::format::{clock, hours, span, Zone};
use crate::notice::Notice;
use crate::scoreboard::deep_hours_figure;

/// What Today needs from the account besides its state: whether this Device is online (None
/// when not signed in), your Streak, when the backend has said (None when unknown), the
/// cloister view as last read (None when not read or not signed in), and your Dachshund (still
/// `Cat` in code) as the backend last said: their name and pose.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AccountStatus {
    pub online: Option<bool>,
    pub streak: Option<u32>,
    pub cloister: Option<CloisterView>,
    pub cat: Cat,
    /// Your Dachshund's length as the Garden last said (30 cm until it has).
    pub length: Length,
}

/// The Today page.
#[derive(Debug, Clone, PartialEq)]
pub struct TodayPage {
    /// Today's local date.
    pub date: NaiveDate,
    /// "Monday 5 January".
    pub title: String,
    /// Today's plan to edit, or after Shutdown Time the next Workday's, read-only.
    pub plan: PlanView,
    /// "Rest Day" or "Evening Lockdown", the tag after the date. A Workday has none.
    pub tag: Option<&'static str>,
    /// What now: during the workday the next Slot; after Shutdown Time, on Rest Days and
    /// before Workday Start the Shutdown Ritual while it's due, else the next Workday Start.
    pub up_next: UpNext,
    /// The Deep Hours tile: today only (the week's total lives in the graph tile).
    pub deep_hours: DeepHoursTile,
    /// Under the day line's end, until then, on a Workday: "Shutdown Time ⓘ 17:00 · in 2h 15m".
    pub shutdown: Option<ShutdownCountdown>,
    /// Set during Evening Lockdown and on Rest Days: as the service sees it, else as the rules
    /// engine does when the service can't be reached.
    pub ended: Option<WorkdayEnded>,
    /// After Shutdown Time: the way into the Shutdown Ritual, or that it's done.
    pub ritual: Option<RitualLink>,
    /// Your Deep Hours as squares, This week · This month · This year, with the Streak and
    /// the cloister glance under them.
    pub graph: GraphTile,
    /// Only what is wrong, most serious first. Empty on a calm day.
    pub warnings: Vec<Warning>,
    /// Biscuit's tile: their day state and one line in their voice.
    pub biscuit: BiscuitTile,
    /// The open Loose Ends, to capture and let go any time.
    pub loose_ends: LooseEndsTile,
}

/// The time left until Shutdown Time (or, after a Shutdown Delay, the Shutdown Ritual).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShutdownCountdown {
    /// "Shutdown Time", or "Shutdown Ritual" after a Shutdown Delay.
    pub term: &'static str,
    /// The ⓘ beside the term, when it has one.
    pub info: Option<Info>,
    /// "17:00".
    pub at: String,
    /// "in 2h 15m".
    pub left: String,
    /// "after today's Shutdown Delay", when there was one.
    pub note: Option<&'static str>,
}

/// What an empty plan says, under the dachshund: a question that asks for the day, then a
/// quieter line on how it gets planned.
#[derive(Debug, Clone, PartialEq)]
pub struct EmptyPlan {
    /// "What matters today?"
    pub question: String,
    /// "Plan a deep Slot, and Biscuit will keep you company.", or for a later day that its
    /// plan is written in the Shutdown Ritual.
    pub line: String,
}

/// A Day Plan as Today shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanView {
    pub date: NaiveDate,
    /// "Today's plan", "Tomorrow's plan", "Monday's plan".
    pub heading: String,
    /// Only today's plan, once the workday has begun, can be edited on Today.
    pub editable: bool,
    /// In time order.
    pub slots: Vec<SlotRow>,
    /// Nothing planned: what to say instead of the Slots.
    pub empty: Option<EmptyPlan>,
    /// The day's bounds, "09:00" and "17:00".
    pub starts: String,
    pub ends: String,
    /// Where now falls on the day, 0 to 1, when it does (for drawing only).
    pub now_at: Option<f32>,
}

/// One Slot of a plan on Today.
#[derive(Debug, Clone, PartialEq)]
pub struct SlotRow {
    /// "9:00 – 10:30 AM", as Up next writes it.
    pub time: String,
    /// The label, or "Unlabelled".
    pub label: String,
    pub deep: bool,
    pub progress: SlotProgress,
    /// For deep Slots: that it starts its Deep Session on its own, is under way, or is done.
    pub note: Option<String>,
    /// Where it lies on the day, start and end from 0 to 1 (for drawing only).
    pub span: (f32, f32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotProgress {
    Ahead,
    UnderWay,
    Done,
}

/// The Deep Hours tile: "Deep Hours today ⓘ", one big "1.5", "of 3 planned". No percentages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeepHoursTile {
    pub title: &'static str,
    pub info: Info,
    pub figure: String,
    pub against: String,
}

/// The Shutdown Ritual from Today, after Shutdown Time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RitualLink {
    /// Due: a link that opens it.
    Due,
    /// Done for tonight.
    Completed,
}

impl RitualLink {
    pub fn text(self) -> &'static str {
        match self {
            RitualLink::Due => "Begin the Shutdown Ritual",
            RitualLink::Completed => "Shutdown complete.",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WarningKind {
    ServiceNotRunning,
    /// The prompt itself is [`View::rating`].
    DepthRatingOwed,
    DeviceOffline,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Warning {
    pub kind: WarningKind,
    pub text: String,
}

impl TodayPage {
    /// Nothing is planned today and it can be: Today offers "Plan today".
    pub fn plan_today(&self) -> bool {
        self.plan.editable && self.plan.empty.is_some()
    }

    /// The Day Plan editor for today's plan, when Today can edit it. It applies the Day Plan
    /// rules: a started deep Slot can't change, and Planned Deep Minutes only go up.
    pub fn editor(&self, backend: &impl PlanBackend, zone: Zone) -> Option<DayPlanEditor> {
        self.plan
            .editable
            .then(|| DayPlanEditor::open(backend, self.plan.date, zone))
    }
}

impl<E: Enforcer> Today<E> {
    /// The Today page at `local_now`, from the service's view and the account's `state`.
    pub fn page(
        &self,
        state: &State,
        local_now: DateTime<Utc>,
        account: &AccountStatus,
    ) -> TodayPage {
        let view = self.view(local_now);
        let now = self.server_now(local_now);
        let zone = self.zone();
        let date = zone.date(now);
        let due_today = ritual_due_at(state, date, now);
        // The service's view of the day, else the rules engine's own: Rest Days and Evening
        // Lockdown show on Today even when the service can't be reached.
        let ended = view.ended.clone().or_else(|| {
            lockdown(state, now)
                .map(|l| WorkdayEnded::new(l, next_workday_start(state, now), &zone))
        });
        let after_shutdown = ended.is_some() || due_today.is_some_and(|due| due <= now);

        let next_start =
            next_workday_start(state, now).or(ended.as_ref().and_then(|e| e.next_workday_start));
        // Your Dachshund's name, for what an empty plan says.
        let dog = account
            .cat
            .name
            .clone()
            .unwrap_or_else(|| DEFAULT_NAME.to_string());
        let plan = if after_shutdown {
            let next = next_start
                .map(|t| zone.date(t))
                .unwrap_or(date + Duration::days(1));
            plan_view(state, next, date, now, false, &dog, &zone)
        } else {
            plan_view(state, date, date, now, true, &dog, &zone)
        };

        let shutdown = due_today
            .filter(|due| !after_shutdown && *due > now)
            .map(|due| {
                let delayed =
                    matches!(workday(state, date, now), Workday::Bounds(_, s) if s != due);
                ShutdownCountdown {
                    term: if delayed {
                        "Shutdown Ritual"
                    } else {
                        "Shutdown Time"
                    },
                    info: (!delayed).then_some(Info::ShutdownTime),
                    at: clock(due, &zone),
                    left: format!("in {}", hours(due - now)),
                    note: delayed.then_some("after today's Shutdown Delay"),
                }
            });

        let ritual = match (after_shutdown, ritual_screen(state, now)) {
            (true, RitualScreen::Due) => Some(RitualLink::Due),
            (true, RitualScreen::Completed) => Some(RitualLink::Completed),
            _ => None,
        };

        let planned_today = planned_minutes(state, date, now);
        // Counted as the graph and Biscuit's "+today" count it: time already worked today.
        let counted = with_blocks(state, &self.blocks);
        let worked_today = deep_minutes_by_day(&counted, date, date, now)[0];
        let up_next = if after_shutdown {
            after_hours(ritual, next_start, date, &zone)
        } else {
            up_next(
                plan_of(state, date, now).as_ref(),
                shutdown.as_ref(),
                now,
                &zone,
            )
        };

        TodayPage {
            date,
            title: date.format("%A %-d %B").to_string(),
            plan,
            tag: ended.as_ref().map(|ended| {
                if ended.rest_day {
                    "Rest Day"
                } else {
                    "Evening Lockdown"
                }
            }),
            up_next,
            deep_hours: DeepHoursTile {
                title: "Deep Hours today",
                info: Info::DeepHours,
                figure: deep_hours_figure(worked_today),
                against: if planned_today > 0 {
                    format!("of {} planned", deep_hours_figure(planned_today))
                } else {
                    "none planned".into()
                },
            },
            shutdown,
            ritual,
            graph: graph_tile(
                &counted,
                date,
                now,
                i64::from(self.daily_target) * 60,
                &zone,
                account.streak,
                account.cloister.as_ref(),
            ),
            warnings: warnings(&view, account, &zone),
            biscuit: biscuit(BiscuitDay {
                name: account.cat.name.clone(),
                length: account.length,
                // The backend's pose is Away while your latest Receipt is Fell Off; the next
                // Begin ends it.
                missing_you: account.cat.pose == Pose::Away
                    && !self.begun_since(zone.day_start(now)),
                rest_day: ended.as_ref().is_some_and(|e| e.rest_day)
                    || workday(state, date, now) == Workday::RestDay,
                after_shutdown,
                ritual_done: ritual == Some(RitualLink::Completed),
                next_start: next_start.map(|t| clock(t, &zone)),
                next_deep: (!after_shutdown)
                    .then(|| next_deep_slot(state, date, now))
                    .flatten(),
            }),
            ended,
            loose_ends: LooseEndsTile::of(state),
        }
    }
}

/// Only what is wrong: the service isn't running, a Depth Rating is owed, this Device is
/// offline.
fn warnings(view: &View, account: &AccountStatus, zone: &Zone) -> Vec<Warning> {
    let mut warnings = vec![];
    if !view.reachable {
        warnings.push(Warning {
            kind: WarningKind::ServiceNotRunning,
            text: Notice::unreachable().text,
        });
    }
    if let Some(prompt) = &view.rating {
        let time = format!(
            "{} – {}",
            clock(prompt.starts_at, zone),
            clock(prompt.ends_at, zone)
        );
        warnings.push(Warning {
            kind: WarningKind::DepthRatingOwed,
            text: match &prompt.intent {
                Some(intent) => format!("A Depth Rating is owed for “{intent}”, {time}."),
                None => format!("A Depth Rating is owed for the Deep Session {time}."),
            },
        });
    }
    if account.online == Some(false) {
        warnings.push(Warning {
            kind: WarningKind::DeviceOffline,
            text: "This Device is offline. It keeps enforcing; your other Devices see what changes here once it's back.".into(),
        });
    }
    warnings
}

/// The account's state with the Blocks the service knows of, so a Deep Session counts on this
/// Device before it syncs (an id counts once).
fn with_blocks(state: &State, blocks: &[Block]) -> State {
    let mut state = state.clone();
    let known: Vec<String> = state.blocks.iter().map(|b| b.id.clone()).collect();
    state
        .blocks
        .extend(blocks.iter().filter(|b| !known.contains(&b.id)).cloned());
    state
}

/// The plan of `date` (saved, or its Schedule's draft), unless it's a Rest Day.
fn plan_of(state: &State, date: NaiveDate, now: DateTime<Utc>) -> Option<DayPlan> {
    if workday(state, date, now) == Workday::RestDay {
        return None;
    }
    day_plan(state, date)
}

/// Today's next deep Slot that hasn't started.
fn next_deep_slot(state: &State, date: NaiveDate, now: DateTime<Utc>) -> Option<NextDeep> {
    let slot = plan_of(state, date, now)?
        .slots
        .into_iter()
        .filter(|s| s.deep && s.starts_at > now)
        .min_by_key(|s| s.starts_at)?;
    let label = match slot.label.trim() {
        "" => "Deep work".to_string(),
        label => label.to_string(),
    };
    Some(NextDeep {
        slot_id: slot.id,
        label,
    })
}

fn planned_minutes(state: &State, date: NaiveDate, now: DateTime<Utc>) -> i64 {
    plan_of(state, date, now).map_or(0, |p| p.planned_deep_minutes)
}

fn plan_view(
    state: &State,
    date: NaiveDate,
    today: NaiveDate,
    now: DateTime<Utc>,
    editable: bool,
    dog: &str,
    zone: &Zone,
) -> PlanView {
    let plan = plan_of(state, date, now);
    let (starts_at, ends_at) = match (&plan, workday(state, date, now)) {
        (Some(p), _) => (p.starts_at, p.ends_at),
        (None, Workday::Bounds(a, b)) => (a, b),
        _ => {
            let at = |h| zone.at(date, NaiveTime::from_hms_opt(h, 0, 0).expect("hour"));
            (at(DEFAULT_WORKDAY.0), at(DEFAULT_WORKDAY.1))
        }
    };
    let length = (ends_at - starts_at).num_seconds().max(1) as f32;
    let at = |t: DateTime<Utc>| ((t - starts_at).num_seconds() as f32 / length).clamp(0.0, 1.0);
    let mut slots = plan.map(|p| p.slots).unwrap_or_default();
    slots.sort_by_key(|s| (s.starts_at, s.id.clone()));
    let slots: Vec<SlotRow> = slots
        .iter()
        .map(|s| {
            let progress = if s.ends_at <= now {
                SlotProgress::Done
            } else if s.starts_at <= now {
                SlotProgress::UnderWay
            } else {
                SlotProgress::Ahead
            };
            SlotRow {
                time: span(s.starts_at, s.ends_at, zone),
                label: if s.label.trim().is_empty() {
                    "Unlabelled".into()
                } else {
                    s.label.clone()
                },
                deep: s.deep,
                progress,
                note: s.deep.then(|| match progress {
                    SlotProgress::Ahead => format!(
                        "Starts its Deep Session at {} on its own.",
                        clock(s.starts_at, zone)
                    ),
                    SlotProgress::UnderWay => "Deep Session under way.".into(),
                    SlotProgress::Done => "Done.".into(),
                }),
                span: (at(s.starts_at), at(s.ends_at)),
            }
        })
        .collect();
    // The plan's day, named once: "Today", "Tomorrow" or its weekday.
    let day = if date == today {
        "Today".to_string()
    } else if date == today + Duration::days(1) {
        "Tomorrow".to_string()
    } else {
        date.format("%A").to_string()
    };
    let empty = slots.is_empty().then(|| {
        if date == today {
            EmptyPlan {
                question: "What matters today?".to_string(),
                line: format!("Plan a deep Slot, and {dog} will keep you company."),
            }
        } else {
            let when = if date == today + Duration::days(1) {
                "tomorrow".to_string()
            } else {
                format!("on {day}")
            };
            EmptyPlan {
                question: format!("What matters {when}?"),
                line: format!(
                    "Nothing is planned for {} yet. It's written in the Shutdown Ritual.",
                    date.format("%a %-d %b")
                ),
            }
        }
    });
    let heading = format!("{day}'s plan");
    PlanView {
        date,
        heading,
        // Before Workday Start the day hasn't begun: its plan is only read until then.
        editable: editable && lockdown(state, now).is_none(),
        slots,
        empty,
        starts: clock(starts_at, zone),
        ends: clock(ends_at, zone),
        now_at: (starts_at..ends_at).contains(&now).then(|| at(now)),
    }
}
