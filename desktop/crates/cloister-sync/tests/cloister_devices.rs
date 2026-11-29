//! A cloister through signed-in Devices over HTTP, as the desktop app uses it, against a local
//! Supabase (`backend/scripts/test.sh`). The time-dependent rules are in cloister_membership.rs.

mod common;

use std::path::Path;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use cloister_core::Command;
use cloister_sync::{
    CloisterCommand, CommandOutcome, Device, DeviceInfo, GardenCommand, GardenSharing,
    InvitePreview, Platform, Pose, SyncEvent, SyncOptions, SyncStatus, Verdict,
};

fn signed_in(dir: &Path, name: &str) -> Device {
    let backend = common::backend();
    let device = Device::open(
        backend.clone(),
        dir.join(format!("{name}.sqlite")),
        DeviceInfo {
            name: format!("{name}'s Mac"),
            platform: Platform::Macos,
        },
    )
    .unwrap();
    let email = common::unique_email(name);
    device.sign_in(common::sign_in(&backend, &email)).unwrap();
    std::thread::sleep(Duration::from_millis(1100)); // one sign-in email per second
    device
}

/// The raw JSON of `rpc` as `device`'s account, to check what never leaves the backend.
fn raw(device: &Device, rpc: &str) -> String {
    let backend = common::backend();
    ureq::post(&format!("{}/rest/v1/rpc/{rpc}", backend.url()))
        .set("apikey", backend.anon_key())
        .set(
            "Authorization",
            &format!("Bearer {}", device.access_token().unwrap()),
        )
        .send_json(serde_json::json!({}))
        .unwrap()
        .into_string()
        .unwrap()
}

#[test]
#[ignore = "needs a local Supabase; run backend/scripts/test.sh"]
fn friends_join_with_an_invite_and_the_host_removes_one() {
    let dir = tempfile::tempdir().unwrap();
    let (ada, ben, cy) = (
        signed_in(dir.path(), "ada"),
        signed_in(dir.path(), "ben"),
        signed_in(dir.path(), "cy"),
    );
    assert_eq!(ada.cloister().unwrap().cloister, None);
    let start = CloisterCommand::StartCloister {
        display_name: "Ada".into(),
    };
    assert_eq!(ada.send_cloister(&start).unwrap(), CommandOutcome::Accepted);
    ada.send_cloister(&CloisterCommand::CreateInvite).unwrap();
    let token = ada.cloister().unwrap().cloister.unwrap().invites[0]
        .token
        .clone();

    match ben.preview_invite(&token).unwrap() {
        InvitePreview::Open { friends, .. } => {
            assert_eq!(friends.len(), 1);
            assert_eq!(friends[0].display_name, "Ada");
            assert!(friends[0].host);
        }
        other => panic!("{other:?}"),
    }
    let accept = CloisterCommand::AcceptInvite {
        token: token.clone(),
        display_name: "Ben".into(),
    };
    assert_eq!(
        ben.send_cloister(&accept).unwrap(),
        CommandOutcome::Accepted
    );

    // Ben's Intent stays his, whatever the cloister reads.
    ben.send(&Command::StartBlock {
        block_id: cloister_sync::new_block_id(),
        minutes: 30,
        deep: true,
        blocklists: vec![],
        confirm_long: false,
        client_time: None,
        intent: Some("Secret thesis chapter".into()),
        extra_domains: vec![],
        extra_apps: vec![],
    })
    .unwrap();
    let seen_by_ada = raw(&ada, "cloister_view");
    assert!(seen_by_ada.contains("Ben"), "{seen_by_ada}");
    assert!(!seen_by_ada.contains("Secret thesis"), "{seen_by_ada}");

    let view = ada.cloister().unwrap().cloister.unwrap();
    let names: Vec<_> = view
        .friends
        .iter()
        .map(|f| f.display_name.as_str())
        .collect();
    assert_eq!(names, ["Ada", "Ben"]);
    assert!(view.friends[0].you && view.friends[0].host);
    assert_eq!(cy.cloister().unwrap().cloister, None, "not a Friend");
    assert_eq!(
        cy.preview_invite("nonsense").unwrap(),
        InvitePreview::Refused {
            reason: "invite_invalid".into()
        }
    );

    let remove = CloisterCommand::RemoveFriend {
        account: view.friends[1].account.clone(),
    };
    assert_eq!(
        ben.send_cloister(&remove).unwrap(),
        CommandOutcome::Rejected {
            reason: "not_host".into()
        }
    );
    assert_eq!(
        ada.send_cloister(&remove).unwrap(),
        CommandOutcome::Accepted
    );
    let bens = ben.cloister().unwrap();
    assert_eq!(bens.cloister, None);
    assert!(bens.removed_at.is_some(), "Ben is told");
    ben.send_cloister(&CloisterCommand::DismissRemovalNotice)
        .unwrap();
    assert_eq!(ben.cloister().unwrap().removed_at, None);

    assert_eq!(
        ada.send_cloister(&CloisterCommand::LeaveCloister).unwrap(),
        CommandOutcome::Accepted
    );
    let me = &ada.cloister().unwrap().cloister.unwrap().friends[0];
    assert!(
        me.leaving_at.is_some(),
        "leaving waits for the next Workday Start"
    );
}

/// Realtime only: no periodic pulls, so only a pushed change can reach the Device.
fn realtime_only() -> SyncOptions {
    SyncOptions {
        poll_every: Duration::from_secs(3600),
        ..SyncOptions::default()
    }
}

fn wait_online(device: &Device) {
    let deadline = Instant::now() + Duration::from_secs(15);
    while device.sync_status() != SyncStatus::Online {
        assert!(Instant::now() < deadline, "timed out going online");
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Wait for Realtime to say the cloister changed.
fn cloister_changed(events: &Receiver<SyncEvent>) {
    let deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < deadline {
        if let Ok(SyncEvent::CloisterChanged) = events.recv_timeout(Duration::from_millis(200)) {
            return;
        }
    }
    panic!("no cloister change arrived over Realtime");
}

#[test]
#[ignore = "needs a local Supabase; run backend/scripts/test.sh"]
fn a_new_receipt_and_a_bell_reach_the_other_friend_over_realtime() {
    let dir = tempfile::tempdir().unwrap();
    let (ada, ben) = (signed_in(dir.path(), "ada"), signed_in(dir.path(), "ben"));
    let start = CloisterCommand::StartCloister {
        display_name: "Ada".into(),
    };
    ada.send_cloister(&start).unwrap();
    ada.send_cloister(&CloisterCommand::CreateInvite).unwrap();
    let token = ada.cloister().unwrap().cloister.unwrap().invites[0]
        .token
        .clone();
    let accept = CloisterCommand::AcceptInvite {
        token,
        display_name: "Ben".into(),
    };
    assert_eq!(
        ben.send_cloister(&accept).unwrap(),
        CommandOutcome::Accepted
    );
    let friends = ben.cloister().unwrap().cloister.unwrap().friends;
    let (ada_id, ben_id) = (friends[0].account.clone(), friends[1].account.clone());

    // Givens, as if from days ago: both joined three days back, and every day is a Workday for
    // Ada with a ritual due at 00:01 UTC, so the ritual of today (UTC, two minutes ago) is due.
    let mut db = common::friends::connect();
    db.batch_execute(&format!(
        "begin;
         set local session_replication_role = replica;
         update public.cloister_memberships set joined_at = now() - interval '3 days'
           where user_id in ('{ada_id}', '{ben_id}');
         update public.accounts set time_zone = 'UTC' where user_id = '{ada_id}';
         insert into public.settings (user_id, workdays, workday_start, shutdown_time, settings_since)
           values ('{ada_id}', '{{1,2,3,4,5,6,7}}', '00:00', '00:01', now() - interval '3 days');
         commit;"
    ))
    .unwrap();

    let bens_sync = ben.start_sync(realtime_only());
    wait_online(&ben);
    let bens_events = ben.events();
    let ritual_day: String = db
        .query_one(
            "select to_char(((now() - interval '2 minutes') at time zone 'UTC')::date, 'YYYY-MM-DD')",
            &[],
        )
        .unwrap()
        .get(0);
    // Ada's ritual completion reaches the backend, as a given: the guard that checks the
    // whole ritual (Loose Ends, tomorrow's plan, the typed words) is set aside for this one
    // transaction only, and every other trigger runs as it would for her command.
    db.batch_execute(&format!(
        "begin;
         alter table public.rituals disable trigger ritual_inserting;
         insert into public.rituals (user_id, date, completed_at)
           values ('{ada_id}', '{ritual_day}', now() - interval '1 second');
         alter table public.rituals enable trigger ritual_inserting;
         commit;"
    ))
    .unwrap();
    cloister_changed(&bens_events);
    let view = ben.cloister().unwrap().cloister.unwrap();
    let adas = view
        .friends
        .iter()
        .find(|f| f.display_name == "Ada")
        .unwrap();
    let receipt = adas.receipts.first().expect("Ada's new Receipt");
    assert_eq!(receipt.date.to_string(), ritual_day);
    assert_eq!(
        receipt.verdict,
        Some(Verdict::FellOff),
        "nothing was planned"
    );

    let adas_sync = ada.start_sync(realtime_only());
    wait_online(&ada);
    let adas_events = ada.events();
    let ring = CloisterCommand::RingBell {
        friend: ada_id.clone(),
        date: receipt.date,
    };
    assert_eq!(ben.send_cloister(&ring).unwrap(), CommandOutcome::Accepted);
    cloister_changed(&adas_events);
    let adas_view = ada.cloister().unwrap();
    assert_eq!(adas_view.bells.len(), 1);
    assert_eq!(adas_view.bells[0].by, "Ben");
    assert_eq!(adas_view.bells[0].date, receipt.date);
    // Everyone sees her Cat's ears up.
    cloister_changed(&bens_events);
    let seen = ben.cloister().unwrap().cloister.unwrap().friends;
    assert_eq!(seen[0].pose, Pose::Belled);
    adas_sync.stop();
    bens_sync.stop();
}

#[test]
#[ignore = "needs a local Supabase; run backend/scripts/test.sh"]
fn a_device_reads_its_own_garden() {
    let dir = tempfile::tempdir().unwrap();
    let (ada, ben) = (signed_in(dir.path(), "ada"), signed_in(dir.path(), "ben"));
    // A Deep Session under way: not a whole Deep Hour yet, so nothing has grown.
    ada.send(&Command::StartBlock {
        block_id: cloister_sync::new_block_id(),
        minutes: 30,
        deep: true,
        blocklists: vec![],
        confirm_long: false,
        client_time: None,
        intent: None,
        extra_domains: vec![],
        extra_apps: vec![],
    })
    .unwrap();
    let garden = ada.garden().unwrap();
    assert!(garden.deep_minutes < 60, "{garden:?}");
    assert!(garden.pieces.is_empty() && garden.milestones.is_empty());
    assert!(garden.this_week.is_empty());
    assert_eq!(ben.garden().unwrap(), cloister_sync::Garden::default());
}

#[test]
#[ignore = "needs a local Supabase; run backend/scripts/test.sh"]
fn a_device_opens_a_friends_garden_only_while_they_share_it() {
    let dir = tempfile::tempdir().unwrap();
    let (ada, ben) = (signed_in(dir.path(), "ada"), signed_in(dir.path(), "ben"));
    ada.send_cloister(&CloisterCommand::StartCloister {
        display_name: "Ada".into(),
    })
    .unwrap();
    ada.send_cloister(&CloisterCommand::CreateInvite).unwrap();
    let token = ada.cloister().unwrap().cloister.unwrap().invites[0]
        .token
        .clone();
    ben.send_cloister(&CloisterCommand::AcceptInvite {
        token,
        display_name: "Ben".into(),
    })
    .unwrap();
    let ada_id = ada.cloister().unwrap().cloister.unwrap().friends[0]
        .account
        .clone();

    assert_eq!(ben.friend_garden(&ada_id).unwrap(), None, "off by default");
    assert_eq!(ada.account_id(), Some(ada_id.clone()));
    assert_eq!(ben.garden_sharing().unwrap(), GardenSharing::default());

    assert_eq!(
        ada.send_garden(GardenCommand::ShareGarden).unwrap(),
        CommandOutcome::Accepted
    );
    let ada_shares = GardenSharing {
        you: true,
        friends: vec![],
    };
    assert_eq!(ada.garden_sharing().unwrap(), ada_shares);
    let ben_sees = GardenSharing {
        you: false,
        friends: vec![ada_id.clone()],
    };
    assert_eq!(ben.garden_sharing().unwrap(), ben_sees);
    assert_eq!(
        ben.friend_garden(&ada_id).unwrap(),
        Some(ada.garden().unwrap())
    );

    ada.send_garden(GardenCommand::StopSharingGarden).unwrap();
    assert_eq!(ben.friend_garden(&ada_id).unwrap(), None);
    assert_eq!(ben.garden_sharing().unwrap(), GardenSharing::default());
}
