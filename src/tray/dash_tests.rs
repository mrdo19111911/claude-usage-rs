// dash.rs's tests.

use super::*;

const BASE: &str = "http://127.0.0.1:4777";

#[test]
fn the_dashboard_s_own_pages_go_to_its_server() {
    assert_eq!(abs_url(BASE, "help.html"), "http://127.0.0.1:4777/help.html");
    assert_eq!(abs_url(BASE, "/#gemini"), "http://127.0.0.1:4777/#gemini");
    assert_eq!(abs_url(BASE, "/api/usage-log/export"), "http://127.0.0.1:4777/api/usage-log/export");
    assert_eq!(abs_url("http://127.0.0.1:4777/", "/help.html"), "http://127.0.0.1:4777/help.html");
}

#[test]
fn other_addresses_stay_as_they_are() {
    for u in ["https://aistudio.google.com/app/apikey", "https://github.com/x/y/releases", "http://localhost:1/x"] {
        assert_eq!(abs_url(BASE, u), u);
    }
}

#[test]
fn with_no_window_a_state_or_a_keep_does_nothing() {
    assert!(win::handle().is_null());
    refresh("{}");
    refresh("not json");
    keep();
    assert!(win::with(|_| ()).is_none(), "no window state was made");
}
