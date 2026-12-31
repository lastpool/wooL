// Adapted from LMB v0.6.3 (GPL-3.0-or-later).
//! Built-in Ada MFG provider support. A provider can expose up to five
//! generated frames. The presenter's separate count limit still applies.
//!
//! Two places hold an RTX 40 to one frame, and one alone is not enough:
//!
//! - Streamline's DLSS-G plugin (`sl.dlss_g.dll`) reads once, as it starts
//!   inside `slSetD3DDevice`, the most the provider names for the card
//!   (`DLSSG.MultiFrameCountMax`: 1 before the RTX 50), refuses every higher
//!   count in `slDLSSGSetOptions` (result 38) and makes its swap chain with
//!   one buffer more than that. So the most is lifted before it starts
//!   ([`before_streamline_starts`]), never after: the frames of a higher count
//!   would then find no buffers. To [`crate::dlssfg::MOST_GENERATED`], which
//!   is what is offered, and no further, for each one costs a buffer.
//! - The provider (`nvngx_dlssg.dll`) checks the count again with each frame
//!   it makes (the gate). It is opened as soon as Streamline has loaded it,
//!   when no frame has been made, and looked at again on the first DLSS-G
//!   presents, for one that comes later.
//!
//! A count above one is offered only with the gate open ([`count_most`]).
//!
//! The adapter is checked by LUID and external unlockers are left alone. Auto
//! mode enables the built-in path on Ada. The existing loader also uses
//! WOOL_MFG_UNLOCKER for external DLL paths.
//!
//! One outside unlocker comes as a `winmm.dll` beside the program, and so do
//! mods that have nothing to do with it. What the file holds tells them apart
//! ([`Winmm`]): auto mode stays shut only beside one that names DLSS frame
//! generation or cannot be read; `WOOL_MFG_UNLOCKER=1` opens beside any.
//!
//! Require a unique gate, forward displacement in 0x10..=0x400, the expected
//! comparison, SEH entries and an executable read-only page. Only the loaded
//! provider image changes. Missing or rejected gates request 2x next frame.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};

/// NVIDIA GPU architecture class used for MFG unlocker policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arch {
    Blackwell,
    Ada,
    AmpereTuring,
    Other,
}

impl Arch {
    const fn to_u8(self) -> u8 {
        match self {
            Arch::Blackwell => 0,
            Arch::Ada => 1,
            Arch::AmpereTuring => 2,
            Arch::Other => 3,
        }
    }

    const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Arch::Blackwell),
            1 => Some(Arch::Ada),
            2 => Some(Arch::AmpereTuring),
            3 => Some(Arch::Other),
            _ => None,
        }
    }
}

const ARCH_UNSET: u8 = u8::MAX;
const IMAGE_DOS_SIGNATURE: u16 = 0x5A4D;
const IMAGE_NT_SIGNATURE: u32 = 0x0000_4550;
const IMAGE_FILE_MACHINE_AMD64: u16 = 0x8664;
const IMAGE_NT_OPTIONAL_HDR64_MAGIC: u16 = 0x020B;
const IMAGE_SCN_MEM_EXECUTE: u32 = 0x2000_0000;

/// 13-byte `ngx_mfg_gate` signature in `nvngx_dlssg.dll` (310.1+):
/// `test dl, dl; jz +disp32; mov esi, <3|5>`.
const GATE_SIG_HEAD: [u8; 2] = [0x84, 0xd2];
const GATE_ORIG_JCC: [u8; 2] = [0x0f, 0x84];
const GATE_PATCHED_JMP: [u8; 2] = [0xeb, 0x04];
const GATE_TARGET_CMP_R8D_1: [u8; 4] = [0x41, 0x83, 0xf8, 0x01];
const GATE_DISP32_MIN: i32 = 0x10;
const GATE_DISP32_MAX: i32 = 0x400;

const MFG_FAMILY_MAJOR: u16 = 310;

/// Streamline's DLSS-G plugin, and the name by which it asks the provider for
/// the most frames it makes to one of the title's.
const PLUGIN: &str = "sl.dlss_g.dll";
const MOST_NAME: &[u8] = b"DLSSG.MultiFrameCountMax\0";
/// What it makes of the answer (2.14.16): `mov edx, 5; cmp ecx, edx; cmovb edx,
/// ecx`, the smaller of its own most and the provider's.
const MOST_OF_BOTH: [u8; 10] = [0xba, 5, 0, 0, 0, 0x3b, 0xca, 0x0f, 0x42, 0xd1];
/// The same with the count offered for its own most, and without the last.
const MOST_LIFTED: [u8; 10] = [0xba, crate::dlssfg::MOST_GENERATED as u8, 0, 0, 0, 0x3b, 0xca, 0x0f, 0x1f, 0x00];
/// The name is asked for no further than this many bytes before it (51 in 2.14.16).
const MOST_NAME_BEFORE: usize = 0x80;

static ARCH: AtomicU8 = AtomicU8::new(ARCH_UNSET);
static EXTERNAL_LOADED: AtomicBool = AtomicBool::new(false);
/// What the `winmm.dll` of this run is, found once ([`winmm`]).
static WINMM: OnceLock<Winmm> = OnceLock::new();
/// The count stays shut for that `winmm.dll` and nothing else.
static HELD_BY_WINMM: AtomicBool = AtomicBool::new(false);
static GATE_PATCHED: AtomicBool = AtomicBool::new(false);
static GATE_MISSING: AtomicBool = AtomicBool::new(false);
static GATE_REJECTED: AtomicBool = AtomicBool::new(false);
static GATE_MAX_GENERATED: AtomicU32 = AtomicU32::new(5);
/// Streamline's own most was lifted before its plugin started.
static MOST_IS_LIFTED: AtomicBool = AtomicBool::new(false);
/// Why it was not, for the log and the figures.
static NOT_LIFTED: OnceLock<String> = OnceLock::new();

/// `WOOL_MFG_UNLOCKER` as asked: unset, empty, `auto` or an unknown value is `Auto`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Auto,
    On,
    Off,
}

pub(crate) fn parse_mode(value: Option<&str>) -> Mode {
    match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("1" | "true" | "on") => Mode::On,
        Some("0" | "false" | "off") => Mode::Off,
        _ => Mode::Auto,
    }
}

/// The `WOOL_MFG_UNLOCKER` mode of this process.
pub fn mode() -> Mode {
    static MODE: OnceLock<Mode> = OnceLock::new();
    *MODE.get_or_init(|| parse_mode(std::env::var("WOOL_MFG_UNLOCKER").ok().as_deref()))
}

/// The value as the path of an outside unlocker's DLL: a word for the mode is none.
pub(crate) fn outside_path(value: Option<std::ffi::OsString>) -> Option<std::ffi::OsString> {
    value.filter(|v| {
        let text = v.to_string_lossy();
        let text = text.trim();
        !text.is_empty() && !text.eq_ignore_ascii_case("auto") && parse_mode(Some(text)) == Mode::Auto
    })
}

/// `winmm_holds`: a `winmm.dll` is there that is taken for an unlocker ([`Winmm::holds`]).
pub(crate) fn enabled_for(mode: Mode, arch: Arch, winmm_holds: bool) -> bool {
    match mode {
        Mode::On => true,
        Mode::Off => false,
        Mode::Auto => arch == Arch::Ada && !winmm_holds,
    }
}

pub fn enabled() -> bool {
    let mode = mode();
    match mode {
        Mode::Auto => enabled_for(mode, arch(), WINMM.get().is_some_and(Winmm::holds)),
        _ => enabled_for(mode, Arch::Other, false),
    }
}

/// The `winmm.dll` this process has. Windows loads one that lies beside the
/// program in place of its own, so mods take the name, and so does the outside
/// unlocker: only what the file holds tells which it is.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Winmm {
    /// Windows' own, or none.
    Windows,
    /// Another, with no word of DLSS frame generation in it: a mod.
    Mod,
    /// Another that names DLSS frame generation: taken for an unlocker.
    Unlocker,
    /// Another that could not be read, and why: it may be an unlocker.
    Unread(String),
}

impl Winmm {
    /// Whether auto mode opens nothing beside it.
    fn holds(&self) -> bool {
        matches!(self, Winmm::Unlocker | Winmm::Unread(_))
    }

    /// The verdict in words, for the log and the report.
    fn text(&self) -> String {
        match self {
            Winmm::Windows => "Windows' own".to_owned(),
            Winmm::Mod => "a mod's, with neither dlssg nor nvngx in it".to_owned(),
            Winmm::Unlocker => "taken for an unlocker, for it has dlssg or nvngx in it".to_owned(),
            Winmm::Unread(why) => format!("taken for an unlocker, for it could not be read ({why})"),
        }
    }
}

/// An unlocker has to find NVIDIA's provider (`nvngx_dlssg.dll`) by name. Not
/// `ngx` alone: those three letters stand by chance in one of 40 innocent files.
const UNLOCKER_WORDS: [&[u8]; 2] = [b"dlssg", b"nvngx"];

/// Whether one of [`UNLOCKER_WORDS`] stands in `file`, in any case of its
/// letters, as ASCII or as UTF-16.
fn names_frame_generation(file: &[u8]) -> bool {
    let has = |word: &[u8]| file.windows(word.len()).any(|at| at.eq_ignore_ascii_case(word));
    UNLOCKER_WORDS.iter().any(|word| {
        let wide: Vec<u8> = word.iter().flat_map(|&letter| [letter, 0]).collect();
        has(word) || has(&wide)
    })
}

/// What the loaded `winmm.dll` of `path` is (`None`: the host would not say
/// its path). `root`: Windows' folder. `read` gives a file's bytes.
fn judged(
    path: Option<&str>,
    root: Option<&str>,
    read: impl FnOnce(&str) -> std::io::Result<Vec<u8>>,
) -> Winmm {
    let Some(path) = path else {
        return Winmm::Unread("its path is not known".to_owned());
    };
    if root.is_some_and(|root| path.eq_ignore_ascii_case(&format!(r"{root}\System32\winmm.dll"))) {
        return Winmm::Windows;
    }
    match read(path) {
        Ok(file) if names_frame_generation(&file) => Winmm::Unlocker,
        Ok(_) => Winmm::Mod,
        Err(error) => Winmm::Unread(error.to_string()),
    }
}

/// The `winmm.dll` of this run. Looked at once, when the count is first to be
/// opened: the mods that take the name are loaded before the card is asked for
/// anything, and one verdict holds for the start and for every present.
fn winmm() -> &'static Winmm {
    WINMM.get_or_init(|| {
        let Some(module) = loaded("winmm.dll") else {
            return Winmm::Windows;
        };
        let path = path_of(module);
        let root = std::env::var("SystemRoot").ok();
        let found = judged(path.as_deref(), root.as_deref(), |path| std::fs::read(path));
        let (file, verdict) = (path.as_deref().unwrap_or("winmm.dll"), found.text());
        if found.holds() {
            tracing::warn!(%file, %verdict, "MFG Unlocker: the winmm.dll of this run");
        } else {
            tracing::info!(%file, %verdict, "MFG Unlocker: the winmm.dll of this run");
        }
        found
    })
}

/// Whether an RTX 40 is left at 2x for the `winmm.dll` of this run and nothing else.
pub(crate) fn held_by_winmm() -> bool {
    HELD_BY_WINMM.load(Ordering::Acquire)
}

/// Records whether an external `mfg\winmm.dll` / `MFGUnlocker.dll` was loaded.
pub fn set_external_loaded(loaded: bool) {
    EXTERNAL_LOADED.store(loaded, Ordering::Release);
}

/// Whether an external `mfg\winmm.dll` / `MFGUnlocker.dll` is loaded.
pub fn external_loaded() -> bool {
    EXTERNAL_LOADED.load(Ordering::Acquire)
}

/// Whether the Ada `ngx_mfg_gate` in a loaded `nvngx_dlssg*.dll` has been patched.
pub fn gate_patched() -> bool {
    GATE_PATCHED.load(Ordering::Acquire)
}

pub(crate) fn classify_adapter_description(description: &str) -> Arch {
    let upper = description.to_ascii_uppercase();
    let has_ada = upper
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|w| w == "ADA");
    if has_ada || upper.contains("L40") || (upper.contains("RTX 40") && !upper.contains("QUADRO")) {
        Arch::Ada
    } else if (upper.contains("RTX 50") && !upper.contains("QUADRO")) || upper.contains("BLACKWELL")
    {
        Arch::Blackwell
    } else if upper.contains("RTX 30")
        || upper.contains("RTX 20")
        || upper.contains("RTX A")
        || upper.contains("QUADRO RTX")
        || upper.contains("TITAN RTX")
    {
        Arch::AmpereTuring
    } else {
        Arch::Other
    }
}

fn arch_from_desc(
    desc: &windows::Win32::Graphics::Dxgi::DXGI_ADAPTER_DESC1,
    skip_flags: u32,
) -> Option<Arch> {
    if (desc.Flags & skip_flags) != 0 || desc.VendorId != 0x10DE {
        return None;
    }
    let len = desc
        .Description
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(desc.Description.len());
    let name = String::from_utf16_lossy(&desc.Description[..len]);
    Some(classify_adapter_description(&name))
}

fn detect_arch_dxgi() -> Arch {
    use windows::Win32::Graphics::Dxgi::{
        CreateDXGIFactory1, CreateDXGIFactory2, DXGI_ADAPTER_FLAG_REMOTE,
        DXGI_ADAPTER_FLAG_SOFTWARE, DXGI_CREATE_FACTORY_FLAGS,
        DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE, IDXGIAdapter1, IDXGIFactory1, IDXGIFactory6,
    };

    let skip_flags = (DXGI_ADAPTER_FLAG_SOFTWARE.0 | DXGI_ADAPTER_FLAG_REMOTE.0) as u32;
    let mut fallback: Option<Arch> = None;

    // SAFETY: standard DXGI factory creation and high-performance GPU enumeration.
    if let Ok(factory6) =
        unsafe { CreateDXGIFactory2::<IDXGIFactory6>(DXGI_CREATE_FACTORY_FLAGS(0)) }
    {
        for index in 0..32 {
            // SAFETY: enumerating adapter indices sequentially on a live factory.
            let Ok(adapter) = (unsafe {
                factory6.EnumAdapterByGpuPreference::<IDXGIAdapter1>(
                    index,
                    DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE,
                )
            }) else {
                break;
            };
            // SAFETY: querying the adapter descriptor on a live adapter.
            let Ok(desc) = (unsafe { adapter.GetDesc1() }) else {
                continue;
            };
            if let Some(detected) = arch_from_desc(&desc, skip_flags) {
                if detected != Arch::Other {
                    return detected;
                }
                fallback.get_or_insert(detected);
            }
        }
        if let Some(arch) = fallback {
            return arch;
        }
    }

    // SAFETY: standard DXGI factory creation and adapter enumeration.
    let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else {
        return Arch::Other;
    };
    for index in 0..32 {
        // SAFETY: enumerating adapter indices sequentially on a live factory.
        let Ok(adapter) = (unsafe { factory.EnumAdapters1(index) }) else {
            break;
        };
        // SAFETY: querying the adapter descriptor on a live adapter.
        let Ok(desc) = (unsafe { adapter.GetDesc1() }) else {
            continue;
        };
        if let Some(detected) = arch_from_desc(&desc, skip_flags) {
            if detected != Arch::Other {
                return detected;
            }
            fallback.get_or_insert(detected);
        }
    }
    fallback.unwrap_or(Arch::Other)
}

/// Records the host D3D12 device adapter's architecture, overriding earlier DXGI enumeration.
pub fn set_device_adapter(luid: windows::Win32::Foundation::LUID) {
    use windows::Win32::Graphics::Dxgi::{
        CreateDXGIFactory1, CreateDXGIFactory2, DXGI_CREATE_FACTORY_FLAGS, IDXGIAdapter1,
        IDXGIFactory1, IDXGIFactory4,
    };

    // SAFETY: looking up the DXGI adapter matching `luid`.
    let adapter = unsafe {
        CreateDXGIFactory2::<IDXGIFactory4>(DXGI_CREATE_FACTORY_FLAGS(0))
            .and_then(|factory| factory.EnumAdapterByLuid::<IDXGIAdapter1>(luid))
            .ok()
    }
    .or_else(|| {
        // SAFETY: fallback enumeration over DXGI adapters comparing LUID.
        let factory = unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }.ok()?;
        for index in 0..32 {
            let Ok(adapter) = (unsafe { factory.EnumAdapters1(index) }) else {
                break;
            };
            if let Ok(desc) = unsafe { adapter.GetDesc1() }
                && desc.AdapterLuid.LowPart == luid.LowPart
                && desc.AdapterLuid.HighPart == luid.HighPart
            {
                return Some(adapter);
            }
        }
        None
    });

    // A failed LUID lookup must not fall back to a different GPU in
    // the machine for a live provider patch.
    let Some(adapter) = adapter else {
        ARCH.store(Arch::Other.to_u8(), Ordering::Release);
        return;
    };
    // SAFETY: querying the adapter descriptor on a live adapter.
    let Ok(desc) = (unsafe { adapter.GetDesc1() }) else {
        ARCH.store(Arch::Other.to_u8(), Ordering::Release);
        return;
    };
    let detected = if desc.VendorId == 0x10DE {
        let len = desc
            .Description
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(desc.Description.len());
        let name = String::from_utf16_lossy(&desc.Description[..len]);
        classify_adapter_description(&name)
    } else {
        Arch::Other
    };
    ARCH.store(detected.to_u8(), Ordering::Release);
}

/// Detected NVIDIA GPU architecture, cached in an overridable atomic via DXGI enumeration.
pub fn arch() -> Arch {
    if let Some(cached) = Arch::from_u8(ARCH.load(Ordering::Acquire)) {
        return cached;
    }
    let detected = detect_arch_dxgi();
    let _ = ARCH.compare_exchange(
        ARCH_UNSET,
        detected.to_u8(),
        Ordering::AcqRel,
        Ordering::Acquire,
    );
    Arch::from_u8(ARCH.load(Ordering::Acquire)).unwrap_or(detected)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ExecSection {
    rva: u32,
    size: u32,
}

#[derive(Debug, PartialEq, Eq)]
struct PeLayout {
    size_of_image: u32,
    exec_sections: Vec<ExecSection>,
    resources: Option<ExecSection>,
}

fn read_u16_le(bytes: &[u8], off: usize) -> Option<u16> {
    let slice = bytes.get(off..off.checked_add(2)?)?;
    Some(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32_le(bytes: &[u8], off: usize) -> Option<u32> {
    let slice = bytes.get(off..off.checked_add(4)?)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_i32_le(bytes: &[u8], off: usize) -> Option<i32> {
    let slice = bytes.get(off..off.checked_add(4)?)?;
    Some(i32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn parse_pe_layout(headers: &[u8]) -> Option<PeLayout> {
    if read_u16_le(headers, 0)? != IMAGE_DOS_SIGNATURE {
        return None;
    }
    let e_lfanew = read_i32_le(headers, 0x3C)?;
    if !(0x40..=0x10_000).contains(&e_lfanew) {
        return None;
    }
    let nt = e_lfanew as usize;
    if read_u32_le(headers, nt)? != IMAGE_NT_SIGNATURE {
        return None;
    }
    let file_header = nt.checked_add(4)?;
    if read_u16_le(headers, file_header)? != IMAGE_FILE_MACHINE_AMD64 {
        return None;
    }
    let num_sections = usize::from(read_u16_le(headers, file_header + 2)?);
    let opt_size = usize::from(read_u16_le(headers, file_header + 16)?);
    if opt_size < 112 {
        return None;
    }
    let opt_header = file_header.checked_add(20)?;
    if read_u16_le(headers, opt_header)? != IMAGE_NT_OPTIONAL_HDR64_MAGIC {
        return None;
    }
    let size_of_image = read_u32_le(headers, opt_header + 56)?;
    let sec_table = opt_header.checked_add(opt_size)?;
    let table_bytes = num_sections.checked_mul(40)?;
    let _ = headers.get(sec_table..sec_table.checked_add(table_bytes)?)?;

    let mut exec_sections = Vec::new();
    for idx in 0..num_sections {
        let sec = sec_table + idx * 40;
        let virtual_size = read_u32_le(headers, sec + 8)?;
        let virtual_address = read_u32_le(headers, sec + 12)?;
        let raw_size = read_u32_le(headers, sec + 16)?;
        let characteristics = read_u32_le(headers, sec + 36)?;
        if (characteristics & IMAGE_SCN_MEM_EXECUTE) == 0 {
            continue;
        }
        let span = if virtual_size != 0 {
            virtual_size
        } else {
            raw_size
        };
        if virtual_address < size_of_image && span > 0 {
            exec_sections.push(ExecSection {
                rva: virtual_address,
                size: span.min(size_of_image - virtual_address),
            });
        }
    }
    Some(PeLayout {
        size_of_image,
        exec_sections,
        resources: resource_directory(headers, opt_header, opt_size, size_of_image),
    })
}

fn resource_directory(
    headers: &[u8],
    opt_header: usize,
    opt_size: usize,
    size_of_image: u32,
) -> Option<ExecSection> {
    const DIRECTORY_COUNT: usize = 108;
    const RESOURCE_ENTRY: usize = 112 + 2 * 8;
    if opt_size < RESOURCE_ENTRY + 8 || read_u32_le(headers, opt_header + DIRECTORY_COUNT)? < 3 {
        return None;
    }
    let rva = read_u32_le(headers, opt_header + RESOURCE_ENTRY)?;
    let size = read_u32_le(headers, opt_header + RESOURCE_ENTRY + 4)?;
    (rva != 0 && size != 0 && rva < size_of_image).then(|| ExecSection {
        rva,
        size: size.min(size_of_image - rva),
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum GateKind {
    Unpatched,
    AlreadyPatched,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct GateCandidate {
    rva: u32,
    patch_rva: u32,
    disp32: i32,
    target_rva: u32,
    kind: GateKind,
    max_gen: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum GateScanResult {
    Found(GateCandidate),
    NotFound,
    Ambiguous(usize),
    Invalid(&'static str),
}

struct ExecSlice<'a> {
    rva: u32,
    bytes: &'a [u8],
}

fn match_gate_window(win: &[u8]) -> Option<(GateKind, i32, u32)> {
    if win.len() < 13 || win[0..2] != GATE_SIG_HEAD {
        return None;
    }
    let kind = if win[2..4] == GATE_ORIG_JCC {
        GateKind::Unpatched
    } else if win[2..4] == GATE_PATCHED_JMP {
        GateKind::AlreadyPatched
    } else {
        return None;
    };
    let disp32 = i32::from_le_bytes([win[4], win[5], win[6], win[7]]);
    if !(GATE_DISP32_MIN..=GATE_DISP32_MAX).contains(&disp32) {
        return None;
    }
    if win[8] != 0xbe || !matches!(win[9], 3 | 5) || win[10..13] != [0x00, 0x00, 0x00] {
        return None;
    }
    Some((kind, disp32, u32::from(win[9])))
}

fn scan_and_validate_gate(
    sections: &[ExecSlice<'_>],
    size_of_image: u32,
    read_target_4: impl Fn(u32) -> Option<[u8; 4]>,
    verify_seh: impl Fn(u32, u32) -> bool,
) -> GateScanResult {
    let mut matches: Vec<(u32, GateKind, i32, u32)> = Vec::new();
    for sec in sections {
        for (offset, win) in sec.bytes.windows(13).enumerate() {
            if let Some((kind, disp32, max_gen)) = match_gate_window(win) {
                let Some(rva) = u32::try_from(offset)
                    .ok()
                    .and_then(|o| sec.rva.checked_add(o))
                else {
                    continue;
                };
                matches.push((rva, kind, disp32, max_gen));
            }
        }
    }
    if matches.is_empty() {
        return GateScanResult::NotFound;
    }
    if matches.len() != 1 {
        return GateScanResult::Ambiguous(matches.len());
    }

    let (rva, kind, disp32, max_gen) = matches[0];
    let Some(patch_rva) = rva.checked_add(2) else {
        return GateScanResult::Invalid("patch RVA overflow");
    };
    let target = i64::from(rva) + 8 + i64::from(disp32);
    if target < 0 || target + 4 > i64::from(size_of_image) {
        return GateScanResult::Invalid("gate branch target is outside module bounds");
    }
    let target_rva = target as u32;
    if read_target_4(target_rva) != Some(GATE_TARGET_CMP_R8D_1) {
        return GateScanResult::Invalid("gate branch target does not start with cmp r8d, 1");
    }
    let Some(seh_end_rva) = target_rva.checked_add(3) else {
        return GateScanResult::Invalid("SEH target RVA overflow");
    };
    if !verify_seh(rva, seh_end_rva) {
        return GateScanResult::Invalid(
            "gate site and branch target do not share valid SEH entries in this image",
        );
    }
    GateScanResult::Found(GateCandidate {
        rva,
        patch_rva,
        disp32,
        target_rva,
        kind,
        max_gen,
    })
}

fn is_readable_protect(protect: u32) -> bool {
    use windows_sys::Win32::System::Memory::{
        PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE, PAGE_EXECUTE_WRITECOPY, PAGE_GUARD,
        PAGE_NOCACHE, PAGE_READONLY, PAGE_READWRITE, PAGE_WRITECOMBINE, PAGE_WRITECOPY,
    };

    if (protect & (PAGE_GUARD | PAGE_NOCACHE | PAGE_WRITECOMBINE)) != 0 {
        return false;
    }
    matches!(
        protect & 0xFF,
        PAGE_READONLY
            | PAGE_READWRITE
            | PAGE_WRITECOPY
            | PAGE_EXECUTE_READ
            | PAGE_EXECUTE_READWRITE
            | PAGE_EXECUTE_WRITECOPY
    )
}

fn range_is_readable(start: *const u8, len: usize) -> bool {
    use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEMORY_BASIC_INFORMATION, VirtualQuery};

    if len == 0 {
        return true;
    }
    let mut cursor = start as usize;
    let Some(end) = cursor.checked_add(len) else {
        return false;
    };
    while cursor < end {
        let mut mbi = MEMORY_BASIC_INFORMATION::default();
        // SAFETY: `mbi` is valid stack storage for `VirtualQuery`.
        let queried = unsafe { VirtualQuery(cursor as *const _, &mut mbi, size_of_val(&mbi)) };
        if queried == 0 || mbi.State != MEM_COMMIT || !is_readable_protect(mbi.Protect) {
            return false;
        }
        let region_end = (mbi.BaseAddress as usize).saturating_add(mbi.RegionSize);
        if region_end <= cursor {
            return false;
        }
        cursor = region_end;
    }
    true
}

#[derive(Debug, PartialEq, Eq)]
enum PatchOutcome {
    Patched { rva: u32, max_gen: u32 },
    AlreadyPatched { max_gen: u32 },
    GateMissing,
    Rejected(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ProviderVerdict {
    Unlocked { max_gen: u32 },
    PreMultiFrame,
    GateMissing,
    Rejected,
}

impl ProviderVerdict {
    fn of(outcome: &PatchOutcome, version: Option<[u16; 4]>) -> Self {
        match (outcome, version) {
            (
                PatchOutcome::Patched { max_gen, .. } | PatchOutcome::AlreadyPatched { max_gen },
                _,
            ) => ProviderVerdict::Unlocked { max_gen: *max_gen },
            (PatchOutcome::GateMissing, Some([major, ..])) if major < MFG_FAMILY_MAJOR => {
                ProviderVerdict::PreMultiFrame
            }
            (PatchOutcome::GateMissing, _) => ProviderVerdict::GateMissing,
            (PatchOutcome::Rejected(_), _) => ProviderVerdict::Rejected,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct GateSummary {
    patched: bool,
    missing: bool,
    rejected: bool,
    max_gen: u32,
}

fn summarize_providers(providers: &[(Option<[u16; 4]>, ProviderVerdict)]) -> Option<GateSummary> {
    let newest = providers.iter().filter_map(|(version, _)| *version).max();
    let verdicts: Vec<ProviderVerdict> = providers
        .iter()
        .filter(|(version, _)| version.is_none() || *version == newest)
        .map(|(_, verdict)| *verdict)
        .collect();
    if verdicts.is_empty() {
        return None;
    }
    let unlocked_max = verdicts
        .iter()
        .filter_map(|v| match v {
            ProviderVerdict::Unlocked { max_gen } => Some(*max_gen),
            _ => None,
        })
        .min();
    let rejected = verdicts.contains(&ProviderVerdict::Rejected);
    let modern_missing = verdicts.contains(&ProviderVerdict::GateMissing);
    let missing = modern_missing
        || (unlocked_max.is_none() && verdicts.contains(&ProviderVerdict::PreMultiFrame));
    let patched = unlocked_max.is_some() && !rejected && !modern_missing;
    Some(GateSummary {
        patched,
        missing,
        rejected,
        max_gen: unlocked_max.unwrap_or(1).clamp(1, 5),
    })
}

pub(crate) fn file_version(file: &[u8]) -> Option<[u16; 4]> {
    // The signature, then the structure's version where the whole is sought.
    let start = [0xFEEF_04BD_u32.to_le_bytes(), 0x0001_0000_u32.to_le_bytes()].concat();
    let at = file.windows(start.len()).position(|w| w == start)?;
    let u32_at = |at: usize| Some(u32::from_le_bytes(file.get(at..at + 4)?.try_into().ok()?));
    let (most, least) = (u32_at(at + 8)?, u32_at(at + 12)?);
    Some([
        (most >> 16) as u16,
        most as u16,
        (least >> 16) as u16,
        least as u16,
    ])
}

fn module_version(base: *const u8, layout: &PeLayout) -> Option<[u16; 4]> {
    let resources = layout.resources?;
    let ptr = unsafe { base.add(resources.rva as usize) };
    if !range_is_readable(ptr, resources.size as usize) {
        return None;
    }
    let bytes = unsafe { std::slice::from_raw_parts(ptr, resources.size as usize) };
    file_version(bytes)
}

fn loaded_layout(base: *const u8) -> Result<PeLayout, &'static str> {
    use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEMORY_BASIC_INFORMATION, VirtualQuery};

    if base.is_null() {
        return Err("null module handle");
    }

    let mut hdr_mbi = MEMORY_BASIC_INFORMATION::default();
    // SAFETY: `hdr_mbi` is valid stack storage for `VirtualQuery`.
    if unsafe { VirtualQuery(base.cast(), &mut hdr_mbi, size_of_val(&hdr_mbi)) } == 0
        || hdr_mbi.State != MEM_COMMIT
        || !is_readable_protect(hdr_mbi.Protect)
    {
        return Err("module header is not readable");
    }
    let hdr_avail = (hdr_mbi.BaseAddress as usize)
        .saturating_add(hdr_mbi.RegionSize)
        .saturating_sub(base as usize)
        .min(0x10_000);
    if hdr_avail < 0x100 {
        return Err("module header region too small");
    }
    // SAFETY: `VirtualQuery` confirmed `hdr_avail` committed readable bytes starting at `base`.
    let header_bytes = unsafe { std::slice::from_raw_parts(base, hdr_avail) };
    parse_pe_layout(header_bytes).ok_or("invalid PE64 header")
}

fn loaded_module_version(module: windows_sys::Win32::Foundation::HMODULE) -> Option<[u16; 4]> {
    let base = module as *const u8;
    loaded_layout(base)
        .ok()
        .and_then(|layout| module_version(base, &layout))
}

/// The executable sections of a loaded image, `None` where not all of them can be read.
fn executable(base: *const u8, layout: &PeLayout) -> Option<Vec<ExecSlice<'static>>> {
    layout
        .exec_sections
        .iter()
        .map(|sec| {
            // SAFETY: `sec.rva` is bounded by `size_of_image`, and `range_is_readable` checks pages before slicing.
            let ptr = unsafe { base.add(sec.rva as usize) };
            range_is_readable(ptr, sec.size as usize).then(|| ExecSlice {
                rva: sec.rva,
                // SAFETY: `range_is_readable` confirmed every page of it is committed and readable.
                bytes: unsafe { std::slice::from_raw_parts(ptr, sec.size as usize) },
            })
        })
        .collect()
}

/// Where the plugin takes the smaller of its most and the provider's
/// ([`MOST_OF_BOTH`]): the one such place that has just asked for it by name.
/// `named`: whether [`MOST_NAME`] stands at an address of the image.
fn find_most(sections: &[ExecSlice<'_>], named: impl Fn(u32) -> bool) -> Result<u32, &'static str> {
    let mut found = None;
    for sec in sections {
        for (at, window) in sec.bytes.windows(MOST_OF_BOTH.len()).enumerate() {
            if *window != MOST_OF_BOTH {
                continue;
            }
            let from = at.saturating_sub(MOST_NAME_BEFORE);
            // `lea rdx, [rip + disp32]`: the name, as the second argument.
            let asked = sec.bytes[from..at].windows(7).enumerate().any(|(i, lea)| {
                lea[..3] == [0x48, 0x8d, 0x15] && {
                    let next = i64::from(sec.rva) + (from + i + 7) as i64;
                    let disp = i32::from_le_bytes([lea[3], lea[4], lea[5], lea[6]]);
                    u32::try_from(next + i64::from(disp)).is_ok_and(&named)
                }
            });
            if asked && found.replace(sec.rva + at as u32).is_some() {
                return Err("the provider's most is taken in more than one place");
            }
        }
    }
    found.ok_or("the place that takes the provider's most was not found (another version of Streamline?)")
}

/// Lifts the most of Streamline's plugin, loaded and not yet started.
fn lift_most() -> Result<(), &'static str> {
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE_READ, VirtualQuery,
    };

    // (Streamline keeps its plugins loaded until it is shut down.)
    let module = loaded(PLUGIN).ok_or("sl.dlss_g.dll is not loaded")?;
    let base = module as *const u8;
    let layout = loaded_layout(base)?;
    let sections = executable(base, &layout).ok_or("the plugin's code cannot be read")?;
    let named = |rva: u32| {
        let len = MOST_NAME.len();
        (rva as usize).checked_add(len).is_some_and(|end| end <= layout.size_of_image as usize) && {
            // SAFETY: inside the image, and read only where its pages can be.
            let at = unsafe { base.add(rva as usize) };
            // SAFETY: as above.
            range_is_readable(at, len) && unsafe { std::slice::from_raw_parts(at, len) } == MOST_NAME
        }
    };
    let rva = find_most(&sections, named)?;
    drop(sections);
    // SAFETY: inside a section of the image that was just read.
    let at = unsafe { base.add(rva as usize) }.cast_mut();
    let len = MOST_OF_BOTH.len();
    let mut page = MEMORY_BASIC_INFORMATION::default();
    // SAFETY: `page` is valid storage for the query.
    if unsafe { VirtualQuery(at.cast(), &mut page, size_of_val(&page)) } == 0
        || page.State != MEM_COMMIT
        || page.Protect != PAGE_EXECUTE_READ
        || page.AllocationBase != module.cast()
        || (page.BaseAddress as usize).saturating_add(page.RegionSize) - (at as usize) < len
    {
        return Err("the plugin's code is not mapped as expected");
    }
    // SAFETY: `len` committed bytes of the plugin's code, of one protection. No thread runs them:
    // they belong to the plugin's start, which `slSetD3DDevice` makes on this thread after this call.
    unsafe { write_lifted(at) }
}

/// Puts [`MOST_LIFTED`] in the place of [`MOST_OF_BOTH`] at `at`. The bytes
/// are read again once they can be written, right before they are: another
/// library that works on this file may have changed them since they were found.
///
/// # Safety
/// `at` has ten committed bytes of a loaded image's code, all of one
/// protection, which no thread runs.
unsafe fn write_lifted(at: *mut u8) -> Result<(), &'static str> {
    use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
    use windows_sys::Win32::System::Memory::{PAGE_EXECUTE_READ, PAGE_EXECUTE_WRITECOPY, VirtualProtect};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    let len = MOST_LIFTED.len();
    let mut before = 0u32;
    // SAFETY: the caller's bytes.
    if unsafe { VirtualProtect(at.cast(), len, PAGE_EXECUTE_WRITECOPY, &mut before) } == 0 {
        return Err("the plugin's code could not be made writable");
    }
    // SAFETY: the bytes can be read and written now.
    let (written, flushed) = unsafe {
        let now = at.cast::<[u8; MOST_OF_BOTH.len()]>().read_volatile();
        if before == PAGE_EXECUTE_READ && now == MOST_OF_BOTH {
            std::ptr::copy_nonoverlapping(MOST_LIFTED.as_ptr(), at, len);
            (true, FlushInstructionCache(GetCurrentProcess(), at.cast(), len) != 0)
        } else {
            (false, true)
        }
    };
    let mut ours = 0u32;
    // SAFETY: the protection the same bytes had.
    let restored = unsafe { VirtualProtect(at.cast(), len, before, &mut ours) } != 0;
    // (Once written the count is lifted either way: what is offered must know it.)
    if !flushed || !restored {
        tracing::warn!(written, flushed, restored, "MFG Unlocker: not everything of Streamline's code was put back as it was");
    }
    if written { Ok(()) } else { Err("the plugin's code was changed by another before it could be written") }
}

/// What leaves the count of a card shut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shut {
    /// The card is no RTX 40, or `WOOL_MFG_UNLOCKER=0`, or something asked for
    /// by name does the same or crashes beside it.
    Settings,
    /// The `winmm.dll` of this run alone ([`Winmm::holds`]).
    Winmm,
}

/// `beside`: an unlocker's own DLL is loaded, or the INT8 package is asked for.
fn shut(mode: Mode, arch: Arch, beside: bool, winmm_holds: bool) -> Option<Shut> {
    if beside || arch != Arch::Ada || !enabled_for(mode, arch, false) {
        return Some(Shut::Settings);
    }
    (!enabled_for(mode, arch, winmm_holds)).then_some(Shut::Winmm)
}

/// What leaves the count of the card with the device's `luid` shut; `None`
/// where it is opened here.
fn shut_here(luid: windows::Win32::Foundation::LUID) -> Option<Shut> {
    set_device_adapter(luid);
    set_external_loaded(crate::streamline::mfg_unlocker_resident() || loaded("MFGUnlocker.dll").is_some());
    let int8 = std::env::var("WOOL_DLSS_INT8").is_ok_and(|v| !matches!(v.trim(), "" | "0" | "off"));
    let shut = shut(mode(), arch(), int8 || external_loaded(), winmm().holds());
    HELD_BY_WINMM.store(shut == Some(Shut::Winmm), Ordering::Release);
    shut
}

/// Between `slInit`, which loads Streamline's plugins, and `slSetD3DDevice`,
/// which starts them: lifts the most DLSS-G's keeps for the run. True where
/// the provider's gate is to be opened after it ([`try_unlock_loaded_providers`]).
pub(crate) fn before_streamline_starts(luid: windows::Win32::Foundation::LUID) -> bool {
    if let Some(shut) = shut_here(luid) {
        let _ = NOT_LIFTED.set(match shut {
            Shut::Settings => "not opened by the layer on this card or with these settings".to_owned(),
            Shut::Winmm => format!("not opened beside the winmm.dll of this run, {}", winmm().text()),
        });
        return false;
    }
    if crate::streamline::holds_to_its_most() {
        let _ = NOT_LIFTED.set("held by WOOL_MFG_STREAMLINE_MOST=1".to_owned());
        tracing::info!("MFG Unlocker: Streamline's own most stays (WOOL_MFG_STREAMLINE_MOST=1); 2x on this card");
        return false;
    }
    match lift_most() {
        Ok(()) => {
            MOST_IS_LIFTED.store(true, Ordering::Release);
            tracing::info!(
                most_generated = crate::dlssfg::MOST_GENERATED,
                "MFG Unlocker: Streamline's own most lifted before its DLSS-G plugin starts"
            );
        }
        Err(why) => {
            let _ = NOT_LIFTED.set(why.to_owned());
            tracing::warn!(why, "MFG Unlocker: Streamline's own most stays; it will refuse 3x and 4x");
        }
    }
    true
}

/// How the two places stand, as [`count_most`] goes by them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Opened {
    /// Streamline's own most is lifted, and says nothing of the card any more.
    pub lifted: bool,
    /// The provider's gate is open, up to `most` frames.
    pub gate: bool,
    pub most: u32,
}

pub(crate) fn opened() -> Opened {
    Opened {
        lifted: MOST_IS_LIFTED.load(Ordering::Acquire),
        gate: gate_patched() && !crate::streamline::holds_to_its_most(),
        most: effective_max_generated(1),
    }
}

/// Has the two places stand as a test needs them, for the whole process.
#[cfg(test)]
pub(crate) fn stand_for_a_test(lifted: bool, gate: bool) {
    ARCH.store(Arch::Ada.to_u8(), Ordering::Release);
    MOST_IS_LIFTED.store(lifted, Ordering::Release);
    GATE_PATCHED.store(gate, Ordering::Release);
}

/// The most frames to offer where Streamline has said `said`. With the gate
/// open what it lets through, whatever Streamline says (as with an outside
/// unlocker): a count it refuses all the same is stepped down from. With
/// Streamline's most lifted and the gate shut one: Streamline would take more,
/// and the provider would make none.
pub(crate) const fn count_most(said: u32, opened: Opened) -> u32 {
    match opened {
        Opened { gate: true, most, .. } => most,
        Opened { lifted: true, .. } => 1,
        _ => said,
    }
}

/// How the count stands on this card, for the report.
pub(crate) fn standing() -> String {
    let gate = if gate_patched() {
        "open"
    } else if GATE_REJECTED.load(Ordering::Acquire) {
        "not as expected, left shut"
    } else if GATE_MISSING.load(Ordering::Acquire) {
        "not found"
    } else {
        "not opened"
    };
    let most = if MOST_IS_LIFTED.load(Ordering::Acquire) {
        "lifted"
    } else {
        NOT_LIFTED.get().map_or("not looked at", String::as_str)
    };
    format!("{:?}; Streamline's most: {most}; the provider's gate: {gate}", arch())
}

fn inspect_and_patch_module(module: windows_sys::Win32::Foundation::HMODULE) -> PatchOutcome {
    use std::sync::atomic::AtomicU16;
    use windows_sys::Win32::System::Diagnostics::Debug::{
        FlushInstructionCache, RtlLookupFunctionEntry,
    };
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE,
        PAGE_EXECUTE_WRITECOPY, PAGE_GUARD, VirtualProtect, VirtualQuery,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    let base = module as *const u8;
    let layout = match loaded_layout(base) {
        Ok(layout) => layout,
        Err(why) => return PatchOutcome::Rejected(why),
    };

    let Some(sections) = executable(base, &layout) else {
        return PatchOutcome::Rejected("cannot verify unique gate across all executable sections");
    };

    let scan = scan_and_validate_gate(
        &sections,
        layout.size_of_image,
        |target_rva| {
            let end = target_rva.checked_add(4)?;
            if end > layout.size_of_image {
                return None;
            }
            // SAFETY: `target_rva + 4 <= size_of_image`, guarded by `range_is_readable`.
            let ptr = unsafe { base.add(target_rva as usize) };
            if !range_is_readable(ptr, 4) {
                return None;
            }
            // SAFETY: 4 readable bytes verified by `range_is_readable`.
            Some(unsafe { ptr.cast::<[u8; 4]>().read_unaligned() })
        },
        |rva, seh_end_rva| {
            let base_u64 = base as u64;
            let mut img_a = 0u64;
            let mut img_b = 0u64;
            // SAFETY: querying SEH unwind metadata for addresses within the loaded module.
            let fn_a = unsafe {
                RtlLookupFunctionEntry(base_u64 + u64::from(rva), &mut img_a, std::ptr::null_mut())
            };
            // SAFETY: querying SEH unwind metadata for addresses within the loaded module.
            let fn_b = unsafe {
                RtlLookupFunctionEntry(
                    base_u64 + u64::from(seh_end_rva),
                    &mut img_b,
                    std::ptr::null_mut(),
                )
            };
            !fn_a.is_null() && !fn_b.is_null() && img_a == base_u64 && img_b == base_u64
        },
    );

    let cand = match scan {
        GateScanResult::Found(cand) => cand,
        GateScanResult::NotFound => return PatchOutcome::GateMissing,
        GateScanResult::Ambiguous(_) => {
            return PatchOutcome::Rejected("multiple gate signature matches");
        }
        GateScanResult::Invalid(why) => return PatchOutcome::Rejected(why),
    };

    // SAFETY: `cand.patch_rva` lies inside a validated executable section of `module`.
    let patch_ptr = unsafe { base.add(cand.patch_rva as usize) };

    let mut mbi = MEMORY_BASIC_INFORMATION::default();
    // SAFETY: `mbi` is valid stack storage for `VirtualQuery`.
    if unsafe { VirtualQuery(patch_ptr.cast(), &mut mbi, size_of_val(&mbi)) } == 0
        || mbi.State != MEM_COMMIT
    {
        return PatchOutcome::Rejected("patch page is not committed");
    }
    let remaining = (mbi.BaseAddress as usize)
        .saturating_add(mbi.RegionSize)
        .saturating_sub(patch_ptr as usize);
    if remaining < 2 {
        return PatchOutcome::Rejected("patch crosses memory region");
    }

    if cand.kind == GateKind::AlreadyPatched {
        let base_prot = mbi.Protect & 0xFF;
        if (mbi.Protect & PAGE_GUARD) == 0
            && matches!(
                base_prot,
                PAGE_EXECUTE_READ | PAGE_EXECUTE_WRITECOPY | PAGE_EXECUTE_READWRITE
            )
        {
            return PatchOutcome::AlreadyPatched {
                max_gen: cand.max_gen,
            };
        }
        return PatchOutcome::Rejected("unexpected page protection on already-patched gate");
    }

    if (mbi.Protect & 0xFF) != PAGE_EXECUTE_READ || (mbi.Protect & PAGE_GUARD) != 0 {
        return PatchOutcome::Rejected("gate page is not PAGE_EXECUTE_READ");
    }

    // Reject a split store on x86-64, including a page boundary.
    if (patch_ptr as usize) % 64 == 63 || mbi.AllocationBase != module.cast() {
        return PatchOutcome::Rejected("gate straddles a cache line or belongs to another mapping");
    }
    let mut old_protect = 0u32;
    // SAFETY: `patch_ptr` is within a committed `PAGE_EXECUTE_READ` region of at least 2 bytes.
    if unsafe {
        VirtualProtect(
            patch_ptr.cast(),
            2,
            PAGE_EXECUTE_WRITECOPY,
            &mut old_protect,
        )
    } == 0
    {
        return PatchOutcome::Rejected("VirtualProtect(PAGE_EXECUTE_WRITECOPY) failed");
    }

    // SAFETY: the image reference and writable page span the check,
    // store and cache flush. Restore the page even if another writer won.
    let result = unsafe {
        if old_protect != mbi.Protect
            || patch_ptr.cast::<[u8; 2]>().read_unaligned() != GATE_ORIG_JCC
        {
            Err("gate changed during inspection")
        } else {
            if (patch_ptr as usize).is_multiple_of(2) {
                (*(patch_ptr as *const AtomicU16))
                    .store(u16::from_le_bytes(GATE_PATCHED_JMP), Ordering::SeqCst);
            } else {
                std::ptr::write_unaligned(
                    patch_ptr.cast::<u16>().cast_mut(),
                    u16::from_le_bytes(GATE_PATCHED_JMP),
                );
            }
            if FlushInstructionCache(GetCurrentProcess(), patch_ptr.cast(), 2) == 0 {
                Err("instruction cache flush failed")
            } else {
                Ok(())
            }
        }
    };
    let mut restored = 0u32;
    // SAFETY: restores the original protection on the same live mapping.
    if unsafe { VirtualProtect(patch_ptr.cast(), 2, old_protect, &mut restored) } == 0 {
        return PatchOutcome::Rejected("could not restore gate page protection");
    }
    if let Err(why) = result {
        return PatchOutcome::Rejected(why);
    }

    PatchOutcome::Patched {
        rva: cand.rva,
        max_gen: cand.max_gen,
    }
}

pub(crate) fn is_dlssg_provider_path(full_path: &str, file_name: &str) -> bool {
    let file_name_lower = file_name.to_ascii_lowercase();
    if file_name_lower.starts_with("nvngx_dlssg") && file_name_lower.ends_with(".dll") {
        return true;
    }
    let full_path_lower = full_path.to_ascii_lowercase();
    (full_path_lower.contains("\\models\\dlssg\\") || full_path_lower.contains("/models/dlssg/"))
        && file_name_lower.ends_with(".bin")
}

/// Inspects loaded `nvngx_dlssg*.dll` and NVIDIA OTA DLSS-G `.bin` modules and patches the Ada
/// `ngx_mfg_gate` check when `enabled() && arch() == Arch::Ada` (never patches on `Blackwell` or
/// when an external unlocker DLL is loaded).
pub fn try_unlock_loaded_providers() {
    use windows_sys::Win32::Foundation::HMODULE;
    use windows_sys::Win32::System::LibraryLoader::GetModuleFileNameW;
    use windows_sys::Win32::System::ProcessStatus::EnumProcessModules;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    if !enabled() || external_loaded() || arch() != Arch::Ada {
        return;
    }

    // SAFETY: `GetCurrentProcess()` returns a pseudo-handle requiring no close.
    let process = unsafe { GetCurrentProcess() };
    let mut modules: Vec<HMODULE> = vec![std::ptr::null_mut(); 512];
    let mut needed = 0u32;
    loop {
        let cap_bytes = (modules.len() * size_of::<HMODULE>()) as u32;
        // SAFETY: `modules` is writable for `cap_bytes` bytes.
        if unsafe { EnumProcessModules(process, modules.as_mut_ptr(), cap_bytes, &mut needed) } == 0
        {
            return;
        }
        let count = (needed as usize) / size_of::<HMODULE>();
        if count <= modules.len() {
            modules.truncate(count);
            break;
        }
        modules.resize(count, std::ptr::null_mut());
    }

    let mut path_buf = [0u16; 1024];
    let mut verdicts = Vec::new();

    for module in modules {
        if module.is_null() {
            continue;
        }
        // SAFETY: `module` was returned by `EnumProcessModules`; `path_buf` is valid UTF-16 storage.
        let len =
            unsafe { GetModuleFileNameW(module, path_buf.as_mut_ptr(), path_buf.len() as u32) };
        if len == 0 || len as usize >= path_buf.len() {
            continue;
        }
        let full_path = String::from_utf16_lossy(&path_buf[..len as usize]);
        let file_name = full_path
            .rsplit(['\\', '/'])
            .next()
            .unwrap_or(full_path.as_str());
        if !is_dlssg_provider_path(&full_path, file_name) {
            continue;
        }

        // Keep the image mapped through the scan, patch and version read.
        use windows_sys::Win32::System::LibraryLoader::GetModuleHandleExW;
        let mut held = std::ptr::null_mut();
        // SAFETY: truncated paths are skipped, so the buffer has a terminator.
        if unsafe { GetModuleHandleExW(0, path_buf.as_ptr(), &mut held) } == 0 {
            continue;
        }
        let outcome = inspect_and_patch_module(held);
        let version = loaded_module_version(held);
        // SAFETY: balance the reference acquired by GetModuleHandleExW.
        unsafe { windows_sys::Win32::Foundation::FreeLibrary(held) };
        verdicts.push((version, ProviderVerdict::of(&outcome, version)));
        match outcome {
            PatchOutcome::Patched { rva, max_gen } => {
                tracing::info!(
                    module = %file_name,
                    rva = format_args!("{rva:#x}"),
                    max_x = max_gen + 1,
                    "MFG Unlocker: Ada ngx_mfg_gate patched"
                );
            }
            PatchOutcome::AlreadyPatched { max_gen } => {
                tracing::debug!(
                    module = %file_name,
                    max_x = max_gen + 1,
                    "MFG Unlocker: Ada ngx_mfg_gate already patched"
                );
            }
            PatchOutcome::GateMissing => {
                tracing::warn!(
                    module = %file_name,
                    version = ?version,
                    "MFG Unlocker: nvngx_dlssg lacks the known multi-frame gate"
                );
            }
            PatchOutcome::Rejected(why) => {
                tracing::warn!(
                    module = %file_name,
                    reason = why,
                    "MFG Unlocker: Ada ngx_mfg_gate validation rejected patch; holding safe cap"
                );
            }
        }
    }

    if let Some(summary) = summarize_providers(&verdicts) {
        GATE_MAX_GENERATED.store(summary.max_gen, Ordering::Release);
        GATE_MISSING.store(summary.missing, Ordering::Release);
        GATE_REJECTED.store(summary.rejected, Ordering::Release);
        GATE_PATCHED.store(summary.patched, Ordering::Release);
    } else {
        // None is loaded (any more): one that comes has its gate shut.
        GATE_PATCHED.store(false, Ordering::Release);
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn effective_max_generated_with(
    native_most: u32,
    arch: Arch,
    enabled: bool,
    external: bool,
    gate_patched: bool,
    gate_missing: bool,
    gate_rejected: bool,
    gate_max: u32,
) -> u32 {
    if !enabled && !external {
        return native_most.clamp(1, 5);
    }
    match arch {
        Arch::Ada => {
            if external {
                5
            } else if gate_patched {
                gate_max.clamp(1, 5)
            } else if gate_missing || gate_rejected {
                1
            } else {
                native_most.clamp(1, 5)
            }
        }
        Arch::Blackwell => native_most.clamp(1, 5),
        Arch::AmpereTuring | Arch::Other => {
            if external {
                5
            } else {
                native_most.clamp(1, 5)
            }
        }
    }
}

/// Effective maximum generated frames per title frame (`1` = 2x, `5` = 6x).
pub fn effective_max_generated(native_most: u32) -> u32 {
    effective_max_generated_with(
        native_most,
        arch(),
        enabled(),
        external_loaded(),
        GATE_PATCHED.load(Ordering::Acquire),
        GATE_MISSING.load(Ordering::Acquire),
        GATE_REJECTED.load(Ordering::Acquire),
        GATE_MAX_GENERATED.load(Ordering::Acquire),
    )
}

pub(crate) fn status_note_with(
    arch: Arch,
    enabled: bool,
    external: bool,
    gate_patched: bool,
    gate_missing: bool,
    gate_rejected: bool,
    gate_max: u32,
) -> Option<String> {
    if !enabled && !external {
        return None;
    }
    if external {
        return Some("MFG Unlocker: external DLL active.".to_owned());
    }
    match arch {
        Arch::Ada => {
            if gate_patched {
                let max_x = gate_max.clamp(1, 5) + 1;
                Some(format!(
                    "Built-in MFG Unlocker active (Ada gate patched, up to {max_x}x)."
                ))
            } else if gate_rejected {
                Some(
                    "MFG Unlocker: Ada gate validation rejected patch (see log); held at safe cap"
                        .to_owned(),
                )
            } else if gate_missing {
                Some(
                    "MFG Unlocker: nvngx_dlssg.dll lacks multi-frame gate (update DLSS-G to 310.7+); held at 2x"
                        .to_owned(),
                )
            } else {
                Some("Built-in MFG Unlocker active (Ada).".to_owned())
            }
        }
        Arch::Blackwell => {
            Some("Built-in MFG Unlocker active (Blackwell native, up to 6x).".to_owned())
        }
        Arch::AmpereTuring => Some(
            "Built-in MFG Unlocker active (RTX 30/20 requires external mfg\\winmm.dll for DLSS-G)."
                .to_owned(),
        ),
        Arch::Other => Some("Built-in MFG Unlocker active.".to_owned()),
    }
}

/// Optional status note for the overlay menu explaining Ada hold, rejection, or active unlocker state.
pub fn status_note() -> Option<String> {
    status_note_with(
        arch(),
        enabled(),
        external_loaded(),
        GATE_PATCHED.load(Ordering::Acquire),
        GATE_MISSING.load(Ordering::Acquire),
        GATE_REJECTED.load(Ordering::Acquire),
        GATE_MAX_GENERATED.load(Ordering::Acquire),
    )
}

// Called only by the DLSS-G presenter, independently of the warp toggle.
// A provider can arrive after the first present. Bound the retries.
pub(super) fn on_dlss_present() {
    static DONE: AtomicBool = AtomicBool::new(false);
    static ATTEMPTS: AtomicU32 = AtomicU32::new(0);
    if DONE.load(Ordering::Acquire) {
        enforce_safe_cap();
        return;
    }
    let attempt = ATTEMPTS.fetch_add(1, Ordering::Relaxed);
    if !matches!(attempt, 0 | 1 | 8 | 64) {
        return;
    }
    if attempt == 0 {
        let Some(host) = crate::host::host() else {
            return;
        };
        // SAFETY: the presenting host owns the live D3D12 device.
        if shut_here(unsafe { host.device.GetAdapterLuid() }).is_some() {
            DONE.store(true, Ordering::Release);
            return;
        }
    }
    try_unlock_loaded_providers();
    enforce_safe_cap();
    if gate_patched()
        || GATE_MISSING.load(Ordering::Acquire)
        || GATE_REJECTED.load(Ordering::Acquire)
        || attempt == 64
    {
        DONE.store(true, Ordering::Release);
        tracing::info!(provider_limit = effective_max_generated(1) + 1, note = ?status_note(),
            "DLSS-G provider inspection complete; Streamline negotiates the presentation count");
    }
}

// This hook runs after this frame's count was chosen, which its caller holds
// to what is offered now. A rejected gate can only lower the next request. Never increase the user's setting.
fn enforce_safe_cap() {
    if (GATE_REJECTED.load(Ordering::Acquire) || GATE_MISSING.load(Ordering::Acquire))
        && crate::dlssfg::generated_each() > 1
        && crate::dlssfg::dlss_wanted()
    {
        crate::dlssfg::ask(1);
    }
}

/// The library called `name`, if this process has it. None is loaded here.
fn loaded(name: &str) -> Option<windows_sys::Win32::Foundation::HMODULE> {
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    let wide: Vec<_> = name.encode_utf16().chain([0]).collect();
    // SAFETY: a terminated name.
    let module = unsafe { GetModuleHandleW(wide.as_ptr()) };
    (!module.is_null()).then_some(module)
}

/// The file a loaded library came from; `None` where the host does not say all of its path.
fn path_of(module: windows_sys::Win32::Foundation::HMODULE) -> Option<String> {
    use windows_sys::Win32::System::LibraryLoader::GetModuleFileNameW;
    let mut path = [0u16; 1024];
    // SAFETY: a loaded library and a writable buffer of that length.
    let len = unsafe { GetModuleFileNameW(module, path.as_mut_ptr(), path.len() as u32) } as usize;
    (1..path.len()).contains(&len).then(|| String::from_utf16_lossy(&path[..len]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_test_pe(sections: &[(u32, u32, &[u8])], size_of_image: u32) -> Vec<u8> {
        let mut img = vec![0u8; size_of_image as usize];
        // DOS header
        img[0..2].copy_from_slice(&IMAGE_DOS_SIGNATURE.to_le_bytes());
        let nt: usize = 0x80;
        img[0x3C..0x40].copy_from_slice(&(nt as u32).to_le_bytes());
        // NT signature + COFF header
        img[nt..nt + 4].copy_from_slice(&IMAGE_NT_SIGNATURE.to_le_bytes());
        img[nt + 4..nt + 6].copy_from_slice(&IMAGE_FILE_MACHINE_AMD64.to_le_bytes());
        img[nt + 6..nt + 8].copy_from_slice(&(sections.len() as u16).to_le_bytes());
        let opt_size: u16 = 0xF0;
        img[nt + 20..nt + 22].copy_from_slice(&opt_size.to_le_bytes());
        // Optional header (PE32+)
        let opt = nt + 24;
        img[opt..opt + 2].copy_from_slice(&IMAGE_NT_OPTIONAL_HDR64_MAGIC.to_le_bytes());
        img[opt + 56..opt + 60].copy_from_slice(&size_of_image.to_le_bytes());
        img[opt + 60..opt + 64].copy_from_slice(&0x400u32.to_le_bytes());
        // Section headers
        let sec_table = opt + usize::from(opt_size);
        for (i, &(rva, chars, bytes)) in sections.iter().enumerate() {
            let s = sec_table + i * 40;
            let vsize = bytes.len() as u32;
            img[s + 8..s + 12].copy_from_slice(&vsize.to_le_bytes());
            img[s + 12..s + 16].copy_from_slice(&rva.to_le_bytes());
            img[s + 16..s + 20].copy_from_slice(&vsize.to_le_bytes());
            img[s + 36..s + 40].copy_from_slice(&chars.to_le_bytes());
            img[rva as usize..rva as usize + bytes.len()].copy_from_slice(bytes);
        }
        img
    }

    fn scan_pe_bytes(image: &[u8], seh_ok: bool) -> GateScanResult {
        let layout = parse_pe_layout(image).expect("valid test PE");
        let slices: Vec<ExecSlice<'_>> = layout
            .exec_sections
            .iter()
            .map(|sec| ExecSlice {
                rva: sec.rva,
                bytes: &image[sec.rva as usize..sec.rva as usize + sec.size as usize],
            })
            .collect();
        scan_and_validate_gate(
            &slices,
            layout.size_of_image,
            |target_rva| {
                let s = image.get(target_rva as usize..target_rva as usize + 4)?;
                Some([s[0], s[1], s[2], s[3]])
            },
            |_, _| seh_ok,
        )
    }

    fn gate_bytes_with(patched: bool, disp32: i32, max_gen: u8) -> [u8; 13] {
        let jcc = if patched {
            GATE_PATCHED_JMP
        } else {
            GATE_ORIG_JCC
        };
        let d = disp32.to_le_bytes();
        [
            0x84, 0xd2, jcc[0], jcc[1], d[0], d[1], d[2], d[3], 0xbe, max_gen, 0x00, 0x00, 0x00,
        ]
    }

    fn gate_bytes(patched: bool) -> [u8; 13] {
        gate_bytes_with(patched, 0x0103, 5)
    }

    #[test]
    fn pe_gate_finder_unique_match_and_already_patched() {
        let mut text = vec![0x90u8; 0x400];
        let gate_off = 0x40usize;
        text[gate_off..gate_off + 13].copy_from_slice(&gate_bytes(false));
        let target_off = gate_off + 8 + 0x0103;
        text[target_off..target_off + 4].copy_from_slice(&GATE_TARGET_CMP_R8D_1);

        let pe = build_test_pe(&[(0x1000, IMAGE_SCN_MEM_EXECUTE, &text)], 0x2000);
        assert_eq!(
            scan_pe_bytes(&pe, true),
            GateScanResult::Found(GateCandidate {
                rva: 0x1040,
                patch_rva: 0x1042,
                disp32: 0x0103,
                target_rva: 0x1040 + 8 + 0x0103,
                kind: GateKind::Unpatched,
                max_gen: 5,
            })
        );

        // Already patched [0xeb, 0x04] is recognized cleanly.
        let mut text_patched = text.clone();
        text_patched[gate_off..gate_off + 13].copy_from_slice(&gate_bytes(true));
        let pe_patched = build_test_pe(&[(0x1000, IMAGE_SCN_MEM_EXECUTE, &text_patched)], 0x2000);
        assert_eq!(
            scan_pe_bytes(&pe_patched, true),
            GateScanResult::Found(GateCandidate {
                rva: 0x1040,
                patch_rva: 0x1042,
                disp32: 0x0103,
                target_rva: 0x1040 + 8 + 0x0103,
                kind: GateKind::AlreadyPatched,
                max_gen: 5,
            })
        );
    }

    #[test]
    fn pe_gate_finder_supports_4x_310_1_variants_custom_disp32_unaligned_and_seh_end_byte() {
        // 1) DLSS-G 310.1-310.6 (max_gen = 3), custom disp32 = 0x240, odd (unaligned) RVA!
        let mut text = vec![0x90u8; 0x500];
        let gate_off = 0x41usize; // patch_rva = 0x1043 (odd)
        let disp32 = 0x0240i32;
        text[gate_off..gate_off + 13].copy_from_slice(&gate_bytes_with(false, disp32, 3));
        let target_off = gate_off + 8 + disp32 as usize;
        text[target_off..target_off + 4].copy_from_slice(&GATE_TARGET_CMP_R8D_1);
        let pe = build_test_pe(&[(0x1000, IMAGE_SCN_MEM_EXECUTE, &text)], 0x2000);

        let layout = parse_pe_layout(&pe).unwrap();
        let slices: Vec<ExecSlice<'_>> = layout
            .exec_sections
            .iter()
            .map(|sec| ExecSlice {
                rva: sec.rva,
                bytes: &pe[sec.rva as usize..sec.rva as usize + sec.size as usize],
            })
            .collect();
        let observed_seh_end = std::cell::Cell::new(0u32);
        let res = scan_and_validate_gate(
            &slices,
            layout.size_of_image,
            |target_rva| {
                let s = pe.get(target_rva as usize..target_rva as usize + 4)?;
                Some([s[0], s[1], s[2], s[3]])
            },
            |rva, seh_end| {
                assert_eq!(rva, 0x1041);
                observed_seh_end.set(seh_end);
                true
            },
        );
        let expected_target = 0x1041 + 8 + disp32 as u32;
        assert_eq!(observed_seh_end.get(), expected_target + 3);
        assert_eq!(
            res,
            GateScanResult::Found(GateCandidate {
                rva: 0x1041,
                patch_rva: 0x1043,
                disp32,
                target_rva: expected_target,
                kind: GateKind::Unpatched,
                max_gen: 3,
            })
        );

        // 2) Reject disp32 outside 0x10..=0x400 or unsupported max_gen (e.g. 7)
        let mut out_of_range = vec![0x90u8; 0x600];
        out_of_range[0x40..0x40 + 13].copy_from_slice(&gate_bytes_with(false, 0x0401, 5));
        out_of_range[0x100..0x100 + 13].copy_from_slice(&gate_bytes_with(false, 0x0008, 5));
        out_of_range[0x200..0x200 + 13].copy_from_slice(&gate_bytes_with(false, 0x0103, 7));
        let pe_bad = build_test_pe(&[(0x1000, IMAGE_SCN_MEM_EXECUTE, &out_of_range)], 0x2000);
        assert_eq!(scan_pe_bytes(&pe_bad, true), GateScanResult::NotFound);
    }

    #[test]
    fn pe_gate_finder_rejects_duplicates_bad_target_and_seh() {
        // 1) Missing gate -> NotFound (also verify non-executable section is ignored)
        let mut rdata = vec![0u8; 0x300];
        rdata[0x20..0x20 + 13].copy_from_slice(&gate_bytes(false));
        let pe_non_exec = build_test_pe(
            &[
                (0x1000, IMAGE_SCN_MEM_EXECUTE, &[0x90u8; 0x100]),
                (0x2000, 0x4000_0000, &rdata), // IMAGE_SCN_MEM_READ only
            ],
            0x3000,
        );
        assert_eq!(scan_pe_bytes(&pe_non_exec, true), GateScanResult::NotFound);

        // 2) Duplicate matches -> Ambiguous(2)
        let mut dup_text = vec![0x90u8; 0x600];
        dup_text[0x20..0x20 + 13].copy_from_slice(&gate_bytes(false));
        dup_text[0x20 + 8 + 0x103..0x20 + 8 + 0x103 + 4].copy_from_slice(&GATE_TARGET_CMP_R8D_1);
        dup_text[0x200..0x200 + 13].copy_from_slice(&gate_bytes(false));
        dup_text[0x200 + 8 + 0x103..0x200 + 8 + 0x103 + 4].copy_from_slice(&GATE_TARGET_CMP_R8D_1);
        let pe_dup = build_test_pe(&[(0x1000, IMAGE_SCN_MEM_EXECUTE, &dup_text)], 0x2000);
        assert_eq!(scan_pe_bytes(&pe_dup, true), GateScanResult::Ambiguous(2));

        // 3) Wrong instruction at branch target -> Invalid
        let mut bad_target = vec![0x90u8; 0x400];
        bad_target[0x40..0x40 + 13].copy_from_slice(&gate_bytes(false));
        let pe_bad_target = build_test_pe(&[(0x1000, IMAGE_SCN_MEM_EXECUTE, &bad_target)], 0x2000);
        assert!(matches!(
            scan_pe_bytes(&pe_bad_target, true),
            GateScanResult::Invalid(_)
        ));

        // 4) SEH unwind mismatch -> Invalid
        let mut valid_text = vec![0x90u8; 0x400];
        valid_text[0x40..0x40 + 13].copy_from_slice(&gate_bytes(false));
        valid_text[0x40 + 8 + 0x103..0x40 + 8 + 0x103 + 4].copy_from_slice(&GATE_TARGET_CMP_R8D_1);
        let pe_seh_fail = build_test_pe(&[(0x1000, IMAGE_SCN_MEM_EXECUTE, &valid_text)], 0x2000);
        assert!(matches!(
            scan_pe_bytes(&pe_seh_fail, false),
            GateScanResult::Invalid(_)
        ));
    }

    #[test]
    fn dlssg_provider_path_matches_dll_and_ota_bin() {
        assert!(is_dlssg_provider_path(
            r"C:\Wool\bin\dlss\nvngx_dlssg.dll",
            "nvngx_dlssg.dll"
        ));
        assert!(is_dlssg_provider_path(
            r"C:\ProgramData\NVIDIA\NGX\models\dlssg\versions\190_E658703.bin",
            "190_E658703.bin"
        ));
        assert!(!is_dlssg_provider_path(
            r"C:\ProgramData\NVIDIA\NGX\models\dlss\versions\190_E658703.bin",
            "190_E658703.bin"
        ));
        assert!(!is_dlssg_provider_path(
            r"C:\Wool\bin\dlss\nvngx_dlss.dll",
            "nvngx_dlss.dll"
        ));
    }

    #[test]
    fn provider_paths_exclude_lookalikes_and_unrelated_bins() {
        for path in [
            "other_nvngx_dlssg.dll",
            "nvngx_dlssg.dll.bak",
            "nvngx_dlssg.bin",
        ] {
            assert!(!is_dlssg_provider_path(path, path));
        }
        assert!(is_dlssg_provider_path(
            "NVNGX_DLSSG_310.DLL",
            "NVNGX_DLSSG_310.DLL"
        ));
    }

    #[test]
    fn gate_displacement_bounds_are_inclusive_and_forward_only() {
        for disp in [i32::MIN, -1, 0, 0xf, 0x401, i32::MAX] {
            assert!(match_gate_window(&gate_bytes_with(false, disp, 5)).is_none());
        }
        for disp in [0x10, 0x400] {
            assert_eq!(
                match_gate_window(&gate_bytes_with(false, disp, 3)),
                Some((GateKind::Unpatched, disp, 3))
            );
        }
    }

    #[test]
    fn gpu_architecture_classification() {
        assert_eq!(
            classify_adapter_description("NVIDIA GeForce RTX 5090"),
            Arch::Blackwell
        );
        assert_eq!(
            classify_adapter_description("nvidia geforce rtx 5070 ti"),
            Arch::Blackwell
        );
        assert_eq!(
            classify_adapter_description("NVIDIA RTX PRO 6000 Blackwell"),
            Arch::Blackwell
        );
        assert_eq!(
            classify_adapter_description("NVIDIA GeForce RTX 4090"),
            Arch::Ada
        );
        assert_eq!(
            classify_adapter_description("NVIDIA GeForce RTX 4060 Laptop GPU"),
            Arch::Ada
        );
        assert_eq!(
            classify_adapter_description("NVIDIA RTX 5000 Ada Generation"),
            Arch::Ada
        );
        assert_eq!(
            classify_adapter_description("NVIDIA RTX 6000 Ada"),
            Arch::Ada
        );
        assert_eq!(
            classify_adapter_description("NVIDIA RTX 2000 Ada Generation"),
            Arch::Ada
        );
        assert_eq!(classify_adapter_description("NVIDIA L40S"), Arch::Ada);
        assert_eq!(classify_adapter_description("NVIDIA L40"), Arch::Ada);
        assert_eq!(
            classify_adapter_description("NVIDIA GeForce RTX 3080"),
            Arch::AmpereTuring
        );
        assert_eq!(
            classify_adapter_description("NVIDIA GeForce RTX 2080 Ti"),
            Arch::AmpereTuring
        );
        assert_eq!(
            classify_adapter_description("NVIDIA RTX A5000"),
            Arch::AmpereTuring
        );
        assert_eq!(
            classify_adapter_description("Quadro RTX 4000"),
            Arch::AmpereTuring
        );
        assert_eq!(
            classify_adapter_description("Quadro RTX 6000"),
            Arch::AmpereTuring
        );
        assert_eq!(
            classify_adapter_description("NVIDIA TITAN RTX"),
            Arch::AmpereTuring
        );
        assert_eq!(
            classify_adapter_description("AMD Radeon RX 7900 XTX"),
            Arch::Other
        );
        assert_eq!(
            classify_adapter_description("Microsoft Basic Display Adapter"),
            Arch::Other
        );
    }

    #[test]
    fn effective_max_generated_policy_states() {
        // Off: preserves native limit up to 6x (5 generated), including Blackwell native 6x
        assert_eq!(
            effective_max_generated_with(0, Arch::Blackwell, false, false, false, false, false, 5),
            1
        );
        assert_eq!(
            effective_max_generated_with(1, Arch::Ada, false, false, false, false, false, 5),
            1
        );
        assert_eq!(
            effective_max_generated_with(3, Arch::Blackwell, false, false, false, false, false, 5),
            3
        );
        assert_eq!(
            effective_max_generated_with(5, Arch::Blackwell, false, false, false, false, false, 5),
            5
        );

        // Blackwell enabled: respects native driver/DLL limit (4x DLL -> 3, 6x DLL -> 5)
        assert_eq!(
            effective_max_generated_with(1, Arch::Blackwell, true, false, false, false, false, 5),
            1
        );
        assert_eq!(
            effective_max_generated_with(3, Arch::Blackwell, true, false, false, false, false, 5),
            3
        );
        assert_eq!(
            effective_max_generated_with(5, Arch::Blackwell, true, false, false, false, false, 5),
            5
        );

        // Ada enabled: gate patched -> discovered gate_max (3 or 5); missing/rejected -> safe hold at 1 (2x)
        assert_eq!(
            effective_max_generated_with(1, Arch::Ada, true, false, true, false, false, 5),
            5
        );
        assert_eq!(
            effective_max_generated_with(1, Arch::Ada, true, false, true, false, false, 3),
            3
        );
        assert_eq!(
            effective_max_generated_with(3, Arch::Ada, true, false, false, true, false, 5),
            1
        );
        assert_eq!(
            effective_max_generated_with(3, Arch::Ada, true, false, false, false, true, 5),
            1
        );
        assert_eq!(
            effective_max_generated_with(1, Arch::Ada, true, false, false, false, false, 5),
            1
        );
        assert_eq!(
            effective_max_generated_with(3, Arch::Ada, true, false, false, false, false, 5),
            3
        );

        // External DLL loaded (Ampere/Turing, Ada even if missing/rejected gate, Other) -> 5 (6x)
        assert_eq!(
            effective_max_generated_with(1, Arch::AmpereTuring, true, true, false, false, false, 5),
            5
        );
        assert_eq!(
            effective_max_generated_with(
                1,
                Arch::AmpereTuring,
                false,
                true,
                false,
                false,
                false,
                5
            ),
            5
        );
        assert_eq!(
            effective_max_generated_with(1, Arch::Ada, true, true, false, true, false, 5),
            5
        );
        assert_eq!(
            effective_max_generated_with(1, Arch::Ada, true, true, false, false, true, 5),
            5
        );
        assert_eq!(
            effective_max_generated_with(
                1,
                Arch::AmpereTuring,
                true,
                false,
                false,
                false,
                false,
                5
            ),
            1
        );
        assert_eq!(
            effective_max_generated_with(
                5,
                Arch::AmpereTuring,
                true,
                false,
                false,
                false,
                false,
                5
            ),
            5
        );
    }

    /// The start of Streamline's plugin (2.14.16) as it stands: the name is
    /// asked for, the answer checked, and the smaller most kept.
    fn plugin_start(name_at: i32) -> Vec<u8> {
        let mut code = vec![0x90u8; 0x40];
        let lea = code.len();
        code.extend([0x48, 0x8d, 0x15]);
        code.extend((name_at - (0x1000 + lea as i32 + 7)).to_le_bytes());
        code.extend([0xff, 0x50, 0x58, 0x8b, 0xd0, 0x8b, 0xc8, 0x81, 0xe1, 0x00, 0x00, 0xf0, 0xff]);
        code.extend([0x81, 0xf9, 0x00, 0x00, 0xd0, 0xba, 0x0f, 0x84, 0xe6, 0x00, 0x00, 0x00]);
        code.extend([0x8b, 0x4c, 0x24, 0x78, 0x85, 0xc9, 0x0f, 0x8e, 0xda, 0x00, 0x00, 0x00]);
        code.extend([0x4c, 0x8d, 0xbe, 0x0c, 0x46, 0x00, 0x00]);
        code.extend(MOST_OF_BOTH);
        code.extend([0x41, 0x89, 0x17]);
        code
    }

    #[test]
    fn streamlines_most_is_found_only_where_it_asks_for_it_by_name() {
        const NAME: u32 = 0x3000;
        let named = |rva| rva == NAME;
        let find = |bytes: &[u8]| find_most(&[ExecSlice { rva: 0x1000, bytes }], named);
        let code = plugin_start(NAME as i32);
        let at = 0x40 + 0x33;
        assert_eq!(code[at..at + 10], MOST_OF_BOTH);
        assert_eq!(find(&code), Ok(0x1000 + at as u32));
        // The same code after another name, without one, twice, and changed.
        assert!(find(&plugin_start(NAME as i32 + 8)).is_err());
        assert!(find(&MOST_OF_BOTH).is_err());
        let twice = [&code[..], &plugin_start(NAME as i32 - code.len() as i32)[..]].concat();
        assert_eq!(find(&twice), Err("the provider's most is taken in more than one place"));
        let mut lifted = code;
        lifted[at..at + 10].copy_from_slice(&MOST_LIFTED);
        assert!(find(&lifted).is_err());
    }

    /// A DLL's file laid out as Windows would have it in memory (not run, not loaded).
    fn laid_out(file: &[u8]) -> Vec<u8> {
        let nt = read_i32_le(file, 0x3c).unwrap() as usize;
        let (count, optional) = (read_u16_le(file, nt + 6).unwrap(), read_u16_le(file, nt + 20).unwrap());
        let table = nt + 24 + usize::from(optional);
        let mut image = vec![0; read_u32_le(file, nt + 24 + 56).unwrap() as usize];
        image[..0x400].copy_from_slice(&file[..0x400]);
        for section in (0..usize::from(count)).map(|i| table + i * 40) {
            let at = |field| read_u32_le(file, section + field).unwrap() as usize;
            let (len, rva, raw_len, raw) = (at(8), at(12), at(16), at(20));
            let len = len.min(raw_len);
            image[rva..rva + len].copy_from_slice(&file[raw..raw + len]);
        }
        image
    }

    /// The two places in NVIDIA's files as they are shipped, only read: `WOOL_DLSS_FILES` names
    /// their folder. One place each, or the count stays at 2x on an RTX 40.
    #[test]
    #[ignore = "needs NVIDIA's files (WOOL_DLSS_FILES)"]
    fn each_place_is_found_once_in_the_shipped_files() {
        let dir = std::path::PathBuf::from(std::env::var_os("WOOL_DLSS_FILES").unwrap());
        let read = |name: &str| {
            let file = std::fs::read(dir.join(name)).unwrap();
            println!("{name}: version {:?}", file_version(&file));
            laid_out(&file)
        };

        let plugin = read(PLUGIN);
        let layout = parse_pe_layout(&plugin).unwrap();
        let sections: Vec<ExecSlice<'_>> = layout
            .exec_sections
            .iter()
            .map(|sec| ExecSlice { rva: sec.rva, bytes: &plugin[sec.rva as usize..][..sec.size as usize] })
            .collect();
        let named = |rva: u32| plugin.get(rva as usize..).is_some_and(|at| at.starts_with(MOST_NAME));
        let same: usize = sections.iter().map(|sec| sec.bytes.windows(MOST_OF_BOTH.len()).filter(|w| **w == MOST_OF_BOTH).count()).sum();
        let most = find_most(&sections, named).unwrap();
        println!("Streamline's most: {most:#x}, the only one after the name of {same} with these bytes");

        let provider = read("nvngx_dlssg.dll");
        // Its functions, as `RtlLookupFunctionEntry` would find them.
        let nt = read_i32_le(&provider, 0x3c).unwrap() as usize;
        let functions = read_u32_le(&provider, nt + 24 + 112 + 3 * 8).unwrap() as usize;
        let size = read_u32_le(&provider, nt + 24 + 112 + 3 * 8 + 4).unwrap() as usize;
        let table = &provider[functions..][..size];
        let in_a_function = |rva: u32| {
            table.chunks_exact(12).any(|f| (read_u32_le(f, 0).unwrap()..read_u32_le(f, 4).unwrap()).contains(&rva))
        };
        assert!(!in_a_function(0));
        let GateScanResult::Found(gate) = scan_pe_bytes(&provider, true) else { panic!("{:?}", scan_pe_bytes(&provider, true)) };
        assert_eq!(gate.kind, GateKind::Unpatched);
        assert!(in_a_function(gate.rva) && in_a_function(gate.target_rva + 3), "{gate:x?}");
        println!("the provider's gate: {gate:x?}");
        assert!(gate.max_gen >= crate::dlssfg::MOST_GENERATED);
    }

    #[test]
    fn streamlines_most_becomes_the_count_offered_and_no_more() {
        // `mov edx, imm32`, the comparison, and a three byte nop for the choice.
        assert_eq!(MOST_LIFTED[..5], [0xba, 3, 0, 0, 0]);
        assert_eq!(MOST_LIFTED[5..7], MOST_OF_BOTH[5..7]);
        assert_eq!(MOST_LIFTED[7..], [0x0f, 0x1f, 0x00]);
    }

    #[test]
    fn more_than_one_frame_is_offered_only_with_the_gate_open() {
        let of = |said, lifted, gate, most| count_most(said, Opened { lifted, gate, most });
        // The gate open: what it lets through, whatever Streamline says.
        assert_eq!(of(1, false, true, 5), 5);
        assert_eq!(of(3, true, true, 5), 5);
        // Lifted, and the gate missing, refused, or its library not there yet.
        assert_eq!(of(3, true, false, 5), 1);
        // Nothing opened (an RTX 50, `WOOL_MFG_UNLOCKER=0`): Streamline's word.
        assert_eq!([1, 3, 5].map(|said| of(said, false, false, 1)), [1, 3, 5]);
    }

    #[test]
    fn a_word_for_the_mode_is_no_path_of_an_unlocker() {
        for word in ["", " ", "0", "1", "on", "OFF", "true", "false", "auto", " 0 "] {
            assert_eq!(outside_path(Some(word.into())), None, "{word:?}");
        }
        assert_eq!(outside_path(None), None);
        let path = std::ffi::OsString::from(r"mfg\MFGUnlocker.dll");
        assert_eq!(outside_path(Some(path.clone())), Some(path));
    }

    #[test]
    fn mode_parsing_separates_auto_from_explicit_on_and_off() {
        for on in ["1", " true ", "ON", "on"] {
            assert_eq!(parse_mode(Some(on)), Mode::On, "{on}");
        }
        for off in ["0", "false", " OFF "] {
            assert_eq!(parse_mode(Some(off)), Mode::Off, "{off}");
        }
        for auto in [
            None,
            Some(""),
            Some("  "),
            Some("auto"),
            Some("AUTO"),
            Some("yes"),
            Some("2"),
        ] {
            assert_eq!(parse_mode(auto), Mode::Auto, "{auto:?}");
        }
    }

    #[test]
    fn auto_enables_the_builtin_unlocker_only_on_ada_without_a_winmm_that_holds() {
        assert!(enabled_for(Mode::Auto, Arch::Ada, false));
        assert!(!enabled_for(Mode::Auto, Arch::Ada, true));
        for arch in [Arch::Blackwell, Arch::AmpereTuring, Arch::Other] {
            assert!(!enabled_for(Mode::Auto, arch, false), "{arch:?}");
        }
        for arch in [Arch::Ada, Arch::Blackwell, Arch::AmpereTuring, Arch::Other] {
            for holds in [false, true] {
                assert!(enabled_for(Mode::On, arch, holds), "{arch:?} {holds}");
                assert!(!enabled_for(Mode::Off, arch, holds), "{arch:?} {holds}");
            }
        }
    }

    /// What would be found of a `winmm.dll` with `file` in it.
    fn found(file: &[u8]) -> Winmm {
        let read = |_: &str| Ok(file.to_vec());
        judged(Some(r"C:\Games\wooL\bin\WINMM.dll"), Some(r"C:\WINDOWS"), read)
    }

    fn utf16(text: &str) -> Vec<u8> {
        text.encode_utf16().flat_map(u16::to_le_bytes).collect()
    }

    #[test]
    fn windows_own_winmm_is_known_by_its_path_and_never_read() {
        for path in [r"C:\WINDOWS\SYSTEM32\WINMM.dll", r"c:\windows\system32\winmm.dll"] {
            let read = |_: &str| -> std::io::Result<Vec<u8>> { panic!("read") };
            assert_eq!(judged(Some(path), Some(r"C:\Windows"), read), Winmm::Windows);
        }
        assert!(!Winmm::Windows.holds());
        // The real file, as this PC has it: without its folder known it is read, and names nothing.
        let root = std::env::var("SystemRoot").unwrap();
        let path = format!(r"{root}\System32\winmm.dll");
        assert_eq!(judged(Some(&path), Some(&root), |path| std::fs::read(path)), Winmm::Windows);
        assert_eq!(judged(Some(&path), None, |path| std::fs::read(path)), Winmm::Mod);
    }

    #[test]
    fn a_mod_that_takes_the_name_winmm_holds_nothing() {
        // The words such a mod does have: Windows' names, and its own.
        let mut file = b"MZ\x90\0timeGetTime\0C:\\Windows\\System32\\winmm.dll\0hooked text".to_vec();
        file.extend(utf16("subtitles d3d12.dll dxgi.dll nvapi64.dll"));
        assert_eq!(found(&file), Winmm::Mod);
        assert_eq!(found(b""), Winmm::Mod);
        assert!(!Winmm::Mod.holds());
    }

    #[test]
    fn ngx_alone_makes_no_unlocker() {
        let mut file = b"NGX ngx.dll _ngx_ dlss dlss_g nvng nvn gx dlss g".to_vec();
        file.extend(utf16("ngx NGX"));
        assert_eq!(found(&file), Winmm::Mod);
    }

    #[test]
    fn a_winmm_that_names_frame_generation_is_taken_for_an_unlocker() {
        for name in ["nvngx_dlssg.dll", "NVNGX", "_nvngx.dll", "DLSSG.MultiFrameCountMax", "DlssG"] {
            // Anywhere in the file, its first and last bytes too, and at odd places.
            for (before, after) in [("", ""), ("MZ", "x"), ("abc", "")] {
                let ascii = [before, name, after].concat().into_bytes();
                assert_eq!(found(&ascii), Winmm::Unlocker, "{name}");
                let wide = [before.as_bytes(), &utf16(name), after.as_bytes()].concat();
                assert_eq!(found(&wide), Winmm::Unlocker, "{name} in UTF-16");
            }
        }
        assert!(Winmm::Unlocker.holds());
    }

    #[test]
    fn a_winmm_that_cannot_be_read_holds_and_says_why() {
        let read = |_: &str| -> std::io::Result<Vec<u8>> { Err(std::io::Error::other("in use")) };
        let unread = judged(Some(r"D:\wooL\bin\winmm.dll"), Some(r"C:\Windows"), read);
        assert_eq!(unread, Winmm::Unread("in use".to_owned()));
        assert!(unread.holds() && unread.text().contains("in use"));
        // A file that is not there, and a path the host does not give.
        let gone = std::env::temp_dir().join(format!("wool-no-winmm-{}.dll", std::process::id()));
        let gone = judged(gone.to_str(), None, |path| std::fs::read(path));
        assert!(matches!(&gone, Winmm::Unread(why) if !why.is_empty()), "{gone:?}");
        assert!(judged(None, Some(r"C:\Windows"), |_| Ok(Vec::new())).holds());
    }

    #[test]
    fn a_winmm_shuts_the_count_in_auto_mode_alone() {
        for holds in [false, true] {
            // An RTX 40: opened, unless it holds; `WOOL_MFG_UNLOCKER=1` opens beside any.
            assert_eq!(shut(Mode::Auto, Arch::Ada, false, holds), holds.then_some(Shut::Winmm));
            assert_eq!(shut(Mode::On, Arch::Ada, false, holds), None);
            // What shuts it anyway is not laid on the file.
            assert_eq!(shut(Mode::Off, Arch::Ada, false, holds), Some(Shut::Settings));
            for mode in [Mode::Auto, Mode::On] {
                assert_eq!(shut(mode, Arch::Ada, true, holds), Some(Shut::Settings));
                for arch in [Arch::Blackwell, Arch::AmpereTuring, Arch::Other] {
                    assert_eq!(shut(mode, arch, false, holds), Some(Shut::Settings), "{arch:?}");
                }
            }
        }
    }

    // The ten bytes as code of this program's own, which stands in memory as the plugin's does.
    std::arch::global_asm!(
        ".text",
        ".globl wool_test_most_of_both",
        "wool_test_most_of_both:",
        ".byte 0xba, 5, 0, 0, 0, 0x3b, 0xca, 0x0f, 0x42, 0xd1",
        ".byte 0xc3",
    );

    unsafe extern "C" {
        fn wool_test_most_of_both();
    }

    #[test]
    fn streamlines_code_is_written_only_while_it_is_what_was_found() {
        use windows_sys::Win32::System::Memory::{MEMORY_BASIC_INFORMATION, PAGE_EXECUTE_READ, VirtualQuery};
        let at = std::hint::black_box(wool_test_most_of_both as *const () as usize) as *mut u8;
        let stands = || {
            let mut page = MEMORY_BASIC_INFORMATION::default();
            // SAFETY: this program's own code, and storage for the query.
            let bytes = unsafe {
                assert_ne!(VirtualQuery(at.cast(), &mut page, size_of_val(&page)), 0);
                at.cast::<[u8; 10]>().read_volatile()
            };
            (bytes, page.Protect)
        };
        assert_eq!(stands(), (MOST_OF_BOTH, PAGE_EXECUTE_READ));
        // SAFETY: ten bytes of code that nothing runs.
        assert_eq!(unsafe { write_lifted(at) }, Ok(()));
        assert_eq!(stands(), (MOST_LIFTED, PAGE_EXECUTE_READ));
        // Not what was found any more: left as it is, and its protection too.
        // SAFETY: as above.
        assert!(unsafe { write_lifted(at) }.is_err());
        assert_eq!(stands(), (MOST_LIFTED, PAGE_EXECUTE_READ));
    }

    #[test]
    fn ada_auto_lifts_a_live_2x_session_to_4x_once_the_gate_is_patched() {
        let on = enabled_for(Mode::Auto, Arch::Ada, false);
        let before_unlock =
            effective_max_generated_with(1, Arch::Ada, on, false, false, false, false, 5);
        assert_eq!(before_unlock, 1);
        let after_unlock =
            effective_max_generated_with(1, Arch::Ada, on, false, true, false, false, 5);
        let wanted_4x = 3;
        assert_eq!(wanted_4x.min(after_unlock), 3);
        assert_eq!(5u32.min(after_unlock), 5);

        let off = enabled_for(Mode::Off, Arch::Ada, false);
        assert_eq!(
            wanted_4x.min(effective_max_generated_with(
                1,
                Arch::Ada,
                off,
                false,
                true,
                false,
                false,
                5
            )),
            1
        );
        let ampere = enabled_for(Mode::Auto, Arch::AmpereTuring, false);
        assert_eq!(
            wanted_4x.min(effective_max_generated_with(
                1,
                Arch::AmpereTuring,
                ampere,
                false,
                false,
                false,
                false,
                5
            )),
            1
        );
        let blackwell = enabled_for(Mode::Auto, Arch::Blackwell, false);
        assert_eq!(
            5u32.min(effective_max_generated_with(
                5,
                Arch::Blackwell,
                blackwell,
                false,
                false,
                false,
                false,
                5
            )),
            5
        );
    }

    #[test]
    fn provider_summary_holds_when_any_loaded_gate_stays_unpatched() {
        use ProviderVerdict::{GateMissing, PreMultiFrame, Rejected, Unlocked};
        let summary = |v: &[ProviderVerdict]| {
            summarize_providers(&v.iter().map(|&verdict| (None, verdict)).collect::<Vec<_>>())
        };
        let held = |missing, rejected| GateSummary {
            patched: false,
            missing,
            rejected,
            max_gen: 5,
        };

        assert_eq!(summary(&[]), None);
        assert_eq!(
            summary(&[Unlocked { max_gen: 5 }]),
            Some(GateSummary {
                patched: true,
                missing: false,
                rejected: false,
                max_gen: 5
            })
        );
        assert_eq!(
            summary(&[Unlocked { max_gen: 5 }, Unlocked { max_gen: 3 }]),
            Some(GateSummary {
                patched: true,
                missing: false,
                rejected: false,
                max_gen: 3
            })
        );
        assert_eq!(
            summary(&[PreMultiFrame, Unlocked { max_gen: 5 }, PreMultiFrame]),
            Some(GateSummary {
                patched: true,
                missing: false,
                rejected: false,
                max_gen: 5
            })
        );
        assert_eq!(
            summary(&[Unlocked { max_gen: 5 }, Rejected]),
            Some(held(false, true))
        );
        assert_eq!(
            summary(&[Rejected, Unlocked { max_gen: 5 }]),
            Some(held(false, true))
        );
        assert_eq!(
            summary(&[Unlocked { max_gen: 5 }, GateMissing]),
            Some(held(true, false))
        );
        assert_eq!(
            summary(&[PreMultiFrame]),
            Some(GateSummary {
                patched: false,
                missing: true,
                rejected: false,
                max_gen: 1
            })
        );
        assert_eq!(
            summary(&[GateMissing, Rejected]),
            Some(GateSummary {
                patched: false,
                missing: true,
                rejected: true,
                max_gen: 1
            })
        );

        for s in [
            summary(&[Unlocked { max_gen: 5 }, Rejected]),
            summary(&[Unlocked { max_gen: 5 }, GateMissing]),
        ]
        .into_iter()
        .flatten()
        {
            let cap = effective_max_generated_with(
                1,
                Arch::Ada,
                true,
                false,
                s.patched,
                s.missing,
                s.rejected,
                s.max_gen,
            );
            assert_eq!(cap, 1, "{s:?}");
        }
    }

    #[test]
    fn only_the_newest_loaded_provider_version_decides_the_cap() {
        use ProviderVerdict::{GateMissing, Rejected, Unlocked};
        let current = Some([310, 9, 16, 0]);
        let cached = Some([310, 2, 1, 0]);
        let unlocked = |max_gen| GateSummary {
            patched: true,
            missing: false,
            rejected: false,
            max_gen,
        };

        assert_eq!(
            summarize_providers(&[(current, Unlocked { max_gen: 5 }), (cached, GateMissing)]),
            Some(unlocked(5))
        );
        assert_eq!(
            summarize_providers(&[(cached, Rejected), (current, Unlocked { max_gen: 5 })]),
            Some(unlocked(5))
        );
        assert_eq!(
            summarize_providers(&[
                (current, Unlocked { max_gen: 5 }),
                (cached, Unlocked { max_gen: 2 })
            ]),
            Some(unlocked(5))
        );
        assert_eq!(
            summarize_providers(&[
                (current, Unlocked { max_gen: 5 }),
                (current, Unlocked { max_gen: 3 })
            ]),
            Some(unlocked(3))
        );
        assert_eq!(
            summarize_providers(&[(cached, Unlocked { max_gen: 5 }), (current, GateMissing)]),
            Some(GateSummary {
                patched: false,
                missing: true,
                rejected: false,
                max_gen: 1
            })
        );
        assert_eq!(
            summarize_providers(&[(current, Unlocked { max_gen: 5 }), (None, GateMissing)]),
            Some(GateSummary {
                patched: false,
                missing: true,
                rejected: false,
                max_gen: 5
            })
        );
    }

    #[test]
    fn only_a_gateless_provider_older_than_the_multi_frame_family_is_inert() {
        let missing = |version| ProviderVerdict::of(&PatchOutcome::GateMissing, version);
        assert_eq!(missing(Some([3, 8, 10, 0])), ProviderVerdict::PreMultiFrame);
        assert_eq!(missing(Some([310, 9, 16, 0])), ProviderVerdict::GateMissing);
        assert_eq!(missing(Some([311, 0, 0, 0])), ProviderVerdict::GateMissing);
        assert_eq!(missing(None), ProviderVerdict::GateMissing);
        assert_eq!(
            ProviderVerdict::of(&PatchOutcome::Rejected("x"), None),
            ProviderVerdict::Rejected
        );
        assert_eq!(
            ProviderVerdict::of(
                &PatchOutcome::AlreadyPatched { max_gen: 3 },
                Some([3, 8, 10, 0])
            ),
            ProviderVerdict::Unlocked { max_gen: 3 }
        );
        assert_eq!(
            ProviderVerdict::of(
                &PatchOutcome::Patched {
                    rva: 0x1040,
                    max_gen: 5
                },
                None
            ),
            ProviderVerdict::Unlocked { max_gen: 5 }
        );
    }

    #[test]
    fn the_resource_directory_yields_the_provider_version() {
        let mut pe = build_test_pe(&[(0x1000, IMAGE_SCN_MEM_EXECUTE, &[0x90u8; 0x100])], 0x3000);
        let opt = 0x80 + 24;
        pe[opt + 108..opt + 112].copy_from_slice(&16u32.to_le_bytes());
        pe[opt + 128..opt + 132].copy_from_slice(&0x2000u32.to_le_bytes());
        pe[opt + 132..opt + 136].copy_from_slice(&0x200u32.to_le_bytes());
        let fixed: Vec<u8> = [0xFEEF_04BDu32, 0x0001_0000, (310 << 16) | 9, 16 << 16]
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect();
        pe[0x2040..0x2040 + fixed.len()].copy_from_slice(&fixed);

        let layout = parse_pe_layout(&pe).expect("valid test PE");
        assert_eq!(
            layout.resources,
            Some(ExecSection {
                rva: 0x2000,
                size: 0x200
            })
        );
        assert_eq!(module_version(pe.as_ptr(), &layout), Some([310, 9, 16, 0]));

        let bare = build_test_pe(&[(0x1000, IMAGE_SCN_MEM_EXECUTE, &[0x90u8; 0x100])], 0x3000);
        let bare_layout = parse_pe_layout(&bare).expect("valid test PE");
        assert_eq!(bare_layout.resources, None);
        assert_eq!(module_version(bare.as_ptr(), &bare_layout), None);
    }

    #[test]
    fn status_notes() {
        assert_eq!(
            status_note_with(Arch::Blackwell, false, false, false, false, false, 5),
            None
        );
        assert_eq!(
            status_note_with(Arch::Ada, true, false, false, true, false, 5).as_deref(),
            Some(
                "MFG Unlocker: nvngx_dlssg.dll lacks multi-frame gate (update DLSS-G to 310.7+); held at 2x"
            )
        );
        assert!(
            status_note_with(Arch::Ada, true, false, false, false, true, 5)
                .as_deref()
                .is_some_and(|s| s.contains("rejected"))
        );
        assert_eq!(
            status_note_with(Arch::Ada, true, false, true, false, false, 5).as_deref(),
            Some("Built-in MFG Unlocker active (Ada gate patched, up to 6x).")
        );
        assert_eq!(
            status_note_with(Arch::Ada, true, false, true, false, false, 3).as_deref(),
            Some("Built-in MFG Unlocker active (Ada gate patched, up to 4x).")
        );
        assert!(status_note_with(Arch::Blackwell, true, false, false, false, false, 5).is_some());
        assert!(
            status_note_with(Arch::AmpereTuring, false, true, false, false, false, 5).is_some()
        );
    }
}
