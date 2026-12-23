// Frame on a real memory DC: what it paints, what it records, and that it leaks no GDI
// objects (GetGuiResources counts the whole process, so these run one at a time and the
// count is retried: other tests may be drawing at the same moment).

use super::*;
use std::sync::Mutex;
use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetGuiResources, GR_GDIOBJECTS};

static ONE: Mutex<()> = Mutex::new(());

// A w x h 32-bit bitmap selected into a memory DC; all freed when dropped.
struct Surface {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
}

impl Surface {
    fn new(w: i32, h: i32) -> Surface {
        unsafe {
            let dc = CreateCompatibleDC(ptr::null_mut());
            let mut bi: BITMAPINFO = mem::zeroed();
            bi.bmiHeader = BITMAPINFOHEADER { biSize: mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..mem::zeroed() };
            let mut bits = ptr::null_mut();
            let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0);
            let old = SelectObject(dc, bmp);
            Surface { dc, bmp, old }
        }
    }
    fn px(&self, x: i32, y: i32) -> u32 {
        unsafe {
            GdiFlush();
            GetPixel(self.dc, x, y)
        }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}

fn objects() -> u32 {
    unsafe { GetGuiResources(GetCurrentProcess(), GR_GDIOBJECTS) }
}

fn spans() -> Vec<Span> {
    vec![
        Span::Text("Check again every ".into(), BTN, MUTE),
        Span::Field(FieldId::Setting("pollMinutes"), "5".into(), 70),
        Span::Text(" minutes. ".into(), BTN, MUTE),
        Span::Link("Open it".into(), BTN, BLUE, Target::Link("http://x/".into())),
        Span::Break,
        Span::Check(true, Target::Toggle("a".into())),
        Span::Gap(6),
        Span::Swatch(FIVE_C),
        Span::Text("5-hour ⚠ 35%".into(), BODY_B, INK),
    ]
}

// Every kind of drawing once, as a frame of the page would; the pointer on the button.
fn draw_all(dc: HDC) -> Frame {
    let mut f = Frame::new(dc, 1.5, 600, 0, 400, Some((30, 130)), true);
    f.fill(Rect::new(0, 0, 600, 400), PAGE);
    f.round(Rect::xywh(10, 10, 300, 100), 27, Some(CARD), Some(LINE));
    let y = f.heading(20, 16, "In use now");
    let x = f.text(20, y, "Name ✎ ✕", BODY, INK);
    f.text_mid(Rect::xywh(x, y, 100, 30), "mid", NOTE, MUTE);
    let cut = f.fitted("someone.with.a.long.address@example.com", NOTE_B, 120);
    f.text(20, y + 30, &cut, NOTE_B, INK);
    f.text_rot(400, 60, "steady use", AXIS, MUTE, 20);
    f.button(20, 120, "⚙ Settings", &BtnStyle::PLAIN, Target::Toggle("settings".into()), Some("Open the settings"));
    f.button(160, 120, "Use", &BtnStyle::PRIMARY, Target::None, None);
    f.button(240, 120, "Help", &BtnStyle::LINK, Target::Link("h".into()), None);
    f.button(320, 120, "✕", &BtnStyle::ICON, Target::None, None);
    f.button(360, 120, "Sign in", &BtnStyle::outline(CODE_C), Target::None, None);
    f.checkbox(20, 220, false, Target::None);
    f.checkbox(50, 220, true, Target::None);
    f.switch(80, 220, false, Target::None, None);
    f.switch(160, 220, true, Target::None, Some("allow auto-switch"));
    f.bar(Rect::xywh(240, 225, 200, 15), 72);
    f.line((20.0, 270.0), (580.0, 270.0), FIVE_C, 140, 1.5, Stroke::Dash(6.0, 6.0));
    f.lines(&[(20.0, 340.0), (200.0, 290.0), (400.0, 320.0)], WEEK_C, 255, 3.0, Stroke::Solid);
    f.poly(&[(20.0, 340.0), (200.0, 290.0), (400.0, 340.0)], WEEK_C, 40);
    f.circle((450.0, 300.0), 7.5, Some(FIVE_C), Some((CARD, 3.0)));
    f.flow(20, 330, 300, &spans(), 1.45);
    f.tooltip(500, 300, vec![vec![Span::Swatch(FIVE_C), Span::Text("5-hour 35%".into(), TIP, INK)]]);
    f.finish();
    f
}

#[test]
fn gdi_objects_do_not_grow_and_release_frees_the_fonts() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut last = String::new();
    for _ in 0..5 {
        release();
        let cold = objects();
        let s = Surface::new(600, 400);
        drop(draw_all(s.dc));
        let warm = objects();
        assert!(font::kept() > 3, "the first frame fills the font cache");
        for _ in 0..100 {
            drop(draw_all(s.dc));
        }
        let after = objects();
        drop(s);
        release();
        let end = objects();
        // A leak of one object a frame would add 100.
        if after <= warm + 10 && end <= cold + 3 && font::kept() == 0 {
            return;
        }
        last = format!("cold {cold}, warm {warm}, after 100 frames {after}, after release {end}");
    }
    panic!("GDI objects grew: {last}");
}

#[test]
fn a_frame_puts_the_dc_back() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let s = Surface::new(600, 400);
    let (font, colour, mode) = unsafe { (GetCurrentObject(s.dc, OBJ_FONT as u32), GetTextColor(s.dc), GetBkMode(s.dc)) };
    let f = draw_all(s.dc);
    assert!(f.gp.is_none(), "finish freed the GDI+ surface");
    drop(f);
    unsafe {
        assert_eq!(GetCurrentObject(s.dc, OBJ_FONT as u32), font);
        assert_eq!((GetTextColor(s.dc), GetBkMode(s.dc)), (colour, mode));
    }
}

#[test]
fn paints_shapes_and_controls_in_their_colours() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let s = Surface::new(600, 400);
    let f = draw_all(s.dc);
    assert_eq!(s.px(150, 60), CARD, "the card's inside");
    assert_eq!(s.px(10, 60), LINE, "the card's left border");
    assert_eq!(s.px(62, 224), BLUE, "a ticked checkbox");
    assert_eq!(s.px(250, 232), tone(72), "the bar's fill");
    assert_eq!(s.px(435, 232), BAR_TRACK, "the bar's track");
    let r = f.hits.iter().find(|h| h.t == Target::Toggle("settings".into())).unwrap().r;
    assert_eq!(s.px(r.l + 2, r.t + r.h() / 2), BTN_HOVER, "the hovered button");
    // The dashed line: some of it drawn, some not.
    let row: Vec<bool> = (20..580).map(|x| s.px(x, 270) != PAGE).collect();
    assert!(row.iter().filter(|&&d| d).count() > 150 && row.iter().filter(|&&d| !d).count() > 150, "dashes");
    // The hovered button's tooltip shows near the pointer, in the tooltip's colour.
    assert!((30..300).any(|x| (150..220).any(|y| s.px(x, y) == TIP_BG)), "the hover tooltip");
    release();
}

#[test]
fn flow_records_its_spots_and_measures_as_it_paints() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let s = Surface::new(600, 400);
    let mut f = Frame::new(s.dc, 1.0, 600, 0, 400, None, false);
    let dry = f.measure(|f| f.flow(10, 20, 250, &spans(), 1.45));
    assert!(f.hits.is_empty() && f.fields.is_empty(), "measuring records nothing");
    assert_eq!(f.flow(10, 20, 250, &spans(), 1.45), dry);
    assert!(dry > 20 + 2 * 21, "at least two lines: {dry}");
    let field = &f.fields[0];
    assert_eq!((field.id.clone(), field.text.as_str(), field.r.w()), (FieldId::Setting("pollMinutes"), "5", 70));
    assert!(f.hits.iter().any(|h| h.t == Target::Link("http://x/".into())));
    assert!(f.hits.iter().any(|h| h.t == Target::Toggle("a".into())));
    // Narrower wraps into more lines.
    assert!(f.measure(|f| f.flow(0, 0, 120, &spans(), 1.45)) > dry - 20);
    // Text width grows with the text; the symbol counts; cut text fits and ends in "…".
    assert!(f.text_w("abcd", BODY) > f.text_w("ab", BODY));
    assert!(f.text_w("a⚠", BODY) > f.text_w("a", BODY));
    let cut = f.fitted("a very long name that does not fit", BODY, 80);
    assert!(cut.ends_with('…') && f.text_w(&cut, BODY) <= 80, "{cut}");
    assert_eq!(f.fitted("short", BODY, 80), "short");
    drop(f);
    release();
}

#[test]
fn measures_without_a_dc() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut f = Frame::new(ptr::null_mut(), 1.0, 600, 0, 400, None, false);
    let w = f.measure(|f| f.text_w("Settings", BTN));
    assert!(w > 30 && w < 80, "{w}");
    drop(f);
    release();
}

#[test]
fn find_hit_takes_the_last_spot_drawn() {
    let hits = [Hit { r: Rect::xywh(0, 0, 10, 10), t: Target::None, tip: None }, Hit { r: Rect::xywh(5, 5, 10, 10), t: Target::Toggle("x".into()), tip: None }];
    assert_eq!(find_hit(&hits, 6, 6).unwrap().t, Target::Toggle("x".into()));
    assert_eq!(find_hit(&hits, 1, 1).unwrap().t, Target::None);
    assert!(find_hit(&hits, 50, 50).is_none());
}
