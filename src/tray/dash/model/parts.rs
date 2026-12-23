// What each part of the page shows, decided as the page decides it: "In use now"
// (sides.js), a card's name, ✕ and two logins (card.js, rows.js). Bars and table:
// parts_bars.rs; settings, updates, Gemini: parts_settings.rs. The words are the page's.

use super::*;

#[path = "parts_bars.rs"]
mod bars;
#[path = "parts_settings.rs"]
mod settings;
#[allow(unused_imports)]
pub(crate) use bars::*;
#[allow(unused_imports)]
pub(crate) use settings::*;

// "In use now": the account each app is on (sides.js renderSides).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Panels<'a> {
    // Claude Code's login.
    pub(crate) cur: Option<&'a Acct>,
    // Claude Desktop is here and this is not the demo: its menu and the Desktop panel.
    pub(crate) found: bool,
    // The account Claude Desktop is signed in to (its panel shows desk_name), and its
    // Claude Code login (its charts; without one, the bars of dcur.usage).
    pub(crate) dcur: Option<&'a DeskAcct>,
    pub(crate) da: Option<&'a Acct>,
    // Both apps on one account: one panel (Both apps use this account).
    pub(crate) same: bool,
}

pub(crate) fn panels(m: &DashModel) -> Panels<'_> {
    let cur = m.active_id.as_deref().and_then(|id| m.acct(id));
    let found = m.desktop.found && !m.demo;
    let dcur = if found { m.desktop.accounts.iter().find(|d| d.signed_in) } else { None };
    let da = dcur.and_then(|d| m.accounts.iter().find(|a| a.uuid.as_deref().is_some_and(|u| !u.is_empty() && u == d.uuid)));
    let same = matches!((cur, da), (Some(c), Some(d)) if std::ptr::eq(c, d));
    Panels { cur, found, dcur, da, same }
}

// The "+ Add account" buttons can be used: (Claude Code, Claude Desktop) (rows.js renderRows).
pub(crate) fn add_buttons(m: &DashModel) -> (bool, bool) {
    (!m.demo, !m.demo && m.desktop.found && !m.desktop.switching)
}

// Claude Code's note: (the short line, its tooltip).
pub(crate) fn code_note(m: &DashModel) -> (String, String) {
    let s = &m.settings;
    if s.auto_switch {
        let (th, w) = (s.threshold, s.week_threshold);
        (format!("Auto-switch at {th}% (5-hour) or {w}% (weekly)"), format!("Auto-switch moves it to another account at {th}% (5-hour) or {w}% (weekly)."))
    } else {
        ("Auto-switch is off".into(), "Auto-switch is off: Claude Code stays on its account.".into())
    }
}

// Claude Desktop's note: (the short line, its tooltip). Its point is desktop_auto.rs DESKTOP_AT.
pub(crate) fn desk_note(m: &DashModel) -> (String, String) {
    let d = &m.desktop;
    if !(d.found && !m.demo) {
        let nf = if d.supported { say::DESK_NOT_FOUND } else { say::DESK_WINDOWS_ONLY };
        return (nf.into(), nf.into());
    }
    let restart = "Switching restarts Claude Desktop; any reply in progress is cut off.";
    if d.switching {
        let moving = "Restarting on the new account…";
        (moving.into(), moving.into())
    } else if m.settings.auto_switch {
        ("Auto-switch at 98% · switching restarts the app".into(), format!("Auto-switch moves it at 98% (5-hour or weekly), to accounts that allow auto-switch. {restart}"))
    } else {
        ("Auto-switch is off · switching restarts the app".into(), format!("Auto-switch is off. {restart}"))
    }
}

// The line under the accounts' heading while Desktop restarts or waits for a sign-in:
// (before, the email in bold, after); None: no line (rows.js renderRows).
pub(crate) fn desk_wait(m: &DashModel) -> Option<(&'static str, String, &'static str)> {
    let d = &m.desktop;
    if d.switching {
        Some((say::DESK_RESTARTING, String::new(), ""))
    } else {
        d.expect.as_ref().filter(|e| !e.is_empty()).map(|e| (say::DESK_EXPECT.0, e.clone(), say::DESK_EXPECT.1))
    }
}

// The card is in use by either app (its dot, its frame).
pub(crate) fn card_in_use(m: &DashModel, a: Option<&Acct>, d: Option<&DeskAcct>) -> bool {
    a.is_some_and(|a| m.active_id.as_deref() == Some(a.id.as_str())) || d.is_some_and(|d| d.signed_in)
}

// The card's ✕: its Claude Code login and its saved Desktop sign-in, each where not in use
// (and no Desktop removal in the demo); None: no ✕.
pub(crate) fn remove_act(m: &DashModel, a: Option<&Acct>, d: Option<&DeskAcct>) -> Option<DashAct> {
    let cli = a.filter(|a| m.active_id.as_deref() != Some(a.id.as_str())).map(|a| a.id.clone());
    let desk = d.filter(|d| !d.signed_in && !m.demo).map(|d| d.uuid.clone());
    (cli.is_some() || desk.is_some()).then_some(DashAct::Remove { cli, desk })
}

// The name's tooltip: the email when the card shows another name.
pub(crate) fn name_tip(a: Option<&Acct>, d: Option<&DeskAcct>) -> Option<String> {
    let mail = a.map(|a| a.email.as_str()).filter(|e| !e.is_empty()).or(d.and_then(|d| d.email.as_deref())).unwrap_or("");
    (!mail.is_empty() && mail != account_name(a, d)).then(|| mail.to_string())
}

// One login on a card (card.js login): "✓ In use", or a button (or a note) with `label`;
// under it its auto-switch checkbox or why there is none; the saved sign-in's end.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Login {
    pub(crate) on: bool,
    // The button's request; None: `label` is a note.
    pub(crate) act: Option<DashAct>,
    pub(crate) label: &'static str,
    // The button is greyed out (Desktop is restarting).
    pub(crate) busy: bool,
    // "allow auto-switch": ticked, what a click sends, its tooltip.
    pub(crate) auto: Option<(bool, DashAct, &'static str)>,
    // Instead of the checkbox.
    pub(crate) no_auto: &'static str,
    // The saved Desktop sign-in's end (until_line).
    pub(crate) until: Option<i64>,
}

fn note(label: &'static str) -> Login {
    Login { on: false, act: None, label, busy: false, auto: None, no_auto: "", until: None }
}

// Claude Code (card.js cliLogin): switches at once; not signed in yet, "Sign in".
pub(crate) fn cli_login(m: &DashModel, a: Option<&Acct>, d: Option<&DeskAcct>) -> Login {
    let Some(a) = a else {
        let email = d.and_then(|d| d.email.clone()).unwrap_or_default();
        return Login { act: Some(DashAct::SignIn(email)), no_auto: say::NOT_SIGNED_YET, ..note(say::SIGN_IN) };
    };
    let auto = Some((a.enabled, DashAct::Toggle(a.id.clone(), !a.enabled), say::AUTO_CODE_TIP));
    Login { on: m.active_id.as_deref() == Some(a.id.as_str()), act: Some(DashAct::Activate(a.id.clone())), auto, ..note(say::SWITCH_TO_THIS) }
}

// Claude Desktop (card.js deskLogin): restarts on this account; the first time (or with its
// saved sign-in expired) it opens signed out for a sign-in. Its checkbox only once saved.
pub(crate) fn desk_login(m: &DashModel, a: Option<&Acct>, d: Option<&DeskAcct>) -> Login {
    let busy = m.desktop.switching;
    if m.demo {
        return note(say::NOT_IN_DEMO);
    }
    if !m.desktop.found {
        return note(say::DESK_NOT_INSTALLED);
    }
    let email = || a.map(|a| a.email.clone()).filter(|e| !e.is_empty()).or_else(|| d.and_then(|d| d.email.clone())).unwrap_or_default();
    let Some(d) = d.filter(|d| d.has_sign_in) else {
        let first = Login { on: d.is_some_and(|d| d.signed_in), act: Some(DashAct::DeskAdd(email())), busy, no_auto: say::AFTER_FIRST, ..note(say::SIGN_IN_HERE) };
        return first;
    };
    if d.sign_in_expired {
        return Login { act: Some(DashAct::DeskAdd(email())), busy, no_auto: say::EXPIRED_SKIPPED, ..note(say::SIGN_IN_AGAIN) };
    }
    let auto = Some((d.auto, DashAct::DeskAuto(d.uuid.clone(), !d.auto), say::AUTO_DESK_TIP));
    Login { on: d.signed_in, act: Some(DashAct::DeskSwitch(d.uuid.clone())), busy, auto, until: d.sign_in_until.filter(|t| *t != 0), ..note(say::SWITCH_TO_THIS) }
}

#[cfg(test)]
#[path = "parts_tests.rs"]
mod tests;
