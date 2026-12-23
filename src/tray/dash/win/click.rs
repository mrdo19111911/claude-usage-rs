// What a click on a spot does (Target): a request (jobs), a fold, a menu under the spot,
// a page in the browser, the clipboard, or typing a new name in place.

use super::*;

pub(crate) unsafe fn on_target(h: HWND, t: Target, r: Rect) {
    match t {
        Target::Act(a) => jobs::ask_run(h, a),
        Target::Toggle(key) => {
            // ⚙ opening the Settings card scrolls it into view once drawn (scroll::reveal).
            let settings = key == "settings";
            let opened = with(|d| !d.ui.open.remove(&key) && d.ui.open.insert(key)) == Some(true);
            if opened && settings {
                note_settings_top(None);
                with(|d| d.reveal = true);
            }
            repaint(h);
        }
        Target::Menu(kind) => pop_menu(h, kind, r),
        Target::Link(u) => {
            if let Some(base) = with(|d| d.url.clone()) {
                crate::open_browser(&abs_url(&base, &u));
            }
        }
        Target::Copy(text) => copy(h, text),
        Target::Rename(uuid) => {
            with(|d| {
                d.ui.renaming = Some(uuid.clone());
                d.focus = Some(FieldId::Rename(uuid));
            });
            repaint(h);
        }
        Target::None => {}
    }
}

// A menu's words as a menu item shows them ('&' would underline the next letter).
fn item_text(s: &str) -> Vec<u16> {
    wide(&s.replace('&', "&&"))
}

// The menu (acts::menu) under the spot `r` (page px); the item picked runs as a click.
unsafe fn pop_menu(h: HWND, kind: MenuKind, r: Rect) {
    let Some((items, top)) = with(|d| (d.model.as_ref().map(|m| model::menu(kind, m)).unwrap_or_default(), d.top)) else { return };
    if items.is_empty() {
        return;
    }
    let pop = CreatePopupMenu();
    for (i, it) in items.iter().enumerate() {
        // The ticked one does nothing, but is not greyed (it is the one in use).
        let grey = if it.act.is_none() && !it.checked { MF_GRAYED } else { 0 };
        let tick = if it.checked { MF_CHECKED } else { 0 };
        AppendMenuW(pop, MF_STRING | grey | tick, i + 1, item_text(&it.label).as_ptr());
    }
    let mut pt = POINT { x: r.l, y: r.b - top };
    ClientToScreen(h, &mut pt);
    let flags = TPM_RETURNCMD | TPM_LEFTALIGN | TPM_TOPALIGN | TPM_NONOTIFY;
    let cmd = TrackPopupMenu(pop, flags, pt.x, pt.y, 0, h, ptr::null()) as usize;
    DestroyMenu(pop);
    let picked = cmd.checked_sub(1).and_then(|i| items.get(i)).and_then(|it| it.act.clone());
    if let Some(a) = picked {
        jobs::ask_run(h, a);
    }
}

// Copy: the text on the clipboard; its button says "Copied" for 1.5 s. Refused (another app
// holds the clipboard): a box says so, as the page's alert does.
unsafe fn copy(h: HWND, text: String) {
    if !clip::put(h, &text) {
        let say = with(|d| copy_failed_text(d.model.as_ref(), &text)).unwrap_or_else(|| copy_failed_text(None, &text));
        MessageBoxW(h, wide(&say).as_ptr(), wide(words::APP).as_ptr(), MB_OK | MB_ICONWARNING);
        return;
    }
    with(|d| {
        let now = d.model.as_ref().map_or(d.ui.now, |m| m.now_at(crate::now()));
        d.ui.copied = Some((text, now + 1_500));
    });
    SetTimer(h, TIMER_COPIED, 1_500, None);
    repaint(h);
}
