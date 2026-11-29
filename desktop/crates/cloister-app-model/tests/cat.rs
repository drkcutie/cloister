//! Your Cat (ADR 0006): its pose on each screen, and naming it, with a fake account standing in
//! for the signed-in Device.

use std::cell::RefCell;

use cloister_app_model::{cat_view, CatAccount, CatArt, CatNameForm, CatScene, NoticeKind};
use cloister_sync::{Cat, CatPose};

fn cat(name: Option<&str>, pose: CatPose) -> Cat {
    Cat {
        name: name.map(str::to_string),
        pose,
    }
}

#[test]
fn the_cat_sleeps_through_a_deep_session_wakes_at_its_end_and_curls_up_at_shutdown() {
    // Whatever the backend says, each of these screens has its own pose.
    for pose in [CatPose::Deep, CatPose::Idle, CatPose::Away] {
        let c = cat(None, pose);
        let session = cat_view(CatScene::DeepSession, &c);
        assert_eq!(session.art, CatArt::AsleepInCorner);
        assert!(session.art.breathing(), "a slow breathing loop");
        assert_eq!(cat_view(CatScene::Ended, &c).art, CatArt::Waking);
        assert_eq!(cat_view(CatScene::Kiosk, &c).art, CatArt::CurledUp);
    }
}

#[test]
fn in_the_garth_the_cat_takes_the_pose_the_backend_worked_out() {
    let cases = [
        (CatPose::Deep, CatArt::AsleepInCorner),
        (CatPose::Asleep, CatArt::Asleep),
        (CatPose::Calm, CatArt::Calm),
        (CatPose::Away, CatArt::Away),
        (CatPose::Idle, CatArt::Idle),
    ];
    for (pose, art) in cases {
        assert_eq!(
            cat_view(CatScene::Garth, &cat(None, pose)).art,
            art,
            "{pose:?}"
        );
    }
}

#[test]
fn after_a_fell_off_day_the_cat_is_simply_away_with_nothing_negative_said() {
    let away = cat_view(CatScene::Garth, &cat(Some("Pumpkin"), CatPose::Away));
    assert_eq!(away.art.key(), "away");
    assert_eq!(away.description, "Pumpkin is out exploring.");
    for scene in [
        CatScene::DeepSession,
        CatScene::Ended,
        CatScene::Garth,
        CatScene::Kiosk,
    ] {
        for pose in [
            CatPose::Deep,
            CatPose::Asleep,
            CatPose::Calm,
            CatPose::Away,
            CatPose::Idle,
        ] {
            let view = cat_view(scene, &cat(None, pose));
            for word in ["sad", "disappointed", "hurt", "fell", "miss", "fail"] {
                assert!(
                    !view.description.to_lowercase().contains(word)
                        && !view.art.key().contains(word),
                    "{scene:?} {pose:?}: {}",
                    view.description
                );
            }
        }
    }
}

#[test]
fn an_unnamed_cat_is_your_cat() {
    let view = cat_view(CatScene::DeepSession, &cat(None, CatPose::Deep));
    assert_eq!(view.name, "Your Cat");
    assert_eq!(view.description, "Your Cat is asleep in the corner.");
    let named = cat_view(CatScene::Ended, &cat(Some("Pumpkin"), CatPose::Idle));
    assert_eq!(named.name, "Pumpkin");
    assert_eq!(named.description, "Pumpkin wakes and comes over.");
}

/// The account: records the names it was sent and answers as told.
struct Fake {
    sent: RefCell<Vec<Option<String>>>,
    answer: RefCell<Result<Option<String>, String>>,
}

impl Fake {
    fn new() -> Self {
        Fake {
            sent: RefCell::new(vec![]),
            answer: RefCell::new(Ok(None)),
        }
    }
}

impl CatAccount for Fake {
    fn set_cat_name(&self, name: Option<&str>) -> Result<Option<String>, String> {
        self.sent.borrow_mut().push(name.map(str::to_string));
        self.answer.borrow().clone()
    }
}

#[test]
fn naming_the_cat_sends_the_trimmed_name_to_the_account() {
    let account = Fake::new();
    let mut form = CatNameForm::open(&Cat::default());
    assert_eq!(form.name, "");
    form.name = "  Pumpkin ".into();
    let notice = form.save(&account);
    assert_eq!(notice.kind, NoticeKind::Recorded);
    assert_eq!(notice.text, "Your Cat is called Pumpkin.");
    assert_eq!(*account.sent.borrow(), [Some("Pumpkin".to_string())]);
}

#[test]
fn a_name_can_be_cleared_and_an_unchanged_name_sends_nothing() {
    let account = Fake::new();
    let mut form = CatNameForm::open(&cat(Some("Pumpkin"), CatPose::Idle));
    assert_eq!(form.name, "Pumpkin");
    assert!(!form.is_changed());
    form.name = "   ".into();
    assert!(form.is_changed());
    assert_eq!(form.save(&account).text, "Your Cat has no name for now.");
    assert_eq!(*account.sent.borrow(), [None]);
}

#[test]
fn a_name_over_forty_characters_is_not_sent() {
    let account = Fake::new();
    let mut form = CatNameForm::open(&Cat::default());
    form.name = "x".repeat(41);
    let notice = form.save(&account);
    assert_eq!(notice.kind, NoticeKind::WhatIsSo);
    assert_eq!(notice.text, "A Cat's name is at most 40 characters.");
    assert!(account.sent.borrow().is_empty());
}

#[test]
fn offline_the_name_stays_as_it_was_with_a_calm_notice() {
    let account = Fake::new();
    *account.answer.borrow_mut() = Err("offline".into());
    let mut form = CatNameForm::open(&Cat::default());
    form.name = "Pumpkin".into();
    let notice = form.save(&account);
    assert_eq!(notice.kind, NoticeKind::WhatIsSo);
    assert_eq!(
        notice.text,
        "The backend can't be reached. Your Cat's name stays as it was."
    );
}
