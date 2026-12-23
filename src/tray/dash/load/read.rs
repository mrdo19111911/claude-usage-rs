// Reading Windows' own counters (docs/specs/machine-load.md, "How"): no Direct3D or DXGI,
// so the app never touches the GPU. A Sampler keeps the last sample (rates need two) and the
// video memory counter; dropping it frees everything. Used off the tray thread only.

use super::*;
use std::time::{Duration, Instant};
use std::{mem, ptr};
use windows_sys::Win32::Foundation::FILETIME;
use windows_sys::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_ROW2, MIB_IF_TABLE2};
use windows_sys::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows_sys::Win32::System::Performance::*;
use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_BINARY, RRF_RT_REG_QWORD};
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows_sys::Win32::System::Threading::GetSystemTimes;

// A sample older than this (the window was minimised) says nothing about now.
const STALE: Duration = Duration::from_secs(6);
// Then a new one is taken first, and the reading this much later.
const SEED: Duration = Duration::from_millis(250);
// The display adapters' class key: one numbered subkey each.
const ADAPTERS: &str = r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";
const MAX_ADAPTERS: u32 = 32;

struct Sample {
    at: Instant,
    cpu: Option<CpuTimes>,
    net: Option<Vec<NetCount>>,
}

pub(crate) struct Sampler {
    last: Option<Sample>,
    vram: Option<VramCounter>,
    vram_total: Option<u64>,
}

impl Sampler {
    pub(crate) fn new() -> Sampler {
        let vram_total = vram_total();
        // No total: the card says "—" whatever is used, so nothing is counted.
        Sampler { last: None, vram: vram_total.and_then(|_| VramCounter::open()), vram_total }
    }

    // The load now. Waits SEED when there is no recent sample to compare with.
    pub(crate) fn read(&mut self) -> Load {
        if self.last.as_ref().is_none_or(|s| s.at.elapsed() > STALE) {
            self.last = Some(sample());
            std::thread::sleep(SEED);
        }
        let new = sample();
        let mut out = Load { ram: ram(), ..Load::default() };
        if let Some(old) = &self.last {
            out.cpu = old.cpu.zip(new.cpu).and_then(|(a, b)| cpu_pct(a, b));
            let ms = new.at.duration_since(old.at).as_millis() as u64;
            let net = old.net.as_ref().zip(new.net.as_ref()).and_then(|(a, b)| net_rates(a, b, ms));
            (out.down, out.up) = (net.map(|n| n.0), net.map(|n| n.1));
        }
        out.vram = self.vram.as_mut().and_then(VramCounter::used).zip(self.vram_total);
        self.last = Some(new);
        out
    }
}

fn sample() -> Sample {
    Sample { at: Instant::now(), cpu: cpu(), net: net() }
}

fn cpu() -> Option<CpuTimes> {
    let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut idle, mut kernel, mut user) = (zero, zero, zero);
    if unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } == 0 {
        return None;
    }
    let n = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
    // Windows counts idle time in the kernel's.
    Some(CpuTimes { idle: n(idle), all: n(kernel) + n(user) })
}

fn ram() -> Option<(u64, u64)> {
    let mut m = MEMORYSTATUSEX { dwLength: mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    (unsafe { GlobalMemoryStatusEx(&mut m) } != 0).then(|| (m.ullTotalPhys.saturating_sub(m.ullAvailPhys), m.ullTotalPhys))
}

// The physical adapters that are up. The table also lists filter layers and VPNs, whose
// bytes pass through a physical one: counted there only.
fn net() -> Option<Vec<NetCount>> {
    // InterfaceAndOperStatusFlags, bit 0: HardwareInterface.
    let real = |r: &&MIB_IF_ROW2| r.InterfaceAndOperStatusFlags._bitfield & 1 != 0 && r.OperStatus == IfOperStatusUp;
    unsafe {
        let mut t: *mut MIB_IF_TABLE2 = ptr::null_mut();
        if GetIfTable2(&mut t) != 0 || t.is_null() {
            return None;
        }
        let rows = std::slice::from_raw_parts(ptr::addr_of!((*t).Table) as *const MIB_IF_ROW2, (*t).NumEntries as usize);
        let out = rows.iter().filter(real).map(|r| NetCount { id: r.InterfaceLuid.Value, down: r.InOctets, up: r.OutOctets }).collect();
        FreeMibTable(t as _);
        Some(out)
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

// The largest adapter's own memory, as its driver wrote it in the registry.
fn vram_total() -> Option<u64> {
    let name = wide("HardwareInformation.qwMemorySize");
    let one = |i: u32| {
        let key = wide(&format!(r"{ADAPTERS}\{i:04}"));
        let (mut v, mut len) = (0u64, 8u32);
        // Some drivers write the number as 8 plain bytes.
        let kinds = RRF_RT_REG_QWORD | RRF_RT_REG_BINARY;
        let got = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, key.as_ptr(), name.as_ptr(), kinds, ptr::null_mut(), &mut v as *mut u64 as _, &mut len) };
        (got == 0 && len == 8 && v > 0).then_some(v)
    };
    (0..MAX_ADAPTERS).filter_map(one).max()
}

// Windows' "Dedicated Usage" counter of every adapter.
struct VramCounter {
    query: PDH_HQUERY,
    counter: PDH_HCOUNTER,
    // Reused; whole items, so it is aligned for them (their names follow them).
    buf: Vec<PDH_FMT_COUNTERVALUE_ITEM_W>,
}

// The query belongs to whoever holds this: any one thread at a time.
unsafe impl Send for VramCounter {}

impl VramCounter {
    fn open() -> Option<VramCounter> {
        let mut c = VramCounter { query: ptr::null_mut(), counter: ptr::null_mut(), buf: vec![] };
        let path = wide(r"\GPU Adapter Memory(*)\Dedicated Usage");
        unsafe {
            if PdhOpenQueryW(ptr::null(), 0, &mut c.query) != 0 {
                c.query = ptr::null_mut();
                return None;
            }
            (PdhAddEnglishCounterW(c.query, path.as_ptr(), 0, &mut c.counter) == 0).then_some(c)
        }
    }

    // The bytes used on the adapter that uses most.
    fn used(&mut self) -> Option<u64> {
        const ITEM: usize = mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return None;
            }
            // Asked again with the size it names (an adapter may appear in between).
            for _ in 0..3 {
                let (mut len, mut n) = ((self.buf.len() * ITEM) as u32, 0u32);
                let at = if len == 0 { ptr::null_mut() } else { self.buf.as_mut_ptr() };
                match PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_LARGE, &mut len, &mut n, at) {
                    0 => {
                        let ok = |i: &&PDH_FMT_COUNTERVALUE_ITEM_W| matches!(i.FmtValue.CStatus, PDH_CSTATUS_VALID_DATA | PDH_CSTATUS_NEW_DATA);
                        return self.buf.iter().take(n as usize).filter(ok).map(|i| i.FmtValue.Anonymous.largeValue.max(0) as u64).max();
                    }
                    PDH_MORE_DATA => self.buf.resize((len as usize).div_ceil(ITEM), Default::default()),
                    _ => return None,
                }
            }
        }
        None
    }
}

impl Drop for VramCounter {
    fn drop(&mut self) {
        if !self.query.is_null() {
            unsafe { PdhCloseQuery(self.query) };
        }
    }
}
