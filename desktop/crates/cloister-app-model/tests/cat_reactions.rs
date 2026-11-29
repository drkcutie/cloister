//! The Cat's small motion and reactions (#51, ADR 0006): which reaction each event plays, that
//! it stays asleep through a Deep Session, never reacts to a Fell Off day or a Breach, and holds
//! a still pose under reduce-motion.

use std::time::{Duration, Instant};

use cloister_app_model::{
    cat_reaction, idle_motion, CatArt, CatCompanion, CatEvent, CatMoment, CatReaction, Glance,
    IdleMotion, CAT_REACTION_HOLD,
};

const CALM: CatMoment = CatMoment {
    deep_session: false,
    reduce_motion: false,
};
const DEEP: CatMoment = CatMoment {
    deep_session: true,
    reduce_motion: false,
};
const STILL: CatMoment = CatMoment {
    deep_session: false,
    reduce_motion: true,
};

const EVENTS: [CatEvent; 8] = [
    CatEvent::Idle,
    CatEvent::HoverMainButton(Glance::Left),
    CatEvent::HoverMainButton(Glance::Right),
    CatEvent::BeginPressed,
    CatEvent::DeepSessionEnded,
    CatEvent::ShutdownComplete,
    CatEvent::FellOff,
    CatEvent::Breach,
];

#[test]
fn every_event_maps_to_its_reaction() {
    let cases = [
        (CatEvent::Idle, CatReaction::Idle),
        (
            CatEvent::HoverMainButton(Glance::Right),
            CatReaction::PerkUp(Glance::Right),
        ),
        (
            CatEvent::HoverMainButton(Glance::Left),
            CatReaction::PerkUp(Glance::Left),
        ),
        (CatEvent::BeginPressed, CatReaction::SettleToSleep),
        (CatEvent::DeepSessionEnded, CatReaction::WakeAndStretch),
        (CatEvent::ShutdownComplete, CatReaction::CurlUp),
    ];
    for (event, reaction) in cases {
        assert_eq!(cat_reaction(event, CALM), reaction, "{event:?}");
    }
}

#[test]
fn a_fell_off_day_or_a_breach_gets_no_reaction_at_all() {
    for moment in [CALM, DEEP, STILL] {
        assert_eq!(cat_reaction(CatEvent::FellOff, moment), CatReaction::None);
        assert_eq!(cat_reaction(CatEvent::Breach, moment), CatReaction::None);
    }
    // Nor does the Cat on screen change.
    let now = Instant::now();
    let mut cat = CatCompanion::new(CatArt::Idle);
    let before = cat.frame(CALM, now);
    assert!(!cat.react(CatEvent::FellOff, CALM, now));
    assert!(!cat.react(CatEvent::Breach, CALM, now));
    assert_eq!(cat.frame(CALM, now), before);
}

#[test]
fn during_a_deep_session_it_stays_asleep_and_reacts_to_nothing() {
    for event in EVENTS {
        assert_eq!(cat_reaction(event, DEEP), CatReaction::None, "{event:?}");
    }
    let now = Instant::now();
    let mut cat = CatCompanion::new(CatArt::Idle);
    for event in EVENTS {
        cat.react(event, DEEP, now);
        let frame = cat.frame(DEEP, now);
        assert_eq!(frame.art, CatArt::AsleepInCorner, "{event:?}");
        assert_eq!(frame.perked, None);
        assert_eq!(
            frame.idle,
            IdleMotion::BREATHING,
            "asleep: it only breathes"
        );
    }
}

#[test]
fn begin_settles_it_to_sleep_and_the_settling_finishes_once_the_session_runs() {
    let now = Instant::now();
    let mut cat = CatCompanion::new(CatArt::Idle);
    assert!(cat.react(CatEvent::BeginPressed, CALM, now));
    let frame = cat.frame(DEEP, now + Duration::from_millis(100));
    assert_eq!(frame.art, CatArt::AsleepInCorner);
    let tween = frame.tween.expect("it lies down");
    assert_eq!(tween.reaction, CatReaction::SettleToSleep);
    assert_eq!(tween.from, CatArt::Idle);
    assert_eq!(tween.started, now);
}

#[test]
fn hovering_a_main_button_perks_it_up_toward_the_button_until_the_pointer_leaves() {
    let now = Instant::now();
    let mut cat = CatCompanion::new(CatArt::Calm);
    cat.react(CatEvent::HoverMainButton(Glance::Right), CALM, now);
    let frame = cat.frame(CALM, now);
    assert_eq!(frame.perked, Some(Glance::Right));
    assert_eq!(
        frame.perked_since,
        Some(now),
        "it eases in from when the pointer arrived"
    );
    // Staying over the button doesn't start it again.
    cat.react(
        CatEvent::HoverMainButton(Glance::Right),
        CALM,
        now + Duration::from_secs(1),
    );
    assert_eq!(cat.frame(CALM, now).perked_since, Some(now));
    assert_eq!(frame.art, CatArt::Calm, "it perks up in its own pose");
    cat.react(CatEvent::Idle, CALM, now);
    assert_eq!(cat.frame(CALM, now).perked, None);
}

#[test]
fn a_sleeping_or_away_cat_is_not_disturbed_by_a_hover() {
    let now = Instant::now();
    for resting in [CatArt::Asleep, CatArt::CurledUp, CatArt::Away] {
        let mut cat = CatCompanion::new(resting);
        cat.react(CatEvent::HoverMainButton(Glance::Right), CALM, now);
        assert_eq!(cat.frame(CALM, now).perked, None, "{resting:?}");
    }
}

#[test]
fn when_a_deep_session_ends_it_wakes_and_stretches_then_settles_back() {
    let now = Instant::now();
    let mut cat = CatCompanion::new(CatArt::Idle);
    cat.react(CatEvent::BeginPressed, CALM, now);
    let ended = now + Duration::from_secs(3600);
    cat.react(CatEvent::DeepSessionEnded, CALM, ended);
    let frame = cat.frame(CALM, ended);
    assert_eq!(frame.art, CatArt::Waking);
    let tween = frame.tween.expect("it stretches");
    assert_eq!(tween.reaction, CatReaction::WakeAndStretch);
    assert_eq!(tween.from, CatArt::AsleepInCorner);
    // A while later it is back in its resting pose, gliding there from waking.
    let later = ended + CAT_REACTION_HOLD;
    let frame = cat.frame(CALM, later);
    assert_eq!(frame.art, CatArt::Idle);
    let tween = frame.tween.expect("it settles back");
    assert_eq!(tween.from, CatArt::Waking);
    assert_eq!(tween.started, later);
}

#[test]
fn shutdown_complete_curls_it_up_and_it_stays_curled() {
    let now = Instant::now();
    let mut cat = CatCompanion::new(CatArt::Idle);
    cat.react(CatEvent::ShutdownComplete, CALM, now);
    let much_later = now + CAT_REACTION_HOLD * 10;
    assert_eq!(cat.frame(CALM, much_later).art, CatArt::CurledUp);
    // A new resting pose from the backend doesn't undo it.
    cat.set_resting(CatArt::Calm);
    assert_eq!(cat.frame(CALM, much_later).art, CatArt::CurledUp);
}

#[test]
fn its_resting_pose_follows_the_backend_until_it_reacts() {
    let now = Instant::now();
    let mut cat = CatCompanion::new(CatArt::Idle);
    cat.set_resting(CatArt::Away);
    assert_eq!(cat.frame(CALM, now).art, CatArt::Away);
    assert_eq!(cat.frame(CALM, now).tween, None);
}

#[test]
fn under_reduce_motion_it_holds_a_still_pose() {
    for art in [
        CatArt::Idle,
        CatArt::Calm,
        CatArt::AsleepInCorner,
        CatArt::Waking,
        CatArt::CurledUp,
    ] {
        assert_eq!(idle_motion(art, STILL), IdleMotion::STILL, "{art:?}");
    }
    // A hover doesn't move it.
    assert_eq!(
        cat_reaction(CatEvent::HoverMainButton(Glance::Right), STILL),
        CatReaction::None
    );
    // The day's moments still show their pose, but without a tween.
    let now = Instant::now();
    let mut cat = CatCompanion::new(CatArt::Idle);
    cat.react(CatEvent::ShutdownComplete, STILL, now);
    let frame = cat.frame(STILL, now);
    assert_eq!(frame.art, CatArt::CurledUp);
    assert_eq!(frame.tween, None);
    assert_eq!(frame.perked, None);
    assert_eq!(frame.idle, IdleMotion::STILL);
    // Turned on mid-reaction: the tween stops at once.
    let mut cat = CatCompanion::new(CatArt::Idle);
    cat.react(CatEvent::DeepSessionEnded, CALM, now);
    cat.react(CatEvent::HoverMainButton(Glance::Right), CALM, now);
    let frame = cat.frame(STILL, now);
    assert_eq!(
        (frame.art, frame.tween, frame.perked),
        (CatArt::Waking, None, None)
    );
}

#[test]
fn awake_it_breathes_blinks_and_flicks_its_tail_asleep_it_only_breathes() {
    for art in [CatArt::Idle, CatArt::Calm, CatArt::Belled, CatArt::Waking] {
        assert_eq!(idle_motion(art, CALM), IdleMotion::ALIVE, "{art:?}");
    }
    for art in [CatArt::Asleep, CatArt::AsleepInCorner, CatArt::CurledUp] {
        assert_eq!(idle_motion(art, CALM), IdleMotion::BREATHING, "{art:?}");
    }
    assert_eq!(idle_motion(CatArt::Away, CALM), IdleMotion::STILL);
}

#[test]
fn a_reacted_cat_is_described_by_the_pose_it_is_in_now() {
    let cat = cloister_sync::Cat {
        name: Some("Pumpkin".into()),
        pose: cloister_sync::Pose::Idle,
    };
    let view = cloister_app_model::posed_cat_view(&cat, CatArt::CurledUp);
    assert_eq!(view.description, "Pumpkin curls up for the night.");
    assert_eq!(view.art, CatArt::CurledUp);
}
