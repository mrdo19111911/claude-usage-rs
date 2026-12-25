// The Code sessions Claude Desktop had at work when it quit (docs/specs/continue-cut.md).

use super::sessions::Card;
use super::{sessions_load, signed_in};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

// Put on a session that was at work when Claude Desktop quit, or, when it could not write it
// then, at its next start; taken off once it goes on. The time in it is the quit or the
// session's last activity, so a time does not tell which quit it was: a new mark does.
const MARK: &str = "interruptedByQuitAt";

/// One session to go on with, as its card has it.
#[derive(Clone, Debug, PartialEq)]
pub struct Cut {
    pub cli_id: String,
    pub title: String,
    pub cwd: PathBuf,
    pub mode: String,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub last_active: i64,
}

/// Every mark there is now: (card, its time).
pub type Marks = HashSet<(String, i64)>;

pub fn marks(dir: &Path) -> Marks {
    let folders = sessions_load::load(&dir.join("claude-code-sessions"));
    folders.iter().flat_map(|f| &f.cards).filter_map(|(name, c)| Some((name.clone(), ms(&c.card, MARK)?))).collect()
}

/// The sessions with a mark that was not there `before`, and those whose card is in `also`,
/// latest first.
pub fn cut_since(dir: &Path, before: &Marks, also: &HashSet<String>) -> Vec<Cut> {
    let current = signed_in(dir);
    let folders = sessions_load::load(&dir.join("claude-code-sessions"));
    // One session has a copy per folder and Claude Desktop writes only the one it uses: the
    // last active copy decides, then the signed-in account's, then one with no mark.
    let mut cards: HashMap<&str, ((i64, bool, bool), &Card)> = HashMap::new();
    for f in &folders {
        for (name, card) in f.cards.iter().map(|(n, c)| (n, &c.card)) {
            let rank = (ms(card, "lastActivityAt").unwrap_or(0), Some(&f.account) == current.as_ref(), ms(card, MARK).is_none());
            let best = cards.entry(name).or_insert((rank, card));
            if rank > best.0 {
                *best = (rank, card);
            }
        }
    }
    let mut v: Vec<Cut> = cards.into_iter().filter(|(name, (_, c))| also.contains(*name) || ms(c, MARK).is_some_and(|m| !before.contains(&(name.to_string(), m)))).filter_map(|(_, (_, c))| cut(c)).collect();
    v.sort_by(|a, b| b.last_active.cmp(&a.last_active).then_with(|| a.cli_id.cmp(&b.cli_id)));
    v
}

fn ms(card: &Card, key: &str) -> Option<i64> {
    card.get(key).and_then(Value::as_f64).map(|n| n as i64)
}

fn cut(card: &Card) -> Option<Cut> {
    let text = |k: &str| card.get(k).and_then(Value::as_str);
    let on = |k: &str| card.get(k).and_then(Value::as_bool) == Some(true);
    if on("isArchived") || on("interruptedAtPermissionsCard") || text("scheduledTaskId").is_some() {
        return None;
    }
    let cwd = PathBuf::from(text("cwd")?);
    // A network folder may ask for a sign-in, or hang.
    if !cwd.is_absolute() || text("cwd")?.starts_with(r"\\") || !cwd.is_dir() {
        return None;
    }
    // These go on a command line: only what such a value looks like.
    let word = |k: &str| text(k).filter(|s| plain(s)).map(str::to_string);
    Some(Cut {
        cli_id: text("cliSessionId").filter(|s| super::valid_account_id(s))?.to_string(),
        title: text("title").unwrap_or("untitled").to_string(),
        cwd,
        mode: text("permissionMode").unwrap_or_default().to_string(),
        model: word("model"),
        effort: word("effort"),
        last_active: ms(card, "lastActivityAt").unwrap_or(0),
    })
}

fn plain(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_alphanumeric()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.[]".contains(&b))
}

#[cfg(test)]
#[path = "cut_tests.rs"]
mod tests;
