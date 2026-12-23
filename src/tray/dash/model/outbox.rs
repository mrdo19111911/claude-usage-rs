// What the window sends, in turn (docs/specs/dashboard-window.md, "How it works"): one
// request at a time; what is clicked or saved meanwhile waits in order (never dropped, the
// same request never twice), and a setting's group goes as one request whose body is built
// when it is sent, from the newest state plus the values changed here and not yet seen back
// (main.js builds it from the page's inputs then), so no change undoes another. Pure: the
// window keeps the one in use (outbox()) and a runner thread sends it.

use super::super::*;
use serde_json::{Map, Value};
use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard};

// Where a changed setting is: waiting its turn, in request `n`, or saved by the app at `t`
// (its clock, ms) and not yet seen in a state built after that.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    Waiting,
    Sent(u64),
    Saved(i64),
}

#[derive(Debug)]
pub(crate) struct Outbox {
    // Waiting their turn, in order; a Settings change holds only its changed keys.
    queue: VecDeque<DashAct>,
    // Changed here and not yet seen back: key, value, stage (a handful: a Vec).
    pending: Vec<(String, Value, Stage)>,
    // The newest settings seen, and the app's clock when that state was built.
    base: Option<(Prefs, i64)>,
    // The request being sent now (as queued: its button shows it); requests numbered.
    running: Option<DashAct>,
    n: u64,
    // A runner is at work (it takes the next until none is left).
    active: bool,
}

#[path = "outbox_keys.rs"]
mod keys;
pub(crate) use keys::refused_fields;
use keys::{group_id, put_pref};

static OUTBOX: Mutex<Outbox> = Mutex::new(Outbox::new());

// The window's one, shared with its runner thread. Never held across a request or a Win32 call.
pub(crate) fn outbox() -> MutexGuard<'static, Outbox> {
    OUTBOX.lock().unwrap_or_else(|e| e.into_inner())
}

fn changes(a: &DashAct) -> Option<&Map<String, Value>> {
    match a {
        DashAct::Settings(Value::Object(ch)) => Some(ch),
        _ => None,
    }
}

impl Outbox {
    pub(crate) const fn new() -> Outbox {
        Outbox { queue: VecDeque::new(), pending: Vec::new(), base: None, running: None, n: 0, active: false }
    }

    // A state built at `now` with settings `p` (the window's newest): kept as the base; what
    // was saved before it was built shows in it now. A clock set back a minute or more
    // lets the saved ones go too.
    pub(crate) fn note(&mut self, p: &Prefs, now: i64) {
        if self.base.as_ref().is_none_or(|b| b.1 != now) {
            self.base = Some((p.clone(), now));
        }
        self.pending.retain(|e| !matches!(e.2, Stage::Saved(t) if t < now || t - now > 60_000));
    }

    // The settings as the page shows them: the state's, with what was changed here and that
    // state does not show yet.
    pub(crate) fn shown(&self, m: &DashModel) -> Prefs {
        let mut p = m.settings.clone();
        for (k, v, st) in &self.pending {
            if !matches!(st, Stage::Saved(t) if *t < m.now) {
                put_pref(&mut p, k, v);
            }
        }
        p
    }

    // A checkbox click (Flip) as the change it makes from what shows now; others as they are.
    pub(crate) fn resolve(&self, a: DashAct, m: &DashModel) -> DashAct {
        match a {
            DashAct::Flip(k) => setting(k, (!check_on(&self.shown(m), k)).into()),
            a => a,
        }
    }

    // A click or a saved box, in turn. A settings change joins its group's request still
    // waiting; a request already waiting or running is not added again. True: no runner is
    // at work (the caller starts one, with next()).
    pub(crate) fn push(&mut self, a: DashAct) -> bool {
        if let Some(ch) = changes(&a) {
            for (k, v) in ch {
                self.pending.retain(|e| e.0 != *k);
                self.pending.push((k.clone(), v.clone(), Stage::Waiting));
            }
            let g = ch.keys().next().map(|k| group_id(k));
            let same = |q: &DashAct| changes(q).is_some_and(|q| q.keys().next().map(|k| group_id(k)) == g);
            match self.queue.iter_mut().find(|q| same(&**q)) {
                Some(DashAct::Settings(Value::Object(q))) => q.extend(ch.clone()),
                _ => self.queue.push_back(a),
            }
        } else if !self.queue.contains(&a) && self.running.as_ref() != Some(&a) {
            self.queue.push_back(a);
        }
        !std::mem::replace(&mut self.active, true)
    }

    // The next request to send (its number, and what goes: a settings change as its whole
    // group); None: none left, the runner stops.
    pub(crate) fn next(&mut self) -> Option<(u64, DashAct)> {
        let Some(a) = self.queue.pop_front() else {
            self.active = false;
            self.running = None;
            return None;
        };
        self.n += 1;
        let sent = match changes(&a) {
            Some(ch) => DashAct::Settings(self.body(ch, self.n)),
            None => a.clone(),
        };
        self.running = Some(a);
        Some((self.n, sent))
    }

    // The group of `ch`, each key from what was changed here, else the newest state's; those
    // waiting now go in request `id`.
    fn body(&mut self, ch: &Map<String, Value>, id: u64) -> Value {
        let keys: Vec<String> = match ch.keys().next().map(|k| group_id(k)) {
            Some(1) => SWITCH_KEYS.iter().map(|k| k.to_string()).collect(),
            Some(2) => POLL_KEYS.iter().map(|k| k.to_string()).collect(),
            _ => ch.keys().cloned().collect(),
        };
        let mut body = Map::new();
        for k in keys {
            let v = match self.pending.iter_mut().find(|e| e.0 == k) {
                Some(e) => {
                    if e.2 == Stage::Waiting {
                        e.2 = Stage::Sent(id);
                    }
                    e.1.clone()
                }
                None => ch.get(&k).cloned().or_else(|| self.base.as_ref().map(|b| setting_value(&b.0, &k))).unwrap_or(Value::Null),
            };
            body.insert(k, v);
        }
        Value::Object(body)
    }

    // Request `id` answered, at `t` (the app's clock): its settings are saved, or refused and
    // dropped (one changed again since stays). Returns the keys dropped.
    pub(crate) fn done(&mut self, id: u64, ok: bool, t: i64) -> Vec<String> {
        self.running = None;
        let mut dropped = vec![];
        self.pending.retain_mut(|e| {
            if e.2 != Stage::Sent(id) {
                return true;
            }
            if ok {
                e.2 = Stage::Saved(t);
                return true;
            }
            dropped.push(e.0.clone());
            false
        });
        dropped
    }

    // The request being sent now (its button greys out).
    pub(crate) fn running(&self) -> Option<&DashAct> {
        self.running.as_ref()
    }
}

#[cfg(test)]
#[path = "outbox_tests.rs"]
mod tests;
