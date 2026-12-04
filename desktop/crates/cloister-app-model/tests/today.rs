//! Today as home: what the page shows at each time of day, against a fake enforcement service
//! and an account state decided by the rules engine, with a fixed clock (Monday 5 January 2026,
//! UTC; Workdays Monday to Friday, 09:00 to 17:00).

use std::cell::RefCell;
use std::io;

use chrono::{DateTime, Duration, NaiveDate, Utc};
use cloister_app_model::{
    AccountStatus, Enforcer, GraphPeriod, GraphSetting, Info, LooseEndsTile, NoticeKind,
    PlanBackend, RitualLink, Shade, SlotProgress, Today, TodayPage, UpNext, WarningKind, Zone,
};
use cloister_core::{decide, Block, Command, Enforcement, Outcome, ScheduleSlot, SlotInput, State};
use cloister_enforcer::ipc::{Request, Response};
use cloister_sync::CloisterView;

fn t(s: &str) -> DateTime<Utc> {
    s.parse().unwrap()
}

fn monday() -> NaiveDate {
    "2026-01-05".parse().unwrap()
}

/// The enforcement service, answering every status with what it was told.
struct Service {
    status: Option<Response>,
}

impl Enforcer for Service {
    fn send(&self, _: &Request) -> io::Result<Response> {
        self.status
            .clone()
            .ok_or_else(|| io::Error::other("not running"))
    }
}

/// The account (the backend), deciding with the rules engine, at a fixed server time.
struct Account {
    state: RefCell<State>,
    now: DateTime<Utc>,
}

impl PlanBackend for Account {
    fn state(&self) -> Result<State, String> {
        Ok(self.state.borrow().clone())
    }

    fn server_time(&self) -> DateTime<Utc> {
        self.now
    }

    fn send(&self, command: &Command) -> Result<Option<String>, String> {
        let decision = decide(&self.state.borrow(), command, self.now);
        *self.state.borrow_mut() = decision.state;
        Ok(match decision.outcome {
            Outcome::Accepted => None,
            Outcome::Rejected { reason } => Some(reason.code().to_string()),
        })
    }
}

/// A day at `now`: the account's state (settings from the Sunday before, plus `commands`
/// sent at their times) and the service's view of it.
struct Day {
    account: Account,
    blocks: Vec<Block>,
    service_running: bool,
    /// This Device's Daily Target, in hours.
    daily_target: u8,
}

impl Day {
    fn at(now: &str) -> Self {
        let mut state = State::default();
        let settings = Command::ChangeSettings {
            workdays: vec![1, 2, 3, 4, 5],
            workday_start: "09:00".into(),
            shutdown_time: "17:00".into(),
            time_zone: Some("UTC".into()),
        };
        state = accepted(&state, &settings, t("2026-01-01T12:00:00Z"));
        Day {
            account: Account {
                state: RefCell::new(state),
                now: t(now),
            },
            blocks: vec![],
            service_running: true,
            daily_target: 4,
        }
    }

    /// This Device aims for `hours` Deep Hours a day.
    fn aiming(mut self, hours: u8) -> Self {
        self.daily_target = hours;
        self
    }

    /// Send `command` to the account at `at`; it must be accepted.
    fn sent(self, at: &str, command: Command) -> Self {
        let next = accepted(&self.account.state.borrow(), &command, t(at));
        *self.account.state.borrow_mut() = next;
        self
    }

    fn plan(self, at: &str, date: &str, slots: &[(&str, &str, &str, bool)]) -> Self {
        let d: NaiveDate = date.parse().unwrap();
        let on = |hm: &str| t(&format!("{date}T{hm}:00Z"));
        self.sent(
            at,
            Command::WriteDayPlan {
                date: d,
                starts_at: on("09:00"),
                ends_at: on("17:00"),
                slots: slots
                    .iter()
                    .enumerate()
                    .map(|(i, (a, b, label, deep))| SlotInput {
                        id: format!("{date}-{i}"),
                        starts_at: on(a),
                        ends_at: on(b),
                        label: label.to_string(),
                        deep: *deep,
                    })
                    .collect(),
            },
        )
    }

    fn deep_block(mut self, id: &str, from: &str, to: &str, rated: bool) -> Self {
        self.blocks.push(Block {
            id: id.into(),
            starts_at: t(from),
            ends_at: t(to),
            blocklists: vec![],
            deep: true,
            intent: Some("Draft the methods section".into()),
            depth_rating: rated.then_some(4),
            extra_domains: vec![],
            extra_apps: vec![],
            quit_social: false,
        });
        self
    }

    fn without_service(mut self) -> Self {
        self.service_running = false;
        self
    }

    fn today(&self) -> Today<Service> {
        let state = self.account.state.borrow();
        let now = self.account.now;
        let status = self.service_running.then(|| Response::Status {
            server_time: now,
            blocks: self.blocks.clone(),
            enforcement: Enforcement::default(),
            blocklists: Default::default(),
            lockdown: cloister_core::lockdown(&state, now),
            next_workday_start: cloister_core::next_workday_start(&state, now),
            settings: state.settings.clone(),
            ritual_due_at: None,
            shutdown_delays_left: 1,
        });
        let mut today = Today::new(Service { status })
            .in_zone(Zone::Utc)
            .with_daily_target(self.daily_target);
        today.refresh(now);
        today
    }

    fn page_with(&self, account: AccountStatus) -> TodayPage {
        let state = self.account.state.borrow().clone();
        self.today().page(&state, self.account.now, &account)
    }

    fn page(&self) -> TodayPage {
        self.page_with(AccountStatus {
            online: Some(true),
            ..Default::default()
        })
    }
}

fn accepted(state: &State, command: &Command, at: DateTime<Utc>) -> State {
    let decision = decide(state, command, at);
    assert_eq!(decision.outcome, Outcome::Accepted, "{command:?}");
    decision.state
}

fn weekday_schedule() -> Command {
    Command::PutSchedule {
        schedule_id: "weekdays".into(),
        time_zone: "UTC".into(),
        days: vec![1, 2, 3, 4, 5],
        starts: "09:00".into(),
        ends: "17:00".into(),
        slots: vec![ScheduleSlot {
            starts: "09:00".into(),
            ends: "11:00".into(),
            label: "Deep work".into(),
            deep: true,
        }],
    }
}

#[test]
fn during_the_workday_today_shows_todays_plan_to_edit() {
    let day = Day::at("2026-01-05T10:00:00Z").plan(
        "2026-01-04T20:00:00Z",
        "2026-01-05",
        &[
            ("09:00", "10:30", "Draft the methods section", true),
            ("11:00", "12:00", "Email", false),
            ("14:00", "16:00", "Read the reviews", true),
        ],
    );
    let page = day.page();
    assert_eq!(page.title, "Monday 5 January");
    assert_eq!(page.plan.date, monday());
    assert_eq!(page.plan.heading, "Today's plan");
    assert!(page.plan.editable);
    assert_eq!(page.plan.empty, None);
    assert!(!page.plan_today());
    assert_eq!(
        (page.plan.starts.as_str(), page.plan.ends.as_str()),
        ("9:00 AM", "5:00 PM")
    );
    assert_eq!(page.plan.now_at, Some(1.0 / 8.0));

    let rows = &page.plan.slots;
    assert_eq!(rows.len(), 3);
    // As Up next writes a Slot's time: the shared AM or PM said once.
    assert_eq!(rows[0].time, "9:00 – 10:30 AM");
    assert_eq!(rows[1].time, "11:00 AM – 12:00 PM");
    assert_eq!(rows[2].time, "2:00 – 4:00 PM");
    assert_eq!(rows[0].label, "Draft the methods section");
    assert_eq!(rows[0].progress, SlotProgress::UnderWay);
    assert_eq!(rows[0].note.as_deref(), Some("Deep Session under way."));
    assert_eq!(rows[1].progress, SlotProgress::Ahead);
    assert_eq!(rows[1].note, None, "a plain Slot is only a label");
    assert_eq!(rows[2].span, (5.0 / 8.0, 7.0 / 8.0));
    assert!(page.ended.is_none());
    assert!(page.ritual.is_none());
}

#[test]
fn deep_slots_say_they_start_their_deep_session_on_their_own() {
    let day = Day::at("2026-01-05T08:30:00Z").plan(
        "2026-01-04T20:00:00Z",
        "2026-01-05",
        &[
            ("09:00", "11:00", "Deep work", true),
            ("11:00", "12:00", "Email", false),
        ],
    );
    // Before Workday Start: still today's plan, read-only until the workday begins.
    let page = day.page();
    assert_eq!(page.plan.heading, "Today's plan");
    let deep = &page.plan.slots[0];
    assert!(deep.deep);
    assert_eq!(deep.progress, SlotProgress::Ahead);
    assert_eq!(
        deep.note.as_deref(),
        Some("Starts its Deep Session at 9:00 AM on its own.")
    );

    let later = Day::at("2026-01-05T12:30:00Z").plan(
        "2026-01-04T20:00:00Z",
        "2026-01-05",
        &[("09:00", "11:00", "Deep work", true)],
    );
    let done = &later.page().plan.slots[0];
    assert_eq!(done.progress, SlotProgress::Done);
    assert_eq!(done.note.as_deref(), Some("Done."));
}

#[test]
fn a_schedule_draft_is_todays_plan_and_with_neither_today_says_plan_today() {
    let scheduled =
        Day::at("2026-01-05T10:00:00Z").sent("2026-01-02T12:00:00Z", weekday_schedule());
    let page = scheduled.page();
    assert_eq!(page.plan.slots.len(), 1);
    assert_eq!(page.plan.slots[0].label, "Deep work");
    assert!(!page.plan_today());

    let empty = Day::at("2026-01-05T10:00:00Z").page();
    assert!(empty.plan.editable);
    assert!(empty.plan.slots.is_empty());
    assert_eq!(
        empty_words(&empty),
        Some((
            "What matters today?",
            "Plan a deep Slot, and Biscuit will keep you company."
        ))
    );
    assert!(empty.plan_today());
}

#[test]
fn after_shutdown_time_today_shows_tomorrows_plan_read_only_and_the_ritual() {
    let day = Day::at("2026-01-05T17:30:00Z")
        .plan(
            "2026-01-04T20:00:00Z",
            "2026-01-05",
            &[("09:00", "11:00", "Deep work", true)],
        )
        .plan(
            "2026-01-05T12:00:00Z",
            "2026-01-06",
            &[
                ("09:00", "12:00", "Write the results", true),
                ("12:00", "17:00", "Meetings and email", false),
            ],
        );
    let page = day.page();
    assert_eq!(page.plan.date, "2026-01-06".parse::<NaiveDate>().unwrap());
    assert_eq!(page.plan.heading, "Tomorrow's plan");
    assert!(!page.plan.editable);
    assert!(!page.plan_today());
    assert_eq!(page.plan.slots[0].label, "Write the results");
    assert_eq!(page.plan.now_at, None);

    // With tomorrow not yet written, the empty plan asks about tomorrow.
    let unwritten = Day::at("2026-01-05T17:30:00Z").page();
    assert_eq!(unwritten.plan.heading, "Tomorrow's plan");
    assert_eq!(
        empty_words(&unwritten).map(|(question, _)| question),
        Some("What matters tomorrow?")
    );
    assert_eq!(
        page.ended.as_ref().unwrap().headline,
        "The workday has ended."
    );
    assert_eq!(page.shutdown, None);
    assert_eq!(page.ritual, Some(RitualLink::Due));
    assert_eq!(RitualLink::Due.text(), "Begin the Shutdown Ritual");

    // Once the ritual is complete, Today says so instead.
    let done = day
        .sent(
            "2026-01-05T17:10:00Z",
            Command::CaptureLooseEnd {
                loose_end_id: "le-1".into(),
                text: "Reply to Ana".into(),
            },
        )
        .sent(
            "2026-01-05T17:20:00Z",
            Command::CompleteRitual {
                typed: cloister_core::SHUTDOWN_COMPLETE.into(),
                weekly_target: None,
            },
        );
    assert_eq!(done.page().ritual, Some(RitualLink::Completed));
    assert_eq!(RitualLink::Completed.text(), "Shutdown complete.");
}

#[test]
fn friday_evening_shows_mondays_plan_or_says_it_isnt_written_yet() {
    let friday = Day::at("2026-01-09T18:00:00Z");
    let page = friday.page();
    assert_eq!(page.plan.date, "2026-01-12".parse::<NaiveDate>().unwrap());
    assert_eq!(page.plan.heading, "Monday's plan");
    assert!(!page.plan.editable);
    assert_eq!(
        empty_words(&page),
        Some((
            "What matters on Monday?",
            "Nothing is planned for Mon 12 Jan yet. It's written in the Shutdown Ritual."
        ))
    );

    // A Rest Day: the next Workday's plan.
    let saturday = Day::at("2026-01-10T12:00:00Z").page();
    assert_eq!(saturday.plan.heading, "Monday's plan");
    assert!(saturday.ended.as_ref().unwrap().rest_day);
}

#[test]
fn time_until_shutdown_time_counts_down_and_follows_a_shutdown_delay() {
    // Under the day line's end: "Shutdown Time ⓘ 17:00 · in 2h 15m".
    let day = Day::at("2026-01-05T14:45:00Z");
    let shutdown = day.page().shutdown.expect("before Shutdown Time");
    assert_eq!(shutdown.term, "Shutdown Time");
    assert_eq!(shutdown.at, "5:00 PM");
    assert_eq!(shutdown.left, "in 2h 15m");
    assert_eq!(shutdown.note, None);
    assert_eq!(
        shutdown.info.map(Info::text),
        Some(
            "When the workday ends. Work tools are blocked until tomorrow's Workday Start, \
             after the Shutdown Ritual."
        )
    );

    // After a Shutdown Delay it's the Ritual that counts down, and says why.
    let delayed =
        Day::at("2026-01-05T16:50:00Z").sent("2026-01-05T16:45:00Z", Command::UseShutdownDelay {});
    let shutdown = delayed.page().shutdown.expect("before the delayed Ritual");
    assert_eq!(shutdown.term, "Shutdown Ritual");
    assert_eq!(shutdown.at, "5:30 PM");
    assert_eq!(shutdown.left, "in 40m");
    assert_eq!(shutdown.note, Some("after today's Shutdown Delay"));
}

#[test]
fn the_deep_hours_tile_shows_today_only_against_todays_planned_deep_minutes() {
    let day = Day::at("2026-01-06T10:30:00Z")
        .plan(
            "2026-01-04T20:00:00Z",
            "2026-01-05",
            &[("09:00", "12:00", "Deep work", true)],
        )
        .plan(
            "2026-01-05T20:00:00Z",
            "2026-01-06",
            &[
                ("09:00", "11:00", "Deep work", true),
                ("13:00", "14:00", "Read", true),
            ],
        );
    let tile = day.page().deep_hours;
    assert_eq!(tile.title, "Deep Hours today");
    // Tuesday's 1.5 so far, not the week's 4.5: the week's total lives in the graph tile.
    assert_eq!(tile.figure, "1.5");
    assert_eq!(tile.against, "of 3 planned");
    assert_eq!(
        tile.info.text(),
        "Time spent in Deep Sessions. Every one counts, however deep it felt. \
         Your weekly target is set in the Weekly Review."
    );

    let none = Day::at("2026-01-05T10:00:00Z").page().deep_hours;
    assert_eq!(none.figure, "0");
    assert_eq!(none.against, "none planned");
}

#[test]
fn the_streak_is_shown_small_and_only_once_there_is_one() {
    let day = Day::at("2026-01-05T10:00:00Z");
    let with = |streak| {
        day.page_with(AccountStatus {
            online: Some(true),
            streak,
            ..Default::default()
        })
        .graph
        .streak
        .map(|s| format!("{} {}", s.figure, s.label))
    };
    assert_eq!(with(Some(4)).as_deref(), Some("4 day Streak"));
    assert_eq!(with(Some(0)), None);
    assert_eq!(with(None), None);
}

#[test]
fn warnings_appear_only_when_something_is_wrong() {
    let calm = Day::at("2026-01-05T10:00:00Z").deep_block(
        "rated",
        "2026-01-05T09:00:00Z",
        "2026-01-05T09:45:00Z",
        true,
    );
    assert!(calm.page().warnings.is_empty());

    let owed = Day::at("2026-01-05T10:00:00Z").deep_block(
        "unrated",
        "2026-01-05T09:00:00Z",
        "2026-01-05T09:45:00Z",
        false,
    );
    let warnings = owed.page().warnings;
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].kind, WarningKind::DepthRatingOwed);
    assert_eq!(
        warnings[0].text,
        "A Depth Rating is owed for “Draft the methods section”, 9:00 AM – 9:45 AM."
    );

    let offline = Day::at("2026-01-05T10:00:00Z").page_with(AccountStatus {
        online: Some(false),
        ..Default::default()
    });
    assert_eq!(
        offline.warnings.iter().map(|w| w.kind).collect::<Vec<_>>(),
        [WarningKind::DeviceOffline]
    );

    let stopped = Day::at("2026-01-05T10:00:00Z").without_service().page();
    assert_eq!(
        stopped.warnings.iter().map(|w| w.kind).collect::<Vec<_>>(),
        [WarningKind::ServiceNotRunning]
    );
    assert_eq!(
        stopped.warnings[0].text,
        "The enforcement service isn't running on this Device. Blocks start once it is."
    );

    // Not signed in: nothing to be offline from.
    let signed_out = Day::at("2026-01-05T10:00:00Z").page_with(AccountStatus::default());
    assert!(signed_out.warnings.is_empty());
}

#[test]
fn editing_todays_plan_on_today_follows_the_day_plan_rules() {
    let day = Day::at("2026-01-05T10:00:00Z").plan(
        "2026-01-04T20:00:00Z",
        "2026-01-05",
        &[
            ("09:00", "11:00", "Deep work", true),
            ("14:00", "15:00", "Read", true),
        ],
    );
    let page = day.page();
    let mut editor = page
        .editor(&day.account, Zone::Utc)
        .expect("today is editable");
    assert_eq!(editor.date(), monday());

    // The started deep Slot can't change.
    assert!(editor.is_locked(0, day.account.now));
    assert!(!editor.is_locked(1, day.account.now));

    // Planned Deep Minutes only go up: shrinking is refused, moving is fine.
    editor.resize_slot(1, -30);
    assert_eq!(
        editor.check(&day.account).map(|n| n.text).as_deref(),
        Some("This Slot can be moved, not removed.")
    );
    editor.resize_slot(1, 30);
    editor.move_slot(1, 60);
    assert_eq!(editor.check(&day.account), None);
    // Adding a deep Slot raises them.
    let i = editor.add_slot();
    editor.set_label(i, "Outline the talk");
    editor.set_deep(i, true);
    assert_eq!(
        editor.save(&day.account).map(|n| n.kind),
        Some(cloister_app_model::NoticeKind::Recorded)
    );
    assert_eq!(day.page().plan.slots.len(), 3);
    assert_eq!(
        day.account.state().unwrap().day_plans[0].planned_deep_minutes,
        180 + 60
    );

    // Tomorrow, after Shutdown Time, is read-only.
    let evening = Day::at("2026-01-05T17:30:00Z");
    assert!(evening.page().editor(&evening.account, Zone::Utc).is_none());
}

#[test]
fn deep_hours_today_count_from_the_start_of_the_local_day() {
    let day = Day::at("2026-01-06T10:00:00Z")
        .deep_block("late", "2026-01-05T23:00:00Z", "2026-01-05T23:30:00Z", true)
        .deep_block(
            "early",
            "2026-01-06T06:00:00Z",
            "2026-01-06T06:30:00Z",
            true,
        );
    assert_eq!(day.page().deep_hours.figure, "0.5");
    let view = day.today().view(day.account.now);
    assert_eq!(view.deep_hours_this_week, Duration::minutes(60));
}

// Biscuit's tile (#62, doc 59 R7, doc 56's states): a body double with one line in their voice.

use cloister_app_model::{BiscuitClick, BiscuitClicks, BiscuitMood, BiscuitVoice, CatArt};

#[test]
fn on_a_quiet_workday_biscuit_is_idle_and_ready_when_you_are() {
    let biscuit = Day::at("2026-01-05T10:00:00Z").page().biscuit;
    assert_eq!(biscuit.name, "Biscuit");
    assert_eq!(biscuit.mood, BiscuitMood::Idle);
    assert_eq!(biscuit.art, CatArt::Idle);
    assert_eq!(biscuit.line, "Ready when you are.");
}

#[test]
fn biscuit_names_the_next_deep_slot_without_a_countdown() {
    let day = Day::at("2026-01-05T10:00:00Z").plan(
        "2026-01-04T20:00:00Z",
        "2026-01-05",
        &[
            ("09:00", "10:30", "Email", false),
            ("11:42", "13:00", "Methods section", true),
        ],
    );
    let biscuit = day.page().biscuit;
    assert_eq!(biscuit.mood, BiscuitMood::Idle);
    assert_eq!(biscuit.line, "Methods section is next.");
}

#[test]
fn biscuit_perks_up_while_begin_is_hovered_and_settles_after() {
    let idle = Day::at("2026-01-05T10:00:00Z")
        .plan(
            "2026-01-04T20:00:00Z",
            "2026-01-05",
            &[("11:42", "13:00", "Methods section", true)],
        )
        .page()
        .biscuit;
    let perked = idle.begin_hovered(true);
    assert_eq!(perked.mood, BiscuitMood::Perk);
    assert_eq!(perked.line, "Ready when you are.");
    assert_eq!(idle.begin_hovered(false), idle);
}

/// The account with your Dachshund as the backend last said: `pose` is `Away` when your
/// latest Receipt is Fell Off.
fn with_dog(name: Option<&str>, pose: cloister_sync::Pose) -> AccountStatus {
    AccountStatus {
        online: Some(true),
        streak: None,
        cat: cloister_sync::Cat {
            name: name.map(str::to_string),
            pose,
        },
        ..Default::default()
    }
}

#[test]
fn biscuit_goes_by_the_name_you_gave_them() {
    let page = Day::at("2026-01-05T10:00:00Z")
        .page_with(with_dog(Some("Pretzel"), cloister_sync::Pose::Idle));
    assert_eq!(page.biscuit.name, "Pretzel");
    assert_eq!(
        empty_words(&page).map(|(_, line)| line),
        Some("Plan a deep Slot, and Pretzel will keep you company.")
    );
}

#[test]
fn after_a_fell_off_day_biscuit_misses_you_until_the_next_begin() {
    let missed = Day::at("2026-01-05T10:00:00Z")
        .page_with(with_dog(None, cloister_sync::Pose::Away))
        .biscuit;
    assert_eq!(missed.mood, BiscuitMood::MissingYou);
    assert_eq!(missed.line, "I missed you yesterday. Today's fresh.");

    let back = Day::at("2026-01-05T10:00:00Z")
        .deep_block("back", "2026-01-05T09:00:00Z", "2026-01-05T09:45:00Z", true)
        .page_with(with_dog(None, cloister_sync::Pose::Away))
        .biscuit;
    assert_eq!(back.mood, BiscuitMood::Idle);
}

#[test]
fn after_the_shutdown_ritual_biscuit_curls_up_until_workday_start() {
    let evening = Day::at("2026-01-05T17:30:00Z");
    let before = evening.page().biscuit;
    assert_eq!(before.mood, BiscuitMood::Idle);
    assert_eq!(before.line, "Time to wind down.");
    // Begin isn't offered after Shutdown Time: hovering changes nothing.
    assert_eq!(before.begin_hovered(true), before);

    let done = evening
        .plan(
            "2026-01-05T17:05:00Z",
            "2026-01-06",
            &[
                ("09:00", "12:00", "Write the results", true),
                ("12:00", "17:00", "Meetings and email", false),
            ],
        )
        .sent(
            "2026-01-05T17:10:00Z",
            Command::CaptureLooseEnd {
                loose_end_id: "le-1".into(),
                text: "Reply to Ana".into(),
            },
        )
        .sent(
            "2026-01-05T17:20:00Z",
            Command::CompleteRitual {
                typed: cloister_core::SHUTDOWN_COMPLETE.into(),
                weekly_target: None,
            },
        );
    let curled = done
        .page_with(with_dog(None, cloister_sync::Pose::Away))
        .biscuit;
    assert_eq!(curled.mood, BiscuitMood::CurledUp);
    assert_eq!(curled.art, CatArt::CurledUp);
    assert_eq!(curled.line, "Night. See you at 9:00 AM.");
}

#[test]
fn on_a_rest_day_biscuit_rests_too() {
    let biscuit = Day::at("2026-01-10T12:00:00Z")
        .page_with(with_dog(None, cloister_sync::Pose::Away))
        .biscuit;
    assert_eq!(biscuit.mood, BiscuitMood::RestDay);
    assert_eq!(biscuit.line, "Rest Day. Enjoy it.");
}

#[test]
fn biscuits_line_is_rewritten_only_when_their_state_changes_never_on_a_timer() {
    let at = |now: &str| {
        Day::at(now)
            .plan(
                "2026-01-04T20:00:00Z",
                "2026-01-05",
                &[
                    ("11:42", "13:00", "Methods section", true),
                    ("14:00", "15:00", "Figures", true),
                ],
            )
            .page()
            .biscuit
    };
    let mut voice = BiscuitVoice::default();
    assert_eq!(
        voice.say(&at("2026-01-05T10:00:00Z")),
        "Methods section is next."
    );
    // Half an hour on, the same state: the same line.
    assert_eq!(
        voice.say(&at("2026-01-05T10:30:00Z")),
        "Methods section is next."
    );
    // Hovering Begin is a change of state, and so is leaving it.
    assert_eq!(
        voice.say(&at("2026-01-05T10:31:00Z").begin_hovered(true)),
        "Ready when you are."
    );
    assert_eq!(
        voice.say(&at("2026-01-05T10:32:00Z")),
        "Methods section is next."
    );
    // The next deep Slot is another one: a new line.
    assert_eq!(voice.say(&at("2026-01-05T12:00:00Z")), "Figures is next.");
}

#[test]
fn clicking_biscuit_gets_a_wiggle_and_nothing_else_and_repeats_get_calmer() {
    use std::time::{Duration as Wait, Instant};
    let day = Day::at("2026-01-05T10:00:00Z");
    let before = day.page();
    let mut clicks = BiscuitClicks::default();
    let start = Instant::now();
    let click = |clicks: &mut BiscuitClicks, after: u64| {
        clicks.click(start + Wait::from_millis(after), false)
    };

    assert_eq!(click(&mut clicks, 0), Some(BiscuitClick::Wiggle));
    // Again within a few seconds: calmer each time, then it stays calm.
    assert_eq!(click(&mut clicks, 1_000), Some(BiscuitClick::TailWag));
    assert_eq!(click(&mut clicks, 2_500), Some(BiscuitClick::EarFlick));
    assert_eq!(click(&mut clicks, 5_000), Some(BiscuitClick::EarFlick));
    // Left alone for a while, the next click gets the full wiggle again.
    assert_eq!(click(&mut clicks, 10_000), Some(BiscuitClick::Wiggle));

    // Under reduce-motion: a still pose, whatever you click.
    assert_eq!(clicks.click(start + Wait::from_secs(30), true), None);

    // No reward: nothing on Today changes, and nothing is sent to the account.
    assert_eq!(day.page(), before);
}

/// The open Loose Ends tonight's Shutdown Ritual shows, at 17:00.
fn in_tonights_ritual(day: &mut Day) -> Vec<String> {
    let earlier = day.account.now;
    day.account.now = t("2026-01-05T17:00:00Z");
    let flow = cloister_app_model::RitualFlow::open(&day.account, Zone::Utc);
    let texts = flow
        .loose_ends(&day.account)
        .into_iter()
        .map(|l| l.text)
        .collect();
    day.account.now = earlier;
    texts
}

fn loose_end_texts(page: &TodayPage) -> Vec<String> {
    page.loose_ends
        .items
        .iter()
        .map(|l| l.text.clone())
        .collect()
}

#[test]
fn a_loose_end_captured_on_today_appears_on_today_and_in_the_ritual() {
    let mut day = Day::at("2026-01-05T10:00:00Z");
    let page = day.page();
    assert_eq!(page.loose_ends.title, "Loose Ends");
    assert_eq!(page.loose_ends.info, Info::LooseEnds);
    assert!(page.loose_ends.items.is_empty());

    assert_eq!(LooseEndsTile::capture(&day.account, "Reply to Ana"), None);
    // A minute later: Loose Ends are kept in the order they were captured.
    day.account.now = t("2026-01-05T10:01:00Z");
    assert_eq!(
        LooseEndsTile::capture(&day.account, "Book the room for Tuesday"),
        None
    );

    let page = day.page();
    assert_eq!(
        loose_end_texts(&page),
        ["Reply to Ana", "Book the room for Tuesday"]
    );
    assert_eq!(page.loose_ends.count, "2");
    assert_eq!(
        in_tonights_ritual(&mut day),
        ["Reply to Ana", "Book the room for Tuesday"]
    );
}

#[test]
fn a_loose_end_let_go_on_today_leaves_today_and_the_ritual() {
    let mut day = Day::at("2026-01-05T10:00:00Z");
    LooseEndsTile::capture(&day.account, "Reply to Ana");
    day.account.now = t("2026-01-05T10:01:00Z");
    LooseEndsTile::capture(&day.account, "Book the room for Tuesday");

    let page = day.page();
    let ana = page.loose_ends.items[0].id.clone();
    assert_eq!(LooseEndsTile::let_go(&day.account, &ana), None);

    let page = day.page();
    assert_eq!(loose_end_texts(&page), ["Book the room for Tuesday"]);
    assert_eq!(page.loose_ends.count, "1");
    assert_eq!(in_tonights_ritual(&mut day), ["Book the room for Tuesday"]);
}

#[test]
fn an_empty_or_overlong_loose_end_is_refused_with_a_plain_notice() {
    let day = Day::at("2026-01-05T10:00:00Z");
    let says = "A Loose End needs a few words, 500 characters at most.";

    let empty = LooseEndsTile::capture(&day.account, "   ").expect("refused");
    assert_eq!(empty.text, says);
    assert_eq!(empty.kind, NoticeKind::WhatIsSo);
    let long = LooseEndsTile::capture(&day.account, &"a".repeat(501)).expect("refused");
    assert_eq!(long.text, says);
    assert!(day.page().loose_ends.items.is_empty());
}

#[test]
fn the_loose_ends_info_explains_the_term() {
    assert_eq!(
        Info::LooseEnds.text(),
        "Loose Ends are unfinished tasks, unanswered messages, and unmade decisions that \
         linger in the back of your mind and drain your cognitive capacity.\n\n\
         Write them down and they stop nagging you. They come back in tonight's Shutdown \
         Ritual, where you can plan them into tomorrow."
    );
}

#[test]
fn up_next_is_the_next_deep_slot_counting_down_to_when_it_starts_on_its_own() {
    let day = Day::at("2026-01-05T11:18:00Z").plan(
        "2026-01-04T20:00:00Z",
        "2026-01-05",
        &[
            ("09:00", "11:00", "Deep work", true),
            ("11:30", "12:00", "Email", false),
            ("13:00", "15:00", "Draft the methods section", true),
        ],
    );
    let up_next = day.page().up_next;
    assert_eq!(
        up_next,
        UpNext::DeepSlot {
            label: "Draft the methods section".into(),
            time: "1:00 – 3:00 PM · 2h".into(),
            countdown: "1h 42m".into(),
        }
    );
    assert_eq!(up_next.begin(), "Begin a Deep Session now");
    assert!(!up_next.quiet_begin());
    assert!(!up_next.plan_today());
}

#[test]
fn with_no_deep_slot_left_up_next_is_the_next_slot_of_any_kind() {
    let day = Day::at("2026-01-05T14:45:00Z").plan(
        "2026-01-04T20:00:00Z",
        "2026-01-05",
        &[
            ("13:00", "14:30", "Draft the methods section", true),
            ("15:30", "16:00", "Supervisor call", false),
        ],
    );
    let up_next = day.page().up_next;
    assert_eq!(
        up_next,
        UpNext::Slot {
            line: "Supervisor call · 3:30 PM · in 45m".into(),
        }
    );
    assert_eq!(up_next.begin(), "Begin a Deep Session");
    assert!(!up_next.quiet_begin());
}

#[test]
fn with_nothing_left_today_up_next_is_shutdown_time_and_a_quieter_begin() {
    let day = Day::at("2026-01-05T16:10:00Z").plan(
        "2026-01-04T20:00:00Z",
        "2026-01-05",
        &[("13:00", "15:00", "Draft the methods section", true)],
    );
    let up_next = day.page().up_next;
    assert_eq!(
        up_next,
        UpNext::NothingLeft {
            line: "Shutdown Time at 5:00 PM".into(),
        }
    );
    assert_eq!(up_next.begin(), "Begin a Deep Session");
    assert!(up_next.quiet_begin());
    assert!(!up_next.plan_today());
}

#[test]
fn with_nothing_planned_up_next_offers_plan_today_or_a_deep_session() {
    let page = Day::at("2026-01-05T10:00:00Z").page();
    let up_next = page.up_next.clone();
    assert_eq!(up_next, UpNext::NothingPlanned);
    assert_eq!(up_next.text(), "Plan today, or begin a Deep Session");
    assert!(up_next.plan_today());
    assert_eq!(up_next.begin(), "Begin a Deep Session");
    assert_eq!(
        empty_words(&page),
        Some((
            "What matters today?",
            "Plan a deep Slot, and Biscuit will keep you company."
        ))
    );
    assert!(page.plan_today());
}

// Evening Lockdown and Rest Days (#67): the bento keeps its shape and swaps what the tiles
// show. A tag after the date, Up next the Shutdown Ritual or the next Workday Start, and the
// next Workday's plan, read-only.

/// The Shutdown Ritual of `date`, completed at 17:20 (a Loose End captured at 17:10).
fn ritual_completed(day: Day, date: &str, weekly_target: Option<u16>) -> Day {
    day.sent(
        &format!("{date}T17:10:00Z"),
        Command::CaptureLooseEnd {
            loose_end_id: format!("le-{date}"),
            text: "Reply to Ana".into(),
        },
    )
    .sent(
        &format!("{date}T17:20:00Z"),
        Command::CompleteRitual {
            typed: cloister_core::SHUTDOWN_COMPLETE.into(),
            weekly_target,
        },
    )
}

#[test]
fn after_shutdown_time_with_the_ritual_due_up_next_is_the_shutdown_ritual() {
    let page = Day::at("2026-01-05T17:30:00Z")
        .plan(
            "2026-01-05T12:00:00Z",
            "2026-01-06",
            &[
                ("09:00", "12:00", "Write the results", true),
                ("12:00", "17:00", "Meetings and email", false),
            ],
        )
        .page();
    assert_eq!(page.tag, Some("Evening Lockdown"));
    assert_eq!(page.up_next, UpNext::Ritual);
    assert_eq!(page.up_next.text(), "Begin the Shutdown Ritual");
    assert!(page.up_next.opens_ritual());
    assert!(!page.up_next.offers_begin());
    assert_eq!(page.plan.heading, "Tomorrow's plan");
    assert!(!page.plan.editable);
    assert_eq!(page.plan.slots[0].label, "Write the results");
}

#[test]
fn once_the_ritual_is_done_up_next_is_tomorrows_workday_start() {
    let day = Day::at("2026-01-05T17:30:00Z").plan(
        "2026-01-05T12:00:00Z",
        "2026-01-06",
        &[
            ("09:00", "12:00", "Write the results", true),
            ("12:00", "17:00", "Meetings and email", false),
        ],
    );
    let page = ritual_completed(day, "2026-01-05", None).page();
    assert_eq!(page.tag, Some("Evening Lockdown"));
    assert_eq!(
        page.up_next,
        UpNext::WorkdayStart {
            line: "Tomorrow at 9:00 AM".into()
        }
    );
    assert_eq!(page.up_next.text(), "Tomorrow at 9:00 AM");
    assert!(!page.up_next.offers_begin());
    assert!(!page.up_next.opens_ritual());
    assert!(!page.up_next.plan_today());
    assert_eq!(page.plan.heading, "Tomorrow's plan");
    assert!(!page.plan.editable);
}

#[test]
fn on_a_rest_day_today_is_tagged_and_looks_to_the_next_workday() {
    let saturday = Day::at("2026-01-10T12:00:00Z").page();
    assert_eq!(saturday.title, "Saturday 10 January");
    assert_eq!(saturday.tag, Some("Rest Day"));
    // Friday's ritual stays due until Monday's Workday Start.
    assert_eq!(saturday.up_next, UpNext::Ritual);
    assert_eq!(saturday.plan.heading, "Monday's plan");
    assert!(!saturday.plan.editable);
    assert_eq!(
        empty_words(&saturday),
        Some((
            "What matters on Monday?",
            "Nothing is planned for Mon 12 Jan yet. It's written in the Shutdown Ritual."
        ))
    );

    // Once Friday's ritual is done, Up next is Monday's Workday Start.
    let friday = Day::at("2026-01-10T12:00:00Z").plan(
        "2026-01-09T12:00:00Z",
        "2026-01-12",
        &[
            ("09:00", "12:00", "Write the results", true),
            ("12:00", "17:00", "Meetings and email", false),
        ],
    );
    let saturday = ritual_completed(friday, "2026-01-09", Some(15)).page();
    assert_eq!(
        saturday.up_next,
        UpNext::WorkdayStart {
            line: "Monday at 9:00 AM".into()
        }
    );
    assert_eq!(saturday.plan.slots[0].label, "Write the results");
}

#[test]
fn before_workday_start_today_shows_todays_plan_read_only_and_when_it_starts() {
    let day = Day::at("2026-01-06T07:00:00Z").plan(
        "2026-01-05T12:00:00Z",
        "2026-01-06",
        &[
            ("09:00", "12:00", "Write the results", true),
            ("12:00", "17:00", "Meetings and email", false),
        ],
    );
    let page = ritual_completed(day, "2026-01-05", None).page();
    assert_eq!(page.title, "Tuesday 6 January");
    assert_eq!(page.tag, Some("Evening Lockdown"));
    assert_eq!(page.plan.heading, "Today's plan");
    assert!(!page.plan.editable);
    assert!(!page.plan_today());
    assert_eq!(page.plan.slots[0].label, "Write the results");
    assert_eq!(
        page.up_next,
        UpNext::WorkdayStart {
            line: "Today at 9:00 AM".into()
        }
    );
}

#[test]
fn a_workday_has_no_tag() {
    assert_eq!(Day::at("2026-01-05T10:00:00Z").page().tag, None);
}

// The graph tile: This week · This month · This year (#61).

#[test]
fn the_week_graph_totals_the_weeks_deep_hours_against_the_weekly_target() {
    let day = Day::at("2026-01-07T15:00:00Z")
        .sent(
            "2026-01-05T08:00:00Z",
            Command::SetWeeklyTarget { hours: 15 },
        )
        .deep_block("mon", "2026-01-05T09:00:00Z", "2026-01-05T11:30:00Z", true)
        .deep_block("tue", "2026-01-06T09:00:00Z", "2026-01-06T10:00:00Z", true)
        .deep_block("wed", "2026-01-07T09:00:00Z", "2026-01-07T11:30:00Z", true);
    let week = day.page().graph.week;
    assert_eq!(week.figure, "6");
    assert_eq!(week.label, "of 15 Deep Hours this week");
    let names: Vec<&str> = week.cells.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["M", "T", "W", "T", "F", "S", "S"]);
    assert_eq!(week.cells[0].date, monday());

    let no_target = Day::at("2026-01-07T15:00:00Z")
        .deep_block("mon", "2026-01-05T09:00:00Z", "2026-01-05T11:30:00Z", true)
        .page()
        .graph
        .week;
    assert_eq!(no_target.figure, "2.5");
    assert_eq!(no_target.label, "Deep Hours this week");
}

#[test]
fn the_month_graph_is_a_calendar_of_the_month_with_its_total() {
    let day = Day::at("2026-01-07T15:00:00Z")
        .deep_block("fri", "2026-01-02T09:00:00Z", "2026-01-02T11:00:00Z", true)
        .deep_block("mon", "2026-01-05T09:00:00Z", "2026-01-05T11:30:00Z", true)
        // December's: not this month's.
        .deep_block("dec", "2025-12-31T09:00:00Z", "2025-12-31T12:00:00Z", true);
    let month = day.page().graph.month;
    assert_eq!(month.figure, "4.5");
    assert_eq!(month.label, "Deep Hours in January");
    assert_eq!(month.columns, 7);
    assert_eq!(month.heading, ["M", "T", "W", "T", "F", "S", "S"]);
    // 1 January 2026 is a Thursday: three empty places before it.
    assert_eq!(month.lead, 3);
    assert_eq!(month.cells.len(), 31);
    assert_eq!(month.cells[0].name, "1");
    assert_eq!(month.cells[30].name, "31");
}

#[test]
fn the_year_graph_is_twelve_months_each_shaded_by_its_total() {
    let mut day = Day::at("2026-03-04T15:00:00Z");
    // 25 hours in January, 2 in February, 1 so far in March.
    for d in 5..=9 {
        day = day.deep_block(
            &format!("jan{d}"),
            &format!("2026-01-0{d}T08:00:00Z"),
            &format!("2026-01-0{d}T13:00:00Z"),
            true,
        );
    }
    let day = day
        .deep_block("feb", "2026-02-03T09:00:00Z", "2026-02-03T11:00:00Z", true)
        .deep_block("mar", "2026-03-02T09:00:00Z", "2026-03-02T10:00:00Z", true);
    let year = day.page().graph.year;
    assert_eq!(year.figure, "28");
    assert_eq!(year.label, "Deep Hours in 2026");
    assert_eq!(year.columns, 6);
    let names: Vec<&str> = year.cells.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(
        names,
        ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]
    );
    // A month's steps are twenty times a day's: under 20h, 20 to 40h, ...
    assert_eq!(year.cells[0].shade, Shade::OneToTwo);
    assert_eq!(year.cells[1].shade, Shade::UnderOne);
    assert_eq!(
        year.cells[0].hover.as_deref(),
        Some("January · 25 Deep Hours")
    );
    // This month is ringed; the months to come are empty, with nothing to say.
    let ringed: Vec<&str> = year
        .cells
        .iter()
        .filter(|c| c.today)
        .map(|c| c.name.as_str())
        .collect();
    assert_eq!(ringed, ["Mar"]);
    assert!(year.cells[3].future);
    assert_eq!(year.cells[3].shade, Shade::None);
    assert_eq!(year.cells[3].hover, None);
}

#[test]
fn a_days_square_is_shaded_by_its_deep_hours_on_fixed_steps() {
    let day = Day::at("2026-01-09T15:00:00Z")
        .deep_block("mon", "2026-01-05T09:00:00Z", "2026-01-05T09:30:00Z", true)
        .deep_block("tue", "2026-01-06T09:00:00Z", "2026-01-06T10:00:00Z", true)
        .deep_block("wed", "2026-01-07T09:00:00Z", "2026-01-07T11:59:00Z", true)
        .deep_block("thu", "2026-01-08T09:00:00Z", "2026-01-08T12:00:00Z", true);
    let shades: Vec<Shade> = day
        .page()
        .graph
        .week
        .cells
        .iter()
        .map(|c| c.shade)
        .collect();
    assert_eq!(
        shades,
        [
            Shade::UnderOne,
            Shade::OneToTwo,
            Shade::TwoToThree,
            Shade::ThreePlus,
            Shade::None,
            Shade::None,
            Shade::None,
        ]
    );
    assert_eq!(
        [Shade::None, Shade::UnderOne, Shade::ThreePlus].map(Shade::level),
        [0, 1, 4]
    );
}

#[test]
fn rest_days_are_outlined_today_is_ringed_and_days_to_come_are_empty() {
    let week = Day::at("2026-01-07T15:00:00Z").page().graph.week;
    let rest: Vec<bool> = week.cells.iter().map(|c| c.rest_day).collect();
    assert_eq!(rest, [false, false, false, false, false, true, true]);
    let today: Vec<bool> = week.cells.iter().map(|c| c.today).collect();
    assert_eq!(today, [false, false, true, false, false, false, false]);
    let future: Vec<bool> = week.cells.iter().map(|c| c.future).collect();
    assert_eq!(future, [false, false, false, true, true, true, true]);
    assert_eq!(week.cells[3].hover, None);
}

/// The cloister view as the backend gives it: you (with your own Receipts) and `others`.
fn cloister(you: serde_json::Value, others: serde_json::Value) -> CloisterView {
    let friend = |name: &str, you: bool, receipts: &serde_json::Value| {
        serde_json::json!({
            "account": name, "display_name": name, "host": you, "you": you,
            "joined_at": "2026-01-01T00:00:00Z", "leaving_at": null,
            "streak": 0, "receipts": receipts,
        })
    };
    let mut friends = vec![friend("You", true, &you)];
    for (name, receipts) in others.as_object().unwrap() {
        friends.push(friend(name, false, receipts));
    }
    serde_json::from_value(serde_json::json!({
        "cloister": {
            "id": "c1", "created_at": "2026-01-01T00:00:00Z",
            "friends": friends, "invites": [],
        },
        "removed_at": null,
    }))
    .unwrap()
}

fn receipt(date: &str, verdict: Option<&str>) -> serde_json::Value {
    serde_json::json!({
        "date": date,
        "rest_day": verdict.is_none(),
        "verdict": verdict,
        "line": verdict.map(|v| format!("{v}_1")),
        "deep_minutes": 0, "planned_deep_minutes": 0,
        "ritual": verdict.map(|_| "completed"),
        "shutdown_delay": false,
    })
}

fn with_cloister(day: &Day, view: Option<CloisterView>) -> TodayPage {
    day.page_with(AccountStatus {
        online: Some(true),
        cloister: view,
        ..Default::default()
    })
}

#[test]
fn hovering_a_day_says_its_deep_hours_and_once_closed_its_verdict() {
    let day = Day::at("2026-01-12T10:00:00Z")
        .deep_block("mon", "2026-01-05T09:00:00Z", "2026-01-05T11:30:00Z", true)
        .deep_block("tue", "2026-01-06T09:00:00Z", "2026-01-06T10:00:00Z", true)
        .deep_block(
            "today",
            "2026-01-12T08:00:00Z",
            "2026-01-12T09:30:00Z",
            true,
        );
    let yours = serde_json::json!([
        receipt("2026-01-10", None),
        receipt("2026-01-06", Some("fell_off")),
        receipt("2026-01-05", Some("locked_in")),
    ]);
    let page = with_cloister(&day, Some(cloister(yours, serde_json::json!({}))));
    let hover = |d: u32| {
        page.graph.month.cells[d as usize - 1]
            .hover
            .clone()
            .unwrap_or_default()
    };
    assert_eq!(hover(5), "Mon 5 Jan · 2.5 Deep Hours · Locked In");
    assert_eq!(hover(6), "Tue 6 Jan · 1 Deep Hours · Fell Off");
    // No Receipt yet (or none shared): no verdict, only the hours.
    assert_eq!(hover(7), "Wed 7 Jan · 0 Deep Hours");
    assert_eq!(hover(10), "Sat 10 Jan · Rest Day");
    assert_eq!(hover(12), "Mon 12 Jan · 1.5 Deep Hours");
    assert_eq!(page.graph.month.cells[12].hover, None);

    // Outside a cloister there are no Receipts to read a verdict from.
    let alone = with_cloister(&day, None);
    assert_eq!(
        alone.graph.month.cells[4].hover.as_deref(),
        Some("Mon 5 Jan · 2.5 Deep Hours")
    );
}

#[test]
fn the_cloister_glance_shows_friends_closed_days_and_hides_with_no_cloister() {
    let day = Day::at("2026-01-09T10:00:00Z");
    let others = serde_json::json!({
        "ana": [receipt("2026-01-08", Some("locked_in")), receipt("2026-01-07", Some("fell_off"))],
        "jo": [receipt("2026-01-08", Some("fell_off"))],
        "kim": [receipt("2026-01-08", Some("locked_in"))],
        "sol": [],
    });
    let page = with_cloister(&day, Some(cloister(serde_json::json!([]), others)));
    let glance = page.graph.cloister.expect("in a cloister");
    assert_eq!(glance.initials, ["A", "J", "K", "S"]);
    assert_eq!(glance.text, "2 of 3 Locked In yesterday");

    // Monday: the latest closed Workday is Friday's.
    let monday = Day::at("2026-01-12T10:00:00Z");
    let others = serde_json::json!({
        "ana": [receipt("2026-01-11", None), receipt("2026-01-09", Some("locked_in"))],
    });
    let page = with_cloister(&monday, Some(cloister(serde_json::json!([]), others)));
    assert_eq!(
        page.graph.cloister.unwrap().text,
        "1 of 1 Locked In on Fri 9 Jan"
    );

    // No cloister, a view without one, or only you in it: hidden.
    assert_eq!(with_cloister(&day, None).graph.cloister, None);
    let outside: CloisterView = serde_json::from_value(serde_json::json!({
        "cloister": null, "removed_at": null,
    }))
    .unwrap();
    assert_eq!(with_cloister(&day, Some(outside)).graph.cloister, None);
    let alone = cloister(serde_json::json!([]), serde_json::json!({}));
    assert_eq!(with_cloister(&day, Some(alone)).graph.cloister, None);
}

#[test]
fn the_graph_and_streak_explain_themselves_and_the_period_is_remembered_per_device() {
    let graph = Day::at("2026-01-07T15:00:00Z").page().graph;
    assert_eq!(
        graph.info.text(),
        "Today measures your Deep Hours against your Daily Target, set in Settings. \
         Week, Month and Year count them in tally marks, one for each hour; a brass dot \
         marks a day that met your target."
    );
    let streak = Day::at("2026-01-07T15:00:00Z")
        .page_with(AccountStatus {
            streak: Some(4),
            ..Default::default()
        })
        .graph
        .streak
        .unwrap();
    assert_eq!(
        streak.info.text(),
        "Workdays in a row you kept your own plan. Rest Days never break it."
    );
    assert_eq!(
        graph.view(GraphPeriod::Year).unwrap().label,
        "Deep Hours in 2026"
    );
    assert_eq!(
        graph.view(GraphPeriod::Today),
        None,
        "Today has its own view"
    );
    assert_eq!(
        GraphPeriod::ALL.map(GraphPeriod::label),
        ["Today", "Week", "Month", "Year"]
    );

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("graph.json");
    let mut setting = GraphSetting::open(&path);
    assert_eq!(setting.period(), GraphPeriod::Today, "it opens on Today");
    setting.set(GraphPeriod::Month);
    assert_eq!(GraphSetting::open(&path).period(), GraphPeriod::Month);
    std::fs::write(&path, "not json").unwrap();
    assert_eq!(GraphSetting::open(&path).period(), GraphPeriod::Today);
}

// The Today tab: today against the Daily Target (#69).

#[test]
fn the_today_tab_says_how_far_today_is_from_the_daily_target() {
    let today = Day::at("2026-01-07T15:00:00Z")
        .aiming(6)
        .deep_block("am", "2026-01-07T09:00:00Z", "2026-01-07T11:45:00Z", true)
        .page()
        .graph
        .today;
    assert_eq!(today.hours, "2");
    assert_eq!(today.minutes, "45");
    assert_eq!(today.line, "3h 15m to your 6h target.");
    assert!(!today.met);
}

#[test]
fn the_today_tab_says_when_the_target_was_met_and_how_much_more_since() {
    let nothing = Day::at("2026-01-07T10:00:00Z").aiming(6).page().graph.today;
    assert_eq!(
        (nothing.hours.as_str(), nothing.minutes.as_str()),
        ("0", "00")
    );
    assert_eq!(nothing.line, "Nothing deep yet. Your target today is 6h.");

    // 3h in the morning, then 4h 10m from 12:00: the 6h is reached at 15:00.
    let met = Day::at("2026-01-07T17:30:00Z")
        .aiming(6)
        .deep_block("am", "2026-01-07T08:00:00Z", "2026-01-07T11:00:00Z", true)
        .deep_block("pm", "2026-01-07T12:00:00Z", "2026-01-07T16:10:00Z", true)
        .page()
        .graph
        .today;
    assert!(met.met);
    assert_eq!((met.hours.as_str(), met.minutes.as_str()), ("7", "10"));
    assert_eq!(
        met.line,
        "Your 6h target, met at 3:00 PM. And 1h 10m more since."
    );

    let exactly = Day::at("2026-01-07T17:30:00Z")
        .aiming(4)
        .deep_block("am", "2026-01-07T09:00:00Z", "2026-01-07T13:00:00Z", true)
        .page()
        .graph
        .today;
    assert_eq!(exactly.line, "Your 4h target, met at 1:00 PM.");
}

#[test]
fn the_today_bar_has_an_hour_segment_up_to_the_target_or_past_it() {
    let under = Day::at("2026-01-07T15:00:00Z")
        .aiming(6)
        .deep_block("am", "2026-01-07T09:00:00Z", "2026-01-07T11:45:00Z", true)
        .page()
        .graph
        .today;
    let filled: Vec<u8> = under.segments.iter().map(|s| s.filled).collect();
    assert_eq!(filled, [60, 60, 45, 0, 0, 0]);
    assert!(under.segments.iter().all(|s| !s.past_target));
    let marks: Vec<&str> = under.marks.iter().map(|m| m.text.as_str()).collect();
    assert_eq!(marks, ["0", "1", "2", "3", "4", "5", "6h target"]);
    let target: Vec<bool> = under.marks.iter().map(|m| m.target).collect();
    assert_eq!(target, [false, false, false, false, false, false, true]);

    // 5h 20m against 4h: the hours past the target get segments of their own.
    let over = Day::at("2026-01-07T16:00:00Z")
        .aiming(4)
        .deep_block("am", "2026-01-07T09:00:00Z", "2026-01-07T14:20:00Z", true)
        .page()
        .graph
        .today;
    let filled: Vec<u8> = over.segments.iter().map(|s| s.filled).collect();
    assert_eq!(filled, [60, 60, 60, 60, 60, 20]);
    let past: Vec<bool> = over.segments.iter().map(|s| s.past_target).collect();
    assert_eq!(past, [false, false, false, false, true, true]);
    let marks: Vec<&str> = over.marks.iter().map(|m| m.text.as_str()).collect();
    assert_eq!(marks, ["0", "1", "2", "3", "4h target", "5"]);
}

#[test]
fn the_week_is_a_tally_row_per_day_marking_the_days_that_met_the_target() {
    let week = Day::at("2026-01-07T15:00:00Z")
        .aiming(4)
        .deep_block("mon", "2026-01-05T09:00:00Z", "2026-01-05T13:30:00Z", true)
        .deep_block("tue", "2026-01-06T09:00:00Z", "2026-01-06T10:00:00Z", true)
        .page()
        .graph
        .week;
    let labels: Vec<&str> = week.rows.iter().map(|r| r.label.as_str()).collect();
    assert_eq!(labels, ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]);
    let minutes: Vec<i64> = week.rows.iter().map(|r| r.minutes).collect();
    assert_eq!(minutes, [270, 60, 0, 0, 0, 0, 0]);
    assert_eq!(week.rows[0].figure, "4.5");
    let met: Vec<bool> = week.rows.iter().map(|r| r.target_met).collect();
    assert_eq!(met, [true, false, false, false, false, false, false]);
    assert!(week.rows[2].today);
    assert!(week.rows[3].future);
    assert!(week.rows[5].rest_day);
}

#[test]
fn the_month_is_a_row_per_week_and_the_year_a_row_per_month() {
    let day = Day::at("2026-01-14T15:00:00Z")
        .aiming(4)
        .deep_block("fri", "2026-01-02T09:00:00Z", "2026-01-02T11:00:00Z", true)
        .deep_block("mon", "2026-01-05T09:00:00Z", "2026-01-05T13:00:00Z", true)
        .deep_block("tue", "2026-01-06T09:00:00Z", "2026-01-06T13:30:00Z", true);
    let page = day.page();
    // January 2026 starts on a Thursday: its weeks start on the 1st, 5th, 12th, 19th, 26th.
    let labels: Vec<&str> = page
        .graph
        .month
        .rows
        .iter()
        .map(|r| r.label.as_str())
        .collect();
    assert_eq!(labels, ["1", "5", "12", "19", "26"]);
    let minutes: Vec<i64> = page.graph.month.rows.iter().map(|r| r.minutes).collect();
    assert_eq!(minutes, [120, 510, 0, 0, 0]);
    let today: Vec<bool> = page.graph.month.rows.iter().map(|r| r.today).collect();
    assert_eq!(today, [false, false, true, false, false]);
    assert!(page.graph.month.rows[3].future);
    assert_eq!(
        page.graph.month.rows[1].hover.as_deref(),
        Some("5 to 11 Jan · 8.5 Deep Hours · target met on 2 days")
    );

    let year = &page.graph.year.rows;
    assert_eq!(year.len(), 12);
    assert_eq!(year[0].label, "Jan");
    assert_eq!(year[0].minutes, 630);
    assert!(year[0].today);
    assert!(year[1].future);
    assert_eq!(
        year[0].hover.as_deref(),
        Some("January · 10.5 Deep Hours · target met on 2 days")
    );
}

// Biscuit's length (#63): the backend works it out; the tile only says it.

#[test]
fn biscuits_tile_says_how_long_they_are_and_what_today_added() {
    let grown = Day::at("2026-01-05T12:00:00Z").page_with(AccountStatus {
        length: cloister_core::Length {
            mm: 338,
            today_mm: 15,
        },
        ..Default::default()
    });
    assert_eq!(grown.biscuit.length, "33.8 cm long · +1.5 today");

    // Whole centimetres today drop the ".0"; the length keeps it, so it doesn't jump in width.
    let hour = Day::at("2026-01-05T12:00:00Z").page_with(AccountStatus {
        length: cloister_core::Length {
            mm: 410,
            today_mm: 10,
        },
        ..Default::default()
    });
    assert_eq!(hour.biscuit.length, "41.0 cm long · +1 today");

    // Before the backend has said anything: 30 cm, nothing today.
    let fresh = Day::at("2026-01-05T08:00:00Z").page();
    assert_eq!(fresh.biscuit.length, "30.0 cm long · +0 today");
}

// ---- Arrive & change (#68): what moves on Today, and when. ----

mod arrive_and_change {
    use super::*;
    use cloister_app_model::{Figure, TodayMotion};
    use std::time::{Duration as Wait, Instant};

    fn ms(n: u64) -> Wait {
        Wait::from_millis(n)
    }

    /// Monday at 10:30 with a deep Slot from 11:00, before and after a Deep Session begun at
    /// 09:00.
    fn before_and_after_a_deep_session() -> (TodayPage, TodayPage) {
        let day = Day::at("2026-01-05T10:30:00Z").plan(
            "2026-01-04T20:00:00Z",
            "2026-01-05",
            &[("11:00", "12:00", "Deep work", true)],
        );
        let before = day.page();
        let after = day
            .deep_block("mon", "2026-01-05T09:00:00Z", "2026-01-05T10:30:00Z", true)
            .page();
        (before, after)
    }

    #[test]
    fn a_changed_figure_counts_up_from_what_it_was_then_flashes_brass() {
        let (before, after) = before_and_after_a_deep_session();
        assert_eq!(before.deep_hours.figure, "0");
        assert_eq!(after.deep_hours.figure, "1.5");
        let mut motion = TodayMotion::default();
        let start = Instant::now();
        motion.see(&before, start, false);
        motion.see(&after, start, false);

        let at =
            |elapsed| motion.figure(Figure::DeepHours, &after.deep_hours.figure, start + elapsed);
        let first = at(ms(0));
        assert_eq!((first.text.as_str(), first.brass), ("0", 0.));
        // Ease-out: well past halfway by mid-count.
        let mid = at(TodayMotion::COUNT / 2);
        assert!(["1.3", "1.4"].contains(&mid.text.as_str()), "{}", mid.text);
        assert_eq!(mid.brass, 0.);
        // The count lands and the figure flashes brass, then fades back to ink.
        let landed = at(TodayMotion::COUNT);
        assert_eq!((landed.text.as_str(), landed.brass), ("1.5", 1.));
        let fading = at(TodayMotion::COUNT + TodayMotion::FLASH / 2);
        assert!(fading.brass > 0. && fading.brass < 1., "{}", fading.brass);
        let over = start + TodayMotion::COUNT + TodayMotion::FLASH;
        let done = motion.figure(Figure::DeepHours, &after.deep_hours.figure, over);
        assert_eq!((done.text.as_str(), done.brass), ("1.5", 0.));

        assert!(motion.moving(start + ms(10)));
        motion.see(&after, over, false);
        assert!(!motion.moving(over), "one authored moment, then still");
    }

    /// Today at 13:00 aiming for 4h, a minute before and as the target is met.
    fn crossing_the_target() -> (TodayPage, TodayPage) {
        let day = |end: &str| {
            Day::at("2026-01-05T13:00:00Z")
                .aiming(4)
                .deep_block("mon", "2026-01-05T09:00:00Z", end, true)
                .page()
        };
        (day("2026-01-05T12:59:00Z"), day("2026-01-05T13:00:00Z"))
    }

    #[test]
    fn meeting_the_daily_target_lights_the_bar_once() {
        let (before, after) = crossing_the_target();
        assert!(!before.graph.today.met && after.graph.today.met);
        let start = Instant::now();
        let mut motion = TodayMotion::default();
        motion.see(&before, start, false);
        assert_eq!(motion.ignition(start), None);
        motion.see(&after, start, false);
        assert_eq!(motion.ignition(start + ms(300)), Some(ms(300)));
        assert!(motion.moving(start + ms(300)));

        let over = start + TodayMotion::IGNITION;
        motion.see(&after, over, false);
        assert_eq!(motion.ignition(over), None, "once, then still");
        assert!(!motion.moving(over));

        // Arriving on a met day, or with reduce motion, it is simply lit.
        let mut arrived = TodayMotion::default();
        arrived.see(&after, start, false);
        assert_eq!(arrived.ignition(start), None);
        let mut reduced = TodayMotion::default();
        reduced.see(&before, start, true);
        reduced.see(&after, start, true);
        assert_eq!(reduced.ignition(start), None);
    }

    #[test]
    fn the_first_page_only_arrives_and_with_reduce_motion_a_change_is_simply_there() {
        let (before, after) = before_and_after_a_deep_session();
        let start = Instant::now();
        let mut motion = TodayMotion::default();
        motion.see(&after, start, false);
        assert!(!motion.moving(start), "nothing counts on arrival");

        let mut reduced = TodayMotion::default();
        reduced.see(&before, start, true);
        reduced.see(&after, start, true);
        assert!(!reduced.moving(start));
        let shown = reduced.figure(Figure::DeepHours, &after.deep_hours.figure, start);
        assert_eq!((shown.text.as_str(), shown.brass), ("1.5", 0.));
    }

    #[test]
    fn the_week_total_and_the_streak_count_up_too() {
        let day = Day::at("2026-01-07T10:00:00Z");
        let with = |streak| {
            day.page_with(AccountStatus {
                streak: Some(streak),
                ..Default::default()
            })
        };
        let before = with(3);
        let after = Day::at("2026-01-07T10:00:00Z")
            .deep_block("wed", "2026-01-07T08:00:00Z", "2026-01-07T09:00:00Z", true)
            .page_with(AccountStatus {
                streak: Some(4),
                ..Default::default()
            });
        let start = Instant::now();
        let mut motion = TodayMotion::default();
        motion.see(&before, start, false);
        motion.see(&after, start, false);
        let week = &after.graph.week.figure;
        assert_eq!(
            motion
                .figure(Figure::Graph(GraphPeriod::Week), week, start)
                .text,
            "0"
        );
        let streak = &after.graph.streak.as_ref().unwrap().figure;
        assert_eq!(motion.figure(Figure::Streak, streak, start).text, "3");
        let landed = start + TodayMotion::COUNT;
        assert_eq!(motion.figure(Figure::Streak, streak, landed).text, "4");
    }

    fn lines(motion: &TodayMotion, page: &TodayPage, at: Instant) -> Vec<(String, Option<f32>)> {
        motion
            .loose_ends(&page.loose_ends.items, at)
            .into_iter()
            .map(|l| (l.row.text, l.fold.map(|f| f.height)))
            .collect()
    }

    #[test]
    fn a_let_go_loose_end_folds_away_where_it_was() {
        let day = Day::at("2026-01-05T10:00:00Z");
        LooseEndsTile::capture(&day.account, "Reply to Ana");
        let mut day = day;
        day.account.now = t("2026-01-05T10:01:00Z");
        LooseEndsTile::capture(&day.account, "Book the room");
        let before = day.page();
        let ana = before.loose_ends.items[0].id.clone();
        LooseEndsTile::let_go(&day.account, &ana);
        let after = day.page();

        let start = Instant::now();
        let mut motion = TodayMotion::default();
        motion.see(&before, start, false);
        motion.see(&after, start, false);

        let first = motion.loose_ends(&after.loose_ends.items, start);
        assert_eq!(first[0].row.text, "Reply to Ana");
        let fold = first[0].fold.expect("folding");
        assert_eq!((fold.opacity, fold.height), (1., 1.));
        assert_eq!(first[1].row.text, "Book the room");
        assert_eq!(first[1].fold, None);

        // It fades first, then closes up.
        let fading = motion.loose_ends(&after.loose_ends.items, start + ms(150));
        let fold = fading[0].fold.unwrap();
        assert!(fold.opacity < 0.5 && fold.height == 1., "{fold:?}");
        let closing = lines(&motion, &after, start + ms(300));
        assert!(
            matches!(closing[0].1, Some(h) if h > 0. && h < 1.),
            "{closing:?}"
        );

        let over = start + TodayMotion::FOLD;
        motion.see(&after, over, false);
        assert_eq!(
            lines(&motion, &after, over),
            [("Book the room".to_string(), None)]
        );
        assert!(!motion.moving(over));
    }

    #[test]
    fn with_reduce_motion_a_let_go_loose_end_is_simply_gone() {
        let day = Day::at("2026-01-05T10:00:00Z");
        LooseEndsTile::capture(&day.account, "Reply to Ana");
        let before = day.page();
        LooseEndsTile::let_go(&day.account, &before.loose_ends.items[0].id);
        let after = day.page();
        let start = Instant::now();
        let mut motion = TodayMotion::default();
        motion.see(&before, start, true);
        motion.see(&after, start, true);
        assert!(lines(&motion, &after, start).is_empty());
    }

    #[test]
    fn the_now_tick_glides_to_where_it_is_instead_of_stepping() {
        let at = |now| Day::at(now).page();
        let ten = at("2026-01-05T10:00:00Z");
        let half_past = at("2026-01-05T10:30:00Z");
        assert_eq!(ten.plan.now_at, Some(0.125));
        assert_eq!(half_past.plan.now_at, Some(0.1875));

        let start = Instant::now();
        let mut motion = TodayMotion::default();
        motion.see(&ten, start, false);
        motion.see(&half_past, start, false);
        let tick = |elapsed| {
            motion
                .now_at(half_past.plan.now_at, start + elapsed)
                .unwrap()
        };
        assert_eq!(tick(ms(0)), 0.125);
        let mid = tick(TodayMotion::GLIDE / 2);
        assert!(mid > 0.16 && mid < 0.1875, "ease-out: {mid}");
        assert_eq!(tick(TodayMotion::GLIDE), 0.1875);
        assert!(motion.moving(start));

        // A second's creep is too small to see: it isn't a glide (nothing would loop).
        let next_second = at("2026-01-05T10:30:01Z");
        let later = start + TodayMotion::GLIDE;
        motion.see(&next_second, later, false);
        assert!(!motion.moving(later));
        assert_eq!(
            motion.now_at(next_second.plan.now_at, later),
            next_second.plan.now_at
        );

        let mut reduced = TodayMotion::default();
        reduced.see(&ten, start, true);
        reduced.see(&half_past, start, true);
        assert_eq!(reduced.now_at(half_past.plan.now_at, start), Some(0.1875));
    }

    #[test]
    fn on_arrival_tiles_rise_in_one_after_another() {
        use cloister_app_model::Arrive;
        let first = Arrive::Tile(0);
        let third = Arrive::Tile(2);
        assert_eq!(first.progress(ms(0)), 0.);
        // The third waits for the first two to start.
        assert_eq!(third.progress(ms(100)), 0.);
        assert!(first.progress(ms(100)) > 0.);
        assert!(third.progress(ms(200)) > 0.);
        assert_eq!(first.progress(first.total()), 1.);
        assert_eq!(third.progress(third.total()), 1.);
        assert!(third.total() > first.total());
    }

    #[test]
    fn on_arrival_the_day_line_draws_left_to_right_and_the_squares_fill_in_after_the_tiles() {
        use cloister_app_model::Arrive;
        let (left, right) = (Arrive::Segment(0), Arrive::Segment(1));
        let soon = ms(200);
        assert!(left.progress(soon) > right.progress(soon));
        assert_eq!(right.progress(right.total()), 1.);

        // The squares (counted in reading order) wait for their tile to rise, then fill in
        // one after another.
        assert_eq!(Arrive::Square(0).progress(Arrive::Tile(0).total()), 0.);
        let mid = ms(450);
        assert!(Arrive::Square(0).progress(mid) > Arrive::Square(1).progress(mid));
        let month = Arrive::Square(41);
        assert_eq!(month.progress(month.total()), 1.);
        assert!(
            month.total() < Wait::from_millis(1500),
            "a month fills within a moment"
        );
    }
}

// ---- Review fixes: Today agrees with itself. ----

#[test]
fn deep_hours_today_count_only_time_already_worked() {
    // A 2h Deep Session, half an hour in: 0.5, as the graph and Biscuit's "+today" count it.
    let day = Day::at("2026-01-05T10:30:00Z").deep_block(
        "now",
        "2026-01-05T10:00:00Z",
        "2026-01-05T12:00:00Z",
        false,
    );
    let page = day.page();
    assert_eq!(page.deep_hours.figure, "0.5");
    assert_eq!(page.graph.week.figure, "0.5");
}

#[test]
fn deep_hours_today_split_a_deep_session_over_midnight() {
    let day = Day::at("2026-01-06T10:00:00Z").deep_block(
        "late",
        "2026-01-05T23:00:00Z",
        "2026-01-06T00:30:00Z",
        true,
    );
    assert_eq!(day.page().deep_hours.figure, "0.5");
}

#[test]
fn deep_hours_today_count_deep_slots_of_the_saved_plan() {
    let day = Day::at("2026-01-05T10:30:00Z").plan(
        "2026-01-04T20:00:00Z",
        "2026-01-05",
        &[("09:00", "11:00", "Deep work", true)],
    );
    assert_eq!(day.page().deep_hours.figure, "1.5");
}

#[test]
fn a_rest_day_is_a_rest_day_on_today_even_with_the_service_unreachable() {
    let saturday = Day::at("2026-01-10T12:00:00Z").without_service().page();
    assert_eq!(saturday.tag, Some("Rest Day"));
    assert!(saturday.ended.as_ref().is_some_and(|e| e.rest_day));
    assert_eq!(saturday.plan.heading, "Monday's plan");
    assert!(!saturday.plan.editable);
    assert_eq!(saturday.up_next, UpNext::Ritual);
    assert!(!saturday.up_next.offers_begin());
    assert!(saturday
        .warnings
        .iter()
        .any(|w| w.kind == WarningKind::ServiceNotRunning));
}

#[test]
fn evening_lockdown_is_shown_on_today_even_with_the_service_unreachable() {
    let day = Day::at("2026-01-05T18:00:00Z").plan(
        "2026-01-05T12:00:00Z",
        "2026-01-06",
        &[
            ("09:00", "12:00", "Write the results", true),
            ("12:00", "17:00", "Meetings and email", false),
        ],
    );
    let page = ritual_completed(day, "2026-01-05", None)
        .without_service()
        .page();
    assert_eq!(page.tag, Some("Evening Lockdown"));
    assert_eq!(page.plan.heading, "Tomorrow's plan");
    assert!(!page.plan.editable);
    assert_eq!(
        page.up_next,
        UpNext::WorkdayStart {
            line: "Tomorrow at 9:00 AM".into()
        }
    );
    assert!(!page.up_next.offers_begin());
}

/// An empty plan's question and line, when the plan is empty.
fn empty_words(page: &TodayPage) -> Option<(&str, &str)> {
    page.plan
        .empty
        .as_ref()
        .map(|e| (e.question.as_str(), e.line.as_str()))
}
