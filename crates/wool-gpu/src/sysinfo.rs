//! The PC as the F1 menu's System section shows it: its parts, read once, and
//! the card's memory and how busy it is, read when asked (about once a second
//! while that section is in sight).

use std::sync::{Mutex, OnceLock};

use windows_sys::Win32::System::Performance::{
    PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_LARGE, PDH_HCOUNTER, PDH_HQUERY, PDH_MORE_DATA, PdhAddEnglishCounterW,
    PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW,
};
use windows_sys::Win32::System::SystemInformation::{
    GetPhysicallyInstalledSystemMemory, GlobalMemoryStatusEx, MEMORYSTATUSEX,
};

/// The PC's parts.
pub struct Parts {
    /// The processor's name, without the makers' marks.
    pub cpu: String,
    /// The PC's memory, in bytes.
    pub ram: u64,
    /// The card's name.
    pub gpu: String,
    /// The card's own memory, in bytes.
    pub card: u64,
    /// The card's driver version as its maker writes it (`581.80` for NVIDIA).
    pub driver: String,
}

/// The card's memory and work now.
pub struct Use {
    /// Bytes of the card's own memory this process uses.
    pub ours: u64,
    /// Bytes of it every process uses together; `None` where the system does not say.
    pub all: Option<u64>,
    /// The card's busy share of the last second, in percent; `None` while not known.
    pub busy: Option<f32>,
}

/// The PC's parts, read the first time asked once the card is open; `None` before.
pub fn parts() -> Option<&'static Parts> {
    static PARTS: OnceLock<Parts> = OnceLock::new();
    if let Some(p) = PARTS.get() {
        return Some(p);
    }
    let host = crate::host::host()?;
    let desc = host.nr_adapter()?;
    let end = desc.Description.iter().position(|&c| c == 0).unwrap_or(desc.Description.len());
    let driver = host.umd_version().map(|v| driver_name(desc.VendorId, v)).unwrap_or_default();
    Some(PARTS.get_or_init(|| Parts {
        cpu: cpu_name(),
        ram: ram(),
        gpu: String::from_utf16_lossy(&desc.Description[..end]).trim().to_owned(),
        card: desc.DedicatedVideoMemory as u64,
        driver,
    }))
}

/// The card's memory and work now; `None` before the card is open.
pub fn usage() -> Option<Use> {
    let host = crate::host::host()?;
    let [own, _] = host.video_memory_groups()?;
    let luid = host.nr_adapter().map(|d| (d.AdapterLuid.HighPart as u32, d.AdapterLuid.LowPart));
    Some(Use { ours: own[1], all: luid.and_then(all_in_use), busy: crate::overlay::perf::busy() })
}

/// A driver's version as its maker writes it: NVIDIA's is the last five digits
/// of the whole (32.0.15.8180 is 581.80), others' the four parts.
fn driver_name(vendor: u32, version: u64) -> String {
    let [a, b, c, d] = [48, 32, 16, 0].map(|at| (version >> at) & 0xffff);
    if vendor == 0x10de {
        let v = (c % 10) * 10_000 + d;
        format!("{}.{:02}", v / 100, v % 100)
    } else {
        format!("{a}.{b}.{c}.{d}")
    }
}

#[cfg(test)]
#[test]
fn a_drivers_version_is_its_makers() {
    let version = |p: [u64; 4]| p.iter().fold(0, |v, x| v << 16 | x);
    assert_eq!(driver_name(0x10de, version([32, 0, 15, 8180])), "581.80");
    assert_eq!(driver_name(0x10de, version([32, 0, 16, 2140])), "621.40");
    assert_eq!(driver_name(0x1002, version([32, 0, 21025, 1024])), "32.0.21025.1024");
}

/// The processor's brand string, without "(R)", "(TM)", "CPU" and a trailing
/// "N-Core Processor".
fn cpu_name() -> String {
    #[cfg(target_arch = "x86_64")]
    {
        use std::arch::x86_64::__cpuid;
        // cpuid is on every x86-64 processor; the brand leaves are checked first.
        let top = __cpuid(0x8000_0000).eax;
        if top < 0x8000_0004 {
            return String::new();
        }
        let mut bytes = Vec::with_capacity(48);
        for leaf in 0x8000_0002..=0x8000_0004u32 {
            let r = __cpuid(leaf);
            for v in [r.eax, r.ebx, r.ecx, r.edx] {
                bytes.extend_from_slice(&v.to_le_bytes());
            }
        }
        let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
        tidy_cpu(&String::from_utf8_lossy(&bytes[..end]))
    }
    #[cfg(not(target_arch = "x86_64"))]
    String::new()
}

fn tidy_cpu(brand: &str) -> String {
    let mut s = brand.replace("(R)", "").replace("(TM)", "").replace("(tm)", "");
    let mut words: Vec<&str> = s.split_whitespace().filter(|w| *w != "CPU").collect();
    if words.last() == Some(&"Processor") {
        words.pop();
        if words.last().is_some_and(|w| w.ends_with("-Core")) {
            words.pop();
        }
    }
    s = words.join(" ");
    s
}

/// The memory installed (what the system keeps for itself counted too), else
/// what the system can use.
fn ram() -> u64 {
    let mut kb = 0u64;
    // SAFETY: fills our number.
    if unsafe { GetPhysicallyInstalledSystemMemory(&mut kb) } != 0 && kb > 0 {
        return kb << 10;
    }
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    // SAFETY: fills our structure, its size given.
    if unsafe { GlobalMemoryStatusEx(&mut m) } != 0 { m.ullTotalPhys } else { 0 }
}

/// The performance counter for every adapter's own memory in use, opened once.
struct Counter {
    query: PDH_HQUERY,
    counter: PDH_HCOUNTER,
}

// SAFETY: the handles are used only under `COUNTER`'s lock.
unsafe impl Send for Counter {}

static COUNTER: Mutex<Option<Option<Counter>>> = Mutex::new(None);

/// Bytes of the adapter's own memory every process uses together, as Task
/// Manager counts it (`\GPU Adapter Memory(*)\Dedicated Usage`), for the
/// adapter by its LUID (high part, low part).
fn all_in_use((high, low): (u32, u32)) -> Option<u64> {
    let mut slot = COUNTER.lock().unwrap_or_else(|e| e.into_inner());
    let c = slot
        .get_or_insert_with(|| {
            let mut query: PDH_HQUERY = std::ptr::null_mut();
            let mut counter: PDH_HCOUNTER = std::ptr::null_mut();
            let path: Vec<u16> = "\\GPU Adapter Memory(*)\\Dedicated Usage\0".encode_utf16().collect();
            // SAFETY: opens a query and adds a counter, both filled by the calls.
            unsafe {
                if PdhOpenQueryW(std::ptr::null(), 0, &mut query) != 0 {
                    return None;
                }
                if PdhAddEnglishCounterW(query, path.as_ptr(), 0, &mut counter) != 0 {
                    return None;
                }
            }
            Some(Counter { query, counter })
        })
        .as_ref()?;
    let prefix = format!("luid_0x{high:08x}_0x{low:08x}");
    // SAFETY: the query and counter are live; the array is read in the size the call asks for.
    unsafe {
        if PdhCollectQueryData(c.query) != 0 {
            return None;
        }
        let (mut size, mut count) = (0u32, 0u32);
        if PdhGetFormattedCounterArrayW(c.counter, PDH_FMT_LARGE, &mut size, &mut count, std::ptr::null_mut())
            != PDH_MORE_DATA
        {
            return None;
        }
        let mut buf = vec![0u64; (size as usize).div_ceil(8)];
        let items = buf.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        if PdhGetFormattedCounterArrayW(c.counter, PDH_FMT_LARGE, &mut size, &mut count, items) != 0 {
            return None;
        }
        let mut sum = None;
        for i in 0..count as usize {
            let item = &*items.add(i);
            let mut n = 0;
            while *item.szName.add(n) != 0 {
                n += 1;
            }
            let name = String::from_utf16_lossy(std::slice::from_raw_parts(item.szName, n)).to_ascii_lowercase();
            if name.starts_with(&prefix) && item.FmtValue.CStatus == 0 {
                *sum.get_or_insert(0) += item.FmtValue.Anonymous.largeValue.max(0) as u64;
            }
        }
        sum
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn processor_names_lose_the_marks() {
        assert_eq!(tidy_cpu("Intel(R) Core(TM) i9-9900K CPU @ 3.60GHz"), "Intel Core i9-9900K @ 3.60GHz");
        assert_eq!(tidy_cpu("AMD Ryzen 7 5800X 8-Core Processor            "), "AMD Ryzen 7 5800X");
        assert_eq!(tidy_cpu("13th Gen Intel(R) Core(TM) i7-13700K"), "13th Gen Intel Core i7-13700K");
    }

    #[test]
    fn the_pc_has_memory() {
        assert!(ram() > 1 << 30);
    }
}
