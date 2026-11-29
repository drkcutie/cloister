//! The cloister screen through its public interface: starting a cloister, the invite to copy,
//! joining from a pasted code (with who's in and what Friends see first), the Friends list,
//! leaving and removal. The backend is a fake that answers like `public.command` and
//! `public.cloister_view`.

use std::cell::RefCell;

use chrono::{DateTime, Utc};
use cloister_app_model::{
    parse_invite, CloisterAccount, CloisterPage, CloisterScreen, InviteHold, NoticeKind, Zone,
    FRIENDS_SEE, NEVER_SHARED,
};
use cloister_sync::{
    CloisterCommand, CloisterInfo, CloisterView, CommandOutcome, Friend, Invite, InvitePreview,
    PreviewFriend,
};

const CODE: &str = "0123456789abcdef0123456789abcdef";

fn t(s: &str) -> DateTime<Utc> {
    s.parse().unwrap()
}

fn friend(account: &str, name: &str, host: bool, you: bool) -> Friend {
    Friend {
        account: account.into(),
        display_name: name.into(),
        host,
        you,
        joined_at: t("2026-01-05T09:00:00Z"),
        leaving_at: None,
    }
}

#[derive(Default)]
struct Fake {
    view: RefCell<CloisterView>,
    sent: RefCell<Vec<CloisterCommand>>,
    /// The answer to the next command (None: accepted).
    refuse: RefCell<Option<String>>,
    offline: bool,
}

impl Fake {
    fn inside(friends: Vec<Friend>, invites: Vec<Invite>) -> Self {
        let fake = Fake::default();
        *fake.view.borrow_mut() = CloisterView {
            cloister: Some(CloisterInfo {
                id: "c1".into(),
                created_at: t("2026-01-05T09:00:00Z"),
                friends,
                invites,
            }),
            removed_at: None,
        };
        fake
    }
}

impl CloisterAccount for Fake {
    fn send(&self, command: &CloisterCommand) -> Result<CommandOutcome, String> {
        if self.offline {
            return Err("offline".into());
        }
        self.sent.borrow_mut().push(command.clone());
        Ok(match self.refuse.borrow_mut().take() {
            Some(reason) => CommandOutcome::Rejected { reason },
            None => CommandOutcome::Accepted,
        })
    }

    fn view(&self) -> Result<CloisterView, String> {
        if self.offline {
            return Err("offline".into());
        }
        Ok(self.view.borrow().clone())
    }

    fn preview(&self, token: &str) -> Result<InvitePreview, String> {
        Ok(if token == CODE {
            InvitePreview::Open {
                friends: vec![
                    PreviewFriend {
                        display_name: "Ada".into(),
                        host: true,
                    },
                    PreviewFriend {
                        display_name: "Ben".into(),
                        host: false,
                    },
                ],
                expires_at: t("2026-01-12T09:00:00Z"),
                your_display_name: "cy".into(),
            }
        } else {
            InvitePreview::Refused {
                reason: "invite_expired".into(),
            }
        })
    }
}

#[test]
fn an_invite_is_read_from_a_pasted_code_or_link() {
    assert_eq!(parse_invite(CODE).as_deref(), Some(CODE));
    assert_eq!(
        parse_invite(&format!("  {}\n", CODE.to_uppercase())).as_deref(),
        Some(CODE)
    );
    assert_eq!(
        parse_invite(&format!("https://cloister.example/join#{CODE}")).as_deref(),
        Some(CODE)
    );
    assert_eq!(
        parse_invite(&format!("cloister://join/{CODE}")).as_deref(),
        Some(CODE)
    );
    assert_eq!(
        parse_invite(&format!("https://x.example/join?token={CODE}")).as_deref(),
        Some(CODE)
    );
    assert_eq!(parse_invite("hello"), None);
    assert_eq!(parse_invite(""), None);
}

#[test]
fn outside_a_cloister_you_can_start_one_and_become_host() {
    let fake = Fake::default();
    let mut screen = CloisterScreen::default();
    screen.refresh(&fake);
    assert_eq!(
        screen.page(&Zone::Utc),
        CloisterPage::Outside { removed: None }
    );
    screen.start(&fake, "  Ada ");
    assert_eq!(
        fake.sent.borrow().as_slice(),
        [CloisterCommand::StartCloister {
            display_name: Some("Ada".into())
        }]
    );
    let notice = screen.notice.clone().unwrap();
    assert_eq!(notice.kind, NoticeKind::Recorded);
    assert!(notice.text.contains("Host"), "{}", notice.text);
    // A blank name means the default one.
    screen.start(&fake, "");
    assert_eq!(
        fake.sent.borrow()[1],
        CloisterCommand::StartCloister { display_name: None }
    );
}

#[test]
fn inside_you_see_every_friend_and_only_the_host_can_remove() {
    let mut ben = friend("b", "Ben", false, false);
    ben.leaving_at = Some(t("2026-01-12T09:00:00Z"));
    let fake = Fake::inside(
        vec![
            friend("a", "Ada", true, true),
            ben,
            friend("c", "Cy", false, false),
        ],
        vec![Invite {
            token: CODE.into(),
            expires_at: t("2026-01-12T09:00:00Z"),
        }],
    );
    let mut screen = CloisterScreen::default();
    screen.refresh(&fake);
    let CloisterPage::Inside {
        friends,
        invite,
        you_are_host,
        count,
    } = screen.page(&Zone::Utc)
    else {
        panic!("inside")
    };
    assert!(you_are_host);
    assert_eq!(count, "3 of 8 Friends");
    let names: Vec<_> = friends.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["Ada", "Ben", "Cy"]);
    assert_eq!(friends[0].tags, ["Host", "You"]);
    assert!(!friends[0].removable, "the Host leaves instead");
    assert!(friends[1].removable && friends[2].removable);
    assert_eq!(
        friends[1].leaving.as_deref(),
        Some("Ben is leaving. It takes effect Mon 12 Jan at 09:00.")
    );
    let invite = invite.unwrap();
    assert_eq!(invite.code, CODE);
    assert_eq!(invite.expires, "Open until Mon 12 Jan at 09:00.");
    assert!(invite.share_text.contains(CODE));
    assert!(invite.share_text.contains("Join a cloister"));

    screen.remove(&fake, "b");
    assert_eq!(
        fake.sent.borrow().last(),
        Some(&CloisterCommand::RemoveFriend {
            account: "b".into()
        })
    );
    assert!(screen.notice.clone().unwrap().text.contains("Ben"));
}

#[test]
fn a_friend_who_isnt_host_sees_no_remove() {
    let fake = Fake::inside(
        vec![
            friend("a", "Ada", true, false),
            friend("b", "Ben", false, true),
        ],
        vec![],
    );
    let mut screen = CloisterScreen::default();
    screen.refresh(&fake);
    let CloisterPage::Inside {
        friends,
        invite,
        you_are_host,
        ..
    } = screen.page(&Zone::Utc)
    else {
        panic!("inside")
    };
    assert!(!you_are_host);
    assert!(friends.iter().all(|f| !f.removable));
    assert_eq!(invite, None, "none created yet");
    screen.create_invite(&fake);
    assert_eq!(
        fake.sent.borrow().last(),
        Some(&CloisterCommand::CreateInvite)
    );
}

#[test]
fn joining_shows_whos_in_and_what_friends_see_before_accepting() {
    let fake = Fake::default();
    let mut screen = CloisterScreen::default();
    screen.refresh(&fake);
    screen.look_up(&fake, &format!("https://cloister.example/join#{CODE}"));
    let CloisterPage::Preview {
        friends,
        expires,
        your_name,
        friends_see,
        never_shared,
    } = screen.page(&Zone::Utc)
    else {
        panic!("preview")
    };
    assert_eq!(friends, ["Ada (Host)", "Ben"]);
    assert_eq!(expires, "Open until Mon 12 Jan at 09:00.");
    assert_eq!(your_name, "cy");
    assert_eq!(friends_see, FRIENDS_SEE);
    assert_eq!(never_shared, NEVER_SHARED);
    assert!(NEVER_SHARED.contains("Intents"));
    assert!(fake.sent.borrow().is_empty(), "nothing accepted yet");

    screen.join(&fake, "Cy");
    assert_eq!(
        fake.sent.borrow().as_slice(),
        [CloisterCommand::AcceptInvite {
            token: CODE.into(),
            display_name: Some("Cy".into())
        }]
    );
    assert_eq!(screen.notice.clone().unwrap().kind, NoticeKind::Recorded);
}

#[test]
fn refusals_read_as_calm_copy() {
    let fake = Fake::default();
    let mut screen = CloisterScreen::default();
    screen.look_up(&fake, "not a code");
    assert!(screen
        .notice
        .clone()
        .unwrap()
        .text
        .contains("isn't an invite code"));
    screen.look_up(&fake, "ffffffffffffffffffffffffffffffff");
    assert!(screen.notice.clone().unwrap().text.contains("expired"));
    assert_eq!(
        screen.page(&Zone::Utc),
        CloisterPage::Outside { removed: None }
    );

    screen.look_up(&fake, CODE);
    *fake.refuse.borrow_mut() = Some("cloister_full".into());
    screen.join(&fake, "");
    let text = screen.notice.clone().unwrap().text;
    assert!(text.contains("8 Friends"), "{text}");
    for code in [
        "already_in_cloister",
        "not_host",
        "not_a_friend",
        "invite_invalid",
    ] {
        *fake.refuse.borrow_mut() = Some(code.into());
        screen.leave(&fake, &Zone::Utc);
        let text = screen.notice.clone().unwrap().text;
        assert!(!text.contains('_'), "{code}: {text}");
        assert_eq!(screen.notice.clone().unwrap().kind, NoticeKind::WhatIsSo);
    }
    let offline = Fake {
        offline: true,
        ..Fake::default()
    };
    screen.leave(&offline, &Zone::Utc);
    assert!(screen.notice.clone().unwrap().text.contains("connection"));
}

#[test]
fn leaving_says_when_it_takes_effect() {
    let fake = Fake::inside(vec![friend("a", "Ada", true, true)], vec![]);
    let mut screen = CloisterScreen::default();
    screen.refresh(&fake);
    // The backend sets the date; the screen re-reads it.
    let mut after = fake.view.borrow().clone();
    after.cloister.as_mut().unwrap().friends[0].leaving_at = Some(t("2026-01-06T09:00:00Z"));
    *fake.view.borrow_mut() = after;
    screen.leave(&fake, &Zone::Utc);
    assert_eq!(
        fake.sent.borrow().last(),
        Some(&CloisterCommand::LeaveCloister)
    );
    assert_eq!(
        screen.notice.clone().unwrap().text,
        "You're leaving your cloister. It takes effect at your next Workday Start, Tue 6 Jan at 09:00."
    );
    let CloisterPage::Inside { friends, .. } = screen.page(&Zone::Utc) else {
        panic!()
    };
    assert_eq!(
        friends[0].leaving.as_deref(),
        Some("You're leaving. It takes effect Tue 6 Jan at 09:00.")
    );
}

#[test]
fn a_removed_friend_is_told() {
    let fake = Fake::default();
    fake.view.borrow_mut().removed_at = Some(t("2026-01-07T10:00:00Z"));
    let mut screen = CloisterScreen::default();
    screen.refresh(&fake);
    assert_eq!(
        screen.page(&Zone::Utc),
        CloisterPage::Outside {
            removed: Some("The Host removed you from your cloister on Wed 7 Jan.".into())
        }
    );
    screen.dismiss_removal(&fake);
    assert_eq!(
        fake.sent.borrow().last(),
        Some(&CloisterCommand::DismissRemovalNotice)
    );
}

#[test]
fn an_invite_pasted_before_sign_in_is_held_until_then() {
    let dir = tempfile::tempdir().unwrap();
    let hold = InviteHold::new(dir.path().join("held-invite"));
    assert_eq!(hold.held(), None);
    assert!(hold.hold("nonsense").is_err());
    hold.hold(&format!("cloister://join/{CODE}")).unwrap();
    // Another launch, now signed in.
    let again = InviteHold::new(dir.path().join("held-invite"));
    assert_eq!(again.held().as_deref(), Some(CODE));
    again.release();
    assert_eq!(again.held(), None);
}
