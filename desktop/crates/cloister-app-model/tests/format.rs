//! Where a day and a week start, in a zone whose clocks may skip local midnight.

use chrono::{DateTime, TimeZone, Utc};
use chrono_tz::America::Santiago;
use chrono_tz::Europe::London;
use cloister_app_model::format::{day_start_in, week_start_in};

fn at(s: &str) -> DateTime<Utc> {
    s.parse().unwrap()
}

#[test]
fn a_day_starts_at_local_midnight() {
    // 10:00 in London (UTC+1 in summer): the day began at 23:00 UTC the evening before.
    assert_eq!(
        day_start_in(&London, at("2026-07-01T09:00:00Z")),
        at("2026-06-30T23:00:00Z")
    );
}

#[test]
fn a_day_whose_midnight_is_skipped_starts_at_its_first_minute() {
    // Chile springs forward at 00:00 on Sun 6 Sep 2026: 00:00 to 00:59 never happen, so the
    // day starts at 01:00 (-03), which is 04:00 UTC. Noon that day is 15:00 UTC.
    let midnight = "2026-09-06T00:00:00".parse().unwrap();
    assert!(Santiago.from_local_datetime(&midnight).earliest().is_none());
    let noon = at("2026-09-06T15:00:00Z");
    assert_eq!(day_start_in(&Santiago, noon), at("2026-09-06T04:00:00Z"));
    assert_ne!(
        day_start_in(&Santiago, noon),
        noon,
        "not now: today's hours count"
    );
}

#[test]
fn a_week_starts_at_its_mondays_local_midnight() {
    // The week of Mon 7 Sep 2026 in Santiago, now on summer time (-03).
    assert_eq!(
        week_start_in(&Santiago, at("2026-09-09T15:00:00Z")),
        at("2026-09-07T03:00:00Z")
    );
}
