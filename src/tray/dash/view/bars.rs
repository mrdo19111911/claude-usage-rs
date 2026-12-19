// Small labelled pieces of "In use now" and the cards: the app tags (style.css .tag,
// .tag.sm), the model chips (rows.js chips, .scoped) and the two usage bars side by side
// (rows.js usageBars, base.js bar: .side-bars .bar .track .pct .left).

use super::*;

// .tag: 13px, 600, padding 1px 10px; .tag.sm: 11.5px, padding 0 8px.
const TAG: Font = Font::ui(130, true);
const TAG_SM: Font = Font::ui(115, true);

fn tag_look(c: u32, sm: bool) -> (Font, Pill) {
    let pad = if sm { (8, 0) } else { (10, 1) };
    (if sm { TAG_SM } else { TAG }, Pill { fg_bg: None, border: c, pad })
}

pub(super) fn tag_size(f: &mut Frame, s: &str, c: u32, sm: bool) -> (i32, i32) {
    let (font, k) = tag_look(c, sm);
    pill_size(f, &[(s, font, c)], &k)
}

// An app's tag ("Claude Code" in its colour, round, outlined).
pub(super) fn tag(f: &mut Frame, x: i32, y: i32, s: &str, c: u32, sm: bool) -> Rect {
    let (font, k) = tag_look(c, sm);
    pill(f, x, y, &[(s, font, c)], &k)
}

// A model chip's look: under the bars (12.5px, padding 2px 8px) or in a pane's title row
// (11.5px, padding 0 7px).
#[derive(Clone, Copy)]
pub(super) struct Chip {
    pub(super) font: Font,
    pub(super) bold: Font,
    pub(super) pad: (i32, i32),
}

pub(super) const CHIP_BARS: Chip = Chip { font: TIP, bold: Font::ui(125, true), pad: (8, 2) };
pub(super) const CHIP_PANE: Chip = Chip { font: Font::ui(115, false), bold: Font::ui(115, true), pad: (7, 0) };

fn chip_size(f: &mut Frame, s: &Scoped, k: &Chip, pct: &str) -> (i32, i32) {
    let c = tone(s.u);
    pill_size(f, &[(&s.name, k.font, MUTE), (" ", k.font, MUTE), (pct, k.bold, c)], &Pill { fg_bg: None, border: c, pad: k.pad })
}

// Every chip's size, in order (at most 8).
pub(super) fn chip_sizes(f: &mut Frame, u: &AcctUse, k: &Chip, out: &mut [(i32, i32); 8]) -> usize {
    let n = u.scoped.len().min(8);
    for (i, s) in u.scoped.iter().take(n).enumerate() {
        out[i] = chip_size(f, s, k, &format!("{}%", s.u));
    }
    n
}

// The chip of `s` at (x, y): "Fable" muted, "33%" bold, its border in the bar colour; its
// tooltip says which limit and when it resets.
pub(super) fn chip(f: &mut Frame, x: i32, y: i32, s: &Scoped, k: &Chip, now: i64) -> Rect {
    let c = tone(s.u);
    let pct = format!("{}%", s.u);
    let r = pill(f, x, y, &[(&s.name, k.font, MUTE), (" ", k.font, MUTE), (&pct, k.bold, c)], &Pill { fg_bg: None, border: c, pad: k.pad });
    if !f.dry && f.shown(r.t, r.b) {
        f.hit(r, Target::None, Some(chip_tip(s, now)));
    }
    r
}

// .side-bars: "5-hour" and "Weekly" side by side (one above the other under 760px), 10px
// down; the chips under the weekly one. Returns the bottom.
pub(super) fn usage_bars(f: &mut Frame, u: &AcctUse, l: i32, r: i32, y: i32, now: i64) -> i32 {
    let y = y + f.px(10);
    let gap = f.px(14);
    if narrow(f) {
        let b = one_bar(f, &u.five, say::FIVE_HOUR, l, r, y, now);
        let b = one_bar(f, &u.week, say::WEEKLY, l, r, b + gap, now);
        return under_chips(f, u, l, r, b, now);
    }
    let mid = l + (r - l - gap) / 2;
    let b1 = one_bar(f, &u.five, say::FIVE_HOUR, l, mid, y, now);
    let b2 = one_bar(f, &u.week, say::WEEKLY, mid + gap, r, y, now);
    let b2 = under_chips(f, u, mid + gap, r, b2, now);
    b1.max(b2)
}

// One window: its name (.note), the bar (track, then the % in 44px), "57% left · resets …".
fn one_bar(f: &mut Frame, w: &UseWin, name: &str, l: i32, r: i32, y: i32, now: i64) -> i32 {
    let nh = lh(f, NOTE);
    let row = lh(f, BODY);
    if f.shown(y, y + nh + row) {
        txt(f, l, y, name, NOTE, MUTE);
        let u = eff_win(w, now).u;
        let track_r = (r - f.px(12 + 44)).max(l + f.px(20));
        let ty = y + nh + (row - f.px(10)) / 2;
        f.bar(Rect::new(l, ty, track_r, ty + f.px(10)), u);
        let pct = format!("{u}%");
        let pw = txt_w(f, &pct, BODY);
        txt(f, r - pw, y + nh, &pct, BODY, INK);
    }
    let (left, rest) = bar_left(w, now, true);
    let spans = [Span::Text(left, NOTE_B, INK), Span::Text(rest, NOTE, MUTE)];
    f.flow(l, y + nh + row + f.px(4), r - l, &spans, 1.45)
}

// The weekly chips (inline-blocks, 6px down each).
fn under_chips(f: &mut Frame, u: &AcctUse, l: i32, r: i32, y: i32, now: i64) -> i32 {
    let mut sz = [(0, 0); 8];
    let n = chip_sizes(f, u, &CHIP_BARS, &mut sz);
    if n == 0 {
        return y;
    }
    let mut at = [(0, 0); 8];
    let b = wrap_row(&sz[..n], &mut at[..n], l, r, y + f.px(6), (f.px(4), f.px(6)), n);
    for (i, s) in u.scoped.iter().take(n).enumerate() {
        chip(f, at[i].0, at[i].1, s, &CHIP_BARS, now);
    }
    b
}
