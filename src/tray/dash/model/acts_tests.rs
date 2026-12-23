use super::super::super::samples::get;
use super::*;

fn one(a: DashAct) -> (&'static str, String, String) {
    let mut r = request(&a);
    assert_eq!(r.len(), 1, "{a:?}");
    let (m, p, b) = r.remove(0);
    (m, p, b.to_string())
}

fn s(x: &str) -> String {
    x.to_string()
}

#[test]
fn every_request_as_the_page_sends_it() {
    let cases = [
        (DashAct::Activate(s("a1")), ("POST", "/api/accounts/a1/activate", "{}")),
        (DashAct::Check(s("a1")), ("POST", "/api/accounts/a1/check", "{}")),
        (DashAct::Toggle(s("a1"), false), ("POST", "/api/accounts/a1/toggle", r#"{"enabled":false}"#)),
        (DashAct::SignIn(s("")), ("POST", "/api/login", r#"{"email":""}"#)),
        (DashAct::SignIn(s("qa@example.com")), ("POST", "/api/login", r#"{"email":"qa@example.com"}"#)),
        (DashAct::DeskSwitch(s("u-dev")), ("POST", "/api/desktop/u-dev/switch", "{}")),
        (DashAct::DeskAdd(s("")), ("POST", "/api/desktop/add", r#"{"email":""}"#)),
        (DashAct::DeskAuto(s("u-dev"), true), ("POST", "/api/desktop/u-dev/auto", r#"{"enabled":true}"#)),
        (DashAct::DeskName(s("u-dev"), s("Home")), ("POST", "/api/desktop/u-dev/name", r#"{"label":"Home"}"#)),
        (DashAct::Settings(json!({ "autoUpdate": false })), ("POST", "/api/settings", r#"{"autoUpdate":false}"#)),
        (DashAct::Refresh, ("POST", "/api/refresh", "{}")),
        (DashAct::Exit, ("POST", "/api/exit", "{}")),
        (DashAct::UpdateCheck, ("POST", "/api/update/check", "{}")),
        (DashAct::UpdateInstall, ("POST", "/api/update/install", "{}")),
        (DashAct::GeminiOpen, ("POST", "/api/gemini/open", "{}")),
        (DashAct::GeminiModel(s("gemini-2.5-pro")), ("POST", "/api/gemini/model", r#"{"model":"gemini-2.5-pro"}"#)),
        (DashAct::GeminiRemove, ("DELETE", "/api/gemini", "{}")),
    ];
    for (a, (m, p, b)) in cases {
        assert_eq!(one(a), (m, s(p), s(b)));
    }
    // A card's ✕: the Claude Code login first, then the saved Desktop sign-in.
    let both = request(&DashAct::Remove { cli: Some(s("a2")), desk: Some(s("u-dev")) });
    let paths: Vec<_> = both.iter().map(|r| (r.0, r.1.as_str())).collect();
    assert_eq!(paths, [("DELETE", "/api/accounts/a2"), ("DELETE", "/api/desktop/u-dev")]);
    assert_eq!(request(&DashAct::Remove { cli: None, desk: Some(s("u-x")) }).len(), 1);
    assert!(request(&DashAct::Remove { cli: None, desk: None }).is_empty());
}

#[test]
fn every_confirm_word_for_word() {
    let m = get("both");
    let ask = |a: DashAct| confirm(&a, &m);
    let restart = |who: &str| Some(format!("Claude Desktop will restart signed in as {who}. Any reply in progress is cut off. Continue?"));
    assert_eq!(ask(DashAct::DeskSwitch(s("u-dev"))), restart("Work laptop"));
    assert_eq!(ask(DashAct::DeskSwitch(s("u-lead"))), restart("lead@example.com"));
    assert_eq!(ask(DashAct::DeskSwitch(s("u-3f2a91bc77"))), restart("Account 3f2a91bc"));
    assert_eq!(ask(DashAct::DeskSwitch(s("u-gone"))), restart("u-gone"));
    let first = |who: &str| Some(format!("Claude Desktop will restart signed out. Any reply in progress is cut off. Then sign in there with {who}. Continue?"));
    assert_eq!(ask(DashAct::DeskAdd(s(""))), first("the account to add"));
    assert_eq!(ask(DashAct::DeskAdd(s("qa@example.com"))), first("qa@example.com"));
    assert_eq!(ask(DashAct::Remove { cli: Some(s("a2")), desk: None }).unwrap(), "Remove this account from the app? (Your Claude account is not deleted.)");
    assert_eq!(ask(DashAct::Exit).unwrap(), "Close Smartlog Claude Auto Switch? Usage checks and auto-switch stop until you open it again.");
    assert_eq!(ask(DashAct::GeminiRemove).unwrap(), "Remove the Gemini access code from this computer? Claude Code on Gemini stops working until you add one again.");
    assert_eq!(confirm(&DashAct::UpdateInstall, &get("update")).unwrap(), "Install Smartlog Claude Auto Switch 1.9.0 now? The app restarts in a moment.");
    let none = [
        DashAct::Activate(s("a2")), DashAct::Check(s("a2")), DashAct::Toggle(s("a2"), true), DashAct::SignIn(s("")),
        DashAct::DeskAuto(s("u-dev"), false), DashAct::DeskName(s("u-dev"), s("x")), DashAct::Settings(json!({})),
        DashAct::Refresh, DashAct::UpdateCheck, DashAct::GeminiOpen, DashAct::GeminiModel(s("x")),
    ];
    for a in none {
        assert_eq!(ask(a.clone()), None, "{a:?}");
    }
}

fn labels(v: &[MenuItem]) -> Vec<&str> {
    v.iter().map(|i| i.label.as_str()).collect()
}

#[test]
fn switch_menus_on_both_and_two() {
    let b = get("both");
    let cli = menu(MenuKind::SwitchCli, &b);
    assert_eq!(labels(&cli), ["dev@example.com · 5-hour 12% · weekly 35%", "qa@example.com · 5-hour 0% · weekly 71% · auto-switch off"]);
    assert_eq!(cli[0].act, Some(DashAct::Activate(s("a00000000002"))));
    let desk = menu(MenuKind::SwitchDesk, &b);
    assert_eq!(labels(&desk), ["Work laptop · 5-hour 12% · weekly 35%", "qa@example.com · first time: sign in once", "Account 3f2a91bc · sign-in expired: sign in again"]);
    let acts: Vec<_> = desk.iter().map(|i| i.act.clone()).collect();
    assert_eq!(acts, [Some(DashAct::DeskSwitch(s("u-dev"))), Some(DashAct::DeskAdd(s("qa@example.com"))), Some(DashAct::DeskAdd(s("Account 3f2a91bc")))]);
    // Desktop restarting: the same lines, greyed out.
    let t = get("two");
    let desk = menu(MenuKind::SwitchDesk, &t);
    assert_eq!(labels(&desk)[0], "lead@example.com · 5-hour 41% · weekly 63%");
    assert_eq!(desk.len(), 3);
    assert!(desk.iter().all(|i| i.act.is_none() && !i.checked));
    assert_eq!(menu(MenuKind::SwitchCli, &t).len(), 2);
    assert!(menu(MenuKind::SwitchDesk, &get("demo")).is_empty());
    assert_eq!(menu(MenuKind::SwitchCli, &get("demo")).len(), 5);
    assert!(menu(MenuKind::SwitchCli, &get("empty")).is_empty());
}

#[test]
fn gemini_model_menu() {
    let mut m = get("update");
    let v = menu(MenuKind::GeminiModel, &m);
    assert_eq!(labels(&v), ["gemini-2.5-flash", "gemini-2.5-flash-lite", "gemini-2.5-pro (may cost money)", "gemini-3-pro-preview (may cost money)"]);
    assert_eq!(v.iter().map(|i| i.checked).collect::<Vec<_>>(), [true, false, false, false]);
    assert_eq!(v[2].act, Some(DashAct::GeminiModel(s("gemini-2.5-pro"))));
    assert_eq!(v[0].act, None, "the model in use sends nothing");
    m.gemini.as_mut().unwrap().model = s("gemini-x-pro");
    let v = menu(MenuKind::GeminiModel, &m);
    assert_eq!((v.len(), v[0].label.as_str(), v[0].checked, v[0].act.is_none()), (5, "gemini-x-pro (may cost money)", true, true));
    assert!(menu(MenuKind::GeminiModel, &get("both")).is_empty());
}

#[test]
fn a_setting_goes_alone_its_group_filled_when_sent() {
    let m = get("two");
    assert_eq!(setting("threshold", 90.into()), DashAct::Settings(json!({ "threshold": 90 })));
    assert_eq!(setting("autoUpdate", false.into()), DashAct::Settings(json!({ "autoUpdate": false })));
    assert_eq!(setting_value(&m.settings, "weekThreshold"), json!(99));
    assert_eq!(setting_value(&m.settings, "nope"), Value::Null);
}

#[test]
fn commit_sends_what_is_typed() {
    let m = get("both");
    let p = m.settings.clone();
    let num = |k: &'static str, t: &str| match commit(&FieldId::Setting(k), t, &m, &p) {
        Some(DashAct::Settings(b)) => Some(b[k].as_i64().unwrap()),
        None => None,
        other => panic!("{other:?}"),
    };
    assert_eq!(num("threshold", "90"), Some(90));
    assert_eq!(num("threshold", " 72.6 "), Some(72), "its whole part, as the app keeps it");
    assert_eq!(num("threshold", "95"), None, "unchanged");
    assert_eq!(num("threshold", "95.4"), None, "the same whole number");
    for bad in ["", "abc", "NaN", "inf", "1,5"] {
        assert_eq!(num("threshold", bad), None, "{bad}");
    }
    // Out of the box's limits: sent, so the app's own words say why it is refused.
    assert_eq!((num("threshold", "40"), num("weekThreshold", "101")), (Some(40), Some(101)));
    assert_eq!((num("lowMin", "0"), num("idleMax", "500"), num("midPct", "-3"), num("weekHighPct", "250")), (Some(0), Some(500), Some(-3), Some(250)));
    assert_eq!(commit(&FieldId::Setting("autoSwitch"), "1", &m, &p), None, "no box");
    // Unchanged from what shows (a value sent and not yet seen back).
    let mut shown = p.clone();
    shown.low_min = 20;
    assert_eq!(commit(&FieldId::Setting("lowMin"), "20", &m, &shown), None);
    assert_eq!(commit(&FieldId::Setting("lowMin"), "15", &m, &shown), Some(setting("lowMin", 15.into())));
    let ren = |u: &str, t: &str| commit(&FieldId::Rename(s(u)), t, &m, &p);
    assert_eq!(ren("u-dev", " Work laptop "), None);
    assert_eq!(ren("u-lead", "lead@example.com"), None);
    assert_eq!(ren("u-dev", "  Home "), Some(DashAct::DeskName(s("u-dev"), s("Home"))));
    assert_eq!(ren("u-dev", ""), Some(DashAct::DeskName(s("u-dev"), s(""))));
    assert_eq!(ren("u-gone", "x"), Some(DashAct::DeskName(s("u-gone"), s("x"))));
}
