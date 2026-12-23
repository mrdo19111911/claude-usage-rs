// The dashboard window's procedure: each message to its part.

use super::*;

fn lo(v: isize) -> i32 {
    (v & 0xffff) as i16 as i32
}

fn hi(v: isize) -> i32 {
    ((v >> 16) & 0xffff) as i16 as i32
}

pub(crate) unsafe extern "system" fn dash_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => canvas::paint(h),
        // The frame covers it all; before the first, the page's colour (no white flash).
        WM_ERASEBKGND => {
            let (w, vh) = canvas::client(h);
            canvas::blank(wp as HDC, w, vh);
            return 1;
        }
        WM_SIZE => {
            with(|d| d.ui.tip = false);
            // Shown again after being minimised: the state it missed then.
            if wp as u32 != SIZE_MINIMIZED && with(|d| mem::take(&mut d.missed)) == Some(true) {
                jobs::fetch(h);
            }
            repaint(h);
        }
        WM_GETMINMAXINFO => {
            let (w, ht) = min_size(GetDpiForWindow(h));
            let mmi = lp as *mut MINMAXINFO;
            (*mmi).ptMinTrackSize = POINT { x: w, y: ht };
            return 0;
        }
        // Another screen's scale: the size Windows suggests for it, the scroll at the same
        // place on the page.
        WM_DPICHANGED => {
            let dpi = (wp & 0xffff) as u32;
            with(|d| d.top = scroll::rescaled(d.top, d.s, dpi));
            let r = &*(lp as *const RECT);
            SetWindowPos(h, ptr::null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            repaint(h);
            return 0;
        }
        WM_VSCROLL => scroll::on_vscroll(h, wp),
        WM_MOUSEWHEEL => scroll::on_wheel(h, wp),
        WM_KEYDOWN if scroll::on_key(h, wp as u16) => {}
        WM_MOUSEMOVE => pointer::on_move(h, lo(lp), hi(lp)),
        WM_MOUSELEAVE => pointer::on_leave(h),
        WM_SETCURSOR if wp as HWND == h && lo(lp) as u32 == HTCLIENT => {
            pointer::on_cursor(h);
            return 1;
        }
        WM_LBUTTONDOWN => pointer::on_down(h, lo(lp), hi(lp)),
        WM_LBUTTONUP => pointer::on_up(h, lo(lp), hi(lp)),
        WM_TIMER => match wp {
            // Not while minimised (nothing to see).
            TIMER_TICK if IsIconic(h) == 0 => canvas::tick(h),
            // Not while minimised either: one when shown again (WM_SIZE).
            TIMER_STATE if IsIconic(h) != 0 => {
                with(|d| d.missed = true);
            }
            TIMER_STATE => jobs::fetch(h),
            TIMER_LOAD if IsIconic(h) == 0 => loads::ask(),
            TIMER_TIP => pointer::on_rest(h),
            TIMER_COPIED => {
                KillTimer(h, TIMER_COPIED);
                repaint(h);
            }
            _ => {}
        },
        WM_CTLCOLOREDIT => return boxes::colour(wp as HDC),
        WM_DASH_STATE => jobs::on_state(h),
        WM_DASH_DONE => jobs::on_done(h),
        WM_DASH_LOAD => loads::on_load(h),
        WM_DASH_EDIT => keys::on_edit(h, wp, lp as HWND),
        // What is typed in a box is saved first, as leaving it would.
        WM_CLOSE => {
            keys::save_focused(h);
            keep();
            DestroyWindow(h);
            return 0;
        }
        WM_DESTROY => {
            end(h);
            return 0;
        }
        _ => return DefWindowProcW(h, msg, wp, lp),
    }
    0
}
