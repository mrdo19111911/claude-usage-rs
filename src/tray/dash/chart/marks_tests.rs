// Tests for marks.rs: the axis labels left out, where the words go, the hover and its text.

use super::*;
use super::super::calc::{Geo, FIVE_LEN, WEEK_LEN};

const MIN: i64 = 60_000;
const H: i64 = 3_600_000;
// A whole hour (UTC), so ticks fall on whole numbers with offset 0.
const NOW: i64 = 499_000 * H;

// A chart from (time, %) points, the span [start, end], figures `u` now.
fn chart(pts: Vec<(i64, i64)>, start: i64, end: i64, u: i64, week: bool) -> Chart {
    let w = Some(Eff { u, resets_at: (end > NOW).then_some(end), was: None });
    let g = Geo { w: 300.0, start, end };
    Chart { g, week, now: NOW, lim: 95, w, pts, passed: None, proj: None, first: None }
}

fn five(end: i64) -> Chart {
    chart(vec![(end - FIVE_LEN + 30 * MIN, 10), (NOW - 20 * MIN, 30), (NOW, 40)], end - FIVE_LEN, end, 40, false)
}

#[test]
fn ticks_each_hour_and_none_under_the_reset_time() {
    // The reset at a whole hour: the last tick is at the right edge, under its time.
    let ax = axis(&five(NOW + 2 * H), |_| 0);
    assert_eq!(ax.ticks.len(), 5);
    let (x, lab) = ax.ticks.last().unwrap();
    assert_eq!((*x, lab), (290.0, &None), "under the reset's time");
    assert_eq!(ax.ticks[0], (five(NOW + 2 * H).g.x(NOW - 2 * H), Some(hhmm(NOW - 2 * H))));
    let r = ax.reset.unwrap();
    assert_eq!((r.x, r.word.s.as_str(), r.time.s.clone(), r.time.a), (290.0, "reset", hhmm(NOW + 2 * H), Anchor::End));
    assert_eq!((r.word.x, r.word.y, r.time.y), (299.0, 9.0, 99.0));
    // Every kept label stays left of the reset's time: chart.js's rule, x < rx - rw.
    let rw = est(&r.time.s) + 20.0;
    assert!(ax.ticks.iter().all(|(x, l)| l.is_none() == (*x >= 290.0 - rw)));
}

#[test]
fn ticks_near_a_passed_reset_lose_their_label() {
    // No reset ahead (the last 5 h to now), one passed 2 h ago at a whole hour.
    let mut c = chart(vec![(NOW - 4 * H, 50), (NOW - 2 * H, 0), (NOW, 0)], NOW - FIVE_LEN, NOW, 0, false);
    c.passed = Some(NOW - 2 * H);
    let ax = axis(&c, |_| 0);
    let p = ax.passed.unwrap();
    assert!(ax.reset.is_none());
    assert_eq!((p.word.a, p.time.x, p.time.s.clone()), (Anchor::Mid, c.g.x(NOW - 2 * H), hhmm(NOW - 2 * H)));
    for (x, lab) in &ax.ticks {
        let near = (x - p.x).abs() < est(&p.time.s) / 2.0 + 16.0;
        assert_eq!(lab.is_none(), near || *x >= 290.0, "tick at {x}");
    }
    assert!(ax.ticks.iter().any(|(x, l)| *x == p.x && l.is_none()), "the tick at the reset");
    // Near the right edge its words end there, never running off it.
    c.passed = Some(NOW - MIN);
    let p = axis(&c, |_| 0).passed.unwrap();
    let w = est(&p.time.s);
    let right = if p.time.a == Anchor::End { p.time.x } else { p.time.x + w / 2.0 };
    assert!(right <= 299.0 && p.word.a == p.time.a && p.word.x == p.time.x);
    assert!(w < 2.0 * (299.0 - p.x) || p.time.a == Anchor::End, "a 5-char time ends at the edge");
}

#[test]
fn weekly_ticks_are_local_midnights_labelled_day_month() {
    let end = NOW + 36 * H;
    let c = chart(vec![(end - WEEK_LEN + H, 1), (NOW, 30)], end - WEEK_LEN, end, 30, true);
    let off = 7 * H;
    let ax = axis(&c, |_| off);
    let ts = ticks(c.g.start, c.g.end, true, off);
    assert_eq!((ts.len(), ax.ticks.len()), (7, 7));
    for (t, (x, lab)) in ts.iter().zip(&ax.ticks) {
        assert_eq!(((t + off) % (24 * H), *x), (0, c.g.x(*t)), "a local midnight");
        if let Some(l) = lab {
            assert_eq!(l, &day_dash_month(*t, off));
        }
    }
    assert!(ax.ticks[0].1.is_some() && ax.ticks[6].1.is_none());
    assert_eq!(ax.reset.unwrap().time.s, format!("{} {}", weekday(end), hhmm(end)));
}

#[test]
fn now_steps_left_of_the_reset_and_the_steady_word_climbs() {
    let c = five(NOW + 5 * MIN);
    assert_eq!(now_label(&c).x, 290.0 - 40.0);
    let c = five(NOW + 2 * H);
    assert_eq!(now_label(&c).x, c.g.x(NOW));
    let ((x, y), deg) = steady(&c);
    assert_eq!((x, y), (157.0, 49.5));
    assert!((deg - (-73.0f32).atan2(266.0).to_degrees()).abs() < 1e-4 && deg < 0.0);
}

#[test]
fn percent_and_tracked_since_take_the_side_with_room() {
    let c = five(NOW + 2 * H);
    let l = pct_label(&c, 40);
    assert_eq!((l.s.as_str(), l.x, l.y, l.a), ("40%", c.g.x(NOW) + 9.0, c.g.y(40.0) - 6.0, Anchor::Start));
    let l = pct_label(&c, 90);
    assert_eq!(l.y, c.g.y(90.0) + 16.0, "under the dot near the top");
    let c = five(NOW + MIN);
    assert_eq!(pct_label(&c, 40).a, Anchor::End, "left of the dot at the right edge");
    let left = since_label(&c, c.g.start + H);
    assert_eq!((left.a, left.x, left.y), (Anchor::Start, c.g.x(c.g.start + H) + 6.0, c.g.y(70.0)));
    assert_eq!(left.s, format!("Tracked since {}", hhmm(c.g.start + H)));
    assert_eq!(since_label(&c, NOW - 10 * MIN).a, Anchor::End);
}

#[test]
fn the_pace_label_goes_right_when_it_fits_else_under() {
    let c = five(NOW + 2 * H);
    let p = Proj { now: NOW, te: NOW + 30 * MIN, ue: 100.0, end: NOW + 2 * H };
    let l = proj_label(&c, &p);
    assert_eq!((l.s.clone(), l.a, l.y), (format!("~{}", hhmm(p.te)), Anchor::Start, c.g.y(100.0) + 4.0));
    let p = Proj { now: NOW, te: NOW + 2 * H, ue: 81.4, end: NOW + 2 * H };
    let l = proj_label(&c, &p);
    assert_eq!((l.s.as_str(), l.a, l.x, l.y), ("~81%", Anchor::End, 286.0, c.g.y(81.4) + 12.0));
}

#[test]
fn the_pointer_picks_the_figure_in_force_or_the_pace() {
    let mut c = five(NOW + 2 * H);
    let (t0, t1) = (c.pts[0].0, c.pts[1].0);
    assert_eq!(pick(&c, 0.0), Some((c.g.x(t0), Tip::At(t0, 10))), "left of the first point");
    assert_eq!(pick(&c, c.g.x(t1) + 1.0), Some((c.g.x(t1), Tip::At(t1, 30))));
    assert_eq!(pick(&c, 299.0), Some((c.g.x(NOW), Tip::At(NOW, 40))), "right of now, no pace");
    let p = Proj { now: NOW, te: NOW + 40 * MIN, ue: 100.0, end: NOW + 2 * H };
    c.proj = Some(p);
    assert_eq!(pick(&c, c.g.x(NOW) + 0.5), Some((c.g.x(p.te), Tip::Pace(p))));
    assert_eq!(pick(&c, c.g.x(NOW)), Some((c.g.x(NOW), Tip::At(NOW, 40))), "at now: the figure");
    c.pts.truncate(1);
    assert_eq!(pick(&c, 100.0), None, "under 2 points");
}

#[test]
fn tooltip_words_as_chart_js() {
    let c = five(NOW + 2 * H);
    let t = NOW - 20 * MIN;
    assert_eq!(tip_text(&c, &Tip::At(t, 30)), [hhmm(t), "5-hour 30%".to_string()]);
    let mut w = c.clone();
    w.week = true;
    assert_eq!(tip_text(&w, &Tip::At(t, 24)), [format!("{} {}", weekday(t), hhmm(t)), "Weekly 24%".to_string()]);
    let head = "If you keep this pace (last 20 min):".to_string();
    let p = Proj { now: NOW, te: NOW + 32 * MIN + 20_000, ue: 100.0, end: NOW + 2 * H };
    assert_eq!(tip_text(&c, &Tip::Pace(p)), [head.clone(), format!("used up at {} (in 32 min)", hhmm(p.te))]);
    let p = Proj { te: NOW + 65 * MIN, ..p };
    assert_eq!(tip_text(&c, &Tip::Pace(p))[1], format!("used up at {} (in 1h05m)", hhmm(p.te)));
    let p = Proj { te: NOW + 2 * H, ue: 90.6, ..p };
    assert_eq!(tip_text(&c, &Tip::Pace(p)), [head, format!("about 91% used when it resets ({})", hhmm(p.end))]);
}
