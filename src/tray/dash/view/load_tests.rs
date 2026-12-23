// The load card fits (docs/specs/machine-load.md): nothing overlaps or is cut, and its
// height is the same whatever it shows.

use super::*;
use crate::tray::dash::load::sample;
use crate::tray::dash::preview::render;

// The longest words each cell can be expected to hold.
fn longest() -> Load {
    let gb = |v: u64| Some((v << 30, v << 30));
    let fast = Some(999 << 20);
    Load { cpu: Some(100), ram: gb(256), vram: gb(24), down: fast, up: fast }
}

#[test]
fn every_cell_fits_at_every_width() {
    for w in [446, 480, 600, 760, 761, 900, 1180] {
        for s in [1.0f32, 1.5, 2.0] {
            render(w, s, |f| {
                let (at, b) = cells(f, 0);
                for (i, (c, r)) in longest().cells().iter().zip(at).enumerate() {
                    let need = txt_w(f, c.name, NOTE) + f.px(7) + txt_w(f, &c.value, NOTE_B);
                    assert!(need <= r.w(), "{} at {w} x{s}: {need} in {}", c.name, r.w());
                    assert!(r.b < b && r.r <= f.w - f.px(17), "{} at {w} x{s}", c.name);
                    for o in &at[..i] {
                        assert!(o.r <= r.l || r.r <= o.l || o.b <= r.t, "{} overlaps at {w} x{s}", c.name);
                    }
                }
                card(f, &longest(), 0)
            });
        }
    }
    ui::release();
}

#[test]
fn the_card_keeps_its_height_and_place() {
    for w in [480, 1180] {
        let h: Vec<i32> = [Load::default(), sample(), longest()].iter().map(|l| render(w, 1.0, |f| card(f, l, 0)).1).collect();
        assert!(h[0] == h[1] && h[1] == h[2], "{w}: {h:?}");
        assert_eq!(load_at().unwrap().w(), w - 32);
    }
    ui::release();
    forget();
    assert_eq!(load_at(), None);
}
