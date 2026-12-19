// The Settings card (index.html #settingsCard, settings.js, update.js renderUpdate): Exit,
// the auto-switch and check-schedule rows, "Advanced settings" (advPoll), the Updates row;
// the "Advanced" fold is in settings_adv.rs. Drawn even off screen (section's `always`),
// so its number boxes are always recorded for the window's EDIT controls. Its boxes and
// checkboxes show the settings with the changes sent and not yet seen back (Outbox::shown).

use super::*;

// .settings, .upd: 14px; <b> in it.
const BOLD14: Font = Font::ui(140, true);
// .err (an update error): red, 13px.
const ERR_FONT: Font = Font::ui(130, false);

pub(super) fn part(f: &mut Frame, m: &DashModel, ui: &UiState, y: i32) -> i32 {
    // Where ⚙ scrolls to (tidy.js scrollIntoView).
    note_settings_top(Some(y));
    let p = outbox().shown(m);
    section(f, y, true, |f, l, r, y| {
        let mut y = head(f, ui, l, r, y) + f.px(14);
        for (k, row) in SETTINGS_ROWS.iter().enumerate() {
            y = bits_row(f, &p, l, r, y + if k > 0 { f.px(10) } else { 0 }, row);
        }
        let (mut y, open) = adv_head(f, ui, l, r, y, say::ADVANCED_SETTINGS, "advPoll");
        if open {
            y = bits_row(f, &p, l, r, y + f.px(10), SETTINGS_ADV_ROW);
        }
        if !m.demo {
            y = updates(f, m, &p, ui, l, r, y);
        }
        settings_adv::rest(f, m, ui, l, r, y)
    })
}

// .head: the h2 left, Exit right, both from the top (align-items: flex-start).
fn head(f: &mut Frame, ui: &UiState, l: i32, r: i32, y: i32) -> i32 {
    let st = BtnStyle::PLAIN;
    let (w, h) = btn_size(f, say::EXIT, &st);
    let hb = f.heading(l, y, say::SETTINGS);
    act_btn(f, r - w, y, say::EXIT, &st, DashAct::Exit, ui, false, Some(say::EXIT_TIP));
    hb.max(y + h)
}

// One .settings row: its <label>s side by side, wrapped whole (kit::labels_row).
pub(super) fn bits_row(f: &mut Frame, p: &Prefs, l: i32, r: i32, y: i32, row: &[&[Bit]]) -> i32 {
    let labels: Vec<Vec<Span>> = row.iter().map(|bits| label_spans(p, bits)).collect();
    let refs: Vec<&[Span]> = labels.iter().map(Vec::as_slice).collect();
    labels_row(f, l, r, y, &refs)
}

// A label's pieces: muted 14px words, the note's 13.5px, a checkbox (then the page's space),
// a 70px number box.
fn label_spans(p: &Prefs, bits: &[Bit]) -> Vec<Span> {
    let mut v = Vec::with_capacity(bits.len() + 1);
    for b in bits {
        match *b {
            Bit::Text(s) => v.push(Span::Text(s.into(), BTN, MUTE)),
            Bit::Note(s) => v.push(Span::Text(s.into(), NOTE, MUTE)),
            Bit::Check(k) => v.extend([Span::Check(check_on(p, k), Target::Act(check_act(k))), Span::Gap(4)]),
            Bit::Field(k) => v.push(Span::Field(FieldId::Setting(k), field_text(p, k), 70)),
        }
    }
    v
}

// A 1px line across (border-top: 1px solid var(--line)).
pub(super) fn rule(f: &mut Frame, l: i32, r: i32, y: i32) {
    let t = (f.s as i32).max(1);
    if f.shown(y, y + t) {
        f.fill(Rect::new(l, y, r, y + t), LINE);
    }
}

// A <details class="adv"> (glass.css .adv): 16px down, a line, 12px, then its summary
// (14px bold, muted). Returns the summary's bottom and whether it is open.
pub(super) fn adv_head(f: &mut Frame, ui: &UiState, l: i32, r: i32, y: i32, s: &str, key: &str) -> (i32, bool) {
    let y = y + f.px(16);
    rule(f, l, r, y);
    let open = ui.is_open(key);
    (fold(f, l, y + f.px(13), s, BOLD14, MUTE, key, open), open)
}

// The Updates row (.upd: 14px down, a line, 12px; flex-wrap, gap 8px 16px): "Updates ·
// version X", the status (updText), Check for updates / Install X, and "Install updates
// automatically" where the app installs them.
fn updates(f: &mut Frame, m: &DashModel, p: &Prefs, ui: &UiState, l: i32, r: i32, y: i32) -> i32 {
    let y = y + f.px(14);
    rule(f, l, r, y);
    let y = y + f.px(13);
    let ver = format!("{}{}", say::VERSION_PRE, if m.version.is_empty() { "?" } else { &m.version });
    let head: [(&str, Font, u32); 3] = [(say::UPDATES, BOLD14, INK), (" ", BTN, INK), (&ver, NOTE, MUTE)];
    let status = upd_spans(m, ui.now);
    let auto = [Span::Check(check_on(p, "autoUpdate"), Target::Act(check_act("autoUpdate"))), Span::Gap(4), Span::Text(say::AUTO_UPDATE.into(), NOTE, MUTE)];
    let install = upd_offer(m).filter(|_| m.can_install_updates).map(|v| format!("Install {v}"));
    let (st, pr) = (BtnStyle::PLAIN, BtnStyle::PRIMARY);
    let cw = f.btn_w(say::CHECK_UPDATES, &st);
    let iw = install.as_deref().map_or(0, |s| f.px(8) + f.btn_w(s, &pr));
    let full = r - l;
    let sw = (spans_w(f, &status) + f.px(4)).min(full);
    let aw = (spans_w(f, &auto) + f.px(4)).min(full);
    let sz = [
        (parts_w(f, &head), lh(f, BTN)),
        (sw, f.measure(|f| f.flow(0, 0, sw, &status, 1.45))),
        (cw + iw, btn_h(f, &st)),
        (aw, f.measure(|f| f.flow(0, 0, aw, &auto, 1.45))),
    ];
    let n = if m.can_install_updates { 4 } else { 3 };
    let mut at = [(0, 0); 4];
    let b = wrap_row(&sz[..n], &mut at[..n], l, r, y, (f.px(16), f.px(8)), n);
    if f.shown(y, b) {
        parts(f, at[0].0, at[0].1, &head);
        f.flow(at[1].0, at[1].1, sw, &status, 1.45);
        act_btn(f, at[2].0, at[2].1, say::CHECK_UPDATES, &st, DashAct::UpdateCheck, ui, upd_busy(m), None);
        if let Some(s) = &install {
            act_btn(f, at[2].0 + cw + f.px(8), at[2].1, s, &pr, DashAct::UpdateInstall, ui, false, None);
        }
        if n == 4 {
            f.flow(at[3].0, at[3].1, aw, &auto, 1.45);
        }
    }
    b
}

// updText's pieces in the note's look: words, red errors, the "What's new" link.
fn upd_spans(m: &DashModel, now: i64) -> Vec<Span> {
    upd_line(m, now)
        .into_iter()
        .map(|b| match b {
            UpdBit::Text(s) => Span::Text(s, NOTE, MUTE),
            UpdBit::Err(s) => Span::Text(s, ERR_FONT, BAD),
            UpdBit::Link(s, url) => Span::Link(s.into(), NOTE, BLUE, Target::Link(url)),
        })
        .collect()
}
