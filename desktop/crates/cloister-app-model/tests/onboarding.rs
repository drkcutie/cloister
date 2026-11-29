//! First run on the desktop: "What pulls you away?", the four Learn steps, Set up (sign-in, the
//! service, Workdays, the Cat's name) and Try it. Set-up steps already done are skipped, and
//! resuming skips finished steps.

use std::cell::RefCell;
use std::collections::BTreeSet;

use chrono::{DateTime, Utc};
use cloister_app_model::{
    distraction_list, Notice, Onboarding, OnboardingJournal, OnboardingMarker,
    OnboardingStep as Step, OpenerForm, Progress, Rules, Scene, SignInForm, Stage, StageState,
    WorkdaysForm, LEARN,
};
use cloister_core::{decide, distraction_ids_in_force, Command, Outcome, State};

fn nothing_done() -> Progress {
    Progress::default()
}

fn walk(mut o: Onboarding, p: &Progress) -> Vec<Step> {
    let mut seen = vec![o.step()];
    while let Some(step) = o.next(p) {
        seen.push(step);
    }
    seen
}

fn learned() -> BTreeSet<Step> {
    [
        Step::Opener,
        Step::Learn(0),
        Step::Learn(1),
        Step::Learn(2),
        Step::Learn(3),
    ]
    .into_iter()
    .collect()
}

#[test]
fn a_new_user_is_asked_what_pulls_them_away_then_learns_sets_up_and_tries_it() {
    assert_eq!(
        walk(Onboarding::new(), &nothing_done()),
        [
            Step::Opener,
            Step::Learn(0),
            Step::Learn(1),
            Step::Learn(2),
            Step::Learn(3),
            Step::SignIn,
            Step::Service,
            Step::Workdays,
            Step::CatName,
            Step::DayPlan,
        ]
    );
}

#[test]
fn every_step_belongs_to_a_stage() {
    let stages: Vec<_> = walk(Onboarding::new(), &nothing_done())
        .into_iter()
        .map(Step::stage)
        .collect();
    use Stage::*;
    assert_eq!(
        stages,
        [Learn, Learn, Learn, Learn, Learn, SetUp, SetUp, SetUp, SetUp, TryIt]
    );
    let labels: Vec<_> = Stage::ALL.iter().map(|s| s.label()).collect();
    assert_eq!(labels, ["Learn", "Set up", "Try it"]);
}

#[test]
fn the_stage_strip_shows_finished_current_and_ahead() {
    use StageState::*;
    let mut o = Onboarding::new();
    let p = nothing_done();
    assert_eq!(
        o.stages(),
        [
            (Stage::Learn, Current),
            (Stage::SetUp, Ahead),
            (Stage::TryIt, Ahead)
        ]
    );
    while o.step() != Step::Service {
        o.next(&p);
    }
    assert_eq!(
        o.stages(),
        [
            (Stage::Learn, Done),
            (Stage::SetUp, Current),
            (Stage::TryIt, Ahead)
        ]
    );
    while o.next(&p).is_some() {}
    assert_eq!(
        o.stages(),
        [
            (Stage::Learn, Done),
            (Stage::SetUp, Done),
            (Stage::TryIt, Current)
        ]
    );
}

#[test]
fn four_illustrated_learn_steps_replace_the_philosophy() {
    let scenes: Vec<_> = LEARN.iter().map(|s| s.scene).collect();
    assert_eq!(
        scenes,
        [
            Scene::SiteBlocked,
            Scene::SlotStartsItself,
            Scene::RitualClosesWorkTools,
            Scene::GardenGrows,
        ]
    );
    for step in LEARN {
        assert!(!step.title.is_empty() && !step.body.is_empty());
        assert!(!step.body.contains("Garth"), "the Garden, by its new name");
    }
}

#[test]
fn set_up_steps_already_done_are_skipped() {
    let p = Progress {
        signed_in: true,
        service_running: true,
        settings_set: true,
        ..nothing_done()
    };
    assert_eq!(
        walk(Onboarding::new(), &p),
        [
            Step::Opener,
            Step::Learn(0),
            Step::Learn(1),
            Step::Learn(2),
            Step::Learn(3),
            Step::CatName,
            Step::DayPlan
        ]
    );
}

#[test]
fn there_is_no_skip_past_the_learn_stage() {
    // Already set up, nothing finished: each Learn step still comes in turn.
    let p = Progress {
        signed_in: true,
        service_running: true,
        settings_set: true,
        ..nothing_done()
    };
    let mut o = Onboarding::new();
    assert_eq!(o.next(&p), Some(Step::Learn(0)));
    assert_eq!(o.next(&p), Some(Step::Learn(1)));
}

#[test]
fn resuming_skips_finished_steps() {
    let mut journal = OnboardingJournal::default();
    for step in [Step::Opener, Step::Learn(0), Step::Learn(1)] {
        journal.finish(step);
    }
    let p = Progress {
        finished: journal.finished.clone(),
        ..nothing_done()
    };
    let o = Onboarding::resume(&p);
    assert_eq!(o.step(), Step::Learn(2));
    assert_eq!(
        walk(o, &p),
        [
            Step::Learn(2),
            Step::Learn(3),
            Step::SignIn,
            Step::Service,
            Step::Workdays,
            Step::CatName,
            Step::DayPlan
        ]
    );
}

#[test]
fn resuming_after_learning_lands_on_the_first_set_up_step_not_done() {
    let p = Progress {
        signed_in: true,
        finished: learned(),
        ..nothing_done()
    };
    let mut o = Onboarding::resume(&p);
    assert_eq!(o.step(), Step::Service);
    assert_eq!(
        o.back(),
        Step::Learn(3),
        "finished steps are still behind Back"
    );
}

#[test]
fn a_finished_optional_step_is_not_asked_again() {
    let mut finished = learned();
    finished.insert(Step::CatName);
    let p = Progress {
        signed_in: true,
        service_running: true,
        settings_set: true,
        finished,
    };
    assert_eq!(Onboarding::resume(&p).step(), Step::DayPlan);
}

#[test]
fn a_fresh_walk_resumes_at_the_opener() {
    assert_eq!(Onboarding::resume(&nothing_done()).step(), Step::Opener);
}

#[test]
fn the_journal_is_kept_across_quitting() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Cloister/onboarding.json");
    assert_eq!(
        OnboardingJournal::load(&path),
        OnboardingJournal::default(),
        "nothing yet"
    );
    let mut journal = OnboardingJournal::default();
    journal.finish(Step::Opener);
    journal.finish(Step::Learn(0));
    let mut opener = OpenerForm::new();
    opener.toggle("social");
    journal.pulls = Some(opener.ticked().clone());
    journal.save(&path).unwrap();
    let loaded = OnboardingJournal::load(&path);
    assert_eq!(loaded, journal);
    assert_eq!(OpenerForm::from_journal(&loaded).ticked(), opener.ticked());

    std::fs::write(&path, b"not json").unwrap();
    assert_eq!(
        OnboardingJournal::load(&path),
        OnboardingJournal::default(),
        "an unreadable journal starts again"
    );
}

#[test]
fn back_goes_to_the_previous_step() {
    let mut o = Onboarding::new();
    let p = nothing_done();
    o.next(&p);
    o.next(&p);
    assert_eq!(o.back(), Step::Learn(0));
    assert_eq!(
        Onboarding::new().back(),
        Step::Opener,
        "nothing before the first"
    );
}

#[test]
fn the_opener_offers_the_five_distraction_lists_none_ticked() {
    let opener = OpenerForm::new();
    let titles: Vec<_> = opener
        .categories()
        .iter()
        .map(|c| c.title.clone())
        .collect();
    assert_eq!(titles, ["Social", "News", "Video", "Shopping", "Forums"]);
    assert!(opener.ticked().is_empty());
    assert!(!opener.can_continue(), "no skip: tick at least one");
}

#[test]
fn ticking_and_unticking() {
    let mut opener = OpenerForm::new();
    opener.toggle("video");
    assert!(opener.is_ticked("video"));
    assert!(opener.can_continue());
    assert_eq!(
        opener.switched_off_note(),
        Some("Unticked ones switch off tomorrow.")
    );
    opener.toggle("video");
    assert!(!opener.can_continue());
    opener.toggle("not-a-list");
    assert!(opener.ticked().is_empty(), "only Distraction Lists");
    for id in ["social", "news", "video", "shopping", "forums"] {
        opener.toggle(id);
    }
    assert_eq!(opener.switched_off_note(), None);
}

#[test]
fn the_opener_switches_ticked_lists_on_and_the_rest_off() {
    let mut opener = OpenerForm::new();
    opener.toggle("social");
    opener.toggle("video");
    let on = |id: &str| Command::OptInToBlocklist {
        blocklist: id.into(),
    };
    let off = |id: &str| Command::OptOutOfBlocklist {
        blocklist: id.into(),
    };
    assert_eq!(
        opener.commands(),
        [
            on("social"),
            off("news"),
            on("video"),
            off("shopping"),
            off("forums")
        ]
    );
}

/// The rules engine standing in for the account's backend.
struct Engine {
    state: RefCell<State>,
    now: DateTime<Utc>,
}

impl Rules for Engine {
    fn state(&self) -> Result<(State, DateTime<Utc>), Notice> {
        Ok((self.state.borrow().clone(), self.now))
    }

    fn send(&self, command: &Command) -> Result<Result<(), String>, Notice> {
        let decision = decide(&self.state.borrow(), command, self.now);
        match decision.outcome {
            Outcome::Accepted => {
                *self.state.borrow_mut() = decision.state;
                Ok(Ok(()))
            }
            Outcome::Rejected { reason } => Ok(Err(reason.code().to_string())),
        }
    }
}

#[test]
fn the_openers_answers_set_the_distraction_lists() {
    let now: DateTime<Utc> = "2026-11-30T10:00:00Z".parse().unwrap();
    let engine = Engine {
        state: RefCell::new(State::default()),
        now,
    };
    let mut opener = OpenerForm::new();
    opener.toggle("social");
    opener.toggle("video");
    opener.apply(&engine).unwrap();
    let state = engine.state.borrow().clone();
    let tomorrow = now + chrono::Duration::days(1);
    assert_eq!(
        distraction_ids_in_force(&state, tomorrow),
        ["social", "video"].map(String::from).into_iter().collect()
    );
    assert_eq!(
        distraction_ids_in_force(&state, now).len(),
        5,
        "switching off waits until tomorrow"
    );
}

#[test]
fn answering_again_switches_a_list_back_on() {
    let now: DateTime<Utc> = "2026-11-30T10:00:00Z".parse().unwrap();
    let engine = Engine {
        state: RefCell::new(State::default()),
        now,
    };
    let mut opener = OpenerForm::new();
    opener.toggle("social");
    opener.apply(&engine).unwrap();
    opener.toggle("news");
    opener.apply(&engine).unwrap();
    let tomorrow = now + chrono::Duration::days(1);
    assert_eq!(
        distraction_ids_in_force(&engine.state.borrow(), tomorrow),
        ["news", "social"].map(String::from).into_iter().collect()
    );
}

#[test]
fn an_answer_that_cant_be_sent_is_a_calm_notice() {
    struct Offline;
    impl Rules for Offline {
        fn state(&self) -> Result<(State, DateTime<Utc>), Notice> {
            Err(Notice::unreachable())
        }
        fn send(&self, _: &Command) -> Result<Result<(), String>, Notice> {
            Err(Notice::what_is_so("Offline."))
        }
    }
    let mut opener = OpenerForm::new();
    opener.toggle("news");
    assert_eq!(opener.apply(&Offline).unwrap_err().text, "Offline.");
}

#[test]
fn the_blocked_site_scene_shows_one_of_your_ticked_sites() {
    let mut opener = OpenerForm::new();
    opener.toggle("video");
    let video = &distraction_list()[2];
    assert!(video.examples.contains(&opener.example_site()));
}

#[test]
fn workdays_default_to_monday_to_friday_nine_to_five() {
    let form = WorkdaysForm::new("Europe/Amsterdam");
    assert_eq!(
        form.command(),
        Ok(Command::ChangeSettings {
            workdays: vec![1, 2, 3, 4, 5],
            workday_start: "09:00".into(),
            shutdown_time: "17:00".into(),
            time_zone: Some("Europe/Amsterdam".into()),
        })
    );
    assert_eq!(
        form.summary(),
        "Mon to Fri, 09:00 to 17:00. Evening Lockdown starts at 17:00."
    );
}

#[test]
fn workdays_can_be_chosen_and_times_typed() {
    let mut form = WorkdaysForm::new("UTC");
    form.toggle(5);
    form.toggle(6);
    form.workday_start = "8:30".into();
    form.shutdown_time = "16:15".into();
    let Ok(Command::ChangeSettings {
        workdays,
        workday_start,
        shutdown_time,
        ..
    }) = form.command()
    else {
        panic!("{:?}", form.command());
    };
    assert_eq!(workdays, [1, 2, 3, 4, 6]);
    assert_eq!(workday_start, "08:30");
    assert_eq!(shutdown_time, "16:15");
    assert_eq!(
        form.summary(),
        "Mon, Tue, Wed, Thu, Sat, 08:30 to 16:15. Evening Lockdown starts at 16:15."
    );
}

#[test]
fn impossible_settings_get_a_calm_notice() {
    let mut form = WorkdaysForm::new("UTC");
    form.shutdown_time = "25:00".into();
    assert_eq!(
        form.command().unwrap_err().text,
        "Times are written like 09:00 or 17:30."
    );
    form.shutdown_time = "08:00".into();
    assert_eq!(
        form.command().unwrap_err().text,
        "Shutdown Time comes after Workday Start."
    );
    form.shutdown_time = "17:00".into();
    for day in 1..=5 {
        form.toggle(day);
    }
    assert_eq!(
        form.command().unwrap_err().text,
        "Choose at least one Workday."
    );
}

#[test]
fn the_distraction_list_has_examples() {
    let list = distraction_list();
    let titles: Vec<_> = list.iter().map(|c| c.title.as_str()).collect();
    assert_eq!(titles, ["Social", "News", "Video", "Shopping", "Forums"]);
    let video = &list[2];
    assert!(
        video.examples.iter().any(|d| d == "youtube.com"),
        "{:?}",
        video.examples
    );
    assert!(video.examples.len() <= 4);
}

#[test]
fn sign_in_needs_an_email_then_a_six_digit_code() {
    let mut form = SignInForm::default();
    assert!(!form.can_send());
    form.email = " ana@example.com ".into();
    assert!(form.can_send());
    assert_eq!(form.email(), "ana@example.com");
    form.code = "12 34".into();
    assert!(!form.can_verify());
    form.code = "123456".into();
    assert!(form.can_verify());
}

#[test]
fn onboarding_is_shown_once() {
    let dir = tempfile::tempdir().unwrap();
    let marker = OnboardingMarker::new(dir.path().join("Cloister/onboarded"));
    assert!(!marker.is_done());
    marker.mark_done().unwrap();
    assert!(marker.is_done());
}
