// Tests for calc.rs: the span, the pace and where it leads, on made-up and sample histories.

use super::*;

const MIN: i64 = 60_000;
const NOW: i64 = 1_797_671_455_260;

// An account with these checks and 5-hour / weekly figures (%, reset).
fn acct(history: Vec<(i64, i64, i64)>, five: (i64, Option<i64>), week: (i64, Option<i64>)) -> Acct {
    let w = |(u, resets_at): (i64, Option<i64>)| UseWin { u, resets_at };
    let usage = AcctUse { five: w(five), week: w(week), ..Default::default() };
    Acct { usage: Some(usage), history, ..Default::default() }
}

// Checks every `step` min over the last `mins` min, the 5-hour % from `u0` rising `per`
// per min (rounded down, as Anthropic's whole numbers).
fn rising(mins: i64, step: i64, u0: f64, per: f64) -> Vec<(i64, i64, i64)> {
    (0..=mins / step).map(|i| (NOW - mins * MIN + i * step * MIN, (u0 + per * (i * step) as f64) as i64, 20)).collect()
}

#[test]
fn geometry_is_chart_js_box() {
    let g = Geo { w: 300.0, start: 0, end: 5 * 3_600_000 };
    assert_eq!((g.x(0), g.x(g.end)), (24.0, 290.0));
    assert_eq!((g.y(0.0), g.y(100.0), g.y(50.0)), (86.0, 13.0, 49.5));
}

#[test]
fn pace_is_the_least_squares_slope_of_the_last_20_min() {
    // 1% a minute, checked every 2 min for an hour: only the last 20 min count.
    let h = rising(60, 2, 10.0, 1.0);
    let s = pace(&h, false, NOW - FIVE_LEN, NOW).unwrap();
    assert!((s * MIN as f64 - 1.0).abs() < 1e-9, "{s}");
    // Whole numbers: 10, 10, 11, 12, 12, 13 four minutes apart.
    let h: Vec<_> = [10, 10, 11, 12, 12, 13].iter().enumerate().map(|(i, &u)| (NOW - 20 * MIN + i as i64 * 4 * MIN, u, 0)).collect();
    // By hand: t = 0, 4, .. 20 min (mean 10), Σdt² = 280, Σ(dt·u) = 44: 44 / 280 per min.
    let s = pace(&h, false, 0, NOW).unwrap() * MIN as f64;
    assert!((s - 44.0 / 280.0).abs() < 1e-9, "{s}");
}

#[test]
fn no_pace_without_two_checks_a_rise_or_recent_movement() {
    let one = vec![(NOW - 5 * MIN, 40, 0)];
    assert_eq!(pace(&one, false, 0, NOW), None, "one check");
    assert_eq!(pace(&[], false, 0, NOW), None, "none");
    let falling: Vec<_> = (0..5).map(|i| (NOW - 20 * MIN + i * 5 * MIN, 50 - i, 0)).collect();
    assert_eq!(pace(&falling, false, 0, NOW), None, "falling");
    // Rose, then flat for the last 10 min: paused.
    let h = vec![(NOW - 20 * MIN, 10, 0), (NOW - 15 * MIN, 20, 0), (NOW - 9 * MIN, 30, 0), (NOW - MIN, 30, 0)];
    assert_eq!(pace(&h, false, 0, NOW), None, "flat for 10 min");
    // A single check in the last 10 min is no sign of a pause.
    let h = vec![(NOW - 20 * MIN, 10, 0), (NOW - 15 * MIN, 20, 0), (NOW - MIN, 30, 0)];
    assert!(pace(&h, false, 0, NOW).is_some());
    // Checks before the window started (a new window) do not count.
    let h = vec![(NOW - 15 * MIN, 90, 0), (NOW - 5 * MIN, 1, 0), (NOW - MIN, 3, 0)];
    let s = pace(&h, false, NOW - 6 * MIN, NOW).unwrap() * MIN as f64;
    assert!((s - 0.5).abs() < 1e-9, "{s}");
    // Same times: no slope.
    assert_eq!(pace(&[(NOW - MIN, 1, 0), (NOW - MIN, 3, 0)], false, 0, NOW), None);
    // The weekly column when asked.
    let h: Vec<_> = (0..5).map(|i| (NOW - 20 * MIN + i * 5 * MIN, 7, 10 + i)).collect();
    assert!(pace(&h, true, 0, NOW).is_some() && pace(&h, false, 0, NOW).is_none());
}

#[test]
fn the_pace_reaches_100_before_the_reset() {
    // 50% now at 1%/min, reset in 2 h: used up in 50 min.
    let a = acct(rising(20, 2, 30.0, 1.0), (50, Some(NOW + 120 * MIN)), (20, Some(NOW + 3 * 86_400_000)));
    let c = build(&a, false, 95, NOW, 300.0);
    let p = c.proj.unwrap();
    assert!((p.te - (NOW + 50 * MIN)).abs() <= 1, "{}", p.te - NOW);
    assert!((p.ue - 100.0).abs() < 1e-6 && p.te < p.end && p.end == NOW + 120 * MIN);
    assert_eq!((c.g.start, c.g.end), (NOW + 120 * MIN - FIVE_LEN, NOW + 120 * MIN));
}

#[test]
fn the_pace_stops_at_the_reset_when_it_comes_first() {
    // 50% at 1%/min, reset in 30 min: about 80% then.
    let a = acct(rising(20, 2, 30.0, 1.0), (50, Some(NOW + 30 * MIN)), (20, None));
    let p = build(&a, false, 95, NOW, 300.0).proj.unwrap();
    assert_eq!(p.te, p.end);
    assert!((p.ue - 80.0).abs() < 1e-6, "{}", p.ue);
}

#[test]
fn no_pace_line_on_the_weekly_chart_at_100_or_without_a_reset() {
    let h = rising(20, 2, 30.0, 1.0);
    let a = acct(h.clone(), (50, Some(NOW + 30 * MIN)), (50, Some(NOW + 86_400_000)));
    assert!(build(&a, true, 99, NOW, 300.0).proj.is_none(), "weekly");
    assert!(build(&acct(h.clone(), (100, Some(NOW + 30 * MIN)), (0, None)), false, 95, NOW, 300.0).proj.is_none(), "100%");
    let c = build(&acct(h, (50, None), (0, None)), false, 95, NOW, 300.0);
    assert!(c.proj.is_none() && !c.has_reset(), "no reset");
    assert_eq!((c.g.start, c.g.end), (NOW - FIVE_LEN, NOW), "the last 5 h to now");
}

#[test]
fn points_and_tracked_since() {
    // Recording began 30 min ago, inside the window: "Tracked since"; the figure carried to now.
    let a = acct(vec![(NOW - 30 * MIN, 5, 10), (NOW - 10 * MIN, 8, 11)], (9, Some(NOW + 60 * MIN)), (12, None));
    let c = build(&a, false, 95, NOW, 300.0);
    assert_eq!(c.first, Some(NOW - 30 * MIN));
    assert_eq!(c.pts, vec![(NOW - 30 * MIN, 5), (NOW - 10 * MIN, 8), (NOW, 9)]);
    let c = build(&a, true, 99, NOW, 300.0);
    assert_eq!(c.pts.last(), Some(&(NOW, 12)));
    // No usage yet: nothing to draw but the frame.
    let c = build(&Acct { history: a.history.clone(), ..Default::default() }, false, 95, NOW, 300.0);
    assert!(c.w.is_none() && c.proj.is_none() && c.pts.len() == 2);
}

#[test]
fn every_sample_chart_stays_in_its_box() {
    for (name, json) in samples::ALL {
        let m = samples::model(json);
        for a in &m.accounts {
            for week in [false, true] {
                let c = build(a, week, 95, m.now, 300.0);
                assert!(c.g.end - c.g.start == if week { WEEK_LEN } else { FIVE_LEN }, "{name}");
                assert!(c.pts.windows(2).all(|p| p[0].0 <= p[1].0), "{name}: in time order");
                for &(t, _) in &c.pts {
                    assert!((24.0..=290.0).contains(&c.g.x(t)), "{name}: {t}");
                }
                if let Some(p) = c.proj {
                    assert!(!week && p.te > p.now && p.te <= p.end && p.ue <= 100.0 + 1e-6, "{name}: {p:?}");
                }
            }
        }
    }
}

#[test]
fn day_dash_month_is_the_local_date() {
    const DAY: i64 = 86_400_000;
    assert_eq!(day_dash_month(0, 0), "1-1");
    assert_eq!(day_dash_month(11_017 * DAY, 0), "1-3", "2000-03-01");
    assert_eq!(day_dash_month(19_782 * DAY, 0), "29-2", "2024-02-29");
    assert_eq!(day_dash_month(19_782 * DAY - 1, 0), "28-2");
    assert_eq!(day_dash_month(19_782 * DAY - 1, 3_600_000), "29-2", "an hour east");
    assert_eq!(day_dash_month(-1, 0), "31-12", "1969-12-31");
}
