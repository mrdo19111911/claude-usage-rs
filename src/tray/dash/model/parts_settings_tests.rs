use super::*;

const NOW: i64 = 1_797_671_455_260;

#[test]
fn every_box_and_checkbox_has_a_setting() {
    let rows = SETTINGS_ROWS.iter().chain([&SETTINGS_ADV_ROW]);
    let bits: Vec<Bit> = rows.flat_map(|r| r.iter().flat_map(|l| l.iter().copied())).collect();
    let fields: Vec<&str> = bits.iter().filter_map(|b| if let Bit::Field(k) = b { Some(*k) } else { None }).collect();
    let mut sorted = fields.clone();
    sorted.sort();
    let mut want = FIELDS.to_vec();
    want.sort();
    assert_eq!(sorted, want, "each box once");
    let m = get("both");
    for k in FIELDS {
        assert!(field_limits(k).is_some() && setting_value(&m.settings, k).is_i64(), "{k}");
    }
    let checks = bits.iter().filter_map(|b| if let Bit::Check(k) = b { Some(*k) } else { None });
    assert_eq!(checks.clone().count(), 7);
    for k in checks.chain(["autoUpdate"]) {
        assert!(setting_value(&m.settings, k).is_boolean(), "{k}");
    }
}

#[test]
fn boxes_checkboxes_and_events() {
    let (b, t) = (get("both").settings, get("two").settings);
    assert_eq!((field_text(&b, "threshold"), field_text(&b, "lowMin"), field_text(&b, "nope")), ("95".into(), "15".into(), String::new()));
    assert!(check_on(&b, "autoSwitch") && !check_on(&t, "autoSwitch") && !check_on(&b, "pollOthers") && check_on(&b, "forecast"));
    assert_eq!(check_act("autoUpdate"), DashAct::Flip("autoUpdate"));
    assert_eq!(request(&check_act("pollOthers")), vec![], "made a change at the click");
    let t0 = 1_797_663_900_000 - local_offset(1_797_663_900_000);
    assert_eq!(event_line(&Event { t: t0, msg: "Switched".into() }), "07:05 — Switched");
}

#[test]
fn usage_log_row() {
    assert_eq!(log_line(&get("demo")), None, "never in the demo");
    assert_eq!(log_line(&get("empty")), Some("· nothing yet".into()));
    let e = get("errors");
    let since = e.usage_log.as_ref().unwrap().since.unwrap();
    assert_eq!(log_line(&e), Some(format!("· 1,234 records since {}", day_month(since))));
    let mut none = e.clone();
    none.usage_log = None;
    assert_eq!(log_line(&none), None);
}

fn text(x: &str) -> UpdBit {
    UpdBit::Text(x.into())
}

#[test]
fn update_words() {
    assert_eq!(upd_line(&get("both"), NOW), [text("Up to date · checked 1 h ago")]);
    assert_eq!(upd_line(&get("errors"), NOW), [UpdBit::Err("GitHub could not be reached".into()), text(" · checked 5 min ago")]);
    let url = "https://github.com/example/scas/releases/tag/v1.9.0";
    let mut u = get("update");
    assert_eq!(upd_line(&u, NOW), [text("Version 1.9.0 available"), text(" · "), UpdBit::Link(say::WHATS_NEW, url.into())]);
    u.update.error = Some("The setup did not run".into());
    assert_eq!(upd_line(&u, NOW)[4], UpdBit::Err("The setup did not run".into()));
    u.update.url = Some("http://example.com".into());
    assert_eq!(upd_line(&u, NOW).len(), 3, "no plain-http link");
    assert_eq!(upd_line(&get("empty"), NOW), [text("Checking…")]);
    assert_eq!(upd_line(&get("demo"), NOW), [text("Never checked")]);
    let mut m = get("both");
    m.update.status = "idle".into();
    assert_eq!(upd_line(&m, NOW), [text("Last checked 1 h ago")]);
    m.update.status = "downloading".into();
    assert_eq!(upd_line(&m, NOW), [text("Downloading 1.8.1…")]);
    m.update.latest = None;
    assert_eq!(upd_line(&m, NOW), [text("Downloading the update…")]);
    m.update.status = "installing".into();
    assert_eq!(upd_line(&m, NOW), [text("Installing… the app will restart")]);
    m.update.status = "error".into();
    m.update.checked_at = None;
    assert_eq!(upd_line(&m, NOW), [UpdBit::Err("The update check failed".into())]);
}

#[test]
fn update_buttons() {
    let mut u = get("update");
    assert_eq!(upd_offer(&u), Some("1.9.0"));
    assert_eq!(upd_click(&u), Target::Act(DashAct::UpdateInstall));
    assert!(!upd_busy(&u) && upd_busy(&get("empty")));
    u.can_install_updates = false;
    assert_eq!(upd_click(&u), Target::Link("https://github.com/example/scas/releases/tag/v1.9.0".into()));
    u.update.url = None;
    assert_eq!(upd_click(&u), Target::None);
    u.demo = true;
    assert_eq!(upd_offer(&u), None);
    assert_eq!(upd_offer(&get("both")), None);
}

#[test]
fn gemini_ready_words() {
    let mut g = get("update").gemini.unwrap();
    assert!(gem_all_free(&g));
    assert_eq!(gem_command(&g), "cgemini");
    g.fast_model = Some("gemini-2.5-pro".into());
    assert!(!gem_all_free(&g));
    g.fast_model = None;
    assert!(gem_all_free(&g));
    g.model = "gemini-2.5-pro".into();
    assert!(!gem_all_free(&g));
    g.command = String::new();
    assert_eq!(gem_command(&g), "cgemini");
}
