// After Exit (main.js #exit): the page is only this card.

use super::*;

pub(super) fn card(f: &mut Frame, _m: &DashModel, _ui: &UiState, y: i32) -> i32 {
    section(f, y, false, |f, l, r, y| {
        let y = f.heading(l, y, say::STOPPED);
        // A <p>: 1em margins (13.5px) above and below.
        let p = f.pxf(13.5).round() as i32;
        let spans = [Span::Text(say::STOPPED_NOTE.into(), NOTE, MUTE)];
        f.flow(l, y + p, r - l, &spans, 1.45) + p
    })
}
