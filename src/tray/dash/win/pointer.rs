// The pointer over the page: hover (a frame only when the spot under it changes or it moves
// in a live area, and then of only what changes: calc.rs hover_dirty), a spot's tooltip once
// it rests 500 ms, the hand, and clicks (the same spot, by its box, under the button down
// and up).

use super::*;

pub(crate) unsafe fn on_move(h: HWND, x: i32, y: i32) {
    let r = with(|d| {
        let page = |p: Option<(i32, i32)>| p.map(|(x, y)| (x, y + d.top));
        let (old, new) = (page(d.mouse), Some((x, y + d.top)));
        let mut frame = needs_frame(&d.hits, &d.live, old, new);
        let changed = hit_index(&d.hits, old) != hit_index(&d.hits, new);
        if changed && d.ui.tip {
            d.ui.tip = false;
            frame = true;
        }
        // Resting is counted from the last move, until the tooltip shows.
        let wait = !d.ui.tip && hit_index(&d.hits, new).is_some_and(|i| d.hits[i].tip.is_some());
        let dirty = if frame { hover_dirty(&d.hits, &d.live, &d.over, old, new) } else { vec![] };
        d.mouse = Some((x, y));
        let track = !d.tracking;
        d.tracking = true;
        (dirty, d.top, changed, wait, track)
    });
    let Some((dirty, top, changed, wait, track)) = r else { return };
    if track {
        let mut t = TRACKMOUSEEVENT { cbSize: mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
        TrackMouseEvent(&mut t);
    }
    if wait {
        SetTimer(h, TIMER_TIP, 500, None);
    } else if changed {
        KillTimer(h, TIMER_TIP);
    }
    invalidate_page(h, top, &dirty);
}

pub(crate) unsafe fn on_leave(h: HWND) {
    let r = with(|d| {
        let old = d.mouse.map(|(x, y)| (x, y + d.top));
        let frame = d.ui.tip || needs_frame(&d.hits, &d.live, old, None);
        let dirty = if frame { hover_dirty(&d.hits, &d.live, &d.over, old, None) } else { vec![] };
        d.mouse = None;
        d.tracking = false;
        d.ui.tip = false;
        (dirty, d.top)
    });
    KillTimer(h, TIMER_TIP);
    if let Some((dirty, top)) = r {
        invalidate_page(h, top, &dirty);
    }
}

// The pointer rested on a spot with a tooltip: the spot's part is painted again, and the
// tooltip box wherever it falls (canvas.rs).
pub(crate) unsafe fn on_rest(h: HWND) {
    KillTimer(h, TIMER_TIP);
    let r = with(|d| {
        d.ui.tip = d.mouse.is_some();
        let p = d.mouse.map(|(x, y)| (x, y + d.top));
        let mut dirty = hover_dirty(&d.hits, &d.live, &d.over, p, p);
        dirty.extend(hit_index(&d.hits, p).into_iter().flat_map(|i| link_rects(&d.hits, i)));
        (dirty, d.top)
    });
    if let Some((dirty, top)) = r {
        invalidate_page(h, top, &dirty);
    }
}

// Before a partial frame: one over some of a tooltip box would cut it, so the last frame's
// boxes are all painted again whole then.
pub(super) unsafe fn keep_tips(h: HWND) {
    let mut rc: RECT = mem::zeroed();
    if GetUpdateRect(h, &mut rc, FALSE) == 0 {
        return;
    }
    let upd = Rect::new(rc.left, rc.top, rc.right, rc.bottom);
    let cut = with(|d| {
        let crosses = |b: &Rect| b.l < upd.r && b.r > upd.l && b.t - d.top < upd.b && b.b - d.top > upd.t;
        d.over.iter().any(crosses).then(|| (d.over.clone(), d.top))
    });
    if let Some(Some((over, top))) = cut {
        invalidate_page(h, top, &over);
    }
}

// Asks for a repaint of page rects `rs` only (page px; `top`: the scroll).
pub(super) unsafe fn invalidate_page(h: HWND, top: i32, rs: &[Rect]) {
    for r in rs {
        let rc = RECT { left: r.l, top: r.t - top, right: r.r, bottom: r.b - top };
        InvalidateRect(h, &rc, FALSE);
    }
}

// The spot under the pointer now, from the last frame.
unsafe fn under(h: HWND) -> Option<Hit> {
    let mut pt = POINT { x: 0, y: 0 };
    GetCursorPos(&mut pt);
    ScreenToClient(h, &mut pt);
    with(|d| find_hit(&d.hits, pt.x, pt.y + d.top).cloned()).flatten()
}

// WM_SETCURSOR over the page: a hand over what does something.
pub(crate) unsafe fn on_cursor(h: HWND) {
    let hand = under(h).is_some_and(|t| t.t != Target::None);
    SetCursor(LoadCursorW(ptr::null_mut(), if hand { IDC_HAND } else { IDC_ARROW }));
}

pub(crate) unsafe fn on_down(h: HWND, x: i32, y: i32) {
    // Leaving an input box saves it, as in the page.
    SetFocus(h);
    SetCapture(h);
    with(|d| d.down = find_hit(&d.hits, x, y + d.top).cloned());
}

pub(crate) unsafe fn on_up(h: HWND, x: i32, y: i32) {
    ReleaseCapture();
    let hit = with(|d| {
        let down = d.down.take()?;
        // By its box: a frame may have come between (a box saved on the button down), and
        // the spot drawn now carries the fresher target.
        find_hit(&d.hits, x, y + d.top).filter(|u| u.r == down.r).cloned()
    });
    if let Some(Some(hit)) = hit {
        click::on_target(h, hit.t, hit.r);
    }
}
