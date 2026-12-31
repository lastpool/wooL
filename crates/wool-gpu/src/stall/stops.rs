//! A stop that ends by itself: no new picture for 2 s (`WOOL_STOP_S`; 0
//! turns it off) after pictures had come steadily. The report of a title
//! that hangs (`WOOL_STALL_S`, 20 s) never sees one. A line says what the
//! frame, the card and the window were at, and every thread's stack follows;
//! 1.5 s later, if it still stands, the stacks that moved; and a line when
//! pictures come again.
//!
//! At most three such stops of the world are looked at in a run, and one of
//! a screen (a menu, loading), so that screens never use up the world's. No
//! stop is looked at while the pipelines are made at the start, while the
//! title makes its resources again (a changed display option or upscaler),
//! with the window minimised, or once the title is ending. A menu, a pause and
//! a loading screen go on showing pictures and are no stop.
//!
//! The lease thread sees the stop ([`Stops::see`], some loads each 100 ms).
//! It never waits, allocates, prints or asks the system there: the title may
//! stand at a lock those need. A thread of its own, made before, does the
//! rest; it also asks for the window, and gives a stop back if it is minimised
//! ([`AWAY`]).

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// Pictures must have come for this long, with no gap of [`GAP_MS`].
const STEADY_MS: u64 = 5_000;
const GAP_MS: u64 = 1_000;
const AGAIN_MS: u64 = 1_500;
/// The watching thread sleeps 100 ms: one that took this long was not its
/// own doing.
const HELD_MS: u64 = 1_000;
/// Stops looked at in a run: a screen's, the world's.
const MOST: [u32; 2] = [1, 3];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(usize)]
pub(super) enum Said {
    First = 0,
    Again,
    Over,
    /// The whole program stood, this thread too: held from outside, or the
    /// PC slept.
    Held,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stop {
    None,
    /// One not looked at.
    Passed,
    Seen,
    SeenAgain,
}

#[derive(Debug)]
pub(super) struct Stops {
    /// How long without a picture is a stop; 0: never.
    after: u64,
    pictures: u64,
    /// When the last picture came, and the first of the steady ones.
    last: u64,
    steady: u64,
    looked: u64,
    stop: Stop,
    left: [u32; 2],
    /// Which of `left` the last one looked at was taken from.
    from: usize,
    held: u32,
}

impl Stops {
    pub(super) fn new(after: u64, now: u64, pictures: u64) -> Self {
        Self { after, pictures, last: now, steady: now, looked: now, stop: Stop::None, left: MOST, from: 0, held: 3 }
    }

    /// One look at `now`, with `pictures` shown so far: what is to be said,
    /// and how long the stop is. `place` is asked where a stop begins:
    /// whether it is one of the world, or nothing for one to pass over.
    pub(super) fn see(&mut self, now: u64, pictures: u64, place: impl FnOnce() -> Option<bool>) -> Option<(Said, u64)> {
        if self.after == 0 {
            return None;
        }
        let slept = now.saturating_sub(std::mem::replace(&mut self.looked, now));
        if slept >= HELD_MS {
            // Not the title's time: a stop is measured without it.
            let was_steady = self.last - self.steady >= STEADY_MS;
            self.last += slept;
            self.steady += slept;
            if was_steady && self.held > 0 {
                self.held -= 1;
                return Some((Said::Held, slept));
            }
        }
        let stood = now.saturating_sub(self.last);
        if pictures != self.pictures {
            if stood >= GAP_MS {
                self.steady = now;
            }
            (self.pictures, self.last) = (pictures, now);
            let was = std::mem::replace(&mut self.stop, Stop::None);
            return matches!(was, Stop::Seen | Stop::SeenAgain).then_some((Said::Over, stood));
        }
        match self.stop {
            Stop::None if stood >= self.after && self.last - self.steady >= STEADY_MS => {
                self.stop = Stop::Passed;
                self.from = usize::from(place()?);
                let left = &mut self.left[self.from];
                *left = left.checked_sub(1)?;
                self.stop = Stop::Seen;
                Some((Said::First, stood))
            }
            Stop::Seen if stood >= self.after + AGAIN_MS => {
                self.stop = Stop::SeenAgain;
                Some((Said::Again, stood))
            }
            _ => None,
        }
    }

    /// The last stop looked at was none: the window is minimised.
    pub(super) fn give_back(&mut self) {
        self.left[self.from] += 1;
        if self.stop != Stop::None {
            self.stop = Stop::Passed;
        }
    }
}

/// `WOOL_STOP_S`'s value in milliseconds: 2 s when unset or not a number.
fn parse_after(value: Option<&str>) -> u64 {
    let seconds = value.and_then(|v| v.trim().parse::<f64>().ok()).filter(|s| (0.0..=600.0).contains(s));
    (seconds.unwrap_or(2.0) * 1e3) as u64
}

pub(super) fn after() -> u64 {
    parse_after(std::env::var("WOOL_STOP_S").ok().as_deref())
}

static ENDING: AtomicBool = AtomicBool::new(false);

/// The title is ending: its pictures stop for good.
pub fn title_ending() {
    ENDING.store(true, Ordering::Relaxed);
}

/// The title is ending, or the start's pipelines are being made.
pub(super) fn ending_or_starting() -> bool {
    ENDING.load(Ordering::Relaxed) || crate::pipeline::startup_active()
}

/// Whether the stop that begins now is the world's; `None`: not one to look at.
pub(super) fn place() -> Option<bool> {
    let passed = ending_or_starting() || crate::dlss::reset_holds_picture(crate::queue::presented());
    (!passed).then(|| crate::draw::world_drawn_for().is_some())
}

/// The writing thread, and what it is to say: a bit and the milliseconds for
/// each [`Said`].
static WRITER: OnceLock<std::thread::Thread> = OnceLock::new();
static ASKED: AtomicU64 = AtomicU64::new(0);
static STOOD: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

/// The writing thread found the window minimised at a stop's first look.
static AWAY: AtomicBool = AtomicBool::new(false);

/// Whether the last stop is to be given back ([`Stops::give_back`]), once.
pub(super) fn was_away() -> bool {
    AWAY.load(Ordering::Relaxed) && AWAY.swap(false, Ordering::Relaxed)
}

/// Has the writing thread say it. No lock, no allocation.
pub(super) fn ask((said, stood): (Said, u64)) {
    STOOD[said as usize].store(stood, Ordering::Relaxed);
    ASKED.fetch_or(1 << said as usize, Ordering::Release);
    if let Some(writer) = WRITER.get() {
        writer.unpark();
    }
}

/// What gives every other thread's stack as text; `true`: only those that
/// moved since the last call (`wool_loader::stacks_together`).
static STACKS: OnceLock<fn(bool) -> String> = OnceLock::new();

pub(crate) fn stacks_with(stacks: fn(bool) -> String) {
    let _ = STACKS.set(stacks);
}

/// Where every other thread stands, for a report.
pub(crate) fn every_stack() -> Option<String> {
    STACKS.get().map(|stacks| stacks(false))
}

pub(super) fn start() {
    let _ = std::thread::Builder::new().name("wool-stops".into()).spawn(|| {
        let _ = WRITER.set(std::thread::current());
        let mut at = Figures::now();
        let mut away = false;
        loop {
            let asked = ASKED.swap(0, Ordering::Acquire);
            if asked == 0 {
                std::thread::park();
                continue;
            }
            for said in [Said::First, Said::Again, Said::Over, Said::Held] {
                if asked & (1 << said as usize) == 0 {
                    continue;
                }
                if said == Said::First {
                    away = crate::host::window_away();
                    if away {
                        AWAY.store(true, Ordering::Relaxed);
                    }
                }
                // Of a stop with the window minimised its end is not said either.
                if !away || said == Said::Held {
                    write(said, STOOD[said as usize].load(Ordering::Relaxed), &mut at);
                }
            }
        }
    });
}

/// What tells a frame that goes on from one that stands.
#[derive(Clone, Copy)]
struct Figures {
    frames: u64,
    draws: u64,
    card: (u64, u64),
}

impl Figures {
    fn now() -> Self {
        Self { frames: crate::frame::current(), draws: crate::draw::drawn(), card: crate::host::submissions() }
    }
}

fn write(said: Said, stood: u64, at: &mut Figures) {
    let s = stood as f64 / 1e3;
    match said {
        Said::First | Said::Again => {
            // First what does not last.
            let now = Figures::now();
            let stacks = STACKS.get().map(|stacks| stacks(said == Said::Again));
            let was = std::mem::replace(at, now);
            let since = if said == Said::Again {
                format!(
                    "since the last look {} frames begun, {} draws recorded, {} submissions sent and {} finished",
                    now.frames - was.frames,
                    now.draws - was.draws,
                    now.card.0 - was.card.0,
                    now.card.1 - was.card.1
                )
            } else {
                let place = match crate::draw::world_drawn_for() {
                    Some(shown) => format!("the world was shown for {} s", shown.as_secs().saturating_sub(stood / 1000)),
                    None => "on a screen without the world".into(),
                };
                let (begun, draws) = crate::host::since_picture();
                format!("{place}; since that picture {begun} frames begun and {draws} draws recorded")
            };
            super::say(&format!(
                "no new picture for {s:.1} s (picture {}, frame {}); {since}; submissions sent {} and finished {} by the \
                 card; {} pipelines being made; the window is {}",
                crate::queue::presented(),
                now.frames,
                now.card.0,
                now.card.1,
                crate::pipeline::making(),
                crate::frame::window_place()
            ));
            if let Some(stacks) = stacks {
                // One line of the log, so that nothing falls between.
                tracing::warn!("stall: {stacks}");
            }
        }
        Said::Over => tracing::warn!("stall: pictures again after {s:.1} s without one"),
        Said::Held => tracing::warn!(
            "stall: the whole program stood for {s:.1} s, this watch too: held from outside, or the PC slept"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Looks every 100 ms from `from` to `to`, a picture before each if
    /// `pictures`; what was said, each with the time of the look.
    fn run(stops: &mut Stops, from: u64, to: u64, pictures: bool, place: Option<bool>) -> Vec<(u64, Said, u64)> {
        let mut said = Vec::new();
        for now in (from + 100..=to).step_by(100) {
            let count = stops.pictures + u64::from(pictures);
            if let Some((what, stood)) = stops.see(now, count, || place) {
                said.push((now, what, stood));
            }
        }
        said
    }

    #[test]
    fn a_stop_is_looked_at_twice_and_its_end_said_once() {
        let mut s = Stops::new(2_000, 0, 0);
        assert_eq!(run(&mut s, 0, 10_000, true, Some(true)), []);
        assert_eq!(
            run(&mut s, 10_000, 40_000, false, Some(true)),
            [(12_000, Said::First, 2_000), (13_500, Said::Again, 3_500)]
        );
        assert_eq!(run(&mut s, 40_000, 40_500, true, Some(true)), [(40_100, Said::Over, 30_100)]);
        // Pictures must be steady again before the next.
        assert_eq!(run(&mut s, 40_500, 44_000, false, Some(true)), []);
    }

    #[test]
    fn a_run_says_three_stops_of_the_world_and_one_of_a_screen() {
        let mut s = Stops::new(2_000, 0, 0);
        let (mut now, mut firsts) = (0, [0, 0]);
        for world in [false, false, true, true, false, true, true, true] {
            assert_eq!(run(&mut s, now, now + 6_000, true, None).iter().filter(|x| x.1 != Said::Over).count(), 0);
            let said = run(&mut s, now + 6_000, now + 10_000, false, Some(world));
            firsts[usize::from(world)] += said.iter().filter(|x| x.1 == Said::First).count();
            now += 10_000;
        }
        assert_eq!(firsts, [1, 3]);
    }

    #[test]
    fn a_start_short_gaps_and_a_stop_to_pass_over_say_nothing() {
        // No picture yet, then the first ones with gaps.
        let mut s = Stops::new(2_000, 0, 0);
        assert_eq!(run(&mut s, 0, 60_000, false, Some(true)), []);
        for at in [60_000, 66_000, 72_000] {
            assert_eq!(run(&mut s, at, at + 3_000, true, Some(true)), []);
            assert_eq!(run(&mut s, at + 3_000, at + 6_000, false, Some(true)), []);
        }
        // Steady ones with gaps under two seconds.
        for at in (80_000..120_000).step_by(8_000) {
            assert_eq!(run(&mut s, at, at + 6_100, true, Some(true)), []);
            assert_eq!(run(&mut s, at + 6_100, at + 8_000, false, Some(true)), []);
        }
        // At the start's pipelines, in a reset, or ending.
        assert_eq!(run(&mut s, 120_000, 130_000, true, None), []);
        assert_eq!(run(&mut s, 130_000, 190_000, false, None), []);
        assert_eq!(run(&mut s, 190_000, 200_000, true, None), []);
        assert_eq!(s.left, MOST);
        // Turned off.
        let mut off = Stops::new(0, 0, 0);
        run(&mut off, 0, 10_000, true, Some(true));
        assert_eq!(run(&mut off, 10_000, 90_000, false, Some(true)), []);
    }

    #[test]
    fn time_the_whole_program_stood_is_said_as_that_and_no_stop_of_the_title() {
        let mut s = Stops::new(2_000, 0, 0);
        run(&mut s, 0, 10_000, true, Some(true));
        assert_eq!(s.see(18_000, s.pictures, || panic!("no stop")), Some((Said::Held, 8_000)));
        assert_eq!(run(&mut s, 18_000, 19_000, true, Some(true)), []);
        // The title stands on after it: measured without that time.
        assert_eq!(s.see(25_000, s.pictures, || panic!("no stop")), Some((Said::Held, 6_000)));
        assert_eq!(run(&mut s, 25_000, 27_500, false, Some(true)), [(27_000, Said::First, 2_000)]);
    }

    #[test]
    fn a_stop_with_the_window_minimised_is_given_back() {
        let mut s = Stops::new(2_000, 0, 0);
        for (at, world) in [(0, true), (20_000, false)] {
            run(&mut s, at, at + 10_000, true, None);
            assert_eq!(run(&mut s, at + 10_000, at + 12_000, false, Some(world)), [(at + 12_000, Said::First, 2_000)]);
            s.give_back();
            assert_eq!(s.left, MOST);
            // Neither looked at again nor its end said.
            assert_eq!(run(&mut s, at + 12_000, at + 19_000, false, Some(world)), []);
            assert_eq!(run(&mut s, at + 19_000, at + 20_000, true, None), []);
        }
        // Told only after the pictures had come again.
        run(&mut s, 40_000, 50_000, true, None);
        run(&mut s, 50_000, 52_000, false, Some(true));
        assert_eq!(run(&mut s, 52_000, 52_100, true, None), [(52_100, Said::Over, 2_100)]);
        s.give_back();
        assert_eq!((s.stop, s.left), (Stop::None, MOST));
    }

    /// The threads themselves, in a process of their own: pictures, a stop
    /// made by not making any, and pictures again.
    #[test]
    fn a_made_stop_is_written_with_the_stacks_and_what_moved_since() {
        const CHILD: &str = "WOOL_TEST_STOPS_CHILD";
        let dir = std::env::temp_dir().join(format!("wool-stops-{}", std::process::id()));
        if std::env::var_os(CHILD).is_none() {
            std::fs::create_dir_all(&dir).unwrap();
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "stall::stops::tests::a_made_stop_is_written_with_the_stacks_and_what_moved_since"])
                .arg("--nocapture")
                .envs([(CHILD, "1"), ("WOOL_STOP_S", "0.5"), ("WOOL_STALL_S", "0")])
                .env("WOOL_DATA_DIR", &dir)
                .output()
                .unwrap();
            let kept = std::fs::read_to_string(dir.join("stalls.log")).unwrap_or_default();
            let _ = std::fs::remove_dir_all(&dir);
            let log = String::from_utf8_lossy(&output.stderr);
            assert!(output.status.success(), "{log}\n{}", String::from_utf8_lossy(&output.stdout));
            for said in [&*log, &kept] {
                assert_eq!(said.matches("stall: no new picture for ").count(), 2, "{said}");
                assert!(said.contains("since that picture 0 frames begun and 0 draws recorded"), "{said}");
                assert!(said.contains("since the last look 0 frames begun"), "{said}");
            }
            for once in ["stall: all stacks", "stall: moved stacks", "stall: pictures again after "] {
                assert_eq!(log.matches(once).count(), 1, "{once}: {log}");
            }
            return;
        }
        wool_core::logging::init();
        stacks_with(|again| if again { "moved stacks".into() } else { "all stacks".into() });
        super::super::start();
        let until = |ms: u64, pictures: bool| {
            let began = std::time::Instant::now();
            while began.elapsed() < std::time::Duration::from_millis(ms) {
                if pictures {
                    crate::queue::record_present_for_test();
                }
                std::thread::sleep(std::time::Duration::from_millis(16));
            }
        };
        until(5_600, true);
        until(3_000, false);
        until(500, true);
        wool_core::logging::flush();
    }

    /// The same threads with the window minimised at four stops, more than are
    /// looked at in a run: nothing is written, and the next is.
    #[test]
    fn made_stops_with_the_window_minimised_are_not_written_and_leave_the_next_its_place() {
        const CHILD: &str = "WOOL_TEST_STOPS_AWAY_CHILD";
        if std::env::var_os(CHILD).is_none() {
            let name = "stall::stops::tests::made_stops_with_the_window_minimised_are_not_written_and_leave_the_next_its_place";
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", name, "--nocapture"])
                .envs([(CHILD, "1"), ("WOOL_STOP_S", "0.3"), ("WOOL_STALL_S", "0")])
                .env_remove("WOOL_DATA_DIR")
                .output()
                .unwrap();
            let log = String::from_utf8_lossy(&output.stderr);
            assert!(output.status.success(), "{log}\n{}", String::from_utf8_lossy(&output.stdout));
            assert_eq!(log.matches("stall: no new picture for ").count(), 1, "{log}");
            assert_eq!(log.matches("stall: pictures again after ").count(), 1, "{log}");
            return;
        }
        wool_core::logging::init();
        static WRITTEN: AtomicBool = AtomicBool::new(false);
        stacks_with(|_| {
            WRITTEN.store(true, Ordering::Release);
            String::new()
        });
        super::super::start();
        let until = |ms: u64, pictures: bool| {
            let began = std::time::Instant::now();
            while began.elapsed() < std::time::Duration::from_millis(ms) {
                if pictures {
                    crate::queue::record_present_for_test();
                }
                std::thread::sleep(std::time::Duration::from_millis(16));
            }
        };
        until(5_600, true);
        crate::host::window_away_for_test(true);
        // (Gaps this short leave the pictures steady.)
        for _ in 0..4 {
            until(700, false);
            until(300, true);
        }
        crate::host::window_away_for_test(false);
        assert!(!WRITTEN.load(Ordering::Acquire));
        // Again where the PC itself stood, which makes the pictures unsteady.
        for _ in 0..5 {
            until(700, false);
            until(300, true);
            if WRITTEN.load(Ordering::Acquire) {
                break;
            }
            until(5_300, true);
        }
        wool_core::logging::flush();
    }

    #[test]
    fn the_seconds_are_read_padded_and_with_a_fraction() {
        assert_eq!([None, Some(" 3 "), Some("0"), Some("0.5"), Some("soon"), Some("-1")].map(parse_after), [
            2_000, 3_000, 0, 500, 2_000, 2_000
        ]);
    }
}
