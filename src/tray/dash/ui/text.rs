// Frame's text (GDI, ClearType): drawing, measuring, cutting with "…", turned text. The
// font and colour are set on the DC only when they change, and put back when the frame
// goes (DcState's Drop).

use super::font::{info, runs, scratch_dc, FontInfo};
use super::*;

const UNSET: u32 = u32::MAX;

// What a Frame changed on its DC; restored when dropped. A field, not Frame's own Drop,
// so the window may still move hits and fields out of a Frame.
pub(super) struct DcState {
    pub(super) dc: HDC,
    pub(super) font: HFONT,
    pub(super) color: u32,
    pub(super) bk: bool,
    // The DC's own font, colour and background mode, from before the first change.
    saved: Option<(HGDIOBJ, u32, i32)>,
}

impl DcState {
    pub(super) const fn new() -> DcState {
        DcState { dc: ptr::null_mut(), font: ptr::null_mut(), color: UNSET, bk: false, saved: None }
    }
    // Forget what is set, so the next text sets it again (GDI+ may have reset the DC).
    pub(super) fn forget(&mut self) {
        self.font = ptr::null_mut();
        self.color = UNSET;
        self.bk = false;
    }
}

impl Drop for DcState {
    fn drop(&mut self) {
        if let Some((f, c, b)) = self.saved {
            unsafe {
                SelectObject(self.dc, f);
                SetTextColor(self.dc, c);
                SetBkMode(self.dc, b);
            }
        }
    }
}

impl Frame {
    // The DC text is measured on: the frame's, else a spare one (no DC given).
    fn mdc(&self) -> HDC {
        if self.dc.is_null() { scratch_dc() } else { self.dc }
    }
    // Selects `f` (turned `deg`) for measuring or drawing; returns its metrics.
    pub(super) fn use_font(&mut self, f: Font, deg: i32) -> FontInfo {
        let i = info(f, self.s, deg);
        let dc = self.mdc();
        let st = &mut self.st;
        if st.dc != dc {
            // A new DC (only if the window swapped it): leave the old one as it was.
            *st = DcState::new();
            st.dc = dc;
        }
        if st.font != i.h {
            unsafe {
                if st.saved.is_none() {
                    st.saved = Some((GetCurrentObject(dc, OBJ_FONT as u32), GetTextColor(dc), GetBkMode(dc)));
                }
                SelectObject(dc, i.h);
            }
            st.font = i.h;
        }
        i
    }
    fn set_color(&mut self, c: u32) {
        let c = self.shade(c);
        let st = &mut self.st;
        unsafe {
            if st.color != c {
                SetTextColor(st.dc, c);
                st.color = c;
            }
            if !st.bk {
                SetBkMode(st.dc, TRANSPARENT as i32);
                st.bk = true;
            }
        }
    }
    // The width of `s` in the selected font.
    fn extent(&mut self, s: &str) -> i32 {
        self.buf.clear();
        self.buf.extend(s.encode_utf16());
        let mut sz = SIZE { cx: 0, cy: 0 };
        unsafe { GetTextExtentPoint32W(self.st.dc, self.buf.as_ptr(), self.buf.len() as i32, &mut sz) };
        sz.cx
    }
    // Draws `s` with the selected font, its cell's top left at device (x, y).
    fn out(&mut self, x: i32, y: i32, s: &str) {
        self.buf.clear();
        self.buf.extend(s.encode_utf16());
        unsafe { TextOutW(self.st.dc, x, y, self.buf.as_ptr(), self.buf.len() as i32) };
        self.gdi = true;
    }

    // Draws `s`; returns its right edge. Symbols Segoe UI lacks come from Segoe UI Symbol,
    // on the same baseline.
    pub(crate) fn text(&mut self, x: i32, y: i32, s: &str, f: Font, c: u32) -> i32 {
        let main = info(f, self.s, 0);
        let paint = self.shown(y, y + main.cell);
        if paint {
            self.use_font(f, 0);
            self.set_color(c);
        }
        let mut cx = x;
        runs(s, |run, symbol| {
            let rf = if symbol && f.face != Face::Sym { Font { face: Face::Sym, ..f } } else { f };
            let i = self.use_font(rf, 0);
            let w = self.extent(run);
            if paint {
                self.out(cx, y - self.top + main.asc - i.asc, run);
            }
            cx += w;
        });
        cx
    }
    // Centred in `r` both ways.
    pub(crate) fn text_mid(&mut self, r: Rect, s: &str, f: Font, c: u32) {
        let w = self.text_w(s, f);
        let cell = self.font_h(f);
        self.text(r.l + (r.w() - w) / 2, r.t + (r.h() - cell) / 2, s, f, c);
    }
    pub(crate) fn text_w(&mut self, s: &str, f: Font) -> i32 {
        let mut w = 0;
        runs(s, |run, symbol| {
            let rf = if symbol && f.face != Face::Sym { Font { face: Face::Sym, ..f } } else { f };
            self.use_font(rf, 0);
            w += self.extent(run);
        });
        w
    }
    // A line's height in this font (its cell: line-height normal).
    pub(crate) fn font_h(&mut self, f: Font) -> i32 {
        info(f, self.s, 0).cell
    }
    // A line's ascent in this font (the baseline's distance from the line's top).
    pub(crate) fn font_asc(&mut self, f: Font) -> i32 {
        info(f, self.s, 0).asc
    }
    // `s` cut with "…" to fit `w` (nothing to cut: as it is, even with no room).
    pub(crate) fn fitted(&mut self, s: &str, f: Font, w: i32) -> String {
        if s.is_empty() || self.text_w(s, f) <= w {
            return s.into();
        }
        let ell = self.text_w("…", f);
        let ends: Vec<usize> = s.char_indices().map(|(i, _)| i).collect();
        // `lo` characters fit with the "…", all of them do not: halve between.
        let (mut lo, mut hi) = (0, ends.len());
        while hi - lo > 1 {
            let mid = (lo + hi) / 2;
            if self.text_w(&s[..ends[mid]], f) + ell <= w { lo = mid } else { hi = mid }
        }
        format!("{}…", s[..ends[lo]].trim_end())
    }
    // Turned by `deg` (counter-clockwise) around (x, y), where its baseline starts (as SVG
    // text): a turned font's cell metrics differ from the upright one's, its baseline not.
    pub(crate) fn text_rot(&mut self, x: i32, y: i32, s: &str, f: Font, c: u32, deg: i32) {
        if self.dry {
            return;
        }
        let reach = self.text_w(s, f) + self.font_h(f);
        if !self.shown(y - reach, y + reach) {
            return;
        }
        self.use_font(f, deg);
        self.set_color(c);
        unsafe { SetTextAlign(self.st.dc, TA_BASELINE) };
        self.out(x, y - self.top, s);
        // The rest of the frame places text by its cell's top.
        unsafe { SetTextAlign(self.st.dc, TA_TOP) };
    }
    // A link's underline under text drawn at (x, y) in `f`, from x0 to x1.
    pub(super) fn underline(&mut self, x0: i32, x1: i32, y: i32, f: Font, c: u32) {
        let th = (self.s.round() as i32).max(1);
        let uy = y + self.font_asc(f) + th;
        self.fill(Rect::new(x0, uy, x1, uy + th), c);
    }
}
