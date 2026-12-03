//! The Garden screen: the backend's Garden (`public.garden`) as the screen shows it, with a fake
//! account standing in for the signed-in Device.

use std::cell::RefCell;

use chrono::{DateTime, NaiveDate, Utc};
use cloister_app_model::{
    piece_kind, week_growth, CatArt, GardenAccount, GardenScreen, NoticeKind, Zone,
};
use cloister_sync::{Cat, Garden, GardenPiece, Milestone, Pose};

fn t(s: &str) -> DateTime<Utc> {
    s.parse().unwrap()
}

fn piece(id: &str, earned_at: &str) -> GardenPiece {
    GardenPiece {
        id: id.into(),
        earned_at: t(earned_at),
    }
}

/// The account: answers with its Garden, or is offline.
struct Fake(RefCell<Result<Garden, String>>);

impl GardenAccount for Fake {
    fn garden(&self) -> Result<Garden, String> {
        self.0.borrow().clone()
    }
}

fn grown() -> Garden {
    Garden {
        deep_minutes: 500,
        pieces: vec![
            piece("flagstone_1", "2026-01-05T10:00:00Z"),
            piece("herb_bed_1", "2026-01-06T10:00:00Z"),
            piece("climbing_rose_1", "2026-01-12T10:00:00Z"),
            piece("milestone_7", "2026-01-13T17:10:00Z"),
            piece("flagstone_2", "2026-01-14T10:00:00Z"),
        ],
        milestones: vec![Milestone {
            streak: 7,
            piece: "milestone_7".into(),
            date: NaiveDate::from_ymd_opt(2026, 1, 13).unwrap(),
            earned_at: t("2026-01-13T17:10:00Z"),
        }],
        this_week: vec![
            "climbing_rose_1".into(),
            "milestone_7".into(),
            "flagstone_2".into(),
        ],
        cat: Cat {
            name: Some("Pumpkin".into()),
            pose: Pose::Calm,
        },
        ..Default::default()
    }
}

#[test]
fn a_piece_is_drawn_by_its_kind_whatever_its_lap() {
    assert_eq!(piece_kind("flagstone_1"), "flagstone");
    assert_eq!(piece_kind("flagstone_2"), "flagstone");
    assert_eq!(piece_kind("climbing_rose_1"), "climbing_rose");
    assert_eq!(piece_kind("milestone_30"), "milestone");
    assert_eq!(piece_kind("something_new"), "something_new");
}

#[test]
fn the_garden_shows_every_piece_in_the_order_it_was_earned() {
    let mut screen = GardenScreen::default();
    screen.refresh(&Fake(RefCell::new(Ok(grown()))));
    let page = screen.page(&Zone::Utc);

    let ids: Vec<_> = page.pieces.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "flagstone_1",
            "herb_bed_1",
            "climbing_rose_1",
            "milestone_7",
            "flagstone_2"
        ]
    );
    let rose = &page.pieces[2];
    assert_eq!(rose.kind, "climbing_rose");
    assert_eq!(rose.label, "Climbing rose");
    assert_eq!(rose.earned, "Mon 12 Jan");
    assert!(rose.new_this_week && !rose.milestone);
    let milestone = &page.pieces[3];
    assert!(milestone.milestone);
    assert_eq!(milestone.label, "A Streak of 7");
    assert!(!page.pieces[0].new_this_week);

    assert_eq!(page.summary, "5 pieces from 8h 20m of deep work.");
    assert_eq!(page.next_piece, "40m of deep work to the next piece.");
    assert_eq!(page.this_week.as_deref(), Some("3 pieces this week."));
    assert_eq!(page.milestones, ["A Streak of 7, reached Tue 13 Jan."]);
    assert_eq!(
        page.cat.art,
        CatArt::Calm,
        "the pose the backend worked out"
    );
    assert_eq!(page.cat.description, "Pumpkin is settled and calm.");
}

#[test]
fn an_empty_garden_says_how_it_grows_and_never_scolds() {
    let mut screen = GardenScreen::default();
    screen.refresh(&Fake(RefCell::new(Ok(Garden {
        deep_minutes: 45,
        ..Garden::default()
    }))));
    let page = screen.page(&Zone::Utc);
    assert!(page.pieces.is_empty());
    assert_eq!(
        page.summary,
        "Your Garden grows a piece with every Deep Hour, and never loses one."
    );
    assert_eq!(page.next_piece, "15m of deep work to the next piece.");
    assert_eq!(page.this_week, None, "no week line when nothing grew");
    assert!(page.milestones.is_empty());
}

#[test]
fn offline_the_garden_last_read_stays_with_a_calm_notice() {
    let account = Fake(RefCell::new(Ok(grown())));
    let mut screen = GardenScreen::default();
    screen.refresh(&account);
    *account.0.borrow_mut() = Err("offline".into());
    screen.refresh(&account);
    assert_eq!(screen.page(&Zone::Utc).pieces.len(), 5);
    let notice = screen.notice.clone().expect("a notice");
    assert_eq!(notice.kind, NoticeKind::WhatIsSo);
    assert!(notice.text.contains("Offline"), "{}", notice.text);
    // Back online, the notice goes.
    *account.0.borrow_mut() = Ok(grown());
    screen.refresh(&account);
    assert_eq!(screen.notice, None);
}

#[test]
fn the_weekly_review_shows_what_the_garden_grew_this_week() {
    let growth = week_growth(&grown(), &Zone::Utc);
    assert_eq!(growth.line, "Your Garden grew by 3 pieces this week.");
    let ids: Vec<_> = growth.pieces.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["climbing_rose_1", "milestone_7", "flagstone_2"]);
    assert!(growth.pieces.iter().all(|p| p.new_this_week));
    assert!(growth.pieces[1].milestone);

    let one = Garden {
        this_week: vec!["herb_bed_1".into()],
        ..grown()
    };
    assert_eq!(
        week_growth(&one, &Zone::Utc).line,
        "Your Garden grew by 1 piece this week."
    );

    // A week that grew nothing says what is so; nothing in the Garden goes.
    let quiet = Garden {
        this_week: vec![],
        ..grown()
    };
    let growth = week_growth(&quiet, &Zone::Utc);
    assert!(growth.pieces.is_empty());
    assert_eq!(
        growth.line,
        "No new pieces this week. Every Deep Hour adds one, and none are ever taken out."
    );
}
