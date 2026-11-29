//! A cloister through signed-in Devices over HTTP, as the desktop app uses it, against a local
//! Supabase (`backend/scripts/test.sh`). The time-dependent rules are in cloister_membership.rs.

mod common;

use std::path::Path;
use std::time::Duration;

use cloister_core::Command;
use cloister_sync::{
    CloisterCommand, CommandOutcome, Device, DeviceInfo, GarthCommand, GarthSharing, InvitePreview,
    Platform,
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
        display_name: Some("Ada".into()),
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
        display_name: Some("Ben".into()),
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

#[test]
#[ignore = "needs a local Supabase; run backend/scripts/test.sh"]
fn a_device_reads_its_own_garth() {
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
    let garth = ada.garth().unwrap();
    assert!(garth.deep_minutes < 60, "{garth:?}");
    assert!(garth.pieces.is_empty() && garth.milestones.is_empty());
    assert!(garth.this_week.is_empty());
    assert_eq!(ben.garth().unwrap(), cloister_sync::Garth::default());
}

#[test]
#[ignore = "needs a local Supabase; run backend/scripts/test.sh"]
fn a_device_opens_a_friends_garth_only_while_they_share_it() {
    let dir = tempfile::tempdir().unwrap();
    let (ada, ben) = (signed_in(dir.path(), "ada"), signed_in(dir.path(), "ben"));
    ada.send_cloister(&CloisterCommand::StartCloister { display_name: None })
        .unwrap();
    ada.send_cloister(&CloisterCommand::CreateInvite).unwrap();
    let token = ada.cloister().unwrap().cloister.unwrap().invites[0]
        .token
        .clone();
    ben.send_cloister(&CloisterCommand::AcceptInvite {
        token,
        display_name: None,
    })
    .unwrap();
    let ada_id = ada.cloister().unwrap().cloister.unwrap().friends[0]
        .account
        .clone();

    assert_eq!(ben.friend_garth(&ada_id).unwrap(), None, "off by default");
    assert_eq!(ada.account_id(), Some(ada_id.clone()));
    assert_eq!(ben.garth_sharing().unwrap(), GarthSharing::default());

    assert_eq!(
        ada.send_garth(GarthCommand::ShareGarth).unwrap(),
        CommandOutcome::Accepted
    );
    let ada_shares = GarthSharing {
        you: true,
        friends: vec![],
    };
    assert_eq!(ada.garth_sharing().unwrap(), ada_shares);
    let ben_sees = GarthSharing {
        you: false,
        friends: vec![ada_id.clone()],
    };
    assert_eq!(ben.garth_sharing().unwrap(), ben_sees);
    assert_eq!(
        ben.friend_garth(&ada_id).unwrap(),
        Some(ada.garth().unwrap())
    );

    ada.send_garth(GarthCommand::StopSharingGarth).unwrap();
    assert_eq!(ben.friend_garth(&ada_id).unwrap(), None);
    assert_eq!(ben.garth_sharing().unwrap(), GarthSharing::default());
}
