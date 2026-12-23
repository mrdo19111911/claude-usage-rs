// One account card (card.js card, who; rows.js checkLine; style.css .acard .who .meta,
// glass.css .acard.inuse): the name and its problem on the left, plan, state and checks on
// the right; the two logins; then the charts, the table, or "Usage not checked yet".

use super::*;

// .acard .meta: 12.5px muted.
const META: Font = TIP;

// Draws the card from `y` between l and r, `h` tall (None: as its content); returns its
// bottom. .acard: radius 14, padding 12px 14px; blue-tinted while in use.
pub(super) fn card(f: &mut Frame, m: &DashModel, ui: &UiState, row: &Row, l: i32, r: i32, y: i32, h: Option<i32>) -> i32 {
    let (il, ir, top) = (l + f.px(15), r - f.px(15), y + f.px(13));
    let pad_b = f.px(13);
    if f.dry {
        return h.map_or_else(|| inside(f, m, ui, row, il, ir, top) + pad_b, |h| y + h);
    }
    let b = h.map_or_else(|| f.measure(|f| inside(f, m, ui, row, il, ir, top)) + pad_b, |h| y + h);
    let renaming = row.d.is_some_and(|d| ui.renaming.as_deref() == Some(d.uuid.as_str()));
    if f.shown(y, b) || renaming {
        let (bg, line) = if card_in_use(m, row.a, row.d) {
            (mix(CARD, BLUE, 0.08), mix(CARD, BLUE, 0.30))
        } else {
            (NEST_BG, NEST_LINE)
        };
        // .acard.muted (a Desktop-only sign-in): opacity .75 over the section's CARD.
        let was = f.fade;
        if row.a.is_none() {
            f.fade = Some(CARD);
        }
        f.round(Rect::new(l, y, r, b), f.px(14), Some(bg), Some(line));
        inside(f, m, ui, row, il, ir, top);
        f.fade = was;
    }
    b
}

fn inside(f: &mut Frame, m: &DashModel, ui: &UiState, row: &Row, l: i32, r: i32, y: i32) -> i32 {
    let y = who(f, m, ui, row, l, r, y);
    let y = logins(f, m, ui, row.a, row.d, l, r, y);
    let Some(a) = row.a else { return y };
    match &a.usage {
        Some(_) if ui.is_open("table") => table(f, a, l, r, y, ui.now),
        Some(u) => panes(f, m, a, u, l, r, y, ui.now),
        None => {
            let h = lh(f, NOTE);
            txt(f, l, y, say::NOT_CHECKED, NOTE, MUTE);
            y + h
        }
    }
}

// .who (flex-wrap, gap 2px 12px): the left block, and the right one at the right end, on
// the same line when both fit.
fn who(f: &mut Frame, m: &DashModel, ui: &UiState, row: &Row, l: i32, r: i32, y: i32) -> i32 {
    let (lr, lb) = f.measure(|f| who_l(f, m, ui, row.a, row.d, l, r, y));
    let (rw, rh) = f.measure(|f| who_r(f, m, ui, row.a, r, y));
    let rt = if lr - l + f.px(12) + rw <= r - l { y } else { lb + f.px(2) };
    if !f.dry {
        who_l(f, m, ui, row.a, row.d, l, r, y);
        who_r(f, m, ui, row.a, r, rt);
    }
    lb.max(rt + rh)
}

// .who-r, right-aligned at r from y: "plan · ● In use" (or why there are no figures), the
// check line, "Check now". Returns its width and height.
fn who_r(f: &mut Frame, m: &DashModel, ui: &UiState, a: Option<&Acct>, r: i32, y: i32) -> (i32, i32) {
    let h = lh(f, META);
    let Some(a) = a else {
        let w = txt_w(f, say::NO_CODE_LOGIN, META);
        txt(f, r - w, y, say::NO_CODE_LOGIN, META, MUTE);
        return (w, h);
    };
    let (mark, label) = status(a, m, ui.now);
    let head = format!("{} · ", a.plan);
    let (mark_w, mark_s, mark_c) = match mark {
        Mark::Text(s) => (txt_w(f, s, META), s, MUTE),
        Mark::Sym(s, c) => (txt_w(f, s, META), s, c),
        Mark::Dot(_) => (f.px(8), "", MUTE),
    };
    let tail = format!(" {label}");
    let line_w = txt_w(f, &head, META) + mark_w + txt_w(f, &tail, META);
    let check = check_line(a, ui.now);
    let check_w = if check.is_empty() { 0 } else { txt_w(f, &check, META) };
    let check_act = DashAct::Check(a.id.clone());
    let running = busy(ui, &check_act);
    let label_btn = if running { say::CHECKING } else { say::CHECK_NOW };
    let (bw, bh) = btn_size(f, label_btn, &BtnStyle::PLAIN);
    let w = line_w.max(check_w).max(bw);
    let mut b = y + h;
    if !f.dry {
        let x = txt(f, r - line_w, y, &head, META, MUTE);
        let x = match mark {
            Mark::Dot(c) => {
                dot8(f, x, y + h / 2, c);
                x + mark_w
            }
            _ => txt(f, x, y, mark_s, META, mark_c),
        };
        txt(f, x, y, &tail, META, MUTE);
    }
    if check_w > 0 {
        if !f.dry {
            // "2 min ago" moves with the clock: the window's tick repaints (ui/stale.rs).
            txt(f, r - check_w, b, &check, META, MUTE);
        }
        b += h;
    }
    act_btn(f, r - bw, b, label_btn, &BtnStyle::PLAIN, check_act, ui, false, Some(say::CHECK_NOW_TIP));
    (w, b + bh - y)
}
