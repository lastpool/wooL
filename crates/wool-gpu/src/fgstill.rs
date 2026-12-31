//! Why frame generation stands still while it is on. NVIDIA's gives nothing while the title's
//! window is not in front, and the panels then showed a factor and the title's own rate without a
//! word. What counts is what reached the screen, whichever generator runs: the presents against
//! the title's frames ([`frame`], once for each of them). The reason ([`why`]) is for the F2
//! panels and the menu's row.
//!
//! In the title's menus, on its map and on a loading screen nothing is generated, and that is as it
//! should be: there only the window is a reason. The draws tell a loading screen and most menus
//! ([`crate::draw::world_drawn_for`]); the map draws as many as a part of the world, so the title's
//! clocks tell it and every other screen that pauses the title ([`clocks_with`]).

use std::sync::{Mutex, OnceLock};
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
use std::time::{Duration, Instant};

/// It has stood still this long, and for [`WINDOW`] frames, before it is said.
const LASTS: Duration = Duration::from_secs(1);
/// The title's frames the presents are held against, and how many more presents than frames
/// among them are generated ones: with one frame counted on another thread than its present, one
/// more is none.
const WINDOW: u32 = 8;
const MORE: u64 = 2;
/// The steps the interface's clock goes on alone before the title counts as paused: a reading may
/// fall between the two clocks' steps of one frame.
const ALONE: u32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum Why {
    /// The title's window is not in front.
    Window = 1,
    /// It is, the title draws its world, and nothing is generated (a refusal, a fault).
    Nothing = 2,
}

impl Why {
    /// The panels' and the menu's words for it.
    pub(crate) fn text(self) -> &'static str {
        wool_core::i18n::text(match self {
            Why::Window => "perf.fg_window",
            Why::Nothing => "perf.fg_nothing",
        })
    }
}

/// What one of the title's frames finds.
#[derive(Clone, Copy)]
struct Seen {
    /// Frames are asked of a generator that runs.
    on: bool,
    /// Presents so far, the generated ones with them.
    presents: u64,
    /// The title's window is in front.
    front: bool,
    /// The settings menu is open: it may hold the generation off itself, and pause the title.
    menu: bool,
    /// The title draws its world.
    world: bool,
    /// The steps the world's clock and the interface's have taken, where they are known.
    clocks: Option<(u32, u32)>,
}

struct Still {
    /// Since when nothing was generated; `None`: off.
    since: Option<Instant>,
    front: bool,
    /// The presents at the start of the frames counted, those frames, and whether a whole
    /// [`WINDOW`] of them went by with nothing generated.
    base: u64,
    frames: u32,
    quiet: bool,
    told: Option<Why>,
    /// The world's clock, and the interface's as the world's last moved.
    clocks: Option<(u32, u32)>,
}

impl Still {
    const NEW: Still = Still { since: None, front: true, base: 0, frames: 0, quiet: false, told: None, clocks: None };

    /// Counts from here on.
    fn again(&mut self, now: Instant, seen: Seen) {
        (self.since, self.front) = (Some(now), seen.front);
        (self.base, self.frames, self.quiet) = (seen.presents, 0, false);
    }

    /// The title is paused: its interface goes on and its world does not.
    fn paused(&mut self, clocks: Option<(u32, u32)>) -> bool {
        let Some((world, interface)) = clocks else { return false };
        match self.clocks {
            Some((stood, from)) if stood == world => interface.wrapping_sub(from) >= ALONE,
            _ => {
                self.clocks = clocks;
                false
            }
        }
    }

    fn step(&mut self, now: Instant, seen: Seen) -> Option<Why> {
        if !seen.on {
            *self = Still::NEW;
            return None;
        }
        let paused = self.paused(seen.clocks);
        // Another reason, or none any more: the wait begins again, and the old one is not said on.
        if self.since.is_none() || self.front != seen.front {
            self.told = None;
            self.again(now, seen);
            return None;
        }
        self.frames += 1;
        if seen.presents.saturating_sub(self.base) >= u64::from(self.frames) + MORE {
            self.told = None;
            self.again(now, seen);
            return None;
        }
        // Held off by the menu it says nothing new: what was so before the menu opened stands.
        if seen.menu && seen.front {
            self.again(now, seen);
            return self.told;
        }
        // A screen of the title's: nothing to say, and the wait begins again after it.
        if seen.front && (paused || !seen.world) {
            self.told = None;
            self.again(now, seen);
            return None;
        }
        if self.frames >= WINDOW {
            (self.base, self.frames, self.quiet) = (seen.presents, 0, true);
        }
        if self.quiet && self.since.is_some_and(|since| now.duration_since(since) >= LASTS) {
            self.told = Some(if seen.front { Why::Nothing } else { Why::Window });
        }
        self.told
    }
}

/// What gives the steps the title's world clock and its interface's have taken
/// (`wool_hle::gameclock::steps`).
static CLOCKS: OnceLock<fn() -> Option<(u32, u32)>> = OnceLock::new();

/// Has `steps` asked for the title's clocks.
pub fn clocks_with(steps: fn() -> Option<(u32, u32)>) {
    let _ = CLOCKS.set(steps);
}

static STILL: Mutex<Still> = Mutex::new(Still::NEW);
/// [`Why`] as of the last frame (0: none).
static WHY: AtomicU8 = AtomicU8::new(0);

/// One of the title's frames was presented, `presents` made so far on every path.
pub(crate) fn frame(presents: u64) {
    let xess = crate::xefg::generating();
    let ours = crate::dlssfg::running();
    let on = xess.is_some() || (ours.is_some() && crate::dlssfg::generated_each() > 0);
    let mut still = STILL.lock().unwrap_or_else(|e| e.into_inner());
    if !on && still.since.is_none() {
        return;
    }
    // (Intel's swap chain adds its frames itself: they are not among the presents counted.)
    static BY_ITSELF: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let own = if xess == Some(true) { BY_ITSELF.fetch_add(1, Relaxed) + 1 } else { BY_ITSELF.load(Relaxed) };
    let seen = Seen {
        on,
        presents: presents + own,
        front: on && crate::host::window_in_front(),
        menu: crate::overlay::menu_shown(),
        world: crate::draw::world_drawn_for().is_some(),
        clocks: CLOCKS.get().filter(|_| on).and_then(|steps| steps()),
    };
    let why = still.step(Instant::now(), seen);
    drop(still);
    let code = why.map_or(0, |w| w as u8);
    if WHY.swap(code, Relaxed) != code {
        match why {
            Some(Why::Window) => tracing::info!("frame generation: on, but nothing is generated: the title's window is not in front"),
            Some(Why::Nothing) => tracing::info!("frame generation: on, but nothing is generated, with the title's window in front"),
            None => tracing::info!("frame generation: no longer said to stand still"),
        }
    }
}

/// Why frame generation stands still now; `None` while it generates, is off, or stood still only
/// for a moment.
pub(crate) fn why() -> Option<Why> {
    match WHY.load(Relaxed) {
        1 => Some(Why::Window),
        2 => Some(Why::Nothing),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The title at 50 frames a second, each frame with `each` presents.
    struct Run {
        still: Still,
        at: Instant,
        presents: u64,
        clocks: (u32, u32),
    }

    /// What the title shows.
    #[derive(Clone, Copy, PartialEq)]
    enum Shows {
        World,
        /// Its map: the draws of a world, the title paused.
        Map,
        /// Its pause menu: few draws, the title paused.
        Pause,
        /// A loading screen: few draws, every clock on.
        Loading,
    }

    impl Run {
        fn new() -> Run {
            Run { still: Still::NEW, at: Instant::now(), presents: 1000, clocks: (u32::MAX - 40, 7) }
        }

        /// `n` frames; what the last one says.
        fn frames(&mut self, n: u32, each: u64, front: bool, menu: bool) -> Option<Why> {
            self.showing(Shows::World, n, each, front, menu)
        }

        fn showing(&mut self, shows: Shows, n: u32, each: u64, front: bool, menu: bool) -> Option<Why> {
            let mut why = None;
            for _ in 0..n {
                self.at += Duration::from_millis(20);
                self.presents += each;
                self.clocks.1 = self.clocks.1.wrapping_add(1);
                if matches!(shows, Shows::World | Shows::Loading) {
                    self.clocks.0 = self.clocks.0.wrapping_add(1);
                }
                let world = matches!(shows, Shows::World | Shows::Map);
                let clocks = Some(self.clocks);
                why = self.still.step(self.at, Seen { on: true, presents: self.presents, front, menu, world, clocks });
            }
            why
        }
    }

    #[test]
    fn the_window_behind_is_said_after_a_second_and_gone_when_it_runs() {
        let mut r = Run::new();
        assert_eq!(r.frames(100, 2, true, false), None);
        assert_eq!(r.frames(50, 1, false, false), None, "a second has not gone by");
        assert_eq!(r.frames(10, 1, false, false), Some(Why::Window));
        assert_eq!(r.frames(5000, 1, false, false), Some(Why::Window));
        // A click on the window: gone at the next frame, and not another reason while it starts.
        assert_eq!(r.frames(1, 1, true, false), None);
        assert_eq!(r.frames(30, 1, true, false), None);
        assert_eq!(r.frames(300, 2, true, false), None);
    }

    /// A window that is behind while frames are generated all the same is no reason.
    #[test]
    fn nothing_is_said_while_it_generates() {
        for each in [2, 3, 4] {
            let mut r = Run::new();
            assert_eq!(r.frames(500, each, true, false), None);
            assert_eq!(r.frames(500, each, false, false), None);
        }
    }

    #[test]
    fn standing_still_in_front_has_no_wrong_reason() {
        let mut r = Run::new();
        assert_eq!(r.frames(60, 1, true, false), Some(Why::Nothing));
        // It runs again: gone within three frames.
        assert_eq!(r.frames(3, 2, true, false), None);
        assert_eq!(r.frames(60, 1, true, false), Some(Why::Nothing));
        // The window goes behind: the other reason, after its own second.
        assert_eq!(r.frames(40, 1, false, false), None);
        assert_eq!(r.frames(20, 1, false, false), Some(Why::Window));
    }

    /// The menu holds the generation off: no reason of its own, and one from before it stands.
    #[test]
    fn the_menu_is_no_reason_and_keeps_the_one_from_before() {
        let mut r = Run::new();
        r.frames(100, 2, true, false);
        assert_eq!(r.frames(1000, 1, true, true), None);
        // Closed: a second for it to start again.
        assert_eq!(r.frames(40, 1, true, false), None);
        assert_eq!(r.frames(20, 1, true, false), Some(Why::Nothing));
        assert_eq!(r.frames(1000, 1, true, true), Some(Why::Nothing));
        // The menu opened by the pad with the window behind.
        assert_eq!(r.frames(60, 1, false, true), Some(Why::Window));
        assert_eq!(r.frames(1, 1, true, true), None);
    }

    #[test]
    fn a_screen_of_the_title_s_says_nothing_and_the_way_back_has_its_second() {
        for shows in [Shows::Map, Shows::Pause, Shows::Loading] {
            let mut r = Run::new();
            assert_eq!(r.frames(100, 2, true, false), None);
            for n in [1, 60, 5000] {
                assert_eq!(r.showing(shows, n, 1, true, false), None);
            }
            // Back in the world the generation takes most of a second to start.
            for _ in 0..49 {
                assert_eq!(r.frames(1, 1, true, false), None);
            }
            assert_eq!(r.frames(300, 2, true, false), None);
            // It does not start: said after its second.
            r.showing(shows, 500, 1, true, false);
            assert_eq!(r.frames(40, 1, true, false), None);
            assert_eq!(r.frames(20, 1, true, false), Some(Why::Nothing));
            // Said, and then the screen: gone within three frames, and its second again after it.
            assert_eq!(r.showing(shows, 3, 1, true, false), None);
            assert_eq!(r.showing(shows, 500, 1, true, false), None);
            assert_eq!(r.frames(40, 1, true, false), None);
            // The window behind is said there too.
            r.showing(shows, 500, 1, true, false);
            assert_eq!(r.showing(shows, 60, 1, false, false), Some(Why::Window));
            assert_eq!(r.showing(shows, 60, 1, true, false), None);
        }
    }

    /// The clocks read between their steps of one frame, or a frame late, are no pause; without
    /// them (another build) the draws alone tell.
    #[test]
    fn a_standstill_in_the_world_is_said_whatever_the_moment_the_clocks_are_read() {
        let mut r = Run::new();
        for i in 0..100u32 {
            r.at += Duration::from_millis(20);
            r.presents += 1;
            // The world's step seen a frame late every other time, then two at once.
            let clocks = Some((i / 2 * 2, i + 1));
            r.still.step(r.at, Seen { on: true, presents: r.presents, front: true, menu: false, world: true, clocks });
        }
        assert_eq!(r.still.told, Some(Why::Nothing));
        let mut unknown = Run::new();
        let mut step = |world, n| {
            (0..n).fold(None, |_, _| {
                unknown.at += Duration::from_millis(20);
                unknown.presents += 1;
                let seen = Seen { on: true, presents: unknown.presents, front: true, menu: false, world, clocks: None };
                unknown.still.step(unknown.at, seen)
            })
        };
        assert_eq!(step(true, 60), Some(Why::Nothing));
        assert_eq!(step(false, 200), None);
        assert_eq!(step(true, 40), None);
    }

    /// The settings menu pauses the title itself: it keeps what was so before it opened, in the
    /// world and over the title's own menu.
    #[test]
    fn the_settings_menu_over_a_paused_title_keeps_what_was_so_before() {
        let mut r = Run::new();
        assert_eq!(r.frames(60, 1, true, false), Some(Why::Nothing));
        assert_eq!(r.showing(Shows::Pause, 500, 1, true, true), Some(Why::Nothing));
        r.showing(Shows::Pause, 10, 1, true, false);
        assert_eq!(r.showing(Shows::Pause, 500, 1, true, true), None);
    }

    /// A present counted a frame late or early is not a generated one; a few long frames are too
    /// few to judge by; off, it says nothing.
    #[test]
    fn it_does_not_go_by_a_few_frames() {
        let mut r = Run::new();
        for _ in 0..100 {
            r.frames(1, 0, true, false);
            r.frames(1, 2, true, false);
        }
        assert_eq!(r.still.told, Some(Why::Nothing));
        let mut slow = Run::new();
        slow.frames(20, 2, true, false);
        for _ in 0..5 {
            slow.at += Duration::from_secs(1);
            assert_eq!(slow.frames(1, 1, true, false), None);
        }
        let off = Seen { on: false, presents: 0, front: false, menu: false, world: true, clocks: None };
        assert_eq!(r.still.step(r.at, off), None);
        assert!(r.still.since.is_none());
    }

    #[test]
    fn each_reason_has_its_words() {
        assert!(wool_core::i18n::lookup("perf.fg_window").is_some() && wool_core::i18n::lookup("perf.fg_nothing").is_some());
        assert_ne!(Why::Window.text(), Why::Nothing.text());
    }
}
