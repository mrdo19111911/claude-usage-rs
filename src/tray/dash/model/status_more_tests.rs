use super::*;
use serde_json::json;

const DAY: i64 = 86_400_000;

#[test]
fn names_as_the_cards_write_them() {
    let m = get("both");
    let (lead, dev, old) = (m.desk("u-lead").unwrap(), m.desk("u-dev").unwrap(), m.desk("u-3f2a91bc77").unwrap());
    assert_eq!((desk_name(lead), desk_name(dev), desk_name(old)), ("lead@example.com".into(), "Work laptop".into(), "Account 3f2a91bc".into()));
    let (a1, a3) = (m.acct("a00000000001"), m.acct("a00000000003"));
    assert_eq!(account_name(m.acct("a00000000002"), Some(dev)), "Work laptop");
    assert_eq!(account_name(a1, Some(lead)), "lead@example.com");
    assert_eq!(account_name(a3, None), "qa@example.com");
    assert_eq!(account_name(None, Some(old)), "Account 3f2a91bc");
    assert_eq!(account_name(None, None), "");
    let blank = DeskAcct { label: "Account 12345678".into(), email: Some(String::new()), ..Default::default() };
    assert_eq!(desk_name(&blank), "Account 12345678");
}

#[test]
fn until_line_counts_whole_days() {
    let now = 1_797_671_455_260;
    assert_eq!(until_line(0, now), (String::new(), false));
    let t = now + 5 * DAY + 3_600_000;
    assert_eq!(until_line(t, now), (format!("Saved sign-in lasts until {} (5 days)", month_day(t)), true));
    assert_eq!(until_line(now + DAY + 1, now).0, format!("Saved sign-in lasts until {} (1 day)", month_day(now + DAY + 1)));
    assert!(until_line(now + DAY - 1, now).0.ends_with("(0 days)"));
    assert!(until_line(now - DAY, now).0.ends_with("(0 days)"));
    assert!(!until_line(now + 7 * DAY, now).1);
    assert!(until_line(now + 7 * DAY - 1, now).1);
}

#[test]
fn usage_log_words() {
    let log = |lines, since| log_text(&UsageLog { lines, since, bytes: 0 });
    assert_eq!(log(0, Some(5)), "nothing yet");
    assert_eq!(log(1, None), "1 record");
    assert_eq!(log(1234, None), "1,234 records");
    let since = get("errors").usage_log.unwrap().since.unwrap();
    assert_eq!(log(1234, Some(since)), format!("1,234 records since {}", day_month(since)));
}

#[test]
fn flash_models_are_free() {
    assert!(gem_free("gemini-2.5-flash") && gem_free("gemini-2.5-flash-lite"));
    assert!(!gem_free("gemini-2.5-pro") && !gem_free(""));
}

#[test]
fn technical_details_as_settings_js() {
    let mut m = get("both");
    m.accounts.truncate(2);
    m.accounts[1].error = Some("HTTP 503".into());
    m.accounts[1].raw = json!({ "five_hour": { "utilization": 12.0, "resets_at": null }, "x": [1.5, "a"] });
    let want = format!(
        "Claude Code login read from: C:\\Users\\user\\.claude\\.credentials.json (found)\n\
         Claude Code is signed in as: lead@example.com  (from C:\\Users\\user\\.claude.json)\n\
         Last check: {}\n\n\
         lead@example.com  [ACTIVE]\n  error: -\n  Anthropic said: null\n\n\
         dev@example.com\n  error: HTTP 503\n  Anthropic said: {{\"five_hour\":{{\"utilization\":12,\"resets_at\":null}},\"x\":[1.5,\"a\"]}}",
        clock_text(m.last_poll_at)
    );
    assert_eq!(diag(&m), want);
    let e = get("empty");
    assert!(diag(&e).starts_with("Claude Code login read from: C:\\Users\\user\\.claude\\.credentials.json (NOT FOUND)\nClaude Code is signed in as: ?  (from "));
    let mut never = e.clone();
    never.last_poll_at = 0;
    assert!(diag(&never).ends_with("Last check: never\n\n"));
}
