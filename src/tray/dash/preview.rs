// Pictures of the drawn dashboard (cargo test dash::preview -- --ignored): every sample
// state at three widths and three scales, to target/dash-preview/<sample>_<css width>_<scale>
// [_open|_table].png, to put beside the web page. `render` and `save` also serve a part's
// own pictures (a chart's tooltip: set f.mouse in the closure).

use super::*;
use samples::{ui_for, ALL};
use windows_sys::core::GUID;
use windows_sys::Win32::Graphics::GdiPlus::*;

// GDI+'s PNG encoder.
const PNG: GUID = GUID::from_u128(0x557cf406_1a04_11d3_9a73_0000f81ef32e);
// PixelFormat32bppRGB.
const PF_32RGB: i32 = 0x0002_2009;

// Draws with `draw` (it returns the height it took) `w_css` CSS px wide at scale `s`: once
// measuring, once on a bitmap. Returns (width, height, BGRA pixels).
pub(crate) fn render(w_css: i32, s: f32, mut draw: impl FnMut(&mut Frame) -> i32) -> (i32, i32, Vec<u8>) {
    unsafe {
        let w = (w_css as f32 * s).round() as i32;
        let dc = CreateCompatibleDC(ptr::null_mut());
        let mut f = Frame::new(dc, s, w, 0, 1 << 24, None, false);
        let h = f.measure(&mut draw).max(1);
        let mut bi: BITMAPINFO = mem::zeroed();
        bi.bmiHeader = BITMAPINFOHEADER { biSize: mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..mem::zeroed() };
        let mut bits = ptr::null_mut();
        let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0);
        assert!(!bmp.is_null() && !bits.is_null(), "CreateDIBSection failed");
        let old = SelectObject(dc, bmp);
        let mut f = Frame::new(dc, s, w, 0, h, None, false);
        let drawn = draw(&mut f);
        f.finish();
        GdiFlush();
        assert_eq!(drawn, h, "drawing changed the height");
        let px = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize).to_vec();
        SelectObject(dc, old);
        DeleteObject(bmp);
        DeleteDC(dc);
        (w, h, px)
    }
}

// Writes a rendered picture to target/dash-preview/<name>.png; returns its path.
pub(crate) fn save(name: &str, pic: &(i32, i32, Vec<u8>)) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target").join("dash-preview");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{name}.png"));
    let (w, h, px) = pic;
    unsafe {
        // GDI+ starts on its first surface.
        let dc = CreateCompatibleDC(ptr::null_mut());
        drop(Gfx::on(dc));
        DeleteDC(dc);
        let mut bmp = ptr::null_mut();
        let made = GdipCreateBitmapFromScan0(*w, *h, w * 4, PF_32RGB, px.as_ptr() as _, &mut bmp);
        assert_eq!(made, Ok, "GdipCreateBitmapFromScan0");
        let file = wide(&path.to_string_lossy());
        let saved = GdipSaveImageToFile(bmp as *mut GpImage, file.as_ptr(), &PNG, ptr::null());
        GdipDisposeImage(bmp as *mut GpImage);
        assert_eq!(saved, Ok, "GdipSaveImageToFile {}", path.display());
    }
    path
}

// Every fold open (with each account's error sentence), or the table view.
fn states(m: &DashModel) -> Vec<(&'static str, UiState)> {
    let errs: Vec<String> = m.accounts.iter().map(|a| format!("err:{}", a.id)).collect();
    let mut open: Vec<&str> = vec!["settings", "advPoll", "advanced", "diag", "gemAdv"];
    open.extend(errs.iter().map(String::as_str));
    let ui = |open: &[&str]| UiState { load: load::sample(), ..ui_for(m, open) };
    vec![("", ui(&[])), ("_open", ui(&open)), ("_table", ui(&["table"]))]
}

#[test]
fn every_sample_draws() {
    for (name, json) in ALL {
        let m = samples::model(json);
        for (tag, ui) in states(&m) {
            for w in [480, 1180] {
                let (_, h, px) = render(w, 1.0, |f| view::page(f, &m, &ui));
                assert!(h > 50, "{name}{tag} at {w}: height {h}");
                assert!(px.chunks(4).any(|p| p[..3] != [0, 0, 0]), "{name}{tag} at {w}: nothing drawn");
            }
        }
    }
}

#[test]
#[ignore]
fn preview() {
    for (name, json) in ALL {
        let m = samples::model(json);
        for (tag, ui) in states(&m) {
            for w in [480, 760, 1180] {
                for (s, x) in [(1.0, "1x"), (1.5, "1.5x"), (2.0, "2x")] {
                    if !tag.is_empty() && s != 1.0 {
                        continue;
                    }
                    let pic = render(w, s, |f| view::page(f, &m, &ui));
                    println!("{}", save(&format!("{name}_{w}_{x}{tag}"), &pic).display());
                }
            }
        }
    }
    ui::release();
}
