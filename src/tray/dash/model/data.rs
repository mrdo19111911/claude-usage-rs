// The state JSON (App::public_state, the page's /api/state) as the dashboard window reads
// it: only the fields the page uses, each with a default so an older or partial JSON reads.
// A frozen interface: chart, view and win read these fields.

use serde::Deserialize;
use serde_json::Value;

// The smaller parts: events, updates, Gemini, the usage log.
#[path = "data_extra.rs"]
mod extra;
pub(crate) use extra::*;

#[derive(Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct DashModel {
    pub(crate) now: i64,
    pub(crate) last_poll_at: i64,
    pub(crate) polling: bool,
    pub(crate) logging_in: bool,
    pub(crate) demo: bool,
    pub(crate) version: String,
    pub(crate) update: Update,
    pub(crate) can_install_updates: bool,
    pub(crate) settings: Prefs,
    pub(crate) active_id: Option<String>,
    pub(crate) events: Vec<Event>,
    // In auto-switch's order.
    pub(crate) accounts: Vec<Acct>,
    pub(crate) desktop: Desktop,
    pub(crate) login_file: String,
    pub(crate) login_found: bool,
    pub(crate) login_email: Option<String>,
    pub(crate) claude_json: String,
    pub(crate) gemini: Option<Gemini>,
    pub(crate) gemini_watch: Option<GeminiWatch>,
    pub(crate) usage_log: Option<UsageLog>,
    // This computer's clock less the app's, when read (the page's clockSkew): now_at.
    #[serde(skip)]
    pub(crate) skew: i64,
}

// A limit window: % used, and when it resets (None: not started).
#[derive(Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct UseWin {
    pub(crate) u: i64,
    pub(crate) resets_at: Option<i64>,
}

// A model with a weekly limit of its own ("Fable 33%").
#[derive(Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct Scoped {
    pub(crate) name: String,
    pub(crate) u: i64,
    pub(crate) resets_at: Option<i64>,
}

#[derive(Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct AcctUse {
    pub(crate) five: UseWin,
    pub(crate) week: UseWin,
    pub(crate) fetched_at: i64,
    pub(crate) scoped: Vec<Scoped>,
}

// A Claude Code login (a terminal account).
#[derive(Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct Acct {
    pub(crate) id: String,
    pub(crate) uuid: Option<String>,
    pub(crate) email: String,
    pub(crate) plan: String,
    // "allow auto-switch".
    pub(crate) enabled: bool,
    pub(crate) next_check: i64,
    pub(crate) usage: Option<AcctUse>,
    // The 5-hour % predicted since the last check (docs/specs/check-forecast.md).
    pub(crate) estimate: Option<i64>,
    pub(crate) error: Option<String>,
    // Anthropic's last answer, for the technical details.
    pub(crate) raw: Value,
    // Claude Code is renewing its sign-in now (cli-renew.md).
    pub(crate) renewing: bool,
    // (time ms, 5-hour %, weekly %), oldest first.
    pub(crate) history: Vec<(i64, i64, i64)>,
}

#[derive(Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct Desktop {
    // This platform can switch Claude Desktop.
    pub(crate) supported: bool,
    // Claude Desktop is installed here.
    pub(crate) found: bool,
    pub(crate) dir: Option<String>,
    // A switch is running (it restarts Desktop, up to a minute).
    pub(crate) switching: bool,
    // Desktop is open signed out, waiting for this email's sign-in.
    pub(crate) expect: Option<String>,
    pub(crate) accounts: Vec<DeskAcct>,
}

// An account Claude Desktop has been signed in to here.
#[derive(Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct DeskAcct {
    pub(crate) uuid: String,
    pub(crate) label: String,
    pub(crate) auto: bool,
    // `label` was typed on its card (✎).
    pub(crate) named: bool,
    pub(crate) email: Option<String>,
    // The usage of the Claude Code login of the same account, if any.
    pub(crate) usage: Option<AcctUse>,
    pub(crate) has_sign_in: bool,
    pub(crate) signed_in: bool,
    pub(crate) sign_in_expired: bool,
    pub(crate) sign_in_until: Option<i64>,
}

// The settings, as /api/settings takes them back.
#[derive(Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct Prefs {
    pub(crate) threshold: i64,
    pub(crate) week_threshold: i64,
    pub(crate) auto_switch: bool,
    pub(crate) auto_update: bool,
    pub(crate) share_desktop_sessions: bool,
    pub(crate) use_soonest_reset: bool,
    pub(crate) renew_desktop: bool,
    pub(crate) renew_cli: bool,
    pub(crate) continue_cut: bool,
    // Checks wait by the predicted use (docs/specs/check-forecast.md).
    pub(crate) forecast: bool,
    pub(crate) low_min: i64,
    pub(crate) mid_min: i64,
    pub(crate) high_min: i64,
    pub(crate) mid_pct: i64,
    pub(crate) high_pct: i64,
    pub(crate) week_high_pct: i64,
    pub(crate) poll_others: bool,
    pub(crate) idle_min: i64,
    pub(crate) idle_max: i64,
}

// The state JSON read at `local_now` (this computer's clock, ms); None when it is not JSON.
pub(crate) fn parse(json: &str, local_now: i64) -> Option<DashModel> {
    let mut m: DashModel = serde_json::from_str(json).ok()?;
    m.skew = local_now - m.now;
    Some(m)
}

impl DashModel {
    // The app's clock at `local_now` (this computer's): the times on the page count by it.
    pub(crate) fn now_at(&self, local_now: i64) -> i64 {
        local_now - self.skew
    }
    pub(crate) fn acct(&self, id: &str) -> Option<&Acct> {
        self.accounts.iter().find(|a| a.id == id)
    }
    pub(crate) fn desk(&self, uuid: &str) -> Option<&DeskAcct> {
        self.desktop.accounts.iter().find(|d| d.uuid == uuid)
    }
}
