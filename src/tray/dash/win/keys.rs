// An input box's keys and leaving it: Enter or leaving saves (acts::commit), Esc puts the
// value back (and ends a rename), Tab and Shift+Tab move between the boxes; a refused value
// comes back (put_back); closing the window saves the box typed in (save_focused). The EDIT
// is subclassed (the tray's message loop has no IsDialogMessage); it only posts to the
// window, which does the work outside the EDIT's own message.

use super::*;
use boxes::{set_text, text_of, EDITS};

const SAVE: usize = 1;
const UNDO: usize = 2;
const NEXT: usize = 3;
const BACK: usize = 4;

pub(crate) unsafe extern "system" fn edit_proc(e: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _id: usize, _data: usize) -> LRESULT {
    let post = |code: usize| PostMessageW(GetParent(e), WM_DASH_EDIT, code, e as LPARAM);
    match msg {
        WM_KEYDOWN => {
            let code = match wp as u16 {
                VK_RETURN => SAVE,
                VK_ESCAPE => UNDO,
                VK_TAB if GetKeyState(VK_SHIFT as i32) < 0 => BACK,
                VK_TAB => NEXT,
                _ => 0,
            };
            if code != 0 {
                post(code);
                return 0;
            }
        }
        // Their characters too, or the EDIT beeps.
        WM_CHAR if matches!(wp, 9 | 13 | 27) => return 0,
        WM_KILLFOCUS => {
            post(SAVE);
        }
        WM_NCDESTROY => {
            RemoveWindowSubclass(e, Some(edit_proc), 1);
        }
        _ => {}
    }
    DefSubclassProc(e, msg, wp, lp)
}

// WM_DASH_EDIT from box `e` (gone already: nothing).
pub(crate) unsafe fn on_edit(h: HWND, code: usize, e: HWND) {
    let found = EDITS.with(|v| v.borrow().iter().find(|x| x.h == e).map(|x| (x.id.clone(), x.shown.clone(), x.sent.clone())));
    let Some((id, shown, sent)) = found else { return };
    let renaming = matches!(id, FieldId::Rename(_));
    match code {
        SAVE => save(h, e, id, &shown, sent),
        UNDO => {
            set_text(e, &shown);
            SendMessageW(e, EM_SETSEL, 0, -1);
            if renaming {
                end_rename(h);
            }
        }
        NEXT | BACK => tab(e, code == BACK),
        _ => {}
    }
}

// Sends what was typed (once); a number that is not one puts the value back. A setting
// already showing (the saved value, or one sent and not yet seen back), or the one just sent,
// sends nothing. While another request runs, it waits its turn (jobs::send).
unsafe fn save(h: HWND, e: HWND, id: FieldId, shown: &str, sent: Option<String>) {
    let text = text_of(e);
    let renaming = matches!(id, FieldId::Rename(_));
    if renaming {
        end_rename(h);
    } else if sent.as_deref().unwrap_or(shown) == text {
        return;
    }
    let act = with(|d| d.model.as_ref().and_then(|m| model::commit(&id, &text, m, &outbox().shown(m)))).flatten();
    match act {
        Some(a) => {
            EDITS.with(|v| v.borrow_mut().iter_mut().filter(|x| x.h == e).for_each(|x| x.sent = Some(text.clone())));
            jobs::send(h, a);
        }
        None if !renaming && text != shown => set_text(e, shown),
        None => {}
    }
}

// The window closes (WM_CLOSE): the box typed in is saved first, as leaving it would. Its
// request goes even after the window is gone (the outbox is not the window's).
pub(crate) unsafe fn save_focused(h: HWND) {
    let f = GetFocus();
    if !f.is_null() && EDITS.with(|v| v.borrow().iter().any(|x| x.h == f)) {
        on_edit(h, SAVE, f);
    }
}

// Boxes whose value the app refused: the saved value back in them (the page reloads its
// inputs after its alert), and the one typed in left (main.js blurs it).
pub(crate) unsafe fn put_back(h: HWND, ids: &[FieldId]) {
    let values: Vec<(FieldId, String)> = with(|d| {
        let Some(m) = d.model.as_ref() else { return vec![] };
        let p = outbox().shown(m);
        let value = |id: &FieldId| match id {
            FieldId::Setting(k) => field_text(&p, k),
            FieldId::Rename(uuid) => m.desk(uuid).map(desk_name).unwrap_or_default(),
        };
        ids.iter().map(|id| (id.clone(), value(id))).collect()
    })
    .unwrap_or_default();
    let boxes: Vec<(HWND, String)> = EDITS.with(|v| {
        let mut v = v.borrow_mut();
        v.iter_mut()
            .filter_map(|x| {
                let (_, text) = values.iter().find(|(id, _)| *id == x.id)?;
                x.shown = text.clone();
                x.sent = None;
                Some((x.h, text.clone()))
            })
            .collect()
    });
    let focus = GetFocus();
    for (e, text) in &boxes {
        set_text(*e, text);
    }
    if boxes.iter().any(|b| b.0 == focus) {
        SetFocus(h);
    }
}

unsafe fn end_rename(h: HWND) {
    with(|d| d.ui.renaming = None);
    repaint(h);
}

// Tab: the next box shown, in the page's order (round).
unsafe fn tab(e: HWND, back: bool) {
    let order = with(|d| d.fields.iter().map(|f| f.id.clone()).collect::<Vec<_>>()).unwrap_or_default();
    let shown: Vec<HWND> = EDITS.with(|v| {
        let v = v.borrow();
        order.iter().filter_map(|id| v.iter().find(|x| &x.id == id && x.at.is_some()).map(|x| x.h)).collect()
    });
    let Some(i) = shown.iter().position(|&x| x == e) else { return };
    let next = shown[tab_to(i, shown.len(), back)];
    SetFocus(next);
    SendMessageW(next, EM_SETSEL, 0, -1);
}
