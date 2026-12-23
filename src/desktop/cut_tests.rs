use super::*;
use serde_json::json;
use std::fs;

const A: &str = "aaaaaaaa-0000-4000-8000-000000000001";
const B: &str = "bbbbbbbb-0000-4000-8000-000000000002";
const ORG: &str = "cccccccc-0000-4000-8000-000000000003";

struct Desk(PathBuf);

impl Drop for Desk {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

// A data folder signed in to B.
fn desk(name: &str) -> Desk {
    let d = std::env::temp_dir().join(format!("scas-cut-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    fs::write(d.join("config.json"), json!({"oauth:x": "opaque", "lastKnownAccountUuid": B}).to_string()).unwrap();
    Desk(d)
}

impl Desk {
    // Session `n`'s card in `account`'s folder: cut off at 1000, with `more` on top.
    fn card(&self, account: &str, n: u8, more: Value) {
        let dir = self.0.join("claude-code-sessions").join(account).join(ORG);
        fs::create_dir_all(&dir).unwrap();
        let mut c = json!({"sessionId": format!("local_{n}"), "cliSessionId": id(n), "cwd": self.0, "title": format!("chat {n}"),
            "permissionMode": "auto", "model": "claude-opus-5-6", "effort": "medium", "interruptedByQuitAt": 1000, "lastActivityAt": n});
        c.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        fs::write(dir.join(format!("local_{n}.json")), c.to_string()).unwrap();
    }
    fn found(&self) -> Vec<String> {
        cut_since(&self.0, &Marks::new(), &HashSet::new()).into_iter().map(|c| c.title).collect()
    }
}

fn id(n: u8) -> String {
    format!("dddddddd-0000-4000-8000-{n:012}")
}

#[test]
fn the_sessions_cut_off_by_this_switch_latest_first() {
    let d = desk("which");
    d.card(B, 1, json!({}));
    d.card(B, 2, json!({}));
    d.card(B, 4, json!({"interruptedByQuitAt": null})); // finished, or continued
    assert_eq!(d.found(), ["chat 2", "chat 1"]);
    let c = &cut_since(&d.0, &Marks::new(), &HashSet::new())[1];
    let want = Cut { cli_id: id(1), title: "chat 1".into(), cwd: d.0.clone(), mode: "auto".into(), model: Some("claude-opus-5-6".into()), effort: Some("medium".into()), last_active: 1 };
    assert_eq!(c, &want);
}

// The time in a mark may be the session's last activity, long before the switch.
#[test]
fn only_a_mark_that_was_not_there_before_the_switch() {
    let d = desk("new");
    d.card(B, 1, json!({"interruptedByQuitAt": 500})); // by an earlier quit
    d.card(B, 2, json!({"interruptedByQuitAt": 500})); // the same, and cut again below
    d.card(B, 3, json!({"interruptedByQuitAt": null}));
    let before = marks(&d.0);
    d.card(B, 2, json!({"interruptedByQuitAt": 600}));
    d.card(B, 3, json!({"interruptedByQuitAt": 400}));
    let titles: Vec<_> = cut_since(&d.0, &before, &HashSet::new()).into_iter().map(|c| c.title).collect();
    assert_eq!(titles, ["chat 3", "chat 2"]);
}

#[test]
fn sessions_not_to_go_on_with_are_left_out() {
    let d = desk("not");
    for (n, more) in [
        json!({"isArchived": true}),
        json!({"scheduledTaskId": "nightly"}),
        json!({"interruptedAtPermissionsCard": true}),
        json!({"cliSessionId": "--help"}),
        json!({"cliSessionId": null}),
        json!({"cwd": "relative"}),
        json!({"cwd": r"\\server\share"}),
        json!({"cwd": d.0.join("gone")}),
    ].into_iter().enumerate() {
        d.card(B, n as u8, more);
    }
    assert!(d.found().is_empty(), "{:?}", d.found());
}

#[test]
fn the_signed_in_accounts_copy_decides() {
    let d = desk("copy");
    d.card(A, 1, json!({}));
    d.card(B, 1, json!({"interruptedByQuitAt": null})); // continued since the switch
    d.card(A, 2, json!({"title": "old copy"}));
    d.card(B, 2, json!({}));
    d.card(A, 3, json!({})); // not shared with B
    assert_eq!(d.found(), ["chat 3", "chat 2"]);
}

#[test]
fn a_stale_copy_neither_hides_a_cut_chat_nor_brings_one_back() {
    let d = desk("stale");
    d.card(A, 1, json!({"lastActivityAt": 50})); // at work in A
    d.card(B, 1, json!({"interruptedByQuitAt": null, "lastActivityAt": 10})); // B's old copy
    d.card(A, 2, json!({"lastActivityAt": 10}));
    d.card(B, 2, json!({"interruptedByQuitAt": null, "lastActivityAt": 50})); // went on in B
    assert_eq!(d.found(), ["chat 1"]);
    // The same account's other organisation: a copy with no mark wins.
    let other = d.0.join("claude-code-sessions").join(A).join(B);
    fs::create_dir_all(&other).unwrap();
    fs::write(other.join("local_1.json"), json!({"sessionId": "local_1", "lastActivityAt": 50}).to_string()).unwrap();
    assert!(d.found().is_empty());
}

#[test]
fn odd_values_never_reach_the_command_line() {
    let d = desk("odd");
    d.card(B, 1, json!({"model": "--dangerously-skip-permissions", "effort": "a b"}));
    d.card(B, 2, json!({"model": "claude-opus-5-6[1m]"}));
    let v = cut_since(&d.0, &Marks::new(), &HashSet::new());
    assert_eq!((v[1].model.as_deref(), v[1].effort.as_deref()), (None, None));
    assert_eq!(v[0].model.as_deref(), Some("claude-opus-5-6[1m]"));
}

// Its answer was given, but its background work was cut off (left_running.rs).
#[test]
fn one_named_from_outside_goes_on_by_the_same_rules() {
    let d = desk("also");
    for (n, more) in [(1, json!({})), (2, json!({})), (3, json!({"scheduledTaskId": "nightly"}))] {
        let mut more = more;
        more["interruptedByQuitAt"] = Value::Null;
        d.card(B, n, more);
    }
    let also = HashSet::from(["local_1.json".to_string(), "local_3.json".into(), "local_9.json".into()]);
    let titles: Vec<_> = cut_since(&d.0, &Marks::new(), &also).into_iter().map(|c| c.title).collect();
    assert_eq!(titles, ["chat 1"]);
}

#[test]
fn no_folder_no_sessions() {
    assert!(cut_since(Path::new("no such folder"), &Marks::new(), &HashSet::new()).is_empty());
}

// Read only: every session on this computer that has a mark and may go on.
#[test]
#[ignore = "reads the real Claude Desktop folder"]
fn real_cards() {
    let Some(dir) = crate::desktop::find_data_dir() else { return };
    let t = std::time::Instant::now();
    let v = cut_since(&dir, &Marks::new(), &HashSet::new());
    println!("{} of {} marks in {:?}", v.len(), marks(&dir).len(), t.elapsed());
    for c in v {
        println!("{} | {} | {} | {:?} {:?}", c.title, c.cwd.display(), c.mode, c.model, c.effort);
    }
}
