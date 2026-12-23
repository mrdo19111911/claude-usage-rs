// note_hook.rs: the --note-session SessionStart hook in Claude Code's settings.json.
// Temp folders only; the real ~/.claude/settings.json is never touched.

use super::*;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

fn temp_dir(tag: &str) -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let d = std::env::temp_dir().join(format!("scas-hook-{tag}-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

const EXE: &str = r"C:\Program Files\SCAS\scas.exe";
const CMD: &str = "\"C:/Program Files/SCAS/scas.exe\" --note-session";
const HANDOFF: &str = r#"node "C:/Users/me/.claude/hooks/handoff.js" sessionstart"#;

fn existing() -> Value {
    json!({
        "model": "opus",
        "hooks": {
            "PreToolUse": [{"matcher": "Bash", "hooks": [{"type": "command", "command": "echo hi"}]}],
            "SessionStart": [{"matcher": "startup|resume|clear|compact", "hooks": [{"type": "command", "command": HANDOFF}]}]
        },
        "theme": "dark"
    })
}

fn write(p: &Path, v: &Value) {
    fs::write(p, serde_json::to_string_pretty(v).unwrap()).unwrap();
}

fn load(p: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(p).unwrap()).unwrap()
}

fn ours() -> Value {
    json!({"matcher": "startup", "hooks": [{"type": "command", "command": CMD}]})
}

#[test]
fn creates_the_file_and_its_folder_from_nothing() {
    let p = temp_dir("new").join(".claude").join("settings.json");
    assert_eq!(ensure(&p, Path::new(EXE)), Ok(true));
    assert_eq!(load(&p), json!({"hooks": {"SessionStart": [ours()]}}));
    assert!(fs::read_to_string(&p).unwrap().contains("\n  \"hooks\""), "2-space indent");
    assert!(!p.with_extension("cud.tmp").exists());
}

#[test]
fn merges_keeping_other_settings_their_order_and_the_handoff_hook() {
    let p = temp_dir("merge").join("settings.json");
    write(&p, &existing());
    assert_eq!(ensure(&p, Path::new(EXE)), Ok(true));
    let v = load(&p);
    let keys: Vec<_> = v.as_object().unwrap().keys().cloned().collect();
    assert_eq!(keys, ["model", "hooks", "theme"]);
    let hook_keys: Vec<_> = v["hooks"].as_object().unwrap().keys().cloned().collect();
    assert_eq!(hook_keys, ["PreToolUse", "SessionStart"]);
    assert_eq!(v["hooks"]["PreToolUse"], existing()["hooks"]["PreToolUse"]);
    let starts = v["hooks"]["SessionStart"].as_array().unwrap();
    assert_eq!(starts.len(), 2);
    assert_eq!(starts[0], existing()["hooks"]["SessionStart"][0]);
    assert_eq!(starts[1], ours());
}

#[test]
fn a_second_call_changes_nothing() {
    let p = temp_dir("again").join("settings.json");
    write(&p, &existing());
    assert_eq!(ensure(&p, Path::new(EXE)), Ok(true));
    let before = fs::read_to_string(&p).unwrap();
    assert_eq!(ensure(&p, Path::new(EXE)), Ok(false));
    assert_eq!(fs::read_to_string(&p).unwrap(), before);
}

#[test]
fn an_old_path_is_updated_in_place_without_a_duplicate() {
    let p = temp_dir("stale").join("settings.json");
    let mut v = existing();
    let old = json!({"type": "command", "command": "\"D:/old/SCAS/scas.exe\" --note-session", "timeout": 5});
    v["hooks"]["SessionStart"][0]["hooks"].as_array_mut().unwrap().push(old);
    write(&p, &v);
    assert_eq!(ensure(&p, Path::new(EXE)), Ok(true));
    let got = load(&p);
    let starts = got["hooks"]["SessionStart"].as_array().unwrap();
    assert_eq!(starts.len(), 1, "no new entry: {got}");
    assert_eq!(starts[0]["hooks"][0]["command"], HANDOFF);
    assert_eq!(starts[0]["hooks"][1], json!({"type": "command", "command": CMD, "timeout": 5}));
}

#[test]
fn bad_json_or_not_an_object_is_left_untouched() {
    let d = temp_dir("bad");
    for (i, text) in ["{ \"model\": ", "[1, 2]", "{\"hooks\": []}"].iter().enumerate() {
        let p = d.join(format!("settings{i}.json"));
        fs::write(&p, text).unwrap();
        assert!(ensure(&p, Path::new(EXE)).is_err(), "{text}");
        assert_eq!(fs::read_to_string(&p).unwrap(), *text);
        if i < 2 {
            assert!(remove(&p).is_err(), "{text}");
            assert_eq!(fs::read_to_string(&p).unwrap(), *text);
        }
    }
}

#[test]
fn a_dev_build_does_not_touch_the_hook() {
    let p = temp_dir("dev").join("settings.json");
    write(&p, &existing());
    let before = fs::read_to_string(&p).unwrap();
    for exe in [r"D:\Work\claude-usage-rs\target\debug\scas.exe", r"D:\x\Target\release\scas.exe"] {
        assert_eq!(ensure(&p, Path::new(exe)), Ok(false), "{exe}");
    }
    assert_eq!(fs::read_to_string(&p).unwrap(), before);
    let missing = temp_dir("dev2").join("settings.json");
    assert_eq!(ensure(&missing, Path::new(r"C:\src\target\debug\scas.exe")), Ok(false));
    assert!(!missing.exists());
}

#[test]
fn remove_keeps_other_hooks_and_drops_what_it_emptied() {
    let p = temp_dir("rm").join("settings.json");
    write(&p, &existing());
    ensure(&p, Path::new(EXE)).unwrap();
    assert_eq!(remove(&p), Ok(true));
    assert_eq!(load(&p), existing());
    assert_eq!(remove(&p), Ok(false), "nothing left to remove");
}

#[test]
fn remove_drops_session_start_and_hooks_when_empty() {
    let p = temp_dir("rm-all").join("settings.json");
    ensure(&p, Path::new(EXE)).unwrap();
    let mut v = load(&p);
    v["model"] = json!("opus");
    write(&p, &v);
    assert_eq!(remove(&p), Ok(true));
    assert_eq!(load(&p), json!({"model": "opus"}));
}

#[test]
fn remove_on_a_missing_file_does_nothing() {
    let p = temp_dir("rm-none").join("settings.json");
    assert_eq!(remove(&p), Ok(false));
    assert!(!p.exists());
}
