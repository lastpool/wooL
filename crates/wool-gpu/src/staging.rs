//! Upload memory for bytes the CPU sends to buffers in the card's memory.
//! A user cuts a piece of `n` bytes, writes the bytes into it, and queues a
//! copy out of it; the submission that takes the copy marks the piece taken
//! by its number. Pieces are cut from arenas of [`ARENA`] bytes, and an arena
//! is cut from again once nothing waits in it and the highest submission
//! that took a piece of it has finished. A piece of more than
//! [`ARENA_PIECE_MOST`] bytes is an upload buffer of its own, which the
//! caller retires once its copy is on a queue.
//!
//! Each user keeps its own [`Staging`] behind its own lock (the buffer
//! objects' uploads, `crate::shadow`; the fed heap, `crate::heapfeed`): the
//! arenas are written only under it.
//!
//! The lock protects the arenas; the host's call that makes upload memory is
//! made with no lock held, since the submitting thread waits for the users'
//! locks. So [`Staging::cut`] never makes memory: where no arena has room
//! and none is free, or the piece is a buffer of its own, it says what is
//! wanted ([`Want`]). The user lets its lock go, has it made
//! ([`Want::make`]), takes the lock again and cuts the piece from what was
//! made ([`Staging::cut_with`]). An arena made by a thread that another
//! thread's arena overtook meanwhile is a spare. Idle spares go back
//! after the load ([`Staging::trim`]).
//!
//! What the users keep for it: a piece's bytes are read and its copy queued
//! in one section of the user's lock, the cut included, so that a later
//! copy holds later bytes whichever threads make them.
//!
//! **In the card's memory** (`WOOL_STAGING_ON_CARD=1`, off otherwise;
//! #6738): an arena is made in the card's memory that the CPU maps
//! (`Host::card_mapped_buffer`, `GPU_UPLOAD` or a large BAR) while the
//! card's use stays under four fifths of its budget
//! (`crate::cardmem::reserve_place`, the gate of the copies placed there),
//! and of [`ARENA_ON_CARD`] bytes. The CPU's writes then cross the bus as
//! they are made, and the copies read the card's own memory, not the PC's
//! over the bus. Where the host has no such memory, or the budget refuses,
//! the arena is made in upload memory, as with the switch off (said,
//! counted). Buffers of their own stay in upload memory. The users write
//! their pieces front to back and never read them (the memory is
//! write-combined, and over the bus a read is very slow); the mip and
//! texture-event uploads, which the CPU reads back, are not cut here.

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use windows::Win32::Graphics::Direct3D12::ID3D12Resource;

use crate::host::host;

/// Bytes of an upload arena.
const ARENA: u64 = 16 << 20;
/// An upload of more than this gets a buffer of its own.
const ARENA_PIECE_MOST: u64 = 4 << 20;
/// [`ARENA`] and [`ARENA_PIECE_MOST`] with the switch on ([`on`]): fewer
/// arenas made in the card's memory, each made with a call of its own.
const ARENA_ON_CARD: u64 = 32 << 20;
const ARENA_PIECE_MOST_ON_CARD: u64 = 16 << 20;
const IDLE_MS: u64 = 5_000;

/// An arena's bytes and the most bytes cut from one, with the switch `on`
/// or off.
const fn sizes(on: bool) -> (u64, u64) {
    if on { (ARENA_ON_CARD, ARENA_PIECE_MOST_ON_CARD) } else { (ARENA, ARENA_PIECE_MOST) }
}

fn arena_bytes() -> u64 {
    sizes(on()).0
}

fn piece_most() -> u64 {
    sizes(on()).1
}

#[cfg(test)]
thread_local! {
    /// A test's own value of the switch, in place of the run's.
    static TEST_ON: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

/// `WOOL_STAGING_ON_CARD=1`: upload arenas in the card's memory that the
/// CPU maps (module comment). Read once; said once when on.
pub(crate) fn on() -> bool {
    #[cfg(test)]
    if let Some(on) = TEST_ON.with(std::cell::Cell::get) {
        return on;
    }
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let on = on_value(std::env::var("WOOL_STAGING_ON_CARD").ok().as_deref());
        if on {
            tracing::info!(
                arena_mb = ARENA_ON_CARD >> 20,
                "upload arenas of the fed graphics heap, buffer objects and taken buffers in the card's memory that \
                 the CPU maps, while the card's use stays under four fifths of its budget (WOOL_STAGING_ON_CARD=1)"
            );
        }
        on
    })
}

/// [`on`] for a value of `WOOL_STAGING_ON_CARD`: `1` alone turns it on.
fn on_value(value: Option<&str>) -> bool {
    value.is_some_and(|v| v.trim() == "1")
}

/// Upload memory cut for one upload: the CPU writes the piece, and the
/// copy of the submission that takes it reads it.
pub(crate) struct Piece {
    pub(crate) buffer: ID3D12Resource,
    /// Where the piece begins in `buffer`.
    pub(crate) offset: u64,
    /// Where the CPU writes it (`buffer`'s mapping at `offset`).
    pub(crate) data: *mut u8,
    /// The arena it was cut from; none for a buffer of its own.
    pub(crate) arena: Option<usize>,
}

/// One arena of upload memory.
struct Arena {
    buffer: ID3D12Resource,
    data: *mut u8,
    /// Bytes cut since it was last (re)started.
    used: u64,
    usage: Usage,
}

#[derive(Default)]
struct Usage {
    /// Pieces cut and not yet taken by a submission.
    waiting: u32,
    /// The highest submission that took a piece of it: it is used again
    /// once that one has finished and nothing waits in it.
    sent_in: u64,
    idle_since: Option<u64>,
}

impl Usage {
    fn reusable(&self, finished: u64) -> bool {
        self.waiting == 0 && self.sent_in <= finished
    }

    fn expired(&mut self, finished: u64, now: u64) -> bool {
        self.reusable(finished) && now.saturating_sub(*self.idle_since.get_or_insert(now)) >= IDLE_MS
    }
}

/// A user's arenas.
pub(crate) struct Staging {
    // Keep indices stable while queued pieces still refer to them.
    arenas: Vec<Option<Arena>>,
    /// The arena pieces are cut from now.
    current: Option<usize>,
    /// The name its arenas are given on the host.
    name: &'static str,
    /// Told of every upload buffer made: whether an arena, and its bytes.
    made: fn(bool, u64),
}

// SAFETY: the arenas' mappings are written only by the holder of the
// `Staging` (each user keeps it behind its own lock); D3D12 objects are
// free-threaded.
unsafe impl Send for Staging {}

impl Staging {
    /// No arenas yet. `name`: what its arenas are called on the host;
    /// `made`: told of each upload buffer made (whether an arena, bytes).
    pub(crate) const fn new(name: &'static str, made: fn(bool, u64)) -> Staging {
        Staging { arenas: Vec::new(), current: None, name, made }
    }

    /// Upload memory for `len` bytes: from an arena, or a buffer of its own
    /// over [`ARENA_PIECE_MOST`]. Makes nothing: where that takes upload
    /// memory not yet made, what is wanted, which the caller makes with its
    /// lock let go and cuts from with [`Staging::cut_with`].
    pub(crate) fn cut(&mut self, len: u64) -> Result<Piece, Want> {
        let (name, made) = (self.name, self.made);
        let want = |own| Want { len, own, name, made };
        if len > piece_most() {
            return Err(want(true));
        }
        let piece = len.max(1).next_multiple_of(16);
        if !self.has_room(piece) {
            let finished = crate::host::finished();
            let free = self
                .arenas
                .iter()
                .position(|a| a.as_ref().is_some_and(|a| a.usage.reusable(finished)));
            let Some(i) = free else {
                return Err(want(false));
            };
            self.arenas[i].as_mut().unwrap().used = 0;
            self.current = Some(i);
        }
        Ok(self.cut_current(piece))
    }

    /// Upload memory for `len` bytes from `made` (a [`Want`]'s, made with
    /// no lock held): a buffer of its own is the piece; an arena is added
    /// to the arenas, becomes the current one if that has no room for the
    /// piece, and the piece is cut from the current one. `Err(made)`, with
    /// nothing changed, where `made` cannot hold the piece (an arena for a
    /// piece over [`ARENA_PIECE_MOST`], a buffer of its own shorter than
    /// `len`): never for the `len` of the [`Want`] it was made for. The
    /// caller drops it with its lock let go.
    pub(crate) fn cut_with(&mut self, len: u64, made: Made) -> Result<Piece, Made> {
        if made.own {
            if made.len < len {
                return Err(made);
            }
            return Ok(Piece { buffer: made.buffer, offset: 0, data: made.data, arena: None });
        }
        if len > piece_most() {
            return Err(made);
        }
        let arena = Some(Arena { buffer: made.buffer, data: made.data, used: 0, usage: Usage::default() });
        let i = self.arenas.iter().position(Option::is_none).unwrap_or(self.arenas.len());
        if i == self.arenas.len() {
            self.arenas.push(arena);
        } else {
            self.arenas[i] = arena;
        }
        let piece = len.max(1).next_multiple_of(16);
        if !self.has_room(piece) {
            self.current = Some(i);
        }
        Ok(self.cut_current(piece))
    }

    /// [`Staging::cut_with`] of `made` where there is some and it holds the
    /// piece, else [`Staging::cut`]. What of `made` is not used stays in it,
    /// for the caller to drop with its lock let go.
    pub(crate) fn cut_from(&mut self, len: u64, made: &mut Option<Made>) -> Result<Piece, Want> {
        match made.take().map(|m| self.cut_with(len, m)) {
            Some(Ok(piece)) => Ok(piece),
            Some(Err(m)) => {
                *made = Some(m);
                self.cut(len)
            }
            None => self.cut(len),
        }
    }

    fn has_room(&self, piece: u64) -> bool {
        self.current.is_some_and(|i| self.arenas[i].as_ref().unwrap().used + piece <= arena_bytes())
    }

    /// A piece of `piece` bytes (on 16) from the current arena, which has
    /// room for it.
    fn cut_current(&mut self, piece: u64) -> Piece {
        let i = self.current.expect("an arena with room is current");
        let a = self.arenas[i].as_mut().unwrap();
        let at = a.used;
        a.used += piece;
        a.usage.waiting += 1;
        a.usage.idle_since = None;
        // SAFETY: inside the arena's mapping (`arena_bytes()` bytes).
        Piece { buffer: a.buffer.clone(), offset: at, data: unsafe { a.data.add(at as usize) }, arena: Some(i) }
    }

    /// A piece cut from arena `arena` (a [`Piece`]'s) is taken by
    /// submission `number`: the arena is used again once that one has
    /// finished. Nothing for a buffer of its own.
    pub(crate) fn taken(&mut self, arena: Option<usize>, number: u64) {
        if let Some(i) = arena {
            let usage = &mut self.arenas[i].as_mut().unwrap().usage;
            usage.waiting = usage.waiting.saturating_sub(1);
            usage.sent_in = usage.sent_in.max(number);
        }
    }

    /// Takes spare arenas no upload has used for a while. Keep the current
    /// arena ready for the next cut. The caller drops the returned buffers
    /// outside its lock.
    pub(crate) fn trim(&mut self, finished: u64, now: u64) -> Vec<ID3D12Resource> {
        let mut released = Vec::new();
        for (i, slot) in self.arenas.iter_mut().enumerate() {
            if Some(i) != self.current && slot.as_mut().is_some_and(|a| a.usage.expired(finished, now)) {
                released.push(slot.take().unwrap().buffer);
            }
        }
        released
    }
}

/// Upload memory a [`Staging::cut`] wants made: an arena, or a buffer of
/// its own of `len` bytes.
pub(crate) struct Want {
    len: u64,
    own: bool,
    name: &'static str,
    made: fn(bool, u64),
}

impl Want {
    /// Bytes of the buffer made for it.
    fn bytes(&self) -> u64 {
        if self.own { self.len } else { arena_bytes() }
    }

    /// Makes it on the host, with no lock of the user's held (the host's
    /// call may wait). `None` if the host made no upload buffer. An arena
    /// with the switch on: in the card's memory where it may be
    /// ([`place`]).
    pub(crate) fn make(self) -> Option<Made> {
        let host = host()?;
        let bytes = self.bytes();
        let ((buffer, data), placement) = place(
            on() && !self.own,
            || crate::cardmem::reserve_place(bytes),
            crate::cardmem::release_place,
            || host.card_mapped_buffer(crate::hostmem::Pool::Upload, bytes),
            || host.upload_buffer(crate::hostmem::Pool::Upload, bytes),
        )?;
        if let Some(placement) = placement {
            placed(placement, bytes);
        }
        if !self.own {
            let name = self.name;
            crate::host::name(&buffer, || name.into());
        }
        (self.made)(!self.own, bytes);
        Some(Made { buffer, data, own: self.own, len: bytes })
    }
}

/// Where an arena made with the switch on is ([`place`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
enum Placement {
    /// In the card's memory that the CPU maps.
    OnCard = 0,
    /// In upload memory: the host made none of the card's (it has none,
    /// or the making failed).
    NoCardMemory = 1,
    /// In upload memory: the card's use would pass four fifths of its
    /// budget.
    OverBudget = 2,
}

/// Arenas made with the switch on since the last line, by [`Placement`].
static PLACED: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// Arenas made with the switch on since the start, by [`Placement`]: said
/// at 1, 2, 4, 8, ... ([`placed`]).
static MADE_SINCE_START: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// Where upload memory of `bytes` is made: with `on`, in the card's memory
/// if the budget lets it (`reserve`) and the host makes it (`card`), the
/// budget given back (`release`) where it does not; else, or with it off,
/// in upload memory (`upload`), and nothing else is asked. The
/// [`Placement`] is `None` with it off.
fn place<T, R>(
    on: bool,
    reserve: impl FnOnce() -> Option<R>,
    release: impl FnOnce(R),
    card: impl FnOnce() -> Option<T>,
    upload: impl FnOnce() -> Option<T>,
) -> Option<(T, Option<Placement>)> {
    if !on {
        return upload().map(|t| (t, None));
    }
    let Some(reserved) = reserve() else {
        return upload().map(|t| (t, Some(Placement::OverBudget)));
    };
    if let Some(t) = card() {
        return Some((t, Some(Placement::OnCard)));
    }
    release(reserved);
    upload().map(|t| (t, Some(Placement::NoCardMemory)))
}

/// An arena of `bytes` was made where `placement` says: counted, and said
/// at the 1st, 2nd, 4th, 8th, ... of each placement (a few lines a run).
fn placed(placement: Placement, bytes: u64) {
    PLACED[placement as usize].fetch_add(1, Relaxed);
    let made = MADE_SINCE_START[placement as usize].fetch_add(1, Relaxed) + 1;
    if !made.is_power_of_two() {
        return;
    }
    let mb = bytes >> 20;
    match placement {
        Placement::OnCard => tracing::info!(
            made,
            mb,
            "upload arenas: made in the card's memory that the CPU maps since the start (WOOL_STAGING_ON_CARD; said \
             at 1, 2, 4, 8, ...)"
        ),
        Placement::NoCardMemory => tracing::info!(
            made,
            mb,
            "upload arenas: the host made none in the card's memory that the CPU maps, so made in upload memory as \
             with WOOL_STAGING_ON_CARD off, since the start (said at 1, 2, 4, 8, ...)"
        ),
        Placement::OverBudget => tracing::info!(
            made,
            mb,
            "upload arenas: the card's use would pass four fifths of its budget, so made in upload memory as with \
             WOOL_STAGING_ON_CARD off, since the start (said at 1, 2, 4, 8, ...)"
        ),
    }
}

/// The card's budget line's part on the upload arenas (`crate::cardmem`
/// `line`): with the switch on, the arenas made since the last line by
/// where; empty with it off.
pub(crate) fn placed_words() -> String {
    if !on() {
        return String::new();
    }
    let [card, none, over] = PLACED.each_ref().map(|c| c.swap(0, Relaxed));
    format!(
        "; upload arenas made since the last line (WOOL_STAGING_ON_CARD): {card} in the card's memory, {none} in upload \
         memory with none of the card's made, {over} in upload memory past four fifths of the budget"
    )
}

/// Upload memory made for a [`Want`], for [`Staging::cut_with`].
pub(crate) struct Made {
    buffer: ID3D12Resource,
    data: *mut u8,
    own: bool,
    len: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spare_waits_for_every_piece_and_its_last_submission() {
        let mut usage = Usage { waiting: 1, sent_in: 12, idle_since: None };
        assert!(!usage.expired(12, 0));
        assert!(!usage.expired(12, IDLE_MS));
        usage.waiting = 0;
        usage.sent_in = 14;
        assert!(!usage.expired(13, 2 * IDLE_MS));
        let idle_since = 3 * IDLE_MS;
        assert!(!usage.expired(14, idle_since));
        assert!(!usage.expired(14, idle_since + IDLE_MS - 1));
        assert!(usage.expired(14, idle_since + IDLE_MS));
    }

    /// Runs `f` with the switch `on` on this thread.
    fn with_switch<T>(on: bool, f: impl FnOnce() -> T) -> T {
        TEST_ON.with(|c| c.set(Some(on)));
        let t = f();
        TEST_ON.with(|c| c.set(None));
        t
    }

    #[test]
    fn the_switch_is_on_only_for_one() {
        assert!(on_value(Some("1")));
        assert!(on_value(Some(" 1 ")));
        for off in [None, Some(""), Some("0"), Some("true"), Some("on"), Some("11")] {
            assert!(!on_value(off), "{off:?}");
        }
    }

    #[test]
    fn off_the_arenas_and_their_cuts_are_as_before() {
        assert_eq!(sizes(false), (16 << 20, 4 << 20));
        with_switch(false, || {
            assert_eq!((arena_bytes(), piece_most()), (ARENA, ARENA_PIECE_MOST));
            let mut staging = Staging::new("test upload", |_, _| {});
            let Err(arena) = staging.cut(ARENA_PIECE_MOST) else { panic!("an empty staging wants an arena") };
            assert!(!arena.own);
            assert_eq!(arena.bytes(), 16 << 20);
            let Err(own) = staging.cut(ARENA_PIECE_MOST + 1) else { panic!("over 4 MiB wants a buffer of its own") };
            assert!(own.own);
            assert_eq!(own.bytes(), ARENA_PIECE_MOST + 1);
        });
    }

    #[test]
    fn on_the_arenas_are_32_mib_and_cut_up_to_16() {
        assert_eq!(sizes(true), (32 << 20, 16 << 20));
        with_switch(true, || {
            let mut staging = Staging::new("test upload", |_, _| {});
            let Err(arena) = staging.cut(16 << 20) else { panic!("an empty staging wants an arena") };
            assert!(!arena.own);
            assert_eq!(arena.bytes(), 32 << 20);
            let Err(own) = staging.cut((16 << 20) + 1) else { panic!("over 16 MiB wants a buffer of its own") };
            assert!(own.own);
            assert_eq!(own.bytes(), (16 << 20) + 1);
        });
    }

    #[test]
    fn off_only_upload_memory_is_asked_for() {
        let (mut reserved, mut released, mut carded) = (false, false, false);
        let got = place(
            false,
            || {
                reserved = true;
                Some(1u32)
            },
            |_| released = true,
            || {
                carded = true;
                Some("card")
            },
            || Some("upload"),
        );
        assert_eq!(got, Some(("upload", None)));
        assert!(!reserved && !released && !carded, "off: neither the budget nor the card's memory is asked");
        let got: Option<(&str, _)> = place(false, || Some(1u32), |_| {}, || Some("card"), || None);
        assert_eq!(got, None);
    }

    #[test]
    fn on_the_card_within_the_budget_else_upload_memory_with_the_budget_given_back() {
        let mut released = None;
        let got = place(true, || Some(7u32), |r| released = Some(r), || Some("card"), || Some("upload"));
        assert_eq!(got, Some(("card", Some(Placement::OnCard))));
        assert_eq!(released, None, "an arena on the card keeps its share of the budget");

        let mut released = None;
        let got = place(true, || Some(8u32), |r| released = Some(r), || None, || Some("upload"));
        assert_eq!(got, Some(("upload", Some(Placement::NoCardMemory))));
        assert_eq!(released, Some(8), "none made on the card: its share goes back");

        let mut released = None;
        let got: Option<(&str, _)> = place(true, || Some(9u32), |r| released = Some(r), || None, || None);
        assert_eq!(got, None);
        assert_eq!(released, Some(9));

        let mut carded = false;
        let got = place(
            true,
            || None::<u32>,
            |_| panic!("nothing reserved, nothing given back"),
            || {
                carded = true;
                Some("card")
            },
            || Some("upload"),
        );
        assert_eq!(got, Some(("upload", Some(Placement::OverBudget))));
        assert!(!carded, "past the budget the card's memory is not asked");
    }

    #[test]
    fn the_budget_words_are_empty_with_the_switch_off() {
        assert_eq!(with_switch(false, placed_words), "");
        let words = with_switch(true, placed_words);
        assert!(words.starts_with("; upload arenas made since the last line (WOOL_STAGING_ON_CARD): "), "{words}");
    }

    #[test]
    #[ignore = "requires D3D12 card memory that the CPU maps"]
    fn on_an_arena_is_made_in_the_cards_memory_and_written_front_to_back() {
        let made = with_switch(true, || {
            Want { len: 1 << 20, own: false, name: "test upload on the card", made: |_, _| {} }.make().unwrap()
        });
        assert!(!made.own);
        assert_eq!(made.len, 32 << 20);
        // (Counted with the other tests' arenas: at least this one.)
        assert!(PLACED[Placement::OnCard as usize].load(Relaxed) >= 1, "made in the card's memory");
        // SAFETY: the arena's mapping, `made.len` bytes, written only.
        unsafe { std::ptr::write_bytes(made.data, 0xa5, made.len as usize) };
        // SAFETY: a plain query of a live buffer.
        let heap = unsafe {
            let mut props = windows::Win32::Graphics::Direct3D12::D3D12_HEAP_PROPERTIES::default();
            made.buffer.GetHeapProperties(Some(&mut props), None).unwrap();
            props.Type
        };
        assert_eq!(heap, windows::Win32::Graphics::Direct3D12::D3D12_HEAP_TYPE_GPU_UPLOAD);
    }

    /// A piece of an arena in the card's memory, written front to back by
    /// the CPU, is what a copy queue's copy out of it reads.
    #[test]
    #[ignore = "requires D3D12 card memory that the CPU maps"]
    fn on_a_copy_queue_copies_what_the_cpu_wrote_into_a_piece() {
        use windows::Win32::Graphics::Direct3D12::*;
        use windows::core::Interface;
        let h = host().unwrap();
        let len: u64 = 3 << 20;
        let (piece, made) = with_switch(true, || {
            let mut staging = Staging::new("test upload on the card", |_, _| {});
            let Err(want) = staging.cut(len) else { panic!("an empty staging wants an arena") };
            let piece = staging.cut_with(len, want.make().unwrap()).ok().unwrap();
            // A second piece, so the copy reads at an offset.
            let second = staging.cut(len).ok().unwrap();
            (second, piece)
        });
        assert_eq!(piece.offset, len);
        // SAFETY: the pieces' mappings, `len` bytes each, written front to back only.
        unsafe {
            std::ptr::write_bytes(made.data, 0x5a, len as usize);
            for i in 0..len as usize {
                *piece.data.add(i) = (i % 251) as u8;
            }
        }
        let read = h.read_back_buffer(crate::hostmem::Pool::ReadBack, len).unwrap();
        // SAFETY: plain creations, a copy recorded and run, waited for.
        unsafe {
            let queue: ID3D12CommandQueue = h
                .device
                .CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_COPY, ..Default::default() })
                .unwrap();
            let alloc: ID3D12CommandAllocator = h.device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_COPY).unwrap();
            let list: ID3D12GraphicsCommandList =
                h.device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_COPY, &alloc, None).unwrap();
            list.CopyBufferRegion(&read, 0, &piece.buffer, piece.offset, len);
            list.Close().unwrap();
            queue.ExecuteCommandLists(&[Some(list.cast().unwrap())]);
            let fence: ID3D12Fence = h.device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
            queue.Signal(&fence, 1).unwrap();
            let start = std::time::Instant::now();
            while fence.GetCompletedValue() < 1 {
                assert!(start.elapsed().as_secs() < 10, "the copy did not finish");
                std::thread::yield_now();
            }
            let mut data = std::ptr::null_mut();
            read.Map(0, None, Some(&mut data)).unwrap();
            let got = std::slice::from_raw_parts(data.cast::<u8>(), len as usize);
            assert!(got.iter().enumerate().all(|(i, &b)| b == (i % 251) as u8), "the copy read other bytes");
            read.Unmap(0, None);
        }
    }

    #[test]
    #[ignore = "requires D3D12 upload buffers"]
    fn trimming_a_spare_preserves_the_indices_of_queued_uploads() {
        let mut staging = Staging::new("test upload", |_, _| {});
        let make = || Want { len: ARENA_PIECE_MOST, own: false, name: "test upload", made: |_, _| {} }.make().unwrap();
        let first = staging.cut_with(ARENA_PIECE_MOST, make()).ok().unwrap();
        for _ in 1..ARENA / ARENA_PIECE_MOST {
            let piece = staging.cut(ARENA_PIECE_MOST).ok().unwrap();
            staging.taken(piece.arena, 7);
        }
        let active = staging.cut_with(ARENA_PIECE_MOST, make()).ok().unwrap();
        assert_eq!(first.arena, Some(0));
        assert_eq!(active.arena, Some(1));

        assert!(staging.trim(7, IDLE_MS).is_empty());
        staging.taken(first.arena, 8);
        assert!(staging.trim(7, IDLE_MS * 2).is_empty());
        assert!(staging.trim(8, IDLE_MS * 3).is_empty());
        let released = staging.trim(8, IDLE_MS * 4);
        assert_eq!(released.as_slice(), &[first.buffer]);
        assert!(staging.arenas[0].is_none());
        staging.taken(active.arena, 9);
        let _ = staging.cut_with(ARENA_PIECE_MOST, make()).ok().unwrap();
        assert_eq!(staging.arenas.len(), 2);
        assert_eq!(staging.arenas[1].as_ref().unwrap().usage.sent_in, 9);
    }
}
