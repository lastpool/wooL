//! What a crash report shows beside the registers: the memory they point to,
//! the stack, and the code. Read on another thread than the one that fell,
//! through the kernel, so that nothing here can fall too; and no lock of
//! Windows' loader is asked for, which the fallen thread may hold.

use std::fmt::Write as _;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use windows_sys::Win32::System::Diagnostics::Debug::CONTEXT;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;

use crate::crash::{diagnostic_read, image_of};

const NAMES: [&str; 17] = [
    "rip", "rsp", "rax", "rbx", "rcx", "rdx", "rsi", "rdi", "rbp", "r8", "r9", "r10", "r11", "r12", "r13", "r14", "r15",
];
/// Of the memory each points to, and of the stack.
const BEHIND: usize = 256;
const STACK: usize = 1024;
/// Read beside what is shown, so that a name cut by its edge is known.
const BESIDE: usize = 64;

/// The registers of the unhandled exception, in the order of [`NAMES`].
static KEPT: [AtomicU64; NAMES.len()] = [const { AtomicU64::new(0) }; NAMES.len()];

/// Whose they are: the first thread that crashed. (Two can together.)
static OWNER: AtomicU32 = AtomicU32::new(0);

/// Keeps them if no other thread's are kept; allocates nothing. Whose are.
pub(crate) fn keep(c: &CONTEXT) -> u32 {
    // SAFETY: takes nothing.
    let me = unsafe { GetCurrentThreadId() };
    if let Err(other) = OWNER.compare_exchange(0, me, Ordering::AcqRel, Ordering::Acquire)
        && other != me
    {
        return other;
    }
    let values = [
        c.Rip, c.Rsp, c.Rax, c.Rbx, c.Rcx, c.Rdx, c.Rsi, c.Rdi, c.Rbp, c.R8, c.R9, c.R10, c.R11, c.R12, c.R13, c.R14, c.R15,
    ];
    for (kept, value) in KEPT.iter().zip(values) {
        kept.store(value, Ordering::Release);
    }
    me
}

/// Names places as `module+rva`, by what the kernel knows of the mapping.
pub(crate) struct Places {
    /// By page: the module's beginning and its name.
    known: Vec<(usize, usize, String)>,
}

impl Places {
    pub(crate) fn new() -> Places {
        Places { known: Vec::new() }
    }

    /// The name of `address`, if it lies in a module.
    pub(crate) fn name(&mut self, address: usize) -> Option<String> {
        let page = address & !0xfff;
        if let Some((_, base, name)) = self.known.iter().find(|k| k.0 == page) {
            return Some(format!("{name}+{:#x}", address - base));
        }
        let (base, name) = image_of(address)?;
        let name = name.to_string();
        self.known.push((page, base, name.clone()));
        Some(format!("{name}+{:#x}", address - base))
    }

    /// The name of `address`, or the bare address.
    pub(crate) fn of(&mut self, address: usize) -> String {
        self.name(address).unwrap_or_else(|| format!("{address:#x}"))
    }
}

/// The eight-byte words from `at` on, `None` where one cannot be read, after
/// `blank` has taken out what names somebody.
fn words(at: usize, bytes: usize, blank: &dyn Fn(&mut [u8])) -> Vec<Option<u64>> {
    let from = at.wrapping_sub(BESIDE);
    let mut read = vec![0; BESIDE + bytes + BESIDE];
    let there: Vec<bool> =
        read.chunks_exact_mut(8).enumerate().map(|(i, word)| diagnostic_read(from.wrapping_add(i * 8), word)).collect();
    blank(&mut read);
    read.chunks_exact(8)
        .zip(there)
        .skip(BESIDE / 8)
        .take(bytes / 8)
        .map(|(word, there)| there.then(|| u64::from_le_bytes(word.try_into().expect("eight bytes"))))
        .collect()
}

fn shown(word: Option<u64>) -> String {
    word.map_or_else(|| "................".into(), |w| format!("{w:016x}"))
}

/// The text of `memory.txt`: numbers, and the names of places in modules.
/// `blank` zeroes what must not be shown in a piece of memory. `None`: no
/// thread has crashed (the run ended itself another way).
pub fn crash_memory(blank: &dyn Fn(&mut [u8])) -> Option<String> {
    let owner = OWNER.load(Ordering::Acquire);
    if owner == 0 {
        return None;
    }
    let registers: Vec<(&str, u64)> = NAMES.iter().zip(&KEPT).map(|(name, kept)| (*name, kept.load(Ordering::Acquire))).collect();
    Some(format!("thread {owner}\n{}", text(&registers, blank)))
}

fn text(registers: &[(&str, u64)], blank: &dyn Fn(&mut [u8])) -> String {
    let mut places = Places::new();
    let mut out = String::from("Words of eight bytes. Names of the user and the PC are zeros. Dots: not readable.\n");
    let of = |name: &str| registers.iter().find(|r| r.0 == name).map_or(0, |r| r.1 as usize);
    let (rip, rsp) = (of("rip"), of("rsp"));
    let _ = write!(out, "\ncode at {}, from 32 bytes before:\n ", places.of(rip));
    for word in words(rip.wrapping_sub(32), 64, &|_| {}) {
        // As bytes, in their order.
        let _ = write!(out, " {}", word.map_or_else(|| "........".into(), |w| w.to_le_bytes().map(|b| format!("{b:02x}")).concat()));
    }
    let _ = writeln!(out, "\n\nstack from rsp {rsp:#x}:");
    for (i, word) in words(rsp, STACK, blank).into_iter().enumerate() {
        let name = word.and_then(|w| places.name(w as usize)).map_or(String::new(), |n| format!("  {n}"));
        let _ = writeln!(out, "  +{:03x} {}{name}", i * 8, shown(word));
    }
    if places.of(rip).ends_with(&format!("+{:#x}", crate::known_ends::ENDED_REQUEST)) {
        // Where the list lies now, which no register says: part 19 (rsi) has
        // its manager's address at +0x10 (`wool_hle::kept_request`).
        let manager = words(of("rsi").wrapping_add(0x10), 8, blank)[0].unwrap_or(0) as usize;
        let list: Vec<String> = words(manager.wrapping_add(0x100), 32, blank).into_iter().map(shown).collect();
        let _ = writeln!(out, "\nthe manager behind rsi {manager:#x}, from +100: its owner; room and count; the list's address; the first\n  {}", list.join(" "));
    }
    let mut seen = vec![rip, rsp];
    for &(name, value) in registers.iter().filter(|r| !matches!(r.0, "rip" | "rsp")) {
        let at = value as usize;
        let _ = write!(out, "\n{name} {value:#x}");
        if let Some(place) = places.name(at) {
            let _ = write!(out, " {place}");
        }
        if seen.contains(&at) {
            out.push_str(": as above\n");
            continue;
        }
        let behind = words(at, BEHIND, blank);
        if behind.iter().all(Option::is_none) {
            out.push_str(": nothing readable\n");
            continue;
        }
        seen.push(at);
        out.push('\n');
        for (i, row) in behind.chunks(4).enumerate() {
            let row: Vec<String> = row.iter().map(|w| shown(*w)).collect();
            let _ = writeln!(out, "  +{:02x} {}", i * 32, row.join(" "));
        }
        for (i, word) in behind.iter().enumerate() {
            if let Some(place) = word.and_then(|w| places.name(w as usize)) {
                let _ = writeln!(out, "  +{:02x} is {place}", i * 8);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_memory_behind_a_register_is_shown_as_words_with_places_named() {
        let here = the_memory_behind_a_register_is_shown_as_words_with_places_named as *const () as u64;
        let held: Vec<u64> = (0..64).map(|i| if i == 3 { here } else { 0x1000 + i }).collect();
        let stack: Vec<u64> = (0..STACK as u64 / 8 + 16).map(|i| if i == 2 { here } else { i }).collect();
        let registers =
            [("rip", here), ("rsp", stack.as_ptr() as u64), ("rax", 0), ("rcx", held.as_ptr() as u64), ("rdx", held.as_ptr() as u64)];
        let text = text(&registers, &|_| {});
        let place = Places::new().of(here as usize);
        assert!(place.contains(".exe+0x"), "{place}");
        assert!(text.contains(&format!("code at {place}")), "{text}");
        assert!(text.contains(&format!("\n  +010 {here:016x}  {place}\n")), "{text}");
        assert!(text.contains("\n  +3f8 000000000000007f\n") && !text.contains("+400"), "{text}");
        assert!(text.contains("\nrax 0x0: nothing readable\n"), "{text}");
        assert!(text.contains(&format!("\n  +00 0000000000001000 0000000000001001 0000000000001002 {here:016x}\n")), "{text}");
        assert!(text.contains(&format!("\n  +18 is {place}\n")) && text.contains("\n  +e0 000000000000101c "), "{text}");
        assert!(text.contains(&format!("\nrdx {:#x}: as above\n", held.as_ptr() as u64)), "{text}");
    }

    /// Two crash together, in a process of their own: the registers stay those
    /// of the first, and each is told whose they are.
    #[test]
    fn the_registers_kept_are_the_first_threads() {
        const CHILD: &str = "WOOL_TEST_TWO_CRASH";
        if std::env::var_os(CHILD).is_none() {
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "crash_memory::tests::the_registers_kept_are_the_first_threads"])
                .env(CHILD, "1")
                .output()
                .unwrap();
            assert!(output.status.success(), "{output:?}");
            return;
        }
        assert_eq!(crash_memory(&|_| {}), None);
        // SAFETY: zero is valid for a CONTEXT.
        let mut context: CONTEXT = unsafe { std::mem::zeroed() };
        context.Rbx = 0x1111;
        let first = keep(&context);
        let other = std::thread::spawn(move || {
            // SAFETY: as above.
            let mut context: CONTEXT = unsafe { std::mem::zeroed() };
            context.Rbx = 0x2222;
            keep(&context)
        });
        assert_eq!(other.join().unwrap(), first);
        let text = crash_memory(&|_| {}).unwrap();
        assert!(text.starts_with(&format!("thread {first}\n")) && text.contains("rbx 0x1111") && !text.contains("0x2222"), "{text}");
        context.Rbx = 0x3333;
        assert_eq!(keep(&context), first, "the same thread again");
        assert!(crash_memory(&|_| {}).unwrap().contains("rbx 0x3333"));
    }

    #[test]
    fn a_name_is_taken_out_also_at_the_edge_and_the_edge_of_memory_is_no_harm() {
        // Its first half before what is shown.
        let mut held = vec![b'.'; 512];
        held[BESIDE + 60..][..8].copy_from_slice(b"ABCDEFGH");
        let blank = |bytes: &mut [u8]| {
            while let Some(at) = bytes.windows(8).position(|w| w == b"ABCDEFGH") {
                bytes[at..at + 8].fill(0);
            }
        };
        let at = held.as_ptr() as usize + BESIDE + 64;
        assert_eq!(words(at, 16, &blank)[0], Some(u64::from_le_bytes(*b"\0\0\0\0....")));
        assert_eq!(words(at, 16, &|_| {})[0], Some(u64::from_le_bytes(*b"EFGH....")));
        for at in [0, 8, usize::MAX - 7, usize::MAX - 200] {
            assert!(words(at, BEHIND, &blank).iter().all(Option::is_none), "{at:#x}");
        }
    }
}
