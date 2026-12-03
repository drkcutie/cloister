//! The Deep Hours tile measured against a Daily Target (#69, ADR 0012). The tile's views are
//! checked through Today's page in `today.rs`; this file holds the Device setting.

use cloister_app_model::{DailyTarget, DAILY_TARGET_HOURS};

#[test]
fn the_daily_target_is_4_to_8_hours_kept_on_this_device() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("daily-target.json");
    let mut target = DailyTarget::open(&path);
    assert_eq!(target.hours(), 4, "a new Device aims for 4 hours");

    target.set(6);
    assert_eq!(DailyTarget::open(&path).hours(), 6);

    target.set(9);
    assert_eq!(target.hours(), 8, "no more than 8");
    target.set(2);
    assert_eq!(target.hours(), 4, "no less than 4");
    assert_eq!(DAILY_TARGET_HOURS, 4..=8);

    std::fs::write(&path, r#"{"hours": 30}"#).unwrap();
    assert_eq!(
        DailyTarget::open(&path).hours(),
        8,
        "a stored value out of range is brought in"
    );
    std::fs::write(&path, "not json").unwrap();
    assert_eq!(DailyTarget::open(&path).hours(), 4);
}
