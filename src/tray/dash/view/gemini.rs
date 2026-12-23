// The "Claude Code on Gemini" card (index.html #gemCard, style.css .gem-*, gemini.js
// renderGemini/gemReady): without a key, "+ Add Gemini account (free)" (its guide opens in
// the browser); with one, Use this, the free note, Advanced (model, quick model, the
// command to copy) and Remove. The page's "All set!" line comes only after its own dialog.

use super::*;

// .gem-add: primary, padding 10px 20px, 15px bold.
const ADD_BTN: BtnStyle = BtnStyle { font: BODY_B, pad: (20, 10), ..BtnStyle::PRIMARY };
// <code> in .gem-adv (14px, monospace) on #262628.
const CODE_FONT: Font = Font { tenths: 140, bold: false, face: Face::Mono };
const CODE_BG: u32 = rgb(0x26, 0x26, 0x28);

pub(super) fn part(f: &mut Frame, m: &DashModel, ui: &UiState, y: i32) -> i32 {
    section(f, y, false, |f, l, r, y| {
        let y = head(f, m, l, r, y);
        match &m.gemini {
            Some(g) => ready(f, ui, g, l, r, y),
            None => y,
        }
    })
}

// .head (flex-wrap, space-between, gap 16): the h2 and its note; the Add button beside them
// (align-self: center) when both fit on one line, else under them.
fn head(f: &mut Frame, m: &DashModel, l: i32, r: i32, y: i32) -> i32 {
    let sub = [Span::Text(say::GEM_SUB.into(), NOTE, MUTE)];
    let tw = spans_w(f, &sub) + f.px(2);
    let add = m.gemini.is_none();
    let (bw, bh) = if add { btn_size(f, say::GEM_ADD, &ADD_BTN) } else { (0, 0) };
    let side = add && tw + f.px(16) + bw <= r - l;
    let hb = f.heading(l, y, say::GEM_TITLE);
    let lb = f.flow(l, hb + f.px(6), tw.min(r - l), &sub, 1.45);
    if !add {
        return lb;
    }
    let t = Target::Link(say::GEMINI_GUIDE_PATH.into());
    if side {
        let by = y + (lb - y - bh) / 2;
        f.button(r - bw, by, say::GEM_ADD, &ADD_BTN, t, None);
        lb.max(by + bh)
    } else {
        let by = lb + f.px(16);
        f.button(l, by, say::GEM_ADD, &ADD_BTN, t, None).b
    }
}

// .gem-ready (margin-top 14; its p's 8px margins): the ready line, Use this, the note,
// Advanced, Remove.
fn ready(f: &mut Frame, ui: &UiState, g: &Gemini, l: i32, r: i32, y: i32) -> i32 {
    let free = gem_all_free(g);
    let y = y + f.px(14);
    // p: the green dot (8px, 6px right of it), then the words.
    let h = lh(f, BODY);
    dot8(f, l, y + h / 2, OK);
    txt(f, l + f.px(14), y, if free { say::GEM_READY_FREE } else { say::GEM_READY }, BODY, INK);
    let y = y + h + f.px(8);
    let st = BtnStyle::PLAIN;
    let pr = BtnStyle::PRIMARY;
    let y = act_btn(f, l, y, say::USE_THIS, &pr, DashAct::GeminiOpen, ui, false, None).b + f.px(8);
    let (s, c) = if free { (say::GEM_FREE_NOTE, MUTE) } else { (say::GEM_COST_NOTE, WARN) };
    let y = f.flow(l, y, r - l, &[Span::Text(s.into(), NOTE, c)], 1.45);
    // details.gem-adv: margin 10px 0 12px, muted 14px; open, its summary 8px above the rest.
    let open = ui.is_open("gemAdv");
    let y = fold(f, l, y + f.px(10), say::ADVANCED, BTN, MUTE, "gemAdv", open);
    let y = if open { advanced(f, ui, g, l, r, y + f.px(8)) } else { y + f.px(12) };
    act_btn(f, l, y, say::REMOVE, &st, DashAct::GeminiRemove, ui, false, None).b
}

// The open Advanced: "Model [select]" (gap 6px 8px), "Quick tasks use: X" (6px down), then
// p (14px margins, gap 8): "Or type", `cgemini`, "in a new terminal", Copy.
fn advanced(f: &mut Frame, ui: &UiState, g: &Gemini, l: i32, r: i32, y: i32) -> i32 {
    let shown = if gem_free(&g.model) { g.model.clone() } else { format!("{}{}", g.model, say::MAY_COST) };
    // select: its text, padding 5px 8px, the arrow; at most the row's width.
    let sel_w = (txt_w(f, &shown, BTN) + f.px(2 * 8 + 2 + 22)).min(r - l);
    let sel_h = select_h(f, BTN, 5);
    let sz = [(txt_w(f, say::MODEL, BTN), lh(f, BTN)), (sel_w, sel_h)];
    let mut at = [(0, 0); 2];
    let mut y = wrap_row(&sz, &mut at, l, r, y, (f.px(8), f.px(6)), 2);
    txt(f, at[0].0, at[0].1, say::MODEL, BTN, MUTE);
    select_box(f, Rect::xywh(at[1].0, at[1].1, sel_w, sel_h), &shown, Target::Menu(MenuKind::GeminiModel), false);
    if let Some(fast) = g.fast_model.as_deref().filter(|s| !s.is_empty()) {
        let s = [Span::Text(format!("{}{fast}", say::QUICK_TASKS), NOTE, MUTE)];
        y = f.flow(l, y + f.px(6), r - l, &s, 1.45);
    }
    // The p's 14px margins; the bottom one outweighs the details' 12px.
    let y = y + f.px(14);
    let cmd = gem_command(g);
    let st = BtnStyle::PLAIN;
    let copy = settings_adv::copy_label(ui, cmd);
    let (a, b) = (say::OR_TYPE.0.trim_end(), say::OR_TYPE.1.trim_start());
    let code = (txt_w(f, cmd, CODE_FONT) + f.px(12), lh(f, CODE_FONT) + f.px(2));
    let sz = [(txt_w(f, a, BTN), lh(f, BTN)), code, (txt_w(f, b, BTN), lh(f, BTN)), btn_size(f, copy, &st)];
    let mut at = [(0, 0); 4];
    let bottom = wrap_row(&sz, &mut at, l, r, y, (f.px(8), f.px(8)), 4);
    if f.shown(y, bottom) {
        txt(f, at[0].0, at[0].1, a, BTN, MUTE);
        let cr = Rect::xywh(at[1].0, at[1].1, code.0, code.1);
        f.round(cr, f.px(6), Some(CODE_BG), None);
        txt(f, cr.l + f.px(6), cr.t + f.px(1), cmd, CODE_FONT, INK);
        txt(f, at[2].0, at[2].1, b, BTN, MUTE);
    }
    f.button(at[3].0, at[3].1, copy, &st, Target::Copy(cmd.into()), None);
    bottom + f.px(14)
}
