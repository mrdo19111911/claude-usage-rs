// The dashboard window's shared types (docs/specs/dashboard-window.md, "Drawn by the app"):
// geometry, colours, fonts, styled text, the clickable spots and the window's own state.
// A frozen interface: ui, chart, view and win all speak it; change it only together.

use super::*;
use std::collections::HashSet;

// A rectangle in pixels, right and bottom excluded.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Rect {
    pub(crate) l: i32,
    pub(crate) t: i32,
    pub(crate) r: i32,
    pub(crate) b: i32,
}

impl Rect {
    pub(crate) const fn new(l: i32, t: i32, r: i32, b: i32) -> Rect {
        Rect { l, t, r, b }
    }
    pub(crate) const fn xywh(x: i32, y: i32, w: i32, h: i32) -> Rect {
        Rect { l: x, t: y, r: x + w, b: y + h }
    }
    pub(crate) const fn w(&self) -> i32 {
        self.r - self.l
    }
    pub(crate) const fn h(&self) -> i32 {
        self.b - self.t
    }
    pub(crate) const fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.l && x < self.r && y >= self.t && y < self.b
    }
    // Smaller by `d` on every side (larger when negative).
    pub(crate) const fn inset(&self, d: i32) -> Rect {
        Rect { l: self.l + d, t: self.t + d, r: self.r - d, b: self.b - d }
    }
}

// ---------- Colours (GDI COLORREFs, from style.css and glass.css's solid look) ----------

pub(crate) const PAGE: u32 = rgb(0x06, 0x06, 0x07);
pub(crate) const CARD: u32 = rgb(0x10, 0x12, 0x15);
pub(crate) const LINE: u32 = rgb(0x2c, 0x2c, 0x2e);
pub(crate) const GRID: u32 = rgb(0x2a, 0x2a, 0x2c);
pub(crate) const INK: u32 = rgb(0xec, 0xec, 0xec);
pub(crate) const MUTE: u32 = rgb(0x9a, 0x9a, 0x9e);
pub(crate) const DIM: u32 = rgb(0x6c, 0x6c, 0x70);
pub(crate) const BLUE: u32 = rgb(0x4c, 0x8d, 0xf6);
pub(crate) const OK: u32 = rgb(0x3f, 0xb3, 0x4f);
pub(crate) const WARN: u32 = rgb(0xf2, 0xb6, 0x32);
pub(crate) const BAD: u32 = rgb(0xe5, 0x48, 0x4d);
pub(crate) const BAR_TRACK: u32 = rgb(0x24, 0x30, 0x2a);
pub(crate) const BTN_BG: u32 = rgb(0x2a, 0x2a, 0x2d);
pub(crate) const BTN_HOVER: u32 = rgb(0x33, 0x33, 0x37);
pub(crate) const INPUT_BG: u32 = rgb(0x22, 0x22, 0x22);
pub(crate) const TIP_BG: u32 = rgb(0x0d, 0x0d, 0x0e);
// The two logins' colours, and the chart's two series.
pub(crate) const CODE_C: u32 = rgb(0x2b, 0xb5, 0xa8);
pub(crate) const DESK_C: u32 = rgb(0xa3, 0x7c, 0xf0);
pub(crate) const FIVE_C: u32 = rgb(0x39, 0x87, 0xe5);
pub(crate) const WEEK_C: u32 = rgb(0xd9, 0x59, 0x26);

// The bar and figure colour of a use `u` %: green, amber from 70, red from 97 (base.js color).
pub(crate) fn tone(u: i64) -> u32 {
    if u >= 97 { BAD } else if u >= 70 { WARN } else { OK }
}

// ---------- Fonts ----------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Face {
    // Segoe UI: all text.
    Ui,
    // Segoe UI Symbol: ⛔ ⏳ ⚠ ⚙ ✎ ✕ ✓ ◕ ▲ ○ (Segoe UI lacks some).
    Sym,
    // Consolas: `cgemini`, the technical details.
    Mono,
}

// A font by its CSS size in tenths of a px (150 = 15px), weight and face; the window scales
// it by its DPI.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Font {
    pub(crate) tenths: u16,
    pub(crate) bold: bool,
    pub(crate) face: Face,
}

impl Font {
    pub(crate) const fn ui(tenths: u16, bold: bool) -> Font {
        Font { tenths, bold, face: Face::Ui }
    }
}

// body 15px; .btn and settings 14px; .note/.meta 13.5px; .tip 12.5px; chart text 12px.
pub(crate) const BODY: Font = Font::ui(150, false);
pub(crate) const BODY_B: Font = Font::ui(150, true);
pub(crate) const BTN: Font = Font::ui(140, false);
pub(crate) const NOTE: Font = Font::ui(135, false);
pub(crate) const NOTE_B: Font = Font::ui(135, true);
pub(crate) const TIP: Font = Font::ui(125, false);
pub(crate) const AXIS: Font = Font::ui(120, false);
pub(crate) const SYM: Font = Font { tenths: 140, bold: false, face: Face::Sym };
pub(crate) const MONO: Font = Font { tenths: 130, bold: false, face: Face::Mono };

// ---------- Styled text (Frame::flow) ----------

// A piece of a paragraph. Text wraps at spaces; the rest never splits.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Span {
    Text(String, Font, u32),
    // Text that does something on a click (underlined while hovered).
    Link(String, Font, u32, Target),
    // An input box in the line: its id, its value, its width in CSS px.
    Field(FieldId, String, i32),
    // A checkbox in the line (a setting's label follows it).
    Check(bool, Target),
    // A small colour mark (the tooltip's series key, 10 x 3 CSS px).
    Swatch(u32),
    // Space, in CSS px.
    Gap(i32),
    Break,
}

// A line's look: solid, or dashes of `on` then `off` device px (round caps).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Stroke {
    Solid,
    Dash(f32, f32),
}

// ---------- What the pointer can do ----------

// A clickable spot of the last frame, in page pixels (not moved by the scroll).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Hit {
    pub(crate) r: Rect,
    pub(crate) t: Target,
    // Shown after the pointer rests 500 ms (the page's title="...").
    pub(crate) tip: Option<String>,
}

// An input box of the last frame: the window puts a real EDIT control there.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FieldSpot {
    pub(crate) id: FieldId,
    pub(crate) r: Rect,
    pub(crate) text: String,
}

// What the window keeps between frames that the state JSON does not hold.
#[derive(Default, Debug)]
pub(crate) struct UiState {
    // The app's clock now (DashModel::now_at): every "in 2h05m" and "2 min ago" uses it.
    pub(crate) now: i64,
    // What is unfolded, by key: "settings", "advPoll", "advanced", "diag", "gemAdv", "table"
    // (Table view instead of the charts), "err:<account id>" (an error's sentence).
    pub(crate) open: HashSet<String>,
    // Where the pointer is, in page pixels; None outside the window.
    pub(crate) mouse: Option<(i32, i32)>,
    // The pointer has rested 500 ms: the hovered spot's tooltip shows.
    pub(crate) tip: bool,
    // The request running now: its button shows it ("Checking…"), the others wait.
    pub(crate) busy: Option<DashAct>,
    // A Copy button just used: its text, and until when (app clock) it says "Copied".
    pub(crate) copied: Option<(String, i64)>,
    // The Claude Desktop account (uuid) whose name is being typed in place.
    pub(crate) renaming: Option<String>,
    // The sign-in page opened from here last (the summary's "Open it" link).
    pub(crate) login_url: Option<String>,
    // This computer's load (load.rs), read every 2 s.
    pub(crate) load: super::load::Load,
    // Exit done: only the "App stopped" card is left.
    pub(crate) stopped: bool,
}

impl UiState {
    pub(crate) fn is_open(&self, key: &str) -> bool {
        self.open.contains(key)
    }
}
