// Whether the 1 s clock changes the picture (the window's tick: no frame when it does not).
// What moves with the clock: times of day and the charts' "now" (each minute), "… s ago" /
// "… min ago" (model/fmt.rs ago_text), countdowns ("in 19h15m", time_left), a limit's reset
// passing (its % drops to 0), the "next check" leaving the check line, a saved sign-in's days.

use super::*;

const DAY: i64 = 86_400_000;

// A frame drawn at `was` (app clock, ms) would differ at `now`.
pub(crate) fn clock_moved(m: &DashModel, was: i64, now: i64) -> bool {
    let ago = |t: i64| ago_text(t, was) != ago_text(t, now);
    // A countdown to `t`, and `t` passing.
    let left = |t: i64| t != 0 && ((was < t && t <= now) || time_left(t, was) != time_left(t, now));
    let use_moved = |u: &AcctUse| {
        let resets = [u.five.resets_at, u.week.resets_at].into_iter().chain(u.scoped.iter().map(|s| s.resets_at));
        ago(u.fetched_at) || resets.flatten().any(left)
    };
    // The check line shows "next check" from 5 s ahead.
    let next = |t: i64| t > 0 && (left(t) || left(t - 5_000));
    let days = |t: i64| t != 0 && (t - was).div_euclid(DAY) != (t - now).div_euclid(DAY);
    was.div_euclid(60_000) != now.div_euclid(60_000)
        || m.update.checked_at.is_some_and(ago)
        || m.accounts.iter().any(|a| next(a.next_check) || a.usage.as_ref().is_some_and(use_moved))
        || m.desktop.accounts.iter().any(|d| d.sign_in_until.is_some_and(days) || d.usage.as_ref().is_some_and(use_moved))
}
