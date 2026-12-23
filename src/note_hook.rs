// The SessionStart hook that names Claude Desktop accounts: `scas --note-session` in
// Claude Code's settings.json, put there by SCAS itself at start (Windows, not the demo).
// Spec: docs/specs/note-hook.md.

use serde_json::{json, Map, Value};
use std::fs;
use std::path::Path;

const FLAG: &str = "--note-session";

/// The hook command for `exe`: quoted (paths like `C:/Program Files/SCAS/scas.exe` have
/// spaces) and with forward slashes, so it runs the same under cmd and Git Bash.
fn command_for(exe: &Path) -> String {
    format!("\"{}\" {FLAG}", exe.to_string_lossy().replace('\\', "/"))
}

/// A build output (`...\target\debug\scas.exe`), not an installed copy: a dev run must not
/// point the user's hook at a file `cargo clean` may delete.
fn is_dev_build(exe: &Path) -> bool {
    // Split by hand: both separators on every platform (the tests run on Linux CI too).
    exe.to_string_lossy().split(['/', '\\']).any(|c| c.eq_ignore_ascii_case("target"))
}

/// SCAS's own hook, whatever exe it points at (an older install, a dev build, ...).
fn is_ours(h: &Value) -> bool {
    h.get("type").and_then(Value::as_str) == Some("command")
        && h.get("command").and_then(Value::as_str).is_some_and(|c| c.trim_end().ends_with(FLAG))
}

/// The settings as a JSON object; None when the file does not exist. Anything else that
/// is not an object is an error, so the caller never overwrites it.
fn read(settings: &Path) -> Result<Option<Map<String, Value>>, String> {
    let text = match fs::read_to_string(settings) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{}: {e}", settings.display())),
    };
    let text = text.trim_start_matches('\u{feff}');
    if text.trim().is_empty() {
        return Ok(Some(Map::new()));
    }
    match serde_json::from_str::<Value>(text) {
        Ok(Value::Object(m)) => Ok(Some(m)),
        Ok(_) => Err(format!("{}: not a JSON object, left as it is", settings.display())),
        Err(e) => Err(format!("{}: {e}, left as it is", settings.display())),
    }
}

/// Pretty-printed with 2 spaces like Claude Code, through a temp file and a rename.
fn save(settings: &Path, root: Map<String, Value>) -> Result<(), String> {
    if let Some(dir) = settings.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let text = serde_json::to_string_pretty(&Value::Object(root)).map_err(|e| e.to_string())?;
    crate::write_private(settings, &text).map_err(|e| format!("{}: {e}", settings.display()))
}

/// Adds (or points at `exe` again) the `--note-session` SessionStart hook in `settings`
/// (Claude Code's settings.json). Ok(true): the file was written; Ok(false): already
/// right, or `exe` is a dev build (a `target` folder in its path). A settings.json that
/// does not read as a JSON object is left untouched (Err).
pub(crate) fn ensure(settings: &Path, exe: &Path) -> Result<bool, String> {
    if is_dev_build(exe) {
        return Ok(false);
    }
    let want = command_for(exe);
    let mut root = read(settings)?.unwrap_or_default();
    let hooks = root.entry("hooks").or_insert_with(|| json!({}));
    let hooks = hooks.as_object_mut().ok_or("settings.json: \"hooks\" is not an object, left as it is")?;
    let starts = hooks.entry("SessionStart").or_insert_with(|| json!([]));
    let starts = starts.as_array_mut().ok_or("settings.json: \"hooks.SessionStart\" is not a list, left as it is")?;

    let (mut found, mut changed) = (false, false);
    for entry in starts.iter_mut() {
        let Some(list) = entry.get_mut("hooks").and_then(Value::as_array_mut) else { continue };
        for h in list.iter_mut().filter(|h| is_ours(h)) {
            found = true;
            if h["command"] != want.as_str() {
                h["command"] = json!(want.as_str());
                changed = true;
            }
        }
    }
    if !found {
        starts.push(json!({"matcher": "startup", "hooks": [{"type": "command", "command": want}]}));
        changed = true;
    }
    if changed {
        save(settings, root)?;
    }
    Ok(changed)
}

/// Removes every `--note-session` hook of SCAS from `settings` (the uninstaller), then the
/// entries, `SessionStart` and `hooks` that this left empty. Ok(true): the file was written.
pub(crate) fn remove(settings: &Path) -> Result<bool, String> {
    let Some(mut root) = read(settings)? else { return Ok(false) };
    let Some(hooks) = root.get_mut("hooks").and_then(Value::as_object_mut) else { return Ok(false) };
    let Some(starts) = hooks.get_mut("SessionStart").and_then(Value::as_array_mut) else { return Ok(false) };

    let mut changed = false;
    starts.retain_mut(|entry| {
        let Some(list) = entry.get_mut("hooks").and_then(Value::as_array_mut) else { return true };
        let n = list.len();
        list.retain(|h| !is_ours(h));
        if list.len() == n {
            return true;
        }
        changed = true;
        !list.is_empty()
    });
    if !changed {
        return Ok(false);
    }
    // Map::retain keeps the order of the other keys (Map::remove may not).
    if starts.is_empty() {
        hooks.retain(|k, _| k != "SessionStart");
    }
    if hooks.is_empty() {
        root.retain(|k, _| k != "hooks");
    }
    save(settings, root)?;
    Ok(true)
}

#[cfg(test)]
#[path = "note_hook_tests.rs"]
mod tests;
