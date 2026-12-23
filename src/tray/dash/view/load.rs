// The slim card of this computer's load (docs/specs/machine-load.md), between the top bar
// and "In use now": CPU, RAM, VRAM, network, each its name and value over a small bar (the
// network has none). The cells' places depend on the window only, never on the figures: a
// new reading repaints the card alone, so it must not move what is under it.

use super::*;
use crate::tray::dash::load::Load;

// Left edges and widths of the cells in ‰ of the row: one row, or two when narrow.
const WIDE: [(i32, i32); 4] = [(0, 170), (170, 260), (430, 250), (680, 320)];
const NARROW: [(i32, i32); 4] = [(0, 430), (430, 570), (0, 430), (430, 570)];

thread_local! {
    // Where the card was last laid out (page px; None: not on the page).
    static AT: Cell<Option<Rect>> = const { Cell::new(None) };
}

// The card's place, for the window's repaint of it alone.
pub(crate) fn load_at() -> Option<Rect> {
    AT.with(Cell::get)
}

pub(super) fn forget() {
    AT.with(|c| c.set(None));
}

fn row_h(f: &Frame) -> i32 {
    lh(f, NOTE) + f.px(3 + 4)
}

// The cells' boxes in a card from `y`, and the card's bottom.
fn cells(f: &Frame, y: i32) -> ([Rect; 4], i32) {
    let (l, r) = page_lr(f);
    let (il, ir) = (l + f.px(17), r - f.px(17));
    let gap = f.px(18);
    let (top, h) = (y + f.px(9), row_h(f));
    let places = if narrow(f) { &NARROW } else { &WIDE };
    // Each cell leaves the gap at its right; the last ends at the card's padding.
    let w = ir - il + gap;
    let mut out = [Rect::default(); 4];
    for (i, (at, wide)) in places.iter().enumerate() {
        let row = if narrow(f) { i as i32 / 2 } else { 0 };
        let t = top + row * (h + f.px(6));
        out[i] = Rect::new(il + w * at / 1000, t, il + w * (at + wide) / 1000 - gap, t + h);
    }
    (out, out[3].b + f.px(10))
}

// Draws the card with its top at `y`; returns the y under its margin.
pub(super) fn card(f: &mut Frame, load: &Load, y: i32) -> i32 {
    let (at, b) = cells(f, y);
    let (l, r) = page_lr(f);
    let rect = Rect::new(l, y, r, b);
    AT.with(|c| c.set(Some(rect)));
    if f.shown(rect.t, rect.b) {
        f.round(rect, f.px(16), Some(CARD), Some(LINE));
        for (c, r) in load.cells().iter().zip(at) {
            let x = txt(f, r.l, r.t, c.name, NOTE, MUTE) + f.px(7);
            let v = f.fitted(&c.value, NOTE_B, r.r - x);
            txt(f, x, r.t, &v, NOTE_B, INK);
            if c.name != crate::tray::dash::load::NETWORK {
                f.bar(Rect::new(r.l, r.b - f.px(4), r.r, r.b), c.bar.unwrap_or(0) as i64);
            }
        }
    }
    b + f.px(18)
}

#[cfg(test)]
#[path = "load_tests.rs"]
mod tests;
