// Claude Code's sign-in, renewed by Claude Code itself, run hidden (docs/specs/cli-renew.md).

use crate::*;
use std::ffi::OsStr;
use std::process::Stdio;

// In both errors of a sign-in that only Claude Code may renew (anthropic.rs).
const WAITING: &str = "Claude Code renews";
const RENEWED: &str = "Claude Code: sign-in renewed by itself";
const NOT_RENEWED: &str = "Claude Code: could not renew its sign-in by itself; open Claude Code once";

// The wait between two tries: the first, and the most it grows to.
const WAIT_MS: i64 = 10 * 60_000;
const MAX_TRY_WAIT_MS: i64 = 6 * HOUR;
// Ended sooner, it could be cut off between getting a new token and saving it.
const RUN_LIMIT: Duration = Duration::from_secs(3 * 60);
// "hi", asked for: a message also starts the 5-hour window, so that it ends sooner. The
// smallest model and no tools: it costs next to nothing.
const ARGS: [&str; 8] = ["-p", "hi", "--safe-mode", "--no-session-persistence", "--tools", "", "--model", "haiku"];

pub(crate) struct Renewer {
    // Never held while the state's lock is taken: public_state holds that one and asks here.
    pub(crate) tries: Mutex<Tries>,
    // Runs Claude Code in the folder given and waits for it to end; tests put their own here.
    pub(crate) run: Box<dyn Fn(&Path) + Send + Sync>,
}

#[derive(Default)]
pub(crate) struct Tries {
    // The account it runs for now.
    pub(crate) running: Option<String>,
    // The account the two below are about.
    pub(crate) id: String,
    pub(crate) failed: u32,
    pub(crate) next_at: i64,
}

impl Default for Renewer {
    fn default() -> Self {
        // Tests build Apps too: none of them may start the real Claude Code.
        let run = |dir: &Path| if !cfg!(test) { run_claude(dir) };
        Renewer { tries: Default::default(), run: Box::new(run) }
    }
}

// Held by the thread that runs Claude Code: `running` is cleared however that ends. It goes
// last, after the outcome is noted, so no tick starts a second run in between.
struct Running(Arc<App>);

impl Drop for Running {
    fn drop(&mut self) {
        self.0.cli_renew.tries.lock().unwrap().running = None;
    }
}

impl App {
    // Starts Claude Code hidden when the account it uses waits for a renewal. `force`: you
    // asked for a check, so the wait between tries is skipped. Returns at once.
    pub(crate) fn renew_cli(self: &Arc<Self>, force: bool) {
        let Some((id, saved)) = self.begin_cli_renewal(force) else { return };
        let held = Running(self.clone());
        thread::spawn(move || held.0.run_cli_renewal(&id, &saved));
    }

    // Whether it runs for this account now.
    pub(crate) fn cli_renewing(&self, id: &str) -> bool {
        self.cli_renew.tries.lock().unwrap().running.as_deref() == Some(id)
    }

    // The account to renew now, marked as running, and its saved tokens; None: nothing to do.
    fn begin_cli_renewal(&self, force: bool) -> Option<(String, Value)> {
        if self.demo || self.switching.load(Ordering::SeqCst) {
            return None;
        }
        // A Claude Code switch writes under this lock, so none is half-way here.
        let st = self.st.lock().unwrap();
        let id = st.active_id.as_ref().filter(|_| st.settings.renew_cli)?;
        let a = st.accounts.iter().find(|a| &a.id == id)?;
        if !a.error.as_deref().is_some_and(|e| e.contains(WAITING)) {
            return None;
        }
        let mut tries = self.cli_renew.tries.lock().unwrap();
        if tries.running.is_some() {
            return None;
        }
        if &tries.id != id {
            *tries = Tries { id: id.clone(), ..Default::default() };
        }
        if !force && now() < tries.next_at {
            return None;
        }
        tries.running = Some(id.clone());
        Some((id.clone(), a.creds.clone()))
    }

    // On its own thread; no lock is held while Claude Code runs.
    fn run_cli_renewal(&self, id: &str, saved: &Value) {
        // Signed out just now: nothing to renew.
        let Some(old) = self.read_live() else { return };
        // Renewed already (you opened Claude Code just now): only its figures are asked for.
        let already = renewed(saved, Some(&old));
        if !already {
            (self.cli_renew.run)(self.data_dir());
        }
        let ok = already || renewed(&old, self.read_live().as_ref());
        let mut st = self.st.lock().unwrap();
        // Switched to another account meanwhile: the live sign-in says nothing about this one.
        if st.active_id.as_deref().is_some_and(|now_on| now_on != id) {
            return;
        }
        if ok {
            // Checked on the next tick, which first takes over the new tokens (sync_active).
            // Until then no error: the card would ask to open Claude Code for a moment.
            if let Some(a) = st.accounts.iter_mut().find(|a| a.id == id) {
                (a.next_check, a.error) = (0, None);
            }
        }
        if !already {
            let first = {
                let mut tries = self.cli_renew.tries.lock().unwrap();
                tries.failed = if ok { 0 } else { tries.failed + 1 };
                // After a success too: a new token refused as well must not start it every tick.
                tries.next_at = now() + wait_ms(tries.failed);
                tries.failed == 1
            };
            if ok || first {
                self.log(&mut st, if ok { RENEWED } else { NOT_RENEWED }.into());
            }
        }
        self.save(&st);
    }
}

// How long until the next try, after `failed` failures in a row.
fn wait_ms(failed: u32) -> i64 {
    (WAIT_MS << failed.saturating_sub(1).min(6)).min(MAX_TRY_WAIT_MS)
}

// Whether the live sign-in was renewed: another access token, and not one that has expired.
// Claude Code's exit code does not say (0 even when the renewal failed).
fn renewed(old: &Value, new: Option<&Value>) -> bool {
    new.is_some_and(|n| n.get("accessToken") != old.get("accessToken") && !expires_soon(n))
}

// Claude Code's program: where its own installer puts it, else on PATH (`path`).
pub(crate) fn find_claude(home: &Path, path: Option<&OsStr>) -> Option<PathBuf> {
    let names: &[&str] = if cfg!(windows) { &["claude.exe", "claude.cmd"] } else { &["claude"] };
    // Claude Desktop's own claude.exe opens the app.
    let desktop = |d: &Path| d.iter().any(|p| ["WindowsApps", "AnthropicClaude"].iter().any(|x| p.eq_ignore_ascii_case(x)));
    // A relative folder on PATH would be looked up in whatever folder SCAS was started from.
    let on_path = path.into_iter().flat_map(std::env::split_paths).filter(|d| d.is_absolute());
    std::iter::once(home.join(".local").join("bin"))
        .chain(on_path)
        .filter(|d| !desktop(d))
        .flat_map(|d| names.iter().map(move |n| d.join(n)))
        .find(|p| p.is_file())
}

// Variables not handed on: a key or another address there would make Claude Code use something
// else than its sign-in. Which folder that sign-in is in (CLAUDE_CONFIG_DIR) stays.
fn taken_out(var: &str) -> bool {
    let var = var.to_ascii_uppercase(); // Windows does not tell the cases apart
    (var.starts_with("CLAUDE") || var.starts_with("ANTHROPIC")) && var != "CLAUDE_CONFIG_DIR"
}

fn command(exe: &Path, dir: &Path) -> Command {
    let mut c = hidden(exe, dir);
    c.args(ARGS);
    c
}

// Claude Code on its own sign-in, in `dir`, with no window (continue_cut.rs too).
pub(crate) fn hidden(exe: &Path, dir: &Path) -> Command {
    let mut c = Command::new(exe);
    c.current_dir(dir).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    for (var, _) in std::env::vars_os().filter(|(v, _)| taken_out(&v.to_string_lossy())) {
        c.env_remove(var);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c
}

// The real run. Not found or not started: the sign-in stays as it was, which is the answer.
fn run_claude(dir: &Path) {
    let Some(exe) = find_claude(&home(), std::env::var_os("PATH").as_deref()) else { return };
    let _ = fs::create_dir_all(dir);
    if let Ok(child) = command(&exe, dir).spawn() {
        ran_ok(child, RUN_LIMIT);
    }
}

#[cfg(test)]
#[path = "cli_renew_tests.rs"]
mod tests;
