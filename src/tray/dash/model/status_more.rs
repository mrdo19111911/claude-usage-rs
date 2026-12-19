// Names, the saved sign-in's end, the usage log and the technical details (card.js,
// usage_log.js, gemini.js, settings.js), as the page writes them.

use super::super::*;
use serde_json::Value;

// A Claude Desktop account's name (deskName): the one typed on its card (✎), else the email
// noted for it, else its label ("Account <first 8 of its uuid>"; docs/specs/desktop-names.md).
pub(crate) fn desk_name(d: &DeskAcct) -> String {
    match &d.email {
        Some(e) if !d.named && !e.is_empty() => e.clone(),
        _ => d.label.clone(),
    }
}

// A card's name, also in the menus (accountName): a given name, then the email.
pub(crate) fn account_name(a: Option<&Acct>, d: Option<&DeskAcct>) -> String {
    if let Some(d) = d.filter(|d| d.named && !d.label.is_empty()) {
        return d.label.clone();
    }
    if let Some(a) = a.filter(|a| !a.email.is_empty()) {
        return a.email.clone();
    }
    d.map(desk_name).unwrap_or_default()
}

// "Saved sign-in lasts until Dec 19 (5 days)", and whether it is soon (under 7 days); ("",
// false) with no date (card.js untilLine; docs/specs/desktop-signed-out.md).
pub(crate) fn until_line(until: i64, now: i64) -> (String, bool) {
    if until == 0 {
        return (String::new(), false);
    }
    let days = (until - now).div_euclid(86_400_000).max(0);
    let s = if days == 1 { "" } else { "s" };
    (format!("Saved sign-in lasts until {} ({days} day{s})", month_day(until)), days < 7)
}

// The until line's tooltip (card.js untilLine).
pub(crate) const UNTIL_TIP: &str = "Each use renews this saved sign-in for 28 days; unused, it ends then. Due within 7 days, it is renewed at 4:00 (Settings). Log out in Claude ends it at once.";

// "1,234 records since 28 Oct" or "nothing yet" (logText).
pub(crate) fn log_text(l: &UsageLog) -> String {
    let n = l.lines;
    if n == 0 {
        return "nothing yet".into();
    }
    let since = match l.since {
        Some(t) if t != 0 => format!(" since {}", day_month(t)),
        _ => String::new(),
    };
    format!("{} {}{since}", thousands(n), if n == 1 { "record" } else { "records" })
}

// A Gemini model known to have a free tier (gemFree: Flash and Flash Lite, docs/specs/gemini.md).
pub(crate) fn gem_free(model: &str) -> bool {
    model.contains("flash")
}

// The "Technical details for support" text (settings.js #diag).
pub(crate) fn diag(m: &DashModel) -> String {
    let last = if m.last_poll_at != 0 { clock_text(m.last_poll_at) } else { "never".into() };
    let mut s = format!(
        "Claude Code login read from: {} ({})\nClaude Code is signed in as: {}  (from {})\nLast check: {last}\n\n",
        m.login_file,
        if m.login_found { "found" } else { "NOT FOUND" },
        m.login_email.as_deref().filter(|e| !e.is_empty()).unwrap_or("?"),
        m.claude_json,
    );
    for (i, a) in m.accounts.iter().enumerate() {
        if i > 0 {
            s.push_str("\n\n");
        }
        let active = if m.active_id.as_deref() == Some(a.id.as_str()) { "  [ACTIVE]" } else { "" };
        let err = a.error.as_deref().filter(|e| !e.is_empty()).unwrap_or("-");
        s.push_str(&format!("{}{active}\n  error: {err}\n  Anthropic said: ", a.email));
        js_json(&a.raw, &mut s);
    }
    s
}

// JSON.stringify: as serde_json writes it (keys in order), but a whole number as JS writes
// it ("42", not "42.0").
pub(crate) fn js_json(v: &Value, out: &mut String) {
    match v {
        Value::Number(n) => match n.as_f64() {
            Some(f) if n.is_f64() && f.fract() == 0.0 && f.abs() < 9e15 => out.push_str(&format!("{}", f as i64)),
            _ => out.push_str(&n.to_string()),
        },
        Value::Array(xs) => {
            out.push('[');
            for (i, x) in xs.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                js_json(x, out);
            }
            out.push(']');
        }
        Value::Object(o) => {
            out.push('{');
            for (i, (k, x)) in o.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&Value::String(k.clone()).to_string());
                out.push(':');
                js_json(x, out);
            }
            out.push('}');
        }
        _ => out.push_str(&v.to_string()),
    }
}
