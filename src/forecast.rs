// Checking less by predicting use (docs/specs/check-forecast.md): the 5-hour pace, how long
// the next check may wait, and the % shown between checks. Pure: no clock, no state.

use crate::*;

const MIN: i64 = 60_000;
const FIVE_LEN: i64 = 5 * HOUR;
// The checks the pace is taken over.
const PACE_SPAN: i64 = 30 * MIN;
// The longest wait: a burst right after a check is still met (the spec's replay).
const LONGEST: i64 = 20 * MIN;
// With no pace known yet.
const NO_PACE: i64 = 10 * MIN;
// The share of the time to `highPct` that is waited.
const SHARE: f64 = 0.7;
// About the fastest use seen, % a minute.
const FASTEST: f64 = 2.0;
// So long after a 429's wait ended, checks keep AFTER_429 apart at least.
const WARY: i64 = 2 * HOUR;
const AFTER_429: i64 = 2 * MIN;

// What is known of an account besides its last figures.
pub(crate) struct Past<'a> {
    // (time, 5-hour %, weekly %), oldest first.
    pub(crate) history: &'a [(i64, i64, i64)],
    pub(crate) slow_until: i64,
}

// The 5-hour use in % a minute at `t`, never negative: first to last over the last 30 min's
// checks of this window (else its last 2). None with fewer than 2, or no window running.
pub(crate) fn pace(history: &[(i64, i64, i64)], resets_at: Option<i64>, t: i64) -> Option<f64> {
    let from = resets_at.filter(|r| *r > t)? - FIVE_LEN;
    let lo = history.partition_point(|p| p.0 < from);
    let hi = history.partition_point(|p| p.0 <= t);
    let mut h = history.get(lo..hi)?;
    if let Some(i) = h.windows(2).rposition(|p| p[1].1 < p[0].1) {
        h = &h[i + 1..];
    }
    let recent = &h[h.partition_point(|p| p.0 < t - PACE_SPAN)..];
    let h = if recent.len() >= 2 { recent } else { &h[h.len().saturating_sub(2)..] };
    let (a, b) = (h.first()?, h.last()?);
    (b.0 > a.0).then(|| (b.1 - a.1) as f64 * MIN as f64 / (b.0 - a.0) as f64)
}

// The wait (ms) after figures `u` got at `t`, for the account in use, not full.
pub(crate) fn wait_ms(u: &Usage, past: &Past, t: i64, c: &PollCfg) -> i64 {
    let (high, least) = (c.high_pct as i64, c.high_min as i64 * MIN);
    if u.five.u >= high {
        least
    } else if u.week.u >= c.week_high_pct as i64 {
        week_high_ms(c)
    } else {
        let left = (high - u.five.u) as f64;
        let room = ((left / FASTEST * MIN as f64) as i64).max(2 * MIN);
        let by_pace = match pace(past.history, u.five.resets_at, t) {
            // A pace of 0 gives infinity, which the cast and LONGEST bound.
            Some(p) => ((SHARE * left / p * MIN as f64) as i64).min(LONGEST),
            None => NO_PACE,
        };
        by_pace.min(room).max(least)
    }
}

// `wait` made no shorter than AFTER_429 for a while after a 429's wait, predicted or by tiers.
pub(crate) fn wary(wait: i64, slow_until: i64, t: i64) -> i64 {
    if t - slow_until < WARY { wait.max(AFTER_429) } else { wait }
}

// The 5-hour % expected at `t`, to show between checks; None when the last figure says as much.
pub(crate) fn estimate(u: &Usage, past: &Past, t: i64) -> Option<i64> {
    let age = t - u.fetched_at;
    let full = u.five.u >= 100 || u.week.u >= 100;
    if age < MIN || full || u.five.resets_at.is_none_or(|r| r <= t) {
        return None;
    }
    let p = pace(past.history, u.five.resets_at, u.fetched_at).filter(|p| *p > 0.0)?;
    let e = (u.five.u as f64 + p * age.min(LONGEST) as f64 / MIN as f64).round().min(99.0) as i64;
    (e > u.five.u).then_some(e)
}

#[cfg(test)]
#[path = "forecast_tests.rs"]
mod tests;
