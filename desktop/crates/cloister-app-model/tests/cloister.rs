//! The cloister screen through its public interface: starting a cloister, the invite to copy,
//! joining from a pasted code (with who's in and what Friends see first), the Friends list,
//! leaving and removal. The backend is a fake that answers like `public.command` and
//! `public.cloister_view`.

use std::cell::RefCell;

use chrono::{DateTime, Utc};
use cloister_app_model::{
    cat, parse_invite, BellLog, BellState, CloisterAccount, CloisterPage, CloisterScreen,
    CloisterSettings, FriendRow, InviteHold, NoticeKind, ReceiptVerdict, VerdictLine, Zone,
    FRIENDS_SEE, NEVER_SHARED,
};
use cloister_sync::{
    Bell, CloisterCommand, CloisterInfo, CloisterView, CommandOutcome, Friend, Invite,
    InvitePreview, Pose, PreviewFriend, Receipt, ReceiptRitual, Verdict, WeekFigures,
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
        streak: 0,
        receipts: vec![],
        week: None,
        pose: Pose::Idle,
        you_rang: vec![],
        cat_name: None,
    }
}

fn workday(
    date: &str,
    verdict: Verdict,
    line: &str,
    minutes: (u32, u32),
    ritual: ReceiptRitual,
    delay: bool,
) -> Receipt {
    Receipt {
        date: date.parse().unwrap(),
        rest_day: false,
        verdict: Some(verdict),
        line: Some(line.into()),
        deep_minutes: Some(minutes.0),
        planned_deep_minutes: Some(minutes.1),
        ritual: Some(ritual),
        shutdown_delay: delay,
    }
}

fn rest_day(date: &str) -> Receipt {
    Receipt {
        date: date.parse().unwrap(),
        rest_day: true,
        verdict: None,
        line: None,
        deep_minutes: None,
        planned_deep_minutes: None,
        ritual: None,
        shutdown_delay: false,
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
            bells: vec![],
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
        screen.page(&Zone::Utc, &CloisterSettings::default()),
        CloisterPage::Outside { removed: None }
    );
    screen.start(&fake, "  Ada ");
    assert_eq!(
        fake.sent.borrow().as_slice(),
        [CloisterCommand::StartCloister {
            display_name: "Ada".into()
        }]
    );
    let notice = screen.notice.clone().unwrap();
    assert_eq!(notice.kind, NoticeKind::Recorded);
    assert!(notice.text.contains("Host"), "{}", notice.text);
}

#[test]
fn starting_or_joining_asks_for_the_name_friends_will_see() {
    let fake = Fake::default();
    let mut screen = CloisterScreen::default();
    screen.refresh(&fake);
    screen.start(&fake, "   ");
    assert!(fake.sent.borrow().is_empty(), "nothing sent without a name");
    let notice = screen.notice.clone().unwrap();
    assert_eq!(notice.kind, NoticeKind::WhatIsSo);
    assert!(notice.text.contains("name"), "{}", notice.text);

    screen.look_up(&fake, CODE);
    assert!(!screen.join(&fake, ""));
    assert!(fake.sent.borrow().is_empty(), "nothing sent without a name");
    assert!(screen.looking(), "the invite stays open to try again");
    assert!(screen.notice.clone().unwrap().text.contains("name"));

    // The backend's own refusal reads the same way.
    *fake.refuse.borrow_mut() = Some("display_name_required".into());
    screen.join(&fake, "Cy");
    let text = screen.notice.clone().unwrap().text;
    assert!(text.contains("name") && !text.contains('_'), "{text}");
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
    } = screen.page(&Zone::Utc, &CloisterSettings::default())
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
        Some("Ben is leaving. It takes effect Mon 12 Jan at 9:00 AM.")
    );
    let invite = invite.unwrap();
    assert_eq!(invite.code, CODE);
    assert_eq!(invite.expires, "Open until Mon 12 Jan at 9:00 AM.");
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
    } = screen.page(&Zone::Utc, &CloisterSettings::default())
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
        friends_see,
        never_shared,
    } = screen.page(&Zone::Utc, &CloisterSettings::default())
    else {
        panic!("preview")
    };
    assert_eq!(friends, ["Ada (Host)", "Ben"]);
    assert_eq!(expires, "Open until Mon 12 Jan at 9:00 AM.");
    assert_eq!(friends_see, FRIENDS_SEE);
    assert_eq!(never_shared, NEVER_SHARED);
    assert!(NEVER_SHARED.contains("Intents"));
    assert!(fake.sent.borrow().is_empty(), "nothing accepted yet");

    screen.join(&fake, "Cy");
    assert_eq!(
        fake.sent.borrow().as_slice(),
        [CloisterCommand::AcceptInvite {
            token: CODE.into(),
            display_name: "Cy".into()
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
        screen.page(&Zone::Utc, &CloisterSettings::default()),
        CloisterPage::Outside { removed: None }
    );

    screen.look_up(&fake, CODE);
    *fake.refuse.borrow_mut() = Some("cloister_full".into());
    screen.join(&fake, "Cy");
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
        "You're leaving your cloister. It takes effect at your next Workday Start, Tue 6 Jan at 9:00 AM."
    );
    let CloisterPage::Inside { friends, .. } =
        screen.page(&Zone::Utc, &CloisterSettings::default())
    else {
        panic!()
    };
    assert_eq!(
        friends[0].leaving.as_deref(),
        Some("You're leaving. It takes effect Tue 6 Jan at 9:00 AM.")
    );
}

#[test]
fn a_removed_friend_is_told() {
    let fake = Fake::default();
    fake.view.borrow_mut().removed_at = Some(t("2026-01-07T10:00:00Z"));
    let mut screen = CloisterScreen::default();
    screen.refresh(&fake);
    assert_eq!(
        screen.page(&Zone::Utc, &CloisterSettings::default()),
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

fn inside_friends(fake: &Fake) -> Vec<cloister_app_model::FriendRow> {
    let mut screen = CloisterScreen::default();
    screen.refresh(fake);
    match screen.page(&Zone::Utc, &CloisterSettings::default()) {
        CloisterPage::Inside { friends, .. } => friends,
        other => panic!("inside, got {other:?}"),
    }
}

#[test]
fn every_line_the_backend_picks_has_copy_about_the_day() {
    for kind in ["locked_in", "fell_off"] {
        let lines: Vec<&str> = (1..=6)
            .map(|i| {
                VerdictLine::from_key(&format!("{kind}_{i}"))
                    .unwrap()
                    .words()
            })
            .collect();
        for (i, line) in lines.iter().enumerate() {
            assert!(!line.is_empty());
            assert!(!lines[..i].contains(line), "{kind}: {line} is used twice");
            let words: Vec<String> = line
                .split(|c: char| !c.is_alphabetic() && c != '\'')
                .map(str::to_lowercase)
                .collect();
            for person in ["you", "you're", "your", "they", "slacker", "lazy"] {
                assert!(
                    !words.iter().any(|w| w == person),
                    "about the day, not the person: {line}"
                );
            }
        }
    }
    // A key this build doesn't know yet still reads as a line of its kind.
    assert_eq!(
        VerdictLine::from_key("locked_in_99"),
        Some(VerdictLine::LockedIn(99))
    );
    assert!(!VerdictLine::LockedIn(99).words().is_empty());
    assert_eq!(VerdictLine::from_key("something_new"), None);
    // A Rest Day has no verdict, so no line.
    assert_eq!(VerdictLine::from_key("rest_day_1"), None);
}

#[test]
fn the_cloister_view_shows_each_friends_latest_verdict_line_and_streak() {
    let mut ada = friend("a", "Ada", true, true);
    ada.streak = 3;
    ada.receipts = vec![
        workday(
            "2026-01-09",
            Verdict::LockedIn,
            "locked_in_2",
            (80, 100),
            ReceiptRitual::Completed,
            true,
        ),
        rest_day("2026-01-04"),
    ];
    let mut ben = friend("b", "Ben", false, false);
    ben.receipts = vec![workday(
        "2026-01-09",
        Verdict::FellOff,
        "fell_off_5",
        (45, 0),
        ReceiptRitual::Missed,
        false,
    )];
    let cy = friend("c", "Cy", false, false);
    let friends = inside_friends(&Fake::inside(vec![ada, ben, cy], vec![]));

    let ada = &friends[0];
    assert_eq!(ada.streak, "Streak 3");
    let latest = ada.latest.clone().unwrap();
    assert_eq!(latest.verdict, ReceiptVerdict::LockedIn);
    assert_eq!(latest.verdict.label(), "Locked In");
    assert_eq!(latest.date, "Fri 9 Jan");
    assert_eq!(latest.line, Some(VerdictLine::LockedIn(2).words()));
    assert_eq!(
        latest.details,
        [
            "1h 20m of 1h 40m deep",
            "Ritual done",
            "Used the Shutdown Delay"
        ]
    );
    // The Receipt history, newest first, Rest Days included.
    let history: Vec<_> = ada
        .history
        .iter()
        .map(|r| (r.date.as_str(), r.verdict.label()))
        .collect();
    assert_eq!(
        history,
        [("Fri 9 Jan", "Locked In"), ("Sun 4 Jan", "Rest Day")]
    );
    assert_eq!(ada.history[1].line, None, "a Rest Day gets no verdict line");
    assert!(ada.history[1].details.is_empty());

    let ben = friends[1].latest.clone().unwrap();
    assert_eq!(ben.verdict.label(), "Fell Off");
    assert_eq!(ben.details, ["45m deep, nothing planned", "Missed Ritual"]);
    assert_eq!(friends[1].streak, "Streak 0");

    assert_eq!(friends[2].latest, None, "no day of Cy's has closed yet");
    assert!(friends[2].history.is_empty());
}

#[test]
fn the_weekly_view_shows_each_friends_week_in_cloister_order() {
    let mut ada = friend("a", "Ada", true, true);
    ada.week = Some(WeekFigures {
        week_start: "2026-01-05".parse().unwrap(),
        locked_in: 1,
        workdays: 5,
        missed_rituals: 2,
        shutdown_delays: 1,
        breaches: 0,
    });
    let mut ben = friend("b", "Ben", false, false);
    ben.week = Some(WeekFigures {
        week_start: "2026-01-05".parse().unwrap(),
        locked_in: 4,
        workdays: 4,
        missed_rituals: 0,
        shutdown_delays: 0,
        breaches: 1,
    });
    let friends = inside_friends(&Fake::inside(vec![ada, ben], vec![]));
    let ada = friends[0].week.clone().unwrap();
    assert_eq!(ada.week_of, "Week of Mon 5 Jan");
    assert_eq!(ada.locked_in, "1 of 5 Workdays Locked In");
    assert_eq!(
        [ada.missed_rituals, ada.shutdown_delays, ada.breaches],
        ["2 Missed Rituals", "1 Shutdown Delay", "0 Breaches"]
    );
    // Not ranked: Ben's better week stays in his place.
    let ben = friends[1].week.clone().unwrap();
    assert_eq!(ben.locked_in, "4 of 4 Workdays Locked In");
    assert_eq!(ben.breaches, "1 Breach");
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

fn inside_rows(screen: &CloisterScreen) -> Vec<FriendRow> {
    match screen.page(&Zone::Utc, &CloisterSettings::default()) {
        CloisterPage::Inside { friends, .. } => friends,
        other => panic!("inside: {other:?}"),
    }
}

#[test]
fn each_friend_appears_as_their_cat_in_the_backends_pose() {
    let mut ada = friend("a", "Ada", true, false);
    ada.pose = Pose::Deep;
    let mut ben = friend("b", "Ben", false, true);
    ben.pose = Pose::Away;
    let fake = Fake::inside(vec![ada, ben], vec![]);
    let mut screen = CloisterScreen::default();
    screen.refresh(&fake);
    let rows = inside_rows(&screen);
    assert_eq!(rows[0].cat.pose, Pose::Deep);
    assert_eq!(rows[0].cat.art, "cat-deep");
    assert_eq!(rows[0].cat.caption, "Ada's Cat: in a Deep Session");
    assert_eq!(rows[1].cat.art, "cat-away");
    assert_eq!(rows[1].cat.caption, "Ben's Cat: out of view");
    assert_eq!(rows[0].cat_name, None);
    // Every pose has its own placeholder art, and none is about failing.
    let poses = [
        Pose::Deep,
        Pose::Belled,
        Pose::Asleep,
        Pose::Calm,
        Pose::Away,
        Pose::Idle,
    ];
    let arts: std::collections::BTreeSet<_> = poses.iter().map(|&p| cat("Ada", p).art).collect();
    assert_eq!(arts.len(), poses.len());
}

#[test]
fn a_friends_cat_shows_by_its_name_once_they_named_it() {
    let mut ada = friend("a", "Ada", true, false);
    ada.pose = Pose::Asleep;
    ada.cat_name = Some("Pumpkin".into());
    let ben = friend("b", "Ben", false, true);
    let fake = Fake::inside(vec![ada, ben], vec![]);
    let mut screen = CloisterScreen::default();
    screen.refresh(&fake);
    let rows = inside_rows(&screen);
    assert_eq!(rows[0].cat_name.as_deref(), Some("Pumpkin"));
    assert_eq!(rows[0].cat.caption, "Ada's Cat, Pumpkin: asleep");
    assert_eq!(rows[1].cat_name, None);
    assert_eq!(rows[1].cat.caption, "Ben's Cat: around");
}

#[test]
fn the_bell_rings_only_on_a_friends_fell_off_receipt_and_once() {
    let mut ben = friend("b", "Ben", false, false);
    ben.receipts = vec![
        rest_day("2026-01-10"),
        workday(
            "2026-01-09",
            Verdict::FellOff,
            "fell_off_2",
            (10, 60),
            ReceiptRitual::Missed,
            false,
        ),
        workday(
            "2026-01-08",
            Verdict::LockedIn,
            "locked_in_1",
            (60, 60),
            ReceiptRitual::Completed,
            false,
        ),
        workday(
            "2026-01-07",
            Verdict::FellOff,
            "fell_off_3",
            (0, 60),
            ReceiptRitual::Completed,
            false,
        ),
    ];
    ben.you_rang = vec!["2026-01-07".parse().unwrap()];
    let mut ada = friend("a", "Ada", true, true);
    ada.receipts = vec![workday(
        "2026-01-09",
        Verdict::FellOff,
        "fell_off_1",
        (0, 60),
        ReceiptRitual::Missed,
        false,
    )];
    let fake = Fake::inside(vec![ada, ben], vec![]);
    let mut screen = CloisterScreen::default();
    screen.refresh(&fake);
    let rows = inside_rows(&screen);
    assert_eq!(rows[0].history[0].bell, BellState::None, "not your own");
    let bells: Vec<_> = rows[1].history.iter().map(|r| r.bell).collect();
    assert_eq!(
        bells,
        [
            BellState::None,
            BellState::Ring,
            BellState::None,
            BellState::Rung
        ]
    );

    screen.ring(&fake, "b", "2026-01-09".parse().unwrap());
    assert_eq!(
        fake.sent.borrow().last(),
        Some(&CloisterCommand::RingBell {
            friend: "b".into(),
            date: "2026-01-09".parse().unwrap()
        })
    );
    let notice = screen.notice.clone().unwrap();
    assert_eq!(notice.kind, NoticeKind::Recorded);
    assert_eq!(notice.text, "You rang Ben's Bell.");

    *fake.refuse.borrow_mut() = Some("bell_already_rung".into());
    screen.ring(&fake, "b", "2026-01-09".parse().unwrap());
    assert!(screen.notice.clone().unwrap().text.contains("already rung"));
    *fake.refuse.borrow_mut() = Some("bell_not_allowed".into());
    screen.ring(&fake, "b", "2026-01-08".parse().unwrap());
    assert!(screen.notice.clone().unwrap().text.contains("Fell Off"));
}

fn bell(by: &str, date: &str, rung_at: &str) -> Bell {
    Bell {
        by: by.into(),
        date: date.parse().unwrap(),
        rung_at: t(rung_at),
    }
}

fn rung(bells: Vec<Bell>) -> CloisterView {
    CloisterView {
        bells,
        ..CloisterView::default()
    }
}

#[test]
fn being_rung_is_a_notification_naming_who_rang_once() {
    let dir = tempfile::tempdir().unwrap();
    let log = BellLog::new(dir.path().join("notified-bells"));
    let ben = bell("Ben", "2026-01-09", "2026-01-10T10:00:00Z");
    assert!(log.notifications(&CloisterView::default()).is_empty());
    assert_eq!(
        log.notifications(&rung(vec![ben.clone()])),
        ["Ben rang your Bell for Fri 9 Jan."]
    );
    assert!(log.notifications(&rung(vec![ben.clone()])).is_empty());
    // A second Bell on the same Receipt, by someone else.
    let cy = bell("Cy", "2026-01-09", "2026-01-10T11:00:00Z");
    assert_eq!(
        log.notifications(&rung(vec![cy, ben])),
        ["Cy rang your Bell for Fri 9 Jan."]
    );
}

#[test]
fn a_bell_rung_while_the_app_was_closed_notifies_at_the_next_start() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("notified-bells");
    let ben = bell("Ben", "2026-01-08", "2026-01-09T10:00:00Z");
    assert_eq!(
        BellLog::new(&path)
            .notifications(&rung(vec![ben.clone()]))
            .len(),
        1
    );
    // The app quits; Ada rings; the app starts again and reads the view for the first time.
    let ada = bell("Ada", "2026-01-09", "2026-01-10T08:00:00Z");
    let again = BellLog::new(&path);
    assert_eq!(
        again.notifications(&rung(vec![ada, ben])),
        ["Ada rang your Bell for Fri 9 Jan."],
        "the Bell already notified before quitting isn't repeated"
    );
}

#[test]
fn a_view_read_elsewhere_replaces_the_screens_without_a_refresh() {
    let fake = Fake::inside(vec![friend("a", "Ada", true, true)], vec![]);
    let mut screen = CloisterScreen::default();
    screen.refresh(&fake);
    let mut later = fake.view.borrow().clone();
    later.cloister.as_mut().unwrap().friends[0].pose = Pose::Calm;
    screen.set_view(later);
    assert_eq!(inside_rows(&screen)[0].cat.pose, Pose::Calm);
}
