// The dashboard window's drawing kit (docs/specs/dashboard-window.md, "Drawn by the app"):
// a Frame paints one picture of the page on a DC (GDI text, GDI+ shapes, all on the CPU)
// and records where each clickable spot and input box went. Page coordinates throughout:
// device px from the page's top; the Frame moves them up by the scroll (`top`).
// Parts: font.rs (the font cache), text.rs, shape.rs + rounded.rs + gplus.rs (GDI+), wrap.rs
// (pure line breaking) + flow.rs (paragraphs), ctl.rs (controls), over.rs (tooltips,
// finish), stale.rs (whether the clock changes the picture).
//
// GDI hygiene: a Frame selects its fonts into the DC and keeps one GDI+ surface on it while
// it lives; both are put back or freed by finish and when it is dropped. So the window must
// drop each Frame before it deletes or changes its DC's bitmap, and before release().

use super::*;
use windows_sys::Win32::Graphics::GdiPlus::PointF;

mod ctl;
mod flow;
mod font;
mod gplus;
mod over;
mod rounded;
mod shape;
mod stale;
mod style;
mod text;
mod wrap;
pub(crate) use font::{font_handle, release};
pub(crate) use stale::clock_moved;
pub(crate) use style::*;

#[cfg(test)]
#[path = "ui/gdi_tests.rs"]
mod gdi_tests;
#[cfg(test)]
#[path = "ui/part_tests.rs"]
mod part_tests;

pub(crate) struct Frame {
    pub(crate) dc: HDC,
    // Device px per CSS px (the window's DPI / 96).
    pub(crate) s: f32,
    // The page's width (the window's client width), device px.
    pub(crate) w: i32,
    // The scroll: the page y at the window's top edge.
    pub(crate) top: i32,
    // The window's client height, device px.
    pub(crate) view_h: i32,
    // The pointer, in page px.
    pub(crate) mouse: Option<(i32, i32)>,
    // The pointer has rested: the hovered spot's tooltip shows (finish).
    pub(crate) tip: bool,
    // Measuring only (measure): nothing is painted or recorded.
    pub(crate) dry: bool,
    // What was drawn where; later spots win (find_hit).
    pub(crate) hits: Vec<Hit>,
    pub(crate) fields: Vec<FieldSpot>,
    // A tooltip asked for this frame (a chart under the pointer): its box's top left (x, y)
    // and its lines; drawn last by finish, over everything, moved to stay in the window.
    pub(crate) overlay: Option<(i32, i32, Vec<Vec<Span>>)>,
    // Areas that change with the pointer in them (a chart's hover line): the window repaints
    // on every move there, elsewhere only when the hovered spot changes.
    pub(crate) live: Vec<Rect>,
    // A partial frame: only this part of the page (page px) is painted, the DC clipped to it
    // by the window; tooltip boxes widen both (over.rs). None: the whole view.
    pub(crate) dirty: Option<Rect>,
    // The tooltip boxes drawn (page px): the next pointer move repaints them.
    pub(crate) over: Vec<Rect>,
    // Every colour drawn goes 25 % toward this one behind (.acard.muted: opacity .75).
    pub(crate) fade: Option<u32>,
    // GDI drew since the last GDI+ shape: its batch is flushed before the next.
    gdi: bool,
    // The GDI+ surface, made on the first shape painted (dropped before `st`).
    gp: Option<gplus::Gp>,
    // The font and colour set on the DC, and the DC's own to put back.
    st: text::DcState,
    // Reused buffers: UTF-16 text, GDI+ points.
    buf: Vec<u16>,
    pts: Vec<PointF>,
}

impl Frame {
    pub(crate) fn new(dc: HDC, s: f32, w: i32, top: i32, view_h: i32, mouse: Option<(i32, i32)>, tip: bool) -> Frame {
        Frame {
            dc,
            s,
            w,
            top,
            view_h,
            mouse,
            tip,
            dry: false,
            hits: vec![],
            fields: vec![],
            overlay: None,
            live: vec![],
            dirty: None,
            over: vec![],
            fade: None,
            // Whatever drew on the DC before this frame is flushed too.
            gdi: true,
            gp: None,
            st: text::DcState::new(),
            buf: Vec::with_capacity(64),
            pts: vec![],
        }
    }

    // CSS px to device px, rounded.
    pub(crate) fn px(&self, css: i32) -> i32 {
        (css as f32 * self.s).round() as i32
    }
    pub(crate) fn pxf(&self, css: f32) -> f32 {
        css * self.s
    }
    // Page rows [t, b) are on screen, in the part painted (and not dry): worth painting.
    pub(crate) fn shown(&self, t: i32, b: i32) -> bool {
        let (lo, hi) = self.dirty.map_or((self.top, self.top + self.view_h), |d| (d.t, d.b));
        !self.dry && b > lo && t < hi
    }
    // `r` (page px) is on screen and crosses the part painted, columns too.
    pub(crate) fn shown_rect(&self, r: Rect) -> bool {
        self.shown(r.t, r.b) && self.dirty.is_none_or(|d| r.r > d.l && r.l < d.r)
    }
    // A colour as drawn: 25 % toward `fade` in a muted card.
    pub(crate) fn shade(&self, c: u32) -> u32 {
        match self.fade {
            Some(bg) => blend(c, bg, 0.25),
            None => c,
        }
    }
    // The pointer is in `r`.
    pub(crate) fn hover(&self, r: Rect) -> bool {
        self.mouse.is_some_and(|(x, y)| r.contains(x, y))
    }
    // Runs `f` measuring only (nothing painted or recorded), as for a card's height.
    pub(crate) fn measure<R>(&mut self, f: impl FnOnce(&mut Frame) -> R) -> R {
        let was = std::mem::replace(&mut self.dry, true);
        let out = f(self);
        self.dry = was;
        out
    }

    // ---------- What the pointer can do ----------
    pub(crate) fn hit(&mut self, r: Rect, t: Target, tip: Option<String>) {
        if !self.dry {
            self.hits.push(Hit { r, t, tip });
        }
    }
    // An input box's spot (its whole box, border in); the window puts its EDIT control in
    // `r`. flow's Field spans draw the box and call this.
    pub(crate) fn field(&mut self, id: FieldId, r: Rect, text: &str) {
        if !self.dry {
            self.fields.push(FieldSpot { id, r, text: text.into() });
        }
    }
    pub(crate) fn mark_live(&mut self, r: Rect) {
        if !self.dry {
            self.live.push(r);
        }
    }
    // The chart's hover box, its top left at (x, y) (page px), drawn last by finish.
    pub(crate) fn tooltip(&mut self, x: i32, y: i32, lines: Vec<Vec<Span>>) {
        if !self.dry {
            self.overlay = Some((x, y, lines));
        }
    }
}

// The spot under (x, y) (page px): the last one drawn there.
pub(crate) fn find_hit(hits: &[Hit], x: i32, y: i32) -> Option<&Hit> {
    hits.iter().rev().find(|h| h.r.contains(x, y))
}

// `c` moved `t` of the way to `bg`, per channel (COLORREFs).
fn blend(c: u32, bg: u32, t: f32) -> u32 {
    let ch = |k: u32| {
        let (a, b) = ((c >> k & 0xff) as f32, (bg >> k & 0xff) as f32);
        ((a + (b - a) * t).round() as u32) << k
    };
    ch(0) | ch(8) | ch(16)
}
