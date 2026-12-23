use super::*;

fn cut(mode: &str) -> Cut {
    Cut { cli_id: "id-1".into(), title: "Build".into(), cwd: std::env::temp_dir(), mode: mode.into(), model: Some("claude-opus-5-6".into()), effort: None, last_active: 0 }
}

#[test]
fn it_resumes_the_same_session_in_its_folder_with_the_message() {
    let c = command(Path::new("claude"), &cut("auto"));
    let args: Vec<_> = c.get_args().map(|a| a.to_str().unwrap()).collect();
    assert_eq!(args, ["-p", "--resume", "id-1", "--permission-mode", "auto", "--permission-prompts", "none", "--model", "claude-opus-5-6", "--", "tiếp tục vì tôi mới đổi account"]);
    assert_eq!(c.get_current_dir(), Some(std::env::temp_dir().as_path()));
}

#[test]
fn nobody_there_never_means_no_checks() {
    for (card, option) in [("auto", "auto"), ("acceptEdits", "acceptEdits"), ("plan", "plan"), ("dontAsk", "dontAsk"),
        ("bypassPermissions", "auto"), ("default", "manual"), ("", "manual"), ("new one", "manual")] {
        assert_eq!(mode(card), option, "{card}");
    }
}

#[test]
fn the_events_name_the_chats() {
    let one = cut("auto");
    assert_eq!(continuing(&[one.clone()]), "Claude Desktop: continuing 1 chat the switch cut off (Build)");
    let two = Cut { title: "Fix".into(), ..one.clone() };
    assert_eq!(continuing(&[one, two]), "Claude Desktop: continuing 2 chats the switch cut off (Build, Fix)");
    assert_eq!(stopped("Build"), "Claude Desktop: the chat “Build” could not go on");
}

#[test]
fn off_unless_turned_on() {
    assert!(!State::default().settings.continue_cut);
    // A state saved by an older version has no such setting.
    let mut old = serde_json::to_value(State::default().settings).unwrap();
    old.as_object_mut().unwrap().remove("continueCut");
    assert!(!serde_json::from_value::<Settings>(old).unwrap().continue_cut);
}

// ----- the whole step, with a stand-in for Claude Code -----

const B: &str = "bbbbbbbb-0000-4000-8000-000000000002";

// An App with the setting on and `n` chats cut off; what it continued, and its folder.
fn with_chats(tag: &str, n: u8, wait_ms: u64) -> (App, Arc<Mutex<Vec<String>>>, PathBuf) {
    let dir = crate::usage_log::tests::temp_dir(&format!("continue-{tag}"));
    fs::write(dir.join("config.json"), json!({"oauth:x": "opaque", "lastKnownAccountUuid": B}).to_string()).unwrap();
    let cards = dir.join("claude-code-sessions").join(B).join(B);
    fs::create_dir_all(&cards).unwrap();
    for i in 0..n {
        let card = json!({"sessionId": format!("local_{i}"), "cliSessionId": format!("dddddddd-0000-4000-8000-{i:012}"), "cwd": dir,
            "title": format!("chat {i}"), "interruptedByQuitAt": 1000, "lastActivityAt": i});
        fs::write(cards.join(format!("local_{i}.json")), card.to_string()).unwrap();
    }
    let mut app = crate::usage_log::tests::test_app(&dir);
    app.st.get_mut().unwrap().settings.continue_cut = true;
    let ran = Arc::new(Mutex::new(vec![]));
    let r = ran.clone();
    app.continuer = Continuer { pending: Default::default(), wait: Duration::from_millis(wait_ms), run: Box::new(move |c| {
        r.lock().unwrap().push(c.title.clone());
        Some(c.title != "chat 0")
    }) };
    (app, ran, dir)
}

// Chat 0's card, cut off once more.
fn again(dir: &Path) -> String {
    json!({"sessionId": "local_0", "cliSessionId": "dddddddd-0000-4000-8000-000000000000", "cwd": dir, "title": "chat 0", "interruptedByQuitAt": 2000}).to_string()
}

// Waits for `n` of them, then a little longer for one too many.
fn settled(ran: &Mutex<Vec<String>>, n: usize) -> Vec<String> {
    for _ in 0..1000 {
        if ran.lock().unwrap().len() >= n { break }
        thread::sleep(Duration::from_millis(5));
    }
    thread::sleep(Duration::from_millis(100));
    let mut v = ran.lock().unwrap().clone();
    v.sort();
    v
}

#[test]
fn the_latest_five_go_on() {
    let (app, ran, dir) = with_chats("five", 7, 0);
    Arc::new(app).continue_cut(&dir, Marks::new());
    assert_eq!(settled(&ran, 5), ["chat 2", "chat 3", "chat 4", "chat 5", "chat 6"]);
}

#[test]
fn one_that_fails_is_said() {
    let (app, ran, dir) = with_chats("fails", 1, 0);
    let app = Arc::new(app);
    app.continue_cut(&dir, Marks::new());
    settled(&ran, 1);
    let events: Vec<String> = app.st.lock().unwrap().events.iter().map(|e| e.msg.clone()).collect();
    assert_eq!(events, [stopped("chat 0"), "Claude Desktop: continuing 1 chat the switch cut off (chat 0)".into()]);
}

#[test]
fn nothing_when_off_in_the_demo_or_while_another_switch_runs() {
    let set: [(&str, fn(&mut App)); 3] = [
        ("off", |a| a.st.get_mut().unwrap().settings.continue_cut = false),
        ("demo", |a| a.demo = true),
        ("switching", |a| a.switching.store(true, Ordering::SeqCst)),
    ];
    for (why, change) in set {
        let (mut app, ran, dir) = with_chats(why, 1, 0);
        change(&mut app);
        // As switch.rs does it.
        if let Some(before) = app.before_cut(&dir) {
            fs::write(dir.join("claude-code-sessions").join(B).join(B).join("local_0.json"), again(&dir)).unwrap();
            Arc::new(app).continue_cut(&dir, before);
        }
        assert!(settled(&ran, 0).is_empty(), "{why}");
    }
}

#[test]
fn two_switches_close_together_continue_a_chat_once() {
    let (app, ran, dir) = with_chats("twice", 2, 300);
    let app = Arc::new(app);
    let (a, d) = (app.clone(), dir.clone());
    let first = thread::spawn(move || a.continue_cut(&d, Marks::new()));
    thread::sleep(Duration::from_millis(50));
    // Its marks were taken after the chats were cut: they are found by the first one's.
    let before = app.before_cut(&dir).unwrap();
    assert_eq!(before.len(), 2);
    app.continue_cut(&dir, before);
    first.join().unwrap();
    assert_eq!(settled(&ran, 2), ["chat 0", "chat 1"]);
}
