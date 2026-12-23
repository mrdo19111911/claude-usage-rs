// The dashboard in its own window, drawn by the app (docs/specs/dashboard-window.md, "Drawn
// by the app"): a plain Win32 window that paints the page itself (Frame, view) from the
// state JSON, with no WebView. Where it opens: dash_rect.rs and dash_spot.rs; its insides
// (painting, scrolling, the pointer, requests, input boxes): win/.

#[path = "dash_rect.rs"]
mod rect;
#[path = "dash_spot.rs"]
mod spot;
// The page's parts, each behind a frozen interface.
#[allow(dead_code)]
mod act;
#[allow(dead_code)]
mod chart;
mod load;
#[allow(dead_code)]
mod model;
#[cfg(test)]
mod preview;
#[cfg(test)]
mod samples;
#[cfg(test)]
mod bench;
#[allow(dead_code)]
mod types;
#[allow(dead_code)]
mod ui;
#[allow(dead_code)]
mod view;
mod win;
pub use act::set_call;
#[allow(unused_imports)]
use {act::*, model::*, types::*, ui::*};

use super::*;
use spot::{keep_place, place};
use std::path::Path;
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::UI::Controls::SetWindowTheme;

const CLASS: &str = "scas-dashboard";
const PLACE_FILE: &str = "dashboard_window.json";
// Windows 10 20H1+: a dark title bar (not in windows-sys under this name).
const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;

// Brings the open window to the front (restored if minimised), else makes it. False only
// when Windows cannot make it: the caller opens the browser instead. `widget_file` is in
// the data folder, where the window keeps its place.
pub(super) fn open(url: &str, widget_file: &Path) -> bool {
    let h = win::handle();
    if !h.is_null() {
        unsafe {
            if IsIconic(h) != 0 {
                ShowWindow(h, SW_RESTORE);
            }
            SetForegroundWindow(h);
        }
        return true;
    }
    let dir = widget_file.parent().unwrap_or(Path::new("."));
    unsafe { make(url, dir) }
}

unsafe fn make(url: &str, dir: &Path) -> bool {
    let inst = GetModuleHandleW(ptr::null());
    let class = wide(CLASS);
    static REGISTER: std::sync::Once = std::sync::Once::new();
    REGISTER.call_once(|| {
        let mut wc: WNDCLASSW = mem::zeroed();
        wc.hInstance = inst;
        wc.lpfnWndProc = Some(win::dash_proc);
        wc.lpszClassName = class.as_ptr();
        wc.hCursor = LoadCursorW(ptr::null_mut(), IDC_ARROW);
        wc.hIcon = LoadIconW(inst, 1 as _); // the exe's icon (build.rs)
        // No class brush (it would outlive every window): WM_ERASEBKGND fills the page's colour.
        RegisterClassW(&wc);
    });
    let file = dir.join(PLACE_FILE);
    let r = place(&file);
    let title = wide(words::APP);
    // Clipping the input boxes: the page's frame never paints over them (no flicker).
    let style = WS_OVERLAPPEDWINDOW | WS_VSCROLL | WS_CLIPCHILDREN;
    let h = CreateWindowExW(0, class.as_ptr(), title.as_ptr(), style, r.x, r.y, r.w, r.h, ptr::null_mut(), ptr::null_mut(), inst, ptr::null());
    if h.is_null() {
        return false;
    }
    let dark: i32 = 1;
    DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE as _, &dark as *const i32 as _, 4);
    // A dark scroll bar.
    SetWindowTheme(h, wide("DarkMode_Explorer").as_ptr(), ptr::null());
    win::begin(h, url, file);
    // Not ShowWindow: its first call in a process takes the launcher's show mode (seen:
    // maximised when started from a shell).
    SetWindowPos(h, ptr::null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_SHOWWINDOW);
    SetForegroundWindow(h);
    true
}

// Keeps the open window's place for next time; nothing when none is open. On its close,
// and when the program ends with it open (events::exit: the window gets no WM_CLOSE then).
pub(super) fn keep() {
    let h = win::handle();
    if h.is_null() {
        return;
    }
    if let Some(file) = win::with(|d| d.file.clone()) {
        unsafe { keep_place(h, &file) };
    }
}

// A new state (the same JSON as /api/state) for the open window: read, kept, drawn.
// Nothing when no window is open or it is not the state.
pub(super) fn refresh(json: &str) {
    let h = win::handle();
    if h.is_null() {
        return;
    }
    if let Some(m) = model::parse(json, crate::now()) {
        win::with(|d| d.model = Some(m));
        unsafe { InvalidateRect(h, ptr::null(), FALSE) };
    }
}

// A link of the page as the browser opens it: the dashboard's own pages ("help.html",
// "/#gemini", "/api/usage-log/export") at `base` (http://127.0.0.1:<port>); others as they are.
pub(crate) fn abs_url(base: &str, u: &str) -> String {
    if u.contains("://") || u.starts_with("mailto:") {
        return u.into();
    }
    format!("{}/{}", base.trim_end_matches('/'), u.trim_start_matches('/'))
}

#[cfg(test)]
#[path = "dash_tests.rs"]
mod tests;
