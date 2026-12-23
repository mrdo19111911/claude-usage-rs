// Where a chart's words go and what the pointer shows, pure (chart.js winChart's labels,
// the mousemove handler and paceTip): chart units, (x, baseline y) as SVG text has them.

use super::*;

// SVG text-anchor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Anchor {
    Start,
    Mid,
    End,
}

// A label: its text, (x, baseline y) in chart units, its anchor.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Label {
    pub(super) s: String,
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) a: Anchor,
}

impl Label {
    fn new(s: impl Into<String>, x: f32, y: f32, a: Anchor) -> Label {
        Label { s: s.into(), x, y, a }
    }
}

// chart.js's guess of a label's width: 6.5 per character.
pub(super) fn est(s: &str) -> f32 {
    s.chars().count() as f32 * 6.5
}

// A reset's mark: its line's x, "reset" over it and its time under the axis.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ResetMark {
    pub(super) x: f32,
    pub(super) word: Label,
    pub(super) time: Label,
}

// The x axis: each tick's x with its label (None: left out, its line stays), the reset that
// has passed and the one ahead.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Axis {
    pub(super) ticks: Vec<(f32, Option<String>)>,
    pub(super) passed: Option<ResetMark>,
    pub(super) reset: Option<ResetMark>,
}

// A reset's time: "14:00", the weekly one "Thu 14:00".
fn when(t: i64, week: bool) -> String {
    if week { format!("{} {}", weekday(t), hhmm(t)) } else { hhmm(t) }
}

// Ticks each whole hour (5-hour, "14:00") or local midnight (weekly, "3-11"); `off(t)` this
// computer's offset from UTC at time t (it moves with daylight saving). A tick label under
// the reset's time, or near a passed reset's, is left out (chart.js winChart).
pub(super) fn axis(c: &Chart, off: impl Fn(i64) -> i64) -> Axis {
    let (g, base) = (&c.g, HT - 5.0);
    let (top, right) = (PAD_T - 4.0, g.w - 1.0);
    let rx = g.x(g.end);
    let reset = c.has_reset().then(|| {
        let word = Label::new("reset", right, top, Anchor::End);
        ResetMark { x: rx, word, time: Label::new(when(g.end, c.week), right, base, Anchor::End) }
    });
    let rw = reset.as_ref().map_or(0.0, |m| est(&m.time.s) + 20.0);
    let passed = c.passed.map(|t| {
        let (px, lab) = (g.x(t), when(t, c.week));
        // Near the right edge it ends there instead of running off.
        let (lx, a) = if px + est(&lab) / 2.0 > right { (right, Anchor::End) } else { (px, Anchor::Mid) };
        ResetMark { x: px, word: Label::new("reset", lx, top, a), time: Label::new(lab, lx, base, a) }
    });
    let near = |x: f32| passed.as_ref().is_some_and(|p| (x - p.x).abs() < est(&p.time.s) / 2.0 + 16.0);
    let ticks = ticks_by(g.start, g.end, c.week, &off)
        .into_iter()
        .map(|t| {
            let x = g.x(t);
            let keep = x < rx - rw && !near(x);
            (x, keep.then(|| if c.week { day_dash_month(t, off(t)) } else { hhmm(t) }))
        })
        .collect();
    Axis { ticks, passed, reset }
}

// "now" over its line; near the reset it moves left so it does not cover "reset".
pub(super) fn now_label(c: &Chart) -> Label {
    Label::new("now", c.g.x(c.now).min(c.g.x(c.g.end) - 40.0), PAD_T - 4.0, Anchor::Mid)
}

// The steady-use line's label: its centre, its angle in degrees (SVG's, clockwise).
pub(super) fn steady(c: &Chart) -> ((f32, f32), f32) {
    let g = &c.g;
    let deg = (g.y(100.0) - g.y(0.0)).atan2(g.x(g.end) - g.x(g.start)).to_degrees();
    ((g.x(g.start + (g.end - g.start) / 2), g.y(50.0)), deg)
}

// The pace line's short label ("~21:20" or "~91%"): right of the line's end when it fits
// before the reset, else under it.
pub(super) fn proj_label(c: &Chart, p: &Proj) -> Label {
    let s = if p.te < p.end { format!("~{}", hhmm(p.te)) } else { format!("~{}%", p.ue.round() as i64) };
    let (ex, ey) = (c.g.x(p.te), c.g.y(p.ue));
    if ex + 6.0 + est(&s) < c.g.x(c.g.end) {
        Label::new(s, ex + 6.0, ey + 4.0, Anchor::Start)
    } else {
        Label::new(s, ex - 4.0, ey + if p.ue > 50.0 { 12.0 } else { -6.0 }, Anchor::End)
    }
}

// "Tracked since 14:05" beside where the line starts, on the side with room.
pub(super) fn since_label(c: &Chart, t: i64) -> Label {
    let fx = c.g.x(t);
    let right = fx > (PAD_L + c.g.w - PAD_R) / 2.0;
    let x = fx + if right { -6.0 } else { 6.0 };
    Label::new(format!("Tracked since {}", hhmm(t)), x, c.g.y(70.0), if right { Anchor::End } else { Anchor::Start })
}

// "57%" beside the dot now: left of it near the right edge, under it near the top.
pub(super) fn pct_label(c: &Chart, u: i64) -> Label {
    let nx = c.g.x(c.now);
    let left = nx > c.g.w - PAD_R - 40.0;
    let y = c.g.y(u as f64) + if u > 85 { 16.0 } else { -6.0 };
    Label::new(format!("{u}%"), nx + if left { -9.0 } else { 9.0 }, y, if left { Anchor::End } else { Anchor::Start })
}

// What a tooltip tells: the figure in force at a time, or where the pace leads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Tip {
    At(i64, i64),
    Pace(Proj),
}

// The pointer at chart x `sx`: the hover line's x and the tooltip (chart.js mousemove).
// Right of now with a pace line: what that line expects; else the last point at or left
// of the pointer. Nothing under 2 points.
pub(super) fn pick(c: &Chart, sx: f32) -> Option<(f32, Tip)> {
    if c.pts.len() < 2 {
        return None;
    }
    if let Some(p) = c.proj.filter(|p| sx > c.g.x(p.now)) {
        return Some((c.g.x(p.te), Tip::Pace(p)));
    }
    let &(t, u) = c.pts.iter().rev().find(|q| c.g.x(q.0) <= sx).unwrap_or(&c.pts[0]);
    Some((c.g.x(t), Tip::At(t, u)))
}

// The tooltip's two lines (the first muted, the second after the series key): "Thu 14:05"
// and "Weekly 24%", or paceTip's.
pub(super) fn tip_text(c: &Chart, tip: &Tip) -> [String; 2] {
    match *tip {
        Tip::At(t, u) => [when(t, c.week), format!("{} {u}%", if c.week { "Weekly" } else { "5-hour" })],
        Tip::Pace(p) => {
            let m = ((p.te - p.now) as f64 / 60_000.0).round() as i64;
            let inm = if m >= 60 { format!("{}h{:02}m", m / 60, m % 60) } else { format!("{m} min") };
            let say = if p.te < p.end {
                format!("used up at {} (in {inm})", hhmm(p.te))
            } else {
                format!("about {}% used when it resets ({})", p.ue.round() as i64, hhmm(p.end))
            };
            ["If you keep this pace (last 20 min):".into(), say]
        }
    }
}

#[cfg(test)]
#[path = "marks_tests.rs"]
mod tests;
