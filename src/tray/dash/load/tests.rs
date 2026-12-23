// Tests of the load's figures and words (docs/specs/machine-load.md, "Tests first").

use super::*;

const GB: u64 = 1 << 30;

#[test]
fn cpu_is_the_busy_share_between_two_samples() {
    let at = |idle, all| CpuTimes { idle, all };
    assert_eq!(cpu_pct(at(100, 200), at(200, 300)), Some(0), "idle");
    assert_eq!(cpu_pct(at(100, 200), at(100, 300)), Some(100), "busy");
    assert_eq!(cpu_pct(at(100, 200), at(175, 300)), Some(25));
    assert_eq!(cpu_pct(at(100, 200), at(100, 200)), None, "no time passed");
    assert_eq!(cpu_pct(at(100, 200), at(100, 150)), None, "went back");
    assert_eq!(cpu_pct(at(100, 200), at(400, 300)), Some(0), "more idle than time");
}

#[test]
fn network_rates_skip_new_and_restarted_adapters() {
    let n = |id, down, up| NetCount { id, down, up };
    let a = [n(1, 1_000, 500), n(2, 9_000, 9_000)];
    assert_eq!(net_rates(&a, &[n(1, 5_000, 1_500), n(2, 9_000, 9_000)], 2_000), Some((2_000, 500)));
    assert_eq!(net_rates(&a, &[n(1, 2_000, 500), n(2, 10, 10)], 1_000), Some((1_000, 0)), "2 went back");
    assert_eq!(net_rates(&a, &[n(1, 1_000, 500), n(3, 7_777, 7_777)], 1_000), Some((0, 0)), "3 is new");
    assert_eq!(net_rates(&[], &a, 1_000), Some((0, 0)), "first sample");
    assert_eq!(net_rates(&a, &a, 0), None);
}

#[test]
fn rates_are_written_short() {
    let kb = 1024;
    let cases = [(0, "0 KB/s"), (80 * kb, "80 KB/s"), (999 * kb, "999 KB/s"), (1000 * kb, "1.0 MB/s"), (1_258_291, "1.2 MB/s"), (118 * kb * kb, "118 MB/s"), (2 * GB, "2.0 GB/s")];
    for (b, want) in cases {
        assert_eq!(rate_text(b), want, "{b}");
    }
}

#[test]
fn cells_say_what_is_known() {
    let c = sample().cells();
    let words: Vec<String> = c.iter().map(|c| format!("{} {}", c.name, c.value)).collect();
    assert_eq!(words, ["CPU 12%", "RAM 14.2 / 31.9 GB", "VRAM 6.1 / 8.0 GB", "Network ↓ 1.2 MB/s ↑ 80 KB/s"]);
    assert_eq!(c.map(|c| c.bar), [Some(12), Some(45), Some(76), None]);
    for c in Load::default().cells() {
        assert_eq!((c.value.as_str(), c.bar), (UNKNOWN, None), "{}", c.name);
    }
}

#[test]
fn a_change_too_small_to_show_changes_no_cell() {
    let a = sample();
    let b = Load { ram: a.ram.map(|(u, t)| (u + 1024, t)), down: a.down.map(|d| d + 10), ..a };
    assert_ne!(a, b);
    assert_eq!(a.cells(), b.cells());
}

// This computer, for real.
#[test]
fn a_live_reading_knows_the_ram() {
    let mut s = Sampler::new();
    let first = s.read();
    let t = std::time::Instant::now();
    let next = s.read();
    println!("{first:?}\n{next:?}\none reading: {:.2} ms", t.elapsed().as_secs_f64() * 1e3);
    let (used, total) = first.ram.expect("RAM");
    assert!(total > 0 && used > 0 && used <= total);
    assert!(first.cpu.is_some_and(|c| c <= 100));
    if let Some((_, total)) = next.vram {
        assert!(total > 0);
    }
}
