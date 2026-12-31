//! Keeps the card awake while the title draws next to nothing.
//!
//! Behind its pause menu, on the black screen between two scenes and while a
//! save loads, the title gives the card a few draws a frame. The driver takes
//! the clocks down within half a second and brings them back 200 to 300 ms
//! after the load does (RTX 4080 SUPER, 2026-12-23: the core from 2,745 to
//! 800 MHz and then to 210, the memory from 11,501 to 5,001 and then to 405).
//! The first four or five frames behind every menu took 40 to 57 ms for it and
//! not 22, the first ones behind a black screen up to 96.
//!
//! NVIDIA's low latency mode has a switch that keeps the card at its highest
//! performance state whatever the load, the "boost" of Reflex, and it does not
//! depend on the mode itself. It is given while the frames are that light
//! ([`crate::reflex::lift`]) and taken back once the world is drawn again,
//! whose own load keeps the clocks up. It costs about 20 W there and nothing
//! in play.
//!
//! The boost holds the memory's clock, and the core's only as far as there is
//! something to do: the menu's 77 draws a frame keep it at 2,000 MHz, a black
//! screen's three let it fall to 780. There the card is given something to do
//! ([`Load`]): one group of threads that counts, on a compute queue of its own.
//! What the title draws next can still have to wait for the count that runs, so
//! a count is short: the card's own clock says how long each one took, and the
//! next is made longer or shorter for it ([`AIM_US`]). A thread of its own
//! (`wool-card-awake`) sends one behind the other for as long as the screen is
//! black, and none once the title draws again or presents nothing for [`FRAME`].
//!
//! Not for ever: whoever leaves the game in its menu has an idle card again
//! after [`MOST`], and nothing counts for longer than [`MOST_DARK`].
//! `WOOL_CARD_AWAKE=0` turns all of it off, `boost` only the counting.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D12::{
    D3D12_COMMAND_LIST_TYPE_COMPUTE, D3D12_COMMAND_QUEUE_DESC, D3D12_COMPUTE_PIPELINE_STATE_DESC,
    D3D12_FENCE_FLAG_NONE, D3D12_HEAP_FLAG_NONE, D3D12_HEAP_PROPERTIES, D3D12_HEAP_TYPE, D3D12_HEAP_TYPE_DEFAULT,
    D3D12_HEAP_TYPE_READBACK, D3D12_HEAP_TYPE_UPLOAD, D3D12_QUERY_HEAP_DESC, D3D12_QUERY_HEAP_TYPE_TIMESTAMP,
    D3D12_QUERY_TYPE_TIMESTAMP, D3D12_RESOURCE_BARRIER, D3D12_RESOURCE_BARRIER_TYPE_UAV, D3D12_RESOURCE_DESC,
    D3D12_RESOURCE_DIMENSION_BUFFER, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS, D3D12_RESOURCE_FLAG_NONE,
    D3D12_RESOURCE_FLAGS, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_GENERIC_READ,
    D3D12_RESOURCE_STATE_UNORDERED_ACCESS, D3D12_RESOURCE_STATES, D3D12_ROOT_PARAMETER_TYPE_CBV,
    D3D12_ROOT_PARAMETER_TYPE_UAV, D3D12_SHADER_BYTECODE, D3D12_TEXTURE_LAYOUT_ROW_MAJOR, ID3D12CommandAllocator,
    ID3D12CommandList, ID3D12CommandQueue, ID3D12Device, ID3D12Fence, ID3D12GraphicsCommandList, ID3D12PipelineState,
    ID3D12QueryHeap, ID3D12Resource, ID3D12RootSignature,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC;
use windows::core::Interface;

/// A frame of fewer draws is a light one: the title's menus have 3 to 80, its
/// world thousands.
const LIGHT: u64 = 500;
/// So many light frames in a row begin a light stretch, and so many dark ones a
/// black screen. A single one is the frame without a picture between two shots
/// of a cutscene, and the clocks only fall some tenths of a second into it.
const BEGINS: u32 = 4;
/// The frames have to be heavy for this long before the card is let go.
const ENDS: Duration = Duration::from_millis(1500);
/// How long one stretch keeps the card awake at most.
const MOST: Duration = Duration::from_secs(180);
/// A frame of fewer draws leaves the card nothing to do: a black screen has 3
/// to 11, a loading screen not many more.
const DARK: u64 = 30;
/// How long one stretch is given something to do at most.
const MOST_DARK: Duration = Duration::from_secs(60);
/// How long a dark frame is counted behind if no other is presented.
const FRAME: Duration = Duration::from_millis(250);

/// The microseconds a count is to take, and so about the most that the title's
/// next draws wait for one.
const AIM_US: u64 = 1_300;
/// How often [`COUNTS`] goes round the first time and at most after a pause,
/// when the card's clocks may have fallen; at the least; and at the most.
const FIRST_ROUNDS: u32 = 16_000;
const LEAST_ROUNDS: u32 = 2_000;
const MOST_ROUNDS: u32 = 125_000;
/// So many counts at most behind each frame until the world was drawn once: the
/// card has a start's own work then.
const STARTING: u32 = 2;

struct Watch {
    /// The light frames in a row.
    light: u32,
    /// The dark ones in a row.
    dark: u32,
    /// Whether the world was drawn yet.
    world: bool,
    /// When the light stretch began, and the heavy one after it.
    since: Option<Instant>,
    heavy: Option<Instant>,
    awake: bool,
}

impl Watch {
    const fn new() -> Self {
        Self { light: 0, dark: 0, world: false, since: None, heavy: None, awake: false }
    }

    /// A frame of `draws` was presented at `now`: whether the card is to be
    /// kept awake from here on.
    fn frame(&mut self, draws: u64, now: Instant) -> bool {
        self.dark = if draws < DARK { self.dark.saturating_add(1) } else { 0 };
        if draws < LIGHT {
            self.heavy = None;
            self.light = self.light.saturating_add(1);
            let since = *self.since.get_or_insert(now);
            self.awake = (self.awake || self.light >= BEGINS) && now.duration_since(since) < MOST;
        } else {
            (self.light, self.world) = (0, true);
            if now.duration_since(*self.heavy.get_or_insert(now)) >= ENDS {
                (self.awake, self.since) = (false, None);
            }
        }
        self.awake
    }

    /// Whether the last frames, the one presented at `now` among them, leave an
    /// awake card with nothing to do.
    fn dark(&self, now: Instant) -> bool {
        self.awake && self.dark >= BEGINS && self.since.is_some_and(|since| now.duration_since(since) < MOST_DARK)
    }
}

/// How often to go round next, where `rounds` took `took_us`: fewer at once, and
/// at most twice as many.
fn fitted(rounds: u32, took_us: u64) -> u32 {
    let most = rounds.saturating_mul(2).clamp(LEAST_ROUNDS, MOST_ROUNDS);
    (u64::from(rounds) * AIM_US / took_us.max(1)).clamp(u64::from(LEAST_ROUNDS), u64::from(most)) as u32
}

/// One group that only counts. Its sum goes to a buffer nobody reads, so that
/// no compiler leaves it out.
const COUNTS: &str = r"
cbuffer Params : register(b0) { uint rounds; };
RWByteAddressBuffer sums : register(u0);
[numthreads(64, 1, 1)]
void main(uint3 at : SV_DispatchThreadID) {
    uint x = at.x;
    [loop] for (uint i = 0; i < rounds; i++) x = x * 1664525u + 1013904223u;
    sums.Store(at.x * 4, x);
}
";

/// Something to do for a card that would fall asleep: [`COUNTS`] between two
/// marks of the card's clock, recorded once and sent again and again.
struct Load {
    queue: ID3D12CommandQueue,
    list: ID3D12CommandList,
    fence: ID3D12Fence,
    sent: u64,
    rounds: u32,
    /// Where the list reads how often to go round, and where it leaves its two
    /// marks: `_kept`'s second and third buffer, mapped as long as they live.
    asked: *mut u32,
    marked: *const [u64; 2],
    /// The clock's ticks in a microsecond.
    ticks: f64,
    /// What the list needs as long as it is sent.
    _kept: (ID3D12CommandAllocator, ID3D12RootSignature, ID3D12PipelineState, [ID3D12Resource; 3], ID3D12QueryHeap),
}

impl Load {
    fn new(device: &ID3D12Device) -> windows::core::Result<Self> {
        let code = crate::host::compile(COUNTS, windows::core::s!("main"), windows::core::s!("cs_5_0"))?;
        let root = crate::host::root_signature_from_params(
            device,
            &[
                crate::host::root_param_descriptor(D3D12_ROOT_PARAMETER_TYPE_CBV, 0),
                crate::host::root_param_descriptor(D3D12_ROOT_PARAMETER_TYPE_UAV, 0),
            ],
        )?;
        let buffer = |heap: D3D12_HEAP_TYPE,
                      flags: D3D12_RESOURCE_FLAGS,
                      state: D3D12_RESOURCE_STATES|
         -> windows::core::Result<ID3D12Resource> {
            let mut made: Option<ID3D12Resource> = None;
            // SAFETY: plain creation from descriptions that live through the call.
            unsafe {
                device.CreateCommittedResource(
                    &D3D12_HEAP_PROPERTIES { Type: heap, ..Default::default() },
                    D3D12_HEAP_FLAG_NONE,
                    &D3D12_RESOURCE_DESC {
                        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
                        Width: 256,
                        Height: 1,
                        DepthOrArraySize: 1,
                        MipLevels: 1,
                        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
                        Flags: flags,
                        ..Default::default()
                    },
                    state,
                    None,
                    &mut made,
                )?;
            }
            made.ok_or_else(windows::core::Error::empty)
        };
        let sums = buffer(
            D3D12_HEAP_TYPE_DEFAULT,
            D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
            D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
        )?;
        let asks = buffer(D3D12_HEAP_TYPE_UPLOAD, D3D12_RESOURCE_FLAG_NONE, D3D12_RESOURCE_STATE_GENERIC_READ)?;
        let marks = buffer(D3D12_HEAP_TYPE_READBACK, D3D12_RESOURCE_FLAG_NONE, D3D12_RESOURCE_STATE_COPY_DEST)?;
        // SAFETY: plain creation; the descriptions borrow what is alive here, and
        // the list's program, signature, buffers and clock are kept beside it.
        unsafe {
            let (mut asked, mut marked) = (std::ptr::null_mut(), std::ptr::null_mut());
            asks.Map(0, None, Some(&mut asked))?;
            marks.Map(0, None, Some(&mut marked))?;
            let pso: ID3D12PipelineState = device.CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                pRootSignature: std::mem::transmute_copy(&root),
                CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
                ..Default::default()
            })?;
            let mut clock: Option<ID3D12QueryHeap> = None;
            device.CreateQueryHeap(
                &D3D12_QUERY_HEAP_DESC { Type: D3D12_QUERY_HEAP_TYPE_TIMESTAMP, Count: 2, NodeMask: 0 },
                &mut clock,
            )?;
            let clock = clock.ok_or_else(windows::core::Error::empty)?;
            let kind = D3D12_COMMAND_LIST_TYPE_COMPUTE;
            let queue: ID3D12CommandQueue =
                device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: kind, ..Default::default() })?;
            let ticks = queue.GetTimestampFrequency()?.max(1) as f64 / 1e6;
            let allocator: ID3D12CommandAllocator = device.CreateCommandAllocator(kind)?;
            let list: ID3D12GraphicsCommandList = device.CreateCommandList(0, kind, &allocator, &pso)?;
            list.SetComputeRootSignature(&root);
            list.SetComputeRootConstantBufferView(0, asks.GetGPUVirtualAddress());
            list.SetComputeRootUnorderedAccessView(1, sums.GetGPUVirtualAddress());
            list.EndQuery(&clock, D3D12_QUERY_TYPE_TIMESTAMP, 0);
            list.Dispatch(1, 1, 1);
            // The second mark is made once the count is over, not once it is sent.
            list.ResourceBarrier(&[D3D12_RESOURCE_BARRIER {
                Type: D3D12_RESOURCE_BARRIER_TYPE_UAV,
                ..Default::default()
            }]);
            list.EndQuery(&clock, D3D12_QUERY_TYPE_TIMESTAMP, 1);
            list.ResolveQueryData(&clock, D3D12_QUERY_TYPE_TIMESTAMP, 0, 2, &marks, 0);
            list.Close()?;
            Ok(Self {
                queue,
                list: list.cast()?,
                fence: device.CreateFence(0, D3D12_FENCE_FLAG_NONE)?,
                sent: 0,
                rounds: FIRST_ROUNDS,
                asked: asked.cast(),
                marked: marked.cast_const().cast(),
                ticks,
                _kept: (allocator, root, pso, [sums, asks, marks], clock),
            })
        }
    }

    /// Sends it, waits until it has run and fits the next one's length to it: the
    /// microseconds it took. `None` once the device is gone.
    fn run(&mut self) -> windows::core::Result<Option<u64>> {
        self.sent += 1;
        // SAFETY: a closed list whose last run is over, since each one is waited for
        // here, and with it the card's use of both mapped buffers; objects that live
        // as long as `self`. Without an event the call returns at the fence's value.
        unsafe {
            self.asked.write_volatile(self.rounds);
            self.queue.ExecuteCommandLists(&[Some(self.list.clone())]);
            self.queue.Signal(&self.fence, self.sent)?;
            self.fence.SetEventOnCompletion(self.sent, Default::default())?;
            if self.fence.GetCompletedValue() == u64::MAX {
                return Ok(None);
            }
            let [began, ended] = self.marked.read_volatile();
            let took = (ended.saturating_sub(began) as f64 / self.ticks) as u64;
            if took > 0 {
                self.rounds = fitted(self.rounds, took);
            }
            Ok(Some(took))
        }
    }
}

/// What the last dark frame wants counted.
#[derive(Clone, Copy)]
struct Wish {
    until: Instant,
    /// The draws there were at its present.
    drawn: u64,
    /// So many counts are left to it.
    counts: u32,
}

impl Wish {
    /// Whether there is still nothing else for the card, with `drawn` draws at `now`.
    fn holds(&self, now: Instant, drawn: u64) -> bool {
        self.counts > 0 && now < self.until && drawn < self.drawn + DARK
    }
}

/// Where the presents leave their wish for the thread that counts.
#[derive(Default)]
struct Wishes {
    wish: Mutex<Option<Wish>>,
    more: Condvar,
}

impl Wishes {
    fn lock(&self) -> MutexGuard<'_, Option<Wish>> {
        self.wish.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn leave(&self, wish: Option<Wish>) {
        *self.lock() = wish;
        if wish.is_some() {
            self.more.notify_one();
        }
    }

    /// Waits for a wish that holds and takes one count of it.
    fn take(&self, drawn: impl Fn() -> u64) {
        let mut wish = self.lock();
        loop {
            if let Some(w) = wish.as_mut().filter(|w| w.holds(Instant::now(), drawn())) {
                w.counts -= 1;
                return;
            }
            *wish = None;
            wish = self.more.wait(wish).unwrap_or_else(PoisonError::into_inner);
        }
    }
}

/// The counts behind the present black screen, their microseconds together and
/// the longest one's.
static SENT: AtomicU64 = AtomicU64::new(0);
static TOOK_US: AtomicU64 = AtomicU64::new(0);
static LONGEST_US: AtomicU64 = AtomicU64::new(0);

/// Counts for as long as there are wishes. Ends where the device is gone.
fn counting(wishes: &Wishes) -> windows::core::Result<()> {
    let Some(host) = crate::host::host() else { return Ok(()) };
    let mut load = Load::new(&host.device)?;
    loop {
        let waits = Instant::now();
        wishes.take(crate::draw::drawn);
        if waits.elapsed() > FRAME {
            load.rounds = load.rounds.min(FIRST_ROUNDS);
        }
        let Some(took) = load.run()? else { return Ok(()) };
        SENT.fetch_add(1, Relaxed);
        TOOK_US.fetch_add(took, Relaxed);
        LONGEST_US.fetch_max(took, Relaxed);
    }
}

/// The wishes of the thread that counts, which the first black screen starts.
/// Where nothing can be made or sent it says so and nothing is tried again.
fn wishes() -> Option<&'static Wishes> {
    static WISHES: OnceLock<Option<&'static Wishes>> = OnceLock::new();
    *WISHES.get_or_init(|| {
        let wishes: &'static Wishes = Box::leak(Box::<Wishes>::default());
        std::thread::Builder::new()
            .name("wool-card-awake".into())
            .spawn(move || {
                if let Err(e) = counting(wishes) {
                    tracing::warn!(error = %e, "the card is given nothing more to do on black screens");
                }
            })
            .inspect_err(|e| tracing::warn!(error = %e, "the card is given nothing to do on black screens"))
            .ok()?;
        Some(wishes)
    })
}

/// `WOOL_CARD_AWAKE`: whether the driver's boost is asked for, and whether the
/// card is given something to do. Both by default.
fn parts() -> (bool, bool) {
    static PARTS: OnceLock<(bool, bool)> = OnceLock::new();
    *PARTS.get_or_init(|| {
        let (boost, load) = parse(&std::env::var("WOOL_CARD_AWAKE").unwrap_or_default());
        tracing::info!(boost, load, "the card stays awake behind menus and black screens (WOOL_CARD_AWAKE)");
        (boost, load)
    })
}

fn parse(value: &str) -> (bool, bool) {
    match value.trim() {
        "0" | "off" | "false" | "no" => (false, false),
        "boost" => (true, false),
        "load" => (false, true),
        _ => (true, true),
    }
}

/// At every present: how many draws its frame had.
pub(crate) fn frame(draws: u64) {
    static WATCH: Mutex<Watch> = Mutex::new(Watch::new());
    static COUNTING: AtomicBool = AtomicBool::new(false);
    let (boost, load) = parts();
    if !boost && !load {
        return;
    }
    let now = Instant::now();
    let (awake, dark, world) = {
        let mut watch = WATCH.lock().unwrap_or_else(PoisonError::into_inner);
        (watch.frame(draws, now), watch.dark(now), watch.world)
    };
    if boost {
        crate::reflex::lift(awake);
    }
    if !load || !(COUNTING.swap(dark, Relaxed) || dark) {
        return;
    }
    if !dark {
        tracing::info!(
            counts = SENT.swap(0, Relaxed),
            ms = TOOK_US.swap(0, Relaxed) as f64 / 1e3,
            longest_ms = LONGEST_US.swap(0, Relaxed) as f64 / 1e3,
            "the card was given something to do behind a black screen"
        );
    }
    let Some(wishes) = wishes() else { return };
    wishes.leave(dark.then(|| Wish {
        until: now + FRAME,
        drawn: crate::draw::drawn(),
        counts: if world { u32::MAX } else { STARTING },
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Frames of `draws` for `ms` at 60 a second: what the last one says.
    fn play(w: &mut Watch, at: &mut Instant, draws: u64, ms: u64) -> bool {
        let end = *at + Duration::from_millis(ms);
        let mut awake = w.awake;
        while *at < end {
            awake = w.frame(draws, *at);
            *at += Duration::from_micros(16_667);
        }
        awake
    }

    #[test]
    fn a_menu_keeps_the_card_awake_and_the_world_lets_it_go() {
        let (mut w, mut at) = (Watch::new(), Instant::now());
        assert!(!play(&mut w, &mut at, 6000, 5000));
        assert!(play(&mut w, &mut at, 77, 100), "before the clocks have fallen");
        assert!(play(&mut w, &mut at, 77, 20_000));
        assert!(play(&mut w, &mut at, 6000, 1000), "still while the clocks come back");
        assert!(!play(&mut w, &mut at, 6000, 1000));
        // The next one begins anew.
        assert!(play(&mut w, &mut at, 3, 2100));
    }

    #[test]
    fn one_empty_frame_between_two_shots_changes_nothing() {
        let (mut w, mut at) = (Watch::new(), Instant::now());
        for _ in 0..20 {
            assert!(!play(&mut w, &mut at, 9000, 700));
            assert!(!play(&mut w, &mut at, 0, 17));
        }
    }

    #[test]
    fn a_game_left_in_its_menu_gets_an_idle_card_and_the_next_menu_an_awake_one() {
        let (mut w, mut at) = (Watch::new(), Instant::now());
        assert!(play(&mut w, &mut at, 77, 179_000));
        assert!(!play(&mut w, &mut at, 77, 2000));
        assert!(!play(&mut w, &mut at, 77, 600_000));
        assert!(!play(&mut w, &mut at, 6000, 3000));
        assert!(play(&mut w, &mut at, 77, 1000));
    }

    #[test]
    fn only_a_black_screen_is_given_something_to_do_and_not_for_ever() {
        let (mut w, mut at) = (Watch::new(), Instant::now());
        play(&mut w, &mut at, 6000, 1000);
        assert!(!w.dark(at));
        play(&mut w, &mut at, 77, 1000);
        assert!(!w.dark(at), "the menu has its own work");
        play(&mut w, &mut at, 3, 2000);
        assert!(w.dark(at));
        play(&mut w, &mut at, 3, 60_000);
        assert!(!w.dark(at) && w.awake);
    }

    #[test]
    fn an_empty_frame_behind_a_menu_is_no_black_screen() {
        let (mut w, mut at) = (Watch::new(), Instant::now());
        play(&mut w, &mut at, 77, 500);
        assert!(w.awake);
        for _ in 1..BEGINS {
            w.frame(3, at);
            assert!(!w.dark(at));
        }
        w.frame(3, at);
        assert!(w.dark(at));
        w.frame(77, at);
        assert!(!w.dark(at), "the menu is back");
    }

    #[test]
    fn nothing_is_counted_once_the_title_draws_or_presents_no_more() {
        let now = Instant::now();
        let wish = Wish { until: now + FRAME, drawn: 100, counts: 2 };
        assert!(wish.holds(now, 100));
        assert!(wish.holds(now, 100 + DARK - 1), "a black screen has some draws");
        assert!(!wish.holds(now, 100 + DARK));
        assert!(!wish.holds(now + FRAME, 100));
        assert!(!Wish { counts: 0, ..wish }.holds(now, 100));
    }

    #[test]
    fn a_wish_gives_as_many_counts_as_it_has_and_the_next_one_more() {
        let wishes = Wishes::default();
        let wish = Wish { until: Instant::now() + Duration::from_secs(600), drawn: 0, counts: 2 };
        wishes.leave(Some(wish));
        wishes.take(|| 0);
        wishes.take(|| 0);
        assert!(wishes.lock().is_some_and(|w| w.counts == 0));
        std::thread::scope(|s| {
            let third = s.spawn(|| wishes.take(|| 0));
            // It gives the empty wish up and waits.
            while wishes.lock().is_some() {
                std::thread::yield_now();
            }
            assert!(!third.is_finished());
            wishes.leave(Some(wish));
            third.join().unwrap();
        });
        assert!(wishes.lock().is_some_and(|w| w.counts == 1));
    }

    #[test]
    fn a_count_is_fitted_to_the_time_the_last_one_took() {
        assert_eq!(fitted(16_000, AIM_US), 16_000);
        assert_eq!(fitted(16_000, 2 * AIM_US), 8_000);
        assert_eq!(fitted(16_000, 50_000), LEAST_ROUNDS, "shorter at once");
        assert_eq!(fitted(16_000, 200), 32_000, "longer by twice at most");
        assert_eq!(fitted(16_000, 0), 32_000);
        assert_eq!(fitted(100_000, 100), MOST_ROUNDS);
        assert_eq!(fitted(0, 1), LEAST_ROUNDS);
    }

    #[test]
    fn each_part_can_be_had_alone() {
        for (value, parts) in [("", (true, true)), ("1", (true, true)), ("0", (false, false)), (" boost ", (true, false)), ("load", (false, true))] {
            assert_eq!(parse(value), parts, "{value}");
        }
    }

    /// Counts on the PC's own card for 3 s and prints how long the counts took. None
    /// is held to [`AIM_US`]: another program can have the card meanwhile.
    #[test]
    #[ignore = "requires a hardware D3D12 adapter"]
    fn a_count_ends_and_is_sent_again() {
        use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_12_0;
        use windows::Win32::Graphics::Direct3D12::D3D12CreateDevice;
        let mut device: Option<ID3D12Device> = None;
        // SAFETY: the default adapter and an out pointer of ours.
        unsafe { D3D12CreateDevice(None, D3D_FEATURE_LEVEL_12_0, &mut device) }.unwrap();
        let mut load = Load::new(&device.unwrap()).unwrap();
        let (began, mut took) = (Instant::now(), Vec::new());
        while began.elapsed() < Duration::from_secs(3) {
            took.push(load.run().unwrap().expect("the device is there"));
        }
        let first: Vec<u64> = took.iter().copied().take(5).collect();
        println!("{} counts in 3 s, {} rounds at the end; the first ones took {first:?} us", took.len(), load.rounds);
        took.sort_unstable();
        println!("half of them took {} us at most, the longest {}", took[took.len() / 2], took[took.len() - 1]);
        assert!(took.len() > 20);
    }
}
