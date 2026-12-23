// Table view on a card (card.js tablePanes; style.css table th td, .tableview): the
// figures of the weekly window, newest first, at most 40 rows. Under 760px the head is
// hidden and each row is a block of three lines with a line under it.

use super::*;

// .tableview th/td: 14px, padding 6px 10px; th 600, muted, spaced .1em.
const CELL: Font = Font::ui(140, false);
const HEAD: Font = Font::ui(140, true);

pub(super) fn table(f: &mut Frame, a: &Acct, l: i32, r: i32, y: i32, now: i64) -> i32 {
    let rows = table_rows(a, now);
    let cell_h = lh(f, CELL) + f.px(12);
    let row_h = cell_h + f.px(1);
    let cells = |p: &(i64, i64, i64)| [table_time(p.0), format!("{}%", p.1), format!("{}%", p.2)];
    if narrow(f) {
        let block = 3 * cell_h + f.px(1);
        let b = y + block * rows.len() as i32;
        if !f.dry {
            for (i, p) in rows.iter().enumerate() {
                let t = y + block * i as i32;
                if f.shown(t, t + block) {
                    for (k, s) in cells(p).iter().enumerate() {
                        txt(f, l + f.px(10), t + k as i32 * cell_h + f.px(6), s, CELL, INK);
                    }
                    f.fill(Rect::new(l, t + block - f.px(1), r, t + block), LINE);
                }
            }
        }
        return b;
    }
    let b = y + row_h * (rows.len() as i32 + 1);
    if f.dry {
        return b;
    }
    // Columns as auto layout shares width: each its widest cell, the rest in that ratio.
    let pad = f.px(20);
    let mut w = [0; 3];
    for (k, h) in say::TABLE_HEAD.iter().enumerate() {
        w[k] = spaced(f, 0, 0, h, HEAD, MUTE, 0.1, false) + pad;
    }
    // Every row's time has the same shape; the first stands for all.
    if let Some(p) = rows.first() {
        for (k, s) in cells(p).iter().enumerate() {
            w[k] = w[k].max(txt_w(f, s, CELL) + f.px(4) + pad);
        }
    }
    let sum: i32 = w.iter().sum();
    let extra = (r - l - sum).max(0);
    let mut x = [l; 4];
    for k in 0..3 {
        x[k + 1] = x[k] + w[k] + extra * w[k] / sum.max(1);
    }
    if f.shown(y, y + row_h) {
        for (k, h) in say::TABLE_HEAD.iter().enumerate() {
            spaced(f, x[k] + f.px(10), y + f.px(6), h, HEAD, MUTE, 0.1, true);
        }
        f.fill(Rect::new(l, y + cell_h, r, y + row_h), LINE);
    }
    for (i, p) in rows.iter().enumerate() {
        let t = y + row_h * (i as i32 + 1);
        if !f.shown(t, t + row_h) {
            continue;
        }
        for (k, s) in cells(p).iter().enumerate() {
            txt(f, x[k] + f.px(10), t + f.px(6), s, CELL, INK);
        }
        f.fill(Rect::new(l, t + cell_h, r, t + row_h), LINE);
    }
    b
}
