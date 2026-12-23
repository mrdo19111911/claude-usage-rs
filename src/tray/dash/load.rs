// This computer's load for the dashboard window's slim card (docs/specs/machine-load.md):
// CPU, RAM, video memory and network of the whole computer. Here: the figures, the rates
// from two samples and the card's words, all pure; load/read.rs reads Windows' counters.

mod read;
pub(super) use read::Sampler;

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub(crate) struct Load {
    // %; None in every field: could not be read (or, for rates, one sample only).
    pub(crate) cpu: Option<u8>,
    // Bytes used, total.
    pub(crate) ram: Option<(u64, u64)>,
    pub(crate) vram: Option<(u64, u64)>,
    // Bytes a second.
    pub(crate) down: Option<u64>,
    pub(crate) up: Option<u64>,
}

// The card's words.
pub(crate) const UNKNOWN: &str = "—";
pub(crate) const NETWORK: &str = "Network";

// One cell of the card: its name, its value, and its bar (%; None: no bar to show).
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Cell {
    pub(crate) name: &'static str,
    pub(crate) value: String,
    pub(crate) bar: Option<u8>,
}

impl Load {
    // What the card shows, left to right. Two loads with equal cells look the same.
    pub(crate) fn cells(&self) -> [Cell; 4] {
        let mem = |name, m: Option<(u64, u64)>| Cell { name, value: m.map_or(UNKNOWN.into(), used_of), bar: m.map(pct) };
        let net = match (self.down, self.up) {
            (None, None) => UNKNOWN.into(),
            (d, u) => format!("↓ {} ↑ {}", d.map_or(UNKNOWN.into(), rate_text), u.map_or(UNKNOWN.into(), rate_text)),
        };
        [
            Cell { name: "CPU", value: self.cpu.map_or(UNKNOWN.into(), |c| format!("{c}%")), bar: self.cpu },
            mem("RAM", self.ram),
            mem("VRAM", self.vram),
            Cell { name: NETWORK, value: net, bar: None },
        ]
    }
}

fn pct((used, total): (u64, u64)) -> u8 {
    (used as f64 * 100.0 / total.max(1) as f64).round().min(100.0) as u8
}

// "14.2 / 31.9 GB".
fn used_of((used, total): (u64, u64)) -> String {
    let gb = |b: u64| b as f64 / (1u64 << 30) as f64;
    format!("{:.1} / {:.1} GB", gb(used), gb(total))
}

// "80 KB/s", "1.2 MB/s", "118 MB/s": at most 4 characters of figure.
fn rate_text(b: u64) -> String {
    let kb = b as f64 / 1024.0;
    if kb.round() < 1000.0 {
        return format!("{kb:.0} KB/s");
    }
    let (v, unit) = if (kb / 1024.0).round() < 1000.0 { (kb / 1024.0, "MB/s") } else { (kb / 1_048_576.0, "GB/s") };
    if v < 99.95 { format!("{v:.1} {unit}") } else { format!("{v:.0} {unit}") }
}

// Processor time since start, in any one unit: idle, and all of it (idle included).
#[derive(Clone, Copy, Debug)]
struct CpuTimes {
    idle: u64,
    all: u64,
}

// The busy % between two samples; None when no time passed.
fn cpu_pct(a: CpuTimes, b: CpuTimes) -> Option<u8> {
    let all = b.all.checked_sub(a.all).filter(|&n| n > 0)?;
    let idle = b.idle.saturating_sub(a.idle).min(all);
    Some(pct((all - idle, all)))
}

// An adapter's bytes received and sent since it came up.
#[derive(Clone, Copy, Debug)]
struct NetCount {
    id: u64,
    down: u64,
    up: u64,
}

// Bytes a second (down, up) between two samples `ms` apart: an adapter new in `b`, or whose
// counter went back (it restarted), counts 0. None when no time passed.
fn net_rates(a: &[NetCount], b: &[NetCount], ms: u64) -> Option<(u64, u64)> {
    let (mut down, mut up) = (0u64, 0u64);
    for n in b {
        if let Some(was) = a.iter().find(|p| p.id == n.id) {
            down += n.down.saturating_sub(was.down);
            up += n.up.saturating_sub(was.up);
        }
    }
    (ms > 0).then(|| (down * 1000 / ms, up * 1000 / ms))
}

// A made-up load, for tests and pictures.
#[cfg(test)]
pub(crate) fn sample() -> Load {
    let gb = |v: f64| (v * (1u64 << 30) as f64) as u64;
    Load { cpu: Some(12), ram: Some((gb(14.2), gb(31.9))), vram: Some((gb(6.1), gb(8.0))), down: Some(1_258_291), up: Some(81_920) }
}

#[cfg(test)]
mod tests;
