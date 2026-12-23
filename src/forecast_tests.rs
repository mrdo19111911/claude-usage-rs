// Tests of the predicted check schedule (docs/specs/check-forecast.md, "Tests first").

use super::*;

const T: i64 = 1_800_000_000_000;
// The window started 2 h before T.
const RESET: Option<i64> = Some(T + 3 * HOUR);

fn use_at(five: i64, week: i64) -> Usage {
    Usage { five: Win { u: five, resets_at: RESET }, week: Win { u: week, resets_at: Some(T + 50 * HOUR) }, fetched_at: T, scoped: vec![] }
}

// Checks `(minutes before T, 5-hour %)`.
fn hist(v: &[(i64, i64)]) -> Vec<(i64, i64, i64)> {
    v.iter().map(|&(m, u)| (T - m * MIN, u, 10)).collect()
}

fn past(h: &[(i64, i64, i64)]) -> Past<'_> {
    Past { history: h, slow_until: 0 }
}

fn wait(five: i64, week: i64, h: &[(i64, i64)]) -> i64 {
    wait_ms(&use_at(five, week), &past(&hist(h)), T, &PollCfg::default())
}

#[test]
fn pace_is_first_to_last_of_the_last_half_hour() {
    let p = |v: &[(i64, i64)]| pace(&hist(v), RESET, T);
    assert_eq!(p(&[(60, 0), (30, 10), (20, 11), (0, 25)]), Some(0.5));
    assert_eq!(p(&[(90, 10), (50, 20), (0, 30)]), Some(0.2), "one in 30 min: the last 2");
    assert_eq!(p(&[(20, 30), (0, 30)]), Some(0.0), "flat");
    assert_eq!(p(&[(0, 30)]), None, "one check");
    assert_eq!(p(&[]), None);
    assert_eq!(p(&[(0, 30), (0, 30)]), None, "no time between them");
}

#[test]
fn pace_keeps_to_this_window() {
    // Started 10 min ago: the check before that is another window's.
    let r = Some(T + 5 * HOUR - 10 * MIN);
    assert_eq!(pace(&hist(&[(15, 0), (8, 2), (0, 10)]), r, T), Some(1.0));
    assert_eq!(pace(&hist(&[(15, 0), (0, 10)]), r, T), None);
    // A drop: only what came after it.
    assert_eq!(pace(&hist(&[(25, 50), (20, 80), (10, 5), (0, 10)]), RESET, T), Some(0.5));
    assert_eq!(pace(&hist(&[(10, 50), (0, 5)]), RESET, T), None, "falling");
    assert_eq!(pace(&hist(&[(10, 0), (0, 5)]), None, T), None, "no window");
    assert_eq!(pace(&hist(&[(10, 0), (0, 5)]), Some(T), T), None, "it has reset");
    // Checks after `t` are not known yet.
    assert_eq!(pace(&hist(&[(10, 0), (0, 10), (-5, 90)]), RESET, T), Some(1.0));
}

#[test]
fn from_high_pct_every_high_min() {
    assert_eq!(wait(90, 0, &[]), MIN);
    assert_eq!(wait(99, 0, &[(10, 98), (0, 99)]), MIN);
    assert_eq!(wait(10, 98, &[]), 2 * MIN, "week high: for days, so not each minute");
    assert_eq!(wait(95, 98, &[]), MIN, "both: the 5-hour one is the sooner");
    assert_eq!(wait(10, 97, &[]), 10 * MIN, "the week below it does not count");
    assert_eq!(wait(89, 0, &[]), 2 * MIN, "just under: the least room");
}

#[test]
fn below_it_the_pace_the_cap_and_the_room() {
    assert_eq!(wait(10, 0, &[(20, 10), (0, 10)]), 20 * MIN, "no use: the cap");
    assert_eq!(wait(10, 0, &[(20, 8), (0, 10)]), 20 * MIN, "slow use: the cap");
    // 1%/min, 20 to go: 0.7 x 20 = 14, but a burst could do it in 10.
    assert_eq!(wait(70, 0, &[(10, 60), (0, 70)]), 10 * MIN);
    // 4%/min, 60 to go: 0.7 x 15.
    assert_eq!(wait(30, 0, &[(5, 10), (0, 30)]), 10 * MIN + 30_000);
    assert_eq!(wait(0, 0, &[]), 10 * MIN, "no pace known");
    assert_eq!(wait(80, 0, &[]), 5 * MIN, "no pace known, little room");
    let c = PollCfg { high_min: 15, ..PollCfg::default() };
    assert_eq!(wait_ms(&use_at(80, 0), &past(&[]), T, &c), 15 * MIN, "never under highMin");
}

#[test]
fn after_a_429_never_under_two_minutes() {
    let w = |forecast, slow_until, five| {
        let c = PollCfg { forecast, ..PollCfg::default() };
        next_check_at(&use_at(five, 0), true, T, &Past { history: &[], slow_until }, &c, &mut || 0) - T
    };
    for on in [true, false] {
        assert_eq!(w(on, T, 95), 2 * MIN);
        assert_eq!(w(on, T - 2 * HOUR + 1, 95), 2 * MIN);
        assert_eq!(w(on, T - 2 * HOUR, 95), MIN);
    }
    assert_eq!(w(true, T, 10), 10 * MIN);
    assert_eq!(w(false, T, 10), 15 * MIN);
}

#[test]
fn the_next_check_follows_it_only_in_use_and_when_on() {
    let h = hist(&[(20, 40), (0, 40)]);
    let next = |u: &Usage, in_use, c: &PollCfg| next_check_at(u, in_use, T, &past(&h), c, &mut || 0);
    let on = PollCfg::default();
    let off = PollCfg { forecast: false, ..on.clone() };
    assert_eq!(next(&use_at(40, 0), true, &on), T + 20 * MIN);
    assert_eq!(next(&use_at(40, 0), true, &off), T + 15 * MIN);
    assert_eq!(next(&use_at(60, 0), true, &off), T + 7 * MIN);
    assert_eq!(next(&use_at(40, 0), false, &on), T + NEVER_MS);
    assert_eq!(next(&use_at(100, 0), true, &on), T + 3 * HOUR + MIN, "full: its reset");
}

#[test]
fn the_estimate_moves_with_the_pace() {
    let h = hist(&[(10, 40), (0, 50)]);
    let e = |u: &Usage, min: i64| estimate(u, &past(&h), T + min * MIN);
    let u = use_at(50, 10);
    assert_eq!(e(&u, 5), Some(55));
    assert_eq!(e(&u, 20), Some(70));
    assert_eq!(e(&u, 60), Some(70), "at most 20 min of it");
    assert_eq!(e(&use_at(90, 10), 15), Some(99), "never 100: only a check says so");
    assert_eq!(e(&use_at(99, 10), 15), None);
}

#[test]
fn no_estimate_when_there_is_nothing_to_add() {
    let h = hist(&[(10, 40), (0, 50)]);
    let u = use_at(50, 10);
    assert_eq!(estimate(&u, &past(&h), T + MIN - 1), None, "just checked");
    assert_eq!(estimate(&u, &past(&[]), T + 5 * MIN), None, "no pace");
    assert_eq!(estimate(&u, &past(&hist(&[(10, 50), (0, 50)])), T + 5 * MIN), None, "a pace of 0");
    assert_eq!(estimate(&u, &past(&hist(&[(30, 49), (0, 50)])), T + 5 * MIN), None, "rounds to the same");
    assert_eq!(estimate(&use_at(100, 10), &past(&h), T + 5 * MIN), None, "full");
    assert_eq!(estimate(&use_at(50, 100), &past(&h), T + 5 * MIN), None, "the week is full: no use");
    assert_eq!(estimate(&u, &past(&h), T + 3 * HOUR), None, "it has reset");
}

// What /api/state sends: only for an account in use, without an error, with prediction on.
#[test]
fn the_state_has_it_only_for_an_account_in_use() {
    let mut a = crate::usage_log::tests::account("x", 50, 10, hist(&[(10, 40), (0, 50)]));
    let u = a.usage.as_mut().unwrap();
    (u.fetched_at, u.five.resets_at, u.week.resets_at) = (T, RESET, Some(T + 50 * HOUR));
    let on = PollCfg::default();
    let get = |a: &Account, c: &PollCfg| crate::state_json::estimate_of(a, c, T + 5 * MIN);
    assert_eq!(get(&a, &on), None, "not in use");
    a.in_use = true;
    assert_eq!(get(&a, &on), Some(55));
    assert_eq!(get(&a, &PollCfg { forecast: false, ..on.clone() }), None);
    a.error = Some("offline".into());
    assert_eq!(get(&a, &on), None);
}
