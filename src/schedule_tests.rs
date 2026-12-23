// Tests of the check schedule (docs/specs/check-schedule.md, "Tests first").

use super::*;
use crate::usage_log::tests::account;

const T: i64 = 1_800_000_000_000;
const MIN: i64 = 60_000;

fn at(five: i64, week: i64) -> Usage {
    Usage { five: Win { u: five, resets_at: Some(T + HOUR) }, week: Win { u: week, resets_at: Some(T + 50 * HOUR) }, fetched_at: T, scoped: vec![] }
}

// The tiers (forecast off; with it on: forecast_tests.rs).
fn cfg() -> PollCfg {
    PollCfg { forecast: false, high_min: 2, ..PollCfg::default() }
}

const NONE: Past = Past { history: &[], slow_until: 0 };

fn nca(u: &Usage, in_use: bool, c: &PollCfg, r: u64) -> i64 {
    next_check_at(u, in_use, T, &NONE, c, &mut || r)
}

#[test]
fn in_use_follows_the_tiers_by_the_five_hour_window() {
    let c = cfg();
    assert_eq!(nca(&at(0, 0), true, &c, 0), T + 15 * MIN);
    assert_eq!(nca(&at(49, 0), true, &c, 0), T + 15 * MIN);
    assert_eq!(nca(&at(50, 0), true, &c, 0), T + 7 * MIN);
    assert_eq!(nca(&at(10, 89), true, &c, 0), T + 15 * MIN, "weekly is ignored");
    assert_eq!(nca(&at(0, 97), true, &c, 0), T + 15 * MIN);
    assert_eq!(nca(&at(0, 98), true, &c, 0), T + 2 * MIN, "weekly 98%: the high tier");
    assert_eq!(nca(&at(97, 0), true, &c, 0), T + 2 * MIN);
}

#[test]
fn others_are_not_checked_unless_asked() {
    let mut c = cfg();
    let off = nca(&at(0, 0), false, &c, 0);
    assert!(off >= T + 7 * 24 * HOUR, "far off");
    c.poll_others = true;
    assert_eq!(nca(&at(95, 95), false, &c, 0), T + 10 * MIN);
    assert_eq!(nca(&at(0, 0), false, &c, u64::MAX), T + 15 * MIN);
}

#[test]
fn others_are_re_rolled_each_time() {
    let mut c = cfg();
    c.poll_others = true;
    let mut r = XorShift::new(99);
    let v: Vec<i64> = (0..20).map(|_| next_check_at(&at(0, 0), false, T, &NONE, &c, &mut || r.next_u64())).collect();
    assert!(v.iter().all(|n| (T + 10 * MIN..=T + 15 * MIN).contains(n)));
    assert!(v.windows(2).any(|w| w[0] != w[1]));
}

#[test]
fn full_waits_for_its_reset() {
    let mut c = cfg();
    c.poll_others = true;
    for in_use in [true, false] {
        assert_eq!(nca(&at(100, 40), in_use, &c, 0), T + HOUR + MIN);
        assert_eq!(nca(&at(10, 100), in_use, &c, 0), T + 50 * HOUR + MIN);
    }
    let mut u = at(100, 40);
    u.five.resets_at = None;
    assert_eq!(nca(&u, true, &c, 0), T + 2 * MIN, "reset unknown: the high tier");
    assert_eq!(nca(&u, false, &c, 0), T + 10 * MIN);
    u.five.resets_at = Some(T - 1);
    assert_eq!(nca(&u, true, &c, 0), T + 2 * MIN, "reset passed: the high tier");
}

fn due_account(in_use: bool, usage: bool, error: bool) -> Account {
    let mut a = account("x", 10, 10, vec![]);
    a.in_use = in_use;
    a.next_check = T - 1;
    a.usage = if usage { a.usage } else { None };
    a.error = error.then(|| "offline".to_string());
    a
}

#[test]
fn due_follows_use_and_the_setting_but_force_checks_all() {
    let mut c = cfg();
    assert!(is_due(&due_account(true, true, false), T, false, &c));
    assert!(!is_due(&due_account(false, true, false), T, false, &c), "others off");
    assert!(is_due(&due_account(false, true, false), T, true, &c), "Check now: everyone");
    assert!(is_due(&due_account(false, false, false), T, false, &c), "first check of a new account");
    assert!(is_due(&due_account(false, false, true), T, false, &c), "a failed first check is tried again");
    assert!(is_due(&due_account(false, true, true), T, false, &c), "an error is tried again, in use or not");
    let mut a = due_account(true, true, false);
    a.next_check = T + 1;
    assert!(!is_due(&a, T, false, &c), "not yet");
    assert!(is_due(&a, T, true, &c));
    c.poll_others = true;
    assert!(is_due(&due_account(false, true, false), T, false, &c));
}

fn mark(v: &mut [Account], active: Option<&str>, desk: Option<&str>, t: i64) {
    let mut c = cfg();
    c.poll_others = true;
    mark_in_use(v, active, desk, t, &c, &mut || 0);
}

// Four accounts last checked 9 min ago, next check in 5 min (old schedule).
fn four() -> Vec<Account> {
    let mut v: Vec<Account> = ["a", "b", "full", "err"].iter().map(|id| account(id, 20, 10, vec![])).collect();
    for a in v.iter_mut() {
        let u = a.usage.as_mut().unwrap();
        (u.fetched_at, u.five.resets_at, u.week.resets_at) = (T - 9 * MIN, Some(T + HOUR), Some(T + 50 * HOUR));
        a.next_check = T + 5 * MIN;
    }
    v[2].usage.as_mut().unwrap().five.u = 100;
    v[3].error = Some("offline".into());
    v[3].next_check = T - MIN + 2 * MIN;
    v
}

#[test]
fn a_change_of_use_works_the_next_check_out_again() {
    let mut v = four();
    v[0].in_use = true;
    mark(&mut v, Some("b"), None, T);
    assert!(!v[0].in_use && v[1].in_use);
    // 20% in use: 15 min after its last check (9 min ago).
    assert_eq!(v[1].next_check, T + 6 * MIN);
    assert_eq!(v[0].next_check, T + MIN, "no longer in use: the shortest idle wait (10 min) after its last check");
}

#[test]
fn desktop_signed_in_counts_as_in_use() {
    let mut v = four();
    v[1].account_uuid = Some("uuid-b".into());
    mark(&mut v, None, Some("uuid-b"), T);
    assert!(v[1].in_use && !v[0].in_use);
}

#[test]
fn full_and_errored_accounts_keep_their_wait() {
    let mut v = four();
    let full_reset = v[2].usage.as_ref().unwrap().five.resets_at.unwrap();
    let err_next = v[3].next_check;
    mark(&mut v, Some("full"), None, T);
    assert_eq!(v[2].next_check, full_reset + MIN, "at 100%: still its reset");
    mark(&mut v, Some("err"), None, T);
    assert_eq!(v[3].next_check, err_next, "an error keeps its retry time");
    v[0].slow_until = T + 30 * MIN;
    mark(&mut v, Some("a"), None, T);
    assert_eq!(v[0].next_check, T + 30 * MIN, "after a 429: not before its wait");
}

// check-schedule.md: turning `pollOthers` on works at once, not after the far-off check.
#[test]
fn turning_others_on_works_their_next_check_out_again() {
    let mut v = four();
    for a in v.iter_mut() {
        a.next_check = T + NEVER_MS;
    }
    v[0].in_use = true;
    v[3].next_check = T + MIN;
    let mut c = cfg();
    c.poll_others = true;
    reschedule_parked(&mut v, T, &c, &mut || 0);
    assert_eq!(v[0].next_check, T + NEVER_MS, "in use: its own schedule");
    assert_eq!(v[1].next_check, T + 10 * MIN, "parked: an idle wait from now");
    assert_eq!(v[2].next_check, T + HOUR + MIN, "full: still its reset");
    assert_eq!(v[3].next_check, T + MIN, "an error keeps its retry time");
}

// docs/specs/idle-refresh.md: when an account stops being in use is kept, so its sign-in
// is not refreshed while an old window may still hold it.
#[test]
fn an_account_leaving_use_keeps_when() {
    let mut v = vec![account("a", 0, 0, vec![]), account("b", 0, 0, vec![])];
    mark(&mut v, Some("a"), None, T);
    assert_eq!(v[0].left_at, 0, "starting to be used is not leaving");
    mark(&mut v, Some("b"), None, T + MIN);
    assert_eq!(v[0].left_at, T + MIN);
    assert_eq!(v[1].left_at, 0);
}

// docs/specs/check-schedule.md, "A quiet tick still looks for a switch".
#[test]
fn a_quiet_tick_looks_for_a_switch_once_a_minute() {
    let last = AtomicI64::new(0);
    let t = 1_793_000_000_000;
    assert!(quiet_auto_due(&last, t));
    assert!(!quiet_auto_due(&last, t + 5_000));
    assert!(!quiet_auto_due(&last, t + QUIET_AUTO_MS - 1));
    assert!(quiet_auto_due(&last, t + QUIET_AUTO_MS));
    assert!(!quiet_auto_due(&last, t + QUIET_AUTO_MS + 5_000));
}
