// An account's error in plain words (tidy.js errorLabel), word for word.

use super::ErrInfo;

// The first number followed by "min" (the page's /(\d+)\s*min/ on the lower-cased text).
fn minutes(t: &str) -> Option<&str> {
    let b = t.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if !b[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let mut j = i;
        while j < b.len() && b[j].is_ascii_digit() {
            j += 1;
        }
        // A shorter run of digits only meets another digit: only the whole run can match.
        if t[j..].trim_start().starts_with("min") {
            return Some(&t[i..j]);
        }
        i = j;
    }
    None
}

// "http 5xx" or "(5xx)" (the page's /http 5\d\d|\(5\d\d\)/).
fn server_error(t: &str) -> bool {
    let three = |s: &str| s.len() >= 3 && s.as_bytes()[0] == b'5' && s.as_bytes()[1..3].iter().all(u8::is_ascii_digit);
    t.match_indices("http 5").any(|(i, _)| three(&t[i + 5..]))
        || t.match_indices("(5").any(|(i, _)| three(&t[i + 1..]) && t[i + 1..].as_bytes().get(3) == Some(&b')'))
}

fn info(label: &str, say: &str) -> ErrInfo {
    ErrInfo { label: label.into(), say: say.into(), ..ErrInfo::default() }
}

pub(super) fn error_info(raw: &str, renewing: bool) -> ErrInfo {
    let t = raw.to_lowercase();
    if t.contains("429") || t.contains("slow down") {
        let when = minutes(&t).map_or_else(|| "in a few minutes".to_string(), |m| format!("in {m} min"));
        let say = format!("Anthropic asked us to check less often. The figures shown stay as they were; the next check is {when}.");
        return info("⏳ Paused for a while", &say);
    }
    if t.contains("/login") || t.contains("refresh token") {
        let say = "This account's sign-in has ended. Sign in once more to keep seeing its usage and switching to it.";
        return ErrInfo { todo: true, sign_in: true, ..info("⚠ Sign in again", say) };
    }
    if t.contains("renews") || t.contains("token expired") {
        if renewing {
            return info("⏳ Updating the figures…", "Claude Code is renewing its sign-in in the background. It sends \"hi\", which also starts the 5-hour window.");
        }
        let say = "No need to sign in again. The Code tab in Claude Desktop does not count: it has its own sign-in.";
        let steps = vec![
            "Open Claude Code in a terminal (type claude) or in VS Code.",
            "Send any message, for example \"hi\".",
            "This card updates by itself within about 2 minutes.",
        ];
        return ErrInfo { todo: true, steps, ..info("⏳ Old figures: open Claude Code to update", say) };
    }
    if server_error(&t) {
        return info("⚠ Anthropic is busy", "Anthropic's servers had a problem. It tries again by itself.");
    }
    if ["dns", "connect", "timed out", "network", "resolve"].iter().any(|w| t.contains(w)) {
        return info("⚠ No connection", "Couldn't reach Anthropic. Check the internet connection; it tries again by itself.");
    }
    info("⚠ Can't check now", "Couldn't check this account just now. It tries again by itself; details under Settings → Advanced → Diagnostics.")
}
