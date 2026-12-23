// One "In use now" panel (sides.js side, both, emailLine, control; style.css .side
// .side-head .ctl .side-switch): the app's tag and words, the account's name, its charts
// (or bars), then each app's note and its switch menu.

use super::*;

// One app's control: its short note (the full one as tooltip) and, with somewhere to go,
// the switch menu (its first line shown in a select look) and Switch.
pub(super) struct Ctl {
    // The app's small tag before the menu (the shared panel).
    pub(super) tag: Option<(&'static str, u32)>,
    pub(super) note: (String, String),
    pub(super) menu: MenuKind,
    pub(super) first: Option<String>,
    pub(super) busy: bool,
}

// A panel: its tags (their colours top it), words, name (None: "Not signed in"), the account
// whose charts it shows, else the figures for bars, and its controls (two: side by side).
pub(super) struct SidePanel<'a> {
    pub(super) tags: &'a [(&'static str, u32)],
    pub(super) sub: &'static str,
    pub(super) email: Option<String>,
    pub(super) charts: Option<(&'a Acct, &'a AcctUse)>,
    pub(super) bars: Option<&'a AcctUse>,
    pub(super) ctls: &'a [Ctl],
}

// Draws the panel from `y` between l and r, `h` tall (None: as its content); returns its
// bottom. .side: 1px border, 3px top, radius 14, padding 14px 16px.
pub(super) fn panel(f: &mut Frame, m: &DashModel, ui: &UiState, s: &SidePanel, l: i32, r: i32, y: i32, h: Option<i32>) -> i32 {
    let (il, ir, top) = (l + f.px(17), r - f.px(17), y + f.px(17));
    let pad_b = f.px(15);
    if f.dry {
        return h.map_or_else(|| inside(f, m, ui, s, il, ir, top) + pad_b, |h| y + h);
    }
    let b = h.map_or_else(|| f.measure(|f| inside(f, m, ui, s, il, ir, top)) + pad_b, |h| y + h);
    let c0 = s.tags.first().map_or(CODE_C, |t| t.1);
    let c1 = s.tags.last().map_or(c0, |t| t.1);
    topped(f, Rect::new(l, y, r, b), f.px(14), (c0, c1), NEST_BG, NEST_LINE);
    if f.shown(y, b) {
        inside(f, m, ui, s, il, ir, top);
    }
    b
}

fn inside(f: &mut Frame, m: &DashModel, ui: &UiState, s: &SidePanel, l: i32, r: i32, y: i32) -> i32 {
    let y = head(f, s, l, r, y);
    let y = email_line(f, s.email.as_deref(), l, r, y + f.px(10));
    let now = ui.now;
    let y = match (s.charts, s.bars) {
        (Some((a, u)), _) => panes(f, m, a, u, l, r, y, now),
        (None, Some(u)) => usage_bars(f, u, l, r, y, now),
        _ => y,
    };
    match s.ctls {
        [one] => control(f, one, l, r, y),
        [a, b] if !narrow(f) => {
            let gap = f.px(14);
            let mid = l + (r - l - gap) / 2;
            control(f, a, l, mid, y).max(control(f, b, mid + gap, r, y))
        }
        many => many.iter().fold(y, |y, c| control(f, c, l, r, y)),
    }
}

// .side-head (flex-wrap, gap 10px): the tags, then the muted words.
fn head(f: &mut Frame, s: &SidePanel, l: i32, r: i32, y: i32) -> i32 {
    let mut sz = [(0, 0); 3];
    for (i, t) in s.tags.iter().take(2).enumerate() {
        sz[i] = tag_size(f, t.0, t.1, false);
    }
    let n = s.tags.len().min(2);
    sz[n] = (txt_w(f, s.sub, NOTE).min(r - l), lh(f, NOTE));
    let mut at = [(0, 0); 3];
    let b = wrap_row(&sz[..=n], &mut at[..=n], l, r, y, (f.px(10), f.px(10)), n + 1);
    if f.shown(y, b) {
        for (i, t) in s.tags.iter().take(2).enumerate() {
            tag(f, at[i].0, at[i].1, t.0, t.1, false);
        }
        let fit = f.fitted(s.sub, NOTE, sz[n].0);
        txt(f, at[n].0, at[n].1, &fit, NOTE, MUTE);
    }
    b
}

// div.email: the green dot and the name (bold), or "Not signed in".
fn email_line(f: &mut Frame, email: Option<&str>, l: i32, r: i32, y: i32) -> i32 {
    let h = lh(f, BODY_B);
    if f.shown(y, y + h) {
        match email {
            Some(e) => {
                dot8(f, l, y + h / 2, OK);
                let x = l + f.px(14);
                let fit = f.fitted(e, BODY_B, r - x);
                txt(f, x, y, &fit, BODY_B, INK);
            }
            None => {
                txt(f, l, y + (h - lh(f, NOTE)) / 2, say::NOT_SIGNED_IN, NOTE, MUTE);
            }
        }
    }
    y + h
}

// .ctl (8px down): the note, then .side-switch (10px down; gap 8px): [tag] select Switch.
fn control(f: &mut Frame, c: &Ctl, l: i32, r: i32, y: i32) -> i32 {
    let y = y + f.px(8);
    let spans = [Span::Text(c.note.0.clone(), NOTE, MUTE)];
    let b = f.flow(l, y, r - l, &spans, 1.45);
    if !f.dry && f.shown(y, b) {
        let w = txt_w(f, &c.note.0, NOTE).min(r - l);
        f.hit(Rect::new(l, y, l + w, b), Target::None, Some(c.note.1.clone()));
    }
    let Some(first) = &c.first else { return b };
    let y = b + f.px(10);
    let st = BtnStyle::PLAIN;
    let (bw, bh) = btn_size(f, say::SWITCH, &st);
    let sh = select_h(f, BTN, 6);
    let tz = c.tag.map_or((0, 0), |t| tag_size(f, t.0, t.1, true));
    let row = bh.max(sh).max(tz.1);
    let mut x = l;
    if let Some(t) = c.tag {
        tag(f, x, y + (row - tz.1) / 2, t.0, t.1, true);
        x += tz.0 + f.px(4 + 8);
    }
    let sel = Rect::new(x, y + (row - sh) / 2, (r - bw - f.px(8)).max(x), y + (row + sh) / 2);
    let to = Target::Menu(c.menu);
    select_box(f, sel, first, to.clone(), c.busy);
    let (st, t) = if c.busy { (st.dim(), Target::None) } else { (st, to) };
    f.button(r - bw, y + (row - bh) / 2, say::SWITCH, &st, t, None);
    y + row
}
