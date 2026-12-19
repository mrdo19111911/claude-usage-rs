// Frame's controls, as style.css draws them: buttons (.btn and BtnStyle's others), the
// checkbox, the slide switch (.switch), the usage bar (.bar .track .fill) and the h2.
// Each records its spot and returns where it went (the heading: its bottom).

use super::*;

const WHITE: u32 = rgb(0xff, 0xff, 0xff);
// .switch span: off.
const SWITCH_OFF: u32 = rgb(0x44, 0x44, 0x44);
// An unticked checkbox's edge: light enough to see on the card.
const BOX_EDGE: u32 = rgb(0x8a, 0x8a, 0x8e);
// h2: 14px, weight 600.
const H2: Font = Font::ui(140, true);

impl Frame {
    // A button: its box (hover_bg under the pointer), its label centred. LINK-like styles
    // (no box at all) underline under the pointer instead, as button.link:hover.
    pub(crate) fn button(&mut self, x: i32, y: i32, label: &str, st: &BtnStyle, t: Target, tip: Option<&str>) -> Rect {
        let tw = self.text_w(label, st.font);
        let r = Rect::xywh(x, y, tw + self.px(2 * st.pad.0 + 2), self.btn_h(st));
        if self.shown(r.t, r.b) {
            let hot = self.hover(r);
            let bg = if hot { st.hover_bg.or(st.bg) } else { st.bg };
            if bg.is_some() || st.border.is_some() {
                let rad = self.px(st.radius);
                self.round(r, rad, bg, st.border);
            }
            let (tx, ty) = (r.l + (r.w() - tw) / 2, r.t + (r.h() - self.font_h(st.font)) / 2);
            let end = self.text(tx, ty, label, st.font, st.fg);
            if hot && st.bg.is_none() && st.border.is_none() && st.hover_bg.is_none() {
                self.underline(tx, end, ty, st.font, st.fg);
            }
        }
        self.hit(r, t, tip.map(Into::into));
        r
    }
    // A button's width: its label, its padding, its 1px borders.
    pub(crate) fn btn_w(&mut self, label: &str, st: &BtnStyle) -> i32 {
        self.text_w(label, st.font) + self.px(2 * st.pad.0 + 2)
    }
    // A button's height: its line (font size x 1.45, the page's line-height), its padding,
    // its 1px borders (.btn: 36 CSS px).
    pub(crate) fn btn_h(&self, st: &BtnStyle) -> i32 {
        self.pxf(st.font.tenths as f32 / 10.0 * 1.45 + (2 * st.pad.1 + 2) as f32).round() as i32
    }
    // A 16 px checkbox: dark with a light edge, or blue (the page's accent) with a white ✓.
    pub(crate) fn checkbox(&mut self, x: i32, y: i32, on: bool, t: Target) -> Rect {
        let r = Rect::xywh(x, y, self.px(16), self.px(16));
        if self.shown(r.t, r.b) {
            let rad = self.px(3);
            if on {
                self.round(r, rad, Some(BLUE), None);
                let at = |cx: f32, cy: f32| (r.l as f32 + cx * self.s, r.t as f32 + cy * self.s);
                let tick = [at(4.0, 8.5), at(7.0, 11.5), at(12.0, 5.0)];
                self.lines(&tick, WHITE, 255, 2.0 * self.s, Stroke::Solid);
            } else {
                self.round(r, rad, Some(INPUT_BG), Some(BOX_EDGE));
            }
        }
        self.hit(r, t, None);
        r
    }
    // The 46 x 26 slide switch ("allow auto-switch"): a pill, its 20 px knob left or right.
    pub(crate) fn switch(&mut self, x: i32, y: i32, on: bool, t: Target, tip: Option<&str>) -> Rect {
        let r = Rect::xywh(x, y, self.px(46), self.px(26));
        if self.shown(r.t, r.b) {
            self.round(r, r.h() / 2, Some(if on { BLUE } else { SWITCH_OFF }), None);
            let kx = r.l as f32 + self.pxf(if on { 33.0 } else { 13.0 });
            let ky = (r.t + r.b) as f32 / 2.0;
            let kr = self.pxf(10.0);
            self.circle((kx, ky), kr, Some(WHITE), None);
        }
        self.hit(r, t, tip.map(Into::into));
        r
    }
    // A usage bar at `u` % (base.js bar): the track, then the fill in tone(u), at least 3 %
    // wide when above 0; both rounded 6 px (the fill's radius shrinks with it, as CSS).
    pub(crate) fn bar(&mut self, r: Rect, u: i64) {
        if !self.shown(r.t, r.b) {
            return;
        }
        let rad = self.px(6);
        self.round(r, rad, Some(BAR_TRACK), None);
        let u = u.clamp(0, 100);
        if u > 0 {
            let fw = ((r.w() as i64 * u.max(3) + 50) / 100).max(1) as i32;
            self.round(Rect { r: r.l + fw, ..r }, rad, Some(tone(u)), None);
        }
    }
    // An h2: 14px, weight 600, upper case, spaced .12em, muted. Returns its bottom.
    pub(crate) fn heading(&mut self, x: i32, y: i32, s: &str) -> i32 {
        let lh = self.pxf(14.0 * 1.45).round() as i32;
        if self.shown(y, y + lh) {
            let up = s.to_uppercase();
            let ty = y + (lh - self.font_h(H2)) / 2;
            // Select the font first so the spacing goes on the DC the text uses.
            self.use_font(H2, 0);
            let extra = self.pxf(14.0 * 0.12).round() as i32;
            let dc = self.st.dc;
            let old = unsafe { SetTextCharacterExtra(dc, extra) };
            self.text(x, ty, &up, H2, MUTE);
            unsafe { SetTextCharacterExtra(dc, old) };
        }
        y + lh
    }
}
