// Tests of Claude Desktop account names (docs/specs/desktop-names.md): renaming on the
// card, going back to the automatic name, and automatic names taking a noted email.

use super::*;
use crate::usage_log::tests::{temp_dir, test_app};

const U1: &str = "539a23b5-0000-4000-8000-000000000001";
const U2: &str = "77aa11bb-0000-4000-8000-000000000002";

fn desk(uuid: &str, label: &str, named: bool) -> DesktopAccount {
    DesktopAccount { uuid: uuid.into(), label: label.into(), auto: false, named }
}

fn app_with(tag: &str, entries: Vec<DesktopAccount>) -> (App, PathBuf) {
    let dir = temp_dir(tag);
    let app = test_app(&dir);
    app.st.lock().unwrap().desktop = entries;
    (app, dir)
}

fn entry(app: &App, uuid: &str) -> (String, bool) {
    let st = app.st.lock().unwrap();
    let d = st.desktop.iter().find(|d| d.uuid == uuid).unwrap();
    (d.label.clone(), d.named)
}

#[test]
fn rename_trims_saves_and_logs() {
    let (app, dir) = app_with("rename", vec![desk(U1, "Account 539a23b5", false)]);
    app.set_desktop_label(U1, "  Work laptop  ").unwrap();
    assert_eq!(entry(&app, U1), ("Work laptop".into(), true));
    let saved = fs::read_to_string(dir.join("state.json")).expect("saved");
    assert!(saved.contains("\"named\":true") || saved.contains("\"named\": true"), "named is saved");
    assert!(app.st.lock().unwrap().events[0].msg.contains("Work laptop"), "logged");
}

#[test]
fn empty_name_goes_back_to_the_noted_email_or_account_uuid() {
    let (app, dir) = app_with("reset", vec![desk(U1, "Mine", true), desk(U2, "Other", true)]);
    assert!(note_session(&dir, U1, "a@example.com"));
    app.set_desktop_label(U1, "   ").unwrap();
    assert_eq!(entry(&app, U1), ("a@example.com".into(), false));
    app.set_desktop_label(U2, "").unwrap();
    assert_eq!(entry(&app, U2), ("Account 77aa11bb".into(), false));
}

#[test]
fn names_that_may_not_be_kept_are_refused() {
    let (app, _dir) = app_with("refuse", vec![desk(U1, "Account 539a23b5", false)]);
    assert!(app.set_desktop_label(U1, &"x".repeat(MAX_LABEL + 1)).is_err(), "too long");
    assert!(app.set_desktop_label(U1, "two\nlines").is_err(), "line break");
    assert!(app.set_desktop_label(U1, "tab\there").is_err(), "control char");
    assert_eq!(entry(&app, U1), ("Account 539a23b5".into(), false), "unchanged");
    // MAX_LABEL counts characters, not bytes.
    app.set_desktop_label(U1, &"é".repeat(MAX_LABEL)).unwrap();
    assert!(entry(&app, U1).1);
}

#[test]
fn unknown_account_is_an_error() {
    let (app, _dir) = app_with("unknown", vec![desk(U1, "Account 539a23b5", false)]);
    assert!(app.set_desktop_label(U2, "Name").is_err());
}

#[test]
fn refresh_upgrades_automatic_names_only() {
    let (app, dir) = app_with("refresh", vec![desk(U1, "Account 539a23b5", false), desk(U2, "Home", true)]);
    let mut st = app.st.lock().unwrap();
    assert!(!app.refresh_desktop_labels(&mut st), "nothing noted yet");
    assert!(note_session(&dir, U1, "a@example.com"));
    assert!(note_session(&dir, U2, "b@example.com"));
    assert!(app.refresh_desktop_labels(&mut st));
    assert_eq!(st.desktop[0].label, "a@example.com");
    assert!(!st.desktop[0].named, "still automatic");
    assert_eq!(st.desktop[1].label, "Home", "a name you gave stays");
    assert!(!app.refresh_desktop_labels(&mut st), "already up to date");
}

#[test]
fn old_state_without_named_still_loads() {
    let d: DesktopAccount = serde_json::from_str(&format!(r#"{{"uuid":"{U1}","label":"a@example.com","auto":true}}"#)).unwrap();
    assert!(!d.named && d.auto);
}

#[test]
fn state_json_says_whether_it_was_named() {
    let (app, _dir) = app_with("public", vec![desk(U1, "Work", true)]);
    let s: Value = serde_json::from_str(&app.public_state()).unwrap();
    assert_eq!(s["desktop"]["accounts"][0]["named"], json!(true));
    assert_eq!(s["desktop"]["accounts"][0]["label"], json!("Work"));
}

// The real request handler (server.rs) on a free port.
fn serve(entries: Vec<DesktopAccount>) -> (Arc<App>, u16) {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let port = server.server_addr().to_ip().unwrap().port();
    let mut app = test_app(&temp_dir("route"));
    app.port = port;
    app.st.lock().unwrap().desktop = entries;
    let app = Arc::new(app);
    let a = app.clone();
    thread::spawn(move || {
        for rq in server.incoming_requests() {
            let a = a.clone();
            thread::spawn(move || handle(&a, rq));
        }
    });
    (app, port)
}

fn post(port: u16, path: &str, page: bool, body: &str) -> (u16, String) {
    let mut rq = ureq::post(&format!("http://127.0.0.1:{port}{path}"));
    if page {
        rq = rq.set("X-CUD", "1");
    }
    match rq.send_string(body) {
        Ok(r) | Err(ureq::Error::Status(_, r)) => (r.status(), r.into_string().unwrap_or_default()),
        Err(e) => panic!("{e}"),
    }
}

#[test]
fn the_name_route_renames_and_answers_the_state() {
    let (app, port) = serve(vec![desk(U1, "Account 539a23b5", false)]);
    let (code, text) = post(port, &format!("/api/desktop/{U1}/name"), true, r#"{"label":"Laptop"}"#);
    assert_eq!(code, 200, "{text}");
    let s: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(s["desktop"]["accounts"][0]["label"], json!("Laptop"));
    assert_eq!(s["desktop"]["accounts"][0]["named"], json!(true));
    // Not from the page: refused, unchanged.
    assert_eq!(post(port, &format!("/api/desktop/{U1}/name"), false, r#"{"label":"X"}"#).0, 403);
    // No label, a refused name, an unknown account: 400; not an account id: 404.
    assert_eq!(post(port, &format!("/api/desktop/{U1}/name"), true, "{}").0, 400);
    assert_eq!(post(port, &format!("/api/desktop/{U1}/name"), true, r#"{"label":"a\nb"}"#).0, 400);
    assert_eq!(post(port, &format!("/api/desktop/{U2}/name"), true, r#"{"label":"X"}"#).0, 400);
    assert_eq!(post(port, "/api/desktop/nope/name", true, r#"{"label":"X"}"#).0, 404);
    assert_eq!(entry(&app, U1), ("Laptop".into(), true));
}

#[test]
fn the_card_has_a_rename_button_that_posts_the_name() {
    let js = |n: &str| crate::web::asset(&format!("/js/{n}")).unwrap().0;
    let (card, main) = (js("card.js"), js("main.js"));
    assert!(card.contains("data-dname=") && card.contains("✎"), "✎ on the card");
    assert!(card.contains("function deskName(d) { return d.named ? d.label : d.email || d.label; }"));
    assert!(main.contains("closest('[data-dname]')") && main.contains("function renameDesk("));
    assert!(main.contains("/api/desktop/${uuid}/name") && main.contains("prompt("));
    for f in ["card.js", "sides.js", "main.js"] {
        assert!(!js(f).contains("d.email || d.label)"), "{f}: a given name comes first (deskName)");
    }
}
