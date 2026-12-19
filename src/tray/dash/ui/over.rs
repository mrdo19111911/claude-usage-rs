// What a frame draws last, over everything (Frame::finish): the chart's tooltip, then the
// hovered spot's own (the page's title="..."), both in the page's .tip look: #0d0d0e, a
// 1px border, radius 8, padding 6px 9px, kept inside the window.

use super::*;

impl Frame {
    // Draws what goes over everything: the chart's tooltip, then the hovered spot's. Frees
    // the frame's GDI+ objects.
    pub(crate) fn finish(&mut self) {
        if !self.dry {
            if let Some((x, y, lines)) = self.overlay.take() {
                self.tip_box(x, y, &lines, i32::MAX / 4, None);
                self.overlay = Some((x, y, lines));
            }
            let said = match (self.tip, self.mouse) {
                (true, Some((mx, my))) => find_hit(&self.hits, mx, my).and_then(|h| h.tip.clone()).map(|t| (t, mx, my)),
                _ => None,
            };
            if let Some((t, mx, my)) = said.filter(|s| !s.0.is_empty()) {
                // Its lines as written, each wrapped at 300 CSS px.
                let mut spans = vec![];
                for (i, l) in t.split('\n').enumerate() {
                    if i > 0 {
                        spans.push(Span::Break);
                    }
                    spans.push(Span::Text(l.to_string(), TIP, INK));
                }
                let wrap = self.px(300);
                self.tip_box(mx + self.px(10), my + self.px(22), &[spans], wrap, Some(my));
            }
        }
        self.end_gfx();
    }

    // A tooltip box with `lines` (each a paragraph wrapped at `wrap`) at (x, y), moved to
    // stay in the window; above the pointer's `py` when it would go past the bottom.
    // Spans in it record no spots (the page's tooltips let clicks through).
    fn tip_box(&mut self, x: i32, y: i32, lines: &[Vec<Span>], wrap: i32, py: Option<i32>) {
        let (hits, fields) = (self.hits.len(), self.fields.len());
        let (padx, pady, edge) = (self.px(9), self.px(6), self.s.floor().max(1.0) as i32);
        let laid: Vec<_> = lines.iter().map(|l| self.lay(l, wrap, 1.45)).collect();
        let bw = laid.iter().map(|l| l.w).max().unwrap_or(0) + 2 * (padx + edge);
        let bh = laid.iter().map(|l| l.h).sum::<i32>() + 2 * (pady + edge);
        let bottom = self.top + self.view_h;
        let x = x.min(self.w - bw - self.px(6)).max(0);
        let y = match py {
            Some(py) if y + bh > bottom => py - bh - self.px(6),
            _ => y,
        };
        let y = y.min(bottom - bh).max(self.top);
        let rad = self.px(8);
        let bx = Rect::xywh(x, y, bw, bh);
        self.grow(bx);
        self.over.push(bx);
        self.round(bx, rad, Some(TIP_BG), Some(LINE));
        let mut ty = y + edge + pady;
        for (l, spans) in laid.iter().zip(lines) {
            self.paint_laid(x + edge + padx, ty, spans, l);
            ty += l.h;
        }
        self.hits.truncate(hits);
        self.fields.truncate(fields);
    }

    // A partial frame paints a tooltip box whole, wherever it falls: the part painted and
    // the DC's clip take it in. The GDI+ surface goes first (dropping it may put the DC's
    // old clip back) and is made again with the new clip. Once widened, the clip is no
    // longer the whole of `dirty` (its bounds), so later boxes widen it again.
    fn grow(&mut self, r: Rect) {
        let Some(d) = self.dirty else { return };
        if self.over.is_empty() && r.l >= d.l && r.t >= d.t && r.r <= d.r && r.b <= d.b {
            return;
        }
        self.end_gfx();
        unsafe {
            let rg = CreateRectRgn(r.l, r.t - self.top, r.r, r.b - self.top);
            ExtSelectClipRgn(self.dc, rg, RGN_OR);
            DeleteObject(rg);
        }
        self.dirty = Some(Rect::new(d.l.min(r.l), d.t.min(r.t), d.r.max(r.r), d.b.max(r.b)));
    }
}
