// How fast the drawn dashboard paints (docs/specs/dashboard-window.md, "Drawn by the app":
// open in < 100 ms). Each sample as the window paints it: view::page + finish on a memory
// DC of the window's size (1180 x 780 CSS px, scrolled to the top), at 1x and 2x: the first
// frame (no fonts made yet), a warm whole frame, one with the pointer on a chart (its
// tooltip), a pointer move there as the window paints it (only the chart and its tooltip:
// canvas.rs), the 1 s tick that changes nothing (no frame: ui/stale.rs), and the measure
// (dry) pass alone.
// cargo test --release --locked --bin scas dash::bench -- --ignored --nocapture --test-threads=1

use super::*;
use samples::{ui_for, ALL};
use std::time::Instant;

const W_CSS: i32 = 1180;
const VIEW_CSS: i32 = 780;
const RUNS: usize = 40;

// The window's buffer (canvas.rs): a memory DC with a w x h top-down 32-bit DIB.
struct Surf(HDC, HBITMAP, HGDIOBJ);

impl Surf {
    fn new(w: i32, h: i32) -> Surf {
        unsafe {
            let dc = CreateCompatibleDC(ptr::null_mut());
            let mut bi: BITMAPINFO = mem::zeroed();
            let size = mem::size_of::<BITMAPINFOHEADER>() as u32;
            bi.bmiHeader = BITMAPINFOHEADER { biSize: size, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..mem::zeroed() };
            let mut bits = ptr::null_mut();
            let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0);
            assert!(!bmp.is_null(), "CreateDIBSection");
            Surf(dc, bmp, SelectObject(dc, bmp))
        }
    }
}

impl Drop for Surf {
    fn drop(&mut self) {
        unsafe { (SelectObject(self.0, self.2), DeleteObject(self.1), DeleteDC(self.0)) };
    }
}

// One frame as canvas::draw paints it (GDI flushed, as BitBlt would): its live areas and
// tooltip boxes.
fn frame(sf: &Surf, m: &DashModel, ui: &UiState, s: f32, w: i32, vh: i32) -> (Vec<Rect>, Vec<Rect>) {
    let mut f = Frame::new(sf.0, s, w, 0, vh, ui.mouse, ui.tip);
    view::page(&mut f, m, ui);
    f.finish();
    let out = (mem::take(&mut f.live), mem::take(&mut f.over));
    drop(f);
    unsafe { GdiFlush() };
    out
}

// Only `r` (page px, scrolled to the top) painted, as canvas::draw paints a pointer move.
fn part(sf: &Surf, m: &DashModel, ui: &UiState, s: f32, w: i32, vh: i32, r: Rect) {
    unsafe {
        let rg = CreateRectRgn(r.l, r.t, r.r, r.b);
        SelectClipRgn(sf.0, rg);
        DeleteObject(rg);
    }
    let mut f = Frame::new(sf.0, s, w, 0, vh, ui.mouse, ui.tip);
    f.dirty = Some(r);
    view::page(&mut f, m, ui);
    f.finish();
    drop(f);
    unsafe { (SelectClipRgn(sf.0, ptr::null_mut()), GdiFlush()) };
}

// The measure pass alone (as page() does for every card before painting it).
fn dry(sf: &Surf, m: &DashModel, ui: &UiState, s: f32, w: i32, vh: i32) -> i32 {
    let mut f = Frame::new(sf.0, s, w, 0, vh, None, false);
    f.measure(|f| view::page(f, m, ui))
}

// `go` run `n` times: the median, in ms.
fn timed(n: usize, mut go: impl FnMut()) -> f64 {
    let mut v: Vec<f64> = (0..n)
        .map(|_| {
            let t = Instant::now();
            go();
            t.elapsed().as_secs_f64() * 1e3
        })
        .collect();
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

#[test]
#[ignore]
fn paint_speed() {
    // The process's first frame: GDI+ starts and the first fonts are made.
    let (m, sf) = (samples::get("demo"), Surf::new(W_CSS, VIEW_CSS));
    let ms = timed(1, || drop(frame(&sf, &m, &ui_for(&m, &[]), 1.0, W_CSS, VIEW_CSS)));
    println!("process's first frame (GDI+ starts, fonts made): demo 1x {ms:.2} ms");
    println!("sample  scale  parse   cold    warm    hover   move    tick(us) frames  dry     layout  page_h");
    for (name, json) in ALL {
        let m = samples::model(json);
        let parse = timed(RUNS, || _ = parse(json, m.now));
        // The 1 s clock: what a tick 20 s into a minute costs, and how many seconds of a
        // minute need a frame.
        let was = m.now - m.now.rem_euclid(60_000) + 20_000;
        let tick = timed(RUNS, || _ = clock_moved(&m, was, was + 1_000)) * 1e3;
        let t0 = was - 20_000;
        let moves = (0..60).filter(|i| clock_moved(&m, t0 + i * 1_000, t0 + (i + 1) * 1_000)).count();
        for s in [1.0f32, 2.0] {
            let (w, vh) = ((W_CSS as f32 * s).round() as i32, (VIEW_CSS as f32 * s).round() as i32);
            let sf = Surf::new(w, vh);
            let mut ui = ui_for(&m, &[]);
            let go = |ui: &UiState, vh: i32| frame(&sf, &m, ui, s, w, vh);
            let cold = timed(5, || {
                ui::release();
                drop(go(&ui, vh));
            });
            let (live, _) = go(&ui, vh);
            let warm = timed(RUNS, || drop(go(&ui, vh)));
            // Everything but the pixels: a window 1 px tall paints next to nothing.
            let lay = timed(RUNS, || drop(go(&ui, 1)));
            let page_h = dry(&sf, &m, &ui, s, w, vh);
            let dry_ms = timed(RUNS, || _ = dry(&sf, &m, &ui, s, w, vh));
            // The pointer two thirds across the first chart on screen; a move there paints
            // the chart and its tooltip's boxes, old and new (the same place here).
            let ch = (104.0 * s).round() as i32;
            let (hover, moved) = match live.iter().find(|r| r.h() == ch && r.b <= vh) {
                Some(&r) => {
                    ui.mouse = Some((r.l + r.w() * 2 / 3, r.t + r.h() / 2));
                    let ms = timed(RUNS, || drop(go(&ui, vh)));
                    let (_, over) = go(&ui, vh);
                    let d = over.iter().fold(r, |a, b| Rect::new(a.l.min(b.l), a.t.min(b.t), a.r.max(b.r), a.b.max(b.b)));
                    let mv = timed(RUNS, || part(&sf, &m, &ui, s, w, vh, d));
                    (format!("{ms:6.2}"), format!("{mv:6.2}"))
                }
                None => ("     -".into(), "     -".into()),
            };
            println!("{name:7} {s:3}x  {parse:6.2}  {cold:6.2}  {warm:6.2}  {hover}  {moved}  {tick:6.2}  {moves:2}/60  {dry_ms:6.2}  {lay:6.2}  {page_h:6}");
        }
    }
    ui::release();
}

// What single steps cost, warm: one chart, one text measure, one local time, the fills.
#[test]
#[ignore]
fn step_costs() {
    let m = samples::get("demo");
    let a = m.accounts.iter().find(|a| a.usage.is_some()).expect("an account with figures");
    for s in [1.0f32, 2.0] {
        let (w, h) = ((300.0 * s) as i32, (104.0 * s) as i32);
        let sf = Surf::new(w, h);
        let mut f = Frame::new(sf.0, s, w, 0, h, None, false);
        let r = Rect::xywh(0, 0, w, h);
        let n = 200;
        let five = timed(n, || chart::draw(&mut f, r, a, chart::Which::Five, &m, m.now));
        let week = timed(n, || chart::draw(&mut f, r, a, chart::Which::Week, &m, m.now));
        f.mouse = Some((w * 2 / 3, h / 2));
        let tip = timed(n, || {
            chart::draw(&mut f, r, a, chart::Which::Five, &m, m.now);
            f.finish();
        });
        f.mouse = None;
        let line = "checked 2 min ago · next check in 5m (today 16:15)";
        let tw = timed(n, || _ = f.text_w(line, TIP)) * 1e3;
        let tx = timed(n, || _ = f.text(4, 4, line, TIP, INK)) * 1e3;
        let fill = timed(n, || f.fill(Rect::xywh(0, 0, 40, 20), CARD)) * 1e3;
        let hm = timed(n, || _ = model::hhmm(m.now)) * 1e3;
        drop(f);
        unsafe { GdiFlush() };
        println!("{s}x: 5-hour chart {five:.3} ms, weekly {week:.3} ms, 5-hour + tooltip {tip:.3} ms; text_w {tw:.2} us, text drawn {tx:.2} us, small fill {fill:.2} us, hhmm {hm:.2} us");
        // A card-sized area (1100 x 700 CSS px): a plain FillRect against a rounded box.
        let (bw, bh) = ((1100.0 * s) as i32, (700.0 * s) as i32);
        let big = Surf::new(bw, bh);
        let mut f = Frame::new(big.0, s, bw, 0, bh, None, false);
        let r = Rect::xywh(0, 0, bw, bh);
        let gdi = timed(20, || {
            f.fill(r, CARD);
            unsafe { GdiFlush() };
        });
        let gp = timed(20, || f.round(r, f.px(16), Some(CARD), Some(LINE)));
        let gp_fill = timed(20, || f.round(r, f.px(16), Some(CARD), None));
        let gp_line = timed(20, || f.round(r, f.px(16), None, Some(LINE)));
        f.finish();
        drop(f);
        println!("   1100x700 CSS px: FillRect {gdi:.3} ms, rounded fill+border {gp:.3} ms (fill {gp_fill:.3}, border {gp_line:.3}): GDI+ only at the corners");
        // A frame's GDI+ surface: made on its first shape.
        let mk = timed(n, || {
            let mut f = Frame::new(big.0, s, bw, 0, bh, None, false);
            f.round(Rect::xywh(0, 0, 8, 8), 2, Some(CARD), None);
            f.finish();
        }) * 1e3;
        println!("   new Frame + GDI+ surface + one small shape: {mk:.1} us");
    }
    ui::release();
}
