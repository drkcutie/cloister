//! Sharing your Garth with your cloister, and opening a Friend's: the Cloister settings page's
//! switch and the view-only Friend's Garth, with a fake account standing in for the signed-in
//! Device (the backend decides who sees what; `cloister_garth.rs` pins that).

use std::cell::RefCell;

use chrono::{DateTime, Utc};
use cloister_app_model::{
    CloisterSettings, FriendGarth, GarthSharingAccount, NoticeKind, SettingsField, SettingsSection,
    Zone,
};
use cloister_sync::{CommandOutcome, Garth, GarthCommand, GarthPiece, GarthSharing};

fn t(s: &str) -> DateTime<Utc> {
    s.parse().unwrap()
}

/// The backend as far as these screens see it: whether you share, which Friends share, and
/// each Friend's Garth. `online: false` answers nothing.
struct Fake {
    you_share: RefCell<bool>,
    friends_sharing: RefCell<Vec<String>>,
    garths: Vec<(String, Garth)>,
    online: RefCell<bool>,
    refuse: Option<String>,
    sent: RefCell<Vec<GarthCommand>>,
}

impl Fake {
    fn new() -> Self {
        Fake {
            you_share: RefCell::new(false),
            friends_sharing: RefCell::new(vec![]),
            garths: vec![("ana-id".into(), ana_garth())],
            online: RefCell::new(true),
            refuse: None,
            sent: RefCell::new(vec![]),
        }
    }
}

fn ana_garth() -> Garth {
    Garth {
        deep_minutes: 130,
        pieces: vec![
            GarthPiece {
                id: "flagstone_1".into(),
                earned_at: t("2026-01-05T10:00:00Z"),
            },
            GarthPiece {
                id: "herb_bed_1".into(),
                earned_at: t("2026-01-06T10:00:00Z"),
            },
        ],
        milestones: vec![],
        this_week: vec!["herb_bed_1".into()],
        ..Garth::default()
    }
}

impl GarthSharingAccount for Fake {
    fn sharing(&self) -> Result<GarthSharing, String> {
        if !*self.online.borrow() {
            return Err("offline".into());
        }
        Ok(GarthSharing {
            you: *self.you_share.borrow(),
            friends: self.friends_sharing.borrow().clone(),
        })
    }

    fn send_garth(&self, command: GarthCommand) -> Result<CommandOutcome, String> {
        if !*self.online.borrow() {
            return Err("offline".into());
        }
        if let Some(reason) = &self.refuse {
            return Ok(CommandOutcome::Rejected {
                reason: reason.clone(),
            });
        }
        self.sent.borrow_mut().push(command);
        *self.you_share.borrow_mut() = command == GarthCommand::ShareGarth;
        Ok(CommandOutcome::Accepted)
    }

    fn friend_garth(&self, account: &str) -> Result<Option<Garth>, String> {
        if !*self.online.borrow() {
            return Err("offline".into());
        }
        let shared = self.friends_sharing.borrow().iter().any(|a| a == account);
        Ok(self
            .garths
            .iter()
            .find(|(a, _)| shared && a == account)
            .map(|(_, g)| g.clone()))
    }
}

#[test]
fn the_cloister_page_holds_your_friends_and_the_garth_sharing_switch() {
    use SettingsField::*;
    assert!(SettingsSection::ALL.contains(&SettingsSection::Cloister));
    assert_eq!(SettingsSection::Cloister.title(), "Cloister");
    assert_eq!(SettingsSection::Cloister.fields(), [Friends, GarthSharing]);
    assert_eq!(
        SettingsSection::Cloister.line(),
        "Your Friends, and whether they can open your Garth."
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
        "Off: your Garth is yours alone. Your Receipts are shared either way."
    );

    page.set_sharing(&account, true);
    assert_eq!(*account.sent.borrow(), [GarthCommand::ShareGarth]);
    assert!(page.shares());
    let notice = page.notice.clone().expect("a notice");
    assert_eq!(notice.kind, NoticeKind::Recorded);
    assert_eq!(
        notice.text,
        "Your Friends can now open your Garth from your name."
    );
    assert_eq!(
        page.switch_line(),
        "On: your Friends can open your Garth from your name, to look at, one at a time."
    );

    page.set_sharing(&account, false);
    assert!(!page.shares());
    assert_eq!(
        page.notice.clone().unwrap().text,
        "Your Garth is hidden from your cloister again, starting now."
    );
    assert_eq!(
        *account.sent.borrow(),
        [GarthCommand::ShareGarth, GarthCommand::StopSharingGarth]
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
        "Offline, still enforcing. Sharing your Garth needs a connection."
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
        "Your Garth's sharing didn't change."
    );
}

#[test]
fn a_friends_name_opens_their_garth_only_while_they_share_it() {
    let account = Fake::new();
    let mut page = CloisterSettings::default();
    page.refresh(&account);
    assert!(!page.can_open("ana-id"));

    account.friends_sharing.borrow_mut().push("ana-id".into());
    page.refresh(&account);
    assert!(page.can_open("ana-id"));
    assert!(!page.can_open("ben-id"));
}

#[test]
fn a_friends_shared_garth_opens_on_its_own_to_look_at() {
    let account = Fake::new();
    account.friends_sharing.borrow_mut().push("ana-id".into());
    let friend = FriendGarth::open(&account, "ana-id", "Ana");
    assert_eq!(friend.title(), "Ana's Garth");
    assert_eq!(
        friend.line(),
        "Shared by Ana. Only to look at: Garths are never compared."
    );
    let page = friend.page(&Zone::Utc).expect("shared");
    let ids: Vec<_> = page.pieces.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["flagstone_1", "herb_bed_1"]);
    assert_eq!(page.summary, "2 pieces from 2h 10m of deep work.");
    assert_eq!(page.this_week.as_deref(), Some("1 piece this week."));
    assert_eq!(friend.notice, None);
}

#[test]
fn a_garth_no_longer_shared_shows_nothing_of_it() {
    let account = Fake::new();
    let friend = FriendGarth::open(&account, "ana-id", "Ana");
    assert_eq!(friend.page(&Zone::Utc), None);
    assert_eq!(
        friend.notice.clone().unwrap().text,
        "Ana isn't sharing their Garth."
    );

    *account.online.borrow_mut() = false;
    let friend = FriendGarth::open(&account, "ana-id", "Ana");
    assert_eq!(friend.page(&Zone::Utc), None);
    assert_eq!(
        friend.notice.clone().unwrap().text,
        "Offline, still enforcing. A Friend's Garth needs a connection."
    );
}
