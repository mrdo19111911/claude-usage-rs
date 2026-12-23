// The page's recurring boxes and controls, over Frame: the top-level .card, the panels with
// a coloured top border (.side, .login), <select>, <details>'s <summary>, the cards' small
// switch, and buttons that grey out while their request runs (ui.busy).

use super::*;

// The left and right edges of the page's cards (main's 16px padding).
pub(super) fn page_lr(f: &Frame) -> (i32, i32) {
    (f.px(16), f.w - f.px(16))
}

// A top-level .card from `y`: padding 22px 26px (16px under 760px), 1px border, radius 16.
// `body(f, left, right, top)` draws the inside and returns its bottom; when painting it is
// first run measuring, for the background's height. `always`: run it even off screen
// (its input boxes must be recorded). Returns the y under the card's 22px margin.
pub(super) fn section(f: &mut Frame, y: i32, always: bool, mut body: impl FnMut(&mut Frame, i32, i32, i32) -> i32) -> i32 {
    let (pad_y, pad_x) = if narrow(f) { (16, 16) } else { (22, 26) };
    let (l, r) = page_lr(f);
    let (il, ir) = (l + f.px(1 + pad_x), r - f.px(1 + pad_x));
    let top = y + f.px(1 + pad_y);
    let bottom = if f.dry {
        body(f, il, ir, top)
    } else {
        let b = f.measure(|f| body(f, il, ir, top));
        let card_b = b + f.px(pad_y + 1);
        if f.shown(y, card_b) {
            f.round(Rect::new(l, y, r, card_b), f.px(16), Some(CARD), Some(LINE));
        }
        if always || f.shown(y, card_b) {
            body(f, il, ir, top);
        }
        b
    };
    bottom + f.px(pad_y + 1 + 22)
}

// A box with a 3px top border in `top` (two colours: the left half, the right half) and a
// 1px `line` border, radius `rad` device px, filled `bg` (.side, .login, .sides.both).
pub(super) fn topped(f: &mut Frame, r: Rect, rad: i32, top: (u32, u32), bg: u32, line: u32) {
    if !f.shown(r.t, r.b) {
        return;
    }
    f.round(r, rad, Some(top.0), None);
    if top.1 != top.0 {
        let mid = (r.l + r.r) / 2;
        f.round(Rect { l: mid - 2 * rad, ..r }, rad, Some(top.1), None);
        f.fill(Rect::new(mid - 2 * rad, r.t, mid, r.t + f.px(3)), top.0);
    }
    f.round(Rect { t: r.t + f.px(3), ..r }, rad, Some(bg), Some(line));
}

// A <select> look (#222, 1px line, radius 8) with `s` fitted and ▾ at the right; a click
// opens the window's menu (`t`). `dim`: disabled, as the page's Switch button while busy.
pub(super) fn select_box(f: &mut Frame, r: Rect, s: &str, t: Target, dim: bool) {
    if f.shown(r.t, r.b) {
        let hot = !dim && f.hover(r);
        f.round(r, f.px(8), Some(if hot { BTN_HOVER } else { INPUT_BG }), Some(LINE));
        let arrow = txt_w(f, "▾", BTN);
        let (x, w) = (r.l + f.px(9), r.w() - f.px(18) - arrow - f.px(6));
        let fit = f.fitted(s, BTN, w.max(0));
        let y = r.t + (r.h() - lh(f, BTN)) / 2;
        let c = if dim { DIM } else { INK };
        txt(f, x, y, &fit, BTN, c);
        txt(f, r.r - f.px(9) - arrow, y, "▾", BTN, if dim { DIM } else { MUTE });
    }
    f.hit(r, if dim { Target::None } else { t }, None);
}

// A select box's height for `font` with padding `pad_y` CSS px.
pub(super) fn select_h(f: &Frame, font: Font, pad_y: i32) -> i32 {
    lh(f, font) + f.px(2 * pad_y + 2)
}

// A <details>'s <summary> at (x, y): the disclosure triangle, then `s`; a click folds or
// unfolds `key`. Returns the line's bottom.
pub(super) fn fold(f: &mut Frame, x: i32, y: i32, s: &str, font: Font, c: u32, key: &str, open: bool) -> i32 {
    let h = lh(f, font);
    let size = font.tenths as f32 / 10.0 * 0.55 * f.s;
    let tx = x + (font.tenths as f32 / 10.0 * f.s).round() as i32;
    let right = if f.shown(y, y + h) {
        let (cx, cy) = (x as f32 + size * 0.6, y as f32 + h as f32 / 2.0);
        let pts = if open {
            [(cx - size / 2.0, cy - size / 3.0), (cx + size / 2.0, cy - size / 3.0), (cx, cy + size / 2.5)]
        } else {
            [(cx - size / 3.0, cy - size / 2.0), (cx + size / 2.5, cy), (cx - size / 3.0, cy + size / 2.0)]
        };
        f.poly(&pts, c, 255);
        txt(f, tx, y, s, font, c)
    } else {
        tx + txt_w(f, s, font)
    };
    f.hit(Rect::new(x, y, right, y + h), Target::Toggle(key.into()), None);
    y + h
}

// The cards' small switch (.auto .switch: 36 x 20, knob 14): blue on, #444 off. Paints
// only; the caller records the click for the whole label.
pub(super) fn mini_switch(f: &mut Frame, x: i32, y: i32, on: bool) -> Rect {
    let r = Rect::xywh(x, y, f.px(36), f.px(20));
    if f.shown(r.t, r.b) {
        f.round(r, r.h() / 2, Some(if on { BLUE } else { rgb(0x44, 0x44, 0x44) }), None);
        let k = f.pxf(7.0);
        let cx = x as f32 + f.pxf(3.0) + k + if on { f.pxf(16.0) } else { 0.0 };
        f.circle((cx, y as f32 + r.h() as f32 / 2.0), k, Some(rgb(0xff, 0xff, 0xff)), None);
    }
    r
}

// A button's height in style `st` (Frame::btn_h; `&mut` kept for the callers).
pub(super) fn btn_h(f: &mut Frame, st: &BtnStyle) -> i32 {
    f.btn_h(st)
}

// A button's width and height.
pub(super) fn btn_size(f: &mut Frame, label: &str, st: &BtnStyle) -> (i32, i32) {
    (f.btn_w(label, st), f.btn_h(st))
}

// The request is running now: its button is greyed and does nothing (the page disables it).
pub(super) fn busy(ui: &UiState, a: &DashAct) -> bool {
    ui.busy.as_ref() == Some(a)
}

// A button that sends `a`; greyed out while it runs, or when `off` (the page's disabled).
pub(super) fn act_btn(f: &mut Frame, x: i32, y: i32, label: &str, st: &BtnStyle, a: DashAct, ui: &UiState, off: bool, tip: Option<&str>) -> Rect {
    if off || busy(ui, &a) {
        f.button(x, y, label, &st.dim(), Target::None, tip)
    } else {
        f.button(x, y, label, st, Target::Act(a), tip)
    }
}

// A button filled with its own colour `c` and dark words under the pointer (.add:hover,
// .upd-pill:hover); `t` None: disabled, drawn as given.
pub(super) fn fill_btn(f: &mut Frame, x: i32, y: i32, label: &str, st: &BtnStyle, c: u32, t: Target, tip: Option<&str>) -> Rect {
    let r = Rect::xywh(x, y, f.btn_w(label, st), f.btn_h(st));
    let hot = t != Target::None && f.hover(r);
    let st = if hot { BtnStyle { bg: Some(c), fg: rgb(0x11, 0x11, 0x11), hover_bg: None, ..*st } } else { *st };
    f.button(x, y, label, &st, t, tip)
}
