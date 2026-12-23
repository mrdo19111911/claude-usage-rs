// The Settings card (index.html #settingsCard, settings.js, update.js, usage_log.js) and
// the Gemini card's choices (gemini.js), as the page decides them.

use super::super::*;
use serde_json::Value;

// A piece of a settings line: words, a checkbox or a number box (by its /api/settings key).
// The page puts a space after each checkbox.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Bit {
    Text(&'static str),
    Check(&'static str),
    Field(&'static str),
    // In the note's colour (.note).
    Note(&'static str),
}

use Bit::{Check as C, Field as F, Note as N, Text as T};

// The card's rows (each a list of labels, each label a line of pieces), then under
// "Advanced settings" its own row, as index.html has them.
pub(crate) const SETTINGS_ROWS: [&[&[Bit]]; 8] = [
    &[
        &[C("autoSwitch"), T("Auto-switch")],
        &[T("Switch Claude Code when 5-hour use reaches "), F("threshold"), T("%")],
        &[T("or weekly use reaches "), F("weekThreshold"), T("%")],
        &[N(say::DESK_AT)],
    ],
    &[&[C("useSoonestReset"), T("Use up first the account whose weekly limit resets soonest, so no weekly allowance goes to waste (may switch before a limit)")]],
    &[&[C("shareDesktopSessions"), T("Keep the same Claude Code chat list in Claude Desktop on every account")]],
    &[&[C("continueCut"), T("Let Claude Code chats that a Claude Desktop switch cut off go on by themselves (hidden, also with nobody there; counts on the account Claude Code uses)")]],
    &[&[C("renewDesktop"), T("Keep saved Claude Desktop sign-ins from expiring (at 4:00 a.m. it switches Desktop briefly, then back)")]],
    &[&[C("renewCli"), T("Keep Claude Code's sign-in renewed (when it runs out, Claude Code sends \"hi\", hidden; this also starts the 5-hour window)")]],
    &[&[C("forecast"), T("Predict use between checks: fewer checks while there is room, more near the limit")]],
    &[
        &[T("Check the account in use every "), F("highMin"), T(" min from "), F("highPct"), T("% of the 5-hour limit, or when weekly use reaches "), F("weekHighPct"), T("% (then 2 min at least)")],
        &[T("Before that, with prediction off: every "), F("lowMin"), T(" min below "), F("midPct"), T("% use, and every "), F("midMin"), T(" min from there")],
    ],
];

pub(crate) const SETTINGS_ADV_ROW: &[&[Bit]] = &[
    &[C("pollOthers"), T("Also check the other accounts by themselves (Check now always checks all)")],
    &[T("each one at a random time between "), F("idleMin"), T(" and "), F("idleMax"), T(" min")],
];

// The number boxes, in the page's order.
pub(crate) const FIELDS: [&str; 10] = ["threshold", "weekThreshold", "highMin", "highPct", "weekHighPct", "lowMin", "midPct", "midMin", "idleMin", "idleMax"];

// A number box's text in the settings `p` ("95"; the window shows Outbox::shown's).
pub(crate) fn field_text(p: &Prefs, key: &str) -> String {
    match setting_value(p, key) {
        Value::Null => String::new(),
        v => v.to_string(),
    }
}

// A checkbox in `p` (autoUpdate's too), and what a click on it sends: its setting turned the
// other way from what shows at the click (Outbox::resolve; two clicks may come between frames).
pub(crate) fn check_on(p: &Prefs, key: &str) -> bool {
    setting_value(p, key).as_bool().unwrap_or(false)
}

pub(crate) fn check_act(key: &'static str) -> DashAct {
    DashAct::Flip(key)
}

// A recent event ("14:05 — Switched Claude Code to …").
pub(crate) fn event_line(e: &Event) -> String {
    format!("{} — {}", hhmm(e.t), e.msg)
}

// The Usage log row's words ("· 1,234 records since 28 Oct"); None: no row (none sent, or
// the demo). Its Export link only with records.
pub(crate) fn log_line(m: &DashModel) -> Option<String> {
    let l = m.usage_log.as_ref().filter(|_| !m.demo)?;
    Some(format!("· {}", log_text(l)))
}

// ---------- Updates (update.js) ----------

// A piece of the Updates line: words, words in red, a link (its words, its address).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum UpdBit {
    Text(String),
    Err(String),
    Link(&'static str, String),
}

// The status words (updText), "· checked 2 min ago" counted at `now`.
pub(crate) fn upd_line(m: &DashModel, now: i64) -> Vec<UpdBit> {
    let u = &m.update;
    let checked = u.checked_at.filter(|t| *t != 0);
    let when = checked.map_or_else(String::new, |t| format!(" · checked {}", ago_text(t, now)));
    let latest = u.latest.as_deref();
    let t = |s: String| UpdBit::Text(s);
    match u.status.as_str() {
        "checking" => vec![t("Checking…".into())],
        "downloading" => vec![t(format!("Downloading {}…", latest.filter(|l| !l.is_empty()).unwrap_or("the update")))],
        "installing" => vec![t("Installing… the app will restart".into())],
        "available" => {
            let mut v = vec![t(format!("Version {} available", latest.unwrap_or("null")))];
            if let Some(url) = u.url.as_ref().filter(|x| x.starts_with("https://")) {
                v.push(t(" · ".into()));
                v.push(UpdBit::Link(say::WHATS_NEW, url.clone()));
            }
            if let Some(e) = u.error.as_ref().filter(|e| !e.is_empty()) {
                v.push(t(" · ".into()));
                v.push(UpdBit::Err(e.clone()));
            }
            v
        }
        "upToDate" => vec![t(format!("Up to date{when}"))],
        "error" => {
            let e = u.error.as_deref().filter(|e| !e.is_empty()).unwrap_or("The update check failed");
            let mut v = vec![UpdBit::Err(e.into())];
            if !when.is_empty() {
                v.push(t(when));
            }
            v
        }
        _ => vec![t(checked.map_or_else(|| "Never checked".into(), |c| format!("Last checked {}", ago_text(c, now))))],
    }
}

// A newer version to offer: the top bar's "Update to 1.9.0" and the "Install 1.9.0" button
// (where the app can install); never in the demo.
pub(crate) fn upd_offer(m: &DashModel) -> Option<&str> {
    let l = m.update.latest.as_deref().filter(|l| !l.is_empty())?;
    (m.update.status == "available" && !m.demo).then_some(l)
}

// A check, download or install runs: "Check for updates" is greyed out.
pub(crate) fn upd_busy(m: &DashModel) -> bool {
    ["checking", "downloading", "installing"].contains(&m.update.status.as_str())
}

// What the Update button does (update.js installUpdate): install here, else open the
// release page.
pub(crate) fn upd_click(m: &DashModel) -> Target {
    match &m.update.url {
        _ if m.can_install_updates => Target::Act(DashAct::UpdateInstall),
        Some(url) if url.starts_with("https://") => Target::Link(url.clone()),
        _ => Target::None,
    }
}

// ---------- Gemini (gemini.js gemReady) ----------

// Both models in use are known to be free: "Gemini is ready (free)." and the free note.
pub(crate) fn gem_all_free(g: &Gemini) -> bool {
    gem_free(&g.model) && g.fast_model.as_deref().filter(|f| !f.is_empty()).is_none_or(gem_free)
}

// The command to type ("cgemini").
pub(crate) fn gem_command(g: &Gemini) -> &str {
    if g.command.is_empty() { "cgemini" } else { &g.command }
}
