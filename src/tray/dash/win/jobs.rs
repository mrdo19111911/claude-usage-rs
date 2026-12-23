// Work off the tray thread (docs/specs/dashboard-window.md, "How it works"): a click's
// requests, through the app's own router (act::call), one at a time in the order asked
// (model::Outbox: what comes meanwhile waits its turn, never dropped, never twice); and a
// fresh state every 10 s (2 s while an update runs), on opening and after each request. The
// results wait in slots and the open window is told by a posted message: the window open
// then (TARGET), so one closed and opened again meanwhile still hears.

use super::*;
use std::ffi::c_void;
use std::sync::atomic::AtomicBool;
use std::sync::{Mutex, MutexGuard};

// The open dashboard window, null when none (set by begin, cleared by end).
static TARGET: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static ANSWERS: Mutex<Vec<Answer>> = Mutex::new(Vec::new());
static FETCHING: AtomicBool = AtomicBool::new(false);
// A state was asked for while one was on its way (which may predate what changed).
static AGAIN: AtomicBool = AtomicBool::new(false);
static FETCHED: Mutex<Option<String>> = Mutex::new(None);

// A request answered: what was sent, what came back, the settings it had that were refused.
struct Answer {
    act: DashAct,
    out: Result<String, String>,
    dropped: Vec<String>,
}

fn slot<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

// Tells the open window, if one is.
fn tell(msg: u32) {
    let h = TARGET.load(Ordering::SeqCst);
    if !h.is_null() {
        unsafe { PostMessageW(h, msg, 0, 0) };
    }
}

// The window `h` is made: it hears from now on. A state and answers that came while none was
// open are its now; then a fresh state.
pub(crate) unsafe fn begin(h: HWND) {
    TARGET.store(h, Ordering::SeqCst);
    on_state(h);
    on_done(h);
    fetch(h);
}

// The window is going: the threads still at work tell nobody (their results wait).
pub(crate) fn end() {
    TARGET.store(ptr::null_mut(), Ordering::SeqCst);
}

// A click's request: its question first (the page's confirm(), Yes/No), then in turn. A
// checkbox's turns into the setting it changes now (two clicks may come before a frame).
pub(crate) unsafe fn ask_run(h: HWND, a: DashAct) {
    let a = with(|d| d.model.as_ref().map(|m| outbox().resolve(a.clone(), m))).flatten().unwrap_or(a);
    if let Some(Some(q)) = with(|d| d.model.as_ref().and_then(|m| model::confirm(&a, m))) {
        let style = MB_YESNO | MB_ICONQUESTION;
        if MessageBoxW(h, wide(&q).as_ptr(), wide(words::APP).as_ptr(), style) != IDYES {
            return;
        }
    }
    send(h, a);
}

// Puts `a` in turn (a saved input box comes here too); a runner thread starts when none is
// at work. Its button greys out while it runs.
pub(crate) unsafe fn send(h: HWND, a: DashAct) {
    follow(h);
    let first = {
        let mut o = outbox();
        if o.push(a) {
            o.next()
        } else {
            None
        }
    };
    if let Some(job) = first {
        thread::spawn(move || runner(job));
    }
    show_busy(h);
}

// Sends the requests in turn until none is left, each stopping at its first error, which
// shows in a box (the page's alert) before the next goes. Each answer goes to the window.
fn runner(mut job: (u64, DashAct)) {
    loop {
        let (id, a) = job;
        tell(WM_DASH_DONE);
        let mut out = Ok(String::new());
        for (method, path, body) in model::request(&a) {
            out = act::call(method, &path, &body);
            if out.is_err() {
                break;
            }
        }
        let dropped = outbox().done(id, out.is_ok(), crate::now());
        let err = out.as_ref().err().cloned();
        slot(&ANSWERS).push(Answer { act: a, out, dropped });
        tell(WM_DASH_DONE);
        if let Some(e) = err {
            let style = MB_OK | MB_ICONERROR | MB_TOPMOST | MB_SETFOREGROUND;
            unsafe { MessageBoxW(ptr::null_mut(), wide(&e).as_ptr(), wide(words::APP).as_ptr(), style) };
        }
        let Some(next) = outbox().next() else { return };
        job = next;
    }
}

// The button of the request being sent now (ui.busy).
unsafe fn show_busy(h: HWND) {
    let running = outbox().running().cloned();
    with(|d| d.ui.busy = running);
    repaint(h);
}

// WM_DASH_DONE: what the answers mean for the window (a sign-in's address, the app stopped,
// a refused value back in its box), the request running now, then a fresh state.
pub(crate) unsafe fn on_done(h: HWND) {
    let answers = mem::take(&mut *slot(&ANSWERS));
    with(|d| {
        for x in &answers {
            match (&x.act, &x.out) {
                (DashAct::SignIn(_), Ok(answer)) => d.ui.login_url = login_url_of(answer).or(d.ui.login_url.take()),
                (DashAct::Exit, Ok(_)) => d.ui.stopped = true,
                _ => {}
            }
        }
    });
    let back: Vec<FieldId> = answers.iter().flat_map(|x| refused_fields(&x.act, x.out.is_err(), &x.dropped)).collect();
    if !back.is_empty() {
        keys::put_back(h, &back);
    }
    if !answers.is_empty() {
        fetch(h);
    }
    show_busy(h);
}

// Asks the tray's StateFn for the state off the tray thread (it waits on the app's lock);
// one at a time, and once more after it when asked meanwhile.
pub(crate) unsafe fn fetch(_h: HWND) {
    if FETCHING.swap(true, Ordering::SeqCst) {
        AGAIN.store(true, Ordering::SeqCst);
        return;
    }
    let state = ui(|u| u.state.clone());
    thread::spawn(move || {
        let json = state();
        *slot(&FETCHED) = Some(json);
        FETCHING.store(false, Ordering::SeqCst);
        tell(WM_DASH_STATE);
    });
}

// WM_DASH_STATE: the state fetched.
pub(crate) unsafe fn on_state(h: HWND) {
    let json = slot(&FETCHED).take();
    if let Some(j) = json {
        refresh(&j);
    }
    follow(h);
    if AGAIN.swap(false, Ordering::SeqCst) {
        fetch(h);
    }
}

// The window's newest state into the outbox (what shows, what goes with a setting), and the
// state timer to its pace (model::state_every).
pub(crate) unsafe fn follow(h: HWND) {
    let every = with(|d| {
        let m = d.model.as_ref()?;
        outbox().note(&m.settings, m.now);
        let every = state_every(Some(m));
        if every == d.every {
            return None;
        }
        d.every = every;
        Some(every)
    });
    if let Some(Some(every)) = every {
        SetTimer(h, TIMER_STATE, every, None);
    }
}
