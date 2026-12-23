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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn states_come_faster_while_an_update_runs() {
        let mut m = super::super::super::super::samples::get("both");
        assert_eq!(state_every(None), 10_000);
        assert_eq!(state_every(Some(&m)), 10_000);
        for st in ["checking", "downloading", "installing"] {
            m.update.status = st.into();
            assert_eq!(state_every(Some(&m)), 2_000, "{st}");
        }
        m.update.status = "available".into();
        assert_eq!(state_every(Some(&m)), 10_000);
    }

    #[test]
    fn a_failed_copy_says_what_to_do() {
        let m = super::super::super::super::samples::get("update");
        let cmd = gem_command(m.gemini.as_ref().unwrap()).to_string();
        assert_eq!(copy_failed_text(Some(&m), &cmd), format!("Copy did not work: type {cmd}"));
        assert_eq!(copy_failed_text(Some(&m), "SCAS 1.8.1\nline two"), say::COPY_DIAG_FAILED);
        assert_eq!(copy_failed_text(None, "cgemini"), say::COPY_DIAG_FAILED);
        note_settings_top(Some(1234));
        assert_eq!(settings_top(), Some(1234));
        note_settings_top(None);
        assert_eq!(settings_top(), None);
    }
}
