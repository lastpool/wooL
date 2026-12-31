//! The performance panel, in a corner of the output: the title's frame rate and frame time over
//! the last second (with the rate frame generation presents at, while it runs, in brackets after
//! the title's) and a graph of the last frames' times, the same pair for the slowest hundredth and
//! thousandth of the last minute's frames and for its longest frame, how busy the card is and what
//! a frame copies, the processor's use, the process's and the card's memory, and the host
//! pipelines made and being made. F2 (`wool_hle`'s gameinput) goes through its sizes: the rate
//! alone (its figure and "FPS", no glass, painted by [`super::painted`]), small (one line painted
//! there too: the rate, the frame time and the 1 % low), medium (the card with its rings) and
//! off. Shown from the start with `WOOL_PERF_OVERLAY` (`fps`, `mini`, or `1` or `medium`). The settings menu, in the middle, shows
//! beside it.
//!
//! Hidden, a present reads one atomic here (and, at most every 50 ms, F2: [`poll_key`]). Shown, each of the title's frames at the host's present
//! notes its time ([`frame`]), and four times a second the panel is made anew from counts kept
//! elsewhere: atomics, the frame line's per-second figures ([`second`]) and the system's memory
//! queries; no lock of the submission path is taken.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

/// The panel's size: off, the rate alone, small or medium.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Size {
    Off = 0,
    Fps = 1,
    Small = 2,
    Medium = 3,
}

/// How many sizes F2 goes through.
const SIZES: u32 = 4;

impl Size {
    pub fn of(n: u32) -> Size {
        match n % SIZES {
            1 => Size::Fps,
            2 => Size::Small,
            3 => Size::Medium,
            _ => Size::Off,
        }
    }

    /// Whether `painted`'s record keeps the frames (the rate alone and the small panel).
    pub(super) fn painted(self) -> bool {
        matches!(self, Size::Fps | Size::Small)
    }
}

/// Presses of F2 so far (the size is this modulo [`SIZES`], [`Size::of`]), with the environment's start
/// size; [`UNREAD`] until the environment was read.
static TOGGLES: AtomicU32 = AtomicU32::new(UNREAD);
const UNREAD: u32 = u32::MAX;

/// [`TOGGLES`], read from the environment the first time.
fn toggles() -> u32 {
    let t = TOGGLES.load(Ordering::Acquire);
    if t != UNREAD {
        return t;
    }
    let start = match std::env::var("WOOL_PERF_OVERLAY").unwrap_or_default().trim().to_ascii_lowercase().as_str() {
        "" | "0" | "off" => Size::Off,
        "fps" => Size::Fps,
        "mini" | "small" => Size::Small,
        _ => Size::Medium,
    };
    let _ = TOGGLES.compare_exchange(UNREAD, start as u32, Ordering::AcqRel, Ordering::Acquire);
    TOGGLES.load(Ordering::Acquire)
}

/// The panel's size now.
pub fn size() -> Size {
    Size::of(toggles())
}

/// Whether F2 is held, as last seen.
static HELD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// F2 seen held or not (by the title's input or by [`poll_key`]): a press shows the next size.
pub fn key(held: bool) {
    if HELD.swap(held, Ordering::AcqRel) != held && held {
        toggle();
    }
}

/// F2 read while the game's window has the focus, at most every [`POLL_EVERY_MS`]: the title does not
/// poll its input at every moment (at the start, while it loads), and a press then was lost. (A
/// press is held for longer than that, and the queries are system calls: not made at each present.)
fn poll_key() {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    static LAST: AtomicU64 = AtomicU64::new(0);
    let now = START.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64 + 1;
    let last = LAST.load(Ordering::Relaxed);
    if last != 0 && now - last < POLL_EVERY_MS {
        return;
    }
    LAST.store(now, Ordering::Relaxed);
    use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    let mut pid = 0u32;
    // SAFETY: plain queries of the foreground window and the key's state.
    let ours = unsafe {
        let window = GetForegroundWindow();
        !window.is_invalid() && GetWindowThreadProcessId(window, Some(&mut pid)) != 0 && pid == std::process::id()
    };
    if ours {
        // SAFETY: as above.
        key(unsafe { GetAsyncKeyState(0x71) } as u16 & 0x8000 != 0);
        // F9, for the same moments (`crate::reports`).
        // SAFETY: as above.
        crate::reports::key(unsafe { GetAsyncKeyState(0x78) } as u16 & 0x8000 != 0);
    }
}

/// The time between two readings of F2 by [`poll_key`].
const POLL_EVERY_MS: u64 = 50;

/// The next size: the rate alone, small, medium, off, and the rate again.
pub fn toggle() {
    toggles();
    // Under the sampler's lock, so that a panel being made as it is hidden
    // is not shown after.
    let _sampler = sampler::lock();
    let now = Size::of(TOGGLES.fetch_add(1, Ordering::AcqRel).wrapping_add(1));
    if now == Size::Off {
        super::hide_corner();
    }
    super::painted::sized(now);
}

/// Shows the panel at `size` from now on (the settings menu): as F2 would after enough presses.
pub fn set_size(size: Size) {
    let t = toggles();
    let _sampler = sampler::lock();
    let ahead = (size as u32 + SIZES - t % SIZES) % SIZES;
    if ahead == 0 {
        return;
    }
    TOGGLES.store(t + ahead, Ordering::Release);
    if size == Size::Off {
        super::hide_corner();
    }
    super::painted::sized(size);
}

/// Runs `show` while the panel is medium, under the sampler's lock (which a change of size
/// takes): the medium panel's painting thread shows its picture through this.
pub(super) fn while_medium(show: impl FnOnce()) {
    let _sampler = sampler::lock();
    if size() == Size::Medium {
        show();
    }
}

/// Sessions of the panel so far: one more each time it shows after being off, so that its history
/// starts anew then but not from size to size.
fn session(t: u32) -> u32 {
    // Each round of the presses is one session; the start size counts as the first round's.
    t / SIZES
}

/// Frame generation now: frames shown for each of the title's (0: off), its name, whether it is
/// AMD's (one added to each), and whether the presents counted here ([`presented`]) are the
/// title's alone (Intel's swap chain shows the generated ones by itself).
pub(super) fn generation() -> (u32, &'static str, bool, bool) {
    if let Some((_, shown)) = crate::xefg::status() {
        return if shown > 1 { (shown, "XeSS", false, true) } else { (0, "", false, true) };
    }
    match crate::dlssfg::running() {
        Some(g) => (crate::dlssfg::generated_each() + 1, g.name(), matches!(g, crate::dlssfg::Generator::Fsr), false),
        None => (0, "", false, false),
    }
}

/// Swap chain presents so far, on either path (the title's frames, and
/// frame generation's own with them).
static PRESENTS: AtomicU64 = AtomicU64::new(0);

/// A swap chain present was made.
pub(crate) fn presented() {
    PRESENTS.fetch_add(1, Ordering::Relaxed);
}

/// Frames shown by a present beyond the one it was given: those Streamline's
/// frame generation adds to it.
pub(crate) fn presented_more(n: u64) {
    PRESENTS.fetch_add(n, Ordering::Relaxed);
}

/// The frame line's figures of its last second, as f32 bits (NaN before
/// the first): the card's busy share in percent (NaN too while it is not
/// known), and the megabytes of title memory a frame copied.
static BUSY: AtomicU32 = AtomicU32::new(u32::MAX);
static COPIED: AtomicU32 = AtomicU32::new(u32::MAX);
/// The draws a frame of that second, whole (0 before the first).
static DRAWS: AtomicU32 = AtomicU32::new(0);

/// The frame line's figures of the second just counted (`host`'s meter).
/// Starts the advisor's worker the first time.
pub(crate) fn second(busy_percent: f64, copied_mb: f64, draws: f64) {
    super::advisor::start();
    DRAWS.store(draws as u32, Ordering::Relaxed);
    BUSY.store(
        (busy_percent as f32).to_bits(),
        Ordering::Relaxed,
    );
    COPIED.store((copied_mb as f32).to_bits(), Ordering::Relaxed);
}

/// The card's busy share of the last second, in percent; `None` while not known.
pub(crate) fn busy() -> Option<f32> {
    let busy = f32::from_bits(BUSY.load(Ordering::Relaxed));
    (!busy.is_nan()).then_some(busy)
}

/// The draws a frame of the last second counted: thousands in the world,
/// under a hundred in a menu or on a loading screen.
pub fn draws() -> u32 {
    DRAWS.load(Ordering::Relaxed)
}

pub(crate) use sampler::frame;

/// Frame times (ms) for the 1% low, 0.1% low, and longest frame. Both F2
/// panels use the mean duration of the slowest fraction of title frames.
pub(super) fn frame_lows(times: impl ExactSizeIterator<Item = f32>) -> Option<[f32; 3]> {
    let count = times.len();
    if count < 100 {
        return None;
    }
    let mut samples: Vec<_> = times.collect();
    let one = count.div_ceil(100);
    let tenth = count.div_ceil(1000);
    let descending = |a: &f32, b: &f32| b.total_cmp(a);
    samples.select_nth_unstable_by(one - 1, descending);
    let tail = &mut samples[..one];
    tail.sort_unstable_by(descending);
    Some([tail.iter().sum::<f32>() / one as f32, tail[..tenth].iter().sum::<f32>() / tenth as f32, tail[0]])
}

#[cfg(test)]
#[test]
fn frame_lows_match_the_sorted_tail_across_cutoffs_and_ties() {
    for n in [0usize, 99, 100, 101, 200, 999, 1000, 1001, 3600] {
        let mut times: Vec<_> = (0..n).map(|i| (i * 37 % 53 + 5) as f32).collect();
        let got = frame_lows(times.iter().copied());
        if n < 100 {
            assert_eq!(got, None);
            continue;
        }
        times.sort_by(|a, b| b.total_cmp(a));
        let mean = |k: usize| times[..k].iter().sum::<f32>() / k as f32;
        assert_eq!(got, Some([mean(n.div_ceil(100)), mean(n.div_ceil(1000)), times[0]]));
    }
}

mod sampler {
    use std::collections::VecDeque;
    use std::sync::{Mutex, MutexGuard};
    use std::time::{Duration, Instant};

    use super::super::painted::{Medium, Vram};
    use super::{BUSY, COPIED, Ordering, PRESENTS, Size, TOGGLES, session, toggles};

    /// The frames the graph is of.
    const GRAPHED: usize = 120;
    /// How often the panel is made anew.
    const REFRESH: Duration = Duration::from_millis(250);
    /// The frames the rate and the time are of: the last second's.
    const RATE_OVER_MS: f32 = 1000.0;
    /// The frames the lows and the longest frame are of: the last minute's.
    const LOWS_OVER_MS: f32 = 60_000.0;
    /// The samples of the presents' count the presented rate is over (the
    /// last second's, at [`REFRESH`]).
    const PRESENT_SAMPLES: usize = 5;

    /// What the panel is made from, kept while it shows.
    pub(super) struct Sampler {
        /// The [`session`] it was started in: shown again, it starts anew.
        session: u32,
        last: Instant,
        /// The last frames' times, milliseconds, oldest first.
        times: VecDeque<f32>,
        /// The times of the last [`LOWS_OVER_MS`] of frames, oldest first,
        /// and their sum.
        minute: VecDeque<f32>,
        minute_ms: f32,
        refreshed: Option<Instant>,
        /// The presents' count at the last refreshes, oldest first.
        presents: VecDeque<(Instant, u64)>,
        /// The process's processor time (100 ns units) at the last refresh, and when.
        cpu: Option<(Instant, u64)>,
    }

    static SAMPLER: Mutex<Option<Sampler>> = Mutex::new(None);

    pub(super) fn lock() -> MutexGuard<'static, Option<Sampler>> {
        SAMPLER.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// One of the title's frames reached the host's present (on either
    /// path).
    pub(crate) fn frame() {
        super::super::advisor::frame();
        crate::reports::picture();
        super::poll_key();
        crate::fgstill::frame(PRESENTS.load(Ordering::Relaxed));
        let size = Size::of(toggles());
        if size == Size::Off {
            return;
        }
        if size.painted() {
            // (The rate alone and the small panel are painted: their record is `painted`'s.)
            super::super::painted::frame(PRESENTS.load(Ordering::Relaxed));
            return;
        }
        let mut held = lock();
        let t = TOGGLES.load(Ordering::Acquire);
        if Size::of(t) != Size::Medium {
            return;
        }
        let now = Instant::now();
        if held.as_ref().is_none_or(|s| s.session != session(t)) {
            *held = Some(Sampler {
                session: session(t),
                last: now,
                times: VecDeque::with_capacity(GRAPHED + 1),
                minute: VecDeque::new(),
                minute_ms: 0.0,
                refreshed: None,
                presents: VecDeque::with_capacity(PRESENT_SAMPLES + 1),
                cpu: None,
            });
        }
        let s = held.as_mut().expect("made above");
        if s.refreshed.is_some() {
            let ms = now.duration_since(s.last).as_secs_f32() * 1000.0;
            s.times.push_back(ms);
            while s.times.len() > GRAPHED {
                s.times.pop_front();
            }
            s.minute.push_back(ms);
            s.minute_ms += ms;
            while s.minute.len() > 1 && s.minute_ms - s.minute[0] >= LOWS_OVER_MS {
                s.minute_ms -= s.minute.pop_front().unwrap_or(0.0);
            }
        }
        s.last = now;
        if s.refreshed.is_some_and(|at| now.duration_since(at) < REFRESH) {
            return;
        }
        s.refreshed = Some(now);
        s.presents.push_back((now, PRESENTS.load(Ordering::Relaxed)));
        if s.presents.len() > PRESENT_SAMPLES {
            s.presents.pop_front();
        }
        let m = s.medium();
        super::super::painted::show_medium(m);
    }

    /// The process's processor time so far, in 100 ns units (user and kernel).
    fn cpu_time() -> Option<u64> {
        use windows_sys::Win32::Foundation::FILETIME;
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
        let mut t = [FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 }; 4];
        let [made, ended, kernel, user] = &mut t;
        // SAFETY: our own process and four times to fill.
        if unsafe { GetProcessTimes(GetCurrentProcess(), made, ended, kernel, user) } == 0 {
            return None;
        }
        let ticks = |f: &FILETIME| u64::from(f.dwHighDateTime) << 32 | u64::from(f.dwLowDateTime);
        Some(ticks(&t[2]) + ticks(&t[3]))
    }

    /// The rate the frame-rate ring is full at: the cap in force now, 60
    /// before there is one.
    fn cap() -> f32 {
        match crate::frame::cap() {
            0 => 60.0,
            fps => fps as f32,
        }
    }

    impl Sampler {
        /// The panel's figures now.
        fn medium(&mut self) -> Medium {
            // The title's frames: the last second's rate and frame time;
            // what the swap chain was given while frame generation runs.
            let (mut n, mut sum) = (0u32, 0.0f32);
            for &ms in self.times.iter().rev() {
                if sum >= RATE_OVER_MS {
                    break;
                }
                (n, sum) = (n + 1, sum + ms);
            }
            let (each, _, _, by_itself) = super::generation();
            let shown = if by_itself {
                // (Intel's swap chain shows the generated frames itself: the title's rate times them.)
                (each > 1 && n > 0).then(|| n as f32 * 1000.0 / sum * each as f32)
            } else {
                match (self.presents.front(), self.presents.back()) {
                    (Some(&(t0, c0)), Some(&(t1, c1))) if each > 0 && t1 > t0 => {
                        Some(((c1 - c0) as f64 / t1.duration_since(t0).as_secs_f64()) as f32)
                    }
                    _ => None,
                }
            };
            // The card's last second, from the frame line.
            let [busy, copied] = [&BUSY, &COPIED].map(|v| f32::from_bits(v.load(Ordering::Relaxed)));
            // Memory: the process's committed private memory (Commit, not
            // RAM: it counts pages committed whether in the PC's physical
            // memory or not; one counter, no walk of the working set on the
            // present thread); the card's own memory in use, the target the
            // layer aims to stay under (`crate::cardmem`) and the budget, by
            // the layer's pools ([`memory`]); and the PC's memory shared
            // with the card once it is used.
            let groups = crate::host::host().and_then(|h| h.video_memory_groups());
            let vram = groups.map(|g| {
                let target = crate::cardmem::figures().map_or(g[0][0], |f| f.target());
                Vram { used: g[0][1], target, budget: g[0][0] }
            });
            // The processor: the process's time since the last refresh over the
            // wall time and all the PC's threads.
            let now = Instant::now();
            let cpu = cpu_time().and_then(|ticks| {
                let was = self.cpu.replace((now, ticks))?;
                let wall = now.duration_since(was.0).as_secs_f32();
                let threads = std::thread::available_parallelism().map_or(1, |n| n.get()) as f32;
                (wall > 0.05).then(|| (ticks.saturating_sub(was.1) as f32 / 1e7 / wall / threads * 100.0).clamp(0.0, 100.0))
            });
            let shared = groups.filter(|g| g[1][1] >= 1 << 29).map(|g| (g[1][1], g[1][0]));
            // Host pipelines made and loaded so far; and, while any is being
            // made, those being made now and those queued behind them (the
            // queue's count holds both).
            let [made, loaded, making, waiting] = crate::pipeline::host_counts();
            Medium {
                rate: (n > 0).then(|| (n as f32 * 1000.0 / sum, sum / n as f32)),
                cap: cap(),
                shown,
                generation: each,
                still: crate::fgstill::why(),
                times: self.times.iter().copied().collect(),
                lows: super::frame_lows(self.minute.iter().copied()),
                busy: (!busy.is_nan()).then_some(busy),
                copied: (!copied.is_nan()).then_some(copied),
                cpu,
                commit: crate::host::private_bytes(),
                vram,
                shared,
                pipelines: made + loaded,
                compiling: (waiting > 0).then(|| (making, waiting.saturating_sub(making))),
                height: 0,
            }
        }
    }
}
