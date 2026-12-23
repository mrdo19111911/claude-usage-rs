// Times and numbers as the page writes them (base.js, usage_log.js, card.js), in this
// computer's time zone. Names differ from the tray's ago/clock/utc_offset, which the rest of
// the window also sees. The calendar maths is pure (civil); only local_offset asks Windows.

const DAY: i64 = 86_400_000;
const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

// A moment's wall clock: year, month 1-12, day 1-31, weekday 0 = Sunday, h, m, s.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Civil {
    pub(crate) y: i64,
    pub(crate) mo: u32,
    pub(crate) d: u32,
    pub(crate) wd: u32,
    pub(crate) h: u32,
    pub(crate) mi: u32,
    pub(crate) s: u32,
}

// The wall clock of `t` ms already shifted to local time (H. Hinnant's days-to-civil).
pub(crate) fn civil(t: i64) -> Civil {
    let (days, ms) = (t.div_euclid(DAY), t.rem_euclid(DAY));
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + (mo <= 2) as i64;
    let wd = (days + 4).rem_euclid(7) as u32; // 1970-01-01 was a Thursday
    let secs = ms / 1000;
    Civil { y, mo, d, wd, h: (secs / 3600) as u32, mi: (secs / 60 % 60) as u32, s: (secs % 60) as u32 }
}

// `t` on this computer's wall clock.
pub(crate) fn local_civil(t: i64) -> Civil {
    civil(t + local_offset(t))
}

// This computer's offset from UTC at `t`, in ms (east positive): the charts' midnights.
// The tray's own (tray/model.rs), which asks Windows for the zone's rules at that date.
pub(crate) fn local_offset(t: i64) -> i64 {
    super::super::super::utc_offset(t)
}

// `a` and `b` fall on the same local day (resetLabel's toDateString comparison).
pub(crate) fn same_day(a: i64, b: i64) -> bool {
    (a + local_offset(a)).div_euclid(DAY) == (b + local_offset(b)).div_euclid(DAY)
}

// "14:05" (24 h, the page's hhmm).
pub(crate) fn hhmm(t: i64) -> String {
    let c = local_civil(t);
    format!("{:02}:{:02}", c.h, c.mi)
}

// JS Math.round of a / b for b > 0 (halves go up).
fn round_div(a: i64, b: i64) -> i64 {
    (a + b / 2).div_euclid(b)
}

// The time from `now` to `t`: "1d 7h", "19h15m", "12m" (timeLeft; never below 0).
pub(crate) fn time_left(t: i64, now: i64) -> String {
    let m = round_div(t - now, 60_000).max(0);
    if m >= 1440 {
        format!("{}d {}h", m / 1440, m % 1440 / 60)
    } else if m >= 60 {
        format!("{}h{:02}m", m / 60, m % 60)
    } else {
        format!("{m}m")
    }
}

// "in 19h15m (today 14:05)", "in 1d 7h (Tue 09:00)"; "" with no time (resetLabel).
pub(crate) fn reset_label(t: i64, now: i64) -> String {
    if t == 0 {
        return String::new();
    }
    let day = if same_day(t, now) { "today" } else { WEEKDAYS[local_civil(t).wd as usize] };
    format!("in {} ({day} {})", time_left(t, now), hhmm(t))
}

// "12 s ago", "3 min ago", "2 h ago" (ago).
pub(crate) fn ago_text(t: i64, now: i64) -> String {
    let s = round_div(now - t, 1000).max(0);
    if s < 60 {
        format!("{s} s ago")
    } else if s < 3600 {
        format!("{} min ago", round_div(s, 60))
    } else {
        format!("{} h ago", round_div(s, 3600))
    }
}

// "Mon" (toLocaleDateString en-US weekday short).
pub(crate) fn weekday(t: i64) -> String {
    WEEKDAYS[local_civil(t).wd as usize].to_string()
}

// "Dec 19" (en-US month short, day numeric: untilLine).
pub(crate) fn month_day(t: i64) -> String {
    let c = local_civil(t);
    format!("{} {}", MONTHS[c.mo as usize - 1], c.d)
}

// "19 Dec" (en-GB day numeric, month short: logText).
pub(crate) fn day_month(t: i64) -> String {
    let c = local_civil(t);
    format!("{} {}", c.d, MONTHS[c.mo as usize - 1])
}

// "10:42:05 PM" (toLocaleTimeString, en-US: the technical details' last check).
pub(crate) fn clock_text(t: i64) -> String {
    let c = local_civil(t);
    let h12 = if c.h % 12 == 0 { 12 } else { c.h % 12 };
    format!("{h12}:{:02}:{:02} {}", c.mi, c.s, if c.h < 12 { "AM" } else { "PM" })
}

// "1,234" (toLocaleString en-US).
pub(crate) fn thousands(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 + 1);
    if n < 0 {
        out.push('-');
    }
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

// JS x.toFixed(1): the double's exact value to one decimal, a true tie rounded up (away
// from 0), where Rust's {:.1} rounds a tie to even (0.25 -> "0.3", not "0.2").
pub(crate) fn fixed1(x: f64) -> String {
    let q = x * 4.0;
    if q.fract() == 0.0 && (q as i64) % 2 != 0 && q.abs() < 1e15 {
        // x = n.25 or n.75 exactly: the only ties a double can hold at one decimal.
        let n = (x.abs() * 10.0).ceil() as i64;
        let sign = if x < 0.0 { "-" } else { "" };
        return format!("{sign}{}.{}", n / 10, n % 10);
    }
    format!("{x:.1}")
}

#[cfg(test)]
#[path = "fmt_tests.rs"]
mod tests;
