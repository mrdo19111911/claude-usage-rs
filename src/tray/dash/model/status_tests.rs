use super::super::super::samples::get;
use super::*;

const NOW: i64 = 1_797_671_455_260;
const H: i64 = 3_600_000;

fn win(u: i64) -> UseWin {
    UseWin { u, resets_at: Some(NOW + H) }
}

fn acct(five: i64, week: i64) -> Acct {
    let usage = AcctUse { five: win(five), week: win(week), ..Default::default() };
    Acct { id: "x".into(), enabled: true, usage: Some(usage), ..Default::default() }
}

#[test]
fn a_passed_reset_counts_as_zero() {
    let w = UseWin { u: 80, resets_at: Some(NOW - 1) };
    assert_eq!(eff_win(&w, NOW), Eff { u: 0, resets_at: None, was: Some(NOW - 1) });
    let at = UseWin { u: 80, resets_at: Some(NOW) };
    assert_eq!(eff_win(&at, NOW).u, 0, "a reset at now has passed");
    assert_eq!(eff_win(&win(80), NOW), Eff { u: 80, resets_at: Some(NOW + H), was: None });
    assert_eq!(eff_win(&UseWin { u: 7, resets_at: None }, NOW), Eff { u: 7, resets_at: None, was: None });
}

#[test]
fn name_tone_thresholds() {
    let tone = |five, week| name_tone(Some(&acct(five, week)), NOW);
    assert_eq!(tone(49, 79), NameTone::Plain);
    assert_eq!(tone(50, 0), NameTone::Low);
    assert_eq!(tone(0, 80), NameTone::Low);
    assert_eq!(tone(99, 99), NameTone::Low);
    assert_eq!(tone(100, 0), NameTone::Full);
    assert_eq!(tone(0, 100), NameTone::Full);
    let mut reset = acct(100, 100);
    reset.usage.as_mut().unwrap().five.resets_at = Some(NOW - H);
    reset.usage.as_mut().unwrap().week.resets_at = Some(NOW - H);
    assert_eq!(name_tone(Some(&reset), NOW), NameTone::Plain);
    assert_eq!(name_tone(None, NOW), NameTone::Plain);
    assert_eq!(name_tone(Some(&Acct::default()), NOW), NameTone::Plain);
    assert_eq!(NameTone::Full.color(), BAD);
}

#[test]
fn status_in_the_page_order() {
    let mut m = get("demo");
    m.settings.threshold = 95;
    let st = |a: &Acct, m: &DashModel| status(a, m, NOW).1;
    assert_eq!(st(&acct(10, 100), &m), "Weekly limit reached");
    assert_eq!(st(&acct(100, 99), &m), "5-hour limit reached");
    let mut on = acct(96, 99);
    on.id = "a00000000001".into();
    assert_eq!(status(&on, &m, NOW), (Mark::Dot(OK), "In use"));
    on.usage.as_mut().unwrap().five.u = 100;
    assert_eq!(st(&on, &m), "5-hour limit reached", "a limit comes before In use");
    assert_eq!(status(&acct(0, 99), &m, NOW), (Mark::Sym("◕", ORANGE), "Weekly almost used up"));
    assert_eq!(status(&acct(0, 90), &m, NOW), (Mark::Sym("▲", WARN), "Weekly running low"));
    assert_eq!(st(&acct(95, 89), &m), "5-hour running low");
    assert_eq!(st(&acct(94, 89), &m), "Ready");
    let mut off = acct(94, 89);
    off.enabled = false;
    assert_eq!(status(&off, &m, NOW), (Mark::Sym("○", DIM), "Skipped by auto-switch"));
    assert_eq!(status(&acct(0, 0), &m, NOW), (Mark::Dot(BLUE), "Ready"));
    let none = Acct { error: Some("x".into()), ..Default::default() };
    assert_eq!(status(&none, &m, NOW), (Mark::Text("…"), "Usage not checked yet"));
    assert_eq!(st(&Acct::default(), &m), "Checking usage…");
    // The demo's own: in use, weekly 96 %, 99 %, 100 %.
    let labels: Vec<_> = m.accounts.iter().map(|a| st(a, &m)).collect();
    assert_eq!(labels[..3], ["In use", "Weekly running low", "Weekly almost used up"]);
    assert_eq!(labels[4], "Weekly limit reached");
}

#[test]
fn error_labels() {
    let m = get("errors");
    let info: Vec<ErrInfo> = m.accounts.iter().map(|a| error_info(a.error.as_deref().unwrap_or(""), a.renewing)).collect();
    let labels: Vec<&str> = info.iter().map(|e| e.label.as_str()).collect();
    assert_eq!(labels, ["⏳ Paused for a while", "⚠ Sign in again", "⏳ Old figures: open Claude Code to update", "⏳ Updating the figures…", "⚠ Anthropic is busy", "⚠ No connection", "⚠ Can't check now"]);
    assert_eq!(info[0].say, "Anthropic asked us to check less often. The figures shown stay as they were; the next check is in 12 min.");
    assert!(info[0].calm() && !info[0].todo);
    assert!(info[1].todo && info[1].sign_in && !info[1].calm());
    assert_eq!(info[1].say, "This account's sign-in has ended. Sign in once more to keep seeing its usage and switching to it.");
    assert!(info[2].todo && !info[2].sign_in);
    assert_eq!(info[2].steps, ["Open Claude Code in a terminal (type claude) or in VS Code.", "Send any message, for example \"hi\".", "This card updates by itself within about 2 minutes."]);
    assert_eq!(info[2].say, "No need to sign in again. The Code tab in Claude Desktop does not count: it has its own sign-in.");
    assert!(!info[3].todo && info[3].steps.is_empty());
    assert_eq!(info[6].say, "Couldn't check this account just now. It tries again by itself; details under Settings → Advanced → Diagnostics.");
    assert!(error_info("HTTP 429", false).say.ends_with("the next check is in a few minutes."));
    assert!(error_info("Slow Down: wait 5min", false).say.ends_with("is in 5 min."));
    assert_eq!(error_info("server said (502)", false).label, "⚠ Anthropic is busy");
    assert_eq!(error_info("(50)", false).label, "⚠ Can't check now");
    assert_eq!(error_info("operation timed out", false).label, "⚠ No connection");
    assert_eq!(error_info("", false).label, "⚠ Can't check now");
}

#[test]
fn check_line_parts() {
    let m = get("demo");
    let a = &m.accounts[0];
    let next = reset_label(a.next_check, m.now);
    assert_eq!(check_line(a, m.now), format!("checked 2 min ago · next check {next}"));
    let far = Acct { next_check: m.now + 30 * 24 * H, ..a.clone() };
    assert_eq!(check_line(&far, m.now), "checked 2 min ago");
    let soon = Acct { next_check: m.now + 5_000, usage: None, ..a.clone() };
    assert_eq!(check_line(&soon, m.now), "");
}

#[test]
fn rows_put_full_accounts_last() {
    let m = get("both");
    let ids = |m: &DashModel| rows(m, m.now).iter().map(|r| (r.a.map(|a| a.id.clone()), r.d.map(|d| d.uuid.clone()))).collect::<Vec<_>>();
    let s = |x: &str| Some(x.to_string());
    let both = vec![(s("a00000000001"), s("u-lead")), (s("a00000000002"), s("u-dev")), (s("a00000000003"), None), (None, s("u-3f2a91bc77"))];
    assert_eq!(ids(&m), both);
    let mut full = m.clone();
    full.accounts[0].usage.as_mut().unwrap().week.u = 100;
    assert_eq!(ids(&full)[3], both[0]);
    assert_eq!(ids(&full)[..3], both[1..]);
    let demo = get("demo");
    assert_eq!(rows(&demo, demo.now).len(), 6);
}

#[test]
fn summary_counts_ready_accounts() {
    let m = get("demo");
    assert_eq!(summary(&m, m.now), "2 accounts ready · weekly use left: about 0.8 accounts' worth");
    let e = get("empty");
    assert_eq!(summary(&e, e.now), "0 accounts ready · weekly use left: about 0.0 accounts' worth");
    let b = get("both");
    // qa (auto-switch off) does not count.
    assert_eq!(summary(&b, b.now), "2 accounts ready · weekly use left: about 1.0 accounts' worth");
}

#[path = "status_more_tests.rs"]
mod more;
