// The menus: "In use now"'s switch menus (sides.js renderSides) and the Gemini card's model
// (gemini.js gemModels). Counted at the state's own time (m.now): the page's are at most one
// load (10 s) apart from it too.

use super::super::*;

// A menu's line: its words, what it does (None: greyed out), and a tick (the model in use).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MenuItem {
    pub(crate) label: String,
    pub(crate) act: Option<DashAct>,
    pub(crate) checked: bool,
}

fn item(label: String, act: Option<DashAct>) -> MenuItem {
    MenuItem { label, act, checked: false }
}

// " · 5-hour 41% · weekly 63%"; "" with no figures (sides.js usageHint).
pub(crate) fn usage_hint(u: Option<&AcctUse>, now: i64) -> String {
    u.map_or_else(String::new, |u| format!(" · 5-hour {}% · weekly {}%", eff_win(&u.five, now).u, eff_win(&u.week, now).u))
}

// Every line, in the page's order; empty: no menu (and no Switch button).
pub(crate) fn menu(k: MenuKind, m: &DashModel) -> Vec<MenuItem> {
    match k {
        MenuKind::SwitchCli => cli_menu(m),
        MenuKind::SwitchDesk => desk_menu(m),
        MenuKind::GeminiModel => gem_menu(m),
    }
}

// Every other Claude Code login.
fn cli_menu(m: &DashModel) -> Vec<MenuItem> {
    let on = m.active_id.as_deref();
    m.accounts.iter().filter(|a| Some(a.id.as_str()) != on).map(|a| {
        let off = if a.enabled { "" } else { " · auto-switch off" };
        item(format!("{}{}{off}", a.email, usage_hint(a.usage.as_ref(), m.now)), Some(DashAct::Activate(a.id.clone())))
    }).collect()
}

// Every card but the one Desktop is on, in the cards' order: a saved sign-in switches, the
// others sign in first. Greyed out while Desktop restarts; none in the demo or with no Desktop.
fn desk_menu(m: &DashModel) -> Vec<MenuItem> {
    let d0 = &m.desktop;
    if !d0.found || m.demo {
        return vec![];
    }
    let busy = d0.switching;
    rows(m, m.now).into_iter().filter(|r| !r.d.is_some_and(|d| d.signed_in)).map(|Row { a, d }| {
        let name = account_name(a, d);
        let act = match d {
            Some(d) if d.has_sign_in && !d.sign_in_expired => {
                let u = match a { Some(a) => a.usage.as_ref(), None => d.usage.as_ref() };
                return item(format!("{name}{}", usage_hint(u, m.now)), (!busy).then(|| DashAct::DeskSwitch(d.uuid.clone())));
            }
            _ => DashAct::DeskAdd(name.clone()),
        };
        let why = if d.is_some_and(|d| d.sign_in_expired) { " · sign-in expired: sign in again" } else { " · first time: sign in once" };
        item(format!("{name}{why}"), (!busy).then_some(act))
    }).collect()
}

// The key's models, the one in use first if the key's list lacks it; ticked; those not
// known to be free say so. Picking the ticked one sends nothing (the page's select fires
// no change for the option already chosen).
fn gem_menu(m: &DashModel) -> Vec<MenuItem> {
    let Some(g) = &m.gemini else { return vec![] };
    let lacks = !g.model.is_empty() && !g.models.contains(&g.model);
    lacks.then_some(&g.model).into_iter().chain(&g.models).map(|x| MenuItem {
        label: format!("{x}{}", if gem_free(x) { "" } else { " (may cost money)" }),
        act: (*x != g.model).then(|| DashAct::GeminiModel(x.clone())),
        checked: *x == g.model,
    }).collect()
}
