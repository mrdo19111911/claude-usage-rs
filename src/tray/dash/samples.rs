// Made-up states for the dashboard window's tests and pictures (samples/*.json: no real
// names, emails or paths), each read at its own clock.

use super::*;

pub(crate) const ALL: [(&str, &str); 6] = [
    // Six accounts, most full, the first in use; demo mode.
    ("demo", include_str!("samples/demo.json")),
    // Both apps on one account; Desktop's other sign-ins (one named, one expired).
    ("both", include_str!("samples/both.json")),
    // Each app on its own account; Desktop restarting; a check running; auto-switch off.
    ("two", include_str!("samples/two.json")),
    // Every kind of account error; a failed update check; a usage log.
    ("errors", include_str!("samples/errors.json")),
    // A newer version ready; Gemini set up; accounts near their limits.
    ("update", include_str!("samples/update.json")),
    // No accounts, no login yet; the Gemini guide waiting on the clipboard.
    ("empty", include_str!("samples/empty.json")),
];

// A sample read as if this computer's clock were the app's.
pub(crate) fn model(json: &str) -> DashModel {
    let now = parse(json, 0).expect("a sample reads").now;
    parse(json, now).expect("a sample reads")
}

// The sample called `name`.
pub(crate) fn get(name: &str) -> DashModel {
    model(ALL.iter().find(|s| s.0 == name).expect("a sample of that name").1)
}

// The window's own state for `m`, with `open` unfolded.
pub(crate) fn ui_for(m: &DashModel, open: &[&str]) -> UiState {
    UiState { now: m.now, open: open.iter().map(|s| s.to_string()).collect(), ..Default::default() }
}

#[test]
fn every_sample_reads() {
    for (name, json) in ALL {
        let m = model(json);
        assert!(m.now > 0 && m.skew == 0, "{name}");
    }
    let m = get("both");
    assert_eq!(m.accounts.len(), 3);
    assert!(m.desktop.found && m.desktop.accounts[0].signed_in);
    assert_eq!(m.acct("a00000000001").unwrap().email, "lead@example.com");
    assert!(m.accounts[0].history.len() > 400, "a week of checks");
    assert_eq!(get("update").gemini.unwrap().models.len(), 4);
}
