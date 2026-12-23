use super::super::super::samples::get;
use super::*;

fn s(x: &str) -> String {
    x.to_string()
}

#[test]
fn panels_in_use_now() {
    let b = get("both");
    let p = panels(&b);
    assert_eq!((p.cur.map(|a| a.id.as_str()), p.found, p.dcur.map(|d| d.uuid.as_str()), p.same), (Some("a00000000001"), true, Some("u-lead"), true));
    assert!(std::ptr::eq(p.da.unwrap(), p.cur.unwrap()));
    let t = get("two");
    let p = panels(&t);
    assert_eq!((p.dcur.map(|d| d.uuid.as_str()), p.da.map(|a| a.id.as_str()), p.same), (Some("u-dev"), Some("a00000000002"), false));
    let d = get("demo");
    let p = panels(&d);
    assert_eq!((p.found, p.dcur, p.da, p.same), (false, None, None, false));
    assert!(panels(&get("empty")).cur.is_none());
}

#[test]
fn notes_of_both_apps() {
    let restart = "Switching restarts Claude Desktop; any reply in progress is cut off.";
    let b = get("both");
    assert_eq!(code_note(&b), (s("Auto-switch at 95% (5-hour) or 99% (weekly)"), s("Auto-switch moves it to another account at 95% (5-hour) or 99% (weekly).")));
    assert_eq!(desk_note(&b), (s("Auto-switch at 98% · switching restarts the app"), format!("Auto-switch moves it at 98% (5-hour or weekly), to accounts that allow auto-switch. {restart}")));
    let t = get("two");
    assert_eq!(code_note(&t), (s("Auto-switch is off"), s("Auto-switch is off: Claude Code stays on its account.")));
    assert_eq!(desk_note(&t).0, "Restarting on the new account…");
    let mut off = t.clone();
    off.desktop.switching = false;
    assert_eq!(desk_note(&off), (s("Auto-switch is off · switching restarts the app"), format!("Auto-switch is off. {restart}")));
    let mut demo = get("demo");
    assert_eq!(desk_note(&demo).0, say::DESK_NOT_FOUND);
    demo.desktop.found = true;
    assert_eq!(desk_note(&demo).1, say::DESK_NOT_FOUND, "never in the demo");
    demo.desktop.supported = false;
    assert_eq!(desk_note(&demo).0, say::DESK_WINDOWS_ONLY);
}

#[test]
fn desktop_wait_line_and_add_buttons() {
    assert_eq!(desk_wait(&get("two")), Some((say::DESK_RESTARTING, String::new(), "")));
    let mut b = get("both");
    assert_eq!(desk_wait(&b), None);
    b.desktop.expect = Some(s("qa@example.com"));
    assert_eq!(desk_wait(&b), Some(("Claude Desktop is open and signed out: sign in there with ", s("qa@example.com"), ".")));
    assert_eq!((add_buttons(&get("demo")), add_buttons(&get("both")), add_buttons(&get("two"))), ((false, false), (true, true), (true, false)));
}

#[test]
fn a_cards_name_and_remove() {
    let m = get("both");
    let r = rows(&m, m.now);
    let rm: Vec<_> = r.iter().map(|r| remove_act(&m, r.a, r.d)).collect();
    let rm_of = |cli: Option<&str>, desk: Option<&str>| Some(DashAct::Remove { cli: cli.map(s), desk: desk.map(s) });
    assert_eq!(rm, [None, rm_of(Some("a00000000002"), Some("u-dev")), rm_of(Some("a00000000003"), None), rm_of(None, Some("u-3f2a91bc77"))]);
    let in_use: Vec<_> = r.iter().map(|r| card_in_use(&m, r.a, r.d)).collect();
    assert_eq!(in_use, [true, false, false, false]);
    let tips: Vec<_> = r.iter().map(|r| name_tip(r.a, r.d)).collect();
    assert_eq!(tips, [None, Some(s("dev@example.com")), None, None]);
    let mut demo = m.clone();
    demo.demo = true;
    assert_eq!(remove_act(&demo, None, r[3].d), None, "no Desktop removal in the demo");
}

#[test]
fn the_two_logins_of_a_card() {
    let m = get("both");
    let r = rows(&m, m.now);
    let cli: Vec<_> = r.iter().map(|r| cli_login(&m, r.a, r.d)).collect();
    assert!(cli[0].on && cli[0].label == say::SWITCH_TO_THIS);
    assert_eq!(cli[0].auto, Some((true, DashAct::Toggle(s("a00000000001"), false), say::AUTO_CODE_TIP)));
    assert_eq!(cli[2].auto.as_ref().map(|x| x.1.clone()), Some(DashAct::Toggle(s("a00000000003"), true)));
    assert_eq!((cli[3].act.clone(), cli[3].label, cli[3].no_auto, cli[3].on), (Some(DashAct::SignIn(s(""))), say::SIGN_IN, say::NOT_SIGNED_YET, false));
    let desk: Vec<_> = r.iter().map(|r| desk_login(&m, r.a, r.d)).collect();
    assert!(desk[0].on && desk[0].until == Some(1_798_103_455_260));
    assert_eq!(desk[0].auto, Some((true, DashAct::DeskAuto(s("u-lead"), false), say::AUTO_DESK_TIP)));
    assert_eq!((desk[1].on, desk[1].act.clone()), (false, Some(DashAct::DeskSwitch(s("u-dev")))));
    assert_eq!((desk[2].act.clone(), desk[2].label, desk[2].no_auto), (Some(DashAct::DeskAdd(s("qa@example.com"))), say::SIGN_IN_HERE, say::AFTER_FIRST));
    assert_eq!((desk[3].act.clone(), desk[3].label, desk[3].no_auto, desk[3].auto.is_none()), (Some(DashAct::DeskAdd(s(""))), say::SIGN_IN_AGAIN, say::EXPIRED_SKIPPED, true));
    assert!(desk.iter().all(|l| !l.busy));
    let t = get("two");
    assert!(rows(&t, t.now).iter().all(|r| desk_login(&t, r.a, r.d).busy));
    let d = get("demo");
    assert_eq!(desk_login(&d, d.accounts.first(), None).label, say::NOT_IN_DEMO);
    let e = get("errors");
    let l = desk_login(&e, e.accounts.first(), None);
    assert_eq!((l.label, l.act), (say::DESK_NOT_INSTALLED, None));
}

#[test]
fn bars_panes_and_chips() {
    let now = 1_000_000_000_000;
    let w = UseWin { u: 41, resets_at: Some(now + 2 * 3_600_000) };
    assert_eq!(bar_left(&w, now, true), (s("59% left"), format!(" · resets {}", reset_label(now + 2 * 3_600_000, now))));
    assert_eq!(bar_left(&w, now, false), (s("59% left"), s("")));
    assert_eq!(bar_left(&UseWin { u: 0, resets_at: None }, now, true), (s("100% left"), s(" · no use yet")));
    assert_eq!(bar_left(&UseWin { u: 90, resets_at: Some(now - 1) }, now, true), (s("100% left"), s(" · no use yet")), "reset has passed");
    assert_eq!(pane_left(&w, now), (s("59% left"), s(" · in 2h00m")));
    assert_eq!(pane_left(&UseWin { u: 7, resets_at: None }, now), (s("93% left"), s(" · no use yet")));
    let chip = Scoped { name: s("Fable"), u: 33, resets_at: Some(now + 60_000) };
    assert_eq!(chip_tip(&chip, now), format!("Fable weekly limit · resets {}", reset_label(now + 60_000, now)));
    assert_eq!(chip_tip(&Scoped { resets_at: None, ..chip }, now), "Fable weekly limit");
}

#[test]
fn an_estimate_is_marked_until_the_window_resets() {
    let (m, both) = (get("two"), get("both"));
    let a = &m.accounts[0];
    assert_eq!(pane_est(a, m.now), Some((44, s("~56% left"), s("Estimated; last check 59% left"))));
    assert_eq!(pane_est(&both.accounts[0], both.now), None);
    let reset = a.usage.as_ref().unwrap().five.resets_at.unwrap();
    assert_eq!(pane_est(a, reset), None);
}

#[test]
fn table_view_rows() {
    let m = get("both");
    let a = &m.accounts[0];
    let t = table_rows(a, m.now);
    assert_eq!(t[0], (m.now, 41, 63));
    assert!(t.len() <= 40 && t.len() > 1);
    assert_eq!(t[1], *a.history.last().unwrap());
    let start = a.usage.as_ref().unwrap().week.resets_at.unwrap() - 7 * 86_400_000;
    assert!(t.windows(2).all(|p| p[0].0 >= p[1].0) && t.iter().all(|p| p.0 >= start));
    let bare = Acct { usage: None, ..a.clone() };
    assert!(table_rows(&bare, m.now).is_empty());
    let sat = 1_797_663_900_000 - local_offset(1_797_663_900_000);
    assert_eq!(table_time(sat), "Sat 07:05");
}

#[path = "parts_settings_tests.rs"]
mod settings;
