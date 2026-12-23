// Text and layout helpers the page's parts share, over Frame's public API: CSS line boxes
// (line-height 1.45), letter-spaced capitals, pills (.tag, .scoped, .err-pill), colour
// mixing (the page's rgba over a card), wrapping rows (flex-wrap).
// Names here must not clash with the tray's glob-imported ones (put, dot, bar, ...).

use super::*;

const WHITE: u32 = rgb(0xff, 0xff, 0xff);
// glass.css: boxes inside a card (.side, .acard, .login) are white at 3.5 %, their
// borders white at 6 %, over the solid card.
pub(super) const NEST_BG: u32 = mix(CARD, WHITE, 0.035);
pub(super) const NEST_LINE: u32 = mix(CARD, WHITE, 0.06);

// The page's width in CSS px.
pub(super) fn css_w(f: &Frame) -> i32 {
    (f.w as f32 / f.s).round() as i32
}

// style.css's @media (max-width: 760px): one column, smaller card padding.
pub(super) fn narrow(f: &Frame) -> bool {
    css_w(f) <= 760
}

// A CSS line box for `font` (size x 1.45, body's line-height), device px.
pub(super) fn lh(f: &Frame, font: Font) -> i32 {
    (font.tenths as f32 / 10.0 * 1.45 * f.s).round() as i32
}

// `c` over `base` at opacity `t` (the page's rgba(...) and color-mix on a solid card).
pub(super) const fn mix(base: u32, c: u32, t: f32) -> u32 {
    mix_ch(base, c, t, 0) | mix_ch(base, c, t, 8) | mix_ch(base, c, t, 16)
}

const fn mix_ch(base: u32, c: u32, t: f32, sh: u32) -> u32 {
    let (a, b) = (((base >> sh) & 0xff) as f32, ((c >> sh) & 0xff) as f32);
    ((a + (b - a) * t + 0.5) as u32) << sh
}

// One line of text in a CSS line box whose top is `y`; returns its right edge. Frame::text
// takes the symbols Segoe UI lacks from Segoe UI Symbol itself.
pub(super) fn txt(f: &mut Frame, x: i32, y: i32, s: &str, font: Font, c: u32) -> i32 {
    let dy = (lh(f, font) - f.font_h(font)) / 2;
    f.text(x, y + dy, s, font, c)
}

pub(super) fn txt_w(f: &mut Frame, s: &str, font: Font) -> i32 {
    f.text_w(s, font)
}

// `s` with its letters spaced `em` of the font size apart (letter-spacing: .pane-t, th),
// drawn a letter at a time; `paint` false only measures.
// Returns the right edge.
pub(super) fn spaced(f: &mut Frame, x: i32, y: i32, s: &str, font: Font, c: u32, em: f32, paint: bool) -> i32 {
    let gap = (font.tenths as f32 / 10.0 * em * f.s).round() as i32;
    let dy = (lh(f, font) - f.font_h(font)) / 2;
    let mut x = x;
    let mut buf = [0u8; 4];
    for ch in s.chars() {
        let one: &str = ch.encode_utf8(&mut buf);
        x = if paint { f.text(x, y + dy, one, font, c) } else { x + f.text_w(one, font) } + gap;
    }
    x
}

// Pieces of one line in their own fonts and colours, e.g. "Fable " + bold "33%".
pub(super) type Parts<'a> = [(&'a str, Font, u32)];

pub(super) fn parts(f: &mut Frame, x: i32, y: i32, p: &Parts) -> i32 {
    let box_h = p.iter().map(|q| lh(f, q.1)).max().unwrap_or(0);
    p.iter().fold(x, |x, (s, font, c)| txt(f, x, y + (box_h - lh(f, *font)) / 2, s, *font, *c))
}

pub(super) fn parts_w(f: &mut Frame, p: &Parts) -> i32 {
    p.iter().map(|(s, font, _)| txt_w(f, s, *font)).sum()
}

// A round-ended label (.tag, .scoped, .err-pill): `pad` (x, y) CSS px inside a 1px border.
#[derive(Clone, Copy)]
pub(super) struct Pill {
    pub(super) fg_bg: Option<u32>,
    pub(super) border: u32,
    pub(super) pad: (i32, i32),
}

pub(super) fn pill_size(f: &mut Frame, p: &Parts, k: &Pill) -> (i32, i32) {
    let h = p.iter().map(|q| lh(f, q.1)).max().unwrap_or(0);
    (parts_w(f, p) + f.px(2 * k.pad.0 + 2), h + f.px(2 * k.pad.1 + 2))
}

pub(super) fn pill(f: &mut Frame, x: i32, y: i32, p: &Parts, k: &Pill) -> Rect {
    let (w, h) = pill_size(f, p, k);
    let r = Rect::xywh(x, y, w, h);
    if f.shown(r.t, r.b) {
        f.round(r, h / 2, k.fg_bg, Some(k.border));
        parts(f, x + f.px(k.pad.0 + 1), y + f.px(k.pad.1 + 1), p);
    }
    r
}

// The 8px round dot (.dot) left at `x`, centred on `cy`.
pub(super) fn dot8(f: &mut Frame, x: i32, cy: i32, c: u32) {
    if f.shown(cy - f.px(4), cy + f.px(4)) {
        let r = f.pxf(4.0);
        f.circle((x as f32 + r, cy as f32), r, Some(c), None);
    }
}

// Places atomic items of sizes `sz` from x to r, wrapping (flex-wrap), `gap` (x, y) device
// px, each row's items centred on it (align-items: center); items from `right` on sit at
// the row's right end (margin-left: auto). Writes each item's top left to `at`; returns
// the bottom.
pub(super) fn wrap_row(sz: &[(i32, i32)], at: &mut [(i32, i32)], x: i32, r: i32, y: i32, gap: (i32, i32), right: usize) -> i32 {
    let (mut i, mut y) = (0, y);
    while i < sz.len() {
        // One row: as many items as fit (at least one).
        let mut j = i;
        let mut end = x;
        while j < sz.len() && (j == i || end + gap.0 + sz[j].0 <= r) {
            end += if j == i { 0 } else { gap.0 } + sz[j].0;
            j += 1;
        }
        let h = sz[i..j].iter().map(|s| s.1).max().unwrap_or(0);
        let shift = if j > right { r - end } else { 0 };
        let mut cx = x;
        for k in i..j {
            let dx = if k >= right { shift.max(0) } else { 0 };
            at[k] = (cx + dx, y + (h - sz[k].1) / 2);
            cx += sz[k].0 + gap.0;
        }
        y += h + if j < sz.len() { gap.1 } else { 0 };
        i = j;
    }
    y
}

// A flow paragraph's width if laid out on one line (as Frame::flow sizes its boxes).
pub(super) fn spans_w(f: &mut Frame, spans: &[Span]) -> i32 {
    spans.iter().map(|s| match s {
        Span::Text(t, font, _) | Span::Link(t, font, _, _) => f.text_w(t, *font),
        Span::Field(_, _, w) => f.px(*w),
        Span::Check(..) => f.px(16),
        Span::Swatch(_) => f.px(15),
        Span::Gap(g) => f.px(*g),
        Span::Break => 0,
    }).sum()
}

// .settings: labels side by side, wrapped whole (flex-wrap, gap 18px, centred); a label
// wider than the row wraps inside. Returns the bottom.
pub(super) fn labels_row(f: &mut Frame, x: i32, r: i32, y: i32, labels: &[&[Span]]) -> i32 {
    let mut sz = [(0, 0); 8];
    let mut at = [(0, 0); 8];
    let n = labels.len().min(8);
    for (k, l) in labels.iter().take(n).enumerate() {
        let w = (spans_w(f, l) + f.px(4)).min(r - x);
        sz[k] = (w, f.measure(|f| f.flow(0, 0, w, l, 1.45)));
    }
    let b = wrap_row(&sz[..n], &mut at[..n], x, r, y, (f.px(18), 0), n);
    for k in 0..n {
        f.flow(at[k].0, at[k].1, sz[k].0, labels[k], 1.45);
    }
    b
}

#[cfg(test)]
#[path = "kit_tests.rs"]
mod tests;
