// Starting Claude Desktop goes through a helper process: it must never be waited on
// forever, or the switch never ends and every later switch is refused.

use super::*;

fn cmd(line: &str) -> std::process::Child {
    Command::new("cmd").args(["/C", line]).spawn().unwrap()
}

#[test]
fn a_helper_that_ends_well_counts() {
    assert!(ran_ok(cmd("exit 0"), Duration::from_secs(20)));
}

#[test]
fn a_helper_that_fails_does_not() {
    assert!(!ran_ok(cmd("exit 3"), Duration::from_secs(20)));
}

#[test]
fn a_helper_that_hangs_is_given_up_on() {
    let t = Instant::now();
    // About 30 s of waiting, cut short.
    assert!(!ran_ok(cmd("ping -n 30 127.0.0.1 >nul"), Duration::from_millis(300)));
    assert!(t.elapsed() < Duration::from_secs(5), "waited {:?}", t.elapsed());
}
