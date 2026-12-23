// A chart's figures, pure (chart.js winSpan, winPoints, pace, winChart's projection): in
// chart units, the CSS px of chart.js's W x 104 viewBox, so the numbers are chart.js's own.
// The points reuse the tray widget's maths (tray/chart_data.rs span, points).

use super::*;

// chart.js winChart: Ht, L, R, T, B.
pub(super) const HT: f32 = 104.0;
pub(super) const PAD_L: f32 = 24.0;
pub(super) const PAD_R: f32 = 10.0;
pub(super) const PAD_T: f32 = 13.0;
pub(super) const PAD_B: f32 = 18.0;
// chart.js PACE_MS, FLAT_MS (docs/specs/account-cards.md, "Pace line").
pub(super) const PACE_MS: i64 = 20 * 60_000;
pub(super) const FLAT_MS: i64 = 10 * 60_000;
// The windows' spans (chart.js winChart span).
pub(super) const FIVE_LEN: i64 = 5 * 3_600_000;
pub(super) const WEEK_LEN: i64 = 7 * 86_400_000;

// Time across and % up in a W x 104 box (chart.js x, y).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Geo {
    pub(super) w: f32,
    pub(super) start: i64,
    pub(super) end: i64,
}

impl Geo {
    pub(super) fn x(&self, t: i64) -> f32 {
        let f = (t - self.start) as f64 / (self.end - self.start).max(1) as f64;
        PAD_L + f as f32 * (self.w - PAD_L - PAD_R)
    }
    pub(super) fn y(&self, u: f64) -> f32 {
        PAD_T + (1.0 - u as f32 / 100.0) * (HT - PAD_T - PAD_B)
    }
}

// Where the 5-hour use is heading at the pace (chart.js proj): from `now` to `te`, where it
// is at `ue` % (100, or less at the reset `end`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Proj {
    pub(super) now: i64,
    pub(super) te: i64,
    pub(super) ue: f64,
    pub(super) end: i64,
}

// One chart, worked out (chart.js winChart's values).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Chart {
    pub(super) g: Geo,
    pub(super) week: bool,
    pub(super) now: i64,
    // The auto-switch line, %.
    pub(super) lim: i64,
    // The window as effWin gives it; None: usage not checked yet.
    pub(super) w: Option<Eff>,
    // (time, %) up to now (winPoints).
    pub(super) pts: Vec<(i64, i64)>,
    // A reset that has passed in the span, marked until a check gives the next one.
    pub(super) passed: Option<i64>,
    pub(super) proj: Option<Proj>,
    // The first record, when inside (start, now): "Tracked since …".
    pub(super) first: Option<i64>,
}

impl Chart {
    // The reset is known and ahead: it is the right edge (chart.js hasReset).
    pub(super) fn has_reset(&self) -> bool {
        self.g.end > self.now
    }
}

// `a`'s 5-hour or weekly window at `now`, `w_css` CSS px wide, its auto-switch line at `lim`.
pub(super) fn build(a: &Acct, week: bool, lim: i64, now: i64, w_css: f32) -> Chart {
    let len = if week { WEEK_LEN } else { FIVE_LEN };
    // Figures past 0..100 are drawn at the edge, by the line, the dot, its % and the pace
    // alike (the line's maths clamps them).
    let w = a.usage.as_ref().map(|u| eff_win(if week { &u.week } else { &u.five }, now));
    let w = w.map(|w| Eff { u: w.u.clamp(0, 100), ..w });
    let (start, end) = span(w.and_then(|w| w.resets_at), now, len);
    let was = w.and_then(|w| w.was);
    let mut pts = points(&a.history, week, start, now, w.map(|w| w.u), was);
    pts.iter_mut().for_each(|p| p.1 = p.1.clamp(0, 100));
    let passed = was.filter(|&t| t > start && t <= now);
    // No line at 100%, with an unknown reset, or on the weekly chart: a 20-min pace says
    // nothing about a week.
    let proj = w.filter(|w| !week && end > now && w.u < 100).and_then(|w| {
        let s = pace(&a.history, week, start, now)?;
        let te = (now as f64 + (100 - w.u) as f64 / s).min(end as f64);
        Some(Proj { now, te: te as i64, ue: w.u as f64 + s * (te - now as f64), end })
    });
    // Anthropic gives only the figures now: the line starts when recording did.
    let first = a.history.first().map(|p| p.0).filter(|&t| t > start && t < now);
    let g = Geo { w: w_css, start, end };
    Chart { g, week, now, lim, w, pts, passed, proj, first }
}

// The pace now in % per ms (chart.js pace): the least-squares slope through this window's
// checks of the last 20 min; None with under 2 checks, when not rising, or when the % has
// not moved for the last 10 min (use has paused, so an older pace would be stale).
pub(super) fn pace(hist: &[(i64, i64, i64)], week: bool, start: i64, now: i64) -> Option<f64> {
    let k = |p: &(i64, i64, i64)| if week { p.2 } else { p.1 };
    let from = start.max(now - PACE_MS);
    let sel = || hist.iter().filter(move |p| p.0 >= from && p.0 <= now);
    let mut flat = sel().filter(|p| p.0 >= now - FLAT_MS).map(k);
    if let Some(v0) = flat.next() {
        let (mut n, mut same) = (1, true);
        for v in flat {
            n += 1;
            same &= v == v0;
        }
        if n >= 2 && same {
            return None;
        }
    }
    // Times from `now`, so f64 keeps every ms.
    let (mut n, mut st, mut su) = (0.0f64, 0.0f64, 0.0f64);
    for p in sel() {
        n += 1.0;
        st += (p.0 - now) as f64;
        su += k(p) as f64;
    }
    if n < 2.0 {
        return None;
    }
    let (mt, mu) = (st / n, su / n);
    let (mut d, mut c) = (0.0f64, 0.0f64);
    for p in sel() {
        let dt = (p.0 - now) as f64 - mt;
        d += dt * dt;
        c += dt * (k(p) as f64 - mu);
    }
    if d == 0.0 {
        return None;
    }
    let s = c / d;
    (s > 0.0).then_some(s)
}

// "3-11": the local day and month of `t` (chart.js ticks' weekly label), `off` this
// computer's offset from UTC in ms.
pub(super) fn day_dash_month(t: i64, off: i64) -> String {
    // Days since 1970-01-01 to a civil date (H. Hinnant's days_from_civil, inverted).
    let z = (t + off).div_euclid(86_400_000) + 719_468;
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{d}-{m}")
}

#[cfg(test)]
#[path = "calc_tests.rs"]
mod tests;
