//! Sharing your Garden with your cloister, and opening a Friend's: the Cloister settings page's
//! switch and the view-only Friend's Garden, with a fake account standing in for the signed-in
//! Device (the backend decides who sees what; `cloister_garden.rs` pins that).

use std::cell::RefCell;

use chrono::{DateTime, Utc};
use cloister_app_model::{
    CloisterPage, CloisterScreen, CloisterSettings, FriendGarden, GardenSharingAccount, NoticeKind,
    SettingsField, SettingsSection, Zone,
};
use cloister_sync::{
    CloisterInfo, CloisterView, CommandOutcome, Friend, Garden, GardenCommand, GardenPiece,
    GardenSharing, Pose,
};

fn t(s: &str) -> DateTime<Utc> {
    s.parse().unwrap()
}

/// The backend as far as these screens see it: whether you share, which Friends share, and
/// each Friend's Garden. `online: false` answers nothing.
struct Fake {
    you_share: RefCell<bool>,
    friends_sharing: RefCell<Vec<String>>,
    gardens: Vec<(String, Garden)>,
    online: RefCell<bool>,
    refuse: Option<String>,
    sent: RefCell<Vec<GardenCommand>>,
}

impl Fake {
    fn new() -> Self {
        Fake {
            you_share: RefCell::new(false),
            friends_sharing: RefCell::new(vec![]),
            gardens: vec![("ana-id".into(), ana_garden())],
            online: RefCell::new(true),
            refuse: None,
            sent: RefCell::new(vec![]),
        }
    }
}

fn ana_garden() -> Garden {
    Garden {
        deep_minutes: 130,
        pieces: vec![
            GardenPiece {
                id: "flagstone_1".into(),
                earned_at: t("2026-01-05T10:00:00Z"),
            },
            GardenPiece {
                id: "herb_bed_1".into(),
                earned_at: t("2026-01-06T10:00:00Z"),
            },
        ],
        milestones: vec![],
        this_week: vec!["herb_bed_1".into()],
        ..Garden::default()
    }
}

impl GardenSharingAccount for Fake {
    fn sharing(&self) -> Result<GardenSharing, String> {
        if !*self.online.borrow() {
            return Err("offline".into());
        }
        Ok(GardenSharing {
            you: *self.you_share.borrow(),
            friends: self.friends_sharing.borrow().clone(),
        })
    }

    fn send_garden(&self, command: GardenCommand) -> Result<CommandOutcome, String> {
        if !*self.online.borrow() {
            return Err("offline".into());
        }
        if let Some(reason) = &self.refuse {
            return Ok(CommandOutcome::Rejected {
                reason: reason.clone(),
            });
        }
        self.sent.borrow_mut().push(command);
        *self.you_share.borrow_mut() = command == GardenCommand::ShareGarden;
        Ok(CommandOutcome::Accepted)
    }

    fn friend_garden(&self, account: &str) -> Result<Option<Garden>, String> {
        if !*self.online.borrow() {
            return Err("offline".into());
        }
        let shared = self.friends_sharing.borrow().iter().any(|a| a == account);
        Ok(self
            .gardens
            .iter()
            .find(|(a, _)| shared && a == account)
            .map(|(_, g)| g.clone()))
    }
}

#[test]
fn the_cloister_page_holds_your_friends_and_the_garden_sharing_switch() {
    use SettingsField::*;
    assert!(SettingsSection::ALL.contains(&SettingsSection::Cloister));
    assert_eq!(SettingsSection::Cloister.title(), "Cloister");
    assert_eq!(SettingsSection::Cloister.fields(), [Friends, GardenSharing]);
    assert_eq!(
        SettingsSection::Cloister.line(),
        "Your Friends, and whether they can open your Garden."
    );
}

#[test]
fn sharing_is_off_until_you_turn_it_on_and_each_way_applies_at_once() {
    let account = Fake::new();
    let mut page = CloisterSettings::default();
    page.refresh(&account);
    assert!(!page.shares(), "off by default (ADR 0006)");
    assert_eq!(
        page.switch_line(),
        "Off: your Garden is yours alone. Your Receipts are shared either way."
    );

    page.set_sharing(&account, true);
    assert_eq!(*account.sent.borrow(), [GardenCommand::ShareGarden]);
    assert!(page.shares());
    let notice = page.notice.clone().expect("a notice");
    assert_eq!(notice.kind, NoticeKind::Recorded);
    assert_eq!(
        notice.text,
        "Your Friends can now open your Garden from your name."
    );
    assert_eq!(
        page.switch_line(),
        "On: your Friends can open your Garden from your name, to look at, one at a time."
    );

    page.set_sharing(&account, false);
    assert!(!page.shares());
    assert_eq!(
        page.notice.clone().unwrap().text,
        "Your Garden is hidden from your cloister again, starting now."
    );
    assert_eq!(
        *account.sent.borrow(),
        [GardenCommand::ShareGarden, GardenCommand::StopSharingGarden]
    );
}

#[test]
fn offline_or_refused_the_switch_stays_where_the_backend_has_it() {
    let account = Fake::new();
    let mut page = CloisterSettings::default();
    page.refresh(&account);
    *account.online.borrow_mut() = false;
    page.set_sharing(&account, true);
    assert!(!page.shares());
    let notice = page.notice.clone().unwrap();
    assert_eq!(notice.kind, NoticeKind::WhatIsSo);
    assert_eq!(
        notice.text,
        "Offline, still enforcing. Sharing your Garden needs a connection."
    );

    let refusing = Fake {
        refuse: Some("invalid_command".into()),
        ..Fake::new()
    };
    page.refresh(&refusing);
    page.set_sharing(&refusing, true);
    assert!(!page.shares());
    assert_eq!(
        page.notice.clone().unwrap().text,
        "Your Garden's sharing didn't change."
    );
}

#[test]
fn a_friends_name_opens_their_garden_only_while_they_share_it() {
    let account = Fake::new();
    let mut page = CloisterSettings::default();
    page.refresh(&account);
    assert!(!page.can_open("ana-id"));

    account.friends_sharing.borrow_mut().push("ana-id".into());
    page.refresh(&account);
    assert!(page.can_open("ana-id"));
    assert!(!page.can_open("ben-id"));
}

fn member(account: &str, name: &str, you: bool) -> Friend {
    Friend {
        account: account.into(),
        display_name: name.into(),
        host: false,
        you,
        joined_at: t("2026-01-05T09:00:00Z"),
        leaving_at: None,
        streak: 0,
        receipts: vec![],
        week: None,
        pose: Pose::Idle,
        you_rang: vec![],
        cat_name: None,
    }
}

/// The cloister screen with Ana, Ben and you (whose display name is "You", to show the
/// model goes by who you are, not by a name or a tag).
fn cloister_of_three() -> CloisterScreen {
    let mut screen = CloisterScreen::default();
    screen.set_view(CloisterView {
        cloister: Some(CloisterInfo {
            id: "c1".into(),
            created_at: t("2026-01-05T09:00:00Z"),
            friends: vec![
                member("ana-id", "Ana", false),
                member("ben-id", "Ben", false),
                member("you-id", "You", true),
            ],
            invites: vec![],
        }),
        ..CloisterView::default()
    });
    screen
}

#[test]
fn the_cloister_screen_decides_whose_name_opens_their_garden_and_opens_it() {
    let account = Fake::new();
    account.friends_sharing.borrow_mut().push("ana-id".into());
    // Even if the backend listed your own account, your own name doesn't open a Friend's Garden.
    account.friends_sharing.borrow_mut().push("you-id".into());
    let mut sharing = CloisterSettings::default();
    sharing.refresh(&account);
    let screen = cloister_of_three();
    let CloisterPage::Inside { friends, .. } = screen.page(&Zone::Utc, &sharing) else {
        panic!("inside");
    };
    let opens: Vec<_> = friends
        .iter()
        .map(|f| (f.name.as_str(), f.opens_garden))
        .collect();
    assert_eq!(opens, [("Ana", true), ("Ben", false), ("You", false)]);

    let ana = screen
        .open_garden(&account, &sharing, "ana-id")
        .expect("Ana shares");
    assert_eq!(ana.title(), "Ana's Garden");
    assert!(ana.page(&Zone::Utc).is_some());
    assert!(screen.open_garden(&account, &sharing, "ben-id").is_none());
    assert!(screen.open_garden(&account, &sharing, "you-id").is_none());
    assert!(screen.open_garden(&account, &sharing, "cy-id").is_none());
}

#[test]
fn a_friends_shared_garden_opens_on_its_own_to_look_at() {
    let account = Fake::new();
    account.friends_sharing.borrow_mut().push("ana-id".into());
    let friend = FriendGarden::open(&account, "ana-id", "Ana");
    assert_eq!(friend.title(), "Ana's Garden");
    assert_eq!(
        friend.line(),
        "Shared by Ana. Only to look at: Gardens are never compared."
    );
    let page = friend.page(&Zone::Utc).expect("shared");
    let ids: Vec<_> = page.pieces.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["flagstone_1", "herb_bed_1"]);
    assert_eq!(page.summary, "2 pieces from 2h 10m of deep work.");
    assert_eq!(page.this_week.as_deref(), Some("1 piece this week."));
    assert_eq!(friend.notice, None);
}

#[test]
fn a_garden_no_longer_shared_shows_nothing_of_it() {
    let account = Fake::new();
    let friend = FriendGarden::open(&account, "ana-id", "Ana");
    assert_eq!(friend.page(&Zone::Utc), None);
    assert_eq!(
        friend.notice.clone().unwrap().text,
        "Ana's Garden is private."
    );

    *account.online.borrow_mut() = false;
    let friend = FriendGarden::open(&account, "ana-id", "Ana");
    assert_eq!(friend.page(&Zone::Utc), None);
    assert_eq!(
        friend.notice.clone().unwrap().text,
        "Offline, still enforcing. A Friend's Garden needs a connection."
    );
}
