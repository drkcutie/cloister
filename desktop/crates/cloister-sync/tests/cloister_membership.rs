//! A cloister's membership against a local Supabase (`backend/scripts/test.sh`), with several
//! accounts at once (Seam 2): starting one, invites, joining, leaving at the next Workday Start,
//! removal by the Host, Host succession, the cloister ending, account deletion, and row-level
//! security. Rules that depend on time pin server time inside one rolled-back transaction
//! ([`common::friends::Accounts`]); the last test goes through the Device API over HTTP.

mod common;

use common::friends::{connect, Accounts};
use serde_json::json;

#[test]
#[ignore = "needs a local Supabase; run backend/scripts/test.sh"]
fn a_friend_starts_a_cloister_and_brings_another_in_with_an_invite() {
    let mut client = connect();
    let mut db = Accounts::begin(&mut client);
    let (ada, ben) = (db.new_account("ada"), db.new_account("ben"));
    db.at("2026-01-05T09:00:00Z");
    let token = db.start_with_invite(&ada);
    assert_eq!(db.friend_names(), ["ada"]);
    assert_eq!(db.host_name().as_deref(), Some("ada"));
    let invite = db.view()["cloister"]["invites"][0].clone();
    assert_eq!(invite["expires_at"], "2026-01-12T09:00:00Z", "7 days");
    assert!(token.len() >= 32, "unguessable: {token}");

    // Before accepting, Ben sees who is in it.
    db.act_as(&ben);
    assert_eq!(db.view()["cloister"], json!(null));
    let preview = db.preview(&token);
    assert_eq!(preview["outcome"], "accepted", "{preview}");
    assert_eq!(
        preview["friends"],
        json!([{"display_name": "ada", "host": true}])
    );
    assert_eq!(preview["you"]["display_name"], "ben");

    db.join(&ben, &token);
    assert_eq!(db.friend_names(), ["ada", "ben"]);
    db.act_as(&ada);
    assert_eq!(db.friend_names(), ["ada", "ben"], "everyone sees everyone");
    let view = db.view();
    let friends = view["cloister"]["friends"].as_array().unwrap();
    assert_eq!(friends[0]["you"], true);
    assert_eq!(friends[1]["you"], false);
    assert_eq!(friends[1]["account"], ben.as_str());
    assert_eq!(friends[1]["joined_at"], "2026-01-05T09:00:00Z");
    assert_eq!(friends[1]["leaving_at"], json!(null));
}

#[test]
#[ignore = "needs a local Supabase; run backend/scripts/test.sh"]
fn a_display_name_can_be_chosen_when_starting_or_joining() {
    let mut client = connect();
    let mut db = Accounts::begin(&mut client);
    let (ada, ben) = (db.new_account("ada"), db.new_account("ben"));
    db.act_as(&ada);
    db.expect(
        json!({"type": "start_cloister", "display_name": "  Ada L.  "}),
        None,
    );
    let token = db.invite(&ada);
    db.act_as(&ben);
    db.expect(
        json!({"type": "accept_invite", "token": token, "display_name": ""}),
        Some("invalid_command"),
    );
    db.expect(
        json!({"type": "accept_invite", "token": token, "display_name": "Benedict"}),
        None,
    );
    assert_eq!(db.friend_names(), ["Ada L.", "Benedict"]);
}

#[test]
#[ignore = "needs a local Supabase; run backend/scripts/test.sh"]
fn an_invite_expires_after_seven_days_and_a_made_up_one_is_invalid() {
    let mut client = connect();
    let mut db = Accounts::begin(&mut client);
    let (ada, ben, cy) = (
        db.new_account("ada"),
        db.new_account("ben"),
        db.new_account("cy"),
    );
    db.at("2026-01-05T09:00:00Z");
    let token = db.start_with_invite(&ada);
    db.at("2026-01-12T08:59:59Z");
    db.join(&ben, &token);
    db.at("2026-01-12T09:00:00Z");
    db.act_as(&cy);
    assert_eq!(db.preview(&token)["reason"], "invite_expired");
    db.expect(
        json!({"type": "accept_invite", "token": token}),
        Some("invite_expired"),
    );
    let made_up = "0123456789abcdef0123456789abcdef";
    assert_eq!(db.preview(made_up)["reason"], "invite_invalid");
    db.expect(
        json!({"type": "accept_invite", "token": made_up}),
        Some("invite_invalid"),
    );
    // Any Friend can create an invite, not only the Host.
    let from_ben = db.invite(&ben);
    db.join(&cy, &from_ben);
    assert_eq!(db.friend_names(), ["ada", "ben", "cy"]);
}

#[test]
#[ignore = "needs a local Supabase; run backend/scripts/test.sh"]
fn a_cloister_holds_at_most_eight_friends() {
    let mut client = connect();
    let mut db = Accounts::begin(&mut client);
    let host = db.new_account("host");
    let token = db.start_with_invite(&host);
    for i in 1..8 {
        let friend = db.new_account(&format!("friend{i}"));
        db.join(&friend, &token);
    }
    assert_eq!(db.friend_names().len(), 8);
    let ninth = db.new_account("ninth");
    db.act_as(&ninth);
    assert_eq!(db.preview(&token)["reason"], "cloister_full");
    db.expect(
        json!({"type": "accept_invite", "token": token}),
        Some("cloister_full"),
    );
    assert_eq!(db.view()["cloister"], json!(null));
}

#[test]
#[ignore = "needs a local Supabase; run backend/scripts/test.sh"]
fn a_person_belongs_to_at_most_one_cloister() {
    let mut client = connect();
    let mut db = Accounts::begin(&mut client);
    let (ada, ben) = (db.new_account("ada"), db.new_account("ben"));
    let token = db.start_with_invite(&ada);
    db.act_as(&ben);
    db.expect(json!({"type": "start_cloister"}), None);
    assert_eq!(db.preview(&token)["reason"], "already_in_cloister");
    db.expect(
        json!({"type": "accept_invite", "token": token}),
        Some("already_in_cloister"),
    );
    db.expect(
        json!({"type": "start_cloister"}),
        Some("already_in_cloister"),
    );
    db.act_as(&ada);
    db.expect(
        json!({"type": "accept_invite", "token": token}),
        Some("already_in_cloister"),
    );
}

#[test]
#[ignore = "needs a local Supabase; run backend/scripts/test.sh"]
fn only_a_friend_can_invite_leave_or_remove() {
    let mut client = connect();
    let mut db = Accounts::begin(&mut client);
    let (ada, ben, cy) = (
        db.new_account("ada"),
        db.new_account("ben"),
        db.new_account("cy"),
    );
    let token = db.start_with_invite(&ada);
    db.join(&ben, &token);
    db.act_as(&cy);
    db.expect(json!({"type": "create_invite"}), Some("not_a_friend"));
    db.expect(json!({"type": "leave_cloister"}), Some("not_a_friend"));
    db.expect(
        json!({"type": "remove_friend", "account": ben}),
        Some("not_a_friend"),
    );
    // Only the Host removes, and only a Friend of their own cloister.
    db.act_as(&ben);
    db.expect(
        json!({"type": "remove_friend", "account": ada}),
        Some("not_host"),
    );
    db.act_as(&ada);
    db.expect(
        json!({"type": "remove_friend", "account": cy}),
        Some("not_a_friend"),
    );
    db.expect(
        json!({"type": "remove_friend", "account": "not-a-uuid"}),
        Some("invalid_command"),
    );
}

#[test]
#[ignore = "needs a local Supabase; run backend/scripts/test.sh"]
fn the_host_removes_a_friend_at_once_and_the_removed_friend_is_told() {
    let mut client = connect();
    let mut db = Accounts::begin(&mut client);
    let (ada, ben) = (db.new_account("ada"), db.new_account("ben"));
    db.at("2026-01-05T09:00:00Z");
    let token = db.start_with_invite(&ada);
    db.join(&ben, &token);
    db.at("2026-01-05T10:00:00Z");
    db.act_as(&ada);
    db.expect(json!({"type": "remove_friend", "account": ben}), None);
    assert_eq!(db.friend_names(), ["ada"]);

    db.act_as(&ben);
    let view = db.view();
    assert_eq!(view["cloister"], json!(null));
    assert_eq!(view["removed_at"], "2026-01-05T10:00:00Z");
    // A former Friend sees nothing of the cloister.
    for table in ["cloisters", "cloister_memberships", "cloister_invites"] {
        assert_eq!(db.visible_rows(table), 0, "{table}");
    }
    db.expect(json!({"type": "dismiss_removal_notice"}), None);
    assert_eq!(db.view()["removed_at"], json!(null));
}

#[test]
#[ignore = "needs a local Supabase; run backend/scripts/test.sh"]
fn leaving_takes_effect_at_the_leavers_next_workday_start_in_their_own_time_zone() {
    let mut client = connect();
    let mut db = Accounts::begin(&mut client);
    let (ada, ben) = (db.new_account("ada"), db.new_account("ben"));
    db.at("2026-01-05T09:00:00Z");
    // Ben works Mon–Fri from 09:00 in Tokyo; Ada keeps UTC and no settings.
    db.settings(&ben, "Asia/Tokyo", &[1, 2, 3, 4, 5], "09:00", "17:00");
    let token = db.start_with_invite(&ada);
    db.join(&ben, &token);

    // Friday 21:00 in Tokyo: the next Workday Start is Monday 09:00 Tokyo (00:00 UTC).
    db.at("2026-01-09T12:00:00Z");
    db.act_as(&ben);
    db.expect(json!({"type": "leave_cloister"}), None);
    db.expect(json!({"type": "leave_cloister"}), None);
    db.act_as(&ada);
    let view = db.view();
    assert_eq!(
        view["cloister"]["friends"][1]["leaving_at"], "2026-01-12T00:00:00Z",
        "the cloister sees Ben is leaving"
    );

    db.at("2026-01-11T23:59:59Z");
    assert_eq!(db.friend_names(), ["ada", "ben"], "still a full Friend");
    db.act_as(&ben);
    assert_eq!(db.friend_names(), ["ada", "ben"]);

    db.at("2026-01-12T00:00:00Z");
    assert_eq!(db.view()["cloister"], json!(null));
    assert_eq!(
        db.view()["removed_at"],
        json!(null),
        "leaving isn't removal"
    );
    assert_eq!(db.visible_rows("cloister_memberships"), 0);
    db.act_as(&ada);
    assert_eq!(db.friend_names(), ["ada"]);
}

#[test]
#[ignore = "needs a local Supabase; run backend/scripts/test.sh"]
fn without_settings_leaving_takes_effect_at_the_next_local_midnight() {
    let mut client = connect();
    let mut db = Accounts::begin(&mut client);
    let (ada, ben) = (db.new_account("ada"), db.new_account("ben"));
    db.at("2026-01-05T09:00:00Z");
    let token = db.start_with_invite(&ada);
    db.join(&ben, &token);
    db.act_as(&ben);
    db.expect(json!({"type": "leave_cloister"}), None);
    assert_eq!(
        db.view()["cloister"]["friends"][1]["leaving_at"],
        "2026-01-06T00:00:00Z"
    );
}

#[test]
#[ignore = "needs a local Supabase; run backend/scripts/test.sh"]
fn when_the_hosts_membership_ends_the_longest_standing_friend_becomes_host() {
    let mut client = connect();
    let mut db = Accounts::begin(&mut client);
    let (ada, ben, cy) = (
        db.new_account("ada"),
        db.new_account("ben"),
        db.new_account("cy"),
    );
    db.at("2026-01-05T09:00:00Z");
    let token = db.start_with_invite(&ada);
    db.at("2026-01-05T10:00:00Z");
    db.join(&ben, &token);
    db.at("2026-01-05T11:00:00Z");
    db.join(&cy, &token);

    db.act_as(&ada);
    db.expect(json!({"type": "leave_cloister"}), None);
    assert_eq!(
        db.host_name().as_deref(),
        Some("ada"),
        "Host until it takes effect"
    );
    db.at("2026-01-06T00:00:00Z");
    db.act_as(&cy);
    assert_eq!(db.friend_names(), ["ben", "cy"]);
    assert_eq!(db.host_name().as_deref(), Some("ben"));

    // Deleting the new Host's account passes the role on at once.
    db.delete_account(&ben);
    assert_eq!(db.friend_names(), ["cy"]);
    assert_eq!(db.host_name().as_deref(), Some("cy"));
}

#[test]
#[ignore = "needs a local Supabase; run backend/scripts/test.sh"]
fn deleting_an_account_removes_that_friend_at_once() {
    let mut client = connect();
    let mut db = Accounts::begin(&mut client);
    let (ada, ben) = (db.new_account("ada"), db.new_account("ben"));
    let token = db.start_with_invite(&ada);
    db.join(&ben, &token);
    db.delete_account(&ben);
    db.act_as(&ada);
    assert_eq!(db.friend_names(), ["ada"]);
}

#[test]
#[ignore = "needs a local Supabase; run backend/scripts/test.sh"]
fn the_cloister_ends_when_its_last_friend_leaves() {
    let mut client = connect();
    let mut db = Accounts::begin(&mut client);
    let (ada, ben) = (db.new_account("ada"), db.new_account("ben"));
    db.at("2026-01-05T09:00:00Z");
    let token = db.start_with_invite(&ada);
    db.act_as(&ada);
    db.expect(json!({"type": "leave_cloister"}), None);
    db.at("2026-01-06T00:00:00Z");
    assert_eq!(db.view()["cloister"], json!(null));
    // Its invites went with it.
    db.act_as(&ben);
    assert_eq!(db.preview(&token)["reason"], "invite_invalid");
    // And Ada may start afresh.
    db.act_as(&ada);
    db.expect(json!({"type": "start_cloister"}), None);
    assert_eq!(db.friend_names(), ["ada"]);
}

#[test]
#[ignore = "needs a local Supabase; run backend/scripts/test.sh"]
fn only_friends_of_the_same_cloister_see_its_membership() {
    let mut client = connect();
    let mut db = Accounts::begin(&mut client);
    let (ada, ben, cy, dee) = (
        db.new_account("ada"),
        db.new_account("ben"),
        db.new_account("cy"),
        db.new_account("dee"),
    );
    let token = db.start_with_invite(&ada);
    db.join(&ben, &token);
    // Another cloister next door.
    db.act_as(&cy);
    db.expect(json!({"type": "start_cloister"}), None);

    db.act_as(&ben);
    assert_eq!(db.visible_rows("cloisters"), 1);
    assert_eq!(db.visible_rows("cloister_memberships"), 2);
    assert_eq!(
        db.visible_rows("cloister_invites"),
        0,
        "only your own invites"
    );
    db.act_as(&cy);
    assert_eq!(db.visible_rows("cloister_memberships"), 1);
    db.act_as(&dee);
    for table in ["cloisters", "cloister_memberships", "cloister_invites"] {
        assert_eq!(db.visible_rows(table), 0, "{table}");
    }
    // Clients only read: every change goes through public.command.
    db.act_as(&ben);
    for sql in [
        "update public.cloister_memberships set is_host = true",
        "delete from public.cloister_memberships",
        "insert into public.cloisters default values",
        "insert into public.cloister_invites (token, cloister_id, created_by, expires_at) \
         select 'x', cloister_id, user_id, now() from public.cloister_memberships",
    ] {
        assert_eq!(db.refused(sql).as_deref(), Some("42501"), "{sql}");
    }
}
