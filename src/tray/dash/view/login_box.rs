// A card's two logins (card.js login, cliLogin, deskLogin, untilLine; style.css .logins
// .login .login-top .auto .until): Claude Code and Claude Desktop as equal boxes, each with
// "✓ In use" or its button, its auto-switch switch (or why there is none), and for Desktop
// until when its saved sign-in lasts.

use super::*;

// .login .name / .on: 13.5px 600; .auto: 12.5px; .until: 12px.
const UNTIL: Font = Font::ui(120, false);

// .logins (8px down): two columns 8px apart, even under 760px, as tall as the taller.
pub(super) fn logins(f: &mut Frame, m: &DashModel, ui: &UiState, a: Option<&Acct>, d: Option<&DeskAcct>, l: i32, r: i32, y: i32) -> i32 {
    let y = y + f.px(8);
    let gap = f.px(8);
    let mid = l + (r - l - gap) / 2;
    let two = [(say::CODE, CODE_C, cli_login(m, a, d), l, mid), (say::DESK, DESK_C, desk_login(m, a, d), mid + gap, r)];
    let mut h = 0;
    for (name, c, lg, l, r) in &two {
        h = h.max(f.measure(|f| one(f, ui, name, *c, lg, *l, *r, y, None)) - y);
    }
    if f.dry {
        return y + h;
    }
    for (name, c, lg, l, r) in &two {
        one(f, ui, name, *c, lg, *l, *r, y, Some(h));
    }
    y + h
}

// One .login: radius 10, padding 6px 10px, a 3px top in its colour, tinted 9 % when in use.
fn one(f: &mut Frame, ui: &UiState, name: &str, c: u32, lg: &Login, l: i32, r: i32, y: i32, h: Option<i32>) -> i32 {
    let (il, ir, top) = (l + f.px(11), r - f.px(11), y + f.px(3 + 6));
    if f.dry {
        return inside(f, ui, name, c, lg, il, ir, top) + f.px(7);
    }
    let b = h.map_or_else(|| f.measure(|f| inside(f, ui, name, c, lg, il, ir, top)) + f.px(7), |h| y + h);
    if f.shown(y, b) {
        let bg = if lg.on { mix(NEST_BG, c, 0.09) } else { NEST_BG };
        topped(f, Rect::new(l, y, r, b), f.px(10), (c, c), bg, NEST_LINE);
        inside(f, ui, name, c, lg, il, ir, top);
    }
    b
}

fn inside(f: &mut Frame, ui: &UiState, name: &str, c: u32, lg: &Login, l: i32, r: i32, y: i32) -> i32 {
    let y = head(f, ui, name, c, lg, l, r, y) + f.px(4);
    // .auto: min-height 20px; the whole label is the switch's click.
    let row = f.px(20);
    let y = match &lg.auto {
        Some((on, act, tip)) => {
            let sw = mini_switch(f, l, y, *on);
            let lh_ = lh(f, TIP);
            let x = txt(f, sw.r + f.px(8), y + (row - lh_) / 2, say::ALLOW_AUTO, TIP, MUTE);
            f.hit(Rect::new(l, y, x.min(r), y + row), Target::Act(act.clone()), Some((*tip).into()));
            y + row
        }
        None => {
            let note = [Span::Text(lg.no_auto.into(), TIP, MUTE)];
            let b = f.flow(l, y, r - l, &note, 1.45);
            b.max(y + row)
        }
    };
    let Some(until) = lg.until else { return y };
    // .until: 2px down, amber with under 7 days left; its tooltip says why.
    let (s, soon) = until_line(until, ui.now);
    let y = y + f.px(2);
    let b = f.flow(l, y, r - l, &[Span::Text(s.clone(), UNTIL, if soon { WARN } else { MUTE })], 1.45);
    let w = txt_w(f, &s, UNTIL).min(r - l);
    f.hit(Rect::new(l, y, l + w, b), Target::None, Some(UNTIL_TIP.into()));
    b
}

// .login-top (min-height 26px, centred, gap 8px): the app's name (it wraps first), then
// "✓ In use", the button, or a note.
fn head(f: &mut Frame, ui: &UiState, name: &str, c: u32, lg: &Login, l: i32, r: i32, y: i32) -> i32 {
    let gap = f.px(8);
    let inner = r - l;
    let st = BtnStyle::outline(c);
    let (rw, rh) = if lg.on {
        (txt_w(f, say::IN_USE_MARK, NOTE_B), lh(f, NOTE_B))
    } else if lg.act.is_some() {
        btn_size(f, lg.label, &st)
    } else {
        // The name (flex: 1) gives way down to its longest word; the note takes the rest.
        let word = name.split(' ').map(|w| txt_w(f, w, NOTE_B)).max().unwrap_or(0);
        let w = (txt_w(f, lg.label, NOTE) + f.px(2)).min(inner - gap - word).max(f.px(40));
        let note = [Span::Text(lg.label.into(), NOTE, MUTE)];
        (w, f.measure(|f| f.flow(0, 0, w, &note, 1.45)))
    };
    let nw = (inner - gap - rw).max(f.px(40));
    let label = [Span::Text(name.into(), NOTE_B, c)];
    let nh = f.measure(|f| f.flow(0, 0, nw, &label, 1.45));
    let row = f.px(26).max(nh).max(rh);
    if f.dry || !f.shown(y, y + row) {
        return y + row;
    }
    f.flow(l, y + (row - nh) / 2, nw, &label, 1.45);
    let (x, ry) = (r - rw, y + (row - rh) / 2);
    match &lg.act {
        _ if lg.on => {
            txt(f, x, ry, say::IN_USE_MARK, NOTE_B, c);
        }
        Some(act) if lg.busy || busy(ui, act) => {
            // :disabled, opacity .5.
            let half = mix(NEST_BG, c, 0.5);
            f.button(x, ry, lg.label, &BtnStyle { fg: half, border: Some(half), ..st }, Target::None, None);
        }
        Some(act) => {
            f.button(x, ry, lg.label, &st, Target::Act(act.clone()), None);
        }
        None => {
            f.flow(x, ry, rw, &[Span::Text(lg.label.into(), NOTE, MUTE)], 1.45);
        }
    }
    y + row
}
