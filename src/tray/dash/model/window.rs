// What the window takes from the model about itself: how often it asks for a new state, what
// a failed Copy says, and where the Settings card was last drawn (⚙ scrolls it into view).

use super::super::*;
use std::cell::Cell;

// The time between two states, ms: 2 s while an update is checked for, downloaded or
// installed (update.js fastPoll), else 10 s (main.js).
pub(crate) fn state_every(m: Option<&DashModel>) -> u32 {
    if m.is_some_and(upd_busy) {
        2_000
    } else {
        10_000
    }
}

// The box when the clipboard refused `text` (gemini.js): the command to type for the Gemini
// card's Copy, a plain sentence for Diagnostics' (too long to type).
pub(crate) fn copy_failed_text(m: Option<&DashModel>, text: &str) -> String {
    let command = m.and_then(|m| m.gemini.as_ref()).is_some_and(|g| gem_command(g) == text);
    if command {
        format!("{}{text}", say::COPY_FAILED)
    } else {
        say::COPY_DIAG_FAILED.into()
    }
}

thread_local! {
    // The Settings card's top (page y, device px) in the last frame that drew it.
    static SETTINGS_TOP: Cell<Option<i32>> = const { Cell::new(None) };
}

// None: not drawn since ⚙ opened it (where it was is no more to be trusted).
pub(crate) fn note_settings_top(y: Option<i32>) {
    SETTINGS_TOP.with(|c| c.set(y));
}

pub(crate) fn settings_top() -> Option<i32> {
    SETTINGS_TOP.with(Cell::get)
}
