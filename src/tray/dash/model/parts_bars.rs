// A card's bars, panes, model chips and table (base.js bar, card.js paneLeft and
// tablePanes, rows.js chips), as the page words them.

use super::super::*;

// A bar's line (base.js bar): ("57% left" in bold, " · resets in 2h (today 14:05)" or
// " · no use yet"; "" without the reset).
pub(crate) fn bar_left(w: &UseWin, now: i64, show_reset: bool) -> (String, String) {
    let e = eff_win(w, now);
    let rest = match e.resets_at {
        _ if !show_reset => String::new(),
        Some(t) if t != 0 => format!(" · resets {}", reset_label(t, now)),
        _ => format!(" · {}", say::NO_USE_YET),
    };
    (format!("{}% left", 100 - e.u), rest)
}

// A pane's title line (card.js paneLeft): ("57% left" in tone(u), " · in 1d 14h" or " · no use yet").
pub(crate) fn pane_left(w: &UseWin, now: i64) -> (String, String) {
    let e = eff_win(w, now);
    let rest = match e.resets_at {
        Some(t) if t != 0 => format!(" · in {}", time_left(t, now)),
        _ => format!(" · {}", say::NO_USE_YET),
    };
    (format!("{}% left", 100 - e.u), rest)
}

// The 5-hour pane's while a check is predicted (card.js paneLeft): the % expected now, for its
// colour, "~37% left" and its tooltip; None: no estimate, or the window has reset since.
pub(crate) fn pane_est(a: &Acct, now: i64) -> Option<(i64, String, String)> {
    let (e, w) = (a.estimate?, eff_win(&a.usage.as_ref()?.five, now));
    w.resets_at?;
    Some((e, format!("~{}% left", 100 - e), format!("{}{}% left", say::ESTIMATED, 100 - w.u)))
}

// A model chip's tooltip ("Fable weekly limit · resets in …"); its words are "Fable 33%".
pub(crate) fn chip_tip(s: &Scoped, now: i64) -> String {
    match s.resets_at {
        Some(t) if t != 0 => format!("{} weekly limit · resets {}", s.name, reset_label(t, now)),
        _ => format!("{} weekly limit", s.name),
    }
}

// Table view (card.js tablePanes): the weekly window's figures (time, 5-hour %, weekly %),
// newest first, now first of all, at most 40; and a row's time ("Mon 14:05").
pub(crate) fn table_rows(a: &Acct, now: i64) -> Vec<(i64, i64, i64)> {
    let Some(u) = &a.usage else { return vec![] };
    let span = 7 * 86_400_000;
    let start = match u.week.resets_at { Some(r) if r > now => r - span, _ => now - span };
    let mut out = vec![(now, u.five.u, u.week.u)];
    out.extend(a.history.iter().rev().filter(|p| p.0 >= start).take(39).copied());
    out
}

pub(crate) fn table_time(t: i64) -> String {
    format!("{} {}", weekday(t), hhmm(t))
}
