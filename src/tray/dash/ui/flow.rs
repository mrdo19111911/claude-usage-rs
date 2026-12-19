// Frame::flow: a paragraph of spans, broken into lines by wrap.rs, then painted; links,
// checks and fields record their spots. Measuring (dry) and painting share this code.
// A line is as tall as its tallest font's line-height (size x lh) or box; text sits on one
// baseline, boxes are centred.

use super::font::info;
use super::wrap::{wrap, Piece};
use super::*;

// A laid-out paragraph: each line's pieces, top (from the paragraph's), height and
// baseline (from the line's top); its height and its widest line.
pub(super) struct Laid {
    pub(super) lines: Vec<(Vec<Piece>, i32, i32, i32)>,
    pub(super) h: i32,
    pub(super) w: i32,
}

// A box's or a gap's width: a field as asked, a check 16, a swatch 10 and its 5px margin
// (.tip i), CSS px.
fn box_w(sp: &Span, s: f32) -> i32 {
    let css = match sp {
        Span::Field(_, _, w) => *w as f32,
        Span::Check(..) => 16.0,
        Span::Swatch(_) => 15.0,
        Span::Gap(g) => *g as f32,
        _ => 0.0,
    };
    (css * s).round() as i32
}

impl Frame {
    // A paragraph from `x`, `y`, wrapped at `w`; `lh` the CSS line-height factor (1.45 for
    // body text). Links, checks and fields record their spots. Returns its bottom.
    pub(crate) fn flow(&mut self, x: i32, y: i32, w: i32, spans: &[Span], lh: f32) -> i32 {
        let laid = self.lay(spans, w, lh);
        if !self.dry {
            self.paint_laid(x, y, spans, &laid);
        }
        y + laid.h
    }

    // An input box's height (style.css .settings input: 14px text, 5px padding, border).
    pub(crate) fn field_h(&self) -> i32 {
        self.pxf(14.0 * 1.45 + 12.0).round() as i32
    }

    fn box_h(&self, sp: &Span) -> i32 {
        match sp {
            Span::Field(..) => self.field_h(),
            Span::Check(..) => self.px(16),
            Span::Swatch(_) => self.px(3).max(2),
            _ => 0,
        }
    }

    pub(super) fn lay(&mut self, spans: &[Span], w: i32, lh: f32) -> Laid {
        let s = self.s;
        let lines = wrap(spans, w, |t, f| self.text_w(t, f), |sp| box_w(sp, s));
        let mut out = Vec::with_capacity(lines.len());
        let (mut top, mut widest, mut last) = (0f32, 0, BODY);
        for pieces in lines {
            let mut h = 0f32;
            for p in &pieces {
                match &spans[p.span] {
                    Span::Text(_, f, _) | Span::Link(_, f, _, _) => {
                        last = *f;
                        h = h.max(f.tenths as f32 / 10.0 * lh * s);
                    }
                    sp => h = h.max(self.box_h(sp) as f32),
                }
            }
            if pieces.is_empty() {
                h = last.tenths as f32 / 10.0 * lh * s;
            }
            // One baseline: the lowest any font needs, its cell centred in the line.
            let base = pieces.iter().fold(0, |b, p| match &spans[p.span] {
                Span::Text(_, f, _) | Span::Link(_, f, _, _) => {
                    let i = info(*f, s, 0);
                    b.max(((h - i.cell as f32) / 2.0).round() as i32 + i.asc)
                }
                _ => b,
            });
            let t = top.round() as i32;
            top += h;
            widest = widest.max(pieces.last().map_or(0, |p| p.x + p.w));
            out.push((pieces, t, top.round() as i32 - t, base));
        }
        Laid { lines: out, h: top.round() as i32, w: widest }
    }

    pub(super) fn paint_laid(&mut self, x: i32, y: i32, spans: &[Span], laid: &Laid) {
        // The link under the pointer: underlined on all its lines, as a browser does.
        let over = self.mouse.and_then(|(mx, my)| {
            laid.lines.iter().find_map(|(ps, t, h, _)| {
                ps.iter()
                    .find(|p| matches!(spans[p.span], Span::Link(..)) && Rect::xywh(x + p.x, y + t, p.w, *h).contains(mx, my))
                    .map(|p| p.span)
            })
        });
        for (ps, t, h, base) in &laid.lines {
            let (lt, h) = (y + t, *h);
            for p in ps {
                let px = x + p.x;
                match &spans[p.span] {
                    Span::Text(s, f, c) => {
                        let ty = lt + base - self.font_asc(*f);
                        self.text(px, ty, &s[p.from..p.to], *f, *c);
                    }
                    Span::Link(s, f, c, tg) => {
                        let ty = lt + base - self.font_asc(*f);
                        let end = self.text(px, ty, &s[p.from..p.to], *f, *c);
                        if over == Some(p.span) {
                            self.underline(px, end, ty, *f, *c);
                        }
                        self.hit(Rect::xywh(px, lt, p.w, h), tg.clone(), None);
                    }
                    Span::Field(id, v, _) => {
                        let fh = self.field_h();
                        let r = Rect::xywh(px, lt + (h - fh) / 2, p.w, fh);
                        self.input_box(r, v);
                        self.field(id.clone(), r, v);
                    }
                    Span::Check(on, tg) => {
                        let cs = self.px(16);
                        self.checkbox(px, lt + (h - cs) / 2, *on, tg.clone());
                    }
                    Span::Swatch(c) => {
                        let sh = self.px(3).max(2);
                        let r = Rect::xywh(px, lt + (h - sh) / 2, self.px(10), sh);
                        let rad = self.px(2);
                        self.round(r, rad, Some(*c), None);
                    }
                    Span::Gap(_) | Span::Break => {}
                }
            }
        }
    }

    // An input box as the page draws one (.settings input: #222, border, radius 8) with its
    // value; the window's EDIT control goes over it (FieldSpot.r: the whole box, border in).
    pub(crate) fn input_box(&mut self, r: Rect, value: &str) {
        if !self.shown(r.t, r.b) {
            return;
        }
        let rad = self.px(8);
        self.round(r, rad, Some(INPUT_BG), Some(LINE));
        let cell = self.font_h(BTN);
        self.text(r.l + self.px(9), r.t + (r.h() - cell) / 2, value, BTN, INK);
    }
}
