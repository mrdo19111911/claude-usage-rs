// Reading Claude Desktop's Code session folders for the sync (docs/specs/desktop-sessions.md).

use super::sessions::{Brief, Card, Folder};
use super::sessions_rules::{mark, ACCOUNT_KEYS};
use super::subdirs;
use serde::de::{Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

// Every key read from a `Brief`'s card (sessions.rs, sessions_rules.rs, cut.rs): a reader of
// another key adds it here.
const KEPT: [&str; 13] = [
    "sessionId", "isArchived", "lastActivityAt", "lastFocusedAt", "interruptedByQuitAt", "interruptedAtPermissionsCard",
    "scheduledTaskId", "cwd", "cliSessionId", "title", "permissionMode", "model", "effort",
];

// What a file held when last read (None: not a card; true: with connector settings), by its
// path, modified time and length. A switch reads the folders three times and Claude Desktop
// rewrites few cards in between (14 of 1,913 in three hours on one PC): the others, 549 MB
// there, are not read again.
type Held = Option<(Brief, bool)>;
static SEEN: Mutex<BTreeMap<PathBuf, (SystemTime, u64, Held)>> = Mutex::new(BTreeMap::new());

fn is_uuid(s: &str) -> bool {
    s.len() == 36 && s.bytes().enumerate().all(|(i, b)| if [8, 13, 18, 23].contains(&i) { b == b'-' } else { b.is_ascii_hexdigit() })
}

fn is_card_name(s: &str) -> bool {
    let mid = s.strip_prefix("local_").and_then(|r| r.strip_suffix(".json")).unwrap_or("");
    !mid.is_empty() && mid.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// A whole card, account keys and all. Only for the one card about to be used: its
/// connector settings alone are some 300 KB.
pub(super) fn read_full(p: &Path) -> Option<Card> {
    match serde_json::from_str(&fs::read_to_string(p).ok()?) {
        Ok(Value::Object(m)) if m.get("sessionId").is_some_and(Value::is_string) => Some(m),
        _ => None,
    }
}

// A card without its account keys, and whether it has connector settings. The account keys
// are nearly all of a card (559 of 575 MB on one PC) and are passed over without being
// kept: every card at once took over 2 GB.
struct Light(Card, bool);

impl<'de> Visitor<'de> for Light {
    type Value = Light;
    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("a card")
    }
    fn visit_map<A: MapAccess<'de>>(mut self, mut map: A) -> Result<Light, A::Error> {
        while let Some(k) = map.next_key::<String>()? {
            if k == "remoteMcpServersConfig" {
                self.1 = map.next_value::<Option<Skip>>()?.is_some();
            } else if ACCOUNT_KEYS.contains(&k.as_str()) {
                map.next_value::<Skip>()?;
            } else {
                self.0.insert(k, map.next_value()?);
            }
        }
        Ok(self)
    }
}

// A value read and dropped. Not serde's IgnoredAny: that one lets through what a whole read
// refuses (nesting past 128, a number out of range, half a surrogate pair), and such a card
// is unreadable and must stay untouched.
struct Skip;

impl<'de> Deserialize<'de> for Skip {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Skip, D::Error> {
        d.deserialize_any(Skip)
    }
}

#[rustfmt::skip]
impl<'de> Visitor<'de> for Skip {
    type Value = Skip;
    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("a value")
    }
    fn visit_bool<E>(self, _: bool) -> Result<Skip, E> { Ok(Skip) }
    fn visit_i64<E>(self, _: i64) -> Result<Skip, E> { Ok(Skip) }
    fn visit_u64<E>(self, _: u64) -> Result<Skip, E> { Ok(Skip) }
    fn visit_f64<E>(self, _: f64) -> Result<Skip, E> { Ok(Skip) }
    fn visit_str<E>(self, _: &str) -> Result<Skip, E> { Ok(Skip) }
    fn visit_unit<E>(self) -> Result<Skip, E> { Ok(Skip) }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Skip, A::Error> {
        while seq.next_element::<Skip>()?.is_some() {}
        Ok(Skip)
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Skip, A::Error> {
        while map.next_key::<Skip>()?.is_some() {
            map.next_value::<Skip>()?;
        }
        Ok(Skip)
    }
}

fn read_card(p: &Path) -> Held {
    let text = fs::read_to_string(p).ok()?;
    let mut de = serde_json::Deserializer::from_str(&text);
    let Light(card, connectors) = de.deserialize_map(Light(Card::new(), false)).ok()?;
    de.end().ok()?;
    if !card.get("sessionId").is_some_and(Value::is_string) {
        return None;
    }
    let mark = mark(&card);
    Some((Brief { card: card.into_iter().filter(|(k, _)| KEPT.contains(&k.as_str())).collect(), mark }, connectors))
}

// The card, read only when the file's time or length is not as remembered. One written in
// the last 2 s is not remembered: another write could leave both as they are.
fn card(p: &Path, stamp: Option<(SystemTime, u64)>) -> Held {
    let mut seen = SEEN.lock().unwrap();
    if let (Some(s), Some((t, len, held))) = (stamp, seen.get(p)) {
        if (*t, *len) == s {
            return held.clone();
        }
    }
    let held = read_card(p);
    match stamp.filter(|(t, _)| t.elapsed().is_ok_and(|d| d >= Duration::from_secs(2))) {
        Some((t, len)) => seen.insert(p.to_path_buf(), (t, len, held.clone())),
        None => seen.remove(p),
    };
    held
}

fn read_folder(account: &str, org: &str, path: PathBuf) -> Folder {
    let mut f = Folder { key: format!("{account}/{org}"), account: account.into(), path, cards: BTreeMap::new(), present: BTreeSet::new(), mtimes: BTreeMap::new(), connectors: BTreeSet::new(), readable: false };
    let Ok(Ok(entries)) = fs::read_dir(&f.path).map(|rd| rd.collect::<Result<Vec<_>, _>>()) else { return f };
    f.readable = true;
    for e in entries {
        let name = e.file_name().to_string_lossy().into_owned();
        if is_card_name(&name) {
            // Asked of the file itself: a folder's listing may be behind.
            let stamp = fs::metadata(e.path()).ok().and_then(|m| Some((m.modified().ok()?, m.len())));
            if let Some((c, connectors)) = card(&e.path(), stamp) {
                f.cards.insert(name.clone(), c);
                if connectors {
                    f.connectors.insert(name.clone());
                }
            }
            if let Some(t) = stamp.and_then(|(t, _)| t.duration_since(std::time::UNIX_EPOCH).ok()) {
                f.mtimes.insert(name.clone(), t.as_millis() as i64);
            }
            f.present.insert(name);
        }
    }
    f
}

/// The `<account>/<org>` folders under `root` whose names are both UUIDs.
pub(super) fn load(root: &Path) -> Vec<Folder> {
    let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut v = vec![];
    for acc in subdirs(root, "").into_iter().filter(|p| is_uuid(&name(p))) {
        for org in subdirs(&acc, "").into_iter().filter(|p| is_uuid(&name(p))) {
            v.push(read_folder(&name(&acc), &name(&org), org));
        }
    }
    // Files that are gone are forgotten.
    SEEN.lock().unwrap().retain(|p, _| !p.starts_with(root) || v.iter().any(|f| p.parent() == Some(&f.path) && p.file_name().is_some_and(|n| f.present.contains(&*n.to_string_lossy()))));
    v
}
