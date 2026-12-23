// The left of a card's .who (card.js who; tidy.js errBadge; style.css .email .ren .x,
// glass.css .errbox .err-pill .err-say): the account's name in its colour (a dot when in
// use; a box to type in while renaming), ✎ and ✕, then its problem in plain words.

use super::*;

// .who .x / .ren: a .btn with padding 0 8px, 12px; ✎ at 60 % until hovered.
const SMALL_BTN: BtnStyle = BtnStyle { font: Font::ui(120, false), pad: (8, 0), ..BtnStyle::PLAIN };
// .err-pill: 13px 600, padding 3px 12px, round; red, or amber for a wait (calm).
const PILL_FONT: Font = Font::ui(130, true);

// Lays out (and, not dry, paints) the left block from (l, y), at most to r; returns its
// right edge (its width as the page would size it) and bottom.
pub(super) fn who_l(f: &mut Frame, m: &DashModel, ui: &UiState, a: Option<&Acct>, d: Option<&DeskAcct>, l: i32, r: i32, y: i32) -> (i32, i32) {
    let (right, b) = name_line(f, m, ui, a, d, l, r, y);
    match a.and_then(|a| a.error.as_deref().map(|e| (a, e))) {
        Some((a, raw)) => {
            let (r2, b) = errbox(f, ui, a, raw, l, r, b);
            (right.max(r2), b)
        }
        None => (right, b),
    }
}

// div.email: [dot] name ✎ ✕ on one 15px line; a long name is cut with "…".
fn name_line(f: &mut Frame, m: &DashModel, ui: &UiState, a: Option<&Acct>, d: Option<&DeskAcct>, l: i32, r: i32, y: i32) -> (i32, i32) {
    let renaming = d.filter(|d| ui.renaming.as_deref() == Some(d.uuid.as_str()));
    let rm = remove_act(m, a, d);
    let ren_w = d.map_or(0, |_| f.px(6) + f.btn_w(say::RENAME_MARK, &SMALL_BTN));
    let rm_w = rm.as_ref().map_or(0, |_| f.px(8) + f.btn_w(say::REMOVE_MARK, &SMALL_BTN));
    let dot_w = if card_in_use(m, a, d) { f.px(14) } else { 0 };
    let name = account_name(a, d);
    let room = (r - l - dot_w - ren_w - rm_w).max(f.px(40));
    let (nw, h) = match renaming {
        Some(_) => (room.min(f.px(300)), lh(f, BODY_B).max(f.field_h())),
        None => (txt_w(f, &name, BODY_B).min(room), lh(f, BODY_B)),
    };
    let right = l + dot_w + nw + ren_w + rm_w;
    if f.dry {
        return (right, y + h);
    }
    if dot_w > 0 {
        dot8(f, l, y + h / 2, OK);
    }
    let x = l + dot_w;
    if let Some(d) = renaming {
        // Recorded even off screen: the window keeps its edit box on this spot.
        let fh = f.field_h();
        let fr = Rect::xywh(x, y + (h - fh) / 2, nw, fh);
        let text = desk_name(d);
        f.field(FieldId::Rename(d.uuid.clone()), fr, &text);
        f.input_box(fr, &text);
    } else if f.shown(y, y + h) {
        let fit = f.fitted(&name, BODY_B, nw);
        txt(f, x, y, &fit, BODY_B, name_tone(a, ui.now).color());
        if let Some(tip) = name_tip(a, d) {
            f.hit(Rect::xywh(x, y, nw, h), Target::None, Some(tip));
        }
    }
    let bh = f.btn_h(&SMALL_BTN);
    let mut x = x + nw;
    if let Some(d) = d {
        let at = x + f.px(6);
        let r0 = Rect::xywh(at, y + (h - bh) / 2, f.btn_w(say::RENAME_MARK, &SMALL_BTN), bh);
        let st = if f.hover(r0) { SMALL_BTN } else { faded(SMALL_BTN) };
        x = f.button(at, r0.t, say::RENAME_MARK, &st, Target::Rename(d.uuid.clone()), Some(say::RENAME_TIP)).r;
    }
    if let Some(act) = rm {
        act_btn(f, x + f.px(8), y + (h - bh) / 2, say::REMOVE_MARK, &SMALL_BTN, act, ui, false, Some(say::REMOVE_TIP));
    }
    (right, y + h)
}

// .ren's opacity .6 over the card.
fn faded(st: BtnStyle) -> BtnStyle {
    let fade = |c| mix(NEST_BG, c, 0.6);
    BtnStyle { bg: st.bg.map(fade), border: st.border.map(fade), fg: fade(st.fg), hover_bg: None, ..st }
}

// .errbox (6px down): the pill; a click unfolds its sentence ("err:<id>"), which a "todo"
// shows always, with its steps (ol) and "Sign in" when that is the cure.
fn errbox(f: &mut Frame, ui: &UiState, a: &Acct, raw: &str, l: i32, r: i32, y: i32) -> (i32, i32) {
    let e = error_info(raw, a.renewing);
    let y = y + f.px(6);
    let (fg, bg, line) = if e.calm() {
        (rgb(0xf6, 0xd5, 0x8a), mix(NEST_BG, WARN, 0.12), mix(NEST_BG, WARN, 0.32))
    } else {
        (rgb(0xff, 0xb4, 0xb6), mix(NEST_BG, BAD, 0.14), mix(NEST_BG, BAD, 0.35))
    };
    let k = Pill { fg_bg: Some(bg), border: line, pad: (12, 3) };
    let p = [(e.label.as_str(), PILL_FONT, fg)];
    let (pw, ph) = pill_size(f, &p, &k);
    let pw = pw.min(r - l);
    let key = format!("err:{}", a.id);
    if !f.dry {
        pill(f, l, y, &p, &k);
        if !e.todo {
            f.hit(Rect::xywh(l, y, pw, ph), Target::Toggle(key.clone()), None);
        }
    }
    let y = y + ph;
    if !e.todo && !ui.is_open(&key) {
        return (l + pw, y);
    }
    // .err-say: 8px down, at most 46ch wide, line-height 1.5.
    let w = (f.text_w("0", NOTE) * 46).min(r - l);
    let mut y = y + f.px(8);
    let ind = f.px(20);
    for (i, s) in e.steps.iter().enumerate() {
        let n = format!("{}.", i + 1);
        let nx = l + ind - f.px(4) - txt_w(f, &n, NOTE);
        txt(f, nx, y, &n, NOTE, INK);
        y = f.flow(l + ind, y, w - ind, &[Span::Text((*s).into(), NOTE, INK)], 1.5);
    }
    if !e.steps.is_empty() {
        y += f.px(6);
    }
    let say_ = [Span::Text(e.say.clone(), NOTE, MUTE)];
    let used = spans_w(f, &say_).min(w);
    y = f.flow(l, y, w, &say_, 1.5);
    if e.sign_in {
        let st = BtnStyle::PRIMARY;
        let b = act_btn(f, l, y + f.px(8), say::SIGN_IN, &st, DashAct::SignIn(a.email.clone()), ui, false, None);
        y = b.b;
    }
    (l + pw.max(used), y)
}
