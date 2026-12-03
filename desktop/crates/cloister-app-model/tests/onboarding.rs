//! First run on the desktop: "What pulls you away?", the four Learn steps, Set up (sign-in, the
//! service, Workdays, the Cat's name) and Try it. Set-up steps already done are skipped, and
//! resuming skips finished steps.

use std::cell::RefCell;
use std::collections::BTreeSet;

use chrono::{DateTime, Utc};
use cloister_app_model::{
    distraction_list, Notice, Onboarding, OnboardingJournal, OnboardingMarker,
    OnboardingStep as Step, OpenerForm, Progress, Rules, Scene, ServiceStatus, ServiceWatch,
    SignInForm, Stage, StageState, WorkdaysForm, LEARN,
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
            Step::TryIt,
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
            Step::TryIt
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
            Step::TryIt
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
        ..nothing_done()
    };
    assert_eq!(Onboarding::resume(&p).step(), Step::TryIt);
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
fn answers_that_couldnt_be_sent_wait_in_the_journal_and_go_once_the_account_is_reachable() {
    struct Offline;
    impl Rules for Offline {
        fn state(&self) -> Result<(State, DateTime<Utc>), Notice> {
            Err(Notice::unreachable())
        }
        fn send(&self, _: &Command) -> Result<Result<(), String>, Notice> {
            Err(Notice::unreachable())
        }
    }
    let mut journal = OnboardingJournal {
        pulls: Some(["video".to_string()].into()),
        ..OnboardingJournal::default()
    };
    // Onboarding finished offline: the window closes, the answers stay in the journal.
    assert!(journal.has_pending_pulls());
    assert!(journal.send_pulls(&Offline).is_err());
    assert!(journal.has_pending_pulls());

    // The main window, signed in, tries again.
    let now: DateTime<Utc> = "2026-11-30T10:00:00Z".parse().unwrap();
    let engine = Engine {
        state: RefCell::new(State::default()),
        now,
    };
    assert_eq!(journal.send_pulls(&engine), Ok(true), "sent now: save it");
    assert!(!journal.has_pending_pulls());
    let tomorrow = now + chrono::Duration::days(1);
    assert_eq!(
        distraction_ids_in_force(&engine.state.borrow(), tomorrow),
        ["video".to_string()].into_iter().collect()
    );
    assert_eq!(journal.send_pulls(&Offline), Ok(false), "sent once only");
}

#[test]
fn with_no_answers_there_is_nothing_to_send() {
    assert!(!OnboardingJournal::default().has_pending_pulls());
    struct Unused;
    impl Rules for Unused {
        fn state(&self) -> Result<(State, DateTime<Utc>), Notice> {
            panic!("not asked")
        }
        fn send(&self, _: &Command) -> Result<Result<(), String>, Notice> {
            panic!("nothing to send")
        }
    }
    assert_eq!(OnboardingJournal::default().send_pulls(&Unused), Ok(false));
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
        "Mon to Fri, 9:00 AM to 5:00 PM. Evening Lockdown starts at 5:00 PM."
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
        "Mon, Tue, Wed, Thu, Sat, 8:30 AM to 4:15 PM. Evening Lockdown starts at 4:15 PM."
    );
}

#[test]
fn the_workdays_mirror_reads_the_times_as_typed() {
    let mut form = WorkdaysForm::new("UTC");
    assert_eq!(form.times(), Some((9 * 60, 17 * 60)));
    form.workday_start = "8:30".into();
    assert_eq!(form.times(), Some((8 * 60 + 30, 17 * 60)));
    form.shutdown_time = "17:".into();
    assert_eq!(form.times(), None, "half typed: nothing to draw");
    form.shutdown_time = "07:00".into();
    assert_eq!(form.times(), None, "Shutdown Time before Workday Start");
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

// Set up (#53): Sign-in, the Service, Workdays, your Cat. The Service ticks itself.

fn at(step: Step) -> Onboarding {
    let mut o = Onboarding::new();
    while o.step() != step {
        o.next(&nothing_done()).expect("step is in the walk");
    }
    o
}

#[test]
fn set_up_comes_in_order_sign_in_service_workdays_cat() {
    let set_up: Vec<_> = walk(Onboarding::new(), &nothing_done())
        .into_iter()
        .filter(|s| s.stage() == Stage::SetUp)
        .collect();
    assert_eq!(
        set_up,
        [Step::SignIn, Step::Service, Step::Workdays, Step::CatName]
    );
    let numbers: Vec<_> = set_up.iter().map(|s| s.number()).collect();
    assert_eq!(
        numbers,
        [Some((1, 4)), Some((2, 4)), Some((3, 4)), Some((4, 4))]
    );
    assert_eq!(Step::Learn(0).number(), Some((1, 4)));
    assert_eq!(Step::Opener.number(), None, "the opener is a question");
}

#[test]
fn the_service_step_cant_be_passed_until_the_service_runs() {
    let o = at(Step::Service);
    assert!(!o.can_continue(&nothing_done()), "no skip, no \"not now\"");
    let running = Progress {
        service_running: true,
        ..nothing_done()
    };
    assert!(o.can_continue(&running));
}

#[test]
fn sign_in_cant_be_passed_without_signing_in() {
    let o = at(Step::SignIn);
    assert!(!o.can_continue(&nothing_done()));
    let signed_in = Progress {
        signed_in: true,
        ..nothing_done()
    };
    assert!(o.can_continue(&signed_in));
    let no_backend = Progress {
        no_backend: true,
        ..nothing_done()
    };
    assert!(
        o.can_continue(&no_backend),
        "a build with nothing to sign in to goes on"
    );
}

#[test]
fn the_cat_name_stays_optional() {
    assert!(at(Step::CatName).can_continue(&nothing_done()));
    assert!(at(Step::Workdays).can_continue(&nothing_done()));
}

#[test]
fn the_service_step_advances_by_itself_once_the_service_runs() {
    let mut o = at(Step::Service);
    assert_eq!(o.advance_when_done(&nothing_done()), None, "still waiting");
    assert_eq!(o.step(), Step::Service);
    let running = Progress {
        service_running: true,
        ..nothing_done()
    };
    assert_eq!(o.advance_when_done(&running), Some(Step::Workdays));
    assert_eq!(o.back(), Step::Service, "Back shows the ✓ again");
}

#[test]
fn only_the_service_and_sign_in_tick_themselves() {
    let all_done = Progress {
        signed_in: true,
        service_running: true,
        settings_set: true,
        ..nothing_done()
    };
    assert_eq!(
        at(Step::Workdays).advance_when_done(&all_done),
        None,
        "Workdays waits for Continue"
    );
    assert_eq!(at(Step::Learn(1)).advance_when_done(&all_done), None);
    assert_eq!(
        at(Step::SignIn).advance_when_done(&all_done),
        Some(Step::CatName),
        "past every set-up step already done"
    );
}

#[test]
fn the_service_is_watched_and_ticks_the_moment_it_runs() {
    let mut watch = ServiceWatch::new(false);
    assert_eq!(watch.status(), ServiceStatus::Waiting);
    assert!(watch.can_install());
    assert!(!watch.seen(false));
    assert!(watch.seen(true), "ticks the moment it answers");
    assert_eq!(watch.status(), ServiceStatus::Running);
    assert!(!watch.seen(true), "once");
    assert!(!watch.can_install());
    assert!(ServiceWatch::EVERY <= std::time::Duration::from_secs(1));
}

#[test]
fn installing_shows_and_a_refusal_is_a_calm_notice_while_watching_goes_on() {
    let mut watch = ServiceWatch::new(false);
    watch.installing();
    assert_eq!(watch.status(), ServiceStatus::Installing);
    assert!(!watch.can_install());
    let notice = watch.install_ended(false).expect("refused");
    assert!(
        notice.text.contains("administrator prompt"),
        "{}",
        notice.text
    );
    assert!(!notice.text.to_lowercase().contains("check again"));
    assert_eq!(watch.status(), ServiceStatus::Waiting);
    assert!(watch.can_install(), "try again");

    watch.installing();
    assert_eq!(watch.install_ended(true), None, "installed: keep watching");
    assert_eq!(watch.status(), ServiceStatus::Waiting);
    assert!(watch.seen(true));
}

#[test]
fn a_service_already_running_is_running_from_the_start() {
    let mut watch = ServiceWatch::new(true);
    assert_eq!(watch.status(), ServiceStatus::Running);
    assert!(!watch.seen(true), "nothing new to tick");
    assert_eq!(watch.install_ended(false), None);
}
