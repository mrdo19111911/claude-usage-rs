// The outbox's settings keys: their groups, writing one into Prefs, and the boxes a refused
// request puts back.

use super::super::super::*;
use serde_json::Value;

// The settings sent together (main.js): the switch group, the polling group, else alone.
pub(super) fn group_id(key: &str) -> u8 {
    if SWITCH_KEYS.contains(&key) {
        1
    } else if POLL_KEYS.contains(&key) {
        2
    } else {
        0
    }
}

// The input boxes to put back to the saved value after request `a` (`failed`, with the
// settings `dropped`), as the page reloads them: the refused settings' boxes, a refused
// name's box; none when it went through.
pub(crate) fn refused_fields(a: &DashAct, failed: bool, dropped: &[String]) -> Vec<FieldId> {
    match a {
        _ if !failed => vec![],
        DashAct::Settings(_) => FIELDS.iter().filter(|k| dropped.iter().any(|d| d == *k)).map(|k| FieldId::Setting(k)).collect(),
        DashAct::DeskName(uuid, _) => vec![FieldId::Rename(uuid.clone())],
        _ => vec![],
    }
}

// Writes a setting's value (as /api/settings takes it) into `p`; others are left.
pub(super) fn put_pref(p: &mut Prefs, key: &str, v: &Value) {
    if let Some(b) = v.as_bool() {
        match key {
            "autoSwitch" => p.auto_switch = b,
            "autoUpdate" => p.auto_update = b,
            "shareDesktopSessions" => p.share_desktop_sessions = b,
            "useSoonestReset" => p.use_soonest_reset = b,
            "renewDesktop" => p.renew_desktop = b,
            "renewCli" => p.renew_cli = b,
            "continueCut" => p.continue_cut = b,
            "forecast" => p.forecast = b,
            "pollOthers" => p.poll_others = b,
            _ => {}
        }
    }
    let Some(n) = v.as_i64() else { return };
    let field = match key {
        "threshold" => &mut p.threshold,
        "weekThreshold" => &mut p.week_threshold,
        "lowMin" => &mut p.low_min,
        "midMin" => &mut p.mid_min,
        "highMin" => &mut p.high_min,
        "midPct" => &mut p.mid_pct,
        "highPct" => &mut p.high_pct,
        "weekHighPct" => &mut p.week_high_pct,
        "idleMin" => &mut p.idle_min,
        "idleMax" => &mut p.idle_max,
        _ => return,
    };
    *field = n;
}
