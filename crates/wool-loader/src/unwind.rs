//! The frames of a thread, without Windows' unwinder.
//!
//! A report walks threads that run on meanwhile: a module may be unloaded
//! under the walk, and a wrong address may lead anywhere. Windows' lookup and
//! unwinder read a module's tables and the stack as they are, and a read that
//! faults there ends the program the report is about. Here every read goes
//! through the kernel, which fails instead ([`diagnostic_read`]), or from a
//! copy of the stack ([`Walker::walk`]'s `stack`), and no lock of Windows is
//! taken: a thread that stands for good may hold it. The worst a walk can do
//! is to name a wrong frame.
//!
//! The rules are those of the x64 exception handling documentation, and where
//! that is silent (what counts as an epilogue) what Windows does: the tests
//! hold the two together over every function of the system's modules.

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use windows_sys::Win32::System::Diagnostics::Debug::CONTEXT;
use windows_sys::Win32::System::Memory::{MEM_FREE, MEM_IMAGE, MEMORY_BASIC_INFORMATION, VirtualQuery};

use crate::crash::{MAX_FRAMES, diagnostic_bytes, diagnostic_read};

/// An entry of a function table: where the function begins and ends, and its
/// unwind information, all from its module's base.
type Entry = [u32; 3];

const RSP: usize = 4;
/// Entries chained to one another at most.
const CHAINED: usize = 32;

/// The entry at `address`.
fn entry_at(address: usize) -> Option<Entry> {
    let bytes: [u8; 12] = diagnostic_bytes(address)?;
    Some(std::array::from_fn(|i| u32::from_le_bytes(std::array::from_fn(|b| bytes[i * 4 + b]))))
}

fn word(address: usize) -> Option<u32> {
    diagnostic_bytes(address).map(u32::from_le_bytes)
}

/// A module, and the function table its headers name.
#[derive(Clone, Copy)]
struct Module {
    base: usize,
    end: usize,
    table: usize,
    entries: usize,
}

impl Module {
    const NONE: Module = Module { base: 0, end: 0, table: 0, entries: 0 };

    fn at(base: usize) -> Option<Module> {
        let headers = base.checked_add(word(base.checked_add(0x3C)?)? as usize)?;
        if word(headers)? != u32::from_le_bytes(*b"PE\0\0") {
            return None;
        }
        // The optional header's size of the image, and its exception directory.
        let end = base.checked_add(word(headers + 24 + 56)? as usize)?;
        let directory = headers + 24 + 112 + 3 * 8;
        let (table, size) = (word(directory)? as usize, word(directory + 4)? as usize);
        Some(Module { base, end, table: base.checked_add(table)?, entries: size / 12 })
    }

    /// The entry of the function at `rva`; `Some(None)`: there is none there.
    fn entry(&self, rva: u32) -> Option<Option<Entry>> {
        let (mut from, mut to) = (0, self.entries);
        while from < to {
            let middle = (from + to) / 2;
            let entry = entry_at(self.table + middle * 12)?;
            if rva < entry[0] {
                to = middle;
            } else if rva >= entry[1] {
                from = middle + 1;
            } else {
                return shared(self.base, entry).map(Some);
            }
        }
        Some(None)
    }
}

/// `entry`, or the one whose information it shares.
fn shared(base: usize, entry: Entry) -> Option<Entry> {
    if entry[2] & 1 == 0 { Some(entry) } else { entry_at(base.checked_add(entry[2] as usize - 1)?) }
}

/// Function tables of ours for code we make, two entries each: the address of
/// each table, which lies in the page its entries count from.
static OURS: [AtomicU64; 1024] = [const { AtomicU64::new(0) }; 1024];
static OURS_MADE: AtomicUsize = AtomicUsize::new(0);

/// Two entries at `table` tell code of the same page; they stay for good.
pub(crate) fn note_table(table: u64) {
    if let Some(slot) = OURS.get(OURS_MADE.fetch_add(1, Ordering::Relaxed)) {
        slot.store(table, Ordering::Release);
    }
}

fn entry_of_ours(pc: usize) -> Option<(usize, Entry)> {
    let page = pc & !0xFFF;
    let made = OURS_MADE.load(Ordering::Relaxed).min(OURS.len());
    OURS[..made]
        .iter()
        .map(|table| table.load(Ordering::Acquire) as usize)
        .filter(|&table| table != 0 && table & !0xFFF == page)
        .flat_map(|table| [table, table + 12])
        .filter_map(entry_at)
        .find(|entry| (entry[0]..entry[1]).contains(&((pc - page) as u32)))
        .map(|entry| (page, entry))
}

/// What one unwind information says.
struct Info {
    version: u8,
    prologue: u8,
    /// The frame register (0: none), and how far under it the frame begins.
    register: usize,
    under: u64,
    codes: [u8; 512],
    count: usize,
    chained: Option<Entry>,
}

impl Info {
    fn at(base: usize, entry: Entry) -> Option<Info> {
        let at = base.checked_add(entry[2] as usize)?;
        let [head, prologue, count, frame]: [u8; 4] = diagnostic_bytes(at)?;
        let mut info = Info {
            version: head & 7,
            prologue,
            register: usize::from(frame & 0x0F),
            under: u64::from(frame >> 4) * 16,
            codes: [0; 512],
            count: usize::from(count),
            chained: None,
        };
        if !matches!(info.version, 1 | 2) || count != 0 && !diagnostic_read(at + 4, &mut info.codes[..usize::from(count) * 2]) {
            return None;
        }
        if head >> 3 & 4 != 0 {
            info.chained = Some(entry_at(at + 4 + usize::from(count).next_multiple_of(2) * 2)?);
        }
        Some(info)
    }

    fn slot(&self, i: usize) -> Option<u64> {
        (i < self.count).then(|| u64::from(u16::from_le_bytes([self.codes[i * 2], self.codes[i * 2 + 1]])))
    }

    /// Each operation: how far into the prologue it is done, its number, its
    /// four bits, and the word or two after it.
    fn operations(&self) -> impl Iterator<Item = Option<(u32, u8, usize, u64)>> + '_ {
        let mut i = 0;
        std::iter::from_fn(move || {
            let [done, code] = (i < self.count).then(|| [self.codes[i * 2], self.codes[i * 2 + 1]])?;
            let (operation, bits) = (code & 0x0F, usize::from(code >> 4));
            let next = || self.slot(i + 1);
            let far = || Some(self.slot(i + 1)? | self.slot(i + 2)? << 16);
            let (slots, after) = match (operation, bits) {
                (1, 0) => (2, next().map(|n| n * 8)),
                (4, _) => (2, next().map(|n| n * 8)),
                (8, _) => (2, next().map(|n| n * 16)),
                (1 | 5 | 9, _) => (3, far()),
                (0 | 2 | 3 | 6 | 10, _) => (1, Some(0)),
                _ => (1, None),
            };
            // One that is not known, or cut short, ends the walk.
            i = if after.is_some() { i + slots } else { self.count };
            Some(after.map(|after| (u32::from(done), operation, bits, after)))
        })
    }

    /// Whether `rva` is in one of the epilogues that information of the
    /// second version names.
    fn names_epilogue(&self, entry: Entry, rva: u32) -> bool {
        let mut size = None;
        for (low, _, bits, _) in self.operations().flatten().take_while(|o| o.1 == 6) {
            let from = match size {
                None => {
                    size = Some(low);
                    if bits & 1 == 0 {
                        continue;
                    }
                    low
                }
                Some(_) if low | (bits as u32) << 8 == 0 => continue,
                Some(_) => low | (bits as u32) << 8,
            };
            let begins = entry[1].wrapping_sub(from);
            if rva >= begins && rva - begins < size.unwrap_or(0) {
                return true;
            }
        }
        false
    }
}

/// Where a thread stands: its general registers by the processor's numbers.
#[derive(Clone, Copy)]
struct Registers {
    general: [u64; 16],
    pc: u64,
}

impl Registers {
    fn of(c: &CONTEXT) -> Registers {
        Registers {
            general: [
                c.Rax, c.Rcx, c.Rdx, c.Rbx, c.Rsp, c.Rbp, c.Rsi, c.Rdi, c.R8, c.R9, c.R10, c.R11, c.R12, c.R13, c.R14, c.R15,
            ],
            pc: c.Rip,
        }
    }

    fn pop(&mut self, stack: &impl Fn(u64) -> Option<u64>) -> Option<u64> {
        let value = stack(self.general[RSP])?;
        self.general[RSP] = self.general[RSP].wrapping_add(8);
        Some(value)
    }

    /// Into the `register`; as Windows does it, the stack pointer's own too
    /// is moved on after it.
    fn pop_into(&mut self, register: usize, stack: &impl Fn(u64) -> Option<u64>) -> Option<()> {
        self.general[register] = stack(self.general[RSP])?;
        self.general[RSP] = self.general[RSP].wrapping_add(8);
        Some(())
    }
}

/// A pop at the head of `code`: its register and its length.
fn pop(code: &[u8]) -> Option<(usize, usize)> {
    match *code {
        [b @ 0x58..=0x5F, ..] => Some((usize::from(b & 7), 1)),
        [rex @ 0x40..=0x4F, b @ 0x58..=0x5F, ..] => Some((usize::from((rex & 1) << 3 | b & 7), 2)),
        _ => None,
    }
}

/// How an epilogue ends.
#[derive(Clone, Copy, PartialEq)]
enum Ends {
    Return,
    /// By going on at this place of the module.
    Jump(u32),
    /// The end of an interrupt.
    Interrupt,
}

/// The epilogue from `code` on, at `rva`: what the stack pointer is set to or
/// moved by, the length of that, and how it ends. As Windows tells one: the
/// frame given back at most once, pops, and a return or a jump.
fn epilogue(code: &[u8; 48], rva: u32, register: usize) -> Option<(Option<(bool, i32)>, usize, Ends)> {
    let near = |i: usize| i32::from(code[i] as i8);
    let far = |i: usize| i32::from_le_bytes(std::array::from_fn(|b| code[i + b]));
    let (frame, first) = match *code {
        [0x48, 0x83, 0xC4, ..] => (Some((false, near(3))), 4),
        [0x48, 0x81, 0xC4, ..] => (Some((false, far(3))), 7),
        [rex @ (0x48 | 0x49), 0x8D, to, ..] if register != 0 && usize::from((rex & 1) << 3 | to & 7) == register => {
            match to & 0xF8 {
                0x60 => (Some((true, near(3))), 4),
                0xA0 => (Some((true, far(3))), 7),
                _ => (None, 0),
            }
        }
        _ => (None, 0),
    };
    let mut at = first;
    while let Some((_, length)) = pop(&code[at..]) {
        at += length;
        // (No epilogue has more pops than there are registers.)
        if at > 40 {
            return None;
        }
    }
    let to = |length: usize, by: i32| rva.wrapping_add((at + length) as u32).wrapping_add_signed(by);
    let ends = match code[at..] {
        [0xC3 | 0xC2, ..] | [0xF3, 0xC3, ..] => Ends::Return,
        [0xCF, ..] | [0x48, 0xCF, ..] => Ends::Interrupt,
        [0xEB, ..] => Ends::Jump(to(2, near(at + 1))),
        [0xE9, ..] => Ends::Jump(to(5, far(at + 1))),
        [0xFF, 0x25, ..] => Ends::Return,
        [0x48..=0x4F, 0xFF, m, ..] if m & 0x38 == 0x20 => Ends::Return,
        _ => return None,
    };
    Some((frame, first, ends))
}

/// Walks threads; keeps the modules it has met.
pub(crate) struct Walker {
    modules: [Module; 24],
    met: usize,
}

impl Walker {
    pub(crate) fn new() -> Walker {
        Walker { modules: [Module::NONE; 24], met: 0 }
    }

    /// The module whose image is at `pc`: `Some(None)` where there is none.
    fn module(&mut self, pc: usize) -> Option<Option<Module>> {
        if let Some(module) = self.modules.iter().find(|m| m.base <= pc && pc < m.end) {
            return Some(Some(*module));
        }
        // SAFETY: a zeroed MEMORY_BASIC_INFORMATION is valid; the call asks
        // the kernel and reads nothing at `pc`.
        let (known, info) = unsafe {
            let mut info: MEMORY_BASIC_INFORMATION = std::mem::zeroed();
            (VirtualQuery(pc as *const _, &mut info, size_of_val(&info)), info)
        };
        if known == 0 || info.State == MEM_FREE || info.Type != MEM_IMAGE {
            return Some(None);
        }
        let module = Module::at(info.AllocationBase as usize)?;
        self.modules[self.met % self.modules.len()] = module;
        self.met += 1;
        Some(Some(module))
    }

    /// The function at `pc` and what it counts from; `Some(None)`: code
    /// without a table, a leaf. `None`: what tells it cannot be read.
    fn function(&mut self, pc: u64) -> Option<Option<(usize, Entry)>> {
        let pc = pc as usize;
        match self.module(pc)? {
            Some(module) => Some(module.entry((pc - module.base) as u32)?.map(|entry| (module.base, entry))),
            None => Some(entry_of_ours(pc)),
        }
    }

    /// One call up. `None` where the walk ends.
    fn step(&mut self, r: &mut Registers, stack: &impl Fn(u64) -> Option<u64>) -> Option<()> {
        let Some((base, entry)) = self.function(r.pc)? else {
            r.pc = r.pop(stack)?;
            return Some(());
        };
        self.up(base, entry, r, stack)
    }

    /// One call up from the function of `entry`.
    fn up(&mut self, base: usize, entry: Entry, r: &mut Registers, stack: &impl Fn(u64) -> Option<u64>) -> Option<()> {
        let rva = (r.pc as usize).wrapping_sub(base) as u32;
        let info = Info::at(base, entry)?;
        if let Some(code) = self.epilogue(base, entry, rva, &info) {
            let (frame, first, ends) = epilogue(&code, rva, info.register)?;
            if let Some((by_register, by)) = frame {
                let from = if by_register { info.register } else { RSP };
                r.general[RSP] = r.general[from].wrapping_add_signed(i64::from(by));
            }
            let mut at = first;
            while let Some((register, length)) = pop(&code[at..]) {
                r.pop_into(register, stack)?;
                at += length;
            }
            // (One that serves an interrupt gives back its frame, whichever way it goes.)
            if ends == Ends::Interrupt || info.version == 2 && info.operations().flatten().any(|o| o.1 == 10) {
                return interrupted(r, r.general[RSP], stack);
            }
            r.pc = r.pop(stack)?;
            return Some(());
        }
        let far = rva.wrapping_sub(entry[0]);
        let set = far >= u32::from(info.prologue)
            || info.chained.is_some()
            || info.operations().flatten().any(|(done, operation, ..)| operation == 3 && far >= done);
        let frame = if info.register != 0 && set { r.general[info.register].wrapping_sub(info.under) } else { r.general[RSP] };
        let (mut entry, mut info) = (entry, info);
        for _ in 0..CHAINED {
            let far = rva.wrapping_sub(entry[0]);
            let mut interrupt = None;
            for operation in info.operations() {
                let (done, operation, bits, after) = operation?;
                if far < done {
                    continue;
                }
                match operation {
                    0 => r.pop_into(bits, stack)?,
                    1 => r.general[RSP] = r.general[RSP].wrapping_add(after),
                    2 => r.general[RSP] = r.general[RSP].wrapping_add(bits as u64 * 8 + 8),
                    3 => r.general[RSP] = r.general[info.register].wrapping_sub(info.under),
                    4 | 5 => r.general[bits] = stack(frame.wrapping_add(after))?,
                    10 => interrupt = Some(r.general[RSP].wrapping_add(if bits == 0 { 0 } else { 8 })),
                    _ => {}
                }
            }
            if let Some(at) = interrupt {
                return interrupted(r, at, stack);
            }
            let Some(parent) = info.chained else {
                r.pc = r.pop(stack)?;
                return Some(());
            };
            (entry, info) = (parent, Info::at(base, parent)?);
        }
        None
    }

    /// The code from `rva` on, if it is an epilogue's.
    fn epilogue(&mut self, base: usize, entry: Entry, rva: u32, info: &Info) -> Option<[u8; 48]> {
        if info.version == 2 && !info.names_epilogue(entry, rva) {
            return None;
        }
        // The next page may be missing: what is left of this one first.
        let mut code = [0; 48];
        let pc = base + rva as usize;
        let here = (0x1000 - (pc & 0xFFF)).min(code.len());
        if !diagnostic_read(pc, &mut code[..here]) {
            return None;
        }
        if here < code.len() && !diagnostic_read(pc + here, &mut code[here..]) {
            code[here..].fill(0);
        }
        let (_, _, ends) = epilogue(&code, rva, info.register)?;
        let really = match ends {
            Ends::Return => true,
            Ends::Interrupt => info.version == 2,
            Ends::Jump(to) if (entry[0]..entry[1]).contains(&to) => to == entry[0] && info.chained.is_none(),
            // Out of this part of the function: out of the function, or to its beginning.
            Ends::Jump(to) => {
                let first = primary(base, entry)?;
                match self.function((base + to as usize) as u64)? {
                    Some((there, other)) if there == base && primary(base, other)? == first => to == first[0],
                    _ => true,
                }
            }
        };
        really.then_some(code)
    }

    /// Calls `frame_at` with the number and the address of each frame of the
    /// thread at `context`, from where it stands outwards. `stack` gives the
    /// eight bytes at an address of its stack, or nothing outside it.
    pub(crate) fn walk(&mut self, context: &CONTEXT, stack: impl Fn(u64) -> Option<u64>, mut frame_at: impl FnMut(usize, u64)) {
        let mut r = Registers::of(context);
        frame_at(0, r.pc);
        for i in 1..MAX_FRAMES {
            if self.step(&mut r, &stack).is_none() || r.pc == 0 {
                break;
            }
            frame_at(i, r.pc);
        }
    }
}

/// Back from the interrupt whose frame is at `at`.
fn interrupted(r: &mut Registers, at: u64, stack: &impl Fn(u64) -> Option<u64>) -> Option<()> {
    r.pc = stack(at)?;
    r.general[RSP] = stack(at.wrapping_add(24))?;
    Some(())
}

/// The first entry of the function that `entry` is a part of.
fn primary(base: usize, mut entry: Entry) -> Option<Entry> {
    for _ in 0..CHAINED {
        match Info::at(base, entry)?.chained {
            Some(parent) => entry = parent,
            None => return Some(entry),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::Foundation::FreeLibrary;
    use windows_sys::Win32::System::Diagnostics::Debug::{RtlLookupFunctionEntry, RtlVirtualUnwind};
    use windows_sys::Win32::System::LibraryLoader::LoadLibraryW;

    /// A stack whose words point into its first half, so that what is loaded
    /// from it can be read through again.
    struct Stack(Vec<u128>);

    impl Stack {
        const BYTES: usize = 1 << 20;

        fn new() -> Stack {
            let mut words = vec![0u128; Self::BYTES / 16];
            let start = words.as_ptr() as u64;
            for (i, pair) in words.iter_mut().enumerate() {
                let word = |n: u64| u128::from(start + (n * 40) % (Self::BYTES as u64 / 2) & !7);
                *pair = word(i as u64 * 2 + 1) << 64 | word(i as u64 * 2);
            }
            Stack(words)
        }

        fn start(&self) -> u64 {
            self.0.as_ptr() as u64
        }

        fn word(&self, at: u64) -> Option<u64> {
            let from = at.checked_sub(self.start())? as usize;
            let bytes = Self::BYTES - 8;
            // SAFETY: eight bytes inside the vector.
            (from <= bytes).then(|| unsafe { ((self.start() as usize + from) as *const u64).read_unaligned() })
        }

        fn registers(&self, pc: u64) -> Registers {
            let mut general = std::array::from_fn(|i| self.start() + 0x4000 + 0x100 * i as u64);
            general[RSP] = self.start() + 0x2000;
            Registers { general, pc }
        }
    }

    fn load(name: &str) -> usize {
        let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
        // SAFETY: a module of the system.
        let module = unsafe { LoadLibraryW(wide.as_ptr()) } as usize;
        assert_ne!(module, 0, "{name}");
        module
    }

    /// Where Windows goes from `r` by `entry`: it reads what we have read.
    fn windows(base: usize, entry: Entry, r: &Registers) -> Registers {
        #[repr(C, align(16))]
        struct Aligned(CONTEXT);
        // SAFETY: zeroed is a valid CONTEXT.
        let mut c = Aligned(unsafe { std::mem::zeroed() });
        let g = r.general;
        (c.0.Rax, c.0.Rcx, c.0.Rdx, c.0.Rbx, c.0.Rsp, c.0.Rbp, c.0.Rsi, c.0.Rdi) = (g[0], g[1], g[2], g[3], g[4], g[5], g[6], g[7]);
        (c.0.R8, c.0.R9, c.0.R10, c.0.R11, c.0.R12, c.0.R13, c.0.R14, c.0.R15) = (g[8], g[9], g[10], g[11], g[12], g[13], g[14], g[15]);
        c.0.Rip = r.pc;
        let (mut data, mut frame) = (std::ptr::null_mut(), 0);
        // SAFETY: the entry is of the loaded module at `base`; the same step
        // of ours stayed inside the stack.
        unsafe {
            RtlVirtualUnwind(0, base as u64, r.pc, entry.as_ptr().cast(), &mut c.0, &mut data, &mut frame, std::ptr::null_mut());
        }
        Registers::of(&c.0)
    }

    /// Every function of the system's modules: the same entry is found, and
    /// from every place in it that is looked at the same frame above it.
    #[test]
    fn every_function_of_the_system_is_walked_as_windows_walks_it() {
        let stack = Stack::new();
        for name in ["ntdll.dll", "kernel32.dll", "kernelbase.dll", "ucrtbase.dll", "user32.dll"] {
            let base = load(name);
            let mut walker = Walker::new();
            let module = walker.module(base).unwrap().unwrap();
            assert_eq!(module.base, base);
            assert!(module.entries > 500, "{name}: {}", module.entries);
            let (mut same, mut ended) = (0u32, 0u32);
            for i in 0..module.entries {
                let own = entry_at(module.table + i * 12).unwrap();
                let info = Info::at(base, shared(base, own).unwrap()).unwrap_or_else(|| panic!("{name} {own:#x?}"));
                let length = own[1] - own[0];
                let mut places: Vec<u32> = info.operations().map(|o| o.expect("a known operation").0).chain([0]).collect();
                // (Information of the second version says where the epilogues
                // are, and Windows takes a place inside an instruction there
                // for the one before it: only true places are asked of it.)
                if info.version == 1 {
                    places.extend([length / 2, length - 1]);
                    if i % 32 == 0 {
                        places.extend(0..length.min(2000));
                    }
                }
                for place in places.into_iter().filter(|&p| p < length) {
                    let pc = (base + (own[0] + place) as usize) as u64;
                    let (there, entry) = walker.function(pc).unwrap().unwrap();
                    let mut found = 0;
                    // SAFETY: a lookup in a loaded module.
                    let theirs = unsafe { RtlLookupFunctionEntry(pc, &mut found, std::ptr::null_mut()) };
                    assert_eq!((there as u64, Some(entry)), (found, entry_at(theirs as usize)), "{name} {pc:#x}");
                    let before = stack.registers(pc);
                    let mut r = before;
                    if walker.up(base, entry, &mut r, &|at| stack.word(at)).is_none() {
                        ended += 1;
                        continue;
                    }
                    let w = windows(base, entry, &before);
                    assert_eq!((r.pc, r.general), (w.pc, w.general), "{name}+{:#x}, {place:#x} into {entry:#x?}", own[0] + place);
                    same += 1;
                }
            }
            println!("{name}: {same} places alike, {ended} not walked");
            assert!(ended * 200 < same, "{name}: {ended} of {same} not walked");
        }
    }

    /// Between two functions there is none, as Windows has it.
    #[test]
    fn code_without_an_entry_is_a_leaf() {
        let base = load("ntdll.dll");
        let mut walker = Walker::new();
        let module = walker.module(base).unwrap().unwrap();
        let entries: Vec<Entry> = (0..module.entries).map(|i| entry_at(module.table + i * 12).unwrap()).collect();
        let gap = entries.windows(2).find(|w| w[0][1] < w[1][0]).expect("a gap")[0][1];
        assert_eq!(walker.function((base + gap as usize) as u64), Some(None));
        // No module at all: nothing mapped, and our own heap.
        assert_eq!(walker.function(0x1000), Some(None));
        let heap = Box::new(0u64);
        assert_eq!(walker.function(&raw const *heap as u64), Some(None));
    }

    /// Unwind information as in an image.
    fn info(codes: &[u16], frame: u8, chained: Option<Entry>) -> Vec<u8> {
        let mut bytes = vec![1 | if chained.is_some() { 4 << 3 } else { 0 }, 0, codes.len() as u8, frame];
        bytes.extend(codes.iter().flat_map(|c| c.to_le_bytes()));
        bytes.resize(4 + codes.len().next_multiple_of(2) * 2, 0);
        bytes.extend(chained.into_iter().flatten().flat_map(u32::to_le_bytes));
        bytes
    }

    /// Two pages that begin at a page's edge: a function at 0x800, `parts` of
    /// unwind information at 0x100, 0x200, ...
    fn image(parts: &[Vec<u8>]) -> (Vec<u8>, usize) {
        let mut room = vec![0x90u8; 0x3000];
        let base = (room.as_ptr() as usize).next_multiple_of(0x1000);
        let from = base - room.as_ptr() as usize;
        for (i, part) in parts.iter().enumerate() {
            room[from + (i + 1) * 0x100..][..part.len()].copy_from_slice(part);
        }
        (room, base)
    }

    const ENTRY: Entry = [0x800, 0x900, 0x100];
    const LARGE: u16 = 0x11 << 8;
    const SET_FRAME: u16 = 3 << 8;
    const PUSH_RBX: u16 = 0x30 << 8;

    fn up(base: usize, entry: Entry, stack: &Stack, change: impl Fn(&mut Registers)) -> Option<Registers> {
        let mut r = stack.registers(base as u64 + 0x8C0);
        change(&mut r);
        Walker::new().up(base, entry, &mut r, &|at| stack.word(at)).map(|()| r)
    }

    #[test]
    fn what_would_be_read_outside_the_stack_ends_the_walk() {
        let stack = Stack::new();
        for size in [Stack::BYTES as u32, 0x4000_0000, 0xFFFF_FFF0] {
            let (_room, base) = image(&[info(&[LARGE, size as u16, (size >> 16) as u16], 0, None)]);
            assert!(up(base, ENTRY, &stack, |_| {}).is_none(), "{size:#x}");
        }
        // One that fits is walked past, to the word after it.
        let (_room, base) = image(&[info(&[LARGE, 0x1000, 0, PUSH_RBX], 0, None)]);
        let r = up(base, ENTRY, &stack, |_| {}).unwrap();
        let from = stack.start() + 0x3000;
        assert_eq!((r.general[3], r.pc, r.general[RSP]), (stack.word(from).unwrap(), stack.word(from + 8).unwrap(), from + 16));
        // A frame register that only the entry it is chained to names.
        let parent = [0x800, 0x880, 0x200];
        let (_room, base) = image(&[info(&[], 0, Some(parent)), info(&[SET_FRAME, PUSH_RBX], 11, None)]);
        for wild in [0, 8, stack.start() - 1, stack.start() + Stack::BYTES as u64, u64::MAX - 7] {
            assert!(up(base, ENTRY, &stack, |r| r.general[11] = wild).is_none(), "{wild:#x}");
        }
        let r = up(base, ENTRY, &stack, |r| r.general[11] = stack.start() + 0x800).unwrap();
        assert_eq!(r.general[RSP], stack.start() + 0x810);
    }

    #[test]
    fn information_that_goes_round_or_is_none_ends_the_walk() {
        let stack = Stack::new();
        let cut = info(&[LARGE], 0, None);
        let (_room, base) = image(&[info(&[], 0, Some(ENTRY)), vec![7, 0, 0, 0], info(&[0x0F << 8], 0, None), cut]);
        for (what, at) in [("round", 0x100), ("version", 0x200), ("code", 0x300), ("cut short", 0x400), ("nothing there", 0xF000_0000)] {
            assert!(up(base, [0x800, 0x900, at], &stack, |_| {}).is_none(), "{what}");
        }
    }

    /// The table of a thunk of ours, which lies in the thunk's page.
    #[test]
    fn code_of_ours_is_found_by_the_table_it_has_told() {
        let (mut room, base) = image(&[]);
        let from = base - room.as_ptr() as usize + 0xF00;
        let entries = [ENTRY, [0x900, 0x901, 0x200]];
        for (i, word) in entries.iter().flatten().enumerate() {
            room[from + i * 4..][..4].copy_from_slice(&word.to_le_bytes());
        }
        let mut walker = Walker::new();
        assert_eq!(walker.function(base as u64 + 0x850), Some(None));
        note_table(base as u64 + 0xF00);
        assert_eq!(walker.function(base as u64 + 0x850), Some(Some((base, ENTRY))));
        assert_eq!(walker.function(base as u64 + 0x900), Some(Some((base, entries[1]))));
        assert_eq!(walker.function(base as u64 + 0x901), Some(None));
    }

    /// A module that goes at any moment of the walk, also one met before.
    #[test]
    fn a_module_that_has_gone_ends_the_walk() {
        // One nothing here loads.
        let base = load("sfc_os.dll");
        let mut walker = Walker::new();
        let module = walker.module(base).unwrap().unwrap();
        let entry = entry_at(module.table).unwrap();
        let pc = base as u64 + u64::from(entry[0]);
        assert_eq!(walker.function(pc), Some(Some((base, entry))));
        // SAFETY: loaded above.
        unsafe { FreeLibrary(base as _) };
        assert_eq!(diagnostic_bytes::<1>(base), None, "it has gone");
        let stack = Stack::new();
        let mut r = stack.registers(pc);
        // Its table, and with the entry already in hand its information.
        assert_eq!(walker.function(pc), None);
        assert!(walker.up(base, entry, &mut r, &|at| stack.word(at)).is_none());
        assert!(Module::at(base).is_none());
    }

    /// The calling thread's own frames, against Windows' capture of them.
    #[test]
    fn this_thread_is_walked_to_where_it_began() {
        use windows_sys::Win32::System::Diagnostics::Debug::{RtlCaptureContext, RtlCaptureStackBackTrace};
        #[repr(C, align(16))]
        struct Aligned(CONTEXT);
        // SAFETY: zeroed is a valid CONTEXT; the capture fills it.
        let mut c = Aligned(unsafe { std::mem::zeroed() });
        let mut theirs = [std::ptr::null_mut(); MAX_FRAMES];
        // SAFETY: as above; the array's length is passed.
        let n = unsafe {
            RtlCaptureContext(&mut c.0);
            RtlCaptureStackBackTrace(1, theirs.len() as u32, theirs.as_mut_ptr(), std::ptr::null_mut())
        };
        let mut ours = Vec::new();
        Walker::new().walk(&c.0, |at| diagnostic_bytes(at as usize).map(u64::from_le_bytes), |_, pc| ours.push(pc));
        let theirs: Vec<u64> = theirs[..usize::from(n)].iter().map(|&pc| pc as u64).collect();
        assert!(theirs.len() > 5);
        assert_eq!(ours[1..=theirs.len()], theirs[..]);
    }
}
