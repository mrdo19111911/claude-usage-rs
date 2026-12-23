// After a Claude Desktop switch: the chats it cut off go on, through Claude Code itself, run
// hidden (docs/specs/continue-cut.md).

use crate::cli_renew::{find_claude, hidden};
use crate::desktop::{Cut, Marks};
use crate::left_running::{left, live, Live};
use crate::*;
use std::collections::HashSet;

// The user's own words (2026-12-23).
const MESSAGE: &str = "tiếp tục vì tôi mới đổi account";
// Claude Desktop, or you, may continue a chat first.
const WAIT: Duration = Duration::from_secs(60);
// Each one reads its whole conversation again, which uses quota.
const MOST: usize = 10;

const STALE_MS: i64 = 10 * 60_000;

const NO_CLAUDE: &str = "Claude Desktop: chats were cut off, but Claude Code was not found to continue them";

// `more`: left out, over MOST.
fn continuing(cuts: &[Cut], more: usize) -> String {
    let titles: Vec<&str> = cuts.iter().map(|c| c.title.as_str()).collect();
    let chats = if cuts.len() == 1 { "1 chat" } else { &format!("{} chats", cuts.len()) };
    let rest = if more > 0 { format!("; {more} more left as they are") } else { String::new() };
    format!("Claude Desktop: continuing {chats} the switch cut off ({}){rest}", titles.join(", "))
}

fn stopped(title: &str) -> String {
    format!("Claude Desktop: the chat “{title}” could not go on")
}

// What there was just before a switch.
#[derive(Default)]
pub(crate) struct Before {
    marks: Marks,
    live: Vec<Live>,
}

// What is still to be looked at: switches close together are taken as one.
#[derive(Default)]
struct Pending {
    // Goes up with each switch: only the last one's thread goes on.
    turn: u64,
    // When the first of them ended, and what there was before it.
    first: Option<(i64, Before)>,
}

pub(crate) struct Continuer {
    pending: Mutex<Pending>,
    // Session ids being continued now: a run may take hours, and switches go on.
    at_work: Mutex<HashSet<String>>,
    wait: Duration,
    // Claude Code's own folder.
    claude_dir: PathBuf,
    // Continues one chat and says whether that worked; None: no Claude Code. Tests put
    // their own here.
    run: Box<dyn Fn(&Cut) -> Option<bool> + Send + Sync>,
}

impl Default for Continuer {
    fn default() -> Self {
        // Tests build Apps too: none of them may start the real Claude Code.
        let claude_dir = std::env::var_os("CLAUDE_CONFIG_DIR").map_or_else(|| home().join(".claude"), PathBuf::from);
        let claude_dir = if cfg!(test) { PathBuf::new() } else { claude_dir };
        Continuer { pending: Default::default(), at_work: Default::default(), wait: WAIT, claude_dir, run: Box::new(|c| if cfg!(test) { None } else { run(c) }) }
    }
}

fn run(c: &Cut) -> Option<bool> {
    let exe = find_claude(&home(), std::env::var_os("PATH").as_deref())?;
    Some(command(&exe, c).status().is_ok_and(|s| s.success()))
}

#[cfg(windows)]
use crate::desktop::runs_since;
// No Claude Desktop switching there.
#[cfg(not(windows))]
fn runs_since(_pid: u32, _start: u64) -> bool {
    false
}

impl App {
    // Just before a switch closes Claude Desktop; None: nothing is to be continued.
    pub(crate) fn before_cut(&self, dir: &Path) -> Option<Before> {
        let on = !self.demo && self.st.lock().unwrap().settings.continue_cut;
        on.then(|| Before { marks: desktop::marks(dir), live: live(&self.continuer.claude_dir, now(), runs_since) })
    }

    // On the switch's own thread, once it is over. `before`: from before_cut.
    pub(crate) fn continue_cut(self: &Arc<Self>, dir: &Path, mut before: Before) {
        before.live.iter_mut().for_each(|l| l.over = now());
        let turn = {
            let mut p = self.continuer.pending.lock().unwrap();
            // One left over from a switch long ago is not taken up again.
            let first = match p.first.take().filter(|(t, _)| now() - t < STALE_MS) {
                Some((t, mut b)) => {
                    b.live.extend(before.live); // each is judged by its own switch
                    (t, b)
                }
                None => (now(), before),
            };
            (p.turn, p.first) = (p.turn + 1, Some(first));
            p.turn
        };
        thread::sleep(self.continuer.wait);
        // Another switch runs: Desktop is closed or just back. Its own thread does it all.
        if self.switching.load(Ordering::SeqCst) {
            return;
        }
        let first = {
            let mut p = self.continuer.pending.lock().unwrap();
            if p.turn != turn {
                return;
            }
            p.first.take()
        };
        let Some((_, before)) = first else { return };
        // Turned off meanwhile: not started.
        if !self.st.lock().unwrap().settings.continue_cut {
            return;
        }
        let mut cuts = desktop::cut_since(dir, &before.marks, &left(&self.continuer.claude_dir, &before.live, runs_since));
        let mut at_work = self.continuer.at_work.lock().unwrap();
        cuts.retain(|c| !at_work.contains(&c.cli_id));
        let more = cuts.len().saturating_sub(MOST);
        cuts.truncate(MOST);
        at_work.extend(cuts.iter().map(|c| c.cli_id.clone()));
        drop(at_work);
        if cuts.is_empty() {
            return;
        }
        self.note(continuing(&cuts, more));
        for c in cuts {
            let app = self.clone();
            thread::spawn(move || {
                let done = (app.continuer.run)(&c);
                app.continuer.at_work.lock().unwrap().remove(&c.cli_id);
                match done {
                    Some(true) => {}
                    Some(false) => app.note(stopped(&c.title)),
                    None => app.note_once(NO_CLAUDE),
                }
            });
        }
    }

    fn note(&self, msg: String) {
        let mut st = self.st.lock().unwrap();
        self.log(&mut st, msg);
        self.save(&st);
    }

    // The same line for several chats is written once.
    fn note_once(&self, msg: &str) {
        let mut st = self.st.lock().unwrap();
        if st.events.first().map(|e| e.msg.as_str()) != Some(msg) {
            self.log(&mut st, msg.into());
            self.save(&st);
        }
    }
}

// The session's permission mode as Claude Code's option takes it.
fn mode(card: &str) -> &str {
    match card {
        "acceptEdits" | "auto" | "plan" | "dontAsk" => card,
        // Never unchecked with nobody there.
        "bypassPermissions" => "auto",
        _ => "manual",
    }
}

fn command(exe: &Path, c: &Cut) -> Command {
    let mut cmd = hidden(exe, &c.cwd);
    cmd.args(["-p", "--resume", &c.cli_id, "--permission-mode", mode(&c.mode), "--permission-prompts", "none"]);
    for (option, value) in [("--model", &c.model), ("--effort", &c.effort)] {
        if let Some(v) = value {
            cmd.args([option, v]);
        }
    }
    cmd.args(["--", MESSAGE]);
    // It waits for its background commands, but for its agents only 10 minutes: 0 is no limit.
    cmd.env("CLAUDE_CODE_PRINT_BG_WAIT_CEILING_MS", "0");
    cmd
}

#[cfg(test)]
#[path = "continue_cut_tests.rs"]
mod tests;
