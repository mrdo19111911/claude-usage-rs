// docs/specs/modules.md "Claude Code's ended login counts as signed out".

use super::signed_in;
use crate::usage_log::tests::{temp_dir, test_app};
use serde_json::json;

#[test]
fn an_ended_login_with_empty_tokens_is_signed_out() {
    assert!(!signed_in(&json!({"accessToken": "", "refreshToken": "", "loginEnded": "time_limit", "expiresAt": 1})));
}

#[test]
fn a_login_without_token_fields_is_signed_out() {
    assert!(!signed_in(&json!({})));
    assert!(!signed_in(&json!({"accessToken": null, "refreshToken": 5})));
}

#[test]
fn a_login_with_both_tokens_is_signed_in() {
    assert!(signed_in(&json!({"accessToken": "at-test", "refreshToken": "rt-test"})));
}

#[test]
fn a_login_with_only_an_access_token_is_signed_in() {
    assert!(signed_in(&json!({"accessToken": "at-test", "refreshToken": ""})));
    assert!(signed_in(&json!({"accessToken": "at-test"})));
}

#[test]
fn read_live_of_an_ended_login_file_is_none() {
    let dir = temp_dir("ended-login");
    let app = test_app(&dir);
    let ended = json!({"claudeAiOauth": {"accessToken": "", "refreshToken": "", "loginEnded": "time_limit"}});
    std::fs::write(&app.creds_file, ended.to_string()).unwrap();
    assert!(app.read_live().is_none(), "an ended login counts as signed out");
    app.write_live(&json!({"accessToken": "at-test", "refreshToken": "rt-test"})).unwrap();
    assert!(app.read_live().is_some(), "a written login is read back");
}
