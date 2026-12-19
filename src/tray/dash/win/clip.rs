// The clipboard, for the Copy buttons (`cgemini`).

use super::*;
use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows_sys::Win32::System::Ole::CF_UNICODETEXT;

// Puts `text` on the clipboard as Unicode text; false when it is busy (another app has it).
pub(crate) unsafe fn put(h: HWND, text: &str) -> bool {
    let w = wide(text);
    // Another app may hold it a moment: a few tries, 20 ms apart.
    let mut open = OpenClipboard(h) != 0;
    for _ in 0..4 {
        if open {
            break;
        }
        thread::sleep(std::time::Duration::from_millis(20));
        open = OpenClipboard(h) != 0;
    }
    if !open {
        return false;
    }
    EmptyClipboard();
    let mem = GlobalAlloc(GMEM_MOVEABLE, w.len() * 2);
    let mut ok = false;
    if !mem.is_null() {
        let p = GlobalLock(mem) as *mut u16;
        if !p.is_null() {
            ptr::copy_nonoverlapping(w.as_ptr(), p, w.len());
            GlobalUnlock(mem);
            // The clipboard owns the memory once it took it.
            ok = !SetClipboardData(CF_UNICODETEXT as u32, mem).is_null();
        }
        if !ok {
            GlobalFree(mem);
        }
    }
    CloseClipboard();
    ok
}
