// Frame's shapes: fills with GDI, the rest anti-aliased through GDI+ (gplus.rs): one
// Graphics, path, brush and pen per frame, made on the first shape painted, freed by finish
// or when the frame goes. Radii and widths in device px; points in page px (the scroll is
// taken off here). Rounded boxes: rounded.rs. Colours go through `shade` (a muted card).

use super::gplus::{dashes, Gp, Raw};
use super::*;
use windows_sys::Win32::Graphics::GdiPlus as gp;

impl Frame {
    // The GDI+ objects, made on first use (None: GDI+ did not start). Made from the DC, the
    // surface keeps the DC's clip as it is then (a partial frame's).
    pub(super) fn gp(&mut self) -> Option<Raw> {
        if self.gp.is_none() {
            self.gp = unsafe { Gp::on(self.dc) };
        }
        // GDI may still hold batched text or fills for these pixels: out with them first.
        if self.gdi {
            unsafe { GdiFlush() };
            self.gdi = false;
        }
        self.gp.as_ref().map(|g| g.0)
    }
    // Frees the GDI+ objects (finish, or the frame going).
    pub(super) fn end_gfx(&mut self) {
        if self.gp.take().is_some() {
            self.st.forget();
        }
    }
    // Page px to the bitmap's, as f32.
    fn pts_on(&mut self, pts: &[(f32, f32)]) {
        let top = self.top as f32;
        self.pts.clear();
        self.pts.extend(pts.iter().map(|&(x, y)| gp::PointF { X: x, Y: y - top }));
    }
    // Rows from `y0` to `y1` (page, f32), `pad` around, worth painting.
    fn shown_f(&self, y0: f32, y1: f32, pad: f32) -> bool {
        self.shown((y0 - pad).floor() as i32, (y1 + pad).ceil() as i32 + 1)
    }

    pub(crate) fn fill(&mut self, r: Rect, c: u32) {
        if self.shown(r.t, r.b) {
            let rc = RECT { left: r.l, top: r.t - self.top, right: r.r, bottom: r.b - self.top };
            unsafe {
                SetDCBrushColor(self.dc, self.shade(c));
                FillRect(self.dc, &rc, GetStockObject(DC_BRUSH));
            }
            self.gdi = true;
        }
    }
    pub(crate) fn line(&mut self, a: (f32, f32), b: (f32, f32), c: u32, alpha: u8, width: f32, st: Stroke) {
        self.lines(&[a, b], c, alpha, width, st);
    }
    // A polyline with round caps and joins; dashed as SVG's stroke-dasharray with round
    // caps (each dash's caps reach width/2 past it, so `Dash(0.1, 4.0)` makes dots).
    pub(crate) fn lines(&mut self, pts: &[(f32, f32)], c: u32, alpha: u8, width: f32, st: Stroke) {
        if pts.len() < 2 || self.dry {
            return;
        }
        let (y0, y1) = pts.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.1), b.max(p.1)));
        if !self.shown_f(y0, y1, width) {
            return;
        }
        let Some(g) = self.gp() else { return };
        let top = self.top as f32;
        unsafe {
            let pen = g.pen(self.shade(c), alpha, width);
            match st {
                Stroke::Dash(on, off) if on + off >= 0.5 && off > 0.0 => {
                    gp::GdipResetPath(g.path);
                    dashes(pts, on, off, |a, b, first| {
                        if first {
                            gp::GdipStartPathFigure(g.path);
                        }
                        gp::GdipAddPathLine(g.path, a.0, a.1 - top, b.0, b.1 - top);
                    });
                    gp::GdipDrawPath(g.g, pen, g.path);
                }
                _ => {
                    self.pts_on(pts);
                    gp::GdipDrawLines(g.g, pen, self.pts.as_ptr(), self.pts.len() as i32);
                }
            }
        }
    }
    // A filled shape (the area under a chart's line).
    pub(crate) fn poly(&mut self, pts: &[(f32, f32)], c: u32, alpha: u8) {
        if pts.len() < 3 || self.dry {
            return;
        }
        let (y0, y1) = pts.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.1), b.max(p.1)));
        if !self.shown_f(y0, y1, 1.0) {
            return;
        }
        let Some(g) = self.gp() else { return };
        self.pts_on(pts);
        let c = self.shade(c);
        unsafe { gp::GdipFillPolygon(g.g, g.brush(c, alpha), self.pts.as_ptr(), self.pts.len() as i32, gp::FillModeAlternate) };
    }
    // A dot; its border (colour, width) centred on its edge, as SVG's stroke.
    pub(crate) fn circle(&mut self, at: (f32, f32), radius: f32, fill: Option<u32>, border: Option<(u32, f32)>) {
        let reach = radius + border.map_or(0.0, |b| b.1);
        if !self.shown_f(at.1 - reach, at.1 + reach, 1.0) {
            return;
        }
        let Some(g) = self.gp() else { return };
        let (x, y, d) = (at.0 - radius, at.1 - self.top as f32 - radius, 2.0 * radius);
        unsafe {
            if let Some(c) = fill {
                gp::GdipFillEllipse(g.g, g.brush(self.shade(c), 255), x, y, d, d);
            }
            if let Some((c, w)) = border {
                gp::GdipDrawEllipse(g.g, g.pen(self.shade(c), 255, w), x, y, d, d);
            }
        }
    }
}
