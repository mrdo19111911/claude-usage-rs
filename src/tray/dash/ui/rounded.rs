// Frame's rounded boxes (cards, sections, tooltips). GDI+ anti-aliases the corners; the
// straight rest is whole device px with full cover, so GDI's FillRect paints it the same and
// far faster on big boxes: GDI+ draws only the four corner squares (gplus.rs corners).

use super::*;
use windows_sys::Win32::Graphics::GdiPlus as gp;

impl Frame {
    // A rounded rectangle: filled, and/or a 1 CSS px border (whole device px, as Chrome).
    pub(crate) fn round(&mut self, r: Rect, radius: i32, fill: Option<u32>, border: Option<u32>) {
        if !self.shown(r.t, r.b) || r.w() <= 0 || r.h() <= 0 {
            return;
        }
        if radius <= 0 && border.is_none() {
            if let Some(c) = fill {
                self.fill(r, c);
            }
            return;
        }
        let rad = (radius as f32).min(r.w() as f32 / 2.0).min(r.h() as f32 / 2.0).max(0.0);
        let bw = self.s.floor().max(1.0);
        // The corner squares' side: whole px, past the arcs. Too small a box or radius (the
        // border's arc under half a px is GDI+'s round join): GDI+ draws it all.
        let c = rad.ceil();
        let fits = 2.0 * c <= r.w() as f32 && 2.0 * c <= r.h() as f32 && c >= bw;
        if !fits || rad - bw / 2.0 < 0.5 {
            return self.round_gp(r, rad, fill, border);
        }
        let ci = c as i32;
        let (l, t, rr, b) = (r.l, r.t, r.r, r.b);
        let box_f = (l as f32, (t - self.top) as f32, rr as f32, (b - self.top) as f32);
        if let Some(col) = fill {
            self.fill(Rect::new(l + ci, t, rr - ci, t + ci), col);
            self.fill(Rect::new(l, t + ci, rr, b - ci), col);
            self.fill(Rect::new(l + ci, b - ci, rr - ci, b), col);
            if let Some(g) = self.gp() {
                unsafe {
                    g.corners(box_f, rad, c, None);
                    gp::GdipFillPath(g.g, g.brush(self.shade(col), 255), g.path);
                }
            }
        }
        if let Some(col) = border {
            let w = bw as i32;
            self.fill(Rect::new(l + ci, t, rr - ci, t + w), col);
            self.fill(Rect::new(l + ci, b - w, rr - ci, b), col);
            self.fill(Rect::new(l, t + ci, l + w, b - ci), col);
            self.fill(Rect::new(rr - w, t + ci, rr, b - ci), col);
            if let Some(g) = self.gp() {
                unsafe {
                    g.corners(box_f, rad, c, Some(bw / 2.0));
                    g.flat_caps(true);
                    gp::GdipDrawPath(g.g, g.pen(self.shade(col), 255, bw), g.path);
                    g.flat_caps(false);
                }
            }
        }
    }

    // The whole box through GDI+ (`rad` already fitted to it): small boxes, and the
    // reference the split drawing above is tested against.
    pub(super) fn round_gp(&mut self, r: Rect, rad: f32, fill: Option<u32>, border: Option<u32>) {
        let Some(g) = self.gp() else { return };
        let (l, t, rr, b) = (r.l as f32, (r.t - self.top) as f32, r.r as f32, (r.b - self.top) as f32);
        unsafe {
            if let Some(c) = fill {
                g.rounded(l, t, rr, b, rad);
                gp::GdipFillPath(g.g, g.brush(self.shade(c), 255), g.path);
            }
            if let Some(c) = border {
                let bw = self.s.floor().max(1.0);
                let h = bw / 2.0;
                g.rounded(l + h, t + h, rr - h, b - h, (rad - h).max(0.0));
                gp::GdipDrawPath(g.g, g.pen(self.shade(c), 255, bw), g.path);
            }
        }
    }
}
