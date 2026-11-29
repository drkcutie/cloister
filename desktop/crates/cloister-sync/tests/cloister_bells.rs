//! The Bell, against a local Supabase (`backend/scripts/test.sh`), with several accounts at once
//! (Seam 2): a Friend rings it once per Fell Off Receipt and never on a Locked In or Rest Day
//! Receipt, only within their cloister, and only the ringer and the rung see that it was rung.
//! What a pose shows is pinned by `fixtures/receipts/poses.json`.

mod common;

use common::friends::{connect, Accounts};
use serde_json::{json, Value};

/// Mon–Fri 09:00–17:00 UTC from Sunday 4 January 2026, with an hour of deep work planned
/// every Workday by a Schedule (so a completed ritual is Locked In).
fn workdays(db: &mut Accounts, account: &str) {
    db.at("2026-01-04T12:00:00Z");
    db.settings(account, "UTC", &[1, 2, 3, 4, 5], "09:00", "17:00");
    db.expect(
        json!({
            "type": "put_schedule", "schedule_id": "weekdays", "time_zone": "UTC",
            "weekdays": [1, 2, 3, 4, 5], "starts": "09:00", "ends": "17:00",
            "slots": [
                {"starts": "09:00", "ends": "10:00", "label": "Deep work", "deep": true},
                {"starts": "10:00", "ends": "17:00", "label": "Shallow work"}
            ]
        }),
        None,
    );
}

fn ring(friend: &str, date: &str) -> Value {
    json!({"type": "ring_bell", "friend": friend, "date": date})
}

fn friend(view: &Value, name: &str) -> Value {
    view["cloister"]["friends"]
        .as_array()
        .and_then(|fs| fs.iter().find(|f| f["display_name"] == name).cloned())
        .unwrap_or(Value::Null)
}

#[test]
#[ignore = "needs a local Supabase; run backend/scripts/test.sh"]
fn a_bell_rings_once_per_fell_off_receipt_and_never_on_locked_in_or_rest_days() {
    let mut client = connect();
    let mut db = Accounts::begin(&mut client);
    let (ada, ben, cy) = (
        db.new_account("ada"),
        db.new_account("ben"),
        db.new_account("cy"),
    );
    workdays(&mut db, &ada);
    db.at("2026-01-05T08:00:00Z");
    let token = db.start_with_invite(&ada);
    db.join(&ben, &token);
    // Monday Locked In, Tuesday a Missed Ritual (Fell Off once Wednesday's Workday starts).
    db.ritual_completed(&ada, "2026-01-05", "2026-01-05T17:10:00Z");

    db.at("2026-01-06T18:00:00Z");
    db.act_as(&ben);
    db.expect(ring(&ada, "2026-01-05"), Some("bell_not_allowed"));
    db.expect(ring(&ada, "2026-01-06"), Some("bell_not_allowed")); // not posted yet

    db.at("2026-01-07T10:00:00Z");
    db.expect(ring(&ada, "2026-01-06"), None);
    db.expect(ring(&ada, "2026-01-06"), Some("bell_already_rung"));
    db.expect(ring(&ada, "2026-01-07"), Some("bell_not_allowed"));
    db.expect(ring(&ben, "2026-01-06"), Some("invalid_command"));
    db.expect(
        ring("not-an-account", "2026-01-06"),
        Some("invalid_command"),
    );
    db.expect(
        json!({"type": "ring_bell", "friend": ada, "date": "Tuesday"}),
        Some("invalid_command"),
    );
    db.expect(ring(&cy, "2026-01-06"), Some("not_a_friend"));
    db.act_as(&cy);
    db.expect(ring(&ada, "2026-01-06"), Some("not_a_friend"));

    // Only the ringer and the rung see the Bell itself; the cloister sees the Cat's pose.
    assert_eq!(db.visible_rows("bells"), 0, "cy is outside");
    db.act_as(&ben);
    assert_eq!(db.visible_rows("bells"), 1);
    let bens = db.view();
    assert_eq!(friend(&bens, "ada")["you_rang"], json!(["2026-01-06"]));
    assert_eq!(friend(&bens, "ada")["pose"], "belled");
    assert_eq!(bens["bells"], json!([]));
    db.act_as(&ada);
    let adas = db.view();
    assert_eq!(
        adas["bells"],
        json!([{"by": "ben", "date": "2026-01-06", "rung_at": "2026-01-07T10:00:00Z"}])
    );
    assert_eq!(friend(&adas, "ben")["you_rang"], json!([]));

    // A Rest Day's Receipt posts at its end; it can't be rung.
    db.at("2026-01-11T12:00:00Z");
    db.act_as(&ben);
    db.expect(ring(&ada, "2026-01-10"), Some("bell_not_allowed"));
}

#[test]
#[ignore = "needs a local Supabase; run backend/scripts/test.sh"]
fn only_receipts_a_friend_sees_can_be_rung_and_a_former_friends_bells_go() {
    let mut client = connect();
    let mut db = Accounts::begin(&mut client);
    let (ada, ben) = (db.new_account("ada"), db.new_account("ben"));
    workdays(&mut db, &ada);
    db.at("2026-01-05T08:00:00Z");
    let token = db.start_with_invite(&ada);
    // Ada's Monday is a Missed Ritual, posted Tuesday at 09:00; Ben joins on Wednesday.
    db.at("2026-01-07T08:00:00Z");
    db.join(&ben, &token);
    db.at("2026-01-08T10:00:00Z");
    db.act_as(&ben);
    db.expect(ring(&ada, "2026-01-05"), Some("bell_not_allowed"));
    db.expect(ring(&ada, "2026-01-07"), None);
    db.act_as(&ada);
    assert_eq!(db.view()["bells"].as_array().unwrap().len(), 1);

    // Once Ben is removed, his Bell is no longer shown, and he can't ring again.
    db.expect(json!({"type": "remove_friend", "account": ben}), None);
    assert_eq!(db.view()["bells"], json!([]));
    db.act_as(&ben);
    db.expect(ring(&ada, "2026-01-07"), Some("not_a_friend"));
}
