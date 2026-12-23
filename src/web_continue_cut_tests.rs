// "Go on by themselves" on the page (docs/specs/continue-cut.md): a checkbox under the chat
// list one, off when missing, sent like the others; Help says what it costs.

use super::asset;

#[test]
fn the_checkbox_is_under_the_chat_list_one_shown_and_sent() {
    let text = |p: &str| asset(p).expect("served").0;
    let p = text("/");
    let (share, cut) = (p.find("id=\"shareDesktopSessions\"").unwrap(), p.find("<input type=\"checkbox\" id=\"continueCut\">").expect("a checkbox"));
    assert!(share < cut && cut < p.find("id=\"renewDesktop\"").unwrap());
    assert!(text("/js/settings.js").contains("$('#continueCut').checked = s.continueCut === true"), "off when missing");
    let m = text("/js/main.js");
    assert!(m.contains("'renewCli', 'continueCut']") && m.contains("continueCut: $('#continueCut').checked"));
    let h = text("/help.html");
    assert!(h.contains("the limits of the account <b>Claude Code</b> uses") && h.contains("would ask for your permission is refused"));
}
