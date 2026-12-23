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

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: i64 = 60_000;
    // A whole minute, and 10 s into it.
    const T0: i64 = 1_797_671_400_000;
    const T: i64 = T0 + 10_000;

    fn with_use(fetched_at: i64, five: Option<i64>) -> DashModel {
        let usage = AcctUse { fetched_at, five: UseWin { u: 40, resets_at: five }, ..Default::default() };
        DashModel { accounts: vec![Acct { usage: Some(usage), ..Default::default() }], ..Default::default() }
    }

    #[test]
    fn nothing_moves_inside_a_quiet_minute() {
        let m = with_use(T - 30 * MIN, Some(T + 90 * MIN + 10_000));
        assert!(!clock_moved(&m, T, T + 1_000));
        assert!(!clock_moved(&DashModel::default(), T, T + 1_000));
    }

    #[test]
    fn the_minute_seconds_ago_countdowns_and_resets_move_it() {
        let m = with_use(T - 30 * MIN, None);
        assert!(clock_moved(&m, T0 + 59_500, T0 + 60_500), "a new minute");
        assert!(clock_moved(&with_use(T - 5_000, None), T, T + 1_000), "5 s ago, then 6");
        // "in 1h30m" turns "in 1h29m" when 1h29m30s is left.
        let r = T + 89 * MIN + 30_000;
        assert!(clock_moved(&with_use(T - 30 * MIN, Some(r + 500)), T, T + 1_000));
        let at = with_use(T - 30 * MIN, Some(T + 500));
        assert!(clock_moved(&at, T, T + 1_000), "the reset passes");
        let mut m = DashModel::default();
        m.update.checked_at = Some(T - 2_000);
        assert!(clock_moved(&m, T, T + 1_000), "the update check's ago");
    }

    // The samples' clocks: a frame some seconds of a minute, not every second.
    #[test]
    fn a_page_moves_some_seconds_a_minute() {
        for (name, json) in crate::tray::dash::samples::ALL {
            let m = crate::tray::dash::samples::model(json);
            let t0 = m.now - m.now.rem_euclid(60_000);
            let n = (0..60).filter(|i| clock_moved(&m, t0 + i * 1_000, t0 + (i + 1) * 1_000)).count();
            println!("{name}: a frame {n} seconds a minute");
            assert!(n < 30, "{name}: {n}");
        }
    }
}
