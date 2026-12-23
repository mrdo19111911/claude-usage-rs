// The Settings card's "Advanced" fold (index.html details#advanced; settings.js, usage_log.js,
// main.js #refresh #import): Check all now, Look for a newly signed-in account, the Usage
// log row, the how-it-works note, recent events and the technical details for support.

use super::*;
use settings::{adv_head, rule};

// .upd's <b> (14px bold).
const BOLD14: Font = Font::ui(140, true);
// #diag: <pre class="note" style="font-size:12.5px">, monospace.
const PRE: Font = Font { tenths: 125, bold: false, face: Face::Mono };

pub(super) fn rest(f: &mut Frame, m: &DashModel, ui: &UiState, l: i32, r: i32, y: i32) -> i32 {
    let (y, open) = adv_head(f, ui, l, r, y, say::ADVANCED, "advanced");
    if !open {
        return y;
    }
    let y = buttons(f, m, ui, l, r, y + f.px(12));
    let y = log_row(f, m, l, r, y);
    // p.note: its 13.5px margins (the buttons' 4px collapses into the top one).
    let y = note(f, l, r, y + f.pxf(13.5).round() as i32) + f.pxf(13.5).round() as i32;
    let (y, any) = events(f, m, l, r, y);
    // details (margin-top 12) after the list; with none, the empty list's margins collapse.
    let y = y + if any { f.px(12) } else { 0 };
    details(f, m, ui, l, r, y)
}

// .adv-btns (gap 8px, wrapping): both ask for a check of all accounts (/api/refresh); the
// second is not shown in the demo.
fn buttons(f: &mut Frame, m: &DashModel, ui: &UiState, l: i32, r: i32, y: i32) -> i32 {
    let st = BtnStyle::PLAIN;
    let labels = [say::CHECK_ALL, say::LOOK_NEW];
    let n = if m.demo { 1 } else { 2 };
    let h = btn_h(f, &st);
    let mut sz = [(0, h); 2];
    for (k, s) in labels.iter().take(n).enumerate() {
        sz[k].0 = f.btn_w(s, &st);
    }
    let mut at = [(0, 0); 2];
    let b = wrap_row(&sz[..n], &mut at[..n], l, r, y, (f.px(8), f.px(8)), n);
    if f.shown(y, b) {
        for k in 0..n {
            act_btn(f, at[k].0, at[k].1, labels[k], &st, DashAct::Refresh, ui, false, None);
        }
    }
    b
}

// #logRow (.upd look): "Usage log · 1,234 records since 28 Oct", Export when there are
// records. Not there without a log, nor in the demo.
fn log_row(f: &mut Frame, m: &DashModel, l: i32, r: i32, y: i32) -> i32 {
    let Some(line) = log_line(m) else { return y };
    let y = y + f.px(14);
    rule(f, l, r, y);
    let y = y + f.px(13);
    let head: [(&str, Font, u32); 3] = [(say::USAGE_LOG, BOLD14, INK), (" ", BTN, INK), (&line, NOTE, MUTE)];
    let export = m.usage_log.as_ref().is_some_and(|u| u.lines > 0);
    let st = BtnStyle::PLAIN;
    let sz = [(parts_w(f, &head).min(r - l), lh(f, BTN)), (f.btn_w(say::EXPORT, &st), btn_h(f, &st))];
    let n = if export { 2 } else { 1 };
    let mut at = [(0, 0); 2];
    let b = wrap_row(&sz[..n], &mut at[..n], l, r, y, (f.px(16), f.px(8)), n);
    if f.shown(y, b) {
        parts(f, at[0].0, at[0].1, &head);
        if export {
            f.button(at[1].0, at[1].1, say::EXPORT, &st, Target::Link(say::LOG_EXPORT_PATH.into()), None);
        }
    }
    b
}

// The how-it-works note: "+ Add account" in bold, then a line break.
fn note(f: &mut Frame, l: i32, r: i32, y: i32) -> i32 {
    let spans = [
        Span::Text(say::ADV_NOTE[0].into(), NOTE, MUTE),
        Span::Text(say::ADV_NOTE_BOLD.into(), NOTE_B, MUTE),
        Span::Text(say::ADV_NOTE[1].into(), NOTE, MUTE),
        Span::Break,
        Span::Text(say::ADV_NOTE[2].into(), NOTE, MUTE),
    ];
    let b = f.measure(|f| f.flow(l, y, r - l, &spans, 1.45));
    if f.shown(y, b) {
        f.flow(l, y, r - l, &spans, 1.45);
    }
    b
}

// ul.events: "14:05 — Switched …" each with a disc, 18px in. Returns the bottom and whether
// there were any.
fn events(f: &mut Frame, m: &DashModel, l: i32, r: i32, y: i32) -> (i32, bool) {
    let x = l + f.px(18);
    let mut y = y;
    for e in &m.events {
        let spans = [Span::Text(event_line(e), NOTE, MUTE)];
        let b = f.measure(|f| f.flow(x, y, r - x, &spans, 1.45));
        if f.shown(y, b) {
            txt(f, l + f.px(6), y, "•", NOTE, MUTE);
            f.flow(x, y, r - x, &spans, 1.45);
        }
        y = b;
    }
    (y, !m.events.is_empty())
}

// "Technical details for support": folded; open, the text (pre-wrap) and a Copy button
// (the window's own; the page leaves copying to the mouse).
fn details(f: &mut Frame, m: &DashModel, ui: &UiState, l: i32, r: i32, y: i32) -> i32 {
    let open = ui.is_open("diag");
    let y = fold(f, l, y, say::DIAG_TITLE, NOTE, MUTE, "diag", open);
    if !open {
        return y;
    }
    let text = diag(m);
    // pre-wrap keeps a line's leading spaces ("  error: -"): as a gap, which flow keeps.
    let space = f.text_w(" ", PRE) as f32 / f.s;
    let mut spans = Vec::new();
    for (k, line) in text.split('\n').enumerate() {
        if k > 0 {
            spans.push(Span::Break);
        }
        let body = line.trim_start_matches(' ');
        let lead = line.len() - body.len();
        if lead > 0 {
            spans.push(Span::Gap((lead as f32 * space).round() as i32));
        }
        if !body.is_empty() {
            spans.push(Span::Text(body.into(), PRE, MUTE));
        }
    }
    // <pre>'s 1em margins (12.5px).
    let gap = f.pxf(12.5).round() as i32;
    let y = f.flow(l, y + gap, r - l, &spans, 1.45) + f.px(8);
    let label = copy_label(ui, &text);
    let b = f.button(l, y, label, &BtnStyle::PLAIN, Target::Copy(text), None);
    b.b + gap
}

// A Copy button's words: "Copied" for a while after its text was copied (ui.copied).
pub(super) fn copy_label(ui: &UiState, text: &str) -> &'static str {
    match &ui.copied {
        Some((t, until)) if t == text && *until > ui.now => say::COPIED,
        _ => say::COPY,
    }
}

#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;
