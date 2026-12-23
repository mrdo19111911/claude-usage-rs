// The usage charts of the dashboard window (chart.js winChart, pace, paceTip, the hover):
// one limit window of an account over its span, its limit line, its reset, the pace line
// and where it is heading; under the pointer, the line at that time and its tooltip.
// Parts: calc.rs (the figures), marks.rs (where words go, the tooltip's), draw.rs, hover.rs.

use super::*;

mod calc;
mod draw;
mod hover;
mod marks;
// Named, not globbed: calc has a `pace`, as the tray does.
use calc::{day_dash_month, Chart, Proj, HT, PAD_L, PAD_R, PAD_T};
use draw::Pen;
use marks::{axis, now_label, pct_label, pick, proj_label, since_label, steady, tip_text, Anchor, Label, ResetMark};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Which {
    Five,
    Week,
}

// A chart's height (chart.js Ht = 104 CSS px).
pub(crate) fn height(f: &Frame) -> i32 {
    f.px(104)
}

// chart.js's least width (card.js, sides.js: W = max(300, the pane)): a narrower pane shows
// the 300-wide picture scaled down to fit, words too (docs/specs/account-cards.md, "Less
// space").
const MIN_W: f32 = 300.0;

// How much a chart `w` device px wide is scaled: 1 from 300 CSS px up.
fn shrink(f: &Frame, w: i32) -> f32 {
    (w as f32 / f.s / MIN_W).clamp(0.0, 1.0)
}

// The height of a chart `w` device px wide: 104 CSS px, less under 300 CSS px wide.
pub(crate) fn height_for(f: &Frame, w: i32) -> i32 {
    (HT * f.s * shrink(f, w)).round() as i32
}

// The auto-switch line of a window (chart.js lim): the weekly one is 99 when not given.
fn limit(m: &DashModel, week: bool) -> i64 {
    match (week, m.settings.week_threshold) {
        (false, _) => m.settings.threshold,
        (true, t) if t > 0 => t,
        _ => 99,
    }
}

// Draws `a`'s `which` window in `r` (its usage is Some); with the pointer in `r`, the
// vertical line and the tooltip (Frame::tooltip) too. `now`: the app's clock.
pub(crate) fn draw(f: &mut Frame, r: Rect, a: &Acct, which: Which, m: &DashModel, now: i64) {
    if f.dry {
        return;
    }
    // The picture: scaled down whole in a pane under 300 CSS px (as tall as `r` at most).
    let k = shrink(f, r.w());
    let pic = Rect::new(r.l, r.t, r.r, r.t + height_for(f, r.w()).min(r.h()));
    // The hover line follows the pointer: repaint on each move in here.
    f.mark_live(pic);
    if !f.shown_rect(pic) || pic.w() <= 0 || pic.h() <= 0 {
        return;
    }
    let week = which == Which::Week;
    // The pane's width in CSS px is chart.js's W (card.js pane), 300 at least.
    let c = calc::build(a, week, limit(m, week), now, (r.w() as f32 / f.s).max(MIN_W));
    let col = if week { WEEK_C } else { FIVE_C };
    let pen = Pen::new(r.l as f32, r.t as f32, f.s * k, f.s);
    draw::paint(f, &pen, &c, col, local_offset);
    hover::hover(f, pic, &pen, &c, col);
}

#[cfg(test)]
#[path = "chart/chart_tests.rs"]
mod tests;
