// The window's arithmetic, pure for its tests: the scroll, the wheel, which input boxes to
// make or drop and where one goes, whether a pointer move needs a new frame, Tab's order.

use super::*;

// The scroll kept inside the page: 0 at the top, at most the page's height less the view's.
pub(crate) fn clamp_top(top: i32, page_h: i32, view_h: i32) -> i32 {
    top.min(page_h - view_h).max(0)
}

// Where a scroll bar command (SB_*) takes the scroll from `top`: a line, a page, the
// thumb's place (`track`), an end. Not clamped yet.
pub(crate) fn bar_top(cmd: i32, top: i32, line: i32, page: i32, track: i32, page_h: i32) -> i32 {
    match cmd {
        SB_LINEUP => top - line,
        SB_LINEDOWN => top + line,
        SB_PAGEUP => top - page,
        SB_PAGEDOWN => top + page,
        SB_THUMBTRACK | SB_THUMBPOSITION => track,
        SB_TOP => 0,
        SB_BOTTOM => page_h,
        _ => top,
    }
}

// How far a wheel turn of `delta` (120 a notch, up positive) moves the scroll, device px:
// `lines` a notch as Windows is set, 100 CSS px for its default three (a browser's step);
// a page when Windows says a page (u32::MAX).
pub(crate) fn wheel_px(delta: i32, lines: u32, s: f32, page: i32) -> i32 {
    if lines == u32::MAX {
        return (-(delta as i64) * page as i64 / 120) as i32;
    }
    (-(delta as f32) / 120.0 * lines as f32 * 100.0 / 3.0 * s).round() as i32
}

// The input boxes after a frame, given the ids of those kept (`have`): which of them go
// (their spot is gone) and which spots need a new one (each id once, in page order).
pub(crate) fn edit_plan(have: &[FieldId], spots: &[FieldSpot]) -> (Vec<usize>, Vec<usize>) {
    let gone = (0..have.len()).filter(|&i| !spots.iter().any(|s| s.id == have[i])).collect();
    let first = |i: usize| spots.iter().position(|s| s.id == spots[i].id) == Some(i);
    let new = (0..spots.len()).filter(|&i| first(i) && !have.contains(&spots[i].id)).collect();
    (gone, new)
}

// Where an input box's EDIT goes in the window (client px) for its frame `r` (page px):
// a line `line_h` high centred in the frame, `pad` in from its sides. None while its top is
// under the top bar (`bar` px) or below the window.
pub(crate) fn edit_place(r: Rect, top: i32, bar: i32, view_h: i32, pad: i32, line_h: i32) -> Option<Rect> {
    let t = r.t - top;
    if t < bar || t >= view_h {
        return None;
    }
    let h = line_h.min(r.h() - 2).max(1);
    Some(Rect::xywh(r.l + pad, t + (r.h() - h) / 2, (r.w() - 2 * pad).max(1), h))
}

// The spot under `at` (page px) in the last frame, by its index: the last drawn there.
pub(crate) fn hit_index(hits: &[Hit], at: Option<(i32, i32)>) -> Option<usize> {
    let (x, y) = at?;
    hits.iter().rposition(|h| h.r.contains(x, y))
}

pub(crate) fn in_live(live: &[Rect], at: Option<(i32, i32)>) -> bool {
    at.is_some_and(|(x, y)| live.iter().any(|r| r.contains(x, y)))
}

// A pointer move from `old` to `new` (page px; None: outside) needs a new frame when the
// spot under it changes, or either end is in a live area (a chart's hover line follows it).
pub(crate) fn needs_frame(hits: &[Hit], live: &[Rect], old: Option<(i32, i32)>, new: Option<(i32, i32)>) -> bool {
    hit_index(hits, old) != hit_index(hits, new) || in_live(live, old) || in_live(live, new)
}

// What a pointer move from `old` to `new` (page px) changes on the page, to repaint only
// that: the last frame's tooltip boxes (`over`), the live areas under either end, and,
// when the spot under it changes, the old and the new spot (a link: all its lines).
pub(crate) fn hover_dirty(hits: &[Hit], live: &[Rect], over: &[Rect], old: Option<(i32, i32)>, new: Option<(i32, i32)>) -> Vec<Rect> {
    let under = |at: Option<(i32, i32)>| live.iter().filter(move |r| at.is_some_and(|(x, y)| r.contains(x, y)));
    let mut out: Vec<Rect> = over.iter().chain(under(old)).chain(under(new)).copied().collect();
    let (a, b) = (hit_index(hits, old), hit_index(hits, new));
    if a != b {
        out.extend([a, b].into_iter().flatten().flat_map(|i| link_rects(hits, i)));
    }
    out
}

// Spot `i` and the spots beside it with the same target: a link cut over lines, which is
// underlined on all of them while the pointer is on one.
pub(crate) fn link_rects(hits: &[Hit], i: usize) -> impl Iterator<Item = Rect> + '_ {
    let same = move |j: &usize| hits[i].t != Target::None && hits[*j].t == hits[i].t;
    let lo = (0..i).rev().take_while(same).last().unwrap_or(i);
    let hi = (i + 1..hits.len()).take_while(same).last().unwrap_or(i);
    hits[lo..=hi].iter().map(|h| h.r)
}

// `b` lies wholly in `a`.
pub(crate) fn holds(a: Rect, b: Rect) -> bool {
    b.l >= a.l && b.t >= a.t && b.r <= a.r && b.b <= a.b
}

// `r` cut to a `w` x `h` picture; None when nothing is left.
pub(crate) fn clip_to(r: Rect, w: i32, h: i32) -> Option<Rect> {
    let c = Rect::new(r.l.max(0), r.t.max(0), r.r.min(w), r.b.min(h));
    (c.w() > 0 && c.h() > 0).then_some(c)
}

// The box Tab moves to from box `at` of `n` shown; Shift+Tab goes back. Round.
pub(crate) fn tab_to(at: usize, n: usize, back: bool) -> usize {
    if back { (at + n - 1) % n } else { (at + 1) % n }
}

// The window's smallest size at `dpi`: 480 x 360 at 100 %.
pub(crate) fn min_size(dpi: u32) -> (i32, i32) {
    let s = if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 };
    (dpx(480, s), dpx(360, s))
}

// The sign-in page's address from POST /api/login's answer ({"url": ...}).
pub(crate) fn login_url_of(answer: &str) -> Option<String> {
    serde_json::from_str::<Value>(answer).ok()?["url"].as_str().map(String::from)
}

#[cfg(test)]
#[path = "calc_tests.rs"]
mod tests;
