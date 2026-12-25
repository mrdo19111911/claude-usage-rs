// How one card becomes another folder's (docs/specs/desktop-sessions.md, "What").
// Same rules as bdarbaz/claude-session-sync (MIT): fresh_copy, merged, templates.

use super::sessions::{read_full, Brief, Card, Folder};
use serde_json::Value;
use std::collections::BTreeMap;

/// Keys that belong to the account holding the card: never copied across.
pub(super) const ACCOUNT_KEYS: [&str; 9] = [
    "remoteMcpServersConfig",
    "enabledMcpTools",
    "toolSurfaceSnapshot",
    "bridgeSessionIds",
    "remoteControlAutoEligible",
    "steeredByRemoteClient",
    "error",
    "errorAt",
    "priorErrorMark",
];

/// Of those, what a new copy takes from the target folder's own cards.
const TEMPLATE_KEYS: [&str; 3] = ["remoteMcpServersConfig", "enabledMcpTools", "toolSurfaceSnapshot"];

fn is_account_key(k: &str) -> bool {
    ACCOUNT_KEYS.contains(&k)
}

/// max(lastActivityAt, lastFocusedAt), 0 when neither.
pub(super) fn freshness(c: &Card) -> f64 {
    ["lastActivityAt", "lastFocusedAt"].iter().filter_map(|k| c.get(*k).and_then(Value::as_f64)).fold(0.0, f64::max)
}

/// A card for a folder that has none: `src` minus the account keys, plus the folder's
/// connector keys from `template`.
pub(super) fn fresh_copy(src: &Card, template: Option<&Card>) -> Card {
    let mut c: Card = src.iter().filter(|(k, _)| !is_account_key(k)).map(|(k, v)| (k.clone(), v.clone())).collect();
    if let Some(t) = template {
        for (k, v) in t {
            c.insert(k.clone(), v.clone());
        }
    }
    c
}

/// `dst` brought up to `src`: src's keys, dst's own account keys.
pub(super) fn merged(src: &Card, dst: &Card) -> Card {
    let mut m: Card = src.iter().filter(|(k, _)| !is_account_key(k)).map(|(k, v)| (k.clone(), v.clone())).collect();
    for (k, v) in dst.iter().filter(|(k, _)| is_account_key(k)) {
        m.insert(k.clone(), v.clone());
    }
    m
}

/// Each folder's connector keys: from its own freshest card this app did not copy there
/// (one that has remoteMcpServersConfig, as claude-session-sync asks), else from another
/// folder of the same account, else none.
pub(super) fn templates(folders: &[Folder], copied: &BTreeMap<String, Vec<String>>) -> Vec<Option<Card>> {
    let own: Vec<Option<Card>> = folders
        .iter()
        .map(|f| {
            let ours = copied.get(&f.key);
            // Chosen from what was loaded; its connector keys are then read from its file.
            let name = f.cards.iter().filter(|(n, _)| !ours.is_some_and(|o| o.contains(n)) && f.connectors.contains(*n)).fold(None, |best: Option<(&String, &Brief)>, c| match best {
                Some(b) if freshness(&b.1.card) >= freshness(&c.1.card) => Some(b),
                _ => Some(c),
            })?;
            let c = read_full(&f.path.join(name.0))?;
            Some(TEMPLATE_KEYS.iter().filter_map(|k| c.get(*k).map(|v| (k.to_string(), v.clone()))).collect())
        })
        .collect();
    folders
        .iter()
        .zip(&own)
        .map(|(f, t)| {
            t.clone().or_else(|| folders.iter().zip(&own).find(|(g, t)| g.account == f.account && t.is_some()).and_then(|(_, t)| t.clone()))
        })
        .collect()
}

/// The card's mark (docs/specs/desktop-sessions.md, "Update"): FNV-1a 64 of its JSON
/// without the account keys, keys sorted at every level, as 16 hex digits.
pub(super) fn mark(c: &Card) -> String {
    let mut text = String::new();
    canon(&Value::Object(c.iter().filter(|(k, _)| !is_account_key(k)).map(|(k, v)| (k.clone(), v.clone())).collect()), &mut text);
    let h = text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
    format!("{h:016x}")
}

// JSON text with every object's keys sorted (the store keeps Desktop's own order).
fn canon(v: &Value, out: &mut String) {
    match v {
        Value::Object(m) => {
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort();
            out.push('{');
            for (i, k) in keys.into_iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&Value::String(k.clone()).to_string());
                out.push(':');
                canon(&m[k], out);
            }
            out.push('}');
        }
        Value::Array(a) => {
            out.push('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                canon(x, out);
            }
            out.push(']');
        }
        _ => out.push_str(&v.to_string()),
    }
}
