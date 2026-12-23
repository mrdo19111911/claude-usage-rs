// The polling settings on the page (docs/specs/check-schedule.md, "Settings"): tier minutes
// and percentages with the other settings; "check other accounts" and the idle minutes in a
// collapsed "Advanced settings" section.

use super::asset;

fn page() -> &'static str {
    asset("/").unwrap().0
}

fn js(name: &str) -> &'static str {
    asset(&format!("/js/{name}")).expect("served").0
}

const IDS: [&str; 10] = ["forecast", "lowMin", "midMin", "highMin", "midPct", "highPct", "weekHighPct", "pollOthers", "idleMin", "idleMax"];

#[test]
fn tier_fields_are_visible_in_settings_and_the_rest_is_in_collapsed_advanced() {
    let p = page();
    let adv = p.find("<details class=\"adv\" id=\"advPoll\">").expect("an Advanced settings section");
    assert!(!p[adv..adv + 60].contains("open"), "collapsed by default");
    assert!(p[adv..].contains("<summary>Advanced settings</summary>"));
    let end = adv + p[adv..].find("</details>").unwrap();
    let (auto, upd) = (p.find("id=\"autoSwitch\"").unwrap(), p.find("id=\"updRow\"").unwrap());
    for id in ["forecast", "lowMin", "midMin", "highMin", "midPct", "highPct", "weekHighPct"] {
        let i = p.find(&format!("id=\"{id}\"")).unwrap_or_else(|| panic!("{id} on the page"));
        assert!(auto < i && i < adv, "{id}: in Settings, outside the Advanced section");
    }
    for id in ["pollOthers", "idleMin", "idleMax"] {
        let i = p.find(&format!("id=\"{id}\"")).unwrap_or_else(|| panic!("{id} on the page"));
        assert!(adv < i && i < end && end < upd, "{id}: inside Advanced settings");
    }
}

#[test]
fn the_fields_have_the_allowed_ranges_and_plain_labels() {
    let p = page();
    assert!(p.contains("id=\"lowMin\" min=\"1\" max=\"120\""));
    assert!(p.contains("id=\"midPct\" min=\"1\" max=\"100\""));
    assert!(p.contains("id=\"weekHighPct\" min=\"1\" max=\"100\""));
    assert!(p.contains("or weekly use reaches"));
    assert!(!p.contains("of the 5-hour or weekly limit"), "the old max() wording is gone");
    assert!(p.contains("Check the account in use every"));
    assert!(p.contains("Predict use between checks") && p.contains("with prediction off: every"));
    assert!(p.contains("Also check the other accounts by themselves"));
    assert!(p.contains("Check now") || p.contains("Check all now"), "says Check now still covers all");
}

#[test]
fn shown_from_the_state_and_sent_on_change() {
    let (s, m) = (js("settings.js"), js("main.js"));
    for id in IDS {
        assert!(s.contains(id), "settings.js shows {id}");
        assert!(m.contains(&format!("'{id}'")), "main.js sends {id}");
    }
    assert!(m.contains("/api/settings"));
}

#[test]
fn the_old_help_rule_is_replaced_by_the_configurable_one() {
    let help = asset("/help.html").unwrap().0;
    assert!(help.contains("every 15 minutes") && help.contains("every 7 minutes") && help.contains("every minute"));
    assert!(help.contains("Settings"));
    assert!(help.contains("5-hour") && help.contains("98%"), "help: tiers by the 5-hour use, weekly from 98%");
}

#[test]
fn a_far_off_next_check_is_not_shown() {
    assert!(js("rows.js").contains("a.nextCheck < t + 24 * 36e5"));
}

// docs/specs/check-forecast.md: on when an older state says nothing; the estimate is marked.
#[test]
fn prediction_is_on_by_default_and_its_figure_is_marked() {
    assert!(js("settings.js").contains("$('#forecast').checked = s.forecast !== false;"));
    let card = js("card.js");
    assert!(card.contains("title=\"Estimated; last check ${100 - w.u}% left\""));
    assert!(card.contains("${e ? '~' : ''}${100 - u}% left</b>"));
    assert!(card.contains("est != null && w.resetsAt"), "not once the window has reset");
}
