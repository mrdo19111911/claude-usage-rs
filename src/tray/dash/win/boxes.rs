// The input boxes (docs/specs/dashboard-window.md, "How it works"): a real EDIT control on
// each FieldSpot of the last frame, made, moved, hidden while scrolled away, dropped when
// its spot is gone; dark (WM_CTLCOLOREDIT); never rewritten while typed in. Its keys and
// leaving it: keys.rs.

use super::*;

pub(crate) struct Edit {
    pub(crate) id: FieldId,
    pub(crate) h: HWND,
    // Where it is in the window; None: hidden.
    pub(crate) at: Option<Rect>,
    // The value last put in it from the state.
    pub(crate) shown: String,
    // Its font and that font's line height.
    font: HFONT,
    line: i32,
    // The text last saved from it (not sent twice: Enter, then leaving it).
    pub(crate) sent: Option<String>,
}

thread_local! {
    // Never borrowed across a Win32 call: taken out, worked on, put back.
    pub(crate) static EDITS: RefCell<Vec<Edit>> = const { RefCell::new(Vec::new()) };
    // The boxes' background, kept while the window is open.
    static BRUSH: Cell<HBRUSH> = const { Cell::new(ptr::null_mut()) };
}

pub(crate) unsafe fn begin() {
    BRUSH.with(|b| b.set(CreateSolidBrush(INPUT_BG)));
}

// The window is going: its boxes and their brush.
pub(crate) unsafe fn end(h: HWND) {
    for e in EDITS.with(|v| mem::take(&mut *v.borrow_mut())) {
        drop_box(h, e.h);
    }
    let b = BRUSH.with(|b| b.replace(ptr::null_mut()));
    if !b.is_null() {
        DeleteObject(b);
    }
}

// WM_CTLCOLOREDIT: light text on the boxes' dark background.
pub(crate) unsafe fn colour(hdc: HDC) -> LRESULT {
    SetTextColor(hdc, INK);
    SetBkColor(hdc, INPUT_BG);
    BRUSH.with(Cell::get) as LRESULT
}

// Settings are numbers in the settings' size; a name is in the body's.
fn font_of(id: &FieldId) -> Font {
    match id {
        FieldId::Setting(_) => BTN,
        FieldId::Rename(_) => BODY,
    }
}

unsafe fn line_of(font: HFONT) -> i32 {
    let dc = GetDC(ptr::null_mut());
    let old = SelectObject(dc, font);
    let mut tm: TEXTMETRICW = mem::zeroed();
    GetTextMetricsW(dc, &mut tm);
    SelectObject(dc, old);
    ReleaseDC(ptr::null_mut(), dc);
    tm.tmHeight
}

pub(crate) unsafe fn set_text(e: HWND, text: &str) {
    SetWindowTextW(e, wide(text).as_ptr());
}

pub(crate) unsafe fn text_of(e: HWND) -> String {
    let n = GetWindowTextLengthW(e).max(0) as usize;
    let mut buf = vec![0u16; n + 1];
    let got = GetWindowTextW(e, buf.as_mut_ptr(), buf.len() as i32).max(0) as usize;
    String::from_utf16_lossy(&buf[..got])
}

unsafe fn make(parent: HWND, sp: &FieldSpot) -> Option<Edit> {
    let num = matches!(sp.id, FieldId::Setting(_));
    let style = WS_CHILD | WS_TABSTOP | (ES_LEFT | ES_AUTOHSCROLL | if num { ES_NUMBER } else { 0 }) as u32;
    let inst = GetModuleHandleW(ptr::null());
    let e = CreateWindowExW(0, wide("EDIT").as_ptr(), wide(&sp.text).as_ptr(), style, 0, 0, 0, 0, parent, ptr::null_mut(), inst, ptr::null());
    if e.is_null() {
        return None;
    }
    SendMessageW(e, EM_LIMITTEXT, if num { 6 } else { 100 }, 0);
    SetWindowSubclass(e, Some(keys::edit_proc), 1, 0);
    Some(Edit { id: sp.id.clone(), h: e, at: None, shown: sp.text.clone(), font: ptr::null_mut(), line: 0, sent: None })
}

unsafe fn drop_box(parent: HWND, e: HWND) {
    if GetFocus() == e {
        SetFocus(parent);
    }
    DestroyWindow(e);
}

unsafe fn put(parent: HWND, e: HWND, at: Option<Rect>) {
    match at {
        Some(r) => {
            SetWindowPos(e, ptr::null_mut(), r.l, r.t, r.w(), r.h(), SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
        None => {
            if GetFocus() == e {
                SetFocus(parent);
            }
            ShowWindow(e, SW_HIDE);
        }
    }
}

// After a frame or a scroll: the boxes follow the last frame's spots. The outbox follows the
// state drawn first; a Settings card just opened is scrolled into view (which syncs them).
pub(crate) unsafe fn sync(h: HWND) {
    jobs::follow(h);
    if scroll::reveal(h) {
        return;
    }
    let Some((spots, top, vh, s, focus)) = with(|d| (d.fields.clone(), d.top, d.view_h, d.s, d.focus.take())) else { return };
    let mut edits = EDITS.with(|v| mem::take(&mut *v.borrow_mut()));
    let have: Vec<FieldId> = edits.iter().map(|e| e.id.clone()).collect();
    let (gone, new) = edit_plan(&have, &spots);
    for i in gone.into_iter().rev() {
        drop_box(h, edits.remove(i).h);
    }
    edits.extend(new.iter().filter_map(|&i| make(h, &spots[i])));
    let (bar, pad) = (view::bar_h(s, top), dpx(6, s));
    for e in &mut edits {
        let Some(sp) = spots.iter().find(|sp| sp.id == e.id) else { continue };
        let font = font_handle(font_of(&e.id), s);
        if font != e.font || e.line == 0 {
            SendMessageW(e.h, WM_SETFONT, font as WPARAM, 0);
            SendMessageW(e.h, EM_SETMARGINS, (EC_LEFTMARGIN | EC_RIGHTMARGIN) as WPARAM, 0);
            e.font = font;
            e.line = line_of(font);
        }
        let at = edit_place(sp.r, top, bar, vh, pad, e.line);
        if at != e.at {
            put(h, e.h, at);
            e.at = at;
        }
        if GetFocus() != e.h && sp.text != e.shown {
            set_text(e.h, &sp.text);
            e.shown = sp.text.clone();
            e.sent = None;
        }
    }
    let target = focus.as_ref().and_then(|id| edits.iter().find(|e| &e.id == id && e.at.is_some()).map(|e| e.h));
    EDITS.with(|v| *v.borrow_mut() = edits);
    match target {
        Some(e) => {
            SetFocus(e);
            SendMessageW(e, EM_SETSEL, 0, -1);
        }
        // Its box is not there yet (the next frame makes it).
        None if focus.is_some() => {
            with(|d| d.focus = focus);
        }
        None => {}
    }
}
