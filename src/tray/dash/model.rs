// The dashboard window's model (docs/specs/dashboard-window.md, "Drawn by the app"): the
// state JSON as read (data.rs), the page's formats and wording (fmt.rs, status.rs), what
// each button asks for (acts.rs), each part's words and choices (parts.rs, say.rs).
// Pure: nothing here draws or calls Win32 windows.

// Not `use super::*`: the tray's own ago/clock/... would clash with fmt's.
use super::act::*;
use super::types::*;

mod acts;
mod data;
mod fmt;
mod parts;
// The page's fixed English words, by name: say::EXIT, say::NO_ACCOUNTS, ...
pub(crate) mod say;
mod status;
pub(crate) use acts::*;
pub(crate) use data::*;
pub(crate) use fmt::*;
// The view takes what it needs from here; the rest stays offered.
#[allow(unused_imports)]
pub(crate) use parts::*;
pub(crate) use status::*;

#[cfg(test)]
mod clash_tests;
