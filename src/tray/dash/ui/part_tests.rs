// Frame on a real memory DC: partial frames (the DC's clip, GDI+ made from a clipped DC,
// tooltip boxes widening it), the split rounded box against GDI+'s whole one, muted cards.

use super::*;

// A w x h 32-bit bitmap in a memory DC, filled black; freed when dropped.
struct Surf(HDC, HBITMAP, HGDIOBJ, *mut u32, i32, i32);

impl Surf {
    fn new(w: i32, h: i32) -> Surf {
        unsafe {
            let dc = CreateCompatibleDC(ptr::null_mut());
            let mut bi: BITMAPINFO = mem::zeroed();
            bi.bmiHeader = BITMAPINFOHEADER { biSize: mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..mem::zeroed() };
            let mut bits = ptr::null_mut();
            let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0);
            assert!(!bmp.is_null());
            let old = SelectObject(dc, bmp);
            Surf(dc, bmp, old, bits as *mut u32, w, h)
        }
    }
    // A pixel as a COLORREF.
    fn px(&self, x: i32, y: i32) -> u32 {
        unsafe {
            GdiFlush();
            let p = *self.3.add((y * self.4 + x) as usize);
            (p >> 16 & 0xff) | (p & 0xff00) | (p & 0xff) << 16
        }
    }
    fn clip(&self, r: Rect) {
        unsafe {
            let rg = CreateRectRgn(r.l, r.t, r.r, r.b);
            SelectClipRgn(self.0, rg);
            DeleteObject(rg);
        }
    }
}

impl Drop for Surf {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.0, self.2);
            DeleteObject(self.1);
            DeleteDC(self.0);
        }
    }
}

#[test]
fn gdi_plus_keeps_the_dc_clip_and_a_tooltip_box_widens_it() {
    let sf = Surf::new(200, 120);
    let part = Rect::new(20, 20, 80, 60);
    sf.clip(part);
    let mut f = Frame::new(sf.0, 1.0, 200, 0, 120, None, false);
    f.dirty = Some(part);
    // A GDI+ shape over everything paints only inside the clip.
    f.lines(&[(0.0, 40.0), (200.0, 40.0)], INK, 255, 9.0, Stroke::Solid);
    f.fill(Rect::new(0, 50, 200, 54), BLUE);
    assert_eq!(sf.px(50, 40), INK, "in the part");
    assert_eq!(sf.px(150, 40), 0, "GDI+ outside the part");
    assert_eq!(sf.px(150, 52), 0, "GDI outside the part");
    assert!(!f.shown(60, 90), "rows under the part");
    assert!(!f.shown_rect(Rect::new(100, 30, 150, 40)), "columns right of it");
    // A tooltip box below: drawn whole, the part and the clip take it in.
    f.overlay = Some((120, 80, vec![vec![Span::Text("12 %".into(), TIP, INK)]]));
    f.finish();
    let bx = *f.over.last().expect("the box is recorded");
    assert_eq!(sf.px(bx.l + bx.w() / 2, bx.t + 2), TIP_BG, "the box's inside");
    assert!(f.dirty.is_some_and(|d| d.b >= bx.b && d.t == 20));
    // A GDI+ surface made now takes the wider clip; the rest stays clipped.
    f.lines(&[(bx.l as f32, bx.b as f32 - 1.5), (bx.r as f32, bx.b as f32 - 1.5)], OK, 255, 1.0, Stroke::Solid);
    assert_eq!(sf.px(bx.l + 12, bx.b - 2), OK, "GDI+ in the box");
    f.lines(&[(0.0, 100.0), (110.0, 100.0)], OK, 255, 3.0, Stroke::Solid);
    assert_eq!(sf.px(60, 100), 0, "still clipped beside it");
    drop(f);
    release();
}

// The split box: its straight parts whole px of the exact colour, within a step where a
// corner meets them (as Chrome; GDI+'s own pen
// 2 px or wider leaves the outer row a little light), its corner squares as GDI+ draws the
// whole box, within a step but for a few px where an arc meets a straight side.
#[test]
fn split_rounded_boxes_look_as_gdi_plus_draws_them() {
    let (mut worst, mut most, mut wat) = (0, 0, String::new());
    for s in [1.0f32, 1.25, 1.5, 2.0, 3.0] {
        for (w, h, rad) in [(300, 120, 14), (61, 45, 8), (40, 40, 20), (41, 33, 16), (500, 300, 22), (90, 24, 12), (30, 30, 3)] {
            for (fill, border) in [(Some(CARD), Some(LINE)), (Some(TIP_BG), None), (None, Some(BLUE))] {
                let (bw, bh) = (w + 20, h + 20);
                let (a, b) = (Surf::new(bw, bh), Surf::new(bw, bh));
                let r = Rect::xywh(10, 10, w, h);
                let rad = (rad as f32 * s).round() as i32;
                let mut fa = Frame::new(a.0, s, bw, 0, bh, None, false);
                fa.round(r, rad, fill, border);
                drop(fa);
                let mut fb = Frame::new(b.0, s, bw, 0, bh, None, false);
                let fit = (rad as f32).min(w as f32 / 2.0).min(h as f32 / 2.0);
                fb.round_gp(r, fit, fill, border);
                drop(fb);
                // As round() splits it.
                let (line, c) = (s.floor().max(1.0), fit.ceil() as i32);
                let split = 2 * c <= w && 2 * c <= h && c as f32 >= line && fit - line / 2.0 >= 0.5;
                // Its corner squares and a px round them (where GDI+ anti-aliases a little past).
                let k = c + 1;
                let corner = |x: i32, y: i32| (x < r.l + k || x >= r.r - k) && (y < r.t + k || y >= r.b - k);
                let exact = |x: i32, y: i32| {
                    let (l, t, rr, bb, n) = (r.l, r.t, r.r, r.b, line as i32);
                    match border {
                        _ if x < l || x >= rr || y < t || y >= bb => 0,
                        Some(e) if x < l + n || x >= rr - n || y < t + n || y >= bb - n => e,
                        _ => fill.unwrap_or(0),
                    }
                };
                let diff = |p: u32, q: u32| (0..3).map(|k| ((p >> (8 * k) & 0xff) as i32 - (q >> (8 * k) & 0xff) as i32).abs()).max().unwrap();
                let (mut off, mut seen) = (0, vec![]);
                for y in 0..bh {
                    for x in 0..bw {
                        let (p, q) = (a.px(x, y), b.px(x, y));
                        let at = format!("{w}x{h} r{rad} at {s}x {fill:?}/{border:?}: ({x}, {y}) {p:06x} vs {q:06x}");
                        if split && !corner(x, y) {
                            assert!(diff(p, exact(x, y)) <= 3, "{at}: a straight part, not {:06x}", exact(x, y));
                            continue;
                        }
                        let d = diff(p, q);
                        assert!(d <= 64, "{at}");
                        if d > 3 && seen.len() < 12 {
                            seen.push((x, y, p, q));
                        }
                        off += (d > 3) as i32;
                        if d > worst {
                            (worst, wat) = (d, at);
                        }
                    }
                }
                assert!(off <= 16, "{w}x{h} r{rad} at {s}x {fill:?}/{border:?}: {off} pixels off, {seen:x?}");
                most = most.max(off);
            }
        }
    }
    println!("split rounded boxes: corners at most {worst} off per channel ({wat}), {most} px past 3 in a box");
    release();
}

#[test]
fn a_muted_card_draws_every_colour_a_quarter_toward_behind() {
    let sf = Surf::new(120, 60);
    let mut f = Frame::new(sf.0, 1.0, 120, 0, 60, None, false);
    f.fade = Some(CARD);
    f.fill(Rect::new(0, 0, 40, 40), INK);
    f.round(Rect::new(50, 0, 120, 60), 10, Some(BLUE), None);
    f.fade = None;
    f.fill(Rect::new(0, 45, 40, 60), INK);
    drop(f);
    assert_eq!(sf.px(20, 20), blend(INK, CARD, 0.25));
    assert_eq!(sf.px(85, 30), blend(BLUE, CARD, 0.25));
    assert_eq!(sf.px(20, 50), INK, "after the card: as given");
    assert_eq!(blend(rgb(0, 100, 200), rgb(200, 100, 0), 0.25), rgb(50, 100, 150));
    release();
}

#[test]
fn fitting_nothing_into_no_room_is_nothing() {
    let sf = Surf::new(10, 10);
    let mut f = Frame::new(sf.0, 1.0, 10, 0, 10, None, false);
    assert_eq!(f.fitted("", TIP, -5), "");
    assert_eq!(f.fitted("", TIP, 0), "");
    assert_eq!(f.fitted("long words here", TIP, -5), "…");
    drop(f);
    release();
}
