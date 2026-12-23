// Names of Claude Desktop accounts: one you give it on its card, or the email a Code
// session noted for it (sync.rs, note_hook.rs), else "Account <first 8 of its uuid>"
// (docs/specs/desktop-names.md).

use crate::*;

/// The longest name kept, in characters.
pub(crate) const MAX_LABEL: usize = 60;

/// The name an account gets by itself: its noted email, else "Account <first 8 of uuid>".
pub(crate) fn auto_desktop_label(data_dir: &Path, uuid: &str) -> String {
    noted_email(data_dir, uuid).unwrap_or_else(|| format!("Account {}", uuid.get(..8).unwrap_or(uuid)))
}

/// The name as typed, trimmed; Err when it may not be kept.
fn clean_label(label: &str) -> Result<String, String> {
    let label = label.trim();
    if label.chars().any(char::is_control) {
        return Err("A name cannot hold line breaks or other control characters.".into());
    }
    if label.chars().count() > MAX_LABEL {
        return Err(format!("A name can be at most {MAX_LABEL} characters long."));
    }
    Ok(label.to_string())
}

impl App {
    /// Names Desktop account `uuid` `label` (trimmed); an empty label goes back to the
    /// automatic name. Saves and logs. Err: unknown account or a name that is not allowed.
    pub(crate) fn set_desktop_label(&self, uuid: &str, label: &str) -> Result<(), String> {
        let label = clean_label(label)?;
        let mut st = self.st.lock().unwrap();
        let d = st.desktop.iter_mut().find(|d| d.uuid == uuid).ok_or(crate::switch::text::NOT_FOUND)?;
        let old = d.label.clone();
        let msg = if label.is_empty() {
            d.label = auto_desktop_label(self.data_dir(), uuid);
            d.named = false;
            format!("Claude Desktop: {old} has its automatic name again ({})", d.label)
        } else {
            d.label = label;
            d.named = true;
            format!("Claude Desktop: renamed {old} to {}", d.label)
        };
        self.log(&mut st, msg);
        self.save(&st);
        Ok(())
    }

    /// Replaces automatic names that a noted email can now improve; true when one changed.
    /// Called from sync_desktop under the state lock (it does not save).
    pub(crate) fn refresh_desktop_labels(&self, st: &mut State) -> bool {
        let mut msgs = vec![];
        for d in st.desktop.iter_mut().filter(|d| !d.named) {
            if let Some(email) = noted_email(self.data_dir(), &d.uuid).filter(|e| *e != d.label) {
                msgs.push(format!("Claude Desktop: {} is {email}", d.label));
                d.label = email;
            }
        }
        let changed = !msgs.is_empty();
        for m in msgs {
            self.log(st, m);
        }
        changed
    }
}

#[cfg(test)]
#[path = "desktop_label_tests.rs"]
mod tests;
