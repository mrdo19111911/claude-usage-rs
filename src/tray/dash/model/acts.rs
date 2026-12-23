// What each DashAct asks of the app, as the page asks it (main.js, gemini.js, update.js):
// its requests, its confirm question, the menus, and what saving an input box sends.

use super::*;
use serde_json::{json, Map, Value};

#[path = "menus.rs"]
mod menus;
#[path = "outbox.rs"]
mod outbox;
#[path = "window.rs"]
mod window;
pub(crate) use menus::*;
pub(crate) use outbox::*;
pub(crate) use window::*;

// The requests, in order: (method, path, JSON body). Two for a card's ✕ (both logins).
// A request the page sends with no body reaches route() as {} (server.rs), so {} here too.
pub(crate) fn request(a: &DashAct) -> Vec<(&'static str, String, Value)> {
    let post = |p: String, b: Value| vec![("POST", p, b)];
    match a {
        DashAct::Activate(id) => post(format!("/api/accounts/{id}/activate"), json!({})),
        DashAct::Check(id) => post(format!("/api/accounts/{id}/check"), json!({})),
        DashAct::Toggle(id, on) => post(format!("/api/accounts/{id}/toggle"), json!({ "enabled": on })),
        DashAct::Remove { cli, desk } => {
            let mut v = Vec::with_capacity(2);
            if let Some(id) = cli {
                v.push(("DELETE", format!("/api/accounts/{id}"), json!({})));
            }
            if let Some(uuid) = desk {
                v.push(("DELETE", format!("/api/desktop/{uuid}"), json!({})));
            }
            v
        }
        DashAct::SignIn(email) => post("/api/login".into(), json!({ "email": email })),
        DashAct::DeskSwitch(uuid) => post(format!("/api/desktop/{uuid}/switch"), json!({})),
        DashAct::DeskAdd(email) => post("/api/desktop/add".into(), json!({ "email": email })),
        DashAct::DeskAuto(uuid, on) => post(format!("/api/desktop/{uuid}/auto"), json!({ "enabled": on })),
        DashAct::DeskName(uuid, label) => post(format!("/api/desktop/{uuid}/name"), json!({ "label": label })),
        DashAct::Settings(body) => post("/api/settings".into(), body.clone()),
        // Made a Settings change at the click (Outbox::resolve); nothing to send as it is.
        DashAct::Flip(_) => vec![],
        DashAct::Refresh => post("/api/refresh".into(), json!({})),
        DashAct::Exit => post("/api/exit".into(), json!({})),
        DashAct::UpdateCheck => post("/api/update/check".into(), json!({})),
        DashAct::UpdateInstall => post("/api/update/install".into(), json!({})),
        DashAct::GeminiOpen => post("/api/gemini/open".into(), json!({})),
        DashAct::GeminiModel(model) => post("/api/gemini/model".into(), json!({ "model": model })),
        DashAct::GeminiRemove => vec![("DELETE", "/api/gemini".into(), json!({}))],
    }
}

// The question asked first (the page's confirm()), word for word; None: none asked.
pub(crate) fn confirm(a: &DashAct, m: &DashModel) -> Option<String> {
    Some(match a {
        // main.js run(): dswitch. An account gone from the state: its uuid.
        DashAct::DeskSwitch(uuid) => {
            let name = m.desk(uuid).map_or_else(|| uuid.clone(), desk_name);
            format!("Claude Desktop will restart signed in as {name}. Any reply in progress is cut off. Continue?")
        }
        DashAct::DeskAdd(email) => {
            let who = if email.is_empty() { "the account to add" } else { email };
            format!("Claude Desktop will restart signed out. Any reply in progress is cut off. Then sign in there with {who}. Continue?")
        }
        DashAct::Remove { .. } => "Remove this account from the app? (Your Claude account is not deleted.)".into(),
        DashAct::Exit => "Close Smartlog Claude Auto Switch? Usage checks and auto-switch stop until you open it again.".into(),
        // update.js installUpdate; the app sends a missing version as null.
        DashAct::UpdateInstall => {
            let v = m.update.latest.as_deref().unwrap_or("null");
            format!("Install Smartlog Claude Auto Switch {v} now? The app restarts in a moment.")
        }
        DashAct::GeminiRemove => "Remove the Gemini access code from this computer? Claude Code on Gemini stops working until you add one again.".into(),
        _ => return None,
    })
}

// The settings the page sends together (main.js): the switch group, the polling group
// (check-schedule.md), and autoUpdate alone (update.js).
pub(crate) const SWITCH_KEYS: [&str; 8] = ["autoSwitch", "threshold", "weekThreshold", "shareDesktopSessions", "useSoonestReset", "renewDesktop", "renewCli", "continueCut"];
pub(crate) const POLL_KEYS: [&str; 10] = ["forecast", "lowMin", "midMin", "highMin", "midPct", "highPct", "weekHighPct", "pollOthers", "idleMin", "idleMax"];

// A setting's value in `p`, as its box or checkbox shows it (settings.js).
pub(crate) fn setting_value(p: &Prefs, key: &str) -> Value {
    match key {
        "autoSwitch" => p.auto_switch.into(),
        "threshold" => p.threshold.into(),
        "weekThreshold" => p.week_threshold.into(),
        "shareDesktopSessions" => p.share_desktop_sessions.into(),
        "useSoonestReset" => p.use_soonest_reset.into(),
        "renewDesktop" => p.renew_desktop.into(),
        "renewCli" => p.renew_cli.into(),
        "continueCut" => p.continue_cut.into(),
        "autoUpdate" => p.auto_update.into(),
        "forecast" => p.forecast.into(),
        "lowMin" => p.low_min.into(),
        "midMin" => p.mid_min.into(),
        "highMin" => p.high_min.into(),
        "midPct" => p.mid_pct.into(),
        "highPct" => p.high_pct.into(),
        "weekHighPct" => p.week_high_pct.into(),
        "pollOthers" => p.poll_others.into(),
        "idleMin" => p.idle_min.into(),
        "idleMax" => p.idle_max.into(),
        _ => Value::Null,
    }
}

// One setting changed to `v` (a checkbox's bool, an input's number). The rest of its group
// goes with it, as they are when it is sent (Outbox::next).
pub(crate) fn setting(key: &str, v: Value) -> DashAct {
    let mut body = Map::new();
    body.insert(key.to_string(), v);
    DashAct::Settings(Value::Object(body))
}

// A number box's limits (index.html min/max; step 1): threshold and weekThreshold 50-100,
// minutes 1-120, percentages 1-100; None for a key with no box. What is typed goes as it
// is (commit): the app says what it refuses.
pub(crate) fn field_limits(key: &str) -> Option<(i64, i64)> {
    match key {
        "threshold" | "weekThreshold" => Some((50, 100)),
        "lowMin" | "midMin" | "highMin" | "idleMin" | "idleMax" => Some((1, 120)),
        "midPct" | "highPct" | "weekHighPct" => Some((1, 100)),
        _ => None,
    }
}

// An input box saved (Enter, or leaving it) with `text`, the settings showing `p`; None:
// nothing to send (unchanged, or not a number: its value comes back). A number goes as typed
// (its whole part, as the app keeps it), not kept to the box's limits: the app refuses one
// out of them with its own words, as the page shows them. A name is sent trimmed, "" back to
// the automatic one (docs/specs/desktop-names.md).
pub(crate) fn commit(id: &FieldId, text: &str, m: &DashModel, p: &Prefs) -> Option<DashAct> {
    match id {
        FieldId::Setting(key) => {
            field_limits(key)?;
            let x: f64 = text.trim().parse().ok().filter(|x: &f64| x.is_finite())?;
            let v = x.trunc() as i64;
            if setting_value(p, key).as_i64() == Some(v) {
                return None;
            }
            Some(setting(key, v.into()))
        }
        FieldId::Rename(uuid) => {
            let name = text.trim();
            if m.desk(uuid).is_some_and(|d| desk_name(d) == name) {
                return None;
            }
            Some(DashAct::DeskName(uuid.clone(), name.to_string()))
        }
    }
}

#[cfg(test)]
#[path = "acts_tests.rs"]
mod tests;
