//! Long frames, one line each: not at all by default (`WOOL_HITCH_MS` and
//! `WOOL_HITCH_LIGHT_MS` unset, or `WOOL_HITCH_MS=0`), in the full mode
//! below at a threshold given in ms (`WOOL_HITCH_MS=<ms>`), or in a light
//! mode at the threshold `WOOL_HITCH_LIGHT_MS=<ms>` gives (with
//! `WOOL_HITCH_MS` unset). Without the tracer (`blackbox`) there is no
//! light mode: `WOOL_HITCH_LIGHT_MS` alone is off.
//!
//! **Light mode** (`WOOL_HITCH_LIGHT_MS`, with the tracer): everything below except what costs per
//! draw or a thread of its own. No draw reads the clock (so the line has no
//! silence figure, and says so), no call's start and end feed the silence,
//! and no sampler thread runs: the stall watcher's 100 ms tick
//! (`crate::stall`) takes the presenting thread's stack once when a frame
//! in progress passes the threshold ([`light_tick`]), and a frame that ends
//! long gets it in one more line. A frame that ends before that tick gets
//! no stack.
//!
//! A single frame of a third of a second or more while driving has three
//! suspects the frame line cannot tell apart, since it sums five seconds:
//! the title's own threads (no call of theirs reaches the layer for that
//! long), a draw or dispatch waiting for its host pipeline
//! (`crate::pipeline`), and the layer making memory as the world streams in
//! (heaps of placed buffers, textures placed in heaps, host objects, upload
//! buffers). Here each is summed per frame of the title's, from the start
//! of one present call to the start of the next, and a frame at least the
//! threshold long is said in one line (`hitch:`), with the longest call of
//! the title's into the layer and the Reflex sleep before its game tick.
//!
//! - **silence**: the longest stretch in the frame between two moments the
//!   title's threads were seen in the layer: the start of a draw, the start
//!   and the end of a queue call, a present or a frame event wait. A call
//!   that blocks inside the layer with no other thread calling counts as
//!   silence too; its own time is `inside`, so the two are read together.
//! - **inside**: the longest of those calls, start to end, and which.
//! - **pipelines**: the time title threads waited for host pipelines
//!   (summed over threads, so it can pass the frame's length), the longest
//!   wait, and how many the waiting thread made itself.
//! - **heaps**, **textures placed**: count and time of the driver calls that
//!   make a heap of placed buffers (`crate::heaps`) and that place a texture
//!   (`crate::texheap`, whose allocator makes its own heaps inside the call).
//! - **host objects**, **upload buffers**: what `crate::made` and
//!   `Host::upload_buffer` counted in the frame.
//!
//! The line ends with the suspect that took the largest part of the frame,
//! when one took 40% or more; the figures are there to judge it.
//!
//! **Stacks.** A frame the title spends in its own code says nothing more
//! here: one of 736 ms while driving had the card idle 348 ms for the next
//! submission and every call into the layer short. So a thread of ours
//! ([`sample_loop`]) looks every 20 ms at how long the frame has been going,
//! and from half the threshold on takes the stacks of the title's thread
//! that presents and of the one that last sent lists
//! (`wool_loader::stack_of`: suspended only while its context and stack are
//! copied). A frame that ends long gets a line per thread after its
//! `hitch:` line: the places on the stack in the most samples, and the
//! stacks most taken, innermost first, as `title+rva` or `module+rva`.
//! Samples of frames that end short are dropped unsaid.
//!
//! Off, every hook is one load of a value set once. In the full mode, a
//! draw reads the clock and does two atomic operations; the rest are a few
//! atomic adds. In the light mode a draw is that one load, a call into the
//! layer two clock reads and a few atomics, a present 18 atomic swaps.
//! Frames while the title is held at its menu for the pipelines being made
//! are not said.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// What is summed per frame, by index into [`SUMS`].
#[derive(Clone, Copy)]
#[repr(usize)]
enum S {
    SilenceNs,
    InsideNs,
    InsideWhat,
    PipeWaits,
    PipeUs,
    PipeLongestUs,
    PipeMadeHere,
    Heaps,
    HeapUs,
    HeapKinds,
    Textures,
    TextureUs,
    TextureLongestUs,
    Made,
    MadeBytes,
    Uploads,
    UploadBytes,
    ReflexUs,
    /// Host textures of the texture events made, by who needed them first
    /// (`crate::texevents::Maker`, at its value: [`MAKERS`] counts, then
    /// as many µs).
    MadeBy = 18,
    MadeByUs = 23,
    /// Uploads read and detiled by the drain (count, µs), and its µs waiting
    /// for one the texture thread was in.
    DrainReads = 28,
    DrainReadUs,
    DrainWaitUs,
    /// Uploads read and detiled by the texture thread (count, µs).
    ThreadReads,
    ThreadReadUs,
    /// Texture drains (`Host::texture_send`: the mip handles', the events',
    /// the slots made): count, µs, the longest.
    Drains,
    DrainUs,
    DrainLongestUs,
    /// The mip handles' drains with copies (`Host::mips_send`): count; µs of
    /// the graphics queue's order (`graphics_send`); copies recorded and
    /// their µs with the barriers (the textures made there apart); µs of the
    /// list's close and execution; slots made again and their µs.
    MipsSends,
    MipsOrderUs,
    MipsCopies,
    MipsCopyUs,
    MipsExecuteUs,
    MipsRemade,
    MipsRemakeUs,
    /// The rest of a mip handles' drain: µs of the `Shows` loop (the handle
    /// told its texture: `texevents::handle_sent`, `mips::sent`), of keeping
    /// the list and retiring the buffers with the dropped textures and ops,
    /// and the whole drain's µs.
    MipsShowsUs,
    MipsKeepUs,
    MipsTotalUs,
    /// The texture drains' parts beside the mip handles' (`Host::texture_send`):
    /// the kept store's trim (`mips::submission`), the events' take and drain,
    /// the due slots made, the lingering slots let go.
    DrainTrimUs,
    DrainEventsUs,
    DrainDueUs,
    DrainLingerUs,
    /// The mip handles' maker thread (`crate::mips`, `WOOL_MIPS_MAKE_AHEAD=1`):
    /// changes gone before their turn, changes whose texture another made
    /// first, the most changes waiting, and the longest from a change's
    /// opening to its texture made.
    MakerGone,
    MakerAlready,
    MakerDepthMost,
    MakerWaitLongestUs,
    /// Its tries the host had no card memory for (left to the drain), and
    /// the makers that then needed those textures and tried once more: made
    /// then, or no memory again.
    MakerNoMemory,
    AheadRetriedMade,
    AheadRetriedNoMemory,
    /// µs of heaps made and textures placed on the layer's own threads
    /// ([`layer_thread`]): not the title's, so not a suspect of its frame.
    LayerMemoryUs,
    /// The events' take (`texevents::take`): takes, of them skipped by the
    /// early out with no lock; µs waiting for the queue's lock, the longest;
    /// mirrors taken and the distinct handles among them; unbinds taken.
    EventsTakes,
    EventsSkipped,
    EventsQueueWaitUs,
    EventsQueueWaitLongestUs,
    EventsMirrors,
    EventsMirrorsDistinct,
    EventsUnbinds,
    /// The events' step's parts (`Host::texture_send`, `texture_drain`): the
    /// take's µs; the unbinds' (lingering) µs; the uploads' list µs; the
    /// mirrors made (count, µs) and their µs waiting for the registry's lock.
    EventsTakeUs,
    EventsUnbindUs,
    EventsListUs,
    EventsMirrorsMade,
    EventsMirrorUs,
    EventsRegistryWaitUs,
    /// The mip handles' drains' copies by kind (`Host::mips_send`): the
    /// drains with the waves on (`WOOL_MIPS_SEND_WAVES`); textures in the
    /// lists; uploads of new levels (ops, copies); levels kept, copied on
    /// the card (ops, copies); barrier calls and their transitions; µs of
    /// the textures' lookups, and of the rest of the recording (the copies
    /// and barriers).
    MipsWavesOn,
    MipsTextures,
    MipsUploadOps,
    MipsUploadCopies,
    MipsCardOps,
    MipsCardCopies,
    MipsBarrierCalls,
    MipsTransitions,
    MipsLookupUs,
    MipsRecordUs,
    /// The most of one drain: textures, copies (from upload, on the card),
    /// the recording's µs with its lookups.
    MipsMostTextures,
    MipsMostUploadCopies,
    MipsMostCardCopies,
    MipsMostCopyUs,
}

const SUM_COUNT: usize = S::MipsMostCopyUs as usize + 1;

/// The makers counted ([`S::MadeBy`]).
const MAKERS: usize = crate::texevents::Maker::ALL.len();

static SUMS: [AtomicU64; SUM_COUNT] = [const { AtomicU64::new(0) }; SUM_COUNT];

/// The texture sums ([`S::MadeBy`] on) since the last frame-rate line
/// ([`placement_line`]), counted whatever the mode: a stutter under the
/// hitch threshold shows there.
static WINDOW: [AtomicU64; SUM_COUNT] = [const { AtomicU64::new(0) }; SUM_COUNT];

/// The last moment a title thread was seen in the layer ([`seen`]), in
/// [`now`]'s nanoseconds; 0 before the first.
static LAST_SEEN: AtomicU64 = AtomicU64::new(0);

/// The start of the title's last present call, in [`now`]'s nanoseconds;
/// 0 before the first.
static PRESENT_AT: AtomicU64 = AtomicU64::new(0);

/// The title's threads sampled in a long frame: the one that presents, and
/// the one that last sent lists; 0 before the first. Kept whether the lines
/// are on or not: the stall watcher names them (`crate::stall`).
static PRESENTER: AtomicU32 = AtomicU32::new(0);
static SUBMITTER: AtomicU32 = AtomicU32::new(0);

/// The title's thread that presents and the one that last sent lists (0:
/// none yet), for the stall watcher.
#[cfg(feature = "blackbox")]
pub(crate) fn title_threads() -> [u32; 2] {
    [PRESENTER.load(Relaxed), SUBMITTER.load(Relaxed)]
}

/// What walks a thread's stack and names an address, if the app gave them.
#[cfg(feature = "blackbox")]
pub(crate) fn walker() -> Option<(fn(u32) -> Vec<u64>, fn(usize) -> String)> {
    WALK.get().copied()
}

/// The title's call `what` comes from the presenting thread (`present`) or
/// sends lists: its id kept.
fn note_threads(what: usize, present: bool) {
    if present {
        note_thread(&PRESENTER);
    } else if what == crate::framewaits::Call::Execute as usize {
        note_thread(&SUBMITTER);
    }
}

/// Keeps this thread's id in `slot`, stored only when it changes.
fn note_thread(slot: &AtomicU32) {
    let id = thread_id();
    if slot.load(Relaxed) != id {
        slot.store(id, Relaxed);
    }
}

/// What walks a thread's stack and names a code address ([`stacks_with`]).
static WALK: OnceLock<(fn(u32) -> Vec<u64>, fn(usize) -> String)> = OnceLock::new();

/// Frames that ended long, for the sampler to say their samples: the
/// frame's number, its start ([`PRESENT_AT`]) and its length in ms.
static TO_SAY: Mutex<Vec<(u64, u64, u64)>> = Mutex::new(Vec::new());

/// How often the sampler looks, the most samples of a thread in a frame,
/// and how much of the samples a line shows.
const TICK: Duration = Duration::from_millis(20);
const MOST_SAMPLES: usize = 32;
const SHOWN_FRAMES: usize = 12;
const SHOWN_PLACES: usize = 8;
const SHOWN_STACKS: usize = 3;

/// Keeps what walks a stack and names an address for the sampler
/// (`crate::framewaits::hitch_stacks_with`); without them lines come
/// without stacks.
pub(crate) fn stacks_with(walk: fn(u32) -> Vec<u64>, name: fn(usize) -> String) {
    let _ = WALK.set((walk, name));
}

fn thread_id() -> u32 {
    // SAFETY: plain query.
    unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() }
}

/// How long frames are watched ([`parse`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Off,
    /// No clock read per draw, no thread of its own; threshold in us.
    #[cfg(feature = "blackbox")]
    Light(u64),
    /// Everything; threshold in us.
    Full(u64),
}

impl Mode {
    fn threshold_us(self) -> u64 {
        match self {
            Mode::Off => 0,
            #[cfg(feature = "blackbox")]
            Mode::Light(us) => us,
            Mode::Full(us) => us,
        }
    }

    /// Whether a draw or dispatch reads the clock ([`touch`]).
    fn per_draw(self) -> bool {
        matches!(self, Mode::Full(_))
    }
}

/// The light mode's threshold when `WOOL_HITCH_LIGHT_MS` is not a number.
#[cfg(feature = "blackbox")]
const LIGHT_US: u64 = 100_000;

/// The mode, from `WOOL_HITCH_MS` and `WOOL_HITCH_LIGHT_MS` (said once).
fn mode() -> Mode {
    static MODE: OnceLock<Mode> = OnceLock::new();
    *MODE.get_or_init(|| {
        let full = std::env::var("WOOL_HITCH_MS").ok();
        let light = std::env::var("WOOL_HITCH_LIGHT_MS").ok();
        let mode = parse(full.as_deref(), light.as_deref());
        let set = |v: &Option<String>| v.as_deref().is_some_and(|v| !v.trim().is_empty());
        match mode {
            Mode::Off if set(&full) => {
                tracing::info!("hitch: the watcher is off (from the environment, WOOL_HITCH_MS)")
            }
            Mode::Off if set(&light) => tracing::info!(
                "hitch: the watcher is off (from the environment, WOOL_HITCH_LIGHT_MS{})",
                if cfg!(feature = "blackbox") { "" } else { ": the light mode needs the tracer's build" }
            ),
            Mode::Off => tracing::info!(
                "hitch: the watcher is off (the default; WOOL_HITCH_MS=<ms> turns the full one on, \
                 WOOL_HITCH_LIGHT_MS=<ms> the light one)"
            ),
            #[cfg(feature = "blackbox")]
            Mode::Light(us) => tracing::info!(
                "hitch: the watcher is on, light mode (from the environment, WOOL_HITCH_LIGHT_MS): one line for each frame \
                 of the title's that takes {} ms or more, with no clock read per draw and no sampler",
                us / 1000
            ),
            Mode::Full(us) => tracing::info!(
                "hitch: the watcher is on, full mode (from the environment, WOOL_HITCH_MS): one line for each frame of the \
                 title's that takes {} ms or more",
                us / 1000
            ),
        }
        mode
    })
}

/// `WOOL_HITCH_MS` (`full`) and `WOOL_HITCH_LIGHT_MS` (`light`): `full` a
/// number of milliseconds (taken between 20 and 60,000) is the full mode at
/// it; `full` `0`, `off`, `false`, `no` or a value not read is off; `full`
/// unset or empty, the light mode when `light` is set and not `0` (or
/// `off`, `false`, `no`) (with the tracer, [`light_us`]), else off.
fn parse(full: Option<&str>, light: Option<&str>) -> Mode {
    let Some(value) = full.map(str::trim).filter(|v| !v.is_empty()) else {
        #[cfg(feature = "blackbox")]
        if let Some(light) = light.filter(|v| !v.trim().is_empty())
            && wool_shader::switch_value(Some(light)) != Some(false)
        {
            return Mode::Light(light_us(Some(light)));
        }
        #[cfg(not(feature = "blackbox"))]
        let _ = light;
        return Mode::Off;
    };
    match value.to_ascii_lowercase().as_str() {
        "0" | "off" | "false" | "no" => Mode::Off,
        text => match text.parse::<f64>() {
            Ok(ms) if ms.is_finite() && ms > 0.0 => Mode::Full((ms.clamp(20.0, 60_000.0) * 1000.0) as u64),
            _ => {
                tracing::warn!(value, "WOOL_HITCH_MS: expects milliseconds (e.g. 150) or off; hitch lines stay off");
                Mode::Off
            }
        },
    }
}

/// `WOOL_HITCH_LIGHT_MS`: the light mode's threshold in milliseconds
/// (taken between 20 and 60,000), so frames under 100 ms get lines with no
/// clock read per draw. Not a number: 100 ms. The light mode's stack still
/// comes from the stall watcher's 100 ms tick (`WOOL_STALL_S`), so a frame
/// that ends before 100 ms gets its line and, as a rule, no stack, and with
/// the stall watcher off no line has one.
#[cfg(feature = "blackbox")]
fn light_us(value: Option<&str>) -> u64 {
    match value.map(str::trim).map(str::parse::<f64>) {
        Some(Ok(ms)) if ms.is_finite() && ms > 0.0 => (ms.clamp(20.0, 60_000.0) * 1000.0) as u64,
        Some(_) => {
            tracing::warn!("WOOL_HITCH_LIGHT_MS: expects milliseconds (e.g. 50); the light mode stays at 100 ms");
            LIGHT_US
        }
        None => LIGHT_US,
    }
}

/// The threshold in microseconds; 0: off.
fn threshold_us() -> u64 {
    mode().threshold_us()
}

fn on() -> bool {
    mode() != Mode::Off
}

/// Nanoseconds since the first look at the clock here.
fn now() -> u64 {
    static FIRST: OnceLock<Instant> = OnceLock::new();
    FIRST.get_or_init(Instant::now).elapsed().as_nanos() as u64
}

fn add(sum: S, n: u64) {
    SUMS[sum as usize].fetch_add(n, Relaxed);
}

fn most(sum: S, n: u64) -> u64 {
    SUMS[sum as usize].fetch_max(n, Relaxed)
}

/// A title thread is in the layer at `at`: the stretch since the last such
/// moment is a candidate for the frame's silence.
fn seen(at: u64) {
    let before = LAST_SEEN.fetch_max(at, Relaxed);
    if before != 0 && at > before {
        most(S::SilenceNs, at - before);
    }
}

/// A draw or dispatch of the title's begins (`crate::framewaits::happened`).
/// Only the full mode reads the clock here.
pub(crate) fn touch() {
    if mode().per_draw() {
        seen(now());
    }
}

/// A call of the title's into the layer, timed from [`enter`] to [`leave`].
pub(crate) struct Inside {
    what: usize,
    at: u64,
}

/// The title's call `what` (an index of `crate::framewaits::NAMES`) begins;
/// a present ends the frame before it.
pub(crate) fn enter(what: usize, present: bool) -> Option<Inside> {
    // With the tracer, kept whatever the mode (the stall watcher names them).
    #[cfg(feature = "blackbox")]
    note_threads(what, present);
    let mode = mode();
    if mode == Mode::Off {
        return None;
    }
    #[cfg(not(feature = "blackbox"))]
    note_threads(what, present);
    let at = now();
    if mode.per_draw() {
        seen(at);
    }
    if present {
        if mode.per_draw() {
            sampler();
        }
        frame_ends(at);
    }
    Some(Inside { what, at })
}

/// The call [`enter`] began returns.
pub(crate) fn leave(call: Inside) {
    let at = now();
    if mode().per_draw() {
        seen(at);
    }
    let ns = at.saturating_sub(call.at);
    if most(S::InsideNs, ns) < ns {
        SUMS[S::InsideWhat as usize].store(call.what as u64, Relaxed);
    }
}

/// A title thread waited `us` microseconds for a host pipeline.
pub(crate) fn pipeline_wait(us: u64) {
    if on() {
        add(S::PipeWaits, 1);
        add(S::PipeUs, us);
        most(S::PipeLongestUs, us);
    }
}

/// A title thread made the pipeline it waited for itself.
pub(crate) fn pipeline_made_here() {
    if on() {
        add(S::PipeMadeHere, 1);
    }
}

thread_local! {
    /// Whether this thread is one of the layer's own that make memory
    /// ([`layer_thread`]).
    static LAYER_THREAD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// This thread is one of the layer's own (the texture thread, the mip
/// handles' maker, the upload heaps' filler): the heaps and textures it
/// makes are not on the title's way, and a frame's suspect leaves them out.
pub(crate) fn layer_thread() {
    LAYER_THREAD.with(|t| t.set(true));
}

fn on_layer_thread() -> bool {
    LAYER_THREAD.with(std::cell::Cell::get)
}

/// A heap of placed buffers of kind `kind` (`crate::heaps::Kind`) was made
/// in `us` microseconds.
pub(crate) fn heap_made(kind: usize, us: u64) {
    if on() {
        add(S::Heaps, 1);
        add(S::HeapUs, us);
        SUMS[S::HeapKinds as usize].fetch_or(1 << kind.min(7), Relaxed);
        if on_layer_thread() {
            add(S::LayerMemoryUs, us);
        }
    }
}

/// A texture was placed in a heap in `us` microseconds (`crate::texheap`).
pub(crate) fn texture_placed(us: u64) {
    if on() {
        add(S::Textures, 1);
        add(S::TextureUs, us);
        most(S::TextureLongestUs, us);
        if on_layer_thread() {
            add(S::LayerMemoryUs, us);
        }
    }
}

/// A host object of `bytes` was made (`crate::made::at`).
pub(crate) fn made(bytes: u64) {
    if on() {
        add(S::Made, 1);
        add(S::MadeBytes, bytes);
    }
}

/// An upload buffer of `bytes` was made (`Host::upload_buffer`).
pub(crate) fn upload(bytes: u64) {
    if on() {
        add(S::Uploads, 1);
        add(S::UploadBytes, bytes);
    }
}

/// `WOOL_PLACEMENT_COUNTERS=1`: the placement counters (textures made by
/// maker, the reads, the drains and their parts, the mip handles' maker
/// thread), their clocks, the 5 s `texture placement` line and their words
/// in the hitch line. Off by default: none of their clocks is read and
/// nothing of theirs is counted or said. The hitch watcher's own sums
/// (`WOOL_HITCH_MS`, `WOOL_HITCH_LIGHT_MS`) stay as they were. Read once,
/// and said.
pub(crate) fn counters() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var("WOOL_PLACEMENT_COUNTERS").ok().is_some_and(|v| v.trim() == "1");
        tracing::info!(
            on,
            "texture placement counters {} (WOOL_PLACEMENT_COUNTERS=1 counts and says them every 5 s; off by default)",
            if on { "on" } else { "off" }
        );
        on
    })
}

/// The clock now, with the placement counters on ([`counters`]); `None`
/// (no clock read) with them off.
pub(crate) fn clock() -> Option<Instant> {
    counters().then(Instant::now)
}

/// µs since `at` ([`clock`]); 0 for `None`.
pub(crate) fn us_since(at: Option<Instant>) -> u64 {
    at.map_or(0, |at| at.elapsed().as_micros() as u64)
}

/// Adds `n` at index `at` of the frame's sums (with the lines on) and of
/// the window's (always: [`placement_line`]).
fn add_at(at: usize, n: u64) {
    if on() {
        SUMS[at].fetch_add(n, Relaxed);
    }
    WINDOW[at].fetch_add(n, Relaxed);
}

/// [`add_at`] of sum `sum`.
fn add_both(sum: S, n: u64) {
    add_at(sum as usize, n);
}

/// A host texture of the texture events was made in `us` microseconds by
/// `maker`.
pub(crate) fn made_by(maker: crate::texevents::Maker, us: u64) {
    if !counters() {
        return;
    }
    let maker = (maker as usize).min(MAKERS - 1);
    add_at(S::MadeBy as usize + maker, 1);
    add_at(S::MadeByUs as usize + maker, us);
}

/// A mip handles' drain with copies (`Host::mips_send`): `order_us` for
/// the graphics queue's order, `copies` recorded in `copy_us` (the textures
/// made there apart), `execute_us` for the list's close and execution,
/// `remade` slots made again in `remake_us`.
pub(crate) fn mips_sent(order_us: u64, copies: u64, copy_us: u64, execute_us: u64, remade: u64, remake_us: u64) {
    if !counters() {
        return;
    }
    add_both(S::MipsSends, 1);
    add_both(S::MipsOrderUs, order_us);
    add_both(S::MipsCopies, copies);
    add_both(S::MipsCopyUs, copy_us);
    add_both(S::MipsExecuteUs, execute_us);
    add_both(S::MipsRemade, remade);
    add_both(S::MipsRemakeUs, remake_us);
}

/// That drain's copies by kind (`kinds`), with the waves on or off
/// (`waves`), `lookup_us` of its textures' lookups and `record_us` of the
/// rest of its recording.
pub(crate) fn mips_kinds(waves: bool, kinds: crate::host::MipsKinds, lookup_us: u64, record_us: u64) {
    if !counters() {
        return;
    }
    add_both(S::MipsWavesOn, u64::from(waves));
    add_both(S::MipsTextures, kinds.textures);
    add_both(S::MipsUploadOps, kinds.upload_ops);
    add_both(S::MipsUploadCopies, kinds.upload_copies);
    add_both(S::MipsCardOps, kinds.card_ops);
    add_both(S::MipsCardCopies, kinds.card_copies);
    add_both(S::MipsBarrierCalls, kinds.barrier_calls);
    add_both(S::MipsTransitions, kinds.transitions);
    add_both(S::MipsLookupUs, lookup_us);
    add_both(S::MipsRecordUs, record_us);
    most_both(S::MipsMostTextures, kinds.textures);
    most_both(S::MipsMostUploadCopies, kinds.upload_copies);
    most_both(S::MipsMostCardCopies, kinds.card_copies);
    most_both(S::MipsMostCopyUs, lookup_us + record_us);
}

/// The rest of that drain: the `Shows` loop's µs, keeping and retiring's,
/// and the whole drain's.
pub(crate) fn mips_sent_rest(shows_us: u64, keep_us: u64, total_us: u64) {
    if !counters() {
        return;
    }
    add_both(S::MipsShowsUs, shows_us);
    add_both(S::MipsKeepUs, keep_us);
    add_both(S::MipsTotalUs, total_us);
}

/// A texture drain's parts beside the mip handles' (`Host::texture_send`).
pub(crate) fn drain_parts(trim_us: u64, events_us: u64, due_us: u64, linger_us: u64) {
    if !counters() {
        return;
    }
    add_both(S::DrainTrimUs, trim_us);
    add_both(S::DrainEventsUs, events_us);
    add_both(S::DrainDueUs, due_us);
    add_both(S::DrainLingerUs, linger_us);
}

/// The events' take (`texevents::take`): `skipped` by the early out (no
/// lock), else `waited_us` for the queue's lock in all (the longest
/// `longest_us`), and `mirrors` taken (`distinct` handles) and `unbinds`.
pub(crate) fn events_take(skipped: bool, waited_us: u64, longest_us: u64, mirrors: u64, distinct: u64, unbinds: u64) {
    if !counters() {
        return;
    }
    add_both(S::EventsTakes, 1);
    if skipped {
        add_both(S::EventsSkipped, 1);
        return;
    }
    add_both(S::EventsQueueWaitUs, waited_us);
    most_both(S::EventsQueueWaitLongestUs, longest_us);
    add_both(S::EventsMirrors, mirrors);
    add_both(S::EventsMirrorsDistinct, distinct);
    add_both(S::EventsUnbinds, unbinds);
}

/// The events' step's parts (`Host::texture_send`, `Host::texture_drain`):
/// the take's µs, the unbinds', the uploads' list, `made` mirrored slots in
/// `mirror_us` with `registry_us` of it waiting for the registry's lock.
pub(crate) fn events_parts(take_us: u64, unbind_us: u64, list_us: u64, made: u64, mirror_us: u64, registry_us: u64) {
    if !counters() {
        return;
    }
    add_both(S::EventsTakeUs, take_us);
    add_both(S::EventsUnbindUs, unbind_us);
    add_both(S::EventsListUs, list_us);
    add_both(S::EventsMirrorsMade, made);
    add_both(S::EventsMirrorUs, mirror_us);
    add_both(S::EventsRegistryWaitUs, registry_us);
}

/// The most of `sum` in the frame's sums (lines on) and the window's.
fn most_both(sum: S, n: u64) {
    if on() {
        most(sum, n);
    }
    WINDOW[sum as usize].fetch_max(n, Relaxed);
}

/// The mip handles' maker thread took a change: gone before its turn,
/// made by another first, or made by it `waited_us` after the change was
/// opened; `depth` changes were waiting then.
pub(crate) fn maker_took(gone: bool, already: bool, waited_us: u64, depth: u64) {
    if !counters() {
        return;
    }
    if gone {
        add_both(S::MakerGone, 1);
    } else if already {
        add_both(S::MakerAlready, 1);
    } else {
        most_both(S::MakerWaitLongestUs, waited_us);
    }
    most_both(S::MakerDepthMost, depth);
}

/// The mip handles' maker thread's try had no card memory: left to the
/// maker that needs the texture; `depth` changes were waiting then.
pub(crate) fn maker_no_memory(depth: u64) {
    if !counters() {
        return;
    }
    add_both(S::MakerNoMemory, 1);
    most_both(S::MakerDepthMost, depth);
}

/// A maker that needed a texture whose try ahead had no card memory tried
/// once more: `made`, or no memory again.
pub(crate) fn ahead_retried(made: bool) {
    if !counters() {
        return;
    }
    add_both(if made { S::AheadRetriedMade } else { S::AheadRetriedNoMemory }, 1);
}

/// An upload of the texture events was read and detiled in `us`
/// microseconds, by the drain or by the texture thread.
pub(crate) fn texture_read(by_drain: bool, us: u64) {
    if !counters() {
        return;
    }
    if by_drain {
        add_both(S::DrainReads, 1);
        add_both(S::DrainReadUs, us);
    } else {
        add_both(S::ThreadReads, 1);
        add_both(S::ThreadReadUs, us);
    }
}

/// The drain waited `us` microseconds for an upload the texture thread was
/// reading.
pub(crate) fn drain_waited(us: u64) {
    if !counters() {
        return;
    }
    add_both(S::DrainWaitUs, us);
}

/// A texture drain (`Host::texture_send`) took `us` microseconds.
pub(crate) fn drained(us: u64) {
    if !counters() {
        return;
    }
    add_both(S::Drains, 1);
    add_both(S::DrainUs, us);
    most_both(S::DrainLongestUs, us);
}

/// The texture sums of `sums` ([`S::MadeBy`] on) in words.
fn placement_words(sums: &[u64; SUM_COUNT]) -> String {
    let ms = |us: u64| us as f64 / 1e3;
    let made: Vec<String> = crate::texevents::Maker::ALL
        .iter()
        .map(|&maker| {
            let i = maker as usize;
            format!(
                "by {} {} in {:.1} ms",
                maker.words(),
                sums[S::MadeBy as usize + i],
                ms(sums[S::MadeByUs as usize + i])
            )
        })
        .collect();
    format!(
        "textures made {}; uploads read by the drain {} in {:.1} ms (waiting {:.1} ms for the texture thread), by the \
         texture thread {} in {:.1} ms; drains {} in {:.1} ms, the longest {:.1} ms; the mip handles' drains with \
         copies {}: the graphics queue's order {:.1} ms, copies {} recorded in {:.1} ms (with their barriers; the \
         textures made there apart), the list closed and sent in {:.1} ms, slots made again {} in {:.1} ms",
        made.join(", "),
        sums[S::DrainReads as usize],
        ms(sums[S::DrainReadUs as usize]),
        ms(sums[S::DrainWaitUs as usize]),
        sums[S::ThreadReads as usize],
        ms(sums[S::ThreadReadUs as usize]),
        sums[S::Drains as usize],
        ms(sums[S::DrainUs as usize]),
        ms(sums[S::DrainLongestUs as usize]),
        sums[S::MipsSends as usize],
        ms(sums[S::MipsOrderUs as usize]),
        sums[S::MipsCopies as usize],
        ms(sums[S::MipsCopyUs as usize]),
        ms(sums[S::MipsExecuteUs as usize]),
        sums[S::MipsRemade as usize],
        ms(sums[S::MipsRemakeUs as usize]),
    ) + &drain_parts_words(sums)
        + &mips_kinds_words(sums)
}

/// The mip handles' copies by kind in words ([`S::MipsTextures`] on).
fn mips_kinds_words(sums: &[u64; SUM_COUNT]) -> String {
    let at = |s: S| sums[s as usize];
    let ms = |us: u64| us as f64 / 1e3;
    format!(
        "; the mip handles' copies by kind (with WOOL_MIPS_SEND_WAVES in {} of {} drains): textures {}, uploads of new \
         levels {} with {} copies, kept levels copied on the card {} with {} copies; barrier calls {} ({} transitions); \
         the textures' lookups {:.1} ms, the copies and barriers recorded in {:.1} ms; the most in one drain (each \
         apart): textures {}, copies from upload {}, copies on the card {}, recorded in {:.1} ms",
        at(S::MipsWavesOn),
        at(S::MipsSends),
        at(S::MipsTextures),
        at(S::MipsUploadOps),
        at(S::MipsUploadCopies),
        at(S::MipsCardOps),
        at(S::MipsCardCopies),
        at(S::MipsBarrierCalls),
        at(S::MipsTransitions),
        ms(at(S::MipsLookupUs)),
        ms(at(S::MipsRecordUs)),
        at(S::MipsMostTextures),
        at(S::MipsMostUploadCopies),
        at(S::MipsMostCardCopies),
        ms(at(S::MipsMostCopyUs)),
    )
}

/// The drains' parts and the maker thread's figures in words: each drain
/// part, and what none of them holds as "other".
fn drain_parts_words(sums: &[u64; SUM_COUNT]) -> String {
    let at = |s: S| sums[s as usize];
    let ms = |us: u64| us as f64 / 1e3;
    let mips_placed = sums[S::MadeByUs as usize + crate::texevents::Maker::MipsDrain as usize];
    let mips_parts = mips_placed
        + at(S::MipsOrderUs)
        + at(S::MipsCopyUs)
        + at(S::MipsExecuteUs)
        + at(S::MipsShowsUs)
        + at(S::MipsKeepUs)
        + at(S::MipsRemakeUs);
    let mips_other = at(S::MipsTotalUs).saturating_sub(mips_parts);
    let parts = at(S::DrainTrimUs) + at(S::MipsTotalUs) + at(S::DrainEventsUs) + at(S::DrainDueUs) + at(S::DrainLingerUs);
    let other = at(S::DrainUs).saturating_sub(parts);
    format!(
        "; the drains' parts: the kept store's trim {:.1} ms, the mip handles' drains {:.1} ms (of it the handles told \
         their textures {:.1} ms, keeping the list and retiring {:.1} ms, other {:.1} ms), the events' take and drain \
         {:.1} ms, due slots {:.1} ms, lingering slots {:.1} ms, other {:.1} ms; the mip handles' maker thread: changes \
         gone before their turn {}, made first by another {}, the most waiting {}, the longest from opening to made \
         {:.1} ms, tries with no card memory {} (tried again by the one that needed it: made {}, no memory again {})",
        ms(at(S::DrainTrimUs)),
        ms(at(S::MipsTotalUs)),
        ms(at(S::MipsShowsUs)),
        ms(at(S::MipsKeepUs)),
        ms(mips_other),
        ms(at(S::DrainEventsUs)),
        ms(at(S::DrainDueUs)),
        ms(at(S::DrainLingerUs)),
        ms(other),
        at(S::MakerGone),
        at(S::MakerAlready),
        at(S::MakerDepthMost),
        ms(at(S::MakerWaitLongestUs)),
        at(S::MakerNoMemory),
        at(S::AheadRetriedMade),
        at(S::AheadRetriedNoMemory),
    ) + &events_words(sums)
}

/// The events' step in words: its takes (skipped, locked), the queue's
/// lock waited for, mirrors and distinct handles, unbinds; then its parts
/// (the take, unbinds, the uploads' list, the mirrors made and their wait
/// for the registry's lock) and what none of them holds as "other".
fn events_words(sums: &[u64; SUM_COUNT]) -> String {
    let at = |s: S| sums[s as usize];
    let ms = |us: u64| us as f64 / 1e3;
    let takes = at(S::EventsTakes);
    let skipped = at(S::EventsSkipped);
    let parts = at(S::EventsTakeUs) + at(S::EventsUnbindUs) + at(S::EventsListUs) + at(S::EventsMirrorUs);
    let other = at(S::DrainEventsUs).saturating_sub(parts);
    format!(
        "; the events' step: takes {takes}, skipped {skipped} (no lock), locked {}; waiting for the queue's lock {:.1} ms \
         (the longest {:.2} ms); mirrors taken {} ({} distinct), unbinds {}; the take {:.1} ms, unbinds {:.1} ms, the \
         uploads' list {:.1} ms, slots mirrored {} in {:.1} ms (waiting for the registry's lock {:.1} ms), other {:.1} ms",
        takes.saturating_sub(skipped),
        ms(at(S::EventsQueueWaitUs)),
        ms(at(S::EventsQueueWaitLongestUs)),
        at(S::EventsMirrors),
        at(S::EventsMirrorsDistinct),
        at(S::EventsUnbinds),
        ms(at(S::EventsTakeUs)),
        ms(at(S::EventsUnbindUs)),
        ms(at(S::EventsListUs)),
        at(S::EventsMirrorsMade),
        ms(at(S::EventsMirrorUs)),
        ms(at(S::EventsRegistryWaitUs)),
        ms(other),
    )
}

/// At each frame-rate line: the texture sums since the last (made, read,
/// drained), in every mode, when a texture was made or a drain took 1 ms
/// or more.
pub(crate) fn placement_line(frames: f64) {
    if !counters() {
        return;
    }
    let sums: [u64; SUM_COUNT] = std::array::from_fn(|i| {
        if i >= S::MadeBy as usize { WINDOW[i].swap(0, Relaxed) } else { 0 }
    });
    let made: u64 = (0..MAKERS).map(|i| sums[S::MadeBy as usize + i]).sum();
    if made == 0 && sums[S::DrainLongestUs as usize] < 1000 {
        return;
    }
    tracing::info!("texture placement over {frames:.0} frames: {}", placement_words(&sums));
}

/// The Reflex sleep before a game tick took `us` microseconds.
pub(crate) fn reflex_slept(us: u64) {
    if on() {
        add(S::ReflexUs, us);
    }
}

/// The present starting at `at` ends the title's frame: its sums are taken,
/// and said if it was long.
fn frame_ends(at: u64) {
    let before = PRESENT_AT.swap(at, Relaxed);
    let sums: [u64; SUM_COUNT] = std::array::from_fn(|i| SUMS[i].swap(0, Relaxed));
    let took_us = at.saturating_sub(before) / 1000;
    if before == 0 || took_us < threshold_us() || crate::pipeline::holding_input() {
        return;
    }
    let get = |sum: S| sums[sum as usize];
    let ms = |us: u64| us as f64 / 1e3;
    let frame_ms = ms(took_us);
    let light = !mode().per_draw();
    let silence_ms = (!light).then(|| ms(get(S::SilenceNs) / 1000));
    let inside_ms = ms(get(S::InsideNs) / 1000);
    let inside_what = crate::framewaits::NAMES.get(get(S::InsideWhat) as usize).copied().unwrap_or("?");
    let pipe_ms = ms(get(S::PipeUs));
    // Only what the title's threads waited for: not the layer's own threads'.
    let memory_ms = ms((get(S::HeapUs) + get(S::TextureUs)).saturating_sub(get(S::LayerMemoryUs)));
    let kinds = get(S::HeapKinds);
    let kind_names: Vec<&str> = ["card", "upload", "read-back", "shared"]
        .iter()
        .enumerate()
        .filter(|&(i, _)| kinds & (1 << i) != 0)
        .map(|(_, name)| *name)
        .collect();
    let suspect = suspect(frame_ms, pipe_ms, memory_ms, inside_ms, silence_ms);
    tracing::info!(
        "hitch: frame {} took {frame_ms:.0} ms: {}; longest call into the layer {inside_ms:.1} ms ({inside_what}); pipelines: \
         {} waits, {pipe_ms:.1} ms over all threads, the longest {:.1} ms, {} made by the waiting thread; heaps \
         made {} in {:.1} ms [{}]; textures placed {} in {:.1} ms, the longest {:.1} ms; host objects made {} \
         ({:.1} MB); upload buffers made {} ({:.1} MB); Reflex slept {:.1} ms; {}of the heaps' and placements' ms, \
         {:.1} on the layer's own threads (not counted as the title's); most likely: {suspect}",
        crate::frame::current(),
        silence_part(silence_ms),
        get(S::PipeWaits),
        ms(get(S::PipeLongestUs)),
        get(S::PipeMadeHere),
        get(S::Heaps),
        ms(get(S::HeapUs)),
        kind_names.join(" "),
        get(S::Textures),
        ms(get(S::TextureUs)),
        ms(get(S::TextureLongestUs)),
        get(S::Made),
        get(S::MadeBytes) as f64 / 1e6,
        get(S::Uploads),
        get(S::UploadBytes) as f64 / 1e6,
        ms(get(S::ReflexUs)),
        // (With `WOOL_PLACEMENT_COUNTERS=1` only.)
        if counters() { placement_words(&sums) + "; " } else { String::new() },
        ms(get(S::LayerMemoryUs)),
    );
    #[cfg(feature = "blackbox")]
    {
        SAID[0].fetch_add(1, Relaxed);
        SAID[1].store(crate::frame::current(), Relaxed);
        SAID[2].store(took_us / 1000, Relaxed);
    }
    // After the line, so that the samples' lines follow it.
    #[cfg(feature = "blackbox")]
    if light {
        let taken = LIGHT_STACK.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some((start, after_ms, stack)) = taken
            && start == before
        {
            tracing::info!(
                "hitch: frame {} ({} ms), the title's thread that presents, {after_ms} ms into the frame (innermost first): {stack}",
                crate::frame::current(),
                took_us / 1000
            );
        }
        return;
    }
    if WALK.get().is_some() {
        TO_SAY.lock().unwrap_or_else(|e| e.into_inner()).push((crate::frame::current(), before, took_us / 1000));
    }
}

/// Hitch lines said so far, and the last one's frame and length in ms.
#[cfg(feature = "blackbox")]
static SAID: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// For the report key's `frame.txt`: the hitch lines said so far.
#[cfg(feature = "blackbox")]
pub(crate) fn said() -> String {
    match mode() {
        Mode::Off => "none (the watcher is off)".into(),
        mode => match SAID[0].load(Relaxed) {
            0 => format!("none at {} ms or more", mode.threshold_us() / 1000),
            n => format!(
                "{n} at {} ms or more, the last at frame {} ({} ms)",
                mode.threshold_us() / 1000,
                SAID[1].load(Relaxed),
                SAID[2].load(Relaxed)
            ),
        },
    }
}

/// The line's silence figure, or why it has none (the light mode does not
/// read the clock per draw).
fn silence_part(silence_ms: Option<f64>) -> String {
    match silence_ms {
        Some(ms) => format!("silence {ms:.0} ms (the longest stretch with no title thread seen in the layer)"),
        #[cfg(feature = "blackbox")]
        None => "silence not measured (light mode: no clock read per draw)".to_owned(),
        #[cfg(not(feature = "blackbox"))]
        None => String::new(),
    }
}

/// The light mode's one stack of a long frame: the frame's start
/// ([`PRESENT_AT`]), how far into it, the stack named.
#[cfg(feature = "blackbox")]
static LIGHT_STACK: Mutex<Option<(u64, u64, String)>> = Mutex::new(None);

/// The light mode's stack, from the stall watcher's 100 ms tick: once per
/// frame, when the frame in progress has passed the threshold, the
/// presenting thread's stack. Nothing in the full mode (its sampler does
/// more) or off.
#[cfg(feature = "blackbox")]
pub(crate) fn light_tick() {
    const SHOWN: usize = 16;
    static TAKEN_FOR: AtomicU64 = AtomicU64::new(0);
    let Mode::Light(threshold) = mode() else { return };
    let start = PRESENT_AT.load(Relaxed);
    if start == 0 || TAKEN_FOR.load(Relaxed) == start || crate::pipeline::holding_input() {
        return;
    }
    let into_us = now().saturating_sub(start) / 1000;
    let presenter = PRESENTER.load(Relaxed);
    if into_us < threshold || presenter == 0 {
        return;
    }
    let Some(&(walk, name)) = WALK.get() else { return };
    TAKEN_FOR.store(start, Relaxed);
    let stack: Vec<String> = walk(presenter).iter().take(SHOWN).map(|&pc| name(pc as usize)).collect();
    if !stack.is_empty() {
        *LIGHT_STACK.lock().unwrap_or_else(|e| e.into_inner()) = Some((start, into_us / 1000, stack.join(" < ")));
    }
}

/// Starts the sampler ([`sample_loop`]) once, if a walker was given.
fn sampler() {
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| {
        let Some(&(walk, name)) = WALK.get() else { return };
        let spawned =
            std::thread::Builder::new().name("wool-hitch-samples".into()).spawn(move || sample_loop(walk, name));
        if let Err(error) = spawned {
            tracing::warn!(%error, "hitch: the sampler could not start; long frames are said without stacks");
        }
    });
}

/// A stack taken in a frame: the frame's start, how far into it, whose
/// (0: the presenting thread, 1: the submitting one), its frames.
struct Sample {
    start: u64,
    after_ms: u32,
    who: usize,
    frames: Vec<u64>,
}

/// Every [`TICK`]: says the samples of frames that ended long, drops those
/// of frames before the last two, and samples the title's threads while
/// the frame going on is past half the threshold.
fn sample_loop(walk: fn(u32) -> Vec<u64>, name: fn(usize) -> String) {
    let mut samples: Vec<Sample> = Vec::new();
    let (mut current, mut previous) = (0u64, 0u64);
    loop {
        std::thread::sleep(TICK);
        let start = PRESENT_AT.load(Relaxed);
        if start != current {
            previous = current;
            current = start;
        }
        let to_say = std::mem::take(&mut *TO_SAY.lock().unwrap_or_else(|e| e.into_inner()));
        for (frame, frame_start, took_ms) in to_say {
            say(frame, frame_start, took_ms, &samples, name);
        }
        samples.retain(|s| s.start == current || s.start == previous);
        if start == 0 || crate::pipeline::holding_input() {
            continue;
        }
        let into_us = now().saturating_sub(start) / 1000;
        if into_us < threshold_us() / 2 {
            continue;
        }
        let presenter = PRESENTER.load(Relaxed);
        let submitter = SUBMITTER.load(Relaxed);
        for (who, thread) in [presenter, submitter].into_iter().enumerate() {
            if thread == 0 || (who == 1 && thread == presenter) {
                continue;
            }
            if samples.iter().filter(|s| s.start == start && s.who == who).count() >= MOST_SAMPLES {
                continue;
            }
            let frames = walk(thread);
            if !frames.is_empty() {
                samples.push(Sample { start, after_ms: (into_us / 1000) as u32, who, frames });
            }
        }
    }
}

/// One line per thread sampled in the frame of `start`.
fn say(frame: u64, start: u64, took_ms: u64, samples: &[Sample], name: fn(usize) -> String) {
    for (who, role) in ["presents", "last sent lists"].into_iter().enumerate() {
        let stacks: Vec<(u32, Vec<String>)> = samples
            .iter()
            .filter(|s| s.start == start && s.who == who)
            .map(|s| (s.after_ms, s.frames.iter().take(SHOWN_FRAMES).map(|&pc| name(pc as usize)).collect()))
            .collect();
        if stacks.is_empty() {
            continue;
        }
        tracing::info!("hitch: frame {frame} ({took_ms} ms), the title's thread that {role}: {}", summary(&stacks));
    }
}

/// Samples as `(ms into the frame, stack innermost first)`: the places on
/// the stack in the most samples, then the stacks most taken.
fn summary(stacks: &[(u32, Vec<String>)]) -> String {
    let all = stacks.len();
    let first = stacks.iter().map(|s| s.0).min().unwrap_or(0);
    let last = stacks.iter().map(|s| s.0).max().unwrap_or(0);
    let mut places: Vec<(&str, usize)> = Vec::new();
    for (_, stack) in stacks {
        for (i, place) in stack.iter().enumerate() {
            if stack[..i].contains(place) {
                continue;
            }
            match places.iter_mut().find(|p| p.0 == place.as_str()) {
                Some(p) => p.1 += 1,
                None => places.push((place.as_str(), 1)),
            }
        }
    }
    places.sort_by(|a, b| b.1.cmp(&a.1));
    let mut groups: Vec<(&[String], u32, u32, usize)> = Vec::new();
    for (ms, stack) in stacks {
        match groups.iter_mut().find(|g| g.0 == stack.as_slice()) {
            Some(g) => {
                g.1 = g.1.min(*ms);
                g.2 = g.2.max(*ms);
                g.3 += 1;
            }
            None => groups.push((stack.as_slice(), *ms, *ms, 1)),
        }
    }
    groups.sort_by(|a, b| b.3.cmp(&a.3).then(a.1.cmp(&b.1)));
    let places: Vec<String> = places.iter().take(SHOWN_PLACES).map(|(p, n)| format!("{p} {n}")).collect();
    let mut shown: Vec<String> = groups
        .iter()
        .take(SHOWN_STACKS)
        .map(|(stack, from, to, n)| format!("{n} at {from}-{to} ms: {}", stack.join(" < ")))
        .collect();
    if groups.len() > SHOWN_STACKS {
        shown.push(format!("{} other stacks", groups.len() - SHOWN_STACKS));
    }
    format!(
        "{all} samples from {first} to {last} ms into the frame; on the stack in the most samples: {}; the stacks \
         most taken (innermost first): {}",
        places.join(", "),
        shown.join("; ")
    )
}

/// The suspect that took the largest part of a frame of `frame_ms`, if one
/// took 40% of it or more; the layer's own causes are looked at first,
/// since a wait inside the layer also silences the title's threads. With no
/// silence figure (the light mode) the title's own threads are not named.
fn suspect(frame_ms: f64, pipe_ms: f64, memory_ms: f64, inside_ms: f64, silence_ms: Option<f64>) -> &'static str {
    let part = |ms: f64| ms >= 0.4 * frame_ms;
    if part(pipe_ms) {
        "a pipeline wait"
    } else if part(memory_ms) {
        "the layer making memory (heaps, placed textures)"
    } else if part(inside_ms) {
        "a call into the layer (named above)"
    } else if silence_ms.is_some_and(part) {
        "the title's own threads (no call reached the layer)"
    } else if cfg!(feature = "blackbox") && silence_ms.is_none() {
        #[cfg(feature = "blackbox")]
        let light = "none of the layer's own causes took 40% (light mode: silence not measured)";
        #[cfg(not(feature = "blackbox"))]
        let light = "";
        light
    } else {
        "spread (no one cause took 40%)"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unset_is_off_and_each_mode_needs_saying() {
        assert_eq!(parse(None, None), Mode::Off, "unset: no watcher");
        assert_eq!(parse(Some(""), None), Mode::Off);
        assert_eq!(parse(Some(" off "), None), Mode::Off);
        assert_eq!(parse(Some("0"), None), Mode::Off);
        assert_eq!(parse(Some("abc"), None), Mode::Off);
        assert_eq!(parse(Some("150"), None), Mode::Full(150_000));
        assert_eq!(parse(Some("5"), None), Mode::Full(20_000));
        assert_eq!(parse(Some("1e9"), None), Mode::Full(60_000_000));
        // The full mode's value wins over the light one's.
        assert_eq!(parse(Some("150"), Some("50")), Mode::Full(150_000));
        assert_eq!(parse(Some("0"), Some("50")), Mode::Off);
        assert_eq!(parse(None, Some("")), Mode::Off);
        // `WOOL_HITCH_LIGHT_MS` alone: the light mode with the tracer, off without.
        #[cfg(feature = "blackbox")]
        {
            assert_eq!(parse(None, Some("50")), Mode::Light(50_000));
            assert_eq!(parse(Some(" "), Some(" 50 ")), Mode::Light(50_000));
            assert_eq!(parse(None, Some("soon")), Mode::Light(100_000));
            assert_eq!(parse(None, Some("0")), Mode::Off);
            assert_eq!(parse(None, Some(" off ")), Mode::Off);
        }
        #[cfg(not(feature = "blackbox"))]
        assert_eq!(parse(None, Some("50")), Mode::Off);
    }

    #[cfg(feature = "blackbox")]
    #[test]
    fn only_the_full_mode_reads_the_clock_per_draw() {
        assert!(!Mode::Light(100_000).per_draw());
        assert!(!Mode::Off.per_draw());
        assert!(Mode::Full(150_000).per_draw());
        assert_eq!(Mode::Light(100_000).threshold_us(), 100_000);
        assert_eq!(Mode::Off.threshold_us(), 0);
    }

    #[cfg(feature = "blackbox")]
    #[test]
    fn the_light_line_says_it_has_no_silence_figure() {
        assert_eq!(silence_part(None), "silence not measured (light mode: no clock read per draw)");
        assert_eq!(
            silence_part(Some(120.4)),
            "silence 120 ms (the longest stretch with no title thread seen in the layer)"
        );
    }

    #[test]
    fn the_layer_is_named_before_the_silence_it_causes() {
        assert_eq!(suspect(400.0, 300.0, 0.0, 300.0, Some(350.0)), "a pipeline wait");
        assert_eq!(suspect(400.0, 0.0, 200.0, 0.0, Some(350.0)), "the layer making memory (heaps, placed textures)");
        assert_eq!(suspect(400.0, 0.0, 0.0, 380.0, Some(380.0)), "a call into the layer (named above)");
        assert_eq!(suspect(400.0, 10.0, 5.0, 3.0, Some(350.0)), "the title's own threads (no call reached the layer)");
        assert_eq!(suspect(400.0, 100.0, 100.0, 50.0, Some(100.0)), "spread (no one cause took 40%)");
        #[cfg(feature = "blackbox")]
        assert_eq!(
            suspect(400.0, 10.0, 5.0, 3.0, None),
            "none of the layer's own causes took 40% (light mode: silence not measured)"
        );
        assert_eq!(suspect(400.0, 300.0, 0.0, 0.0, None), "a pipeline wait");
    }

    #[test]
    fn the_texture_sums_follow_the_others_without_overlap() {
        assert_eq!(S::ReflexUs as usize + 1, S::MadeBy as usize);
        assert_eq!(S::MadeBy as usize + MAKERS, S::MadeByUs as usize);
        assert_eq!(S::MadeByUs as usize + MAKERS, S::DrainReads as usize);
        assert_eq!(SUM_COUNT, S::MipsMostCopyUs as usize + 1);
    }

    /// Each maker's count is said under its own words (the counter build
    /// FBB5D722 said a slot's as the mip handles' drain's, and back).
    #[test]
    fn each_maker_is_said_under_its_own_words() {
        use crate::texevents::Maker;
        for (i, maker) in Maker::ALL.iter().enumerate() {
            assert_eq!(*maker as usize, i, "Maker::ALL is in the order of the values");
            let mut sums = [0u64; SUM_COUNT];
            sums[S::MadeBy as usize + i] = 7;
            sums[S::MadeByUs as usize + i] = 1_500;
            let said = placement_words(&sums);
            assert!(said.contains(&format!("by {} 7 in 1.5 ms", maker.words())), "{said}");
            for other in Maker::ALL.iter().filter(|m| *m != maker) {
                assert!(said.contains(&format!("by {} 0 in 0.0 ms", other.words())), "{said}");
            }
        }
        assert_eq!(Maker::Slot.words(), "a slot");
        assert_eq!(Maker::MipsDrain.words(), "the drain of mip handles");
    }

    #[cfg(feature = "blackbox")]
    #[test]
    fn the_light_threshold_is_100_ms_unless_said() {
        assert_eq!(light_us(None), 100_000);
        assert_eq!(light_us(Some("50")), 50_000);
        assert_eq!(light_us(Some(" 75 ")), 75_000);
        assert_eq!(light_us(Some("5")), 20_000);
        assert_eq!(light_us(Some("abc")), 100_000);
        assert_eq!(light_us(Some("0")), 100_000);
    }

    #[test]
    fn the_placement_words_name_every_maker_and_the_longest_drain() {
        let mut sums = [0u64; SUM_COUNT];
        for (i, (n, us)) in [(10, 200), (900, 15_800), (3, 50), (40, 700), (5, 120)].into_iter().enumerate() {
            sums[S::MadeBy as usize + i] = n;
            sums[S::MadeByUs as usize + i] = us;
        }
        sums[S::DrainReads as usize] = 850;
        sums[S::DrainReadUs as usize] = 30_500;
        sums[S::DrainWaitUs as usize] = 1_200;
        sums[S::ThreadReads as usize] = 60;
        sums[S::ThreadReadUs as usize] = 2_000;
        sums[S::Drains as usize] = 8;
        sums[S::DrainUs as usize] = 41_000;
        sums[S::DrainLongestUs as usize] = 39_400;
        sums[S::MipsSends as usize] = 6;
        sums[S::MipsOrderUs as usize] = 30;
        sums[S::MipsCopies as usize] = 420;
        sums[S::MipsCopyUs as usize] = 9_100;
        sums[S::MipsExecuteUs as usize] = 1_800;
        sums[S::MipsRemade as usize] = 75;
        sums[S::MipsRemakeUs as usize] = 2_400;
        let said = placement_words(&sums);
        assert!(
            said.starts_with(
            "textures made by the texture thread 10 in 0.2 ms, by the drain of events 900 in 15.8 ms, by a slot 3 in \
             0.1 ms, by the drain of mip handles 40 in 0.7 ms, by the mip handles' maker thread 5 in 0.1 ms; uploads \
             read by the drain 850 in 30.5 ms (waiting 1.2 ms for the texture thread), by the texture thread 60 in \
             2.0 ms; drains 8 in 41.0 ms, the longest 39.4 ms; the mip handles' drains with copies 6: the graphics \
             queue's order 0.0 ms, copies 420 recorded in 9.1 ms (with their barriers; the textures made there \
             apart), the list closed and sent in 1.8 ms, slots made again 75 in 2.4 ms; the drains' parts: "
            ),
            "{said}"
        );
    }

    /// Each part of the drains is said, and what none holds as "other": of
    /// the mip handles' drain apart, and of the whole.
    #[test]
    fn the_drains_parts_add_up_with_the_rest_as_other() {
        use crate::texevents::Maker;
        let mut sums = [0u64; SUM_COUNT];
        sums[S::DrainUs as usize] = 20_000;
        sums[S::DrainTrimUs as usize] = 1_000;
        sums[S::MipsTotalUs as usize] = 12_000;
        sums[S::MadeByUs as usize + Maker::MipsDrain as usize] = 2_000;
        sums[S::MipsCopyUs as usize] = 3_000;
        sums[S::MipsExecuteUs as usize] = 1_000;
        sums[S::MipsShowsUs as usize] = 2_500;
        sums[S::MipsKeepUs as usize] = 1_500;
        sums[S::MipsRemakeUs as usize] = 500;
        sums[S::DrainEventsUs as usize] = 400;
        sums[S::DrainDueUs as usize] = 300;
        sums[S::DrainLingerUs as usize] = 200;
        sums[S::MakerGone as usize] = 3;
        sums[S::MakerAlready as usize] = 4;
        sums[S::MakerDepthMost as usize] = 17;
        sums[S::MakerWaitLongestUs as usize] = 8_200;
        sums[S::MakerNoMemory as usize] = 6;
        sums[S::AheadRetriedMade as usize] = 5;
        sums[S::AheadRetriedNoMemory as usize] = 1;
        let said = drain_parts_words(&sums);
        assert!(said.starts_with(
            "; the drains' parts: the kept store's trim 1.0 ms, the mip handles' drains 12.0 ms (of it the handles told \
             their textures 2.5 ms, keeping the list and retiring 1.5 ms, other 1.5 ms), the events' take and drain \
             0.4 ms, due slots 0.3 ms, lingering slots 0.2 ms, other 6.1 ms; the mip handles' maker thread: changes \
             gone before their turn 3, made first by another 4, the most waiting 17, the longest from opening to made \
             8.2 ms, tries with no card memory 6 (tried again by the one that needed it: made 5, no memory again 1); \
             the events' step: "
        ), "{said}");
    }

    #[test]
    fn the_mip_copies_are_said_by_kind() {
        let mut sums = [0u64; SUM_COUNT];
        sums[S::MipsSends as usize] = 9;
        sums[S::MipsWavesOn as usize] = 9;
        sums[S::MipsTextures as usize] = 3_977;
        sums[S::MipsUploadOps as usize] = 3_900;
        sums[S::MipsUploadCopies as usize] = 20_000;
        sums[S::MipsCardOps as usize] = 600;
        sums[S::MipsCardCopies as usize] = 3_141;
        sums[S::MipsBarrierCalls as usize] = 12;
        sums[S::MipsTransitions as usize] = 8_100;
        sums[S::MipsLookupUs as usize] = 900;
        sums[S::MipsRecordUs as usize] = 24_500;
        sums[S::MipsMostTextures as usize] = 3_800;
        sums[S::MipsMostUploadCopies as usize] = 19_000;
        sums[S::MipsMostCardCopies as usize] = 3_000;
        sums[S::MipsMostCopyUs as usize] = 24_000;
        assert_eq!(
            mips_kinds_words(&sums),
            "; the mip handles' copies by kind (with WOOL_MIPS_SEND_WAVES in 9 of 9 drains): textures 3977, uploads of \
             new levels 3900 with 20000 copies, kept levels copied on the card 600 with 3141 copies; barrier calls 12 \
             (8100 transitions); the textures' lookups 0.9 ms, the copies and barriers recorded in 24.5 ms; the most in \
             one drain (each apart): textures 3800, copies from upload 19000, copies on the card 3000, recorded in 24.0 ms"
        );
        assert!(placement_words(&sums).ends_with(&mips_kinds_words(&sums)));
    }

    /// The events' step's figures, and its parts adding up to the step with
    /// the rest as "other".
    #[test]
    fn the_events_step_is_said_with_its_parts_and_other() {
        let mut sums = [0u64; SUM_COUNT];
        sums[S::DrainEventsUs as usize] = 10_000;
        sums[S::EventsTakes as usize] = 100;
        sums[S::EventsSkipped as usize] = 30;
        sums[S::EventsQueueWaitUs as usize] = 2_500;
        sums[S::EventsQueueWaitLongestUs as usize] = 480;
        sums[S::EventsMirrors as usize] = 900;
        sums[S::EventsMirrorsDistinct as usize] = 300;
        sums[S::EventsUnbinds as usize] = 12;
        sums[S::EventsTakeUs as usize] = 3_000;
        sums[S::EventsUnbindUs as usize] = 200;
        sums[S::EventsListUs as usize] = 100;
        sums[S::EventsMirrorsMade as usize] = 300;
        sums[S::EventsMirrorUs as usize] = 6_000;
        sums[S::EventsRegistryWaitUs as usize] = 1_100;
        assert_eq!(
            events_words(&sums),
            "; the events' step: takes 100, skipped 30 (no lock), locked 70; waiting for the queue's lock 2.5 ms (the \
             longest 0.48 ms); mirrors taken 900 (300 distinct), unbinds 12; the take 3.0 ms, unbinds 0.2 ms, the \
             uploads' list 0.1 ms, slots mirrored 300 in 6.0 ms (waiting for the registry's lock 1.1 ms), other 0.7 ms"
        );
    }

    #[test]
    fn samples_are_summed_by_place_and_by_stack() {
        let s = |ms: u32, stack: &[&str]| (ms, stack.iter().map(|p| p.to_string()).collect::<Vec<_>>());
        let stacks = [
            s(60, &["ntdll+0x10", "title+0x200", "title+0x300"]),
            s(80, &["ntdll+0x10", "title+0x200", "title+0x300"]),
            s(100, &["title+0x250", "title+0x250", "title+0x300"]),
        ];
        assert_eq!(
            summary(&stacks),
            "3 samples from 60 to 100 ms into the frame; on the stack in the most samples: title+0x300 3, \
             ntdll+0x10 2, title+0x200 2, title+0x250 1; the stacks most taken (innermost first): 2 at 60-80 ms: \
             ntdll+0x10 < title+0x200 < title+0x300; 1 at 100-100 ms: title+0x250 < title+0x250 < title+0x300"
        );
    }
}
