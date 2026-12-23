// Telling the normal and the demo instance's tray windows apart.

use super::*;

#[test]
fn normal_and_demo_classes_differ() {
    assert_eq!(tray_class(false), "cud-tray");
    assert_eq!(tray_class(true), "cud-tray-demo");
}

#[test]
fn demo_flag_read_from_state() {
    assert!(is_demo(r#"{"demo":true,"accounts":[]}"#));
    assert!(!is_demo(r#"{"demo":false,"accounts":[]}"#));
}

#[test]
fn missing_or_bad_state_is_not_demo() {
    assert!(!is_demo("{}"));
    assert!(!is_demo(""));
    assert!(!is_demo("not json"));
    // Only the top-level flag counts.
    assert!(!is_demo(r#"{"accounts":[{"demo":true}]}"#));
}

// docs/specs/relaunch.md: the running copy's window can come a moment after its mutex.
#[test]
fn the_running_window_is_found_as_soon_as_it_is_there() {
    let mut calls = 0;
    let found = found_within(30, std::time::Duration::ZERO, || {
        calls += 1;
        calls == 3
    });
    assert!(found);
    assert_eq!(calls, 3);
}

#[test]
fn no_window_gives_up_after_the_given_tries() {
    let mut calls = 0;
    let found = found_within(4, std::time::Duration::ZERO, || {
        calls += 1;
        false
    });
    assert!(!found);
    assert_eq!(calls, 4);
}

// docs/specs/relaunch.md: only a mutex this launch made itself makes it the first copy.
#[test]
fn only_a_new_mutex_makes_this_the_first_copy() {
    assert!(first_copy(false, 0));
    assert!(!first_copy(false, ERROR_ALREADY_EXISTS));
    // No handle (the running copy's mutex refuses us: elevated): not the first.
    assert!(!first_copy(true, ERROR_ACCESS_DENIED));
    assert!(!first_copy(true, 0));
}

#[test]
fn the_stuck_message_names_the_program_and_the_way_out() {
    assert!(words::STUCK.contains(words::APP));
    assert!(words::STUCK.contains("Task Manager"));
    assert!(words::STUCK.contains("scas.exe"));
}

#[test]
fn quit_with_none_running_is_done_at_once() {
    // A class no window has: nothing to ask, nothing to wait for.
    let t = std::time::Instant::now();
    assert!(quit_class("cud-tray-test-none"));
    assert!(t.elapsed() < std::time::Duration::from_secs(1));
}
