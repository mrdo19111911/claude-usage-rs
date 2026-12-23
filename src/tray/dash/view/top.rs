// The top bar (index.html header.topbar, glass.css .topbar, update.js #updPill): the app's
// name and version, Help, "⚙ Settings" (folds the Settings card), and "Update to X" when a
// newer version is ready. Sticky: page() draws it last at the scroll's top.

use super::*;

// .upd-pill: 13px, 600, padding 3px 12px, a 1.5px border.
const PILL: BtnStyle = BtnStyle { bg: None, border: Some(OK), fg: OK, font: Font::ui(130, true), pad: (12, 3), radius: 999, hover_bg: None };

// Draws the bar with its top at `y`; returns its bottom.
pub(super) fn bar(f: &mut Frame, m: &DashModel, ui: &UiState, y: i32) -> i32 {
    let (l, r) = page_lr(f);
    let (il, ir) = (l + f.px(17), r - f.px(17));
    let pill = upd_offer(m).map(|v| format!("{}{v}", say::UPDATE_TO));
    let help = [Span::Link(say::HELP.into(), BODY, BLUE, Target::Link(say::HELP_PATH.into()))];
    let st = BtnStyle::PLAIN;
    let mut sz = [
        (txt_w(f, say::APP, BODY_B), lh(f, BODY_B)),
        (txt_w(f, &m.version, NOTE), lh(f, NOTE)),
        (spans_w(f, &help), lh(f, BODY)),
        (f.btn_w(say::SETTINGS_BTN, &st), f.btn_h(&st)),
        (0, 0),
    ];
    let n = if let Some(p) = &pill {
        sz[4] = (f.btn_w(p, &PILL), f.btn_h(&PILL));
        5
    } else {
        4
    };
    let mut at = [(0, 0); 5];
    // padding 10px 16px inside a 1px border; gap 4px 10px; the gear and the pill right.
    let b = wrap_row(&sz[..n], &mut at[..n], il, ir, y + f.px(11), (f.px(10), f.px(4)), 3) + f.px(11);
    let rect = Rect::new(l, y, r, b);
    if f.shown(rect.t, rect.b) {
        f.round(rect, f.px(16), Some(CARD), Some(LINE));
    }
    // The bar hides what scrolls under it: this cover beats those spots, its own beat it.
    f.hit(rect, Target::None, None);
    txt(f, at[0].0, at[0].1, say::APP, BODY_B, INK);
    txt(f, at[1].0, at[1].1, &m.version, NOTE, MUTE);
    f.flow(at[2].0, at[2].1, sz[2].0 + f.px(4), &help, 1.45);
    // glass.css .gear[aria-expanded="true"]: a blue border while Settings is open.
    let gear = if ui.is_open("settings") { BtnStyle { border: Some(BLUE), ..st } } else { st };
    f.button(at[3].0, at[3].1, say::SETTINGS_BTN, &gear, Target::Toggle("settings".into()), None);
    if let Some(p) = &pill {
        // Where the app cannot install, the pill opens the release page (update.js).
        let tip = (!m.can_install_updates).then_some(say::UPDATE_PAGE_TIP);
        fill_btn(f, at[4].0, at[4].1, p, &PILL, OK, upd_click(m), tip);
    }
    b
}
