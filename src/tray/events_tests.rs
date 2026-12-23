use super::*;

#[test]
fn exit_at_once_when_no_desktop_switch_runs() {
    assert_eq!(exit_step(true, false), ExitStep::Now);
}

#[test]
fn exit_waits_while_a_desktop_switch_runs() {
    assert_eq!(exit_step(true, true), ExitStep::Wait);
}

// docs/specs/relaunch.md: the process ends with its tray window.
#[test]
fn a_close_request_is_an_exit_request() {
    assert_eq!(closing(WM_CLOSE, 0), Some(Closing::Ask));
}

#[test]
fn a_session_ending_or_a_destroyed_window_exits_now() {
    assert_eq!(closing(WM_ENDSESSION, 1), Some(Closing::Now));
    assert_eq!(closing(WM_DESTROY, 0), Some(Closing::Now));
}

#[test]
fn a_cancelled_shutdown_and_other_messages_close_nothing() {
    assert_eq!(closing(WM_ENDSESSION, 0), None);
    assert_eq!(closing(WM_QUERYENDSESSION, 0), None);
    assert_eq!(closing(WM_TIMER, TIMER_REFRESH), None);
}

// docs/specs/modules.md, "When the tray reads the state".
#[test]
fn the_state_is_read_every_30_s_and_every_2_s_only_while_desktop_switches() {
    assert_eq!(tick_ms(false), 30_000);
    assert_eq!(tick_ms(true), 2_000);
}

#[test]
fn a_change_with_no_tray_window_does_nothing() {
    assert!(MSG_HWND.load(Ordering::SeqCst).is_null());
    changed();
}

#[test]
fn nothing_asked_nothing_done() {
    assert_eq!(exit_step(false, false), ExitStep::Stay);
    assert_eq!(exit_step(false, true), ExitStep::Stay);
}
