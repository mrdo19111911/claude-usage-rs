// The dashboard page, drawn (index.html and its js): the top bar, this computer's load (not
// on the page: machine-load.md), "In use now", the account
// cards, the Gemini card, Settings; or only "App stopped". Every part is a function
// fn(&mut Frame, &DashModel, &UiState, y) -> y, as tray/sections.rs. Sizes are style.css's
// (CSS px, scaled by f.px); colours the solid ones (glass.css's blur and glow left out).

use super::*;
use std::cell::Cell;

mod accounts;
mod badge;
mod bars;
mod card;
mod controls;
mod gemini;
mod kit;
mod load;
mod login_box;
mod panes;
mod settings;
mod settings_adv;
mod side_panel;
mod sides;
mod stopped;
mod table;
mod top;
use badge::*;
use bars::*;
use card::*;
use controls::*;
use kit::*;
pub(crate) use load::load_at;
use login_box::*;
use panes::*;
use side_panel::*;
use table::*;

thread_local! {
    // The top bar's height as last laid out by page() (device px; 0: no bar), for bar_h.
    static TOP_BAR_H: Cell<i32> = const { Cell::new(0) };
}

// Draws the whole page (only what is on screen is painted) and returns its height. The top
// bar is drawn last at the scroll's top, so it stays put and its spots win.
pub(crate) fn page(f: &mut Frame, m: &DashModel, ui: &UiState) -> i32 {
    f.fill(Rect::new(0, f.top, f.w, f.top + f.view_h), PAGE);
    // main's padding: 20px on top, 48px under the last card (whose 22px margin is in y).
    let top = f.px(20);
    if ui.stopped {
        TOP_BAR_H.with(|c| c.set(0));
        load::forget();
        return stopped::card(f, m, ui, top) + f.px(48);
    }
    let h = f.measure(|f| top::bar(f, m, ui, 0));
    TOP_BAR_H.with(|c| c.set(h));
    let y = load::card(f, &ui.load, top + h + f.px(18));
    let y = sides::part(f, m, ui, y);
    let y = accounts::part(f, m, ui, y);
    let mut y = gemini::part(f, m, ui, y);
    if ui.is_open("settings") {
        y = settings::part(f, m, ui, y);
    }
    top::bar(f, m, ui, bar_top(f));
    y + f.px(48)
}

// Sticky (glass.css .topbar top: 10px): at its place, 20px down, until scrolled past it.
fn bar_top(f: &Frame) -> i32 {
    f.px(20).max(f.top + f.px(10))
}

// The top bar's bottom below the window's top (device px), at scale `s` and scroll `top`, as
// the last page() drew it: input boxes above this are hidden under the bar, and a page scroll
// leaves it out. 0 without a bar (App stopped).
pub(crate) fn bar_h(s: f32, top: i32) -> i32 {
    let px = |css: f32| (css * s).round() as i32;
    match TOP_BAR_H.with(Cell::get) {
        0 => 0,
        h => px(20.0).max(top + px(10.0)) - top + h,
    }
}
