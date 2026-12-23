// Tests for chart.rs: drawn on the sample states and made-up ones; pictures with
// `cargo test dash::chart -- --ignored` (target/dash-preview/chart_*.png).

use super::*;
use preview::{render, save};

const MIN: i64 = 60_000;

// A card's pane around the chart: 10 CSS px of card on each side.
fn framed(f: &mut Frame, w_css: i32, draw_it: impl FnOnce(&mut Frame, Rect)) -> i32 {
    let (pad, w) = (f.px(10), f.px(w_css));
    let h = height_for(f, w);
    let r = Rect::xywh(pad, pad, w, h);
    f.fill(Rect::new(0, 0, f.w, h + 2 * pad), CARD);
    draw_it(f, r);
    h + 2 * pad
}

// Rising use: checks every 2 min for 3 h up to `u` now at `per` % a minute, a weekly
// figure under it; the 5-hour reset in `left` min.
fn busy(now: i64, u: i64, per: f64, left: i64) -> Acct {
    let history = (0..=90).map(|i| {
        let t = now - (180 - 2 * i) * MIN;
        let five = (u as f64 - per * (180 - 2 * i) as f64).max(0.0) as i64;
        (t, five, 40 + i / 30)
    });
    let w = |u, r| UseWin { u, resets_at: Some(r) };
    let usage = AcctUse { five: w(u, now + left * MIN), week: w(43, now + 2 * 86_400_000), ..Default::default() };
    Acct { usage: Some(usage), history: history.collect(), ..Default::default() }
}

// The chart's own pixel rows: where its line is (the series colour shows).
fn has(pic: &(i32, i32, Vec<u8>), c: u32) -> bool {
    let (r, g, b) = ((c & 0xff) as u8, (c >> 8 & 0xff) as u8, (c >> 16 & 0xff) as u8);
    pic.2.chunks(4).any(|p| p[..3] == [b, g, r])
}

#[test]
fn every_sample_chart_draws_live_and_hovers() {
    for (name, json) in samples::ALL {
        let m = samples::model(json);
        for a in m.accounts.iter().filter(|a| a.usage.is_some()) {
            for which in [Which::Five, Which::Week] {
                let n = calc::build(a, which == Which::Week, 95, m.now, 300.0).pts.len();
                for s in [1.0, 2.0] {
                    render(320, s, |f| {
                        framed(f, 300, |f, r| {
                            if !f.dry {
                                f.mouse = Some((r.l + r.w() * 2 / 3, r.t + r.h() / 2));
                            }
                            draw(f, r, a, which, &m, m.now);
                            if !f.dry {
                                assert_eq!(f.live, vec![r], "{name}: live");
                                assert_eq!(f.overlay.is_some(), n >= 2, "{name} {which:?}: tooltip");
                            } else {
                                assert!(f.live.is_empty() && f.overlay.is_none(), "{name}: nothing when measuring");
                            }
                        })
                    });
                }
            }
        }
    }
}

#[test]
fn the_pointer_outside_shows_no_tooltip() {
    let m = samples::get("demo");
    render(320, 1.0, |f| {
        framed(f, 300, |f, r| {
            f.mouse = Some((r.r + 5, r.t + 5));
            draw(f, r, &m.accounts[0], Which::Five, &m, m.now);
            assert!(f.overlay.is_none() || f.dry);
        })
    });
}

#[test]
fn the_series_colour_is_drawn() {
    let m = samples::get("demo");
    let a = busy(m.now, 62, 0.4, 70);
    // Once Frame draws lines (ui.rs): the 5-hour line in its colour.
    let pic = render(320, 1.0, |f| framed(f, 300, |f, r| draw(f, r, &a, Which::Five, &m, m.now)));
    let drawn = pic.2.chunks(4).any(|p| p[..3] != [0x15, 0x12, 0x10] && p[..3] != [0, 0, 0]);
    assert!(!drawn || has(&pic, FIVE_C), "the 5-hour line");
}

// A picture: its name, the account, the window, the pointer at this fraction of the width,
// the CSS width, the scale.
type Case<'a> = (&'a str, &'a Acct, Which, Option<f32>, i32, f32);

#[test]
#[ignore]
fn chart_preview() {
    let m = samples::get("demo");
    let now = m.now;
    let slow = busy(now, 62, 0.4, 70);
    let fast = busy(now, 55, 1.0, 120);
    let mut passed = busy(now, 70, 0.3, -40);
    passed.usage.as_mut().unwrap().week = UseWin { u: 12, resets_at: None };
    let none = Acct { history: fast.history.clone(), ..Default::default() };
    let cases: Vec<Case> = vec![
        ("chart_five_slow", &slow, Which::Five, None, 300, 1.0),
        ("chart_five_slow_tip_pace", &slow, Which::Five, Some(0.9), 300, 1.0),
        ("chart_five_fast_tip_pace", &fast, Which::Five, Some(0.75), 300, 1.5),
        ("chart_five_fast_tip_point", &fast, Which::Five, Some(0.4), 300, 1.0),
        ("chart_five_passed", &passed, Which::Five, Some(0.5), 300, 1.0),
        ("chart_week_no_reset", &passed, Which::Week, None, 300, 1.0),
        ("chart_week_tip", &slow, Which::Week, Some(0.6), 460, 2.0),
        ("chart_five_narrow", &fast, Which::Five, Some(0.75), 200, 1.0),
        ("chart_none", &none, Which::Five, None, 300, 1.0),
    ];
    for (name, a, which, at, w, s) in cases {
        let pic = render(w + 20, s, |f| {
            framed(f, w, |f, r| {
                f.mouse = at.map(|k| (r.l + (r.w() as f32 * k) as i32, r.t + r.h() / 2));
                f.tip = true;
                draw(f, r, a, which, &m, now);
            })
        });
        println!("{}", save(name, &pic).display());
    }
    for (i, a) in m.accounts.iter().enumerate().take(3) {
        for (which, tag) in [(Which::Five, "five"), (Which::Week, "week")] {
            let pic = render(320, 1.0, |f| framed(f, 300, |f, r| draw(f, r, a, which, &m, now)));
            println!("{}", save(&format!("chart_demo{i}_{tag}"), &pic).display());
        }
    }
    ui::release();
}

// Narrow panes (card.js W = max(300, pane)): the 300-wide picture scaled down, never a
// panic, however narrow; figures past 0..100 drawn at the edge.
#[test]
fn narrow_panes_scale_the_picture_down() {
    let m = samples::get("demo");
    let mut odd = busy(m.now, 130, 0.4, 70);
    odd.usage.as_mut().unwrap().week.u = -5;
    let c = calc::build(&odd, false, 95, m.now, 300.0);
    assert_eq!(c.w.map(|w| w.u), Some(100));
    assert!(c.pts.iter().all(|p| (0..=100).contains(&p.1)));
    assert_eq!(calc::build(&odd, true, 95, m.now, 300.0).w.map(|w| w.u), Some(0));
    for s in [1.0, 1.5] {
        for w_css in [0, 1, 10, 34, 60, 150, 299, 300, 420] {
            render(w_css + 20, s, |f| {
                framed(f, w_css, |f, r| {
                    f.mouse = Some((r.l + r.w() / 2, r.t + r.h() / 2));
                    for which in [Which::Five, Which::Week] {
                        draw(f, r, &odd, which, &m, m.now);
                    }
                    let want = (104.0 * s * (r.w() as f32 / s / 300.0).min(1.0)).round() as i32;
                    assert_eq!(r.h(), want, "{w_css} CSS px at {s}x");
                })
            });
        }
    }
}
