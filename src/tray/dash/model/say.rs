// The page's fixed English words (index.html and src/web/js), word for word, by where they
// show. Words that depend on the state are functions in parts.rs and status.rs.

// ---------- Top bar (index.html .topbar) ----------
pub(crate) const APP: &str = "Smartlog Claude Auto Switch";
pub(crate) const HELP: &str = "Help";
pub(crate) const SETTINGS_BTN: &str = "⚙ Settings";
// The Update button's tooltip where the app cannot install (update.js).
pub(crate) const UPDATE_PAGE_TIP: &str = "Opens the release page to download it";
// "Update to 1.9.0" (the top bar), "Install 1.9.0" (Settings): before parts::upd_offer.
pub(crate) const UPDATE_TO: &str = "Update to ";
pub(crate) const INSTALL: &str = "Install ";
// Opened in the browser (docs/specs/dashboard-window.md), on the app's own address.
pub(crate) const HELP_PATH: &str = "/help.html";
pub(crate) const GEMINI_GUIDE_PATH: &str = "/#gemini";
pub(crate) const LOG_EXPORT_PATH: &str = "/api/usage-log/export";
pub(crate) const GEMINI_KEY_URL: &str = "https://aistudio.google.com/app/apikey";

// ---------- In use now (index.html, sides.js) ----------
pub(crate) const IN_USE_NOW: &str = "In use now";
pub(crate) const IN_USE_SUB: &str = "Claude Code and Claude Desktop sign in separately: switching one never changes the other.";
pub(crate) const CODE: &str = "Claude Code";
pub(crate) const DESK: &str = "Claude Desktop";
pub(crate) const CODE_SUB: &str = "Terminal and VS Code: one shared sign-in";
pub(crate) const DESK_SUB: &str = "Signs in separately";
pub(crate) const BOTH_SUB: &str = "Both apps use this account";
pub(crate) const NOT_SIGNED_IN: &str = "Not signed in";
pub(crate) const SWITCH: &str = "Switch";
pub(crate) const DESK_WINDOWS_ONLY: &str = "Switching Claude Desktop works on Windows only.";
pub(crate) const DESK_NOT_FOUND: &str = "Claude Desktop was not found on this computer.";

// ---------- Claude accounts (index.html #accts, rows.js, card.js) ----------
pub(crate) const ACCOUNTS: &str = "Claude accounts";
pub(crate) const ADD_CODE: &str = "+ Add account for Claude Code";
pub(crate) const ADD_DESK: &str = "+ Add account for Claude Desktop";
pub(crate) const TABLE_VIEW: &str = "Table view";
pub(crate) const CHART_VIEW: &str = "Chart view";
pub(crate) const DESK_RESTARTING: &str = "Claude Desktop is restarting (up to a minute)…";
// "…sign in there with <b>email</b>." (rows.js renderRows).
pub(crate) const DESK_EXPECT: (&str, &str) = ("Claude Desktop is open and signed out: sign in there with ", ".");
// The summary while a sign-in runs: then the "Open it" link, then ".".
pub(crate) const LOGIN_OPENED: &str = "Sign-in page opened in your browser: sign in with the account to add. Not there? ";
pub(crate) const OPEN_IT: &str = "Open it";
pub(crate) const NO_ACCOUNTS: &str = "No accounts yet. Click “+ Add account” and sign in.";
// The note under the cards, one line each.
pub(crate) const ACCOUNTS_NOTE: [&str; 3] = [
    "Claude Code (terminal and VS Code) switches at once. Claude Desktop restarts on the new account; any reply in progress is cut off.",
    "\"Allow auto-switch\" lets the app move to this account when the one in use is nearly used up.",
    "Charts show use from the start of each limit to its reset; the dotted line is steady use.",
];

// ---------- A card (card.js) ----------
pub(crate) const IN_USE_MARK: &str = "✓ In use";
pub(crate) const ALLOW_AUTO: &str = "allow auto-switch";
pub(crate) const SWITCH_TO_THIS: &str = "Switch to this";
pub(crate) const SIGN_IN: &str = "Sign in";
pub(crate) const SIGN_IN_HERE: &str = "Sign in here";
pub(crate) const SIGN_IN_AGAIN: &str = "Sign in again";
pub(crate) const NOT_SIGNED_YET: &str = "not signed in yet";
pub(crate) const AFTER_FIRST: &str = "available after first sign-in";
pub(crate) const EXPIRED_SKIPPED: &str = "saved sign-in expired: skipped by auto-switch";
pub(crate) const NOT_IN_DEMO: &str = "Not in the demo";
pub(crate) const DESK_NOT_INSTALLED: &str = "Claude Desktop not installed";
pub(crate) const AUTO_CODE_TIP: &str = "Auto-switch may move Claude Code to this account";
pub(crate) const AUTO_DESK_TIP: &str = "Auto-switch may move Claude Desktop to this account when the one in use reaches a limit";
pub(crate) const REMOVE_MARK: &str = "✕";
pub(crate) const REMOVE_TIP: &str = "Remove from this app";
pub(crate) const RENAME_MARK: &str = "✎";
pub(crate) const RENAME_TIP: &str = "Rename this Claude Desktop account (empty: automatic name)";
// main.js renameDesk's prompt: what the name box is for.
pub(crate) const RENAME_ASK: &str = "Name for this Claude Desktop account (leave empty for the automatic name):";
pub(crate) const NO_CODE_LOGIN: &str = "Not signed in to Claude Code yet: sign in to see its usage";
pub(crate) const CHECK_NOW: &str = "Check now";
pub(crate) const CHECK_NOW_TIP: &str = "Check this account's usage right now";
// A running request's button (main.js "Check now").
pub(crate) const CHECKING: &str = "Checking…";
pub(crate) const FIVE_HOUR: &str = "5-hour";
pub(crate) const WEEKLY: &str = "Weekly";
pub(crate) const NOT_CHECKED: &str = "Usage not checked yet";
pub(crate) const NO_USE_YET: &str = "no use yet";
pub(crate) const TABLE_HEAD: [&str; 3] = ["Time", "5-hour", "Weekly"];

// ---------- Claude Code on Gemini (index.html #gemCard, gemini.js) ----------
pub(crate) const GEM_TITLE: &str = "Claude Code on Gemini";
pub(crate) const GEM_SUB: &str = "Use Claude Code for free: Google's Gemini answers instead of Claude. Your Claude accounts stay as they are.";
pub(crate) const GEM_ADD: &str = "+ Add Gemini account (free)";
pub(crate) const GEM_READY_FREE: &str = "Gemini is ready (free).";
pub(crate) const GEM_READY: &str = "Gemini is ready.";
pub(crate) const USE_THIS: &str = "Use this";
pub(crate) const GEM_FREE_NOTE: &str = "Free has a daily limit and can be slower than Claude.";
// In the warning colour (.gem-warn).
pub(crate) const GEM_COST_NOTE: &str = "This model may not be free. Pick a Flash one under Advanced to stay free.";
pub(crate) const ADVANCED: &str = "Advanced";
pub(crate) const MODEL: &str = "Model";
pub(crate) const QUICK_TASKS: &str = "Quick tasks use: ";
// "Or type `cgemini` in a new terminal [Copy]".
pub(crate) const OR_TYPE: (&str, &str) = ("Or type ", " in a new terminal");
pub(crate) const COPY: &str = "Copy";
pub(crate) const COPIED: &str = "Copied";
// The clipboard refused (gemini.js): then the command.
pub(crate) const COPY_FAILED: &str = "Copy did not work: type ";
// The same for Diagnostics' Copy (the window's own button: the page's text is selectable).
pub(crate) const COPY_DIAG_FAILED: &str = "Copy did not work: another app is using the clipboard. Try again in a moment.";
pub(crate) const REMOVE: &str = "Remove";
// A model name's mark in the menu (gemini.js gemModels).
pub(crate) const MAY_COST: &str = " (may cost money)";

// ---------- Settings (index.html #settingsCard, update.js, usage_log.js) ----------
pub(crate) const SETTINGS: &str = "Settings";
pub(crate) const EXIT: &str = "Exit";
pub(crate) const EXIT_TIP: &str = "Close the app and take its icon out of the tray";
pub(crate) const DESK_AT: &str = "Claude Desktop switches at 98% of either (it restarts)";
// Before the last check's "43% left", over an estimate.
pub(crate) const ESTIMATED: &str = "Estimated; last check ";
pub(crate) const ADVANCED_SETTINGS: &str = "Advanced settings";
pub(crate) const UPDATES: &str = "Updates";
// "· version 1.8.1" ("?" with none).
pub(crate) const VERSION_PRE: &str = "· version ";
pub(crate) const CHECK_UPDATES: &str = "Check for updates";
pub(crate) const AUTO_UPDATE: &str = "Install updates automatically";
pub(crate) const WHATS_NEW: &str = "What's new";
// The app stopped answering while it installs (update.js fastPoll).
pub(crate) const RESTARTING: &str = "Restarting… if this page does not come back, open the dashboard from the tray icon.";
pub(crate) const CHECK_ALL: &str = "Check all now";
pub(crate) const LOOK_NEW: &str = "Look for a newly signed-in account";
pub(crate) const USAGE_LOG: &str = "Usage log";
pub(crate) const EXPORT: &str = "Export";
// The Advanced note: its first line has "+ Add account" in bold between [0] and [1].
pub(crate) const ADV_NOTE: [&str; 3] = [
    "Add an account: click ",
    " above and sign in on the page that opens in your browser. The account Claude Code uses now stays as it is. It shows up here by itself within ~10 s. Repeat for each account. Accounts with \"allow auto-switch\" off are skipped.",
    "The app predicts how fast the account in use fills up and checks it again in time, at most 20 minutes later; from 90% of the 5-hour limit it checks every minute, from 98% of the weekly one every 2 minutes. A 5-hour figure with ~ in front is an estimate until the next check. You can change this in Settings; with prediction off, it checks every 15 minutes, and every 7 minutes from 50%. Other accounts are checked only when you press Check now, unless you turn on checking them in Advanced settings. A used-up account is checked again after it resets.",
];
pub(crate) const ADV_NOTE_BOLD: &str = "+ Add account";
pub(crate) const DIAG_TITLE: &str = "Technical details for support (no passwords shown)";

// ---------- After Exit (main.js) ----------
pub(crate) const STOPPED: &str = "App stopped";
pub(crate) const STOPPED_NOTE: &str = "Open Smartlog Claude Auto Switch from the Start menu to start it again.";
