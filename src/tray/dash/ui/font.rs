// The window's GDI fonts, made once per (font, scale, angle) and kept until release (the
// window closed): CreateFontW and its metrics cost far more than a lookup, and a frame
// draws hundreds of strings. Kept per thread (GDI objects belong to the window's thread).

use super::*;

// A made font: its handle, its ascent and its cell height (tmHeight), device px.
#[derive(Clone, Copy, Debug)]
pub(super) struct FontInfo {
    pub(super) h: HFONT,
    pub(super) asc: i32,
    pub(super) cell: i32,
}

type Key = (Font, u32, i32);

struct Cache {
    list: Vec<(Key, FontInfo)>,
    // A memory DC for metrics, and for measuring when a Frame has no DC.
    dc: HDC,
}

impl Cache {
    fn free(&mut self) {
        unsafe {
            // The DC first: a font still selected into it would not delete.
            if !self.dc.is_null() {
                DeleteDC(self.dc);
                self.dc = ptr::null_mut();
            }
            for (_, i) in self.list.drain(..) {
                DeleteObject(i.h);
            }
        }
    }
    fn dc(&mut self) -> HDC {
        if self.dc.is_null() {
            self.dc = unsafe { CreateCompatibleDC(ptr::null_mut()) };
        }
        self.dc
    }
}

// A thread's fonts go with it (each test runs on its own thread).
impl Drop for Cache {
    fn drop(&mut self) {
        self.free();
    }
}

thread_local! {
    static CACHE: RefCell<Cache> = const { RefCell::new(Cache { list: Vec::new(), dc: ptr::null_mut() }) };
}

// The face and weight for `f`. Bold is Segoe UI Semibold: the page's labels are weight 600
// (h2, .email, .pill, .tag, .login .name), which GDI only gets by that family's name.
fn face(f: Font) -> (&'static str, i32) {
    match (f.face, f.bold) {
        (Face::Ui, false) => ("Segoe UI", 400),
        (Face::Ui, true) => ("Segoe UI Semibold", 600),
        (Face::Sym, b) => ("Segoe UI Symbol", if b { 700 } else { 400 }),
        (Face::Mono, b) => ("Consolas", if b { 700 } else { 400 }),
    }
}

// `f` at scale `s`, turned `deg` degrees counter-clockwise; made on first use.
pub(super) fn info(f: Font, s: f32, deg: i32) -> FontInfo {
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        let key = (f, s.to_bits(), deg);
        if let Some((_, i)) = c.list.iter().find(|(k, _)| *k == key) {
            return *i;
        }
        let (name, weight) = face(f);
        // CSS px is the em size: a negative height asks for exactly that.
        let em = ((f.tenths as f32 / 10.0 * s).round() as i32).max(1);
        let esc = deg * 10;
        let q = CLEARTYPE_QUALITY as u32;
        let (cs, out, clip, pitch) = (DEFAULT_CHARSET as u32, OUT_TT_PRECIS as u32, CLIP_DEFAULT_PRECIS as u32, DEFAULT_PITCH as u32);
        let i = unsafe {
            let h = CreateFontW(-em, 0, esc, esc, weight, 0, 0, 0, cs, out, clip, q, pitch, wide(name).as_ptr());
            let dc = c.dc();
            let old = SelectObject(dc, h);
            let mut tm: TEXTMETRICW = mem::zeroed();
            GetTextMetricsW(dc, &mut tm);
            SelectObject(dc, old);
            FontInfo { h, asc: tm.tmAscent, cell: tm.tmHeight.max(1) }
        };
        c.list.push((key, i));
        i
    })
}

// A DC to measure on when a Frame was given none.
pub(super) fn scratch_dc() -> HDC {
    CACHE.with(|c| c.borrow_mut().dc())
}

// The GDI font for `f` at scale `s` (the input boxes use it), kept until release.
pub(crate) fn font_handle(f: Font, s: f32) -> HFONT {
    info(f, s, 0).h
}

// Frees the fonts kept between frames (the window closed). Call it once no Frame is left:
// a font still selected into a live DC would not delete.
pub(crate) fn release() {
    CACHE.with(|c| c.borrow_mut().free());
}

// How many fonts are kept (tests).
#[cfg(test)]
pub(super) fn kept() -> usize {
    CACHE.with(|c| c.borrow().list.len())
}

// Characters Segoe UI and Consolas lack (⛔ ⏳ ⚠ ⚙ ✎ ✕ ✓ ◕ ▲ ○, emoji): drawn in Segoe UI
// Symbol instead, as a browser falls back. Arrows, dashes, "…" and "·" stay.
pub(super) fn sym(c: char) -> bool {
    matches!(c as u32, 0x2300..=0x23ff | 0x25a0..=0x27bf | 0x2b00..=0x2bff | 0x1f000..)
}

// Calls `go` for each run of `s` with the same font: (text, in Segoe UI Symbol).
pub(super) fn runs(s: &str, mut go: impl FnMut(&str, bool)) {
    // Every such character is U+2300 or above: lead byte 0xE2 or 0xF0+ (fast path).
    if !s.bytes().any(|b| b == 0xe2 || b >= 0xf0) {
        go(s, false);
        return;
    }
    let mut start = 0;
    let mut cur = None;
    for (i, c) in s.char_indices() {
        let k = sym(c);
        if cur.is_some_and(|x| x != k) {
            go(&s[start..i], !k);
            start = i;
        }
        cur = Some(k);
    }
    if let Some(k) = cur {
        go(&s[start..], k);
    }
}
