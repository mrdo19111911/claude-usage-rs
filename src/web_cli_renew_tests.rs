// Claude Code's sign-in renewed by itself, on the page (docs/specs/cli-renew.md, "On the
// page"): a Settings checkbox under the Claude Desktop one, read from `settings.renewCli`
// (missing = on), sent like the others; the card's label while it runs; Help explains both.

use super::asset;

const LABEL: &str = "Keep Claude Code's sign-in renewed (when it runs out, Claude Code sends \"hi\", hidden; this also starts the 5-hour window)";

fn js(name: &str) -> &'static str {
    asset(&format!("/js/{name}")).expect("served").0
}

#[test]
fn the_settings_card_has_the_checkbox_right_under_the_desktop_one() {
    let p = asset("/").unwrap().0;
    let desk = p.find("id=\"renewDesktop\"").expect("the Desktop checkbox");
    let cli = p.find("<input type=\"checkbox\" id=\"renewCli\">").expect("a checkbox");
    assert!(desk < cli && cli < p.find("id=\"updRow\"").unwrap(), "under it, in Settings");
    assert!(!p[desk..cli].contains("<input"), "nothing between the two");
    let label = &p[cli..cli + p[cli..].find("</label>").unwrap()];
    assert!(label.contains(LABEL), "labelled: {label}");
}

#[test]
fn the_checkbox_shows_the_setting_and_a_change_is_sent() {
    assert!(js("settings.js").contains("$('#renewCli').checked = s.renewCli !== false"));
    let m = js("main.js");
    let lp = m.find("for (const id of [").expect("the settings loop");
    let list = &m[lp..lp + m[lp..].find(']').unwrap()];
    assert!(list.contains("'renewCli'"), "has its onchange: {list}");
    let body = &m[lp..lp + m[lp..].find("}) }));").unwrap()];
    assert!(body.contains("renewCli: $('#renewCli').checked"), "sent");
}

#[test]
fn while_it_runs_the_card_says_the_figures_are_being_updated() {
    let t = js("tidy.js");
    assert!(t.contains("errorLabel(a.error, a.renewing)"), "the card passes what runs now");
    let i = t.find("if (renewing) return").expect("its own label");
    let line = &t[i..i + t[i..].find('\n').unwrap()];
    assert!(line.contains("label: '⏳ Updating the figures…'"), "{line}");
    assert!(line.contains("say: 'Claude Code is renewing its sign-in in the background. It sends \"hi\", which also starts the 5-hour window.'"), "{line}");
    assert!(!line.contains("todo") && !line.contains("steps"), "a button: it goes away by itself: {line}");
    // Only in place of "Old figures": the other errors keep their labels.
    let cond = t.find("if (t.includes('renews') || t.includes('token expired')) {").expect("the old figures");
    assert!(cond < i && i < t.find("Old figures: open Claude Code to update").unwrap(), "checked before the steps");
    assert!(!t[cond..i].contains('}'), "inside that branch");
    assert_eq!(t.matches("if (renewing)").count(), 1, "nowhere else");
}

#[test]
fn help_explains_both_labels() {
    let h = asset("/help.html").unwrap().0;
    let para = |label: &str| -> &str {
        let i = h.find(&format!("<p><b>{label}</b>")).unwrap_or_else(|| panic!("Help explains {label}"));
        &h[i..i + h[i..].find("</p>").unwrap()]
    };
    assert!(para("Updating the figures…").contains("goes away by itself"));
    let old = para("Old figures: open Claude Code to update");
    for s in ["The app first tries by itself", "runs Claude Code hidden for a few seconds", "send \"hi\"", "starts the 5-hour window",
        "did not work", "turned off in Settings", "<b>Check now</b> tries again at once"] {
        assert!(old.contains(s), "Help says: {s}");
    }
    assert!(!h.contains("changes nothing"), "gone: Check now makes it try again");
}
