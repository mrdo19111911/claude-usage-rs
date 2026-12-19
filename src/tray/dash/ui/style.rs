// The buttons' looks (style.css .btn, .btn.primary, .login .btn).

use super::*;

// A button's look; sizes in CSS px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BtnStyle {
    pub(crate) bg: Option<u32>,
    pub(crate) border: Option<u32>,
    pub(crate) fg: u32,
    pub(crate) font: Font,
    // (left and right, top and bottom).
    pub(crate) pad: (i32, i32),
    pub(crate) radius: i32,
    pub(crate) hover_bg: Option<u32>,
}

impl BtnStyle {
    // .btn
    pub(crate) const PLAIN: BtnStyle = BtnStyle { bg: Some(BTN_BG), border: Some(LINE), fg: INK, font: BTN, pad: (14, 7), radius: 10, hover_bg: Some(BTN_HOVER) };
    // .btn.primary
    pub(crate) const PRIMARY: BtnStyle = BtnStyle { bg: Some(BLUE), border: Some(BLUE), fg: rgb(0xff, 0xff, 0xff), ..BtnStyle::PLAIN };
    // A text link that acts (blue, no box).
    pub(crate) const LINK: BtnStyle = BtnStyle { bg: None, border: None, fg: BLUE, font: BTN, pad: (0, 0), radius: 0, hover_bg: None };
    // ✎ ✕ and the like: a symbol, muted, no box until hovered.
    pub(crate) const ICON: BtnStyle = BtnStyle { bg: None, border: None, fg: MUTE, font: SYM, pad: (4, 2), radius: 6, hover_bg: Some(BTN_BG) };

    // .login .btn: no fill, border and text in `c`, 12.5px, padding 2px 10px.
    pub(crate) const fn outline(c: u32) -> BtnStyle {
        BtnStyle { bg: None, border: Some(c), fg: c, font: TIP, pad: (10, 2), radius: 10, hover_bg: None }
    }
    // Greyed out (a request running, or nothing to do).
    pub(crate) const fn dim(self) -> BtnStyle {
        BtnStyle { fg: DIM, hover_bg: None, ..self }
    }
}
