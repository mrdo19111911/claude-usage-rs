use super::super::super::super::samples::get;
use super::*;
use serde_json::json;

fn body(a: &DashAct) -> &Value {
    match a {
        DashAct::Settings(b) => b,
        other => panic!("{other:?}"),
    }
}

fn started(m: &DashModel) -> Outbox {
    let mut o = Outbox::new();
    o.note(&m.settings, m.now);
    o
}

// A number typed, then a checkbox of its group clicked while the number is sent: both kept.
#[test]
fn a_box_then_a_checkbox_of_its_group() {
    let m = get("both");
    let mut o = started(&m);
    assert!(o.push(setting("lowMin", 20.into())), "the first starts a runner");
    let (id, a) = o.next().unwrap();
    let b = body(&a);
    assert_eq!((b["lowMin"].clone(), b["pollOthers"].clone(), b["idleMax"].clone()), (json!(20), json!(false), json!(15)));
    assert_eq!(b.as_object().unwrap().len(), POLL_KEYS.len(), "its whole group");
    let flip = o.resolve(DashAct::Flip("pollOthers"), &m);
    assert_eq!(flip, setting("pollOthers", true.into()));
    assert!(!o.push(flip), "a runner is at work");
    assert_eq!(o.shown(&m).low_min, 20);
    assert!(o.shown(&m).poll_others);
    assert!(o.done(id, true, m.now + 5).is_empty());
    let (_, a) = o.next().unwrap();
    let b = body(&a);
    assert_eq!((b["lowMin"].clone(), b["pollOthers"].clone()), (json!(20), json!(true)), "the first not undone");
}

// "Check all now" runs; two boxes saved meanwhile go together after it, each kept.
#[test]
fn boxes_saved_while_a_slow_request_runs() {
    let m = get("both");
    let mut o = started(&m);
    assert!(o.push(DashAct::Refresh));
    let (id, a) = o.next().unwrap();
    assert_eq!((a, o.running()), (DashAct::Refresh, Some(&DashAct::Refresh)));
    assert!(!o.push(setting("lowMin", 30.into())));
    assert!(!o.push(setting("midMin", 40.into())));
    assert!(!o.push(DashAct::Refresh), "running: not again");
    assert_eq!(o.queue.len(), 1, "one request for the group");
    assert!(o.done(id, true, m.now + 1).is_empty());
    let (id, a) = o.next().unwrap();
    let b = body(&a);
    assert_eq!((b["lowMin"].clone(), b["midMin"].clone(), b["highMin"].clone()), (json!(30), json!(40), json!(1)));
    o.done(id, true, m.now + 2);
    assert_eq!(o.next(), None);
    assert!(o.push(DashAct::Refresh), "none at work: a new runner");
}

#[test]
fn the_same_request_waits_once_and_groups_stay_apart() {
    let m = get("both");
    let mut o = started(&m);
    o.push(DashAct::Refresh);
    o.next();
    for _ in 0..2 {
        o.push(DashAct::Check("a".into()));
        o.push(setting("threshold", 90.into()));
        o.push(setting("autoUpdate", false.into()));
    }
    o.push(setting("lowMin", 9.into()));
    o.push(setting("autoSwitch", false.into()));
    let q: Vec<&DashAct> = o.queue.iter().collect();
    assert_eq!(q.len(), 4, "{q:?}");
    assert_eq!(*q[0], DashAct::Check("a".into()));
    assert_eq!(*q[1], DashAct::Settings(json!({ "threshold": 90, "autoSwitch": false })));
    assert_eq!(*q[2], DashAct::Settings(json!({ "autoUpdate": false })));
    assert_eq!(*q[3], DashAct::Settings(json!({ "lowMin": 9 })));
    o.done(1, true, m.now + 1);
    o.next();
    let (_, a) = o.next().unwrap();
    assert_eq!(body(&a)["weekThreshold"], json!(setting_value(&m.settings, "weekThreshold")));
    assert_eq!(body(&a).as_object().unwrap().len(), SWITCH_KEYS.len());
    let (_, a) = o.next().unwrap();
    assert_eq!(a, DashAct::Settings(json!({ "autoUpdate": false })), "alone");
}

#[test]
fn a_refused_setting_comes_back() {
    let m = get("both");
    let mut o = started(&m);
    o.push(setting("lowMin", 0.into()));
    let (id, a) = o.next().unwrap();
    assert_eq!(o.shown(&m).low_min, 0);
    let dropped = o.done(id, false, m.now + 1);
    assert_eq!(dropped, ["lowMin"]);
    assert_eq!(o.shown(&m), m.settings, "the saved value shows again");
    assert_eq!(refused_fields(&a, true, &dropped), [FieldId::Setting("lowMin")]);
    // Changed again while it was sent: the new value stays.
    o.push(setting("lowMin", 0.into()));
    let (id, _) = o.next().unwrap();
    o.push(setting("lowMin", 5.into()));
    assert!(o.done(id, false, m.now + 2).is_empty());
    assert_eq!(o.shown(&m).low_min, 5);
}

#[test]
fn the_boxes_a_refusal_puts_back() {
    let s = |k: &str| k.to_string();
    let a = setting("threshold", 40.into());
    assert_eq!(refused_fields(&a, true, &[s("threshold"), s("autoSwitch")]), [FieldId::Setting("threshold")]);
    assert!(refused_fields(&a, false, &[]).is_empty());
    let n = DashAct::DeskName(s("u-dev"), s("x"));
    assert_eq!(refused_fields(&n, true, &[]), [FieldId::Rename(s("u-dev"))]);
    assert!(refused_fields(&n, false, &[]).is_empty());
    assert!(refused_fields(&DashAct::Refresh, true, &[]).is_empty());
}

// A saved value shows until a state built after the save has it.
#[test]
fn a_saved_value_shows_until_a_newer_state_has_it() {
    let m = get("both");
    let mut o = started(&m);
    o.push(setting("threshold", 90.into()));
    let (id, _) = o.next().unwrap();
    let t = m.now + 10;
    o.done(id, true, t);
    let mut old = m.clone();
    old.now = t;
    o.note(&old.settings, old.now);
    assert_eq!(o.shown(&old).threshold, 90, "built before the save: not in it yet");
    let mut new = m.clone();
    new.now = t + 1;
    new.settings.threshold = 90;
    o.note(&new.settings, new.now);
    assert!(o.pending.is_empty());
    assert_eq!(o.shown(&new), new.settings);
    assert_eq!(o.base.as_ref().map(|b| b.1), Some(t + 1));
}

#[test]
fn with_no_state_yet_the_rest_of_a_group_is_null() {
    let mut o = Outbox::new();
    o.push(setting("midPct", 40.into()));
    let (_, a) = o.next().unwrap();
    assert_eq!((body(&a)["midPct"].clone(), body(&a)["lowMin"].clone()), (json!(40), Value::Null));
}

#[test]
fn every_setting_shows_through() {
    let m = get("both");
    let mut o = Outbox::new();
    let mut want = m.settings.clone();
    for k in SWITCH_KEYS.iter().chain(&POLL_KEYS).chain(&["autoUpdate"]) {
        let v = match setting_value(&want, k) {
            Value::Bool(b) => Value::Bool(!b),
            v => json!(v.as_i64().unwrap() + 1),
        };
        put_pref(&mut want, k, &v);
        assert_eq!(setting_value(&want, k), v, "{k}");
        o.push(setting(k, v));
    }
    assert_eq!(o.shown(&m), want);
}
