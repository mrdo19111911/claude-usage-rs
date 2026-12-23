// Paints a chart as chart.js winChart's SVG, in the same order: grid, ticks, resets, the
// auto-switch line, steady use, now, the pace line, "Tracked since", the usage line, the dot
// and its %. Lines by GDI+ (Frame::line), words by GDI (Frame::text).

use super::*;

// `.pane svg text` (style.css): 10px; the reset's time is 600 weight.
const TXT: Font = Font::ui(100, false);
const TXT_B: Font = Font::ui(100, true);
// stroke-opacity .55 and .7.
const A55: u8 = 140;
const A70: u8 = 179;

// Chart units (CSS px of the W x 104 box) to page px: `r`'s top left, `s` device px per unit;
// the words' fonts at that scale.
#[derive(Clone, Copy, Debug)]
pub(super) struct Pen {
    pub(super) l: f32,
    pub(super) t: f32,
    pub(super) s: f32,
    pub(super) txt: Font,
    pub(super) bold: Font,
}

impl Pen {
    // On a frame of `fs` device px per CSS px; `s` under it: the picture scaled down, its
    // words too (an SVG in a pane narrower than its viewBox).
    pub(super) fn new(l: f32, t: f32, s: f32, fs: f32) -> Pen {
        let k = s / fs;
        let size = |f: Font| if k < 1.0 { Font { tenths: ((f.tenths as f32 * k).round() as u16).max(10), ..f } } else { f };
        Pen { l, t, s, txt: size(TXT), bold: size(TXT_B) }
    }
    pub(super) fn p(&self, x: f32, y: f32) -> (f32, f32) {
        (self.l + x * self.s, self.t + y * self.s)
    }
    // A straight line between chart points in `ink` (colour, alpha), `w` CSS px wide.
    fn line(&self, f: &mut Frame, a: (f32, f32), b: (f32, f32), ink: (u32, u8), w: f32, st: Stroke) {
        f.line(self.p(a.0, a.1), self.p(b.0, b.1), ink.0, ink.1, w * self.s, st);
    }
    // A level or upright line, `w` CSS px wide, on whole pixels (an SVG line at a whole
    // unit would blur over two).
    pub(super) fn rule(&self, f: &mut Frame, a: (f32, f32), b: (f32, f32), ink: (u32, u8), w: f32, st: Stroke) {
        let (wd, (ax, ay), (bx, by)) = (w * self.s, self.p(a.0, a.1), self.p(b.0, b.1));
        let snap = |v: f32| if (wd.round() as i32) % 2 == 1 { v.floor() + 0.5 } else { v.round() };
        let (ax, bx) = if ax == bx { (snap(ax), snap(bx)) } else { (ax, bx) };
        let (ay, by) = if ay == by { (snap(ay), snap(by)) } else { (ay, by) };
        f.line((ax, ay), (bx, by), ink.0, ink.1, wd, st);
    }
    // stroke-dasharray in CSS px of a `w` wide line with SVG's butt caps: Frame's dashes
    // have round caps reaching w/2 past each end, so each dash is drawn `w` shorter.
    fn dash(&self, on: f32, off: f32, w: f32) -> Stroke {
        Stroke::Dash((on - w).max(0.1) * self.s, (off + on - (on - w).max(0.1)) * self.s)
    }
}

// SVG text at its (x, baseline), anchored as text-anchor says.
pub(super) fn put(f: &mut Frame, pen: &Pen, l: &Label, font: Font, c: u32) {
    let w = f.text_w(&l.s, font) as f32;
    let (x, y) = pen.p(l.x, l.y);
    let x = match l.a {
        Anchor::Start => x,
        Anchor::Mid => x - w / 2.0,
        Anchor::End => x - w,
    };
    // Frame places a line box by its top; SVG text by its baseline.
    let top = y.round() as i32 - f.font_asc(font);
    f.text(x.round() as i32, top, &l.s, font, c);
}

// "steady use" along its line: SVG's translate, rotate(deg), dy=-5, middle; Frame turns
// text about its baseline's start, so that point is found in the turned frame.
fn steady_word(f: &mut Frame, pen: &Pen, at: (f32, f32), deg: f32) {
    let s = "steady use";
    let w = f.text_w(s, pen.txt) as f32;
    let (sin, cos) = deg.to_radians().sin_cos();
    // In the turned frame: u along the text, v down; the baseline starts at (-w/2, -5).
    let (u, v) = (-w / 2.0, -5.0 * pen.s);
    let (cx, cy) = pen.p(at.0, at.1);
    let (x, y) = (cx + u * cos - v * sin, cy + u * sin + v * cos);
    f.text_rot(x.round() as i32, y.round() as i32, s, pen.txt, MUTE, -deg.round() as i32);
}

// A reset's mark: a green line from over the plot to 0%, "reset" and its time.
fn reset_mark(f: &mut Frame, pen: &Pen, c: &Chart, m: &ResetMark) {
    pen.rule(f, (m.x, PAD_T - 4.0), (m.x, c.g.y(0.0)), (OK, 255), 2.0, Stroke::Solid);
    put(f, pen, &m.word, pen.txt, OK);
    put(f, pen, &m.time, pen.bold, OK);
}

// The whole chart but the hover; `off(t)` this computer's offset from UTC at t (the ticks).
pub(super) fn paint(f: &mut Frame, pen: &Pen, c: &Chart, col: u32, off: impl Fn(i64) -> i64) {
    let g = c.g;
    let (l, r, y0) = (PAD_L, g.w - PAD_R, g.y(0.0));
    for v in [0, 50, 100] {
        let y = g.y(v as f64);
        pen.rule(f, (l, y), (r, y), (GRID, 255), 1.0, Stroke::Solid);
        put(f, pen, &Label { s: v.to_string(), x: l - 6.0, y: y + 4.0, a: Anchor::End }, pen.txt, MUTE);
    }
    let ax = axis(c, off);
    for (x, lab) in &ax.ticks {
        pen.rule(f, (*x, PAD_T), (*x, y0), (GRID, 255), 1.0, Stroke::Solid);
        if let Some(s) = lab {
            put(f, pen, &Label { s: s.clone(), x: *x, y: HT - 5.0, a: Anchor::Mid }, pen.txt, MUTE);
        }
    }
    for m in ax.passed.iter().chain(&ax.reset) {
        reset_mark(f, pen, c, m);
    }
    // The auto-switch line of this window, in its colour.
    let ly = g.y(c.lim as f64);
    pen.rule(f, (l, ly), (r, ly), (col, A55), 1.0, pen.dash(4.0, 4.0, 1.0));
    let Some(w) = c.w else {
        let mid = Label { s: "Usage not checked yet".into(), x: (l + r) / 2.0, y: g.y(50.0), a: Anchor::Mid };
        return put(f, pen, &mid, pen.txt, MUTE);
    };
    if c.has_reset() {
        // Steady use: 0% at the window's start to 100% at its reset. Above it, the window
        // runs out before it resets; below it, some is left unused at the reset.
        pen.line(f, (g.x(g.start), y0), (g.x(g.end), g.y(100.0)), (MUTE, A70), 1.0, pen.dash(2.0, 4.0, 1.0));
        let (at, deg) = steady(c);
        steady_word(f, pen, at, deg);
        let nx = g.x(c.now);
        pen.rule(f, (nx, PAD_T - 4.0), (nx, y0), (BAD, 255), 1.5, pen.dash(4.0, 3.0, 1.5));
        put(f, pen, &now_label(c), pen.txt, BAD);
    }
    // The pace line: from now at the last 20 min's pace to 100%, or to the reset; dots
    // ("1 3", round caps as Frame's).
    if let Some(p) = &c.proj {
        let a = (g.x(p.now), g.y(w.u as f64));
        pen.line(f, a, (g.x(p.te), g.y(p.ue)), (col, 255), 1.5, Stroke::Dash(pen.s, 3.0 * pen.s));
        put(f, pen, &proj_label(c, p), pen.txt, col);
    }
    if let Some(t) = c.first {
        put(f, pen, &since_label(c, t), pen.txt, MUTE);
    }
    if c.pts.len() > 1 {
        // The tray widget's maths: page px, at most 4 points per pixel column.
        let (a, b) = (pen.p(l, PAD_T), pen.p(r, y0));
        let xy = thin(&to_xy(&c.pts, g.start, g.end, (a.0, a.1, b.0, b.1)));
        f.lines(&xy, col, 255, 2.0 * pen.s, Stroke::Solid);
    }
    let dot = pen.p(g.x(c.now), g.y(w.u as f64));
    f.circle(dot, 5.0 * pen.s, Some(col), Some((CARD, 2.0 * pen.s)));
    put(f, pen, &pct_label(c, w.u), pen.txt, INK);
}

