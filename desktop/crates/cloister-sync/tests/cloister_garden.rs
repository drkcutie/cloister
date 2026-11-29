//! Whose Garden an account can read, against a local Supabase (`backend/scripts/test.sh`), with
//! several accounts at once (Seam 2): `public.garden()` only ever returns the signed-in account's
//! own, a Friend's Garden isn't in the cloister view, and `public.friend_garden()` shows it only
//! while that Friend shares it and is in your cloister. How a Garden grows is pinned by
//! `fixtures/garden`; these tests are about who sees it.
//!
//! Until the Garth names are dropped, every test runs against both the Garden names and the
//! Garth ones (`common::garden::BOTH`): the rename changes no behaviour.

mod common;

use common::friends::{connect, friend, Accounts};
use common::garden::BOTH;
use serde_json::json;

#[test]
#[ignore = "needs a local Supabase; run backend/scripts/test.sh"]
fn the_garden_read_is_always_your_own() {
    let mut client = connect();
    for names in BOTH {
        let mut db = Accounts::begin(&mut client).with_garden_names(names);
        let (ada, ben) = (db.new_account("ada"), db.new_account("ben"));
        db.at("2026-03-02T09:00:00Z");
        db.act_as(&ada);
        db.expect(
            json!({"type": "start_block", "block_id": "ada-1", "minutes": 120, "intent": "Draft"}),
            None,
        );
        let token = db.start_with_invite(&ada);
        db.join(&ben, &token);

        db.at("2026-03-02T12:00:00Z");
        db.act_as(&ada);
        let ada_garden = db.garden();
        assert_eq!(ada_garden["deep_minutes"], 120, "{names:?}");
        assert_eq!(
            ada_garden["pieces"],
            json!([
                {"id": "flagstone_1", "earned_at": "2026-03-02T10:00:00Z"},
                {"id": "herb_bed_1", "earned_at": "2026-03-02T11:00:00Z"}
            ]),
            "{names:?}"
        );

        db.act_as(&ben);
        let ben_garden = db.garden();
        assert_eq!(ben_garden["deep_minutes"], 0, "Ada's Deep Hours are hers");
        assert_eq!(ben_garden["pieces"], json!([]));
        // Being Friends shows nothing of Ada's Garden: sharing it is opt-in (ADR 0006).
        let view = db.view().to_string();
        for piece in ["flagstone_1", "herb_bed_1", "pieces", "garden", "garth"] {
            assert!(
                !view.contains(piece),
                "{piece} in Ben's cloister view: {view}"
            );
        }
    }
}

#[test]
#[ignore = "needs a local Supabase; run backend/scripts/test.sh"]
fn the_garden_and_garth_names_read_the_same_garden() {
    let mut client = connect();
    let mut db = Accounts::begin(&mut client);
    let (ada, ben, cy) = ada_ben_and_cy(&mut db);
    db.act_as(&ada);
    db.expect(json!({"type": "set_cat_name", "name": "Pumpkin"}), None);
    db.expect(json!({"type": "share_garden"}), None);
    let reads = |db: &mut Accounts, sql: &str| -> Vec<String> {
        db.strings(&format!("select coalesce(({sql})::text, 'null')"))
    };
    for viewer in [&ada, &ben, &cy] {
        db.act_as(viewer);
        assert_eq!(
            reads(&mut db, "select public.garden()"),
            reads(&mut db, "select public.garth()"),
            "{viewer}"
        );
        for account in [&ada, &ben, &cy] {
            assert_eq!(
                reads(
                    &mut db,
                    &format!("select public.friend_garden('{account}')")
                ),
                reads(&mut db, &format!("select public.friend_garth('{account}')")),
                "{account}'s seen by {viewer}"
            );
        }
        assert_eq!(
            db.strings("select user_id::text from public.garden_shares order by 1"),
            db.strings("select user_id::text from public.garth_shares order by 1"),
            "{viewer}"
        );
    }
    // Sharing under one name and stopping under the other is one switch.
    db.act_as(&ada);
    db.expect(json!({"type": "stop_sharing_garth"}), None);
    db.act_as(&ben);
    assert_eq!(db.friend_garden(&ada), None);
    db.act_as(&ada);
    db.expect(json!({"type": "share_garth"}), None);
    db.act_as(&ben);
    assert!(db.friend_garden(&ada).is_some());
}

#[test]
#[ignore = "needs a local Supabase; run backend/scripts/test.sh"]
fn the_cat_is_named_through_the_command_entry_point_and_kept_with_the_account() {
    let mut client = connect();
    for names in BOTH {
        let mut db = Accounts::begin(&mut client).with_garden_names(names);
        let (ada, ben) = (db.new_account("ada"), db.new_account("ben"));
        db.at("2026-03-02T12:00:00Z");
        db.act_as(&ada);
        assert_eq!(db.garden()["cat"], json!({"name": null, "pose": "idle"}));

        db.expect(json!({"type": "set_cat_name", "name": "  Pumpkin "}), None);
        // Read back as any of Ada's Devices would: the name is the account's.
        assert_eq!(db.garden()["cat"]["name"], "Pumpkin");

        db.expect(
            json!({"type": "set_cat_name", "name": "x".repeat(41)}),
            Some("invalid_cat_name"),
        );
        db.expect(
            json!({"type": "set_cat_name", "name": 7}),
            Some("invalid_command"),
        );
        db.expect(json!({"type": "set_cat_name"}), Some("invalid_command"));
        assert_eq!(
            db.garden()["cat"]["name"],
            "Pumpkin",
            "a refusal changes nothing"
        );

        let token = db.start_with_invite(&ada);
        db.join(&ben, &token);
        db.act_as(&ben);
        assert_eq!(
            db.garden()["cat"]["name"],
            json!(null),
            "Ben's Cat is his own"
        );

        db.act_as(&ada);
        db.expect(json!({"type": "set_cat_name", "name": "   "}), None);
        assert_eq!(
            db.garden()["cat"]["name"],
            json!(null),
            "a blank name clears it"
        );
        db.expect(json!({"type": "set_cat_name", "name": "Pumpkin"}), None);
        db.expect(json!({"type": "set_cat_name", "name": null}), None);
        assert_eq!(db.garden()["cat"]["name"], json!(null));
    }
}

#[test]
#[ignore = "needs a local Supabase; run backend/scripts/test.sh"]
fn the_cat_name_is_visible_only_to_the_cloister() {
    let mut client = connect();
    for names in BOTH {
        let mut db = Accounts::begin(&mut client).with_garden_names(names);
        let (ada, ben, cy) = ada_ben_and_cy(&mut db);
        db.act_as(&ada);
        db.expect(json!({"type": "set_cat_name", "name": "Pumpkin"}), None);

        // Ben, a Friend, sees Ada's Cat by its name; his own is unnamed.
        db.act_as(&ben);
        let view = db.view();
        assert_eq!(friend(&view, "ada")["cat_name"], "Pumpkin");
        assert_eq!(friend(&view, "ben")["cat_name"], json!(null));

        // Cy, outside the cloister, sees it nowhere: not in a view, not in the account's row.
        db.act_as(&cy);
        let view = db.view().to_string();
        assert!(
            !view.contains("Pumpkin"),
            "Ada's Cat name in Cy's view: {view}"
        );
        let cy_reads = db.strings("select coalesce(cat_name, '') from public.accounts");
        assert!(!cy_reads.contains(&"Pumpkin".to_string()), "{cy_reads:?}");
        assert_eq!(db.friend_garden(&ada), None, "{names:?}");

        // Nor does a former Friend, once their leaving takes effect.
        db.act_as(&ben);
        db.expect(json!({"type": "leave_cloister"}), None);
        db.at("2026-03-03T00:00:00Z");
        let view = db.view().to_string();
        assert!(
            !view.contains("Pumpkin"),
            "Ada's Cat name in Ben's view after leaving: {view}"
        );
        assert_eq!(db.friend_garden(&ada), None, "{names:?}");
    }
}

#[test]
#[ignore = "needs a local Supabase; run backend/scripts/test.sh"]
fn no_client_reads_or_writes_the_record_of_earned_pieces() {
    let mut client = connect();
    for names in BOTH {
        let mut db = Accounts::begin(&mut client).with_garden_names(names);
        let (ada, _ben, _cy) = ada_ben_and_cy(&mut db);
        db.act_as(&ada);
        assert_eq!(db.garden()["pieces"].as_array().map(Vec::len), Some(2));
        assert_eq!(
            db.count("select count(*) from public.garth_pieces")
                .err()
                .as_deref(),
            Some("42501")
        );
        let insert = format!(
            "insert into public.garth_pieces (user_id, id, earned_at) values ('{ada}', 'fountain_9', now())"
        );
        assert_eq!(db.refused(&insert).as_deref(), Some("42501"));
        assert_eq!(
            db.refused("delete from public.garth_pieces").as_deref(),
            Some("42501")
        );
        // Nor can a client ask for another account's Garden by its id.
        let direct = format!("select cloister.garth('{ada}', now())");
        assert_eq!(db.refused(&direct).as_deref(), Some("42501"));
        assert_eq!(db.garden()["pieces"].as_array().map(Vec::len), Some(2));
    }
}

/// Ada (Host) and Ben in one cloister, Cy outside it; Ada has two Deep Hours, so two pieces.
fn ada_ben_and_cy(db: &mut Accounts) -> (String, String, String) {
    let (ada, ben, cy) = (
        db.new_account("ada"),
        db.new_account("ben"),
        db.new_account("cy"),
    );
    db.at("2026-03-02T09:00:00Z");
    db.act_as(&ada);
    db.expect(
        json!({"type": "start_block", "block_id": "ada-1", "minutes": 120}),
        None,
    );
    let token = db.start_with_invite(&ada);
    db.join(&ben, &token);
    db.at("2026-03-02T12:00:00Z");
    (ada, ben, cy)
}

#[test]
#[ignore = "needs a local Supabase; run backend/scripts/test.sh"]
fn sharing_and_stopping_take_effect_immediately() {
    let mut client = connect();
    for names in BOTH {
        let mut db = Accounts::begin(&mut client).with_garden_names(names);
        let (ada, ben, _) = ada_ben_and_cy(&mut db);

        db.act_as(&ben);
        assert_eq!(db.friend_garden(&ada), None, "off by default (ADR 0006)");

        db.act_as(&ada);
        db.expect(json!({"type": names.share}), None);
        let mut own = db.garden();
        // A shared Garden is the Garden alone: Ada's Cat comes with her own public.garden() only.
        own.as_object_mut().unwrap().remove("cat");
        db.act_as(&ben);
        let shared = db.friend_garden(&ada).expect("shown at once");
        assert_eq!(shared, own, "the same Garden Ada sees");
        assert_eq!(shared["deep_minutes"], 120);

        // At the same instant: stopping is a tightening and needs no wait either.
        db.act_as(&ada);
        db.expect(json!({"type": names.stop_sharing}), None);
        db.act_as(&ben);
        assert_eq!(db.friend_garden(&ada), None, "hidden at once");

        db.act_as(&ada);
        db.expect(json!({"type": names.stop_sharing}), None);
        db.expect(
            json!({"type": names.share, "with": "ben"}),
            Some("invalid_command"),
        );
        db.act_as(&ben);
        assert_eq!(
            db.friend_garden(&ada),
            None,
            "a refused command shares nothing"
        );
    }
}

#[test]
#[ignore = "needs a local Supabase; run backend/scripts/test.sh"]
fn row_level_security_hides_an_unshared_garden_from_friends_and_non_friends() {
    let mut client = connect();
    for names in BOTH {
        let mut db = Accounts::begin(&mut client).with_garden_names(names);
        let (ada, ben, cy) = ada_ben_and_cy(&mut db);

        // Unshared: Ben (a Friend) and Cy (not one) see neither the Garden nor that it exists.
        for viewer in [&ben, &cy] {
            db.act_as(viewer);
            assert_eq!(db.friend_garden(&ada), None);
            assert_eq!(db.visible_rows(names.shares), 0);
            // The records it grows from stay Ada's alone.
            assert_eq!(db.visible_rows("blocks"), 0);
        }
        db.act_as(&ada);
        assert_eq!(db.visible_rows(names.shares), 0, "nothing is shared yet");

        db.expect(json!({"type": names.share}), None);
        assert_eq!(db.visible_rows(names.shares), 1, "your own sharing switch");
        db.act_as(&ben);
        assert_eq!(db.visible_rows(names.shares), 1, "a Friend sees Ada shares");
        assert!(db.friend_garden(&ada).is_some());
        // Shared with the cloister only: Cy, outside it, still sees nothing.
        db.act_as(&cy);
        assert_eq!(db.friend_garden(&ada), None);
        assert_eq!(db.visible_rows(names.shares), 0);

        // Nobody writes the sharing switch but through the command.
        for viewer in [&ada, &ben, &cy] {
            db.act_as(viewer);
            for shares in [names.shares, "garden_shares", "garth_shares"] {
                let insert = format!(
                    "insert into public.{shares} (user_id, shared_at) values ('{viewer}', now())"
                );
                assert_eq!(db.refused(&insert).as_deref(), Some("42501"), "{viewer}");
                for write in [
                    format!("delete from public.{shares}"),
                    format!("update public.{shares} set shared_at = now()"),
                ] {
                    assert_eq!(db.refused(&write).as_deref(), Some("42501"), "{write}");
                }
            }
        }
        db.act_as(&ben);
        assert!(db.friend_garden(&ada).is_some(), "still shared");
    }
}

#[test]
#[ignore = "needs a local Supabase; run backend/scripts/test.sh"]
fn a_former_friend_cant_see_a_shared_garden() {
    let mut client = connect();
    for names in BOTH {
        let mut db = Accounts::begin(&mut client).with_garden_names(names);
        let (ada, ben, cy) = ada_ben_and_cy(&mut db);
        let token = db.invite(&ada);
        db.join(&cy, &token);
        db.act_as(&ada);
        db.expect(json!({"type": names.share}), None);
        for friend in [&ben, &cy] {
            db.act_as(friend);
            assert!(db.friend_garden(&ada).is_some(), "shared with every Friend");
        }

        // Removed by the Host: at once.
        db.act_as(&ada);
        db.expect(json!({"type": "remove_friend", "account": cy}), None);
        db.act_as(&cy);
        assert_eq!(db.friend_garden(&ada), None);
        assert_eq!(db.visible_rows(names.shares), 0);

        // Leaving: a full Friend until it takes effect (Ben has no settings: his next midnight).
        db.act_as(&ben);
        db.expect(json!({"type": "leave_cloister"}), None);
        assert!(
            db.friend_garden(&ada).is_some(),
            "still a Friend until it takes effect"
        );
        db.at("2026-03-03T00:00:00Z");
        assert_eq!(db.friend_garden(&ada), None);
        assert_eq!(db.visible_rows(names.shares), 0);

        // Nor does Ada see a former Friend's, if they share.
        db.expect(json!({"type": names.share}), None);
        db.act_as(&ada);
        assert_eq!(db.friend_garden(&ben), None);
        assert_eq!(db.visible_rows(names.shares), 1, "only her own");
    }
}
