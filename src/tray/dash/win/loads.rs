// This computer's load for its card (docs/specs/machine-load.md): read off the tray thread
// every 2 s while the window is open and not minimised, one reading at a time; the card
// alone is painted again, and only when what it says changes.

use super::*;
use crate::tray::dash::load::{Load, Sampler};
use std::ffi::c_void;
use std::sync::{Mutex, MutexGuard};

// The window readings are for (null when none), the counters between two readings, whether
// one runs now, and what the last one found.
struct Slot {
    to: *mut c_void,
    sampler: Option<Sampler>,
    busy: bool,
    got: Option<Load>,
}

// The window's handle is only compared and posted to.
unsafe impl Send for Slot {}

static SLOT: Mutex<Slot> = Mutex::new(Slot { to: ptr::null_mut(), sampler: None, busy: false, got: None });

fn slot() -> MutexGuard<'static, Slot> {
    SLOT.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) unsafe fn begin(h: HWND) {
    slot().to = h;
    SetTimer(h, TIMER_LOAD, 2_000, None);
    ask();
}

// The window is going: the counters are freed now, or by the reading that has them.
pub(crate) unsafe fn end(h: HWND) {
    KillTimer(h, TIMER_LOAD);
    let mut s = slot();
    s.to = ptr::null_mut();
    s.got = None;
    let old = s.sampler.take();
    drop(s);
    drop(old);
}

// Starts a reading, unless one still runs.
pub(crate) fn ask() {
    let mut s = slot();
    if s.busy || s.to.is_null() {
        return;
    }
    s.busy = true;
    let had = s.sampler.take();
    drop(s);
    let run = move || {
        let mut sampler = had.unwrap_or_else(Sampler::new);
        let load = sampler.read();
        let mut s = slot();
        s.busy = false;
        if s.to.is_null() {
            drop(s);
            return; // Closed meanwhile: `sampler` is freed here.
        }
        s.got = Some(load);
        s.sampler = Some(sampler);
        unsafe { PostMessageW(s.to, WM_DASH_LOAD, 0, 0) };
    };
    if std::thread::Builder::new().name("load".into()).spawn(run).is_err() {
        slot().busy = false;
    }
}

// WM_DASH_LOAD: the reading is in.
pub(crate) unsafe fn on_load(h: HWND) {
    let Some(load) = slot().got.take() else { return };
    let r = with(|d| {
        let same = d.ui.load.cells() == load.cells();
        d.ui.load = load;
        view::load_at().filter(|_| !same).map(|r| (r, d.top))
    });
    if let Some(Some((r, top))) = r {
        pointer::invalidate_page(h, top, &[r]);
    }
}
