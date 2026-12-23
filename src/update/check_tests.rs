// What GitHub's answer starts: the 3 days, or a retry at the next hourly look
// (docs/specs/update.md, "When").

use super::*;

fn app(auto_update: bool) -> App {
    static N: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!("cud-upd-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let _ = fs::remove_dir_all(&dir);
    let app = App {
        st: Mutex::new(State::default()),
        demo: false,
        data_file: dir.join("state.json"),
        creds_file: dir.join(".credentials.json"),
        claude_json: dir.join(".claude.json"),
        keychain: false,
        http: ureq::AgentBuilder::new().build(),
        polling: AtomicBool::new(false),
        last_poll: AtomicI64::new(0),
        seq: AtomicU64::new(0),
        port: 0,
        desktop_dir: None,
        desktop_store: desktop::Store { root: dir.join("desktop") },
        switching: AtomicBool::new(false), desktop_auto_at: AtomicI64::new(0),
        login: Mutex::new(None),
        desktop_expect: Mutex::new(None),
        update: Mutex::new(Status::default()),
        gemini_sigs: Default::default(),
        gemini_watch: Default::default(), cli_renew: Default::default(), continuer: Default::default(),
        usage_log: Default::default(),
    };
    app.st.lock().unwrap().settings.auto_update = auto_update;
    app
}

fn release(tag: &str) -> Result<Value, String> {
    Ok(json!({"tag_name": tag, "html_url": format!("https://github.com/o/r/releases/tag/{tag}")}))
}

const DAY: i64 = 24 * 3_600_000;

#[test]
fn a_newer_version_to_install_keeps_the_next_look_due() {
    let a = app(true);
    a.st.lock().unwrap().update_checked_at = Some(DAY);
    a.take_answer(release("v999.0.0"), 10 * DAY).unwrap();
    assert_eq!(a.update.lock().unwrap().phase, Phase::Available);
    let last = a.st.lock().unwrap().update_checked_at;
    if !INSTALLS {
        assert_eq!(last, Some(10 * DAY), "macOS installs nothing: the 3 days start");
        return;
    }
    assert_eq!(last, Some(DAY), "not saved: the install is tried again");
    assert!(check_due(last, 10 * DAY + 3_600_000), "the next hourly look checks and installs");
}

#[test]
fn up_to_date_or_auto_update_off_starts_the_3_days() {
    let a = app(true);
    a.take_answer(release(&format!("v{VERSION}")), 10 * DAY).unwrap();
    assert_eq!(a.st.lock().unwrap().update_checked_at, Some(10 * DAY));
    let a = app(false);
    a.take_answer(release("v999.0.0"), 10 * DAY).unwrap();
    assert_eq!(a.update.lock().unwrap().phase, Phase::Available);
    assert_eq!(a.st.lock().unwrap().update_checked_at, Some(10 * DAY), "installed by hand");
}

// docs/specs/update.md, "After a restart": the offer is saved, so it is shown again.
#[test]
fn a_found_version_is_offered_again_after_a_restart() {
    let a = app(false);
    a.take_answer(release("v999.0.0"), 10 * DAY).unwrap();
    let found = a.st.lock().unwrap().update_found.clone();
    assert_eq!(found.as_ref().map(|f| f.0.as_str()), Some("999.0.0"));
    let mut u = Status::default();
    offer_again(&mut u, found.as_ref());
    assert_eq!((u.phase, u.latest.as_deref()), (Phase::Available, Some("999.0.0")));
    assert_eq!(u.url.as_deref(), Some("https://github.com/o/r/releases/tag/v999.0.0"));
    // Installed since, or GitHub now says up to date: no offer.
    let mut u = Status::default();
    offer_again(&mut u, Some(&(VERSION.to_string(), None)));
    assert_eq!(u.phase, Phase::Idle);
    a.take_answer(release(&format!("v{VERSION}")), 11 * DAY).unwrap();
    assert_eq!(a.st.lock().unwrap().update_found, None);
    // A failed check keeps what was found.
    a.take_answer(release("v999.0.0"), 12 * DAY).unwrap();
    let _ = a.take_answer(Err("offline".into()), 13 * DAY);
    assert!(a.st.lock().unwrap().update_found.is_some());
}

#[test]
fn a_failed_check_saves_nothing() {
    let a = app(true);
    assert!(a.take_answer(Err("Could not reach GitHub".into()), 10 * DAY).is_err());
    assert_eq!(a.st.lock().unwrap().update_checked_at, None);
    assert_eq!(a.update.lock().unwrap().phase, Phase::Error);
}
