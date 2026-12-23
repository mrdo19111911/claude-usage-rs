// Tests of the polling settings (docs/specs/check-schedule.md, "Tests first").

use super::*;

const MIN: i64 = 60_000;

fn fixed(v: u64) -> impl FnMut() -> u64 {
    move || v
}

#[test]
fn defaults_are_15_7_1_at_50_90_predicted_and_others_off() {
    let c = PollCfg::default();
    assert_eq!((c.low_min, c.mid_min, c.high_min, c.mid_pct, c.high_pct), (15, 7, 1, 50, 90));
    assert!(c.forecast);
    assert!(!c.poll_others);
    assert_eq!((c.idle_min, c.idle_max), (10, 15));
    assert!(c.validate().is_ok());
}

#[test]
fn interval_follows_the_tier_edges() {
    let c = PollCfg::default();
    for (pct, want) in [(0, 15), (49, 15), (50, 7), (89, 7), (90, 1), (100, 1)] {
        assert_eq!(interval_for(pct, 0, &c), want * MIN, "at {pct}%");
    }
}

#[test]
fn weekly_is_ignored_until_week_high_pct() {
    let c = PollCfg::default();
    assert_eq!(c.week_high_pct, 98);
    assert_eq!(interval_for(10, 97, &c), 15 * MIN, "week 97% does not count");
    assert_eq!(interval_for(60, 97, &c), 7 * MIN);
    assert_eq!(interval_for(10, 98, &c), 2 * MIN);
    assert_eq!(interval_for(10, 100, &c), 2 * MIN);
    assert_eq!(interval_for(95, 0, &c), MIN);
}

#[test]
fn interval_uses_a_custom_config() {
    let c = PollCfg { low_min: 30, mid_min: 10, high_min: 1, mid_pct: 20, high_pct: 60, ..PollCfg::default() };
    assert_eq!(interval_for(19, 0, &c), 30 * MIN);
    assert_eq!(interval_for(20, 0, &c), 10 * MIN);
    assert_eq!(interval_for(60, 0, &c), MIN);
    let w = PollCfg { week_high_pct: 80, ..c };
    assert_eq!(interval_for(5, 79, &w), 30 * MIN);
    assert_eq!(interval_for(5, 80, &w), 2 * MIN, "the week: 2 min at least");
}

#[test]
fn idle_interval_stays_in_range_and_hits_both_ends() {
    let c = PollCfg::default();
    assert_eq!(idle_interval(&c, &mut fixed(0)), 10 * MIN);
    assert_eq!(idle_interval(&c, &mut fixed(u64::MAX)), 15 * MIN);
    let mut r = XorShift::new(7);
    let draws: Vec<i64> = (0..200).map(|_| idle_interval(&c, &mut || r.next_u64())).collect();
    assert!(draws.iter().all(|d| (10 * MIN..=15 * MIN).contains(d)));
    assert!(draws.windows(2).any(|w| w[0] != w[1]), "re-rolled, not constant");
    assert!(draws.iter().any(|d| d % MIN != 0), "uniform in the range, not whole minutes");
}

#[test]
fn idle_interval_with_equal_ends_is_exact() {
    let c = PollCfg { idle_min: 12, idle_max: 12, ..PollCfg::default() };
    assert_eq!(idle_interval(&c, &mut fixed(12345)), 12 * MIN);
}

#[test]
fn xorshift_never_sticks_at_zero() {
    let mut r = XorShift::new(0);
    assert_ne!(r.next_u64(), 0);
    assert_ne!(r.next_u64(), r.next_u64());
}

#[test]
fn validation_refuses_bad_sets() {
    let ok = PollCfg::default();
    for bad in [
        PollCfg { low_min: 0, ..ok.clone() },
        PollCfg { mid_min: 121, ..ok.clone() },
        PollCfg { high_min: 0, ..ok.clone() },
        PollCfg { mid_pct: 0, ..ok.clone() },
        PollCfg { high_pct: 101, ..ok.clone() },
        PollCfg { mid_pct: 90, high_pct: 90, ..ok.clone() },
        PollCfg { mid_pct: 95, high_pct: 90, ..ok.clone() },
        PollCfg { week_high_pct: 0, ..ok.clone() },
        PollCfg { week_high_pct: 101, ..ok.clone() },
        PollCfg { idle_min: 0, ..ok.clone() },
        PollCfg { idle_max: 121, ..ok.clone() },
        PollCfg { idle_min: 16, idle_max: 15, ..ok.clone() },
    ] {
        assert!(bad.validate().is_err(), "{bad:?}");
    }
}

#[test]
fn apply_json_sets_valid_fields_and_refuses_an_invalid_set() {
    let mut c = PollCfg::default();
    c.apply_json(&serde_json::json!({"lowMin": 20, "highPct": 95, "pollOthers": true, "idleMax": 30})).unwrap();
    assert_eq!((c.low_min, c.high_pct, c.poll_others, c.idle_max), (20, 95, true, 30));
    let before = c.clone();
    assert!(c.apply_json(&serde_json::json!({"midPct": 96, "lowMin": 5})).is_err());
    assert_eq!(c, before, "nothing changes on a refusal");
    c.apply_json(&serde_json::json!({"weekHighPct": 95})).unwrap();
    assert_eq!(c.week_high_pct, 95);
    assert!(c.apply_json(&serde_json::json!({"weekHighPct": 101})).is_err());
    assert_eq!(c.week_high_pct, 95);
    c.apply_json(&serde_json::json!({"forecast": false})).unwrap();
    assert!(!c.forecast);
    let before = c.clone();
    c.apply_json(&serde_json::json!({"threshold": 95})).unwrap();
    assert_eq!(c, before, "unrelated keys are ignored");
}

#[test]
fn old_settings_json_loads_with_defaults() {
    let s: crate::Settings = serde_json::from_str(r#"{"threshold":95,"autoSwitch":true,"pollSeconds":120}"#).unwrap();
    assert_eq!(s.poll, PollCfg::default());
    let j = serde_json::to_value(&s).unwrap();
    assert_eq!(j["lowMin"], 15);
    assert_eq!(j["weekHighPct"], 98);
    assert_eq!(j["pollOthers"], false);
    assert_eq!(j["forecast"], true);
    let s2: crate::Settings = serde_json::from_str(r#"{"threshold":95,"autoSwitch":true,"lowMin":30,"pollOthers":true}"#).unwrap();
    assert_eq!((s2.poll.low_min, s2.poll.poll_others, s2.poll.mid_min), (30, true, 7));
}
