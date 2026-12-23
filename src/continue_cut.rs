// After a Claude Desktop switch: the chats it cut off go on, through Claude Code itself, run
// hidden (docs/specs/continue-cut.md).

use crate::cli_renew::{find_claude, hidden};
use crate::desktop::{Cut, Marks};
use crate::*;

// The user's own words (2026-12-23).
const MESSAGE: &str = "tiếp tục vì tôi mới đổi account";
// Claude Desktop, or you, may continue a chat first.
const WAIT: Duration = Duration::from_secs(60);
// Each one reads its whole conversation again, which uses quota.
const MOST: usize = 5;

const STALE_MS: i64 = 10 * 60_000;

const NO_CLAUDE: &str = "Claude Desktop: chats were cut off, but Claude Code was not found to continue them";

fn continuing(cuts: &[Cut]) -> String {
    let titles: Vec<&str> = cuts.iter().map(|c| c.title.as_str()).collect();
    let chats = if cuts.len() == 1 { "1 chat" } else { &format!("{} chats", cuts.len()) };
    format!("Claude Desktop: continuing {chats} the switch cut off ({})", titles.join(", "))
}

fn stopped(title: &str) -> String {
    format!("Claude Desktop: the chat “{title}” could not go on")
}

// What is still to be looked at: switches close together are taken as one.
#[derive(Default)]
struct Pending {
    // Goes up with each switch: only the last one's thread goes on.
    turn: u64,
    // When the first of them began, and the marks there were then.
    first: Option<(i64, Marks)>,
}

pub(crate) struct Continuer {
    pending: Mutex<Pending>,
    wait: Duration,
    // Continues one chat and says whether that worked; None: no Claude Code. Tests put
    // their own here.
    run: Box<dyn Fn(&Cut) -> Option<bool> + Send + Sync>,
}

impl Default for Continuer {
    fn default() -> Self {
        // Tests build Apps too: none of them may start the real Claude Code.
        Continuer { pending: Default::default(), wait: WAIT, run: Box::new(|c| if cfg!(test) { None } else { run(c) }) }
    }
}

fn run(c: &Cut) -> Option<bool> {
    let exe = find_claude(&home(), std::env::var_os("PATH").as_deref())?;
    Some(command(&exe, c).status().is_ok_and(|s| s.success()))
}

impl App {
    // Just before a switch closes Claude Desktop; None: nothing is to be continued.
    pub(crate) fn before_cut(&self, dir: &Path) -> Option<Marks> {
        let on = !self.demo && self.st.lock().unwrap().settings.continue_cut;
        on.then(|| desktop::marks(dir))
    }

    // On the switch's own thread, once it is over. `before`: from before_cut.
    pub(crate) fn continue_cut(self: &Arc<Self>, dir: &Path, before: Marks) {
        let turn = {
            let mut p = self.continuer.pending.lock().unwrap();
            // One left over from a switch long ago is not taken up again.
            let first = p.first.take().filter(|(t, _)| now() - t < STALE_MS).unwrap_or((now(), before));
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
        let mut cuts = desktop::cut_since(dir, &before);
        cuts.truncate(MOST);
        if cuts.is_empty() {
            return;
        }
        self.note(continuing(&cuts));
        for c in cuts {
            let app = self.clone();
            thread::spawn(move || match (app.continuer.run)(&c) {
                Some(true) => {}
                Some(false) => app.note(stopped(&c.title)),
                None => app.note_once(NO_CLAUDE),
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
    cmd
}

#[cfg(test)]
#[path = "continue_cut_tests.rs"]
mod tests;
