// Saved state: settings, accounts, their usage and history, events.

use crate::*;

pub(crate) const HOUR: i64 = 3_600_000;

// ---------- state ----------
#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Settings {
    // Auto-switch when the 5-hour window reaches this %.
    pub(crate) threshold: i64,
    // ...or the weekly one reaches this % (later: 1% of a week is ~5x 1% of 5 hours).
    #[serde(default = "week_99")]
    pub(crate) week_threshold: i64,
    pub(crate) auto_switch: bool,
    // No longer used (docs/specs/check-schedule.md); kept so saved state still loads.
    #[serde(default)]
    pub(crate) poll_seconds: u64,
    // Install a newer release as soon as a check finds it (absent in older saved state: on).
    #[serde(default = "yes")]
    pub(crate) auto_update: bool,
    // A Desktop switch shares the Code session list between accounts
    // (docs/specs/desktop-sessions.md; absent in older saved state: on).
    #[serde(default = "yes")]
    pub(crate) share_desktop_sessions: bool,
    // Auto-switch uses the account whose weekly limit resets soonest first, and the
    // accounts are shown in that order (docs/specs/auto-switch-deadline.md; absent: on).
    #[serde(default = "yes")]
    pub(crate) use_soonest_reset: bool,
    // At 4:00, opens Desktop on saved sign-ins that end within 7 days, then goes back
    // (docs/specs/desktop-renew.md; absent: on).
    #[serde(default = "yes")]
    pub(crate) renew_desktop: bool,
    // Run Claude Code hidden to renew its own sign-in (docs/specs/cli-renew.md; absent: on).
    #[serde(default = "yes")]
    pub(crate) renew_cli: bool,
    // Chats a Desktop switch cut off go on, hidden (docs/specs/continue-cut.md; absent: off).
    #[serde(default)]
    pub(crate) continue_cut: bool,
    // How often usage is checked (docs/specs/check-schedule.md); keys sit flat among these.
    #[serde(flatten)]
    pub(crate) poll: crate::poll::poll_config::PollCfg,
}

fn yes() -> bool {
    true
}

fn week_99() -> i64 {
    99
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Win {
    pub(crate) u: i64,
    pub(crate) resets_at: Option<i64>,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Usage {
    pub(crate) five: Win,
    pub(crate) week: Win,
    pub(crate) fetched_at: i64,
    // Weekly limits of one model each (Anthropic's "weekly_scoped"), e.g. Fable.
    #[serde(default)]
    pub(crate) scoped: Vec<Scoped>,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Scoped {
    pub(crate) name: String,
    pub(crate) u: i64,
    pub(crate) resets_at: Option<i64>,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Account {
    pub(crate) id: String,
    // The account the token belongs to, as Anthropic's profile endpoint says; None
    // until checked (states written by older versions).
    #[serde(default)]
    pub(crate) account_uuid: Option<String>,
    pub(crate) email: String,
    pub(crate) plan: String,
    pub(crate) enabled: bool,
    pub(crate) creds: Value,
    #[serde(default)]
    pub(crate) oauth_account: Value,
    pub(crate) usage: Option<Usage>,
    #[serde(default)]
    pub(crate) history: Vec<(i64, i64, i64)>,
    pub(crate) error: Option<String>,
    #[serde(default)]
    pub(crate) raw: Value,
    // After a 429: no usage request for this login before `slow_until` (ms), and how
    // many 429s in a row led there.
    #[serde(default)]
    pub(crate) slow_until: i64,
    #[serde(default)]
    pub(crate) slow_strikes: u32,
    // When to ask for this account's usage next (ms): see next_check_at.
    #[serde(default)]
    pub(crate) next_check: i64,
    // In use now (the Claude CLI login, or Claude Desktop's account): set by mark_in_use.
    #[serde(skip)]
    pub(crate) in_use: bool,
    // When it last stopped being in use (ms; 0: not this run), and whether it waits for a
    // refresh it was not allowed yet (docs/specs/idle-refresh.md).
    #[serde(skip)]
    pub(crate) left_at: i64,
    #[serde(skip)]
    pub(crate) waiting: bool,
}

#[derive(Serialize, Deserialize, Clone)]
pub(crate) struct Event {
    pub(crate) t: i64,
    pub(crate) msg: String,
}

// An account Claude Desktop has been signed in to. Its sign-in is saved by desktop.rs
// under `uuid`; its usage is the terminal account's with the same uuid, if any.
#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DesktopAccount {
    pub(crate) uuid: String,
    pub(crate) label: String,
    // Auto-switch may move Claude Desktop here (it restarts Desktop: never on unasked).
    #[serde(default)]
    pub(crate) auto: bool,
    // The label was given on its card; false: automatic, upgraded to a noted email (desktop_label.rs).
    #[serde(default)]
    pub(crate) named: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct State {
    pub(crate) settings: Settings,
    pub(crate) accounts: Vec<Account>,
    pub(crate) active_id: Option<String>,
    #[serde(default)]
    pub(crate) events: Vec<Event>,
    #[serde(default)]
    pub(crate) desktop: Vec<DesktopAccount>,
    // When GitHub last answered a check for updates (ms): the next one by itself is 3
    // days later, restarts or not.
    #[serde(default)]
    pub(crate) update_checked_at: Option<i64>,
    // The newer release the last check found (version, release page): offered again after
    // a restart, when the next check may be 3 days off.
    #[serde(default)]
    pub(crate) update_found: Option<(String, Option<String>)>,
    // The `cgemini` profile: the user's Gemini key and what goes with it (gemini/).
    #[serde(default)]
    pub(crate) gemini: Option<gemini::Config>,
    // The 4:00 renewal under way and who was tried today (docs/specs/desktop-renew.md).
    #[serde(default)]
    pub(crate) desktop_renew: switch::desktop_renew::RenewState,
}

impl Default for State {
    fn default() -> Self {
        State {
            settings: Settings { threshold: 95, week_threshold: 99, auto_switch: true, poll_seconds: 120, auto_update: true, share_desktop_sessions: true, use_soonest_reset: true, renew_desktop: true, renew_cli: true, continue_cut: false, poll: Default::default() },
            accounts: vec![],
            active_id: None,
            events: vec![],
            desktop: vec![],
            update_checked_at: None,
            update_found: None,
            gemini: None,
            desktop_renew: Default::default(),
        }
    }
}
