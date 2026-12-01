//! The Schedule screen: your repeating week. Each Workday has its Slots (deep or not) between
//! Workday Start and Shutdown Time; Rest Days have none. Saving puts one Schedule per changed
//! Workday through `PutSchedule` (ids [`SCHEDULE_IDS`]); the backend fills each evening's
//! draft Day Plan from them.
//!
//! The ratchet (ADR 0001): a changed day applies from today only if today hasn't started and
//! the change doesn't cut today's Planned Deep Minutes; otherwise today keeps the plan it has
//! (the rules save it as today's Day Plan) and the change applies from that weekday's next
//! turn. A day whose Day Plan is already saved keeps it too. [`ScheduleForm::changes`] says,
//! per changed day, from when.
//!
//! A Schedule made elsewhere that covers several days (say "weekdays") is read day by day;
//! saving a change to one of its days first takes that day out of it, through the same
//! command, so the ratchet sees the old plan go.

use chrono::{DateTime, Datelike, Duration, NaiveDate, NaiveTime, TimeZone, Utc};
use chrono_tz::Tz;
use cloister_core::{decide, settings_at, Command, Outcome, Schedule, ScheduleSlot, State};

use crate::day_plan::{PlanBackend, DEFAULT_WORKDAY, STEP_MINUTES};
use crate::notice::Notice;

/// The id of each Workday's own Schedule, Monday first.
pub const SCHEDULE_IDS: [&str; 7] = [
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
];

const NAMES: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

/// A Slot of the week, in minutes from local midnight.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeekSlot {
    pub start_minute: i64,
    pub end_minute: i64,
    pub label: String,
    pub deep: bool,
}

impl WeekSlot {
    /// "09:00".
    pub fn starts(&self) -> String {
        hhmm(self.start_minute)
    }

    pub fn ends(&self) -> String {
        hhmm(self.end_minute)
    }

    pub fn minutes(&self) -> i64 {
        self.end_minute - self.start_minute
    }
}

/// One day of the week as the form has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleDay {
    /// ISO day, 1 = Monday.
    pub day: u8,
    pub name: &'static str,
    pub rest_day: bool,
    pub slots: Vec<WeekSlot>,
    /// Planned Deep Minutes this day's Schedule gives it.
    pub deep_minutes: i64,
    /// Edited since opening.
    pub changed: bool,
}

/// From when a changed day's new Schedule applies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleChange {
    /// ISO day.
    pub day: u8,
    /// The first date that runs on it.
    pub from: NaiveDate,
    /// Today is this day, and keeps the plan it has (it had started, or the change would cut
    /// its deep time).
    pub today_keeps_its_plan: bool,
    /// A date of this day whose Day Plan is already saved, so it keeps it.
    pub already_saved: Option<NaiveDate>,
}

/// The Schedule form, opened on the account as last synced.
pub struct ScheduleForm {
    opened: [Vec<WeekSlot>; 7],
    edit: [Vec<WeekSlot>; 7],
    workdays: Vec<u8>,
    starts: i64,
    ends: i64,
    time_zone: String,
}

impl ScheduleForm {
    pub fn open(backend: &impl PlanBackend) -> Self {
        let state = backend.state().unwrap_or_default();
        let now = backend.server_time();
        // The settings as requested (a looser change still waiting included): they shape the
        // days the Schedule will fill.
        let settings = state
            .pending_settings
            .as_ref()
            .filter(|p| p.effective_at > now)
            .map(|p| p.settings())
            .or_else(|| settings_at(&state, now));
        let (workdays, starts, ends) = match settings {
            Some(s) => (
                s.workdays,
                minute_of(&s.workday_start).unwrap_or(DEFAULT_WORKDAY.0 as i64 * 60),
                minute_of(&s.shutdown_time).unwrap_or(DEFAULT_WORKDAY.1 as i64 * 60),
            ),
            None => (
                vec![1, 2, 3, 4, 5],
                DEFAULT_WORKDAY.0 as i64 * 60,
                DEFAULT_WORKDAY.1 as i64 * 60,
            ),
        };
        let opened: [Vec<WeekSlot>; 7] = std::array::from_fn(|i| {
            covering(&state, i as u8 + 1)
                .map(|s| {
                    let mut slots: Vec<WeekSlot> = s
                        .slots
                        .iter()
                        .filter_map(|x| {
                            Some(WeekSlot {
                                start_minute: minute_of(&x.starts)?,
                                end_minute: minute_of(&x.ends)?,
                                label: x.label.clone(),
                                deep: x.deep,
                            })
                        })
                        .collect();
                    slots.sort_by_key(|s| s.start_minute);
                    slots
                })
                .unwrap_or_default()
        });
        ScheduleForm {
            edit: opened.clone(),
            opened,
            workdays,
            starts,
            ends,
            time_zone: state.time_zone.clone(),
        }
    }

    /// Workday Start, the top of every day.
    pub fn starts(&self) -> String {
        hhmm(self.starts)
    }

    /// Shutdown Time, the bottom of every day.
    pub fn ends(&self) -> String {
        hhmm(self.ends)
    }

    pub fn start_minute(&self) -> i64 {
        self.starts
    }

    pub fn end_minute(&self) -> i64 {
        self.ends
    }

    pub fn is_rest_day(&self, day: u8) -> bool {
        !self.workdays.contains(&day)
    }

    /// The seven days, Monday first.
    pub fn week(&self) -> Vec<ScheduleDay> {
        (1..=7u8)
            .map(|day| {
                let i = usize::from(day - 1);
                ScheduleDay {
                    day,
                    name: NAMES[i],
                    rest_day: self.is_rest_day(day),
                    slots: self.edit[i].clone(),
                    deep_minutes: deep_minutes(&self.edit[i]),
                    changed: self.edit[i] != self.opened[i],
                }
            })
            .collect()
    }

    /// Planned Deep Minutes the week's Workdays get from the Schedule.
    pub fn deep_minutes_a_week(&self) -> i64 {
        self.workdays
            .iter()
            .filter_map(|d| self.edit.get(usize::from(*d).wrapping_sub(1)))
            .map(|s| deep_minutes(s))
            .sum()
    }

    fn slots_mut(&mut self, day: u8) -> Option<&mut Vec<WeekSlot>> {
        if self.is_rest_day(day) {
            return None;
        }
        self.edit.get_mut(usize::from(day).wrapping_sub(1))
    }

    /// Where a new Slot would go on `day`: an hour (shorter if the gap is) in its first free
    /// gap of at least a step. `None` on a Rest Day or when no gap is free.
    fn free_place(&self, day: u8) -> Option<(i64, i64)> {
        if self.is_rest_day(day) {
            return None;
        }
        let (lo, hi) = (self.starts, self.ends);
        let mut taken: Vec<(i64, i64)> = self
            .edit
            .get(usize::from(day).wrapping_sub(1))?
            .iter()
            .map(|s| (s.start_minute, s.end_minute))
            .collect();
        taken.sort();
        let mut at = lo;
        for (a, b) in taken.into_iter().chain([(hi, hi)]) {
            if a - at >= STEP_MINUTES {
                return Some((at, (at + 60).min(a)));
            }
            at = at.max(b);
        }
        None
    }

    /// Said when `day` is a Workday with no room left for another Slot.
    pub fn full_day_notice(&self, day: u8) -> Option<Notice> {
        let name = NAMES.get(usize::from(day).wrapping_sub(1))?;
        (!self.is_rest_day(day) && self.free_place(day).is_none()).then(|| {
            Notice::what_is_so(format!(
                "{name} is full: shorten or remove a Slot to make room."
            ))
        })
    }

    /// Add an hour-long Slot (shorter if the gap is) in the day's first free gap. `None` on
    /// a Rest Day, or when the day is full (never a Slot on top of another; see
    /// [`ScheduleForm::full_day_notice`]). Returns its index.
    pub fn add_slot(&mut self, day: u8) -> Option<usize> {
        let (start_minute, end_minute) = self.free_place(day)?;
        let slots = self.slots_mut(day)?;
        slots.push(WeekSlot {
            start_minute,
            end_minute,
            label: String::new(),
            deep: false,
        });
        Some(slots.len() - 1)
    }

    /// Move a Slot by `minutes`, keeping it inside the Workday.
    pub fn move_slot(&mut self, day: u8, i: usize, minutes: i64) {
        let (lo, hi) = (self.starts, self.ends);
        if let Some(s) = self.slots_mut(day).and_then(|s| s.get_mut(i)) {
            let length = s.minutes();
            let start = (s.start_minute + minutes).min(hi - length).max(lo);
            s.start_minute = start;
            s.end_minute = start + length;
        }
    }

    /// Move a Slot's end by `minutes`, keeping at least one step and inside the Workday.
    pub fn resize_slot(&mut self, day: u8, i: usize, minutes: i64) {
        let hi = self.ends;
        if let Some(s) = self.slots_mut(day).and_then(|s| s.get_mut(i)) {
            s.end_minute = (s.end_minute + minutes)
                .min(hi)
                .max(s.start_minute + STEP_MINUTES);
        }
    }

    pub fn set_label(&mut self, day: u8, i: usize, label: &str) {
        if let Some(s) = self.slots_mut(day).and_then(|s| s.get_mut(i)) {
            s.label = label.to_string();
        }
    }

    pub fn set_deep(&mut self, day: u8, i: usize, deep: bool) {
        if let Some(s) = self.slots_mut(day).and_then(|s| s.get_mut(i)) {
            s.deep = deep;
        }
    }

    pub fn remove(&mut self, day: u8, i: usize) {
        if let Some(slots) = self.slots_mut(day) {
            if i < slots.len() {
                slots.remove(i);
            }
        }
    }

    /// Give every other Workday the same Slots as `day`.
    pub fn copy_to_workdays(&mut self, day: u8) {
        if self.is_rest_day(day) {
            return;
        }
        let slots = self.edit[usize::from(day - 1)].clone();
        for d in self.workdays.clone() {
            if let Some(s) = self.slots_mut(d) {
                *s = slots.clone();
            }
        }
    }

    /// The Workdays edited since opening.
    fn changed_days(&self) -> Vec<u8> {
        (1..=7u8)
            .filter(|&d| !self.is_rest_day(d))
            .filter(|&d| self.edit[usize::from(d - 1)] != self.opened[usize::from(d - 1)])
            .collect()
    }

    pub fn is_changed(&self) -> bool {
        !self.changed_days().is_empty()
    }

    /// The commands that save the week as edited at `now`, in order.
    ///
    /// Each changed day gets a Schedule of its own (id from [`SCHEDULE_IDS`]), after leaving
    /// any Schedule it shared with other days. One exception keeps the ratchet honest: when
    /// today's weekday changed and shares a Schedule, that Schedule keeps today with its new
    /// Slots (so the rules compare today's old plan with the new one, not with nothing) and
    /// its other days move to their own Schedules.
    pub fn commands(&self, state: &State, now: DateTime<Utc>) -> Vec<Command> {
        let changed = self.changed_days();
        let tz: Tz = self.time_zone.parse().unwrap_or(Tz::UTC);
        let today = now
            .with_timezone(&tz)
            .date_naive()
            .weekday()
            .number_from_monday() as u8;
        let mut commands = vec![];
        // (day, its own Schedule) still to put, after every shared one has let go of it.
        let mut puts: Vec<(u8, Command)> = vec![];
        let own = |d: u8| SCHEDULE_IDS[usize::from(d - 1)];
        for s in state
            .schedules
            .iter()
            .filter(|s| !SCHEDULE_IDS.contains(&s.id.as_str()))
            .filter(|s| s.days.iter().any(|d| changed.contains(d)))
        {
            if changed.contains(&today) && s.days.contains(&today) {
                commands.push(self.put(&s.id, today));
                for &d in s.days.iter().filter(|&&d| d != today) {
                    let put = if changed.contains(&d) {
                        self.put(own(d), d)
                    } else {
                        // Unchanged: as it was, on its own.
                        Command::PutSchedule {
                            schedule_id: own(d).to_string(),
                            time_zone: s.time_zone.clone(),
                            days: vec![d],
                            starts: s.starts.clone(),
                            ends: s.ends.clone(),
                            slots: s.slots.clone(),
                        }
                    };
                    puts.push((d, put));
                }
            } else {
                commands.push(Command::PutSchedule {
                    schedule_id: s.id.clone(),
                    time_zone: s.time_zone.clone(),
                    days: s
                        .days
                        .iter()
                        .copied()
                        .filter(|d| !changed.contains(d))
                        .collect(),
                    starts: s.starts.clone(),
                    ends: s.ends.clone(),
                    slots: s.slots.clone(),
                });
            }
        }
        for &day in &changed {
            let kept = commands
                .iter()
                .any(|c| matches!(c, Command::PutSchedule { days, .. } if days == &vec![day]));
            if !kept && !puts.iter().any(|(d, _)| *d == day) {
                puts.push((day, self.put(own(day), day)));
            }
        }
        puts.sort_by_key(|(d, _)| *d);
        commands.extend(puts.into_iter().map(|(_, put)| put));
        commands
    }

    /// `day`'s Schedule as edited, under `id`.
    fn put(&self, id: &str, day: u8) -> Command {
        Command::PutSchedule {
            schedule_id: id.to_string(),
            time_zone: self.time_zone.clone(),
            days: vec![day],
            starts: self.starts(),
            ends: self.ends(),
            slots: self.slots_of(day),
        }
    }

    /// `day`'s Slots as edited, by start.
    fn slots_of(&self, day: u8) -> Vec<ScheduleSlot> {
        let mut slots = self.edit[usize::from(day - 1)].clone();
        slots.sort_by_key(|s| s.start_minute);
        slots
            .iter()
            .map(|s| ScheduleSlot {
                starts: s.starts(),
                ends: s.ends(),
                label: s.label.clone(),
                deep: s.deep,
            })
            .collect()
    }

    /// The state after saving, decided locally by the rules engine; or the first refusal's
    /// code.
    fn simulate(&self, state: &State, now: DateTime<Utc>) -> Result<State, String> {
        let mut next = state.clone();
        for command in self.commands(state, now) {
            let decision = decide(&next, &command, now);
            match decision.outcome {
                Outcome::Accepted => next = decision.state,
                Outcome::Rejected { reason } => return Err(reason.code().to_string()),
            }
        }
        Ok(next)
    }

    /// Would the week as edited be accepted? `None` if so, else the calm notice why not.
    pub fn check(&self, backend: &impl PlanBackend) -> Option<Notice> {
        let state = backend.state().unwrap_or_default();
        self.simulate(&state, backend.server_time())
            .err()
            .map(|code| refusal(&code))
    }

    /// From when each changed day applies (the ratchet), Monday first.
    pub fn changes(&self, backend: &impl PlanBackend) -> Vec<ScheduleChange> {
        let state = backend.state().unwrap_or_default();
        let now = backend.server_time();
        let Ok(after) = self.simulate(&state, now) else {
            return vec![];
        };
        let tz: Tz = self.time_zone.parse().unwrap_or(Tz::UTC);
        let today = now.with_timezone(&tz).date_naive();
        let saved = |s: &State, date: NaiveDate| s.day_plans.iter().any(|p| p.date == date);
        let ended_today = local(tz, today, self.ends).is_some_and(|end| now >= end);
        self.changed_days()
            .into_iter()
            .filter_map(|day| {
                let mut change = ScheduleChange {
                    day,
                    from: today,
                    today_keeps_its_plan: false,
                    already_saved: None,
                };
                for k in 0..=28 {
                    let date = today + Duration::days(k);
                    if date.weekday().number_from_monday() as u8 != day || (k == 0 && ended_today) {
                        continue;
                    }
                    if saved(&after, date) {
                        if saved(&state, date) {
                            change.already_saved.get_or_insert(date);
                        } else {
                            change.today_keeps_its_plan = true;
                        }
                        continue;
                    }
                    change.from = date;
                    return Some(change);
                }
                None
            })
            .collect()
    }

    /// The changes in words: "Mondays change from Mon 12 Jan. Today keeps the plan it has."
    pub fn change_lines(&self, backend: &impl PlanBackend) -> Vec<String> {
        let tz: Tz = self.time_zone.parse().unwrap_or(Tz::UTC);
        let today = backend.server_time().with_timezone(&tz).date_naive();
        let on = |date: NaiveDate| {
            if date == today {
                "today".to_string()
            } else if date == today + Duration::days(1) {
                "tomorrow".to_string()
            } else {
                date.format("%a %-d %b").to_string()
            }
        };
        self.changes(backend)
            .into_iter()
            .map(|c| {
                let mut line = format!(
                    "{}s change from {}.",
                    NAMES[usize::from(c.day - 1)],
                    on(c.from)
                );
                if c.today_keeps_its_plan {
                    line.push_str(" Today keeps the plan it has.");
                } else if let Some(date) = c.already_saved {
                    let whose = match on(date).as_str() {
                        "today" => "Today's Day Plan".to_string(),
                        "tomorrow" => "Tomorrow's Day Plan".to_string(),
                        day => format!("The Day Plan of {day}"),
                    };
                    line.push_str(&format!(" {whose} is already saved."));
                }
                line
            })
            .collect()
    }

    /// Save the week. Refused weeks are never sent. Returns what to tell the user.
    pub fn save(&mut self, backend: &impl PlanBackend) -> Notice {
        if !self.is_changed() {
            return Notice::what_is_so("Nothing to save.");
        }
        if let Some(notice) = self.check(backend) {
            return notice;
        }
        let state = backend.state().unwrap_or_default();
        // A day can't move to its own Schedule until the shared one has let go of it (the
        // rules refuse overlapping Schedules), so a failure partway could leave a Workday with
        // none: the week is then put back as it was.
        let mut applied = vec![];
        for command in self.commands(&state, backend.server_time()) {
            let (failed, refused) = match backend.send(&command) {
                Ok(None) => {
                    applied.push(command);
                    continue;
                }
                Ok(Some(code)) => (refusal(&code), true),
                Err(_) => (
                    Notice::what_is_so("The Schedule wasn't saved: the backend can't be reached."),
                    false,
                ),
            };
            let restored = put_back(&state, &applied, backend);
            // Refused: the week as it is. Unreachable: the edits wait for another try, unless
            // the week couldn't be put back; then the form shows what the backend has.
            if refused || !restored {
                *self = ScheduleForm::open(backend);
            }
            return failed;
        }
        *self = ScheduleForm::open(backend);
        Notice::recorded("Schedule saved.")
    }
}

/// Undo the `applied` part of a save: Schedules it made let go of their days, then the ones it
/// changed are put back as they were in `before`. False if the backend didn't take it all.
fn put_back(before: &State, applied: &[Command], backend: &impl PlanBackend) -> bool {
    let mut touched: Vec<&str> = vec![];
    for command in applied {
        if let Command::PutSchedule { schedule_id, .. } = command {
            if !touched.contains(&schedule_id.as_str()) {
                touched.push(schedule_id);
            }
        }
    }
    let original = |id: &str| before.schedules.iter().find(|s| s.id == id);
    // Made by the save: emptied first, so the originals have their days free again.
    let emptied = touched
        .iter()
        .filter(|id| original(id).is_none())
        .filter_map(|id| {
            applied.iter().rev().find_map(|c| match c {
                Command::PutSchedule {
                    schedule_id,
                    time_zone,
                    starts,
                    ends,
                    ..
                } if schedule_id == id => Some(Command::PutSchedule {
                    schedule_id: schedule_id.clone(),
                    time_zone: time_zone.clone(),
                    days: vec![],
                    starts: starts.clone(),
                    ends: ends.clone(),
                    slots: vec![],
                }),
                _ => None,
            })
        });
    let restored = touched
        .iter()
        .filter_map(|id| original(id))
        .map(|s| Command::PutSchedule {
            schedule_id: s.id.clone(),
            time_zone: s.time_zone.clone(),
            days: s.days.clone(),
            starts: s.starts.clone(),
            ends: s.ends.clone(),
            slots: s.slots.clone(),
        });
    let undo: Vec<Command> = emptied.chain(restored).collect();
    undo.iter()
        .all(|command| matches!(backend.send(command), Ok(None)))
}

/// The Schedule covering `day`, if any.
fn covering(state: &State, day: u8) -> Option<&Schedule> {
    state.schedules.iter().find(|s| s.days.contains(&day))
}

fn deep_minutes(slots: &[WeekSlot]) -> i64 {
    slots.iter().filter(|s| s.deep).map(WeekSlot::minutes).sum()
}

fn minute_of(hhmm: &str) -> Option<i64> {
    let t = NaiveTime::parse_from_str(hhmm, "%H:%M").ok()?;
    use chrono::Timelike;
    Some(i64::from(t.hour() * 60 + t.minute()))
}

fn hhmm(minute: i64) -> String {
    format!("{:02}:{:02}", minute / 60, minute % 60)
}

fn local(tz: Tz, date: NaiveDate, minute: i64) -> Option<DateTime<Utc>> {
    let time = NaiveTime::from_hms_opt((minute / 60) as u32, (minute % 60) as u32, 0)?;
    tz.from_local_datetime(&date.and_time(time))
        .earliest()
        .map(|t| t.with_timezone(&Utc))
}

fn refusal(code: &str) -> Notice {
    Notice::refused(code, &cloister_core::Details::default())
}
