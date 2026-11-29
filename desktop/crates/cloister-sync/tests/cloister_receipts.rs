//! Who sees which Receipts, against a local Supabase (`backend/scripts/test.sh`), with several
//! accounts at once (Seam 2): a Friend sees another's Receipts only from the later of their two
//! join dates and only while both are in the cloister, a former Friend's Receipts disappear, and
//! nobody outside the cloister sees anything. What a Receipt holds is pinned by
//! `fixtures/receipts`; these tests are about visibility only.

mod common;

use common::friends::{connect, Accounts};
use serde_json::{json, Value};

/// Mon–Fri 09:00–17:00 UTC from Sunday 4 January 2026, with an hour of deep work planned
/// every Workday by a Schedule.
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

/// The signed-in account's view of `name`: their Friend entry.
fn friend(view: &Value, name: &str) -> Value {
    view["cloister"]["friends"]
        .as_array()
        .and_then(|fs| fs.iter().find(|f| f["display_name"] == name).cloned())
        .unwrap_or(Value::Null)
}

/// The dates of `name`'s Receipts in the signed-in account's view, newest first.
fn receipt_dates(view: &Value, name: &str) -> Vec<String> {
    friend(view, name)["receipts"]
        .as_array()
        .map(|rs| {
            rs.iter()
                .map(|r| r["date"].as_str().unwrap().to_string())
                .collect()
        })
        .unwrap_or_default()
}

#[test]
#[ignore = "needs a local Supabase; run backend/scripts/test.sh"]
fn a_friend_sees_receipts_only_from_the_later_of_the_two_join_dates() {
    let mut client = connect();
    let mut db = Accounts::begin(&mut client);
    let (ada, ben) = (db.new_account("ada"), db.new_account("ben"));
    workdays(&mut db, &ada);
    workdays(&mut db, &ben);
    db.at("2026-01-05T08:00:00Z");
    let token = db.start_with_invite(&ada);
    for day in ["05", "06", "07"] {
        db.ritual_completed(
            &ada,
            &format!("2026-01-{day}"),
            &format!("2026-01-{day}T17:10:00Z"),
        );
    }
    db.at("2026-01-07T08:00:00Z");
    db.join(&ben, &token);
    db.ritual_completed(&ben, "2026-01-07", "2026-01-07T17:10:00Z");

    db.at("2026-01-08T08:00:00Z");
    db.act_as(&ada);
    let ada_view = db.view();
    assert_eq!(
        receipt_dates(&ada_view, "ada"),
        ["2026-01-07", "2026-01-06", "2026-01-05"],
        "her own from her own join date"
    );
    assert_eq!(receipt_dates(&ada_view, "ben"), ["2026-01-07"]);
    db.act_as(&ben);
    let ben_view = db.view();
    assert_eq!(
        receipt_dates(&ben_view, "ada"),
        ["2026-01-07"],
        "joining never shows a Friend's past"
    );
    assert_eq!(receipt_dates(&ben_view, "ben"), ["2026-01-07"]);
    // The Streak is Ada's own, whole, whoever looks; the line is the same for every viewer.
    assert_eq!(friend(&ben_view, "ada")["streak"], 3);
    // The Garth replaced decorations (ADR 0006): nothing else grows with Locked In days.
    assert!(friend(&ben_view, "ada").get("decoration_level").is_none());
    assert_eq!(
        friend(&ben_view, "ada")["receipts"][0],
        friend(&ada_view, "ada")["receipts"][0]
    );
    // The weekly view only counts what may be seen.
    assert_eq!(friend(&ben_view, "ada")["week"]["workdays"], 3);
    assert_eq!(friend(&ada_view, "ada")["week"]["workdays"], 5);
}

#[test]
#[ignore = "needs a local Supabase; run backend/scripts/test.sh"]
fn a_former_friends_receipts_disappear() {
    let mut client = connect();
    let mut db = Accounts::begin(&mut client);
    let (ada, ben) = (db.new_account("ada"), db.new_account("ben"));
    workdays(&mut db, &ada);
    workdays(&mut db, &ben);
    db.at("2026-01-05T08:00:00Z");
    let token = db.start_with_invite(&ada);
    db.join(&ben, &token);
    for day in ["05", "06", "07", "08"] {
        db.ritual_completed(
            &ada,
            &format!("2026-01-{day}"),
            &format!("2026-01-{day}T17:10:00Z"),
        );
        db.ritual_completed(
            &ben,
            &format!("2026-01-{day}"),
            &format!("2026-01-{day}T17:10:00Z"),
        );
    }

    // Removed by the Host: gone at once, both ways.
    db.at("2026-01-07T08:00:00Z");
    db.act_as(&ada);
    assert_eq!(
        receipt_dates(&db.view(), "ben"),
        ["2026-01-06", "2026-01-05"]
    );
    db.expect(json!({"type": "remove_friend", "account": ben}), None);
    assert_eq!(db.friend_names(), ["ada"]);
    db.act_as(&ben);
    assert_eq!(db.view()["cloister"], json!(null));

    // Back with a new invite: only what came after the new join date.
    db.at("2026-01-08T08:00:00Z");
    let again = db.invite(&ada);
    db.join(&ben, &again);
    db.at("2026-01-09T08:00:00Z");
    assert_eq!(receipt_dates(&db.view(), "ada"), ["2026-01-08"]);

    // Leaving on Friday evening: a full Friend until the next Workday Start (Monday), then gone.
    db.at("2026-01-09T17:30:00Z");
    db.expect(json!({"type": "leave_cloister"}), None);
    db.act_as(&ada);
    db.at("2026-01-12T08:59:00Z");
    assert_eq!(
        receipt_dates(&db.view(), "ben"),
        ["2026-01-11", "2026-01-10", "2026-01-08"]
    );
    db.at("2026-01-12T09:00:00Z");
    assert_eq!(db.friend_names(), ["ada"]);
    assert_eq!(friend(&db.view(), "ben"), Value::Null);
}

#[test]
#[ignore = "needs a local Supabase; run backend/scripts/test.sh"]
fn nobody_outside_the_cloister_sees_anything_and_friends_see_no_private_records() {
    let mut client = connect();
    let mut db = Accounts::begin(&mut client);
    let (ada, ben, cy) = (
        db.new_account("ada"),
        db.new_account("ben"),
        db.new_account("cy"),
    );
    workdays(&mut db, &ada);
    workdays(&mut db, &ben);
    db.at("2026-01-05T08:00:00Z");
    let token = db.start_with_invite(&ada);
    db.join(&ben, &token);
    db.at("2026-01-05T10:30:00Z");
    db.act_as(&ada);
    db.expect(
        json!({"type": "start_block", "block_id": "secret", "minutes": 30,
               "intent": "Draft the secret novel"}),
        None,
    );
    db.expect(
        json!({"type": "capture_loose_end", "loose_end_id": "l1", "text": "Phone the bank"}),
        None,
    );
    db.ritual_completed(&ada, "2026-01-05", "2026-01-05T17:10:00Z");
    db.at("2026-01-06T08:00:00Z");

    // Cy isn't a Friend: no cloister, and no way to Ada's days or records.
    db.act_as(&cy);
    assert_eq!(db.view()["cloister"], json!(null));
    let sql = format!(
        "select count(*) from cloister.receipts('{ada}'::uuid, '2026-01-01', '2026-01-06', now())"
    );
    assert!(
        matches!(db.count(&sql), Ok(0) | Err(_)),
        "a non-Friend derives no Receipt of Ada's"
    );
    for table in [
        "blocks",
        "rituals",
        "day_plans",
        "loose_ends",
        "schedules",
        "settings",
    ] {
        assert_eq!(db.visible_rows(table), 0, "{table}");
    }

    // Ben is a Friend: Ada's Receipt, and nothing private.
    db.act_as(&ben);
    let view = db.view();
    assert_eq!(receipt_dates(&view, "ada"), ["2026-01-05"]);
    let text = view.to_string();
    for private in [
        "Draft the secret novel",
        "Phone the bank",
        "Deep work",
        "secret",
    ] {
        assert!(!text.contains(private), "{private} leaked: {text}");
    }
    for table in ["blocks", "rituals", "loose_ends", "schedules"] {
        let own: i64 = db
            .count(&format!(
                "select count(*) from public.{table} where user_id <> auth.uid()"
            ))
            .unwrap();
        assert_eq!(own, 0, "{table}: only his own rows");
    }
}
