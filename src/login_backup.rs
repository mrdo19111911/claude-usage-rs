// Backups of Claude Code's login before a switch overwrites it, like Claude Desktop's
// (desktop/store.rs): `<data dir>/cli-backups/<time>/` holds Claude Code's credentials
// (its file, or the macOS Keychain entry) and state.json, where every saved account's
// tokens live. The newest KEPT are kept.

use crate::*;

pub(crate) const KEPT: usize = 5;
pub(crate) const DIR: &str = "cli-backups";
pub(crate) const CREDS: &str = ".credentials.json";
pub(crate) const STATE: &str = "state.json";

/// Writes `files` (name, content) to `<root>/<stamp>/` and drops all but the newest KEPT.
/// Nothing to keep is no backup (Ok(None)).
pub(crate) fn save(root: &Path, stamp: i64, files: &[(&str, String)]) -> Result<Option<PathBuf>, String> {
    if files.is_empty() {
        return Ok(None);
    }
    let b = root.join(stamp.to_string());
    fs::create_dir_all(&b).map_err(|e| format!("login backup: {e}"))?;
    for (name, text) in files {
        write_private(&b.join(name), text).map_err(|e| format!("login backup: {e}"))?;
    }
    prune(root);
    Ok(Some(b))
}

// Only folders named by a time are ours to remove.
fn prune(root: &Path) {
    let Ok(rd) = fs::read_dir(root) else { return };
    let mut all: Vec<(i64, PathBuf)> = rd
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| Some((e.file_name().to_str()?.parse::<i64>().ok()?, e.path())))
        .collect();
    all.sort_by_key(|(t, _)| *t);
    for (_, old) in all.iter().rev().skip(KEPT) {
        let _ = fs::remove_dir_all(old);
    }
}

impl App {
    /// Claude Code's login as it is now, raw: its credentials file, or the Keychain entry.
    fn live_raw(&self) -> Option<String> {
        if self.keychain {
            let o = Command::new("security").args(["find-generic-password", "-s", KEYCHAIN_SERVICE, "-w"]).output().ok()?;
            return String::from_utf8(o.stdout).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        }
        fs::read_to_string(&self.creds_file).ok()
    }

    /// Copies Claude Code's login and state.json aside before a switch writes over them.
    pub(crate) fn backup_cli_login(&self, stamp: i64) -> Result<Option<PathBuf>, String> {
        let mut files = vec![];
        if let Some(c) = self.live_raw() {
            files.push((CREDS, c));
        }
        if let Ok(s) = fs::read_to_string(&self.data_file) {
            files.push((STATE, s));
        }
        save(&self.data_dir().join(DIR), stamp, &files)
    }
}

#[cfg(test)]
#[path = "login_backup_tests.rs"]
mod tests;
