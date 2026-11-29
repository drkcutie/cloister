//! Celebrations (ADR 0006): which one, if any, is owed now, from the moment on screen, the
//! backend's Garden (a fake: a plain value) and this Device's record of what it already
//! celebrated (a file, as on a real Device).

use std::path::PathBuf;

use chrono::{DateTime, NaiveDate, Utc};
use cloister_app_model::{CelebrationKind, Celebrations, Moment, Motion};
use cloister_sync::{Cat, Garden, GardenPiece, Milestone};

fn t(s: &str) -> DateTime<Utc> {
    s.parse().unwrap()
}

fn date(s: &str) -> NaiveDate {
    s.parse().unwrap()
}

fn piece(id: &str, earned_at: &str) -> GardenPiece {
    GardenPiece {
        id: id.into(),
        earned_at: t(earned_at),
    }
}

fn garden(pieces: &[(&str, &str)]) -> Garden {
    Garden {
        deep_minutes: 60 * pieces.len() as u32,
        pieces: pieces.iter().map(|(id, at)| piece(id, at)).collect(),
        ..Garden::default()
    }
}

/// This Device's record of what it celebrated, in a fresh directory.
struct DeviceDir(tempfile::TempDir);

impl DeviceDir {
    fn new() -> Self {
        DeviceDir(tempfile::tempdir().unwrap())
    }
    fn path(&self) -> PathBuf {
        self.0.path().join("celebrated.json")
    }
    /// The app opening on this Device.
    fn open(&self) -> Celebrations {
        Celebrations::open(self.path())
    }
}

fn idle() -> Moment {
    Moment::default()
}

const FIRST: (&str, &str) = ("flagstone_1", "2026-01-05T10:00:00Z");
const SECOND: (&str, &str) = ("herb_bed_1", "2026-01-06T10:00:00Z");

#[test]
fn a_new_piece_from_a_deep_session_settles_once_on_this_device() {
    let device = DeviceDir::new();
    let mut celebrations = device.open();
    assert_eq!(celebrations.owed(&idle(), &garden(&[FIRST])), None);

    let owed = celebrations
        .owed(&idle(), &garden(&[FIRST, SECOND]))
        .expect("the new piece is owed");
    assert_eq!(owed.kind, CelebrationKind::DeepSessionEnded);
    let ids: Vec<_> = owed.pieces.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["herb_bed_1"]);

    celebrations.played(&owed);
    assert_eq!(celebrations.owed(&idle(), &garden(&[FIRST, SECOND])), None);
    // Reopening the app doesn't play it again.
    assert_eq!(device.open().owed(&idle(), &garden(&[FIRST, SECOND])), None);
}

#[test]
fn nothing_plays_while_a_block_is_running() {
    let device = DeviceDir::new();
    let mut celebrations = device.open();
    celebrations.owed(&idle(), &garden(&[FIRST]));
    let running = Moment {
        block_running: true,
        ..idle()
    };
    // A piece earned on another Device mid-Block waits for the Block to end.
    assert_eq!(celebrations.owed(&running, &garden(&[FIRST, SECOND])), None);
    let after = celebrations.owed(&idle(), &garden(&[FIRST, SECOND]));
    assert_eq!(
        after.map(|c| c.kind),
        Some(CelebrationKind::DeepSessionEnded)
    );
}

fn block(id: &str, starts_at: &str, ends_at: &str) -> cloister_core::Block {
    cloister_core::Block {
        id: id.into(),
        starts_at: t(starts_at),
        ends_at: t(ends_at),
        blocklists: vec!["social".into()],
        deep: true,
        intent: None,
        depth_rating: None,
        extra_domains: vec![],
        extra_apps: vec![],
        quit_social: false,
    }
}

#[test]
fn the_moment_holds_celebrations_back_while_a_block_of_this_devices_state_runs() {
    // The ritual kiosk reads the moment from the state, not from a screen: a Block started
    // before Shutdown Time may still run while the ritual is due.
    let mut state = cloister_core::State {
        blocks: vec![block("b1", "2026-01-05T16:30:00Z", "2026-01-05T17:30:00Z")],
        ..Default::default()
    };
    let during = Moment::in_state(&state, t("2026-01-05T17:10:00Z"));
    assert!(during.block_running);

    let device = DeviceDir::new();
    let mut celebrations = device.open();
    celebrations.owed(&idle(), &garden(&[FIRST]));
    let lamps = Moment {
        ritual_completed: Some(date("2026-01-05")),
        ..during
    };
    assert_eq!(celebrations.owed(&lamps, &garden(&[FIRST, SECOND])), None);

    // Once it has ended, the Depth Rating still comes first; then what was owed plays.
    let ended = Moment::in_state(&state, t("2026-01-05T17:40:00Z"));
    assert!(!ended.block_running && ended.rating_pending);
    state.blocks[0].depth_rating = Some(4);
    let rated = Moment::in_state(&state, t("2026-01-05T17:40:00Z"));
    assert_eq!(rated, Moment::default());
    assert!(celebrations
        .owed(&rated, &garden(&[FIRST, SECOND]))
        .is_some());

    // The 30-day Quit-Social Block doesn't hold celebrations back, as the Today screen
    // doesn't show it as a running Block.
    let mut quit = block("q", "2026-01-01T00:00:00Z", "2026-01-31T00:00:00Z");
    quit.quit_social = true;
    quit.deep = false;
    state.blocks = vec![quit];
    assert!(!Moment::in_state(&state, t("2026-01-05T17:10:00Z")).block_running);
}

#[test]
fn the_deep_session_celebration_never_skips_the_depth_rating() {
    let device = DeviceDir::new();
    let mut celebrations = device.open();
    celebrations.owed(&idle(), &garden(&[FIRST]));
    let rating = Moment {
        rating_pending: true,
        ..idle()
    };
    assert_eq!(celebrations.owed(&rating, &garden(&[FIRST, SECOND])), None);
    assert!(celebrations
        .owed(&idle(), &garden(&[FIRST, SECOND]))
        .is_some());
}

#[test]
fn a_piece_grown_on_another_device_plays_the_next_time_this_one_opens() {
    let (laptop, desktop) = (DeviceDir::new(), DeviceDir::new());
    laptop.open().owed(&idle(), &garden(&[FIRST]));
    desktop.open().owed(&idle(), &garden(&[FIRST]));

    // The Deep Session ends on the laptop, which celebrates it there.
    let mut on_laptop = laptop.open();
    let played = on_laptop.owed(&idle(), &garden(&[FIRST, SECOND])).unwrap();
    on_laptop.played(&played);

    // The desktop opens later: still owed there, once.
    let mut on_desktop = desktop.open();
    let owed = on_desktop.owed(&idle(), &garden(&[FIRST, SECOND])).unwrap();
    assert_eq!(owed.kind, CelebrationKind::DeepSessionEnded);
    assert_eq!(owed.pieces[0].id, "herb_bed_1");
    on_desktop.played(&owed);
    assert_eq!(
        desktop.open().owed(&idle(), &garden(&[FIRST, SECOND])),
        None
    );
}

#[test]
fn the_ritual_kiosk_and_the_main_window_share_this_devices_record() {
    let device = DeviceDir::new();
    device.open().owed(&idle(), &garden(&[FIRST]));
    let (mut main_window, mut kiosk) = (device.open(), device.open());
    let lamps = kiosk
        .owed(&shutdown("2026-01-05"), &garden(&[FIRST]))
        .unwrap();
    kiosk.played(&lamps);
    // The main window, open all along, doesn't play it a second time.
    assert_eq!(
        main_window.owed(&shutdown("2026-01-05"), &garden(&[FIRST])),
        None
    );
}

#[test]
fn a_device_first_opening_on_a_grown_garden_does_not_replay_it() {
    let device = DeviceDir::new();
    assert_eq!(device.open().owed(&idle(), &garden(&[FIRST, SECOND])), None);
    assert_eq!(device.open().owed(&idle(), &garden(&[FIRST, SECOND])), None);
}

#[test]
fn a_late_synced_offline_session_is_still_celebrated_though_earned_earlier() {
    let device = DeviceDir::new();
    let mut celebrations = device.open();
    celebrations.owed(&idle(), &garden(&[("flagstone_1", "2026-01-07T10:00:00Z")]));
    // An offline Deep Session from the day before syncs: the Garden is worked out again, and
    // the new piece's earn time is earlier than any already shown here.
    let synced = garden(&[
        ("flagstone_1", "2026-01-06T10:00:00Z"),
        ("herb_bed_1", "2026-01-07T10:00:00Z"),
    ]);
    let owed = celebrations.owed(&idle(), &synced).expect("still owed");
    assert_eq!(owed.pieces.len(), 1);
    assert_eq!(owed.pieces[0].id, "herb_bed_1");
    assert_eq!(owed.pieces[0].label, "Herb bed");
}

fn milestone_garden() -> Garden {
    let mut g = garden(&[FIRST, SECOND, ("milestone_7", "2026-01-06T17:10:00Z")]);
    g.milestones = vec![Milestone {
        streak: 7,
        piece: "milestone_7".into(),
        date: date("2026-01-06"),
        earned_at: t("2026-01-06T17:10:00Z"),
    }];
    g
}

#[test]
fn a_milestone_outranks_a_deep_session_ended_and_both_play() {
    let device = DeviceDir::new();
    let mut celebrations = device.open();
    celebrations.owed(&idle(), &garden(&[FIRST]));

    let first = celebrations.owed(&idle(), &milestone_garden()).unwrap();
    assert_eq!(first.kind, CelebrationKind::MilestoneReached);
    assert_eq!(first.pieces.len(), 1);
    assert_eq!(first.pieces[0].label, "A Streak of 7");
    celebrations.played(&first);

    let then = celebrations.owed(&idle(), &milestone_garden()).unwrap();
    assert_eq!(then.kind, CelebrationKind::DeepSessionEnded);
    assert_eq!(then.pieces[0].id, "herb_bed_1");
    celebrations.played(&then);
    assert_eq!(celebrations.owed(&idle(), &milestone_garden()), None);
}

fn shutdown(day: &str) -> Moment {
    Moment {
        ritual_completed: Some(date(day)),
        ..idle()
    }
}

#[test]
fn shutdown_complete_lights_the_lamps_once_per_ritual_on_this_device() {
    let device = DeviceDir::new();
    let mut celebrations = device.open();
    let g = garden(&[FIRST]);
    celebrations.owed(&idle(), &g);

    let owed = celebrations.owed(&shutdown("2026-01-05"), &g).unwrap();
    assert_eq!(owed.kind, CelebrationKind::ShutdownComplete);
    assert!(owed.pieces.is_empty());
    celebrations.played(&owed);
    assert_eq!(celebrations.owed(&shutdown("2026-01-05"), &g), None);
    assert_eq!(device.open().owed(&shutdown("2026-01-05"), &g), None);

    // The next day's ritual earns its own.
    let next = device.open().owed(&shutdown("2026-01-06"), &g);
    assert_eq!(
        next.map(|c| c.kind),
        Some(CelebrationKind::ShutdownComplete)
    );
}

#[test]
fn a_milestone_reached_at_shutdown_plays_before_the_lamps() {
    let device = DeviceDir::new();
    let mut celebrations = device.open();
    celebrations.owed(&idle(), &garden(&[FIRST, SECOND]));
    let at_shutdown = shutdown("2026-01-06");

    let first = celebrations
        .owed(&at_shutdown, &milestone_garden())
        .unwrap();
    assert_eq!(first.kind, CelebrationKind::MilestoneReached);
    celebrations.played(&first);
    let then = celebrations
        .owed(&at_shutdown, &milestone_garden())
        .unwrap();
    assert_eq!(then.kind, CelebrationKind::ShutdownComplete);
}

fn review(monday: &str) -> Moment {
    Moment {
        weekly_review: Some(date(monday)),
        ..idle()
    }
}

#[test]
fn the_weekly_review_looks_over_the_weeks_new_pieces_once_per_week() {
    let device = DeviceDir::new();
    let mut celebrations = device.open();
    let mut g = garden(&[FIRST, SECOND]);
    g.this_week = vec!["flagstone_1".into(), "herb_bed_1".into()];
    celebrations.owed(&idle(), &g);

    let owed = celebrations.owed(&review("2026-01-05"), &g).unwrap();
    assert_eq!(owed.kind, CelebrationKind::WeeklyReview);
    let labels: Vec<_> = owed.pieces.iter().map(|p| p.label.as_str()).collect();
    assert_eq!(labels, ["Flagstone", "Herb bed"]);
    celebrations.played(&owed);
    assert_eq!(device.open().owed(&review("2026-01-05"), &g), None);
    // Pieces already looked over in a review don't settle again as a Deep Session ended.
    assert_eq!(device.open().owed(&idle(), &g), None);
}

#[test]
fn reduce_motion_turns_every_celebration_into_a_fade() {
    let device = DeviceDir::new();
    let mut celebrations = device.open();
    celebrations.owed(&idle(), &garden(&[FIRST]));
    let full = celebrations
        .owed(&idle(), &garden(&[FIRST, SECOND]))
        .unwrap();
    assert_eq!(full.motion, Motion::Full);
    let reduced = Moment {
        reduce_motion: true,
        ..idle()
    };
    let faded = celebrations
        .owed(&reduced, &garden(&[FIRST, SECOND]))
        .unwrap();
    assert_eq!(faded.motion, Motion::Fade);
    let lamps = Moment {
        reduce_motion: true,
        ..shutdown("2026-01-06")
    };
    celebrations.played(&faded);
    let faded = celebrations
        .owed(&lamps, &garden(&[FIRST, SECOND]))
        .unwrap();
    assert_eq!(faded.motion, Motion::Fade);
}

#[test]
fn each_celebration_has_warm_words_and_tells_a_screen_reader_what_happened() {
    let device = DeviceDir::new();
    let mut celebrations = device.open();
    celebrations.owed(&idle(), &garden(&[FIRST]));

    let piece = celebrations
        .owed(&idle(), &garden(&[FIRST, SECOND]))
        .unwrap();
    assert_eq!(piece.headline, "A herb bed settles into your Garden.");
    assert_eq!(piece.words, "Good, deep work.");
    assert_eq!(
        piece.announcement,
        "Deep Session ended. A herb bed was added to your Garden."
    );
    celebrations.played(&piece);

    let mut named = milestone_garden();
    named.cat = Cat {
        name: Some("Pumpkin".into()),
        ..Cat::default()
    };
    let milestone = celebrations.owed(&idle(), &named).unwrap();
    assert_eq!(milestone.headline, "A Streak of 7.");
    assert_eq!(
        milestone.announcement,
        "Milestone reached: a Streak of 7. A rare piece was added to your Garden."
    );
    celebrations.played(&milestone);

    let lamps = celebrations.owed(&shutdown("2026-01-06"), &named).unwrap();
    assert_eq!(lamps.headline, "Shutdown complete. The lamps are lit.");
    assert_eq!(
        lamps.words,
        "Pumpkin settles in for the night. Well done today."
    );
    assert_eq!(
        lamps.announcement,
        "Shutdown complete. The lamps in your Garden are lit and Pumpkin settles in."
    );
    celebrations.played(&lamps);

    named.this_week = vec!["herb_bed_1".into(), "milestone_7".into()];
    let week = celebrations.owed(&review("2026-01-05"), &named).unwrap();
    assert_eq!(week.headline, "Your Garden grew by 2 pieces this week.");
    assert_eq!(
        week.announcement,
        "Weekly Review. This week your Garden gained a herb bed and a Streak of 7."
    );
    for words in [&week.headline, &week.words] {
        assert!(
            !words.contains("only") && !words.contains("failed"),
            "{words}"
        );
    }
}

#[test]
fn an_unnamed_cat_is_your_cat() {
    let device = DeviceDir::new();
    let mut celebrations = device.open();
    celebrations.owed(&idle(), &garden(&[FIRST]));
    let lamps = celebrations
        .owed(&shutdown("2026-01-05"), &garden(&[FIRST]))
        .unwrap();
    assert_eq!(
        lamps.words,
        "Your Cat settles in for the night. Well done today."
    );
}

#[test]
fn a_week_that_grew_nothing_has_no_look_back() {
    let device = DeviceDir::new();
    let mut celebrations = device.open();
    let g = garden(&[FIRST]);
    celebrations.owed(&idle(), &g);
    assert_eq!(celebrations.owed(&review("2026-01-12"), &g), None);
}
