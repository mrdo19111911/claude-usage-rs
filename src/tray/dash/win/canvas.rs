// The window's picture: one memory DC and DIB section kept between frames (the DIB made
// again only when the size changes, both freed on close); each frame is painted into it by
// a Frame (view::page), whole or only the part a pointer move changes, then copied on screen
// in one go (no flicker).

use super::*;

pub(crate) struct Buf {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    w: i32,
    h: i32,
}

impl Buf {
    pub(crate) unsafe fn free(self) {
        SelectObject(self.dc, self.old);
        DeleteObject(self.bmp);
        DeleteDC(self.dc);
    }
}

// A 32-bit top-down DIB of `w` x `h`.
unsafe fn dib(dc: HDC, w: i32, h: i32) -> HBITMAP {
    let mut bi: BITMAPINFO = mem::zeroed();
    let size = mem::size_of::<BITMAPINFOHEADER>() as u32;
    bi.bmiHeader = BITMAPINFOHEADER { biSize: size, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..mem::zeroed() };
    let mut bits = ptr::null_mut();
    CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0)
}

// The memory DC with a `w` x `h` picture selected; the same as last time when the size is.
unsafe fn sized(buf: &mut Option<Buf>, hdc: HDC, w: i32, h: i32) -> Option<HDC> {
    if let Some(b) = buf.as_ref().filter(|b| b.w == w && b.h == h) {
        return Some(b.dc);
    }
    let dc = match buf.take() {
        Some(b) => {
            SelectObject(b.dc, b.old);
            DeleteObject(b.bmp);
            b.dc
        }
        None => CreateCompatibleDC(hdc),
    };
    if dc.is_null() {
        return None;
    }
    let bmp = dib(dc, w, h);
    if bmp.is_null() {
        DeleteDC(dc);
        return None;
    }
    let old = SelectObject(dc, bmp);
    *buf = Some(Buf { dc, bmp, old, w, h });
    Some(dc)
}

// Fills `hdc`'s `w` x `h` with the page's colour (no white before the first frame).
pub(crate) unsafe fn blank(hdc: HDC, w: i32, h: i32) {
    SetDCBrushColor(hdc, PAGE);
    let rc = RECT { left: 0, top: 0, right: w, bottom: h };
    FillRect(hdc, &rc, GetStockObject(DC_BRUSH));
}

pub(crate) unsafe fn client(h: HWND) -> (i32, i32) {
    let mut rc: RECT = mem::zeroed();
    GetClientRect(h, &mut rc);
    (rc.right - rc.left, rc.bottom - rc.top)
}

// What a WM_PAINT painted: nothing yet, the whole page, or a part (with the tooltip boxes
// drawn past it, client px, to copy on screen too).
enum Painted {
    Nothing,
    Full,
    Part(Vec<Rect>),
}

// WM_PAINT. A pointer move asks for only what it changes (pointer.rs): that part is painted
// alone, as is a new tooltip box past it. Anything else paints the whole page, then the
// scroll bar and the input boxes follow it.
pub(crate) unsafe fn paint(h: HWND) {
    pointer::keep_tips(h);
    let mut ps: PAINTSTRUCT = mem::zeroed();
    let hdc = BeginPaint(h, &mut ps);
    let dpi = GetDpiForWindow(h);
    let s = if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 };
    let (rc, (w, vh)) = (ps.rcPaint, client(h));
    let part = Rect::new(rc.left, rc.top, rc.right, rc.bottom);
    let out = with(|d| draw(d, hdc, w.max(1), vh.max(1), s, part)).unwrap_or(Painted::Nothing);
    if let Painted::Nothing = out {
        blank(hdc, w, vh);
    }
    EndPaint(h, &ps);
    match out {
        Painted::Full => after(h),
        Painted::Part(boxes) if !boxes.is_empty() => {
            let dc = GetDC(h);
            with(|d| {
                if let Some(b) = &d.buf {
                    for r in boxes.iter().filter_map(|&r| clip_to(r, b.w, b.h)) {
                        BitBlt(dc, r.l, r.t, r.w(), r.h(), b.dc, r.l, r.t, SRCCOPY);
                    }
                }
            });
            ReleaseDC(h, dc);
        }
        _ => {}
    }
}

// One frame into the buffer, then on screen: the whole page, or only `part` (client px)
// when the last frame is there to paint over (same size, scale, scroll and state: those
// ask for it all). Nothing when there is nothing to draw yet.
unsafe fn draw(d: &mut Dash, hdc: HDC, w: i32, vh: i32, s: f32, part: Rect) -> Painted {
    let fresh = d.buf.as_ref().is_none_or(|b| b.w != w || b.h != vh);
    let whole = fresh || d.s != s || d.page_h == 0 || (part.l <= 0 && part.t <= 0 && part.r >= w && part.b >= vh);
    d.s = s;
    d.view_h = vh;
    let Some(mem_dc) = sized(&mut d.buf, hdc, w, vh) else { return Painted::Nothing };
    let Some(m) = d.model.as_ref() else { return Painted::Nothing };
    // A part keeps the last frame's clock, as the rest of the picture does.
    if whole {
        d.ui.now = m.now_at(crate::now());
        if d.ui.copied.as_ref().is_some_and(|c| c.1 <= d.ui.now) {
            d.ui.copied = None;
        }
    }
    d.ui.mouse = d.mouse.map(|(x, y)| (x, y + d.top));
    let rg = if whole { ptr::null_mut() } else { CreateRectRgn(part.l, part.t, part.r, part.b) };
    SelectClipRgn(mem_dc, rg);
    if !rg.is_null() {
        DeleteObject(rg);
    }
    let mut f = Frame::new(mem_dc, s, w, d.top, vh, d.ui.mouse, d.ui.tip);
    let at = Rect::new(part.l, part.t + d.top, part.r, part.b + d.top);
    if !whole {
        // The spots stay the last frame's (a part records only some): its tooltip's too.
        f.dirty = Some(at);
        f.hits = mem::take(&mut d.hits);
    }
    let n = f.hits.len();
    let page_h = view::page(&mut f, m, &d.ui);
    f.finish();
    let boxes = mem::take(&mut f.over);
    if whole {
        d.hits = mem::take(&mut f.hits);
        d.fields = mem::take(&mut f.fields);
        d.live = mem::take(&mut f.live);
    } else {
        f.hits.truncate(n);
        d.hits = mem::take(&mut f.hits);
    }
    // The Frame lets go of the DC (its GDI+ surface, fonts) before the copy.
    drop(f);
    if whole {
        BitBlt(hdc, 0, 0, w, vh, mem_dc, 0, 0, SRCCOPY);
        d.page_h = page_h;
        d.over = boxes;
        return Painted::Full;
    }
    BitBlt(hdc, part.l, part.t, part.w(), part.h(), mem_dc, part.l, part.t, SRCCOPY);
    // Boxes inside the part were painted over; those past it were not.
    d.over.retain(|&b| !holds(at, b));
    let past: Vec<Rect> = boxes.iter().filter(|&&b| !holds(at, b)).map(|b| Rect::new(b.l, b.t - d.top, b.r, b.b - d.top)).collect();
    d.over.extend(boxes);
    Painted::Part(past)
}

// The 1 s clock (not while minimised): a frame only when something shown moves with it
// (ui/stale.rs).
pub(crate) unsafe fn tick(h: HWND) {
    let moved = with(|d| d.model.as_ref().is_some_and(|m| clock_moved(m, d.ui.now, m.now_at(crate::now()))));
    if moved == Some(true) {
        repaint(h);
    }
}

// After a frame: a page that got shorter brings the scroll back up (one more frame); the
// scroll bar and the input boxes follow the page.
unsafe fn after(h: HWND) {
    let Some((moved, bar)) = with(|d| {
        let t = clamp_top(d.top, d.page_h, d.view_h);
        let moved = t != d.top;
        d.top = t;
        let bar = (d.page_h, d.view_h, t);
        let changed = d.bar != Some(bar);
        d.bar = Some(bar);
        (moved, changed.then_some(bar))
    }) else { return };
    if let Some(b) = bar {
        scroll::set_bar(h, b);
    }
    if moved {
        repaint(h);
    }
    boxes::sync(h);
}
