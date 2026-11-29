//! Whose Garth an account can read, against a local Supabase (`backend/scripts/test.sh`), with
//! several accounts at once (Seam 2): `public.garth()` only ever returns the signed-in account's
//! own, and a Friend's Garth isn't in the cloister view. How a
//! Garth grows is pinned by `fixtures/garth`; these tests are about who sees it.

mod common;

use common::friends::{connect, Accounts};
use serde_json::json;

#[test]
#[ignore = "needs a local Supabase; run backend/scripts/test.sh"]
fn the_garth_read_is_always_your_own() {
    let mut client = connect();
    let mut db = Accounts::begin(&mut client);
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
    let ada_garth = db.garth();
    assert_eq!(ada_garth["deep_minutes"], 120);
    assert_eq!(
        ada_garth["pieces"],
        json!([
            {"id": "flagstone_1", "earned_at": "2026-03-02T10:00:00Z"},
            {"id": "herb_bed_1", "earned_at": "2026-03-02T11:00:00Z"}
        ])
    );

    db.act_as(&ben);
    let ben_garth = db.garth();
    assert_eq!(ben_garth["deep_minutes"], 0, "Ada's Deep Hours are hers");
    assert_eq!(ben_garth["pieces"], json!([]));
    // Being Friends shows nothing of Ada's Garth: sharing it is opt-in (ADR 0006).
    let view = db.view().to_string();
    for piece in ["flagstone_1", "herb_bed_1", "pieces", "garth"] {
        assert!(
            !view.contains(piece),
            "{piece} in Ben's cloister view: {view}"
        );
    }
}

#[test]
#[ignore = "needs a local Supabase; run backend/scripts/test.sh"]
fn the_cat_is_named_through_the_command_entry_point_and_kept_with_the_account() {
    let mut client = connect();
    let mut db = Accounts::begin(&mut client);
    let (ada, ben) = (db.new_account("ada"), db.new_account("ben"));
    db.at("2026-03-02T12:00:00Z");
    db.act_as(&ada);
    assert_eq!(db.garth()["cat"], json!({"name": null, "pose": "idle"}));

    db.expect(json!({"type": "set_cat_name", "name": "  Pumpkin "}), None);
    // Read back as any of Ada's Devices would: the name is the account's.
    assert_eq!(db.garth()["cat"]["name"], "Pumpkin");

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
        db.garth()["cat"]["name"],
        "Pumpkin",
        "a refusal changes nothing"
    );

    let token = db.start_with_invite(&ada);
    db.join(&ben, &token);
    db.act_as(&ben);
    assert_eq!(db.garth()["cat"]["name"], json!(null), "Ben's Cat is his own");
    let view = db.view().to_string();
    assert!(
        !view.contains("Pumpkin"),
        "Ada's Cat name in Ben's view: {view}"
    );

    db.act_as(&ada);
    db.expect(json!({"type": "set_cat_name", "name": "   "}), None);
    assert_eq!(db.garth()["cat"]["name"], json!(null), "a blank name clears it");
    db.expect(json!({"type": "set_cat_name", "name": "Pumpkin"}), None);
    db.expect(json!({"type": "set_cat_name", "name": null}), None);
    assert_eq!(db.garth()["cat"]["name"], json!(null));
}
