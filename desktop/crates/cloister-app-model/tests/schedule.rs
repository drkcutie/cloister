//! The Schedule form through its public interface: the repeating week, saved through
//! `PutSchedule`, with the ratchet (a change that would cut today's deep time, or touch a day
//! already running, waits for that weekday's next turn). Against an in-memory backend that
//! decides with the rules engine (the backend's Postgres rules agree with it on every shared
//! fixture).

use std::cell::RefCell;

use chrono::{DateTime, NaiveDate, Utc};
use cloister_app_model::{
    NoticeKind, PlanBackend, RitualFlow, RitualStep, ScheduleForm, Zone, SCHEDULE_IDS,
};
use cloister_core::{decide, Command, Outcome, ScheduleSlot, State};

struct Backend {
    state: RefCell<State>,
    now: RefCell<DateTime<Utc>>,
    sent: RefCell<Vec<Command>>,
    /// Sends (counted from 0) that can't reach the backend, and apply nothing.
    drops: RefCell<Vec<usize>>,
}

impl Backend {
    /// Weekdays 09:00 to 17:00 UTC, set on Thu 1 Jan.
    fn at(now: &str) -> Self {
        let backend = Backend {
            state: RefCell::default(),
            now: RefCell::new("2026-01-01T12:00:00Z".parse().unwrap()),
            sent: RefCell::default(),
            drops: RefCell::default(),
        };
        backend.run(Command::ChangeSettings {
            workdays: vec![1, 2, 3, 4, 5],
            workday_start: "09:00".into(),
            shutdown_time: "17:00".into(),
            time_zone: None,
        });
        backend.advance_to(now);
        backend
    }

    /// Plus a Schedule made elsewhere: every weekday, a deep morning 09:00 to 12:00.
    fn with_weekday_schedule(self) -> Self {
        let now = self.server_time();
        self.advance_to("2026-01-01T12:00:00Z");
        self.run(Command::PutSchedule {
            schedule_id: "weekdays".into(),
            time_zone: "UTC".into(),
            days: vec![1, 2, 3, 4, 5],
            starts: "09:00".into(),
            ends: "17:00".into(),
            slots: vec![ScheduleSlot {
                starts: "09:00".into(),
                ends: "12:00".into(),
                label: "Deep work".into(),
                deep: true,
            }],
        });
        *self.now.borrow_mut() = now;
        self
    }

    fn run(&self, command: Command) {
        assert_eq!(self.send(&command).unwrap(), None);
        self.sent.borrow_mut().clear();
    }

    fn advance_to(&self, now: &str) {
        *self.now.borrow_mut() = now.parse().unwrap();
    }

    fn deep_minutes_on(&self, date: &str) -> i64 {
        cloister_core::day_plan(&self.state.borrow(), date.parse().unwrap())
            .map_or(0, |p| p.planned_deep_minutes)
    }
}

impl PlanBackend for Backend {
    fn state(&self) -> Result<State, String> {
        Ok(self.state.borrow().clone())
    }

    fn server_time(&self) -> DateTime<Utc> {
        *self.now.borrow()
    }

    fn send(&self, command: &Command) -> Result<Option<String>, String> {
        let n = self.sent.borrow().len();
        self.sent.borrow_mut().push(command.clone());
        if self.drops.borrow().contains(&n) {
            return Err("unreachable".into());
        }
        let decision = decide(&self.state.borrow(), command, self.server_time());
        *self.state.borrow_mut() = decision.state;
        Ok(match decision.outcome {
            Outcome::Accepted => None,
            Outcome::Rejected { reason } => Some(reason.code().to_string()),
        })
    }
}

fn date(s: &str) -> NaiveDate {
    s.parse().unwrap()
}

#[test]
fn the_week_opens_on_the_settings_with_rest_days_that_take_no_slots() {
    let backend = Backend::at("2026-01-05T08:00:00Z");
    let mut form = ScheduleForm::open(&backend);
    assert_eq!(form.starts(), "09:00");
    assert_eq!(form.ends(), "17:00");
    let week = form.week();
    assert_eq!(week.len(), 7);
    assert_eq!(week[0].name, "Monday");
    assert!(week[..5].iter().all(|d| !d.rest_day && d.slots.is_empty()));
    assert!(week[5].rest_day && week[6].rest_day);
    assert_eq!(form.add_slot(6), None, "a Rest Day has no Slots");
    assert!(!form.is_changed());
    assert_eq!(form.deep_minutes_a_week(), 0);
}

#[test]
fn a_slot_is_added_in_the_first_free_hour_and_edited_in_quarter_hours_inside_the_workday() {
    let backend = Backend::at("2026-01-05T08:00:00Z");
    let mut form = ScheduleForm::open(&backend);
    let a = form.add_slot(2).unwrap();
    let b = form.add_slot(2).unwrap();
    let slots = &form.week()[1].slots;
    assert_eq!(
        (slots[a].starts(), slots[a].ends()),
        ("09:00".into(), "10:00".into())
    );
    assert_eq!(
        (slots[b].starts(), slots[b].ends()),
        ("10:00".into(), "11:00".into())
    );

    form.move_slot(2, b, -24 * 60);
    assert_eq!(form.week()[1].slots[b].starts(), "09:00");
    form.move_slot(2, b, 24 * 60);
    assert_eq!(form.week()[1].slots[b].ends(), "17:00");
    form.resize_slot(2, b, -24 * 60);
    assert_eq!(form.week()[1].slots[b].starts(), "16:00");
    assert_eq!(form.week()[1].slots[b].ends(), "16:15");
    form.set_deep(2, b, true);
    assert_eq!(form.week()[1].deep_minutes, 15);
    form.remove(2, a);
    assert_eq!(form.week()[1].slots.len(), 1);
    assert!(form.is_changed());
}

#[test]
fn saving_puts_each_changed_workday_and_the_next_rituals_draft_follows_it() {
    // Monday at Shutdown Time: the ritual is due, and Tuesday has no Schedule yet.
    let backend = Backend::at("2026-01-05T17:00:00Z");
    let mut form = ScheduleForm::open(&backend);
    let i = form.add_slot(1).unwrap();
    form.set_label(1, i, "Write the chapter");
    form.set_deep(1, i, true);
    form.resize_slot(1, i, 60);
    form.copy_to_workdays(1);
    assert_eq!(form.week()[3].slots[0].label, "Write the chapter");
    assert_eq!(form.deep_minutes_a_week(), 5 * 120);
    assert_eq!(form.check(&backend), None);

    let saved = form.save(&backend);
    assert_eq!(saved.kind, NoticeKind::Recorded);
    assert_eq!(saved.text, "Schedule saved.");
    let sent = backend.sent.borrow().clone();
    assert_eq!(sent.len(), 5);
    assert!(sent
        .iter()
        .all(|c| matches!(c, Command::PutSchedule { days, .. } if days.len() == 1)));
    let state = backend.state().unwrap();
    assert_eq!(state.schedules.len(), 5);
    assert!(state
        .schedules
        .iter()
        .all(|s| SCHEDULE_IDS.contains(&s.id.as_str())));

    // The Shutdown Ritual's draft of Tuesday is filled from it.
    let mut flow = RitualFlow::open(&backend, Zone::Utc);
    flow.capture(&backend, "Reply to Sam");
    flow.next(&backend).unwrap();
    flow.next(&backend).unwrap();
    assert_eq!(flow.step(), RitualStep::Draft);
    let draft = flow.draft(&backend).expect("Tuesday has a Schedule now");
    assert_eq!(draft.date, date("2026-01-06"));
    assert_eq!(draft.slots[0].label, "Write the chapter");
    assert_eq!(draft.planned_deep_minutes, 120);

    // Reopened, the form shows what was saved and nothing is changed.
    let form = ScheduleForm::open(&backend);
    assert!(!form.is_changed());
    assert_eq!(form.week()[4].slots[0].ends(), "11:00");
}

#[test]
fn a_schedule_made_elsewhere_is_read_by_day_and_only_the_changed_day_moves_out_of_it() {
    let backend = Backend::at("2026-01-05T17:00:00Z").with_weekday_schedule();
    let mut form = ScheduleForm::open(&backend);
    assert!(form.week()[..5]
        .iter()
        .all(|d| d.slots.len() == 1 && d.deep_minutes == 180));
    form.resize_slot(3, 0, 60);
    form.save(&backend);

    let state = backend.state().unwrap();
    let weekdays = state.schedules.iter().find(|s| s.id == "weekdays").unwrap();
    assert_eq!(weekdays.days, vec![1, 2, 4, 5]);
    assert_eq!(backend.deep_minutes_on("2026-01-07"), 240);
    assert_eq!(backend.deep_minutes_on("2026-01-08"), 180);
}

#[test]
fn more_deep_time_applies_from_today_before_the_day_starts() {
    let backend = Backend::at("2026-01-05T07:00:00Z").with_weekday_schedule();
    let mut form = ScheduleForm::open(&backend);
    form.resize_slot(1, 0, 60);
    let changes = form.changes(&backend);
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].day, 1);
    assert_eq!(changes[0].from, date("2026-01-05"));
    assert!(!changes[0].today_keeps_its_plan);
    assert_eq!(
        form.change_lines(&backend),
        vec!["Mondays change from today."]
    );
    form.save(&backend);
    assert!(backend.state().unwrap().day_plans.is_empty());
    assert_eq!(backend.deep_minutes_on("2026-01-05"), 240);
    // The shared Schedule kept today; its other days moved to their own, unchanged.
    let state = backend.state().unwrap();
    let weekdays = state.schedules.iter().find(|s| s.id == "weekdays").unwrap();
    assert_eq!(weekdays.days, vec![1]);
    assert_eq!(state.schedules.len(), 5);
    assert_eq!(backend.deep_minutes_on("2026-01-06"), 180);
    assert!(!ScheduleForm::open(&backend).is_changed());
}

#[test]
fn less_deep_time_waits_and_today_keeps_its_plan() {
    let backend = Backend::at("2026-01-05T07:00:00Z").with_weekday_schedule();
    let mut form = ScheduleForm::open(&backend);
    form.resize_slot(1, 0, -120);
    let changes = form.changes(&backend);
    assert_eq!(changes[0].from, date("2026-01-12"));
    assert!(changes[0].today_keeps_its_plan);
    assert_eq!(
        form.change_lines(&backend),
        vec!["Mondays change from Mon 12 Jan. Today keeps the plan it has."]
    );
    assert_eq!(form.save(&backend).kind, NoticeKind::Recorded);
    // Today's deep time is kept as its Day Plan; next Monday has the new Schedule.
    assert_eq!(backend.deep_minutes_on("2026-01-05"), 180);
    assert_eq!(backend.deep_minutes_on("2026-01-12"), 60);
}

#[test]
fn a_day_already_running_keeps_its_plan_even_when_the_change_adds_deep_time() {
    let backend = Backend::at("2026-01-05T10:00:00Z").with_weekday_schedule();
    let mut form = ScheduleForm::open(&backend);
    form.resize_slot(1, 0, 60);
    assert_eq!(form.changes(&backend)[0].from, date("2026-01-12"));
    form.save(&backend);
    assert_eq!(backend.deep_minutes_on("2026-01-05"), 180);
    assert_eq!(backend.deep_minutes_on("2026-01-12"), 240);
}

#[test]
fn a_day_whose_day_plan_is_already_saved_changes_from_its_next_turn() {
    let backend = Backend::at("2026-01-05T17:00:00Z").with_weekday_schedule();
    let mut editor =
        cloister_app_model::DayPlanEditor::open(&backend, date("2026-01-06"), Zone::Utc);
    assert_eq!(editor.save(&backend).unwrap().kind, NoticeKind::Recorded);
    let mut form = ScheduleForm::open(&backend);
    form.resize_slot(2, 0, 60);
    form.resize_slot(3, 0, 60);
    assert_eq!(
        form.change_lines(&backend),
        vec![
            "Tuesdays change from Tue 13 Jan. Tomorrow's Day Plan is already saved.",
            "Wednesdays change from Wed 7 Jan.",
        ]
    );
}

#[test]
fn a_slot_without_a_label_is_refused_before_anything_is_sent() {
    let backend = Backend::at("2026-01-05T08:00:00Z");
    let mut form = ScheduleForm::open(&backend);
    form.add_slot(1).unwrap();
    let refused = form.check(&backend).expect("refused");
    assert_eq!(
        refused.text,
        "Every Slot needs a label and a time inside the Workday."
    );
    assert_eq!(form.save(&backend).text, refused.text);
    assert!(backend.sent.borrow().is_empty());
}

#[test]
fn nothing_changed_sends_nothing() {
    let backend = Backend::at("2026-01-05T08:00:00Z").with_weekday_schedule();
    let mut form = ScheduleForm::open(&backend);
    assert_eq!(form.save(&backend).text, "Nothing to save.");
    assert!(backend.sent.borrow().is_empty());
}

#[test]
fn a_full_day_takes_no_more_slots_and_says_so() {
    let backend = Backend::at("2026-01-05T08:00:00Z");
    let mut form = ScheduleForm::open(&backend);
    // 09:00 to 17:00 in hour-long Slots.
    for _ in 0..8 {
        form.add_slot(2).unwrap();
    }
    assert_eq!(form.week()[1].slots.last().unwrap().ends(), "17:00");
    assert_eq!(
        form.full_day_notice(2),
        Some(cloister_app_model::Notice::what_is_so(
            "Tuesday is full: shorten or remove a Slot to make room."
        ))
    );
    assert_eq!(form.add_slot(2), None, "no Slot on top of another");
    assert_eq!(form.week()[1].slots.len(), 8);
    assert_eq!(form.full_day_notice(3), None, "Wednesday has room");
    assert_eq!(
        form.full_day_notice(6),
        None,
        "a Rest Day isn't full, it has no Slots"
    );

    // Room made: the gap takes the Slot.
    form.resize_slot(2, 7, -45);
    assert_eq!(form.add_slot(2), Some(8));
    let added = &form.week()[1].slots[8];
    assert_eq!(
        (added.starts(), added.ends()),
        ("16:15".into(), "17:00".into())
    );
}

/// Which Schedule covers each weekday, by id.
fn covering(backend: &Backend) -> Vec<Option<String>> {
    let state = backend.state().unwrap();
    (1..=5u8)
        .map(|d| {
            state
                .schedules
                .iter()
                .find(|s| s.days.contains(&d))
                .map(|s| s.id.clone())
        })
        .collect()
}

#[test]
fn a_save_that_fails_partway_puts_the_week_back_and_keeps_the_edits() {
    let backend = Backend::at("2026-01-05T17:00:00Z").with_weekday_schedule();
    let mut form = ScheduleForm::open(&backend);
    form.resize_slot(3, 0, 60);
    // The shared Schedule lets go of Wednesday; Wednesday's own Schedule is lost on the way.
    backend.drops.borrow_mut().push(1);
    let notice = form.save(&backend);
    assert_eq!(notice.kind, NoticeKind::WhatIsSo);
    assert_eq!(
        covering(&backend),
        vec![Some("weekdays".to_string()); 5],
        "every Workday still has its Schedule"
    );
    assert_eq!(backend.deep_minutes_on("2026-01-07"), 180);
    // The edits wait for another try, and it saves.
    assert!(form.is_changed());
    backend.sent.borrow_mut().clear();
    backend.drops.borrow_mut().clear();
    assert_eq!(form.save(&backend).kind, NoticeKind::Recorded);
    assert_eq!(backend.deep_minutes_on("2026-01-07"), 240);
}

#[test]
fn a_save_that_fails_partway_and_cant_be_put_back_reopens_on_what_the_backend_has() {
    let backend = Backend::at("2026-01-05T17:00:00Z").with_weekday_schedule();
    let mut form = ScheduleForm::open(&backend);
    form.resize_slot(3, 0, 60);
    // The backend goes away after the first command.
    backend.drops.borrow_mut().extend(1..20);
    assert_eq!(form.save(&backend).kind, NoticeKind::WhatIsSo);
    assert_eq!(covering(&backend)[2], None, "Wednesday was let go of");
    // The form shows the week as it now is, so the next save starts from the truth.
    assert!(!form.is_changed());
    assert_eq!(form.week(), ScheduleForm::open(&backend).week());
}
