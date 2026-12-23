// Tests of renew.rs (docs/specs/modules.md, "A renewed sign-in is kept at once").

use super::*;
use crate::usage_log::tests::{account, test_app};

fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("scas-renew-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn app_with(dir: &Path, ids: &[&str]) -> App {
    let app = test_app(dir);
    app.st.lock().unwrap().accounts = ids.iter().map(|id| account(id, 1, 1, vec![])).collect();
    app
}

#[test]
fn renewed_tokens_are_in_the_state_and_on_disk_at_once() {
    let dir = temp_dir("keep");
    let app = app_with(&dir, &["a1", "a2"]);
    let new = json!({ "accessToken": "at-new", "refreshToken": "rt-new", "expiresAt": 5 });
    app.keep_renewed("a2", &new);
    let st = app.st.lock().unwrap();
    assert_eq!(st.accounts[1].creds, new);
    assert_ne!(st.accounts[0].creds, new, "only that account");
    let saved = fs::read_to_string(dir.join("state.json")).expect("state.json is written");
    assert!(saved.contains("rt-new"), "saved before anything else can fail");
}

#[test]
fn an_account_removed_meanwhile_is_left_alone() {
    let dir = temp_dir("gone");
    let app = app_with(&dir, &["a1"]);
    app.keep_renewed("zz", &json!({ "refreshToken": "rt-new" }));
    app.refuse("zz", "no");
    assert!(app.st.lock().unwrap().accounts[0].error.is_none());
}

#[test]
fn a_refused_sign_in_is_said_on_the_account() {
    let dir = temp_dir("refuse");
    let app = app_with(&dir, &["a1"]);
    app.refuse("a1", "Sign in to it again.");
    let st = app.st.lock().unwrap();
    assert_eq!(st.accounts[0].error.as_deref(), Some("Sign in to it again."));
    assert!(!st.accounts[0].waiting);
}

#[test]
fn only_a_request_that_never_left_goes_to_the_second_address() {
    use ureq::ErrorKind::*;
    assert!(not_sent(Dns));
    assert!(not_sent(ConnectionFailed));
    assert!(!not_sent(Io), "a broken answer: the token may be spent");
    assert!(!not_sent(TooManyRedirects));
}
