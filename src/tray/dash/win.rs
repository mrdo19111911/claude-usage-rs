// The dashboard window's insides (docs/specs/dashboard-window.md, "Drawn by the app"): what
// it keeps between messages, and its parts: the frame on screen (canvas), scrolling, the
// pointer, what a click does, requests and states off the tray thread (jobs), the input
// boxes (boxes, keys), the clipboard. The arithmetic is pure, in calc.rs.
// Win32 calls can re-enter the window procedure: state is only borrowed between them (with).

use super::*;
use std::cell::Cell;
use std::collections::HashSet;
use windows_sys::Win32::UI::Controls::{SetScrollInfo, EM_LIMITTEXT, EM_SETMARGINS, EM_SETSEL, WM_MOUSELEAVE};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetFocus, GetKeyState, ReleaseCapture, SetCapture, SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_DOWN, VK_END,
    VK_ESCAPE, VK_HOME, VK_NEXT, VK_PRIOR, VK_RETURN, VK_SHIFT, VK_TAB, VK_UP,
};

mod boxes;
mod calc;
mod canvas;
mod click;
mod clip;
mod jobs;
mod keys;
mod loads;
mod pointer;
mod scroll;
mod wndproc;
use calc::*;
pub(super) use wndproc::dash_proc;

// Timers: a repaint each second (countdowns, "… ago"), a new state every 10 s, the pointer's
// 500 ms rest (tooltips), the end of "Copied".
const TIMER_TICK: usize = 1;
const TIMER_STATE: usize = 2;
const TIMER_TIP: usize = 3;
const TIMER_COPIED: usize = 4;
// This computer's load, every 2 s (loads.rs).
const TIMER_LOAD: usize = 5;
// Posted from worker threads and the input boxes.
const WM_DASH_STATE: u32 = WM_APP + 20;
const WM_DASH_DONE: u32 = WM_APP + 21;
const WM_DASH_EDIT: u32 = WM_APP + 22;
const WM_DASH_LOAD: u32 = WM_APP + 23;

// What the open window keeps between messages.
pub(super) struct Dash {
    pub(super) url: String,
    pub(super) file: PathBuf,
    // None until the first state comes (a few ms after opening).
    pub(super) model: Option<DashModel>,
    pub(super) ui: UiState,
    // The scroll: the page y at the window's top edge, device px.
    top: i32,
    page_h: i32,
    view_h: i32,
    s: f32,
    // The last frame's spots, boxes and live areas (page px).
    hits: Vec<Hit>,
    fields: Vec<FieldSpot>,
    live: Vec<Rect>,
    // The last frame's tooltip boxes (page px): a pointer move repaints them too.
    pub(super) over: Vec<Rect>,
    // The pointer in client px; None outside. `tracking`: WM_MOUSELEAVE asked for.
    mouse: Option<(i32, i32)>,
    tracking: bool,
    // The spot under the button when it went down: a click needs the same one under it up.
    down: Option<Hit>,
    // The input box to focus once it is made (✎ rename).
    focus: Option<FieldId>,
    // A new state came due while minimised: one is asked for when it is shown again.
    missed: bool,
    // The time between two states now, ms (model::state_every).
    every: u32,
    // ⚙ opened the Settings card: the next frame scrolls it into view (scroll::reveal).
    reveal: bool,
    // The scroll bar as last set: (page height, view height, top).
    bar: Option<(i32, i32, i32)>,
    buf: Option<canvas::Buf>,
}

thread_local! {
    static DASH: RefCell<Option<Dash>> = const { RefCell::new(None) };
    // The open window (null when none), set as soon as it is made.
    static WIN: Cell<HWND> = const { Cell::new(ptr::null_mut()) };
}

pub(super) fn handle() -> HWND {
    WIN.with(Cell::get)
}

// Runs `f` on the open window's state; None when there is none or it is in use (a Win32
// call re-entered the window procedure).
pub(super) fn with<R>(f: impl FnOnce(&mut Dash) -> R) -> Option<R> {
    DASH.with(|d| d.try_borrow_mut().ok()?.as_mut().map(f))
}

// The new window `h` (made, not shown yet): its state, timers, input box colours, and the
// first state asked for (jobs::begin: what came while it was closed too).
pub(super) unsafe fn begin(h: HWND, url: &str, file: PathBuf) {
    let d = Dash {
        url: url.into(),
        file,
        model: None,
        ui: UiState { open: HashSet::new(), ..Default::default() },
        top: 0,
        page_h: 0,
        view_h: 0,
        s: 1.0,
        hits: vec![],
        fields: vec![],
        live: vec![],
        over: vec![],
        mouse: None,
        tracking: false,
        down: None,
        focus: None,
        missed: false,
        every: 10_000,
        reveal: false,
        bar: None,
        buf: None,
    };
    DASH.with(|s| *s.borrow_mut() = Some(d));
    WIN.with(|w| w.set(h));
    boxes::begin();
    SetTimer(h, TIMER_TICK, 1_000, None);
    SetTimer(h, TIMER_STATE, 10_000, None);
    jobs::begin(h);
    loads::begin(h);
}

// The window is going (WM_DESTROY): everything it holds is freed, its fonts too.
unsafe fn end(h: HWND) {
    for t in [TIMER_TICK, TIMER_STATE, TIMER_TIP, TIMER_COPIED] {
        KillTimer(h, t);
    }
    boxes::end(h);
    let d = DASH.with(|s| s.borrow_mut().take());
    if let Some(b) = d.and_then(|d| d.buf) {
        b.free();
    }
    WIN.with(|w| w.set(ptr::null_mut()));
    jobs::end();
    loads::end(h);
    ui::release();
}

unsafe fn repaint(h: HWND) {
    InvalidateRect(h, ptr::null(), FALSE);
}

// CSS px to device px at scale `s`.
fn dpx(css: i32, s: f32) -> i32 {
    (css as f32 * s).round() as i32
}
