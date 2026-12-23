// Claude Code's sign-in renewed by itself (docs/specs/cli-renew.md). The real Claude Code is
// never started: each test puts its own `run` in.

use super::*;
use crate::usage_log::tests::{account, temp_dir, test_app};
use std::sync::{mpsc::{channel, Receiver, Sender}, MutexGuard};

const LIMIT: Duration = Duration::from_secs(10);
const EXPIRED: &str = "token expired: Claude Code renews it the next time it runs";
const REFUSED: &str = "usage HTTP 401: Claude Code renews the token the next time it runs";

fn tokens(access: &str, ends_in: i64) -> Value {
    json!({"accessToken": access, "refreshToken": format!("r-{access}"), "expiresAt": now() + ends_in})
}

fn sign_in(dir: &Path, t: &Value) {
    fs::write(dir.join(".credentials.json"), json!({"claudeAiOauth": t}).to_string()).unwrap();
}

// Claude Code is on "live", whose token has run out; "parked" has the same error.
fn waiting(tag: &str) -> App {
    let mut app = test_app(&temp_dir(&format!("renew-{tag}")));
    sign_in(app.data_dir(), &tokens("old", -HOUR));
    let mk = |id: &str, t: &str| Account { creds: tokens(t, -HOUR), error: Some(EXPIRED.into()), next_check: now() + HOUR, ..account(id, 1, 1, vec![]) };
    *app.st.get_mut().unwrap() = State { accounts: vec![mk("live", "old"), mk("parked", "p")], active_id: Some("live".into()), ..Default::default() };
    app
}

// Counts the runs; each writes `access` as the new live sign-in, if given.
fn counting(mut app: App, access: Option<&'static str>) -> (Arc<App>, impl Fn() -> u32) {
    let n = Arc::new(Mutex::new(0));
    let count = n.clone();
    app.cli_renew.run = Box::new(move |dir| {
        *count.lock().unwrap() += 1;
        if let Some(t) = access { sign_in(dir, &tokens(t, 8 * HOUR)) }
    });
    (Arc::new(app), move || *n.lock().unwrap())
}

// A run that says when it has begun and goes on until told to end.
fn held(mut app: App) -> (Arc<App>, Receiver<()>, Sender<()>) {
    let ((begun, has_begun), (end, told)) = (channel(), channel::<()>());
    let told = Mutex::new(told);
    app.cli_renew.run = Box::new(move |_| {
        begun.send(()).unwrap();
        told.lock().unwrap().recv_timeout(LIMIT).unwrap();
    });
    (Arc::new(app), has_begun, end)
}

fn tries(app: &App) -> MutexGuard<'_, Tries> { app.cli_renew.tries.lock().unwrap() }
fn kept(app: &App) -> (u32, i64) { let t = tries(app); (t.failed, t.next_at) }
fn events(app: &App) -> Vec<String> { app.st.lock().unwrap().events.iter().map(|e| e.msg.clone()).collect() }
fn next_check(app: &App, i: usize) -> i64 { app.st.lock().unwrap().accounts[i].next_check }

fn finished(app: &App) {
    let end = now() + LIMIT.as_millis() as i64;
    while tries(app).running.is_some() {
        assert!(now() < end, "still running");
        thread::sleep(Duration::from_millis(2));
    }
}

// `running` is set before renew_cli returns, so this also sees that nothing was started.
fn look(app: &Arc<App>, force: bool) {
    app.renew_cli(force);
    finished(app);
}

#[test]
fn it_runs_only_for_the_live_account_that_waits_for_a_renewal() {
    let cases: [(&str, u32, fn(&mut App)); 9] = [
        ("its token has run out", 1, |_| ()),
        ("its token was refused", 1, |a| a.st.get_mut().unwrap().accounts[0].error = Some(REFUSED.into())),
        ("only a parked account waits", 0, |a| a.st.get_mut().unwrap().accounts[0].error = None),
        ("another error", 0, |a| a.st.get_mut().unwrap().accounts[0].error = Some("usage HTTP 500".into())),
        ("no account in use", 0, |a| a.st.get_mut().unwrap().active_id = None),
        ("turned off", 0, |a| a.st.get_mut().unwrap().settings.renew_cli = false),
        ("the demo", 0, |a| a.demo = true),
        ("a switch under way", 0, |a| *a.switching.get_mut() = true),
        ("signed out", 0, |a| fs::remove_file(&a.creds_file).unwrap()),
    ];
    for (why, expected, change) in cases {
        for force in [false, true] {
            let mut app = waiting("when");
            change(&mut app);
            let (app, runs) = counting(app, None);
            look(&app, force);
            assert_eq!((runs(), events(&app).len() as u32), (expected, expected), "{why}");
        }
    }
}

#[test]
fn one_at_a_time_and_shown_only_while_it_runs() {
    let (app, begun, end) = held(waiting("one"));
    app.renew_cli(false);
    begun.recv_timeout(LIMIT).expect("it runs");
    assert!(app.cli_renewing("live") && !app.cli_renewing("parked"));
    assert!(app.public_state().contains(r#""renewing":true"#), "no lock is held while it runs");
    app.renew_cli(true);
    end.send(()).unwrap();
    finished(&app);
    assert!(!app.cli_renewing("live"));
    assert!(begun.try_recv().is_err(), "asked for again while it ran: no second run");
    let mut app = waiting("panic");
    app.cli_renew.run = Box::new(|_| panic!("expected by this test"));
    look(&Arc::new(app), false); // not left running
}

#[test]
fn a_failure_is_told_once_and_waits_longer_each_time_unless_asked() {
    assert_eq!([0, 1, 2, 3, 6, 7, u32::MAX].map(|n| wait_ms(n) / 60_000), [10, 10, 20, 40, 320, 360, 360]);
    let (app, runs) = counting(waiting("fail"), None);
    for failed in 1..=3 {
        let t = now();
        look(&app, failed > 1); // the later ones: Check now, inside the wait
        assert_eq!((kept(&app).0, runs()), (failed, failed));
        assert!((t + wait_ms(failed)..=now() + wait_ms(failed)).contains(&kept(&app).1), "failure {failed}");
    }
    look(&app, false);
    assert_eq!(runs(), 3, "a tick inside the wait: nothing");
    assert_eq!(events(&app), [NOT_RENEWED], "the first in a row only");
    tries(&app).next_at = now();
    look(&app, false);
    assert_eq!(runs(), 4, "the wait is over");
    assert!(next_check(&app, 0) > 0, "not asked for sooner");
}

#[test]
fn a_renewed_sign_in_is_checked_at_once() {
    let (app, runs) = counting(waiting("ok"), Some("new"));
    *tries(&app) = Tries { id: "live".into(), failed: 4, ..Default::default() };
    look(&app, false);
    assert_eq!((runs(), events(&app)), (1, vec![RENEWED.to_string()]));
    assert!(next_check(&app, 0) == 0 && next_check(&app, 1) > 0, "this account only");
    assert_eq!(app.st.lock().unwrap().accounts[0].error, None, "the card does not go back to Old figures");
    assert!(kept(&app).0 == 0 && kept(&app).1 > now(), "failures forgotten; not again on every tick");
    assert!(fs::read_to_string(&app.data_file).unwrap().contains(RENEWED), "saved");
    let old = tokens("a", -HOUR);
    assert!(renewed(&old, Some(&tokens("b", HOUR))));
    for no in [None, Some(tokens("a", HOUR)), Some(tokens("b", -HOUR)), Some(json!({}))] {
        assert!(!renewed(&old, no.as_ref()), "{no:?}");
    }
}

#[test]
fn a_sign_in_renewed_before_the_run_needs_none() {
    let (app, runs) = counting(waiting("already"), None);
    sign_in(app.data_dir(), &tokens("newer", 8 * HOUR));
    look(&app, false);
    assert_eq!((runs(), events(&app).len(), next_check(&app, 0), kept(&app)), (0, 0, 0, (0, 0)));
}

#[test]
fn switched_away_meanwhile_is_neither_and_the_next_account_starts_afresh() {
    let (app, begun, end) = held(waiting("away"));
    *tries(&app) = Tries { id: "live".into(), failed: 2, ..Default::default() };
    app.renew_cli(false);
    begun.recv_timeout(LIMIT).expect("it runs");
    app.st.lock().unwrap().active_id = Some("parked".into());
    end.send(()).unwrap();
    finished(&app);
    assert!(events(&app).is_empty() && next_check(&app, 0) > 0);
    assert_eq!(kept(&app), (2, 0));
    tries(&app).next_at = now() + HOUR; // the first account's wait, not this one's
    end.send(()).unwrap();
    look(&app, false);
    begun.try_recv().expect("it runs for the next account");
    let t = tries(&app);
    assert_eq!((t.id.as_str(), t.failed), ("parked", 1));
}

#[test]
fn claude_is_found_in_its_own_folder_then_on_path_never_in_desktops() {
    let home = temp_dir("renew-find");
    let name = if cfg!(windows) { "claude.exe" } else { "claude" };
    let dirs = ["WindowsApps", "anthropicclaude/app-1", "none", "one", "two"].map(|d| home.join(d));
    let path = std::env::join_paths(&dirs).unwrap();
    let put = |d: &Path, n: &str| { fs::create_dir_all(d).unwrap(); fs::write(d.join(n), "").unwrap(); Some(d.join(n)) };
    let find = || find_claude(&home, Some(&path));
    assert!(put(&dirs[0], name).and(put(&dirs[1], name)).is_some() && find().is_none(), "those open the Desktop app");
    assert_eq!(put(&dirs[4], name), find());
    if cfg!(windows) { assert_eq!(put(&dirs[3], "claude.cmd"), find(), "npm's") }
    assert_eq!(put(&dirs[3], name), find(), "the first on PATH, the .exe before the .cmd");
    assert_eq!(put(&home.join(".local/bin"), name), find());
    assert_eq!(find_claude(&home, None), find());
}

#[test]
fn the_command_is_the_measured_one_without_keys_of_another_sign_in() {
    let dir = temp_dir("renew-cmd");
    let c = command(Path::new("claude"), &dir);
    assert_eq!(c.get_args().collect::<Vec<_>>(), ["-p", "hi", "--safe-mode", "--no-session-persistence", "--tools", "", "--model", "haiku"]);
    assert_eq!(c.get_current_dir(), Some(dir.as_path()));
    for v in ["ANTHROPIC_API_KEY", "anthropic_base_url", "CLAUDECODE", "CLAUDE_CODE_OAUTH_TOKEN", "Claude_Code_Use_Bedrock"] { assert!(taken_out(v), "{v}") }
    for v in ["CLAUDE_CONFIG_DIR", "claude_config_dir", "PATH", "HTTPS_PROXY", "MY_CLAUDE"] { assert!(!taken_out(v), "{v}") }
    (Renewer::default().run)(&dir.join("none"));
    assert!(!dir.join("none").exists(), "tests never get the real run");
}
