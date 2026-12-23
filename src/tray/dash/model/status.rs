// An account's state in the page's words and colours (base.js, tidy.js, rows.js, card.js).

use super::*;

#[path = "errs.rs"]
mod errs;
#[path = "status_more.rs"]
mod more;
pub(crate) use more::*;

// A window as the page counts it (effWin): a reset that has passed is 0 %, `was` keeps it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Eff {
    pub(crate) u: i64,
    pub(crate) resets_at: Option<i64>,
    pub(crate) was: Option<i64>,
}

// docs/specs/auto-switch-deadline.md, "Effective %" (base.js effWin; a reset at 0 is none).
pub(crate) fn eff_win(w: &UseWin, now: i64) -> Eff {
    match w.resets_at {
        Some(r) if r != 0 && r <= now => Eff { u: 0, resets_at: None, was: Some(r) },
        _ => Eff { u: w.u, resets_at: w.resets_at, was: None },
    }
}

// The account name's colour (nameTone): plain under 80 % weekly and 50 % 5-hour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NameTone {
    Plain,
    Low,
    Full,
}

// docs/specs/account-cards.md: Full (red) at a limit, Low (amber) from 80 % weekly or 50 %
// 5-hour; Plain with no account or no figures.
pub(crate) fn name_tone(a: Option<&Acct>, now: i64) -> NameTone {
    let Some(u) = a.and_then(|a| a.usage.as_ref()) else { return NameTone::Plain };
    let (five, week) = (eff_win(&u.five, now).u, eff_win(&u.week, now).u);
    if five >= 100 || week >= 100 {
        NameTone::Full
    } else if week < 80 && five < 50 {
        NameTone::Plain
    } else {
        NameTone::Low
    }
}

impl NameTone {
    // The name's colour: white, amber, red (style.css .email.low/.full).
    pub(crate) fn color(self) -> u32 {
        match self {
            NameTone::Plain => INK,
            NameTone::Low => WARN,
            NameTone::Full => BAD,
        }
    }
}

// The mark before a status label (status()).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Mark {
    // Plain text in the label's colour ("…").
    Text(&'static str),
    // A symbol in a colour (⛔ red, ◕ #f08a5d, ▲ amber, ○ dim).
    Sym(&'static str, u32),
    // A round dot (green: in use; blue: ready).
    Dot(u32),
}

// The "almost used up" orange of status() (#f08a5d), as a COLORREF.
pub(crate) const ORANGE: u32 = 0xf0 | 0x8a << 8 | 0x5d << 16;

// "Max 20x · ● In use": the mark and its words (status()), in the page's order.
pub(crate) fn status(a: &Acct, m: &DashModel, now: i64) -> (Mark, &'static str) {
    let Some(u) = &a.usage else {
        return (Mark::Text("…"), if a.error.is_some() { "Usage not checked yet" } else { "Checking usage…" });
    };
    let (five, week) = (eff_win(&u.five, now).u, eff_win(&u.week, now).u);
    if week >= 100 {
        (Mark::Sym("⛔", BAD), "Weekly limit reached")
    } else if five >= 100 {
        (Mark::Sym("⛔", BAD), "5-hour limit reached")
    } else if m.active_id.as_deref() == Some(a.id.as_str()) {
        (Mark::Dot(OK), "In use")
    } else if week >= 99 {
        (Mark::Sym("◕", ORANGE), "Weekly almost used up")
    } else if week >= 90 {
        (Mark::Sym("▲", WARN), "Weekly running low")
    } else if five >= m.settings.threshold {
        (Mark::Sym("▲", WARN), "5-hour running low")
    } else if !a.enabled {
        (Mark::Sym("○", DIM), "Skipped by auto-switch")
    } else {
        (Mark::Dot(BLUE), "Ready")
    }
}

// An account's error in plain words (errorLabel): the label, its sentence, steps to take.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ErrInfo {
    pub(crate) label: String,
    pub(crate) say: String,
    // Stays until the user does something: shown open, not a button.
    pub(crate) todo: bool,
    // A "Sign in" button after the sentence.
    pub(crate) sign_in: bool,
    pub(crate) steps: Vec<&'static str>,
}

impl ErrInfo {
    // A wait, not a fault (label starts with ⏳): the calm pill (tidy.js errBadge's `calm`).
    pub(crate) fn calm(&self) -> bool {
        self.label.starts_with('⏳')
    }
}

pub(crate) fn error_info(raw: &str, renewing: bool) -> ErrInfo {
    errs::error_info(raw, renewing)
}

// "checked 2 min ago · next check in 5m (today 14:05)"; "" when nothing to say (checkLine).
// A check a month off ("never": others not polled) is not shown.
pub(crate) fn check_line(a: &Acct, now: i64) -> String {
    let mut s = String::new();
    if let Some(u) = &a.usage {
        s = format!("checked {}", ago_text(u.fetched_at, now));
    }
    if a.next_check > now + 5_000 && a.next_check < now + 24 * 3_600_000 {
        if !s.is_empty() {
            s.push_str(" · ");
        }
        s.push_str("next check ");
        s.push_str(&reset_label(a.next_check, now));
    }
    s
}

// One card: a Claude Code login and/or a Claude Desktop account (accountRows).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Row<'a> {
    pub(crate) a: Option<&'a Acct>,
    pub(crate) d: Option<&'a DeskAcct>,
}

// The cards in the page's order: each login with its Desktop account (same uuid), then the
// Desktop accounts with no login; a login at 100 % of a limit goes last (rows.js).
pub(crate) fn rows(m: &DashModel, now: i64) -> Vec<Row<'_>> {
    let desk = &m.desktop.accounts;
    let mut all: Vec<Row> = m.accounts.iter().map(|a| {
        let d = a.uuid.as_deref().filter(|u| !u.is_empty()).and_then(|u| desk.iter().find(|d| d.uuid == u));
        Row { a: Some(a), d }
    }).collect();
    for d in desk {
        if !all.iter().any(|r| r.d.is_some_and(|x| std::ptr::eq(x, d))) {
            all.push(Row { a: None, d: Some(d) });
        }
    }
    let full = |r: &Row| r.a.and_then(|a| a.usage.as_ref()).is_some_and(|u| eff_win(&u.five, now).u >= 100 || eff_win(&u.week, now).u >= 100);
    let (mut out, last): (Vec<Row>, Vec<Row>) = all.into_iter().partition(|r| !full(r));
    out.extend(last);
    out
}

// "3 accounts ready · weekly use left: about 2.4 accounts' worth" (renderRows): of the
// accounts that allow auto-switch and have figures, those under both switch points.
pub(crate) fn summary(m: &DashModel, now: i64) -> String {
    let (th, th_w) = (m.settings.threshold, m.settings.week_threshold);
    let (mut ready, mut head) = (0, 0i64);
    for u in m.accounts.iter().filter(|a| a.enabled).filter_map(|a| a.usage.as_ref()) {
        let (five, week) = (eff_win(&u.five, now).u, eff_win(&u.week, now).u);
        ready += (five < th && week < th_w) as i64;
        head += 100 - week;
    }
    format!("{ready} accounts ready · weekly use left: about {} accounts' worth", fixed1(head as f64 / 100.0))
}

#[cfg(test)]
#[path = "status_tests.rs"]
mod tests;
