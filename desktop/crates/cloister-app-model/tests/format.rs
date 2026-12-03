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

mod hour_cycle {
    //! 12-hour by default ("1:00 PM"); 24-hour ("13:00") when this Device asks for it.
    use super::at;
    use cloister_app_model::format::{
        clock, clock_in, hhmm_text, hour_mark, set_hour_cycle, time_of_day, HourCycle, Zone,
    };

    #[test]
    fn a_time_of_day_is_12_hour_with_am_or_pm() {
        let twelve = |s| clock_in(at(s), &Zone::Utc, HourCycle::Twelve);
        assert_eq!(twelve("2026-01-05T13:00:00Z"), "1:00 PM");
        assert_eq!(twelve("2026-01-05T09:05:00Z"), "9:05 AM");
        assert_eq!(twelve("2026-01-05T00:30:00Z"), "12:30 AM");
        assert_eq!(twelve("2026-01-05T12:00:00Z"), "12:00 PM");
    }

    #[test]
    fn a_time_of_day_is_24_hour_when_asked() {
        let twentyfour = |s| clock_in(at(s), &Zone::Utc, HourCycle::TwentyFour);
        assert_eq!(twentyfour("2026-01-05T13:00:00Z"), "13:00");
        assert_eq!(twentyfour("2026-01-05T09:05:00Z"), "09:05");
        assert_eq!(twentyfour("2026-01-05T00:30:00Z"), "00:30");
    }

    #[test]
    fn a_minute_of_the_day_reads_the_same_way() {
        assert_eq!(time_of_day(17 * 60, HourCycle::Twelve), "5:00 PM");
        assert_eq!(time_of_day(9 * 60 + 30, HourCycle::TwentyFour), "09:30");
        assert_eq!(time_of_day(24 * 60, HourCycle::Twelve), "12:00 AM");
    }

    #[test]
    fn an_hour_mark_on_a_ruler_is_short() {
        assert_eq!(hour_mark(9 * 60, HourCycle::Twelve), "9 AM");
        assert_eq!(hour_mark(12 * 60, HourCycle::Twelve), "12 PM");
        assert_eq!(hour_mark(13 * 60, HourCycle::Twelve), "1 PM");
        assert_eq!(hour_mark(9 * 60, HourCycle::TwentyFour), "09");
        assert_eq!(hour_mark(13 * 60, HourCycle::TwentyFour), "13");
    }

    /// The only test here that touches the app-wide choice, so none races it.
    #[test]
    fn every_clock_follows_this_devices_choice_and_starts_at_12_hour() {
        let t = at("2026-01-05T13:00:00Z");
        assert_eq!(clock(t, &Zone::Utc), "1:00 PM");
        assert_eq!(hhmm_text("17:30"), "5:30 PM");
        set_hour_cycle(HourCycle::TwentyFour);
        assert_eq!(clock(t, &Zone::Utc), "13:00");
        assert_eq!(hhmm_text("17:30"), "17:30");
        set_hour_cycle(HourCycle::Twelve);
        assert_eq!(clock(t, &Zone::Utc), "1:00 PM");
        assert_eq!(hhmm_text("not a time"), "not a time");
    }
}
