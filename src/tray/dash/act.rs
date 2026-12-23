// What a click in the dashboard window does (docs/specs/dashboard-window.md, "Drawn by the
// app"): a request the page would make (DashAct; model/acts.rs turns it into the request,
// its confirm question and its menus), or something in the window itself (Target).
// A frozen interface: change it only together with ui, view and win.

use super::CallFn;
use serde_json::Value;
use std::sync::OnceLock;

// The app's request handler (tray_hooks.rs), handed over once at start (main.rs).
static CALL: OnceLock<CallFn> = OnceLock::new();

pub fn set_call(f: CallFn) {
    let _ = CALL.set(f);
}

// A request as the page makes it (method, path, JSON body): the answer's body, or its error
// in words. Blocking: off the tray thread.
pub(crate) fn call(method: &str, path: &str, body: &Value) -> Result<String, String> {
    match CALL.get() {
        Some(c) => c(method, path, body),
        None => Err("The app is still starting. Try again in a moment.".into()),
    }
}

// The page's requests, one per button (main.js, gemini.js, update.js).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum DashAct {
    // Claude Code: switch to this account (its id).
    Activate(String),
    // "Check now" on a card.
    Check(String),
    // "allow auto-switch" for Claude Code.
    Toggle(String, bool),
    // A card's ✕: its Claude Code login (id) and its saved Desktop sign-in (uuid), each where
    // not in use.
    Remove { cli: Option<String>, desk: Option<String> },
    // Sign in a Claude Code account in the browser ("" any); the answer holds the page's URL.
    SignIn(String),
    // Claude Desktop: restart on this saved sign-in (uuid).
    DeskSwitch(String),
    // Claude Desktop: restart signed out to sign in with this email ("" any).
    DeskAdd(String),
    // "allow auto-switch" for Claude Desktop.
    DeskAuto(String, bool),
    // Name a Claude Desktop account ("" back to the automatic name).
    DeskName(String, String),
    // POST /api/settings: these settings changed (an object of only those keys). The rest of
    // their group is filled in when it is sent (model/outbox.rs), as the page builds the body
    // from its inputs then.
    Settings(Value),
    // A checkbox clicked: its setting turned the other way from what it shows at the click
    // (Outbox::resolve makes it a Settings change then; a frame may not have come between
    // two clicks).
    Flip(&'static str),
    // "Check all now", "Look for a newly signed-in account".
    Refresh,
    Exit,
    UpdateCheck,
    UpdateInstall,
    GeminiOpen,
    GeminiModel(String),
    GeminiRemove,
}

// What a clickable spot does.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Target {
    // A request, after its confirm question if it has one (win runs it off the tray thread).
    Act(DashAct),
    // Folds or unfolds UiState.open's key.
    Toggle(String),
    // A menu under the spot (acts::menu); picking an item runs its request.
    Menu(MenuKind),
    // Opens this address in the browser (Help, What's new, a sign-in page, the Gemini guide).
    Link(String),
    // Puts this text on the clipboard; its button says "Copied" for 1.5 s.
    Copy(String),
    // Starts typing a new name for this Claude Desktop account (uuid) in place.
    Rename(String),
    // Nothing but its tooltip.
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MenuKind {
    // "In use now": the other accounts Claude Code can switch to.
    SwitchCli,
    // "In use now": the other accounts Claude Desktop can switch to (or sign in to).
    SwitchDesk,
    // The Gemini card's model.
    GeminiModel,
}

// An input box: a setting's number (its JSON key, as /api/settings takes it), or a Claude
// Desktop account's new name (its uuid).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum FieldId {
    Setting(&'static str),
    Rename(String),
}
