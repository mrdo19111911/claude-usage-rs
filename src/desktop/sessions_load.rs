// Reading Claude Desktop's Code session folders for the sync (docs/specs/desktop-sessions.md).

use super::sessions::{Card, Folder};
use super::sessions_rules::ACCOUNT_KEYS;
use super::subdirs;
use serde::de::{Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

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

fn read_card(p: &Path) -> Option<Light> {
    let text = fs::read_to_string(p).ok()?;
    let mut de = serde_json::Deserializer::from_str(&text);
    let light = de.deserialize_map(Light(Card::new(), false)).ok()?;
    de.end().ok()?;
    light.0.get("sessionId").is_some_and(Value::is_string).then_some(light)
}

fn read_folder(account: &str, org: &str, path: PathBuf) -> Folder {
    let mut f = Folder { key: format!("{account}/{org}"), account: account.into(), path, cards: BTreeMap::new(), present: BTreeSet::new(), mtimes: BTreeMap::new(), connectors: BTreeSet::new(), readable: false };
    let Ok(Ok(entries)) = fs::read_dir(&f.path).map(|rd| rd.collect::<Result<Vec<_>, _>>()) else { return f };
    f.readable = true;
    for e in entries {
        let name = e.file_name().to_string_lossy().into_owned();
        if is_card_name(&name) {
            if let Some(Light(c, connectors)) = read_card(&e.path()) {
                f.cards.insert(name.clone(), c);
                if connectors {
                    f.connectors.insert(name.clone());
                }
            }
            if let Some(t) = e.metadata().ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()) {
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
    v
}
