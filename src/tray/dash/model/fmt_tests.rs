use super::*;

const MIN: i64 = 60_000;
// 2026-12-19 07:05:00 UTC, a Saturday.
const SAT_0705: i64 = 1_797_663_900_000;

// The moment this computer's clock shows the wall time `utc_wall` (given as if it were UTC).
fn at_local(utc_wall: i64) -> i64 {
    utc_wall - local_offset(utc_wall)
}

#[test]
fn civil_dates() {
    assert_eq!(civil(0), Civil { y: 1970, mo: 1, d: 1, wd: 4, h: 0, mi: 0, s: 0 });
    assert_eq!(civil(SAT_0705), Civil { y: 2026, mo: 12, d: 19, wd: 6, h: 7, mi: 5, s: 0 });
    assert_eq!(civil(1_797_720_125_000), Civil { y: 2026, mo: 12, d: 19, wd: 6, h: 22, mi: 42, s: 5 });
    assert_eq!(civil(951_825_600_000), Civil { y: 2000, mo: 2, d: 29, wd: 2, h: 12, mi: 0, s: 0 });
    assert_eq!(civil(-1000), Civil { y: 1969, mo: 12, d: 31, wd: 3, h: 23, mi: 59, s: 59 });
}

#[test]
fn local_offset_is_whole_minutes_and_sane() {
    let off = local_offset(SAT_0705);
    assert_eq!(off % MIN, 0);
    assert!(off.abs() <= 14 * 60 * MIN);
}

#[test]
fn time_left_forms() {
    let now = 1_000_000_000;
    assert_eq!(time_left(now + (24 * 60 + 7 * 60 + 20) * MIN, now), "1d 7h");
    assert_eq!(time_left(now + (19 * 60 + 15) * MIN, now), "19h15m");
    assert_eq!(time_left(now + 60 * MIN, now), "1h00m");
    assert_eq!(time_left(now + 1440 * MIN, now), "1d 0h");
    assert_eq!(time_left(now + 12 * MIN, now), "12m");
    // Math.round: halves go up.
    assert_eq!(time_left(now + 90_000, now), "2m");
    assert_eq!(time_left(now + 89_999, now), "1m");
    assert_eq!(time_left(now + 29_999, now), "0m");
    assert_eq!(time_left(now - 5 * MIN, now), "0m", "never below 0");
}

#[test]
fn ago_forms() {
    let now = 1_000_000_000;
    assert_eq!(ago_text(now - 12_000, now), "12 s ago");
    assert_eq!(ago_text(now - 59_400, now), "59 s ago");
    assert_eq!(ago_text(now - 59_500, now), "1 min ago");
    assert_eq!(ago_text(now - 3 * MIN, now), "3 min ago");
    assert_eq!(ago_text(now - 3_570_000, now), "60 min ago");
    assert_eq!(ago_text(now - 2 * 60 * MIN, now), "2 h ago");
    assert_eq!(ago_text(now - 150 * MIN, now), "3 h ago");
    assert_eq!(ago_text(now + 5_000, now), "0 s ago");
}

#[test]
fn clock_formats_on_the_local_wall_clock() {
    let t = at_local(SAT_0705);
    assert_eq!(hhmm(t), "07:05");
    assert_eq!(weekday(t), "Sat");
    assert_eq!(month_day(t), "Dec 19");
    assert_eq!(day_month(t), "19 Dec");
    assert_eq!(clock_text(t), "7:05:00 AM");
    assert_eq!(clock_text(at_local(1_797_720_125_000)), "10:42:05 PM");
    let mon = at_local(1_797_811_500_000);
    assert_eq!((hhmm(mon).as_str(), clock_text(mon).as_str(), weekday(mon).as_str()), ("00:05", "12:05:00 AM", "Mon"));
    assert_eq!(clock_text(at_local(SAT_0705 + (4 * 60 + 55) * MIN)), "12:00:00 PM");
}

#[test]
fn reset_label_says_today_or_the_weekday() {
    let now = at_local(SAT_0705);
    assert_eq!(reset_label(now + 2 * 60 * MIN, now), "in 2h00m (today 09:05)");
    assert_eq!(reset_label(now + 3 * 1440 * MIN, now), "in 3d 0h (Tue 07:05)");
    assert_eq!(reset_label(now + 17 * 60 * MIN, now), "in 17h00m (Sun 00:05)");
    assert_eq!(reset_label(0, now), "");
}

#[test]
fn same_day_follows_local_midnight() {
    let morning = at_local(SAT_0705);
    assert!(same_day(morning, morning + 60 * MIN));
    assert!(!same_day(morning, morning + 17 * 60 * MIN));
    assert!(!same_day(morning, morning - 8 * 60 * MIN));
}

#[test]
fn thousands_groups_by_three() {
    for (n, s) in [(0, "0"), (999, "999"), (1000, "1,000"), (1234, "1,234"), (1_234_567, "1,234,567"), (-1234, "-1,234")] {
        assert_eq!(thousands(n), s);
    }
}

#[test]
fn fixed1_rounds_as_js_to_fixed() {
    // The double's exact value decides; a true tie (n.25, n.75) goes up.
    for (x, s) in [(0.25, "0.3"), (0.75, "0.8"), (1.25, "1.3"), (0.15, "0.1"), (0.35, "0.3"), (0.45, "0.5"), (0.05, "0.1"), (2.4, "2.4"), (1.0, "1.0"), (0.0, "0.0"), (5.82, "5.8")] {
        assert_eq!(fixed1(x), s, "{x}");
    }
    assert_eq!(fixed1(82.0 / 100.0), "0.8");
}
