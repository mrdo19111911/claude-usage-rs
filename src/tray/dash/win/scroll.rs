// Scrolling the page: the scroll bar (WS_VSCROLL, always there, dark), the wheel and the
// keys. The top bar stays (view draws it at the scroll's top).

use super::*;

// The bar for a page `page_h` high in a view `view_h` high, scrolled to `top`. Always shown
// (greyed when not needed): one that came and went would change the page's width.
pub(crate) unsafe fn set_bar(h: HWND, (page_h, view_h, top): (i32, i32, i32)) {
    let si = SCROLLINFO {
        cbSize: mem::size_of::<SCROLLINFO>() as u32,
        fMask: SIF_RANGE | SIF_PAGE | SIF_POS | SIF_DISABLENOSCROLL,
        nMin: 0,
        nMax: (page_h - 1).max(0),
        nPage: view_h.max(0) as u32,
        nPos: top,
        nTrackPos: 0,
    };
    SetScrollInfo(h, SB_VERT, &si, TRUE);
}

// Moves the page to `top` (kept inside it): the bar, the input boxes, a new frame.
pub(crate) unsafe fn scroll_to(h: HWND, top: i32) {
    let moved = with(|d| {
        let t = clamp_top(top, d.page_h, d.view_h);
        let moved = t != d.top;
        if moved {
            d.top = t;
            d.ui.tip = false;
            d.bar = Some((d.page_h, d.view_h, t));
        }
        moved.then_some((d.page_h, d.view_h, t))
    });
    let Some(Some(bar)) = moved else { return };
    set_bar(h, bar);
    boxes::sync(h);
    repaint(h);
}

// A line (40 CSS px) and a page (the view less the top bar), device px; and the scroll now.
fn steps() -> Option<(i32, i32, i32, i32)> {
    with(|d| {
        let line = dpx(40, d.s);
        (d.top, line, (d.view_h - view::bar_h(d.s, d.top) - line).max(line), d.page_h)
    })
}

pub(crate) unsafe fn on_vscroll(h: HWND, wp: WPARAM) {
    let mut si: SCROLLINFO = mem::zeroed();
    si.cbSize = mem::size_of::<SCROLLINFO>() as u32;
    si.fMask = SIF_TRACKPOS;
    GetScrollInfo(h, SB_VERT, &mut si);
    if let Some((top, line, page, page_h)) = steps() {
        scroll_to(h, bar_top((wp & 0xffff) as i32, top, line, page, si.nTrackPos, page_h));
    }
}

pub(crate) unsafe fn on_wheel(h: HWND, wp: WPARAM) {
    let delta = (wp >> 16 & 0xffff) as i16 as i32;
    let mut lines: u32 = 3;
    SystemParametersInfoW(SPI_GETWHEELSCROLLLINES, 0, &mut lines as *mut u32 as _, 0);
    if let (Some((top, _, page, _)), Some(s)) = (steps(), with(|d| d.s)) {
        scroll_to(h, top + wheel_px(delta, lines, s, page));
    }
}

// Arrows, Page Up/Down, Home, End on the page itself (not in an input box). False: not one.
pub(crate) unsafe fn on_key(h: HWND, vk: u16) -> bool {
    let Some((top, line, page, page_h)) = steps() else { return false };
    let cmd = match vk {
        VK_UP => SB_LINEUP,
        VK_DOWN => SB_LINEDOWN,
        VK_PRIOR => SB_PAGEUP,
        VK_NEXT => SB_PAGEDOWN,
        VK_HOME => SB_TOP,
        VK_END => SB_BOTTOM,
        _ => return false,
    };
    scroll_to(h, bar_top(cmd, top, line, page, top, page_h));
    true
}

// ⚙ opened the Settings card: once a frame has drawn it, the page moves so the card sits
// just under the top bar (tidy.js scrollIntoView, block start), kept inside the page. True:
// it moved (and the boxes followed).
pub(crate) unsafe fn reveal(h: HWND) -> bool {
    let to = with(|d| {
        if !d.reveal {
            return None;
        }
        let y = settings_top()?;
        d.reveal = false;
        Some((d.top, y - view::bar_h(d.s, y) - dpx(8, d.s)))
    });
    let Some(Some((old, to))) = to else { return false };
    scroll_to(h, to);
    with(|d| d.top != old) == Some(true)
}

// The scroll at a new screen scale (WM_DPICHANGED, `dpi`) from `s`: the same place on the
// page, whose pixels grow or shrink with it.
pub(crate) fn rescaled(top: i32, s: f32, dpi: u32) -> i32 {
    if s <= 0.0 || dpi == 0 {
        return top;
    }
    (top as f32 * (dpi as f32 / 96.0) / s).round() as i32
}

#[cfg(test)]
mod tests {
    use super::rescaled;

    #[test]
    fn the_scroll_keeps_its_place_on_another_scale() {
        assert_eq!(rescaled(300, 1.0, 144), 450);
        assert_eq!(rescaled(450, 1.5, 96), 300);
        assert_eq!(rescaled(333, 1.25, 120), 333);
        assert_eq!((rescaled(0, 1.25, 192), rescaled(100, 1.0, 0)), (0, 100));
    }
}
