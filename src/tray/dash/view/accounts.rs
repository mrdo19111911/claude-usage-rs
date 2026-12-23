// "Claude accounts" (index.html #accts; rows.js render's summary and #desktopSub; card.js
// renderCards; style.css .head .filters .add .wait #cards): the title and summary, the add
// buttons and Table view, Desktop's wait box, the cards grid, the note under it.

use super::*;

// .btn.add: transparent, its colour's 1.5px border and words, 600 14px.
const ADD: BtnStyle = BtnStyle { bg: None, border: None, fg: INK, font: Font::ui(140, true), hover_bg: None, ..BtnStyle::PLAIN };
// button.link: the text's colour, 15px, padding 4px 6px, underlined under the pointer.
const LINKISH: BtnStyle = BtnStyle { bg: None, border: None, fg: INK, font: BODY, pad: (6, 4), radius: 0, hover_bg: None };

pub(super) fn part(f: &mut Frame, m: &DashModel, ui: &UiState, y: i32) -> i32 {
    // Laid out even off screen while a name is being typed: its box must stay recorded.
    section(f, y, ui.renaming.is_some(), |f, l, r, y| {
        let y = head(f, m, ui, l, r, y);
        let y = wait_box(f, m, l, r, y);
        let y = grid(f, m, ui, l, r, y + f.px(14));
        // p.note: 13.5px margins, three lines.
        let n = say::ACCOUNTS_NOTE;
        let spans = [Span::Text(n[0].into(), NOTE, MUTE), Span::Break, Span::Text(n[1].into(), NOTE, MUTE), Span::Break, Span::Text(n[2].into(), NOTE, MUTE)];
        let m_ = f.pxf(13.5).round() as i32;
        f.flow(l, y + m_, r - l, &spans, 1.45) + m_
    })
}

// .head (flex-wrap, space-between, gap 16px): h2 and the summary; the buttons at the right,
// or under them when both do not fit.
fn head(f: &mut Frame, m: &DashModel, ui: &UiState, l: i32, r: i32, y: i32) -> i32 {
    let sum: Vec<Span> = match ui.login_url.as_deref().filter(|_| m.logging_in) {
        Some(url) => vec![
            Span::Text(say::LOGIN_OPENED.into(), NOTE, MUTE),
            Span::Link(say::OPEN_IT.into(), NOTE, BLUE, Target::Link(url.into())),
            Span::Text(".".into(), NOTE, MUTE),
        ],
        None => vec![Span::Text(summary(m, ui.now), NOTE, MUTE)],
    };
    let avail = r - l;
    let title_w = spaced(f, 0, 0, &say::ACCOUNTS.to_uppercase(), Font::ui(140, true), MUTE, 0.12, false);
    let lw = title_w.max(spans_w(f, &sum)).min(avail);
    let (add_code, add_desk) = add_buttons(m);
    let table = ui.is_open("table");
    let btns = [
        (say::ADD_CODE, Some((CODE_C, add_code, DashAct::SignIn(String::new())))),
        (say::ADD_DESK, Some((DESK_C, add_desk, DashAct::DeskAdd(String::new())))),
        (if table { say::CHART_VIEW } else { say::TABLE_VIEW }, None),
    ];
    let mut sz = [(0, 0); 3];
    for (k, (s, c)) in btns.iter().enumerate() {
        sz[k] = btn_size(f, s, if c.is_some() { &ADD } else { &LINKISH });
    }
    let gap = f.px(10);
    let fw = (sz.iter().map(|s| s.0).sum::<i32>() + 2 * gap).min(avail);
    let tb = f.heading(l, y + f.px(4), say::ACCOUNTS);
    let lb = f.flow(l, tb + f.px(6), lw, &sum, 1.45);
    let (fx, fy) = if lw + f.px(16) + fw <= avail { (r - fw, y) } else { (l, lb + f.px(16)) };
    let mut at = [(0, 0); 3];
    let fb = wrap_row(&sz, &mut at, fx, fx + fw, fy, (gap, gap), 3);
    if !f.dry {
        for (k, (s, c)) in btns.iter().enumerate() {
            let (x, y) = at[k];
            match c {
                Some((c, on, act)) => add_btn(f, ui, x, y, s, *c, *on, act),
                None => {
                    f.button(x, y, s, &LINKISH, Target::Toggle("table".into()), None);
                }
            }
        }
    }
    lb.max(fb)
}

// "+ Add account for …": its colour's border and words, filled under the pointer; greyed
// (opacity .45) when it cannot be used, dim while its request runs.
fn add_btn(f: &mut Frame, ui: &UiState, x: i32, y: i32, s: &str, c: u32, on: bool, act: &DashAct) {
    if !on {
        let faint = mix(CARD, c, 0.45);
        f.button(x, y, s, &BtnStyle { border: Some(faint), fg: faint, ..ADD }, Target::None, None);
    } else if busy(ui, act) {
        f.button(x, y, s, &BtnStyle { border: Some(c), ..ADD }.dim(), Target::None, None);
    } else {
        fill_btn(f, x, y, s, &BtnStyle { border: Some(c), fg: c, ..ADD }, c, Target::Act(act.clone()), None);
    }
}

// #desktopSub.wait (12px down): Desktop restarting, or waiting for a sign-in with <b>email</b>.
fn wait_box(f: &mut Frame, m: &DashModel, l: i32, r: i32, y: i32) -> i32 {
    let Some((before, email, after)) = desk_wait(m) else { return y };
    let spans = [Span::Text(before.into(), BODY, INK), Span::Text(email, BODY_B, INK), Span::Text(after.into(), BODY, INK)];
    let t = y + f.px(12);
    let (il, ir) = (l + f.px(15), r - f.px(15));
    let b = f.measure(|f| f.flow(il, t + f.px(11), ir - il, &spans, 1.45)) + f.px(11);
    if f.shown(t, b) {
        f.round(Rect::new(l, t, r, b), f.px(10), Some(rgb(0x2b, 0x26, 0x14)), Some(rgb(0x5c, 0x4d, 0x1a)));
        f.flow(il, t + f.px(11), ir - il, &spans, 1.45);
    }
    b
}

// #cards: columns of at least 500px 12px apart (one under 760px), each grid row as tall as
// its tallest card; only the rows on screen are painted.
fn grid(f: &mut Frame, m: &DashModel, ui: &UiState, l: i32, r: i32, y: i32) -> i32 {
    let rows = rows(m, ui.now);
    if rows.is_empty() {
        let m_ = f.pxf(13.5).round() as i32;
        let note = [Span::Text(say::NO_ACCOUNTS.into(), NOTE, MUTE)];
        return f.flow(l, y + m_, r - l, &note, 1.45) + m_;
    }
    let gap = f.px(12);
    let w_css = ((r - l) as f32 / f.s) as i32;
    let cols = if narrow(f) { 1 } else { ((w_css + 12) / 512).max(1) as usize };
    let cw = (r - l - gap * (cols as i32 - 1)) / cols as i32;
    let mut y = y;
    for (i, line) in rows.chunks(cols).enumerate() {
        if i > 0 {
            y += gap;
        }
        let x = |k: usize| l + k as i32 * (cw + gap);
        let mut h = 0;
        for (k, row) in line.iter().enumerate() {
            h = h.max(f.measure(|f| card(f, m, ui, row, x(k), x(k) + cw, y, None)) - y);
        }
        if !f.dry {
            for (k, row) in line.iter().enumerate() {
                card(f, m, ui, row, x(k), x(k) + cw, y, Some(h));
            }
        }
        y += h;
    }
    y
}
