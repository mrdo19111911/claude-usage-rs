// An account's two windows (card.js pane, paneLeft; style.css .panes .pane .pane-t .pane-l):
// side by side (gap 14px; one above the other under 760px), 10px down. Each is a title row,
// "5-HOUR" or "WEEKLY" with its model chips and "57% left · in 1d 14h" at the right, over
// its chart (chart.rs; svg margin 2px 0 4px).

use super::*;
use chart::Which;

// .pane-t: 11.5px, 600, capitals spaced .08em; .pane-l: 12.5px, its <b> in the bar colour.
const TITLE: Font = Font::ui(115, true);
const LEFT_B: Font = Font::ui(125, true);

// Both panes of `a` (which has figures, `u`) from `y`; returns their bottom.
pub(super) fn panes(f: &mut Frame, m: &DashModel, a: &Acct, u: &AcctUse, l: i32, r: i32, y: i32, now: i64) -> i32 {
    let y = y + f.px(10);
    let gap = f.px(14);
    if narrow(f) {
        let b = pane(f, m, a, u, Which::Five, l, r, y, now);
        return pane(f, m, a, u, Which::Week, l, r, b + gap, now);
    }
    let mid = l + (r - l - gap) / 2;
    let b1 = pane(f, m, a, u, Which::Five, l, mid, y, now);
    let b2 = pane(f, m, a, u, Which::Week, mid + gap, r, y, now);
    b1.max(b2)
}

fn pane(f: &mut Frame, m: &DashModel, a: &Acct, u: &AcctUse, which: Which, l: i32, r: i32, y: i32, now: i64) -> i32 {
    let week = which == Which::Week;
    let (w, name) = if week { (&u.week, say::WEEKLY) } else { (&u.five, say::FIVE_HOUR) };
    // text-transform: uppercase.
    let name = &name.to_uppercase();
    // pane-n: the name, then (weekly) the chips, 8px apart.
    let mut chips = [(0, 0); 8];
    let n = if week { chip_sizes(f, u, &CHIP_PANE, &mut chips) } else { 0 };
    let name_w = spaced(f, 0, 0, name, TITLE, MUTE, 0.08, false);
    let chips_w: i32 = chips[..n].iter().map(|c| c.0 + f.px(8)).sum();
    let chip_h = chips[..n].iter().map(|c| c.1).max().unwrap_or(0);
    // pane-l: one line, cut with "…" when the pane is too narrow.
    let (mut left, rest) = pane_left(w, now);
    let mut u_now = eff_win(w, now).u;
    let mut tip = None;
    if let Some((e, s, t)) = pane_est(a, now).filter(|_| !week) {
        (u_now, left, tip) = (e, s, Some(t));
    }
    let lw = txt_w(f, &left, LEFT_B);
    let rest_w = txt_w(f, &rest, TIP);
    let pl_w = (lw + rest_w).min(r - l);
    let sz = [(name_w + chips_w, lh(f, TITLE).max(chip_h)), (pl_w, lh(f, TIP))];
    let mut at = [(0, 0); 2];
    let row_b = wrap_row(&sz, &mut at, l, r, y, (f.px(8), f.px(2)), 1);
    if f.shown(y, row_b) {
        let ny = at[0].1 + (sz[0].1 - lh(f, TITLE)) / 2;
        let mut x = spaced(f, at[0].0, ny, name, TITLE, MUTE, 0.08, true);
        for (i, s) in u.scoped.iter().take(n).enumerate() {
            let cy = at[0].1 + (sz[0].1 - chips[i].1) / 2;
            x = chip(f, x + f.px(8), cy, s, &CHIP_PANE, now).r;
        }
        let x = txt(f, at[1].0, at[1].1, &left, LEFT_B, tone(u_now));
        if lw + rest_w > pl_w {
            let cut = f.fitted(&rest, TIP, pl_w - lw);
            txt(f, x, at[1].1, &cut, TIP, MUTE);
        } else {
            txt(f, x, at[1].1, &rest, TIP, MUTE);
        }
    }
    if tip.is_some() && !f.dry && f.shown(y, row_b) {
        f.hit(Rect::xywh(at[1].0, at[1].1, pl_w, lh(f, TIP)), Target::None, tip);
    }
    let ct = row_b + f.px(2);
    let ch = chart::height_for(f, r - l);
    chart::draw(f, Rect::xywh(l, ct, r - l, ch), a, which, m, now);
    ct + ch + f.px(4)
}
