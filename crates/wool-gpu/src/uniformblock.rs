//! The uniform block of the programs translated with one (`wool_shader::emit::uniform_block`,
//! `WOOL_UNIFORM_BLOCK=1`, by hash): what the host puts in it at a bind, and the check that it
//! holds what the program's code without a block would read.
//!
//! Such a program reads each view it loads from a fixed place of a table through dwords of a
//! root constant view (`wool_shader::emit::SLOT_BLOCK`): the view's heap slot, inside the
//! heap already, and for a raw view the byte its bytes begin at. Without the block every lane
//! reads the entry's word from the stage's list (`t<SLOT_TABLES>`), tests its top bit, picks
//! the heap view's slot or the word, bounds it, and reads the view's shift from the table of
//! shifts (`t<SLOT_SHIFTS>`). The words are the host's own, worked out at the bind from the
//! lists it built for that bind ([`fill`]): no title memory is read for them, so nothing in
//! them waits for the title's bytes to be final.
//!
//! The tables' constant views such a program reads are root constant views of their bytes
//! (`wool_shader::emit::SLOT_BLOCK_VIEWS`), bound at the place the list's build gave the view
//! (`crate::draw`, `table_constants`), which is placed once: where the list's word names the
//! constants in the fed heap, in its card buffer at that offset if it is on 256 bytes
//! ([`View::InPlace`]), else in scratch memory filled as a view outside the fed heap is
//! ([`View::Copied`]), once a host list for the same constants ([`View::Shared`]: every such
//! fill of a list reads the title's bytes when the list closes or is submitted, so the binds
//! of one list read the same bytes); where the build made a place of its own (a copy on the card of what
//! flights write or the card owns, a piece's bytes, scratch memory filled at the list's close
//! or submission), at that place, which the bind's state keeps with the word
//! ([`View::Placed`]). Only a view whose place is not found so is placed again
//! ([`View::Again`]).
//!
//! What the binds cost is counted and said with the frame line ([`line`]): binds, dwords
//! filled, root arguments sent, and the constant views by how they were bound.
//!
//! A root constant view has no size: the card reads whatever lies behind its address, to the
//! last byte the program reads there (`HostShader::uniform_view_ends`). So a view is bound
//! only where that many bytes lie inside one buffer and hold what the program is to read:
//! in the fed heap's card buffer while the read ends inside it ([`inside`]); in a copy with
//! room to the read's end, zeros past the view's bytes ([`copy_room`]); at the place the
//! list's build made while the read ends within what lies behind it ([`Behind`]). And every
//! buffer such a place is in has [`TAIL`] bytes past the last byte handed out of it. What
//! the binds found is counted since the start ([`Guarded`]) and said under the frame line.
//!
//! `WOOL_UNIFORM_BLOCK_CHECK=1`: at each bind, and again when the list is submitted, every
//! dword of the block is compared with what the code without a block computes from the list's
//! bytes the card would read and the table of shifts ([`raw`]); what differs is logged, and
//! the frame line says how many programs and dwords were compared.

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use wool_shader::emit::BlockWord;

/// The most a raw load's byte offset is (`wool_shader`'s `Shader::op`).
const BYTE_MOST: u32 = 0x7fff_ffc0;

/// The line of every start: which pixel programs and whether mesh and compute programs are
/// translated with a uniform block, each with why (the default or its switch), and how many
/// programs it is kept from: `replaced` with a replacement shader, and those denied by hash.
/// A value of any of the switches that is not read is warned of.
pub(crate) fn said_at_start(replaced: usize) {
    use wool_shader::emit::BlockAsked;
    let (mode, asked) = wool_shader::emit::uniform_block_asked();
    let (mesh, mesh_asked) = wool_shader::emit::uniform_block_mesh_asked();
    let (compute, compute_asked) = wool_shader::emit::uniform_block_compute_asked();
    let value = std::env::var("WOOL_UNIFORM_BLOCK").unwrap_or_default();
    let mesh_value = std::env::var("WOOL_UNIFORM_BLOCK_MESH").unwrap_or_default();
    let compute_value = std::env::var("WOOL_UNIFORM_BLOCK_COMPUTE").unwrap_or_default();
    if asked == BlockAsked::Unread {
        tracing::warn!("WOOL_UNIFORM_BLOCK={value:?} is not a value it reads (0, off, 1, all): the default is taken");
    }
    if mesh_asked == BlockAsked::Unread {
        tracing::warn!("WOOL_UNIFORM_BLOCK_MESH={mesh_value:?} is not a value it reads (0, off, 1): the default is taken");
    }
    if compute_asked == BlockAsked::Unread {
        tracing::warn!(
            "WOOL_UNIFORM_BLOCK_COMPUTE={compute_value:?} is not a value it reads (0, off, 1): the default is taken"
        );
    }
    tracing::info!(
        "uniform block: {}; kept from {replaced} programs that have a replacement shader and {} denied by hash",
        said(
            (mode, asked, value.trim()),
            Stage { on: mesh, asked: mesh_asked, value: mesh_value.trim(), default: wool_shader::emit::BLOCK_MESH_DEFAULT },
            Stage {
                on: compute,
                asked: compute_asked,
                value: compute_value.trim(),
                default: wool_shader::emit::BLOCK_COMPUTE_DEFAULT,
            },
        ),
        wool_shader::emit::uniform_block_denied()
    );
}

/// A stage switch of its own ([`said`]): whether its programs have a block, why, the
/// switch's value, and what it is unset.
struct Stage<'a> {
    on: bool,
    asked: wool_shader::emit::BlockAsked,
    value: &'a str,
    default: bool,
}

/// What [`said_at_start`] says of the switches: the pixel programs' mode and why (`main`:
/// mode, why, the switch's value), then the mesh programs' and the compute programs' and
/// why. With the first off nothing has a block, whatever the others.
fn said(main: (wool_shader::emit::BlockMode, wool_shader::emit::BlockAsked, &str), mesh: Stage, compute: Stage) -> String {
    use wool_shader::emit::{BlockAsked, BlockMode};
    let (mode, asked, value) = main;
    let why = match asked {
        BlockAsked::Default | BlockAsked::Unread => "the default; WOOL_UNIFORM_BLOCK=0 turns every block off".to_owned(),
        BlockAsked::Set => format!("WOOL_UNIFORM_BLOCK={value}"),
    };
    let pixel = match mode {
        BlockMode::Off => return format!("off, no program is translated with one ({why})"),
        BlockMode::Listed => "for the pixel programs listed for it",
        BlockMode::All => "for every pixel program",
    };
    // (a stage's mode and why: the default says how to change it)
    let stage = |s: &Stage, name: &str, switch: &str| {
        let why = match s.asked {
            BlockAsked::Default | BlockAsked::Unread if s.default => format!("the default; {switch}=0 turns it off"),
            BlockAsked::Default | BlockAsked::Unread => format!("the default; {switch}=1 turns it on"),
            BlockAsked::Set => format!("{switch}={}", s.value),
        };
        let which = if s.on { "every" } else { "no" };
        format!("for {which} {name} program ({why})")
    };
    format!(
        "{pixel} ({why}), {}, and {}",
        stage(&mesh, "mesh", "WOOL_UNIFORM_BLOCK_MESH"),
        stage(&compute, "compute", "WOOL_UNIFORM_BLOCK_COMPUTE")
    )
}

/// Whether the check is on (`WOOL_UNIFORM_BLOCK_CHECK=1`).
pub(crate) fn check() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("WOOL_UNIFORM_BLOCK_CHECK").is_some_and(|v| v == "1"))
}

/// The dwords of the block `layout` describes (`HostShader::uniform_block`), into `out`:
/// `word(slot, entry)` is the word the stage's list of the table at root parameter `slot`
/// holds for `entry`, `shift(index)` the dword of the table of shifts at host slot `index`.
pub(crate) fn fill(
    layout: &[(u8, u32, BlockWord)],
    word: impl Fn(u8, u32) -> u32,
    shift: impl Fn(u32) -> u32,
    out: &mut Vec<u32>,
) {
    out.clear();
    out.extend(layout.iter().map(|&(slot, entry, kind)| kind.of(word(slot, entry), &shift)));
}

/// What the code without a block makes of the table entry `entry` for `kind`, as it is
/// lowered (`wool_shader`'s `Lower::heap_slot`, `Lower::in_heap`, `Lower::listed_shift`,
/// `Shader::heap_handle`): `user` is the table's user-data dword (its list's byte offset
/// times 8), `list(byte)` the dword at `byte` of the stage's lists as the card reads them,
/// `shift(index)` the dword of the table of shifts at `index`, `heap_limit` the null slot at
/// the heap's end (0: none) and `heap_view` the heap view's slot.
pub(crate) fn raw(
    kind: BlockWord,
    user: u32,
    entry: u32,
    list: impl Fn(u32) -> u32,
    shift: impl Fn(u32) -> u32,
    heap_limit: u32,
    heap_view: u32,
) -> u32 {
    // (the descriptor at byte `32 * entry` of the table: `add`, `lshr 5`, `shl 2`, the bound)
    let byte = (user.wrapping_add(entry.wrapping_mul(32)) >> 5) << 2;
    let word = list(byte.min(BYTE_MOST));
    let inside = |slot: u32| if heap_limit != 0 { slot.min(heap_limit) } else { slot };
    let in_heap = word >> 31 != 0;
    match kind {
        BlockWord::View => inside(word),
        BlockWord::Raw => inside(if in_heap { heap_view } else { word }),
        BlockWord::Base => {
            let offset = word << 4;
            let at = (word.min(wool_shader::emit::SLOT_STRIDES_COUNT - 1) << 2).min(BYTE_MOST);
            let early = shift(at >> 2);
            if in_heap { offset } else { early }
        }
    }
}

/// What a bind's state counts of its binds with a block, an index of [`Counts`]: the binds;
/// the dwords worked out for their blocks; the blocks written to scratch memory (a bind whose
/// dwords are those of the state's last block reads that block again); the root arguments
/// sent for blocks and constant views (those the list had already are not sent again); the
/// bytes copied for [`View::Copied`]; then the constant views by how they were bound
/// ([`View`]).
pub(crate) const BINDS: usize = 0;
pub(crate) const DWORDS: usize = 1;
pub(crate) const WRITTEN: usize = 2;
pub(crate) const SENT: usize = 3;
pub(crate) const COPIED_BYTES: usize = 4;
const VIEWS: usize = 5;
const GUARDED: usize = VIEWS + 6;
const COUNTED: usize = GUARDED + 8;

/// The bytes past the last byte handed out that a buffer holding places of constant views
/// is made with (the lists' scratch chunks and their constants on the card,
/// `crate::host`): a root view bound anywhere in such a buffer reads inside it to the
/// furthest byte a program reads through one, whatever lies there.
pub(crate) const TAIL: u64 = wool_shader::emit::BLOCK_VIEW_BYTES as u64;

/// What lies behind the place a list's build made for a constant view of `size` bytes
/// (`crate::draw`'s `table_constants`), from the view's first byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Behind {
    /// A host buffer's copy of title memory, bound where the bytes lie: the title's bytes
    /// that follow, for this many bytes (to the host buffer's end).
    Copy(u64),
    /// The list's scratch memory, filled from title memory when the list closes or is
    /// submitted: the view's room on 256 bytes, then other places' bytes. A second copy
    /// can be filled the same way.
    Filled,
    /// Bytes the CPU cannot fill again (copied on the card into the list's constants
    /// buffer, or a piece's system copy read at the build): the view's room on 256 bytes,
    /// then other places' bytes.
    Fixed,
}

impl Behind {
    /// The bytes from the view's first that hold what a program is to read there.
    pub(crate) fn bytes(self, size: u32) -> u64 {
        match self {
            Behind::Copy(room) => room,
            Behind::Filled | Behind::Fixed => u64::from(size).next_multiple_of(256),
        }
    }
}

/// Whether a read of `end` bytes from byte `at` of a buffer of `len` bytes ends inside it.
pub(crate) fn inside(at: u64, end: u32, len: u64) -> bool {
    at.checked_add(u64::from(end)).is_some_and(|to| to <= len)
}

/// The bytes a copy of a constant view of `size` bytes takes for a program that reads it to
/// byte `end`: the view's size, as before, unless the read ends past it; then to the read's
/// end, zeros past the view's bytes to the end of that room on 256 bytes ([`zero_tail`]).
pub(crate) fn copy_room(size: u32, end: u32) -> u32 {
    size.max(end)
}

/// The zeros written behind the `size` bytes of a copy with room for `room` bytes
/// ([`copy_room`]): none where the room is the view's size.
pub(crate) fn zero_tail(size: u32, room: u32) -> u64 {
    if room > size { u64::from(room).next_multiple_of(256) - u64::from(size) } else { 0 }
}

/// What the guard counted of the binds' constant views, an index from [`GUARDED`] of a
/// state's [`Counts`]; totals since the start ([`line`]).
#[derive(Clone, Copy)]
pub(crate) enum Guarded {
    /// A view copied or placed (its size is at hand) whose read ends past its size.
    PastSize = 0,
    /// Of those, past its room on 256 bytes.
    PastRoom,
    /// A copy made with a zero tail; and the zeros written, in bytes.
    ZeroTail,
    ZeroBytes,
    /// A view at a place filled from title memory, bound in a second copy with a zero tail.
    Padded,
    /// A view in the fed heap on 256 bytes whose read ends past the card buffer: copied.
    Moved,
    /// A view whose bytes the CPU cannot fill again, read past its room: left at its place
    /// (inside a buffer with [`TAIL`]), or moved there from a host buffer's end.
    Left,
    /// A view whose translation names no read end: taken as [`TAIL`].
    NoEnd,
}

/// `n` more of `what`, in a state's counts.
pub(crate) fn guarded(counts: &mut Counts, what: Guarded, n: u32) {
    counts[GUARDED + what as usize] += n;
}

/// A view of `size` bytes, copied or placed, is read to byte `end`: counted if the read
/// ends past its size.
pub(crate) fn read_to(counts: &mut Counts, size: u32, end: u32) {
    if end > size {
        guarded(counts, Guarded::PastSize, 1);
        if u64::from(end) > u64::from(size).next_multiple_of(256) {
            guarded(counts, Guarded::PastRoom, 1);
        }
    }
}

/// Since the start: the constant views bound as root views, and the guard's counts
/// ([`Guarded`]); and what of them was last said (`u64::MAX`: nothing yet).
static GUARD: [AtomicU64; 9] = [const { AtomicU64::new(0) }; 9];
static GUARD_SAID: [AtomicU64; 9] = [const { AtomicU64::new(u64::MAX) }; 9];

/// How a constant view of a program with a block was bound.
#[derive(Clone, Copy)]
pub(crate) enum View {
    /// In the fed heap's card buffer, at the offset the list's word names: the bytes the
    /// code without a block reads through the heap view. Nothing placed, nothing copied.
    InPlace = 0,
    /// In the fed heap off 256 bytes: copied into the list's scratch memory at its close or
    /// submission.
    Copied,
    /// In the fed heap off 256 bytes, the same constants as an earlier bind of the host
    /// list copied: read in that copy.
    Shared,
    /// At the place the list's build made for the view, kept by the bind's state.
    Placed,
    /// A place outside the heap view that the state did not keep: placed again.
    Again,
    /// No constant view at the entry: zeros.
    Null,
}

/// A bind state's own counts ([`BINDS`] and on), added to the run's every [`FLUSH`] binds
/// and when the state is cleared: the recording threads share no counter at each bind. A
/// state keeps one for each [`kind`] of stage.
pub(crate) type Counts = [u32; COUNTED];

/// Which counts a stage's binds go to, by the stage's name: 1 mesh, 2 compute, 0 any other
/// (pixel).
pub(crate) fn kind(stage: &str) -> usize {
    match stage {
        "mesh" => 1,
        "compute" => 2,
        _ => 0,
    }
}

/// The kinds of stage counted apart ([`kind`]).
pub(crate) const KIND_COUNT: usize = 3;

pub(crate) const KINDS: [&str; KIND_COUNT] = ["pixel", "mesh", "compute"];

/// Binds a state counts before its counts go to the run's.
pub(crate) const FLUSH: u32 = 256;

static TOTAL: [[AtomicU64; COUNTED]; KIND_COUNT] = [const { [const { AtomicU64::new(0) }; COUNTED] }; KIND_COUNT];
/// Stages bound with a block so far; of them compared by the check.
static PROGRAMS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Whether a stage of each [`kind`] was bound with a block yet (its first is said).
static FIRST_OF_KIND: [std::sync::atomic::AtomicBool; KIND_COUNT] =
    [const { std::sync::atomic::AtomicBool::new(false) }; KIND_COUNT];
/// Dwords compared at the bind, of them different; at submission, of them different; binds
/// whose lists' bytes could not be read.
static CHECKED: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];

/// A constant view bound so, in a state's counts.
pub(crate) fn view(counts: &mut Counts, how: View) {
    counts[VIEWS + how as usize] += 1;
}

/// A state's counts into the run's, and emptied.
pub(crate) fn flush(counts: &mut [Counts; KIND_COUNT]) {
    for (total, n) in TOTAL.iter().flatten().zip(counts.iter_mut().flatten()) {
        if *n != 0 {
            total.fetch_add(u64::from(std::mem::take(n)), Relaxed);
        }
    }
}

/// What a host pipeline's stage keeps of its program's block: whether its first bind was
/// said, and whether the check compared it.
#[derive(Default)]
pub(crate) struct Seen {
    said: std::sync::atomic::AtomicBool,
    compared: std::sync::atomic::AtomicBool,
}

impl Seen {
    /// The stage, of the program `hash`, is bound with its block of `words` dwords and
    /// `views` constant views: counted once a stage, and the first of them said.
    pub(crate) fn bound(&self, stage: &str, hash: &str, words: usize, views: usize) {
        if self.said.load(Relaxed) || self.said.swap(true, Relaxed) {
            return;
        }
        let stages = PROGRAMS[0].fetch_add(1, Relaxed) + 1;
        // (the first stage of each kind is said too, whenever it comes)
        let first = !FIRST_OF_KIND[kind(stage)].swap(true, Relaxed);
        if stages <= 8 || stages.is_power_of_two() || first {
            tracing::info!(
                "uniform block: in use for {stage} {hash} ({}): {words} dwords of its tables' lists at b{}, {views} \
                 constant views as root views from b{}{}; {stages} stages so far",
                match (stage, wool_shader::emit::uniform_block_mode()) {
                    ("mesh", _) => "every mesh program",
                    ("compute", _) => "every compute program",
                    (_, wool_shader::emit::BlockMode::All) => "every pixel program",
                    _ => "the listed programs",
                },
                wool_shader::emit::SLOT_BLOCK,
                wool_shader::emit::SLOT_BLOCK_VIEWS,
                if check() { "; checked against the code without a block (WOOL_UNIFORM_BLOCK_CHECK=1)" } else { "" }
            );
        }
    }

    /// The check compared a bind of the stage: counted once a stage.
    pub(crate) fn compared(&self) {
        if !self.compared.load(Relaxed) && !self.compared.swap(true, Relaxed) {
            PROGRAMS[1].fetch_add(1, Relaxed);
        }
    }
}

/// The lists' bytes of a bind could not be read for the check.
pub(crate) fn unread() {
    CHECKED[4].fetch_add(1, Relaxed);
}

/// For the frame line, with the switch on: per frame, the binds of stages with a block and
/// what they cost, and the constant views by how they were bound; with the check, what it
/// compared since the run began.
pub(crate) fn line(frames: f64) {
    let c: [[u64; COUNTED]; KIND_COUNT] = std::array::from_fn(|k| std::array::from_fn(|i| TOTAL[k][i].swap(0, Relaxed)));
    // (the guard's counts are kept since the start)
    for c in &c {
        GUARD[0].fetch_add(c[VIEWS..GUARDED].iter().sum(), Relaxed);
        for (total, n) in GUARD[1..].iter().zip(&c[GUARDED..]) {
            total.fetch_add(*n, Relaxed);
        }
    }
    if c.iter().all(|c| c[BINDS] == 0) {
        return;
    }
    let total = |a: &AtomicU64| a.load(Relaxed);
    let checked = if check() {
        format!(
            "; check, since the start: {} of the stages compared, dwords at the bind {} ({} differ), at submission {} ({} \
             differ), {} binds not compared (their lists' bytes not found)",
            total(&PROGRAMS[1]),
            total(&CHECKED[0]),
            total(&CHECKED[1]),
            total(&CHECKED[2]),
            total(&CHECKED[3]),
            total(&CHECKED[4]),
        )
    } else {
        String::new()
    };
    // (a line for each kind of stage bound with a block: pixel, mesh, compute; the check's
    // counts once)
    let mut checked = Some(checked);
    for (k, c) in c.iter().enumerate().filter(|(_, c)| c[BINDS] != 0) {
        let n = |i: usize| c[i] as f64 / frames;
        tracing::info!(
            "uniform block (WOOL_UNIFORM_BLOCK), {} stages, per frame over {frames:.0} frames: {:.0} binds of stages \
             with a block ({} stages of any kind so far), {:.0} dwords worked out, {:.0} blocks written (the other \
             binds read the block before), {:.0} root arguments sent; constant views: {:.0} read where they lie in the \
             fed heap, {:.1} copied into scratch memory ({:.1} KB), {:.1} read in a copy an earlier bind of their list \
             made, {:.1} at the place their list's build made, {:.1} placed again, {:.1} null{}",
            KINDS[k],
            n(BINDS),
            total(&PROGRAMS[0]),
            n(DWORDS),
            n(WRITTEN),
            n(SENT),
            n(VIEWS + View::InPlace as usize),
            n(VIEWS + View::Copied as usize),
            n(COPIED_BYTES) / 1e3,
            n(VIEWS + View::Shared as usize),
            n(VIEWS + View::Placed as usize),
            n(VIEWS + View::Again as usize),
            n(VIEWS + View::Null as usize),
            checked.take().unwrap_or_default(),
        );
    }
    // The guard's line: at the first of these lines, then whenever one of its counts moved
    // (the views bound alone move every time).
    let g: [u64; 9] = std::array::from_fn(|i| GUARD[i].load(Relaxed));
    let moved = (1..9).any(|i| GUARD_SAID[i].load(Relaxed) != g[i]);
    if moved {
        for (said, n) in GUARD_SAID.iter().zip(g) {
            said.store(n, Relaxed);
        }
        tracing::info!("{}", guard_line(&g));
    }
}

/// The guard's line of the counts `g` since the start: the views bound, then [`Guarded`]
/// in order.
fn guard_line(g: &[u64; 9]) -> String {
    let n = |what: Guarded| g[1 + what as usize];
    format!(
        "uniform block guard, since the start: {} constant views bound as root views; of those copied or placed, \
         read past their size {} ({} past their room on 256 bytes); copies given a zero tail {} ({:.1} KB of zeros), \
         placed views bound in a second copy with a zero tail {}, views moved off the fed buffer's end {}, left at \
         the place their list's build made {}; no read end known {}",
        g[0],
        n(Guarded::PastSize),
        n(Guarded::PastRoom),
        n(Guarded::ZeroTail),
        n(Guarded::ZeroBytes) as f64 / 1e3,
        n(Guarded::Padded),
        n(Guarded::Moved),
        n(Guarded::Left),
        n(Guarded::NoEnd),
    )
}

/// What a bind's check compares: where the stage's lists lie as the card reads them, the
/// block's dwords as written, and for each dword its kind, its table's user-data dword and
/// its entry.
pub(crate) struct Compared {
    /// The CPU address of the scratch chunk the stage reads its lists in.
    pub(crate) lists: usize,
    /// The CPU address of the block in the list's scratch memory.
    pub(crate) block: usize,
    pub(crate) words: Vec<(BlockWord, u32, u32)>,
    pub(crate) shifts: Option<std::sync::Arc<crate::descriptor::host::Shifts>>,
    pub(crate) hash: String,
}

// SAFETY: addresses of the list's scratch memory, which the list holds until its reset, after
// its submissions ran; read only.
unsafe impl Send for Compared {}

impl Compared {
    /// Compares every dword of the block with the code without a block ([`raw`]); `when`: 0
    /// at the bind, 1 at submission. The first differences are logged.
    pub(crate) fn run(&self, when: usize) {
        let (heap_limit, heap_view) = (wool_shader::emit::view_heap_limit(), wool_shader::emit::heap_view_slot());
        // SAFETY: inside the chunk for every list the bind placed there (a byte past the
        // most a load reads is not read: `raw` bounds it, and a chunk is far smaller).
        let list = |byte: u32| unsafe { ((self.lists + byte as usize) as *const u32).read_volatile() };
        let shift = |index: u32| self.shifts.as_ref().map_or(0, |s| s.held(index));
        let mut differ = 0;
        for (i, &(kind, user, entry)) in self.words.iter().enumerate() {
            let want = raw(kind, user, entry, list, shift, heap_limit, heap_view);
            // SAFETY: the block's own dwords.
            let got = unsafe { ((self.block + 4 * i) as *const u32).read_volatile() };
            if want != got {
                differ += 1;
                static SAID: AtomicU64 = AtomicU64::new(0);
                let said = SAID.fetch_add(1, Relaxed) + 1;
                if said <= 16 || said.is_power_of_two() {
                    tracing::warn!(
                        "uniform block check: {} dword {i} ({kind:?} of entry {entry}) holds {got:#x}, the code without \
                         a block reads {want:#x} ({}; {said} so far)",
                        self.hash,
                        if when == 0 { "at the bind" } else { "at submission" }
                    );
                }
            }
        }
        CHECKED[2 * when].fetch_add(self.words.len() as u64, Relaxed);
        CHECKED[2 * when + 1].fetch_add(differ, Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMIT: u32 = 999_999;
    const HEAP_VIEW: u32 = 606_783;

    /// A stage's lists as the card reads them: two tables' lists at byte offsets 64 and 400 of
    /// a chunk, and the user-data dwords that name them.
    fn lists() -> (Vec<u32>, [u32; 2]) {
        let mut chunk = vec![0xdead_beefu32; 256];
        // table 0: a texture, a buffer view by its slot, one named by its bytes' place
        chunk[16..20].copy_from_slice(&[41, 1234, wool_shader::emit::BYTES_IN_HEAP | 0x12345, 2_000_000]);
        // table 1: a slot past the heap's end, the null slot
        chunk[100..102].copy_from_slice(&[u32::MAX >> 1, 606_782]);
        (chunk, [64 * 8, 400 * 8])
    }

    fn shift(index: u32) -> u32 {
        match index {
            1234 => 12,
            606_783 => 4,
            _ => 0,
        }
    }

    /// Every kind of dword, for every kind of list word: what [`BlockWord::under`] gives is
    /// what the code without a block reads through the lists' bytes ([`raw`]).
    #[test]
    fn block_words_are_what_the_raw_path_reads() {
        let (chunk, user) = lists();
        let list = |byte: u32| chunk[byte as usize / 4];
        let word = |slot: u8, entry: u32| chunk[(user[usize::from(slot)] / 8 / 4 + entry) as usize];
        for (slot, entries) in [(0u8, 4u32), (1, 2)] {
            for entry in 0..entries {
                for kind in [BlockWord::View, BlockWord::Raw, BlockWord::Base] {
                    for limit in [LIMIT, 0] {
                        let block = kind.under(word(slot, entry), shift, limit, HEAP_VIEW);
                        let code = raw(kind, user[usize::from(slot)], entry, list, shift, limit, HEAP_VIEW);
                        assert_eq!(block, code, "table {slot} entry {entry} {kind:?} limit {limit}");
                    }
                }
            }
        }
    }

    /// The values themselves, for the list words above.
    #[test]
    fn block_words_by_kind() {
        let (chunk, user) = lists();
        let word = |slot: u8, entry: u32| chunk[(user[usize::from(slot)] / 8 / 4 + entry) as usize];
        let of = |kind: BlockWord, slot, entry| kind.under(word(slot, entry), shift, LIMIT, HEAP_VIEW);
        // a texture's slot
        assert_eq!(of(BlockWord::View, 0, 0), 41);
        // a buffer view at a slot: the slot, and the bytes its raw view begins early by
        assert_eq!(of(BlockWord::Raw, 0, 1), 1234);
        assert_eq!(of(BlockWord::Base, 0, 1), 12);
        // bytes named by their place: the heap view's slot, and their offset there
        assert_eq!(of(BlockWord::Raw, 0, 2), HEAP_VIEW);
        assert_eq!(of(BlockWord::Base, 0, 2), 0x12345 << 4);
        // a slot past the host's heap reads its null slot; its shift is the table's last dword's
        assert_eq!(of(BlockWord::View, 0, 3), LIMIT);
        assert_eq!(of(BlockWord::Raw, 0, 3), LIMIT);
        assert_eq!(of(BlockWord::Base, 0, 3), 0);
        assert_eq!(of(BlockWord::View, 1, 0), LIMIT);
        assert_eq!(of(BlockWord::View, 1, 1), 606_782);
        // with no limit a slot is the word
        assert_eq!(BlockWord::View.under(2_000_000, shift, 0, HEAP_VIEW), 2_000_000);
    }

    /// The start line's words for the three switches: each stage's mode with its reason, and
    /// nothing of mesh or compute programs when every block is off.
    #[test]
    fn start_line_names_every_switch() {
        use wool_shader::emit::BlockAsked::{self, Default, Set, Unread};
        use wool_shader::emit::BlockMode::{All, Listed, Off};
        let mesh = |on: bool, asked: BlockAsked, value| Stage { on, asked, value, default: true };
        let compute = |on: bool, asked: BlockAsked, value| Stage { on, asked, value, default: false };
        assert_eq!(
            said((All, Default, ""), mesh(true, Default, ""), compute(false, Default, "")),
            "for every pixel program (the default; WOOL_UNIFORM_BLOCK=0 turns every block off), for every mesh program \
             (the default; WOOL_UNIFORM_BLOCK_MESH=0 turns it off), and for no compute program (the default; \
             WOOL_UNIFORM_BLOCK_COMPUTE=1 turns it on)"
        );
        assert_eq!(
            said((All, Default, ""), mesh(false, Set, "0"), compute(true, Set, "1")),
            "for every pixel program (the default; WOOL_UNIFORM_BLOCK=0 turns every block off), for no mesh program \
             (WOOL_UNIFORM_BLOCK_MESH=0), and for every compute program (WOOL_UNIFORM_BLOCK_COMPUTE=1)"
        );
        assert_eq!(
            said((Listed, Set, "1"), mesh(true, Set, "1"), compute(false, Set, "off")),
            "for the pixel programs listed for it (WOOL_UNIFORM_BLOCK=1), for every mesh program (WOOL_UNIFORM_BLOCK_MESH=1), \
             and for no compute program (WOOL_UNIFORM_BLOCK_COMPUTE=off)"
        );
        assert_eq!(
            said((Off, Set, "0"), mesh(true, Default, ""), compute(true, Set, "1")),
            "off, no program is translated with one (WOOL_UNIFORM_BLOCK=0)"
        );
        // (a value not read: the default's words; the warning is its own line)
        let unread = said((All, Unread, "x"), mesh(true, Unread, "y"), compute(false, Unread, "z"));
        assert!(unread.contains("for every mesh program (the default;"), "{unread}");
        assert!(unread.contains("for no compute program (the default;"), "{unread}");
        // Compute programs' blocks on by default, as the build has them
        // (`wool_shader::emit::BLOCK_COMPUTE_DEFAULT`).
        let compute_on = |on: bool, asked: BlockAsked, value| Stage {
            on,
            asked,
            value,
            default: wool_shader::emit::BLOCK_COMPUTE_DEFAULT,
        };
        assert_eq!(
            said((All, Default, ""), mesh(true, Default, ""), compute_on(true, Default, "")),
            "for every pixel program (the default; WOOL_UNIFORM_BLOCK=0 turns every block off), for every mesh program \
             (the default; WOOL_UNIFORM_BLOCK_MESH=0 turns it off), and for every compute program (the default; \
             WOOL_UNIFORM_BLOCK_COMPUTE=0 turns it off)"
        );
    }

    /// A state's counts go to the run's whole and leave the state's empty.
    #[test]
    fn counts_flush() {
        let mut counts: [Counts; KIND_COUNT] = [[0; COUNTED]; KIND_COUNT];
        let (mesh, compute) = (kind("mesh"), kind("compute"));
        assert_eq!((kind("pixel"), mesh, compute, kind("vertex")), (0, 1, 2, 0));
        counts[0][BINDS] = 3;
        view(&mut counts[0], View::InPlace);
        view(&mut counts[mesh], View::Copied);
        view(&mut counts[mesh], View::Copied);
        view(&mut counts[compute], View::Placed);
        let before = TOTAL[mesh][VIEWS + View::Copied as usize].load(Relaxed);
        let placed = TOTAL[compute][VIEWS + View::Placed as usize].load(Relaxed);
        flush(&mut counts);
        assert_eq!(counts, [[0; COUNTED]; KIND_COUNT]);
        assert!(TOTAL[mesh][VIEWS + View::Copied as usize].load(Relaxed) >= before + 2);
        assert!(TOTAL[compute][VIEWS + View::Placed as usize].load(Relaxed) > placed);
    }

    /// [`fill`] puts the dwords in the layout's order.
    #[test]
    fn fill_follows_the_layout() {
        let layout = [(1u8, 7u32, BlockWord::View), (0, 3, BlockWord::Raw), (0, 3, BlockWord::Base), (1, 7, BlockWord::View)];
        let word = |slot: u8, entry: u32| u32::from(slot) * 100 + entry;
        let shift = |index: u32| index + 1;
        let mut out = vec![9; 9];
        fill(&layout, word, shift, &mut out);
        // (under this process's limits, whatever a test set them to)
        let each: Vec<u32> = layout.iter().map(|&(slot, entry, kind)| kind.of(word(slot, entry), shift)).collect();
        assert_eq!(out, each);
        assert_eq!(out[2], 4, "the shift of slot 3");
        assert_eq!(out[0], out[3]);
    }

    /// A root view stays in the fed heap's card buffer exactly while its read ends inside
    /// it; one byte past the buffer's end and it is copied.
    #[test]
    fn a_read_in_place_ends_inside_the_buffer() {
        let len = 0x0ae0_0000;
        assert!(inside(0, 0, len));
        assert!(inside(len - 256, 256, len), "to the last byte");
        assert!(!inside(len - 256, 257, len), "one byte past");
        assert!(inside(len - 0x1_0000, 0x1_0000, len));
        assert!(!inside(len - 0x1_0000 + 16, 0x1_0000, len));
        assert!(!inside(u64::MAX - 8, 16, u64::MAX), "no wrap");
    }

    /// A copy has the view's room, as before, unless the read ends past the view's size:
    /// then room to the read's end and zeros from the view's last byte to that room's end on
    /// 256 bytes.
    #[test]
    fn a_copy_has_room_to_the_reads_end() {
        // No read past the size: the size alone, and no zeros (what was done before).
        for (size, end) in [(64, 0), (64, 16), (64, 64), (256, 256), (1352, 72), (4, 4)] {
            assert_eq!(copy_room(size, end), size, "{size} read to {end}");
            assert_eq!(zero_tail(size, copy_room(size, end)), 0, "{size} read to {end}");
        }
        // Past the size, inside the room on 256 bytes: the same 256 bytes of scratch memory,
        // zeros from the view's end.
        assert_eq!(copy_room(64, 65), 65);
        assert_eq!(u64::from(copy_room(64, 65)).next_multiple_of(256), u64::from(64u32).next_multiple_of(256));
        assert_eq!(zero_tail(64, 65), 192);
        assert_eq!(zero_tail(64, 256), 192);
        // Past the room on 256 bytes: more room, zeros to its end.
        assert_eq!(copy_room(64, 257), 257);
        assert_eq!(zero_tail(64, 257), 512 - 64);
        assert_eq!(copy_room(300, 0x1_0000), 0x1_0000);
        assert_eq!(zero_tail(300, 0x1_0000), 0x1_0000 - 300);
        // On 256 bytes already.
        assert_eq!(zero_tail(256, 512), 256);
    }

    /// What lies behind a place: a host buffer's copy to its end; a filled or a fixed place
    /// its room on 256 bytes. A read is bound there up to that byte and no further.
    #[test]
    fn a_place_holds_its_room() {
        for behind in [Behind::Filled, Behind::Fixed] {
            assert_eq!(behind.bytes(1), 256);
            assert_eq!(behind.bytes(256), 256);
            assert_eq!(behind.bytes(257), 512);
            assert_eq!(behind.bytes(1352), 1536);
        }
        assert_eq!(Behind::Copy(0x1_0000).bytes(64), 0x1_0000);
        assert_eq!(Behind::Copy(256).bytes(64), 256);
        // The bound, as `crate::draw` tests it: `end <= bytes`.
        let fits = |behind: Behind, size: u32, end: u32| u64::from(end) <= behind.bytes(size);
        assert!(fits(Behind::Filled, 64, 256));
        assert!(!fits(Behind::Filled, 64, 257));
        assert!(fits(Behind::Fixed, 300, 512));
        assert!(!fits(Behind::Fixed, 300, 513));
        assert!(fits(Behind::Copy(4096), 64, 4096));
        assert!(!fits(Behind::Copy(4096), 64, 4097));
    }

    /// No program reads a root view past the tail every buffer of places has, so a place
    /// anywhere in such a buffer has its read inside it.
    #[test]
    fn the_tail_covers_every_read() {
        assert_eq!(TAIL, u64::from(wool_shader::emit::BLOCK_VIEW_BYTES));
        // (a place at the last 256 bytes handed out of a buffer of `size` bytes)
        for size in [256u64 << 10, 4 << 20, 1 << 20] {
            assert!(inside(size - 256, wool_shader::emit::BLOCK_VIEW_BYTES, size + TAIL));
        }
    }

    /// The counts of reads past a view: past its size, and of those past its room.
    #[test]
    fn reads_past_a_view_are_counted() {
        let mut counts: Counts = [0; COUNTED];
        let at = |c: &Counts, what: Guarded| c[GUARDED + what as usize];
        read_to(&mut counts, 64, 64);
        read_to(&mut counts, 64, 0);
        assert_eq!((at(&counts, Guarded::PastSize), at(&counts, Guarded::PastRoom)), (0, 0));
        read_to(&mut counts, 64, 65);
        read_to(&mut counts, 64, 256);
        assert_eq!((at(&counts, Guarded::PastSize), at(&counts, Guarded::PastRoom)), (2, 0));
        read_to(&mut counts, 64, 257);
        assert_eq!((at(&counts, Guarded::PastSize), at(&counts, Guarded::PastRoom)), (3, 1));
        // The guard's counts lie behind the views' in a state's counts, and the line names
        // each of them.
        assert_eq!(GUARDED + Guarded::NoEnd as usize, COUNTED - 1);
        let line = guard_line(&[10, 1, 2, 3, 4000, 5, 6, 7, 8]);
        assert_eq!(
            line,
            "uniform block guard, since the start: 10 constant views bound as root views; of those copied or placed, read \
             past their size 1 (2 past their room on 256 bytes); copies given a zero tail 3 (4.0 KB of zeros), placed \
             views bound in a second copy with a zero tail 5, views moved off the fed buffer's end 6, left at the place \
             their list's build made 7; no read end known 8"
        );
    }
}
