// The dashboard's GDI+ objects (shape.rs draws with them) and dash cutting. As tray/gdip.rs,
// whose Gfx has no paths, fills, caps or dash patterns.

use super::*;
use std::sync::OnceLock;
use windows_sys::Win32::Graphics::GdiPlus as gp;

// GDI+ for this process, started once (gdip.rs starts it the same way; GDI+ counts them).
fn ready() -> bool {
    static OK: OnceLock<bool> = OnceLock::new();
    *OK.get_or_init(|| unsafe {
        let mut token = 0usize;
        let input = gp::GdiplusStartupInput { GdiplusVersion: 1, ..Default::default() };
        gp::GdiplusStartup(&mut token, &input, ptr::null_mut()) == gp::Ok
    })
}

// The frame's GDI+ objects, as plain pointers (copied around while drawing).
#[derive(Clone, Copy)]
pub(super) struct Raw {
    pub(super) g: *mut gp::GpGraphics,
    pub(super) path: *mut gp::GpPath,
    brush: *mut gp::GpSolidFill,
    pen: *mut gp::GpPen,
}

// Owns a Raw: freed when dropped.
pub(super) struct Gp(pub(super) Raw);

impl Gp {
    pub(super) unsafe fn on(dc: HDC) -> Option<Gp> {
        if dc.is_null() || !ready() {
            return None;
        }
        let mut r = Raw { g: ptr::null_mut(), path: ptr::null_mut(), brush: ptr::null_mut(), pen: ptr::null_mut() };
        gp::GdipCreateFromHDC(dc, &mut r.g);
        gp::GdipCreatePath(gp::FillModeAlternate, &mut r.path);
        gp::GdipCreateSolidFill(0, &mut r.brush);
        gp::GdipCreatePen1(0, 1.0, gp::UnitPixel, &mut r.pen);
        let made = Gp(r);
        if r.g.is_null() || r.path.is_null() || r.brush.is_null() || r.pen.is_null() {
            return None;
        }
        gp::GdipSetSmoothingMode(r.g, gp::SmoothingModeAntiAlias);
        // Integer coordinates fall on pixel edges: straight sides stay sharp.
        gp::GdipSetPixelOffsetMode(r.g, gp::PixelOffsetModeHalf);
        gp::GdipSetPenLineCap197819(r.pen, gp::LineCapRound, gp::LineCapRound, gp::DashCapRound);
        gp::GdipSetPenLineJoin(r.pen, gp::LineJoinRound);
        Some(made)
    }
}

impl Drop for Gp {
    fn drop(&mut self) {
        let r = self.0;
        unsafe {
            if !r.pen.is_null() {
                gp::GdipDeletePen(r.pen);
            }
            if !r.brush.is_null() {
                gp::GdipDeleteBrush(r.brush as *mut gp::GpBrush);
            }
            if !r.path.is_null() {
                gp::GdipDeletePath(r.path);
            }
            if !r.g.is_null() {
                gp::GdipDeleteGraphics(r.g);
            }
        }
    }
}

impl Raw {
    pub(super) unsafe fn brush(&self, c: u32, a: u8) -> *mut gp::GpBrush {
        gp::GdipSetSolidFillColor(self.brush, argb(c, a));
        self.brush as *mut gp::GpBrush
    }
    pub(super) unsafe fn pen(&self, c: u32, a: u8, width: f32) -> *mut gp::GpPen {
        gp::GdipSetPenColor(self.pen, argb(c, a));
        gp::GdipSetPenWidth(self.pen, width);
        self.pen
    }
    // The path becomes a rounded rectangle.
    pub(super) unsafe fn rounded(&self, l: f32, t: f32, r: f32, b: f32, rad: f32) {
        let p = self.path;
        gp::GdipResetPath(p);
        if rad < 0.5 {
            gp::GdipAddPathRectangle(p, l, t, r - l, b - t);
            return;
        }
        let d = 2.0 * rad;
        gp::GdipAddPathArc(p, l, t, d, d, 180.0, 90.0);
        gp::GdipAddPathArc(p, r - d, t, d, d, 270.0, 90.0);
        gp::GdipAddPathArc(p, r - d, b - d, d, d, 0.0, 90.0);
        gp::GdipAddPathArc(p, l, b - d, d, d, 90.0, 90.0);
        gp::GdipClosePathFigure(p);
    }
    // The path becomes the four corners of the rounded box (l, t, r, b) of radius `rad`, each
    // cut at `c` from its corner (the rest is straight, for FillRect): with `edge` None the
    // filled part of each c x c square; with Some(q), its border's centre line, q in (radius
    // rad - q, open, run on 1 px past both cuts over the FillRect side: a line end inside the
    // square leaves its px light). The arcs are rounded's own: clockwise from 180° at the top
    // left, 270°, 0°, 90°.
    pub(super) unsafe fn corners(&self, (l, t, r, b): (f32, f32, f32, f32), rad: f32, c: f32, edge: Option<f32>) {
        let p = self.path;
        gp::GdipResetPath(p);
        let q = edge.unwrap_or(0.0);
        let (rho, d) = (rad - q, 2.0 * (rad - q));
        let at = [(l, t, 1.0, 1.0, 180.0), (r, t, -1.0, 1.0, 270.0), (r, b, -1.0, -1.0, 0.0), (l, b, 1.0, -1.0, 90.0)];
        for (k, (x, y, sx, sy, a0)) in at.into_iter().enumerate() {
            // The point `d` from the corner on the side the arc starts from (`first`) or
            // ends on: the upright side first at even corners, the level one at odd.
            let side = |first: bool, d: f32| if (k % 2 == 0) == first { (x + sx * q, y + sy * d) } else { (x + sx * d, y + sy * q) };
            let (from, to) = (|d| side(true, d), |d| side(false, d));
            gp::GdipStartPathFigure(p);
            let e = c + edge.map_or(0.0, |_| 1.0);
            let (f0, f1) = (from(e), from(rad));
            if edge.is_none() {
                gp::GdipAddPathLine(p, x + sx * c, y + sy * c, f0.0, f0.1);
            }
            if e - rad > 1e-3 {
                gp::GdipAddPathLine(p, f0.0, f0.1, f1.0, f1.1);
            }
            let (cx, cy) = (x + sx * (q + rho), y + sy * (q + rho));
            gp::GdipAddPathArc(p, cx - rho, cy - rho, d, d, a0, 90.0);
            let (t0, t1) = (to(rad), to(e));
            if e - rad > 1e-3 {
                gp::GdipAddPathLine(p, t0.0, t0.1, t1.0, t1.1);
            }
            if edge.is_none() {
                gp::GdipClosePathFigure(p);
            }
        }
    }
    // Flat line ends (the corners' borders meet FillRect sides), or round again.
    pub(super) unsafe fn flat_caps(&self, flat: bool) {
        let (cap, dash) = if flat { (gp::LineCapFlat, gp::DashCapFlat) } else { (gp::LineCapRound, gp::DashCapRound) };
        gp::GdipSetPenLineCap197819(self.pen, cap, cap, dash);
    }
}

// Cuts the polyline `pts` into dashes `on` long, `off` apart, from its first point (SVG
// stroke-dasharray): `seg(a, b, first)` for each straight piece of a dash, `first` on the
// piece that starts one (a dash may turn a corner).
pub(super) fn dashes(pts: &[(f32, f32)], on: f32, off: f32, mut seg: impl FnMut((f32, f32), (f32, f32), bool)) {
    let on = on.max(0.01);
    let (mut drawing, mut left, mut first) = (true, on, true);
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
        let at = |d: f32| (a.0 + (b.0 - a.0) * d / len, a.1 + (b.1 - a.1) * d / len);
        let mut d = 0.0;
        while d < len {
            let step = left.min(len - d);
            if drawing {
                seg(at(d), at(d + step), first);
                first = false;
            }
            d += step;
            left -= step;
            if left <= 1e-4 {
                drawing = !drawing;
                left = if drawing { on } else { off };
                first = drawing;
            }
        }
    }
}
