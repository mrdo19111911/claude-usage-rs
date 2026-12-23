use super::*;

const ID: &str = "dddddddd-0000-4000-8000-000000000001";
const AT: i64 = 1_798_025_882_000; // 2026-12-23T11:38:02Z

fn chat(busy: bool) -> Live {
    Live { card: "local_1.json".into(), cli_id: ID.into(), process: (1, 77), started: AT - 3_600_000, busy, at: AT, over: AT + 21_000 }
}

// `sec`: after the switch began.
fn stamp(sec: i64) -> String {
    let s = 11 * 3600 + 38 * 60 + 2 + sec;
    format!("2026-12-23T{:02}:{:02}:{:02}.000Z", s / 3600, s / 60 % 60, s % 60)
}

fn result(sec: i64, r: Value) -> String {
    json!({"type": "user", "timestamp": stamp(sec), "message": {"content": [{"type": "tool_result"}]}, "toolUseResult": r}).to_string()
}

fn command(sec: i64) -> String {
    result(sec, json!({"stdout": "", "backgroundTaskId": "b1"}))
}

fn told(sec: i64, id: &str, how: &str) -> String {
    let text = format!("<task-notification>\n<task-id>{id}</task-id>\n<status>{how}</status>\n</task-notification>");
    json!({"type": "queue-operation", "operation": "enqueue", "timestamp": stamp(sec), "content": text}).to_string()
}

fn says(sec: i64) -> String {
    json!({"type": "assistant", "timestamp": stamp(sec), "message": {"content": [{"type": "text", "text": "ok"}]}}).to_string()
}

fn cut(busy: bool, lines: &[String]) -> bool {
    work_ended(lines.join("\n").as_bytes(), &chat(busy))
}

#[test]
fn a_command_the_switch_ended() {
    assert!(cut(false, &[command(-60), says(-50)]), "nothing was written at its end");
    // As seen at the 18:38 switch: Claude Code notes the kill while it is closed.
    assert!(cut(false, &[command(-60), says(-50), told(15, "b1", "killed")]));
    assert!(cut(false, &[command(5)]), "started after the switch began, before Desktop closed");
    let monitor = result(-60, json!({"taskId": "b2", "timeoutMs": 1000, "persistent": false}));
    assert!(cut(false, &[monitor]));
}

#[test]
fn nothing_was_running() {
    assert!(!cut(true, &[says(-50)]));
    for how in ["completed", "failed", "killed", "stopped"] {
        assert!(!cut(true, &[command(-60), told(-10, "b1", how)]), "{how}");
    }
    assert!(!cut(false, &[command(-60), told(5, "b1", "completed")]), "finished while the switch began");
    assert!(!cut(false, &[command(-60), result(-30, json!({"task_id": "b1", "message": "Successfully stopped"}))]));
    assert!(!cut(false, &[command(-7200)]), "of an earlier run of the session");
    let monitor = result(-60, json!({"taskId": "b2", "timeoutMs": 1000}));
    let event = |e: &str| json!({"type": "queue-operation", "timestamp": stamp(-20), "content": format!("<task-notification><task-id>b2</task-id><event>{e}</event></task-notification>")}).to_string();
    assert!(cut(false, &[monitor.clone(), event("line 7")]), "it only reported");
    assert!(!cut(false, &[monitor, event("[Monitor expired after 30m]")]));
    // A list entry, not something running.
    assert!(!cut(true, &[result(-60, json!({"taskId": "3", "success": true}))]));
}

#[test]
fn a_chat_that_went_on_is_left_alone() {
    assert!(!cut(true, &[command(-60), says(30)]));
    let you = json!({"type": "user", "timestamp": stamp(25), "message": {"content": "go on"}}).to_string();
    assert!(!cut(true, &[command(-60), you]));
}

#[test]
fn agents_count_only_in_a_session_at_work() {
    let new = result(-60, json!({"isAsync": true, "agentId": "a1", "status": "async_launched"}));
    let again = result(-20, json!({"success": true, "resumedAgentId": "a1"}));
    assert!(cut(true, &[new.clone()]));
    assert!(!cut(false, &[new.clone()]), "its end was not told");
    assert!(!cut(true, &[new.clone(), told(-30, "a1", "completed")]));
    assert!(cut(true, &[new, told(-30, "a1", "completed"), again]));
}

#[test]
fn one_notice_for_several() {
    let two = "<task-notification><task-id>b1</task-id><task-id>b2</task-id><status>completed</status></task-notification>";
    let line = json!({"type": "user", "timestamp": stamp(-5), "message": {"content": two}}).to_string();
    assert!(!cut(false, &[command(-60), result(-60, json!({"backgroundTaskId": "b2"})), line]));
}

#[test]
fn odd_lines_do_not_stop_it() {
    assert!(cut(false, &["{\"type\":\"user\" broken".into(), json!({"type": "user"}).to_string(), command(-60), String::new()]));
}

#[test]
fn from_the_files_to_the_cards() {
    let dir = usage_log::tests::temp_dir("left");
    let (list, records) = (dir.join("sessions"), dir.join("projects").join("D--x"));
    fs::create_dir_all(&list).unwrap();
    fs::create_dir_all(&records).unwrap();
    fs::write(records.join(format!("{ID}.jsonl")), command(-60)).unwrap();
    let put = |pid: u32, more: Value| {
        let mut s = json!({"pid": pid, "procStart": "77", "sessionId": ID, "startedAt": AT - 3_600_000, "entrypoint": "claude-desktop", "hostSessionId": format!("local_{pid}"), "status": "idle"});
        s.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        fs::write(list.join(format!("{pid}.json")), s.to_string()).unwrap();
    };
    put(1, json!({}));
    put(2, json!({"entrypoint": "cli"})); // a terminal: the switch does not close it
    put(3, json!({"status": "waiting"}));
    put(4, json!({})); // left behind by a killed process
    put(5, json!({"sessionId": "../x"}));
    fs::write(list.join("1.abc.key"), "not read").unwrap();
    let mut v = live(&dir, AT, |pid, start| pid != 4 && start == 77);
    assert_eq!(v, [Live { over: i64::MAX, ..chat(false) }]);
    v[0].over = AT + 21_000;
    assert_eq!(left(&dir, &v, |_, _| false), HashSet::from(["local_1.json".to_string()]));
    assert!(left(&dir, &v, |pid, start| (pid, start) == (1, 77)).is_empty(), "the switch did not close it");
    assert!(live(Path::new("no such folder"), AT, |_, _| true).is_empty());
}

// Read only: what a switch right now would cut off.
#[test]
#[ignore = "reads the real Claude Code folder"]
#[cfg(windows)]
fn real_sessions() {
    let dir = home().join(".claude");
    let t = std::time::Instant::now();
    let v = live(&dir, now(), desktop::runs_since);
    println!("{} running in {:?}", v.len(), t.elapsed());
    for l in &v {
        let t = std::time::Instant::now();
        println!("{} busy {} left {} in {:?}", l.card, l.busy, !left(&dir, std::slice::from_ref(l), |_, _| false).is_empty(), t.elapsed());
    }
}
