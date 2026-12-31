//! The game's speed, a line in the log every five seconds: the seconds the
//! world's clock went through per real second. 1.00 is right; more than 2%
//! off in two windows in a row is a warning, where each measured
//! [`JUDGED`] seconds or more: a second or two between pauses or around a
//! load is no measure of the game's speed (one run: 3.00 and 2.22 while a
//! save loaded, 1.04 over about a second beside a pause).
//!
//! The clocks' update takes the real time from the performance counter and
//! keeps the count it last stepped at (`0x7446270`), so two readings of that
//! count and of the world's clock give both times over the very same steps,
//! whenever our thread reads them. Ten slices a second are read and four
//! kinds left out of the figure: no world is drawn (the start, a menu, a
//! loading screen: under [`WORLD_DRAWS`] draws a frame), the world stands still while the interface
//! steps (the title is paused), the world's time scale is not 1 (slow
//! motion; `0x6df5b80`, the one the update steps it by), and frames longer
//! than 1/15 s, which the title counts as 1/15 s at any cap.

use std::time::Duration;

use super::{INTERFACE, WORLD, clock, f32_at};

/// How often the clocks are read.
pub(super) const SLICE: Duration = Duration::from_millis(100);
/// The performance counter as the clocks last stepped (u64).
const STEPPED_AT: usize = 0x744_6270;
/// The time scale the world's clock is stepped by (f32).
const SCALE: usize = 0x6df_5b80;
/// The longest step the title counts, in seconds.
const LONGEST: f64 = 1.0 / 15.0;
/// How far from 1 the speed may be.
const OFF: f64 = 0.02;
/// The seconds a window must have measured for a figure.
const ENOUGH: f64 = 1.0;
/// The seconds a window must have measured to count for the warning.
const JUDGED: f64 = 4.0;
/// The draws a frame, over the last second, from which the world is drawn:
/// menus and loading screens have under a hundred, the world a thousand and
/// more, a small room less.
const WORLD_DRAWS: u32 = 300;

/// The clocks at one moment.
#[derive(Clone, Copy, PartialEq)]
struct Reading {
    /// The performance counter as they last stepped.
    at: u64,
    /// The world's clock: its time in ms, its steps, its last step in seconds.
    world: (u32, u32, f32),
    /// The interface's steps.
    interface: u32,
    scale: f32,
}

/// What a slice was.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Slice {
    /// The game's seconds in it: at full speed, to be measured.
    Played(f64),
    NoWorld,
    Paused,
    SlowMotion,
    LongFrame,
}

/// The slice between two readings, `real` seconds apart on the counter.
fn slice(before: &Reading, after: &Reading, real: f64) -> Slice {
    let steps = after.world.1.wrapping_sub(before.world.1);
    let normal = |r: &Reading| (r.scale - 1.0).abs() < 1e-3;
    if steps < after.interface.wrapping_sub(before.interface) {
        Slice::Paused
    } else if !normal(before) || !normal(after) {
        Slice::SlowMotion
    } else if real > f64::from(steps) * LONGEST || f64::from(after.world.2) > LONGEST - 1e-4 {
        Slice::LongFrame
    } else {
        Slice::Played(f64::from(after.world.0.wrapping_sub(before.world.0)) / 1000.0)
    }
}

/// The seconds of a window: played (real, and the game's in them), and
/// left out.
#[derive(Default)]
struct Window {
    real: f64,
    game: f64,
    no_world: f64,
    paused: f64,
    slow: f64,
    long: f64,
}

impl Window {
    fn add(&mut self, slice: Slice, real: f64) {
        match slice {
            Slice::Played(game) => {
                self.real += real;
                self.game += game;
            }
            Slice::NoWorld => self.no_world += real,
            Slice::Paused => self.paused += real,
            Slice::SlowMotion => self.slow += real,
            Slice::LongFrame => self.long += real,
        }
    }

    /// The game's seconds per real second, if enough was measured.
    fn speed(&self) -> Option<f64> {
        (self.real >= ENOUGH).then(|| self.game / self.real)
    }

    /// The parts left out, as the line names them; empty if none was.
    fn left_out(&self) -> String {
        [
            (self.no_world, "no world drawn"),
            (self.paused, "paused"),
            (self.slow, "slow motion"),
            (self.long, "frames over 66.7 ms"),
        ]
        .iter()
            .filter(|(seconds, _)| *seconds >= 0.05)
            .map(|(seconds, what)| format!("{what} {seconds:.1} s"))
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// The window's line, with the frames a second and the cap.
    fn line(&self, fps: f64, cap: u32) -> String {
        let speed = self.speed().map_or("not measured".to_owned(), |s| format!("{s:.2}"));
        let cap = if cap == 0 { "no cap".to_owned() } else { format!("cap {cap}") };
        let left_out = match self.left_out() {
            parts if parts.is_empty() => parts,
            parts => format!(" (left out: {parts})"),
        };
        format!("game speed {speed} at {fps:.1} fps, {cap}{left_out}")
    }
}

/// The windows so far.
#[derive(Default)]
struct History {
    /// Windows in a row that were too far from 1, of those long enough
    /// ([`JUDGED`]); the others neither count nor end the row.
    off: u32,
    /// The last window gave no figure, and its line said so.
    unmeasured: bool,
}

impl History {
    /// Whether a window of this speed over `real` measured seconds gets a
    /// line (a run of windows with no figure gets one), and whether it is the
    /// second in a row too far off.
    fn next(&mut self, speed: Option<f64>, real: f64) -> (bool, bool) {
        let Some(speed) = speed else {
            return (!std::mem::replace(&mut self.unmeasured, true), false);
        };
        self.unmeasured = false;
        if real < JUDGED {
            return (true, false);
        }
        self.off = if (speed - 1.0).abs() > OFF { self.off + 1 } else { 0 };
        (true, self.off == 2)
    }
}

/// The watch's readings.
pub(super) struct Watch {
    base: usize,
    /// The performance counter's counts a second.
    hz: f64,
    last: Option<Reading>,
    window: Window,
    history: History,
}

impl Watch {
    /// For the title's image at `base`, which must be of this build.
    pub(super) fn new(base: usize) -> Self {
        let mut hz = 0i64;
        // SAFETY: writes our word; it cannot fail on the Windows we run on.
        unsafe { windows_sys::Win32::System::Performance::QueryPerformanceFrequency(&mut hz) };
        Self { base, hz: hz.max(1) as f64, last: None, window: Window::default(), history: History::default() }
    }

    fn read(&self) -> Reading {
        // SAFETY: the title's data, mapped while its image is; a word the
        // title writes whole.
        let at = unsafe { std::ptr::read_volatile((self.base + STEPPED_AT) as *const u64) };
        Reading {
            at,
            world: clock(self.base, WORLD),
            interface: clock(self.base, INTERFACE).1,
            scale: f32_at(self.base, SCALE),
        }
    }

    /// A reading not taken in the middle of the title's update: the same
    /// twice, a millisecond apart. `None` if none was in a few tries.
    fn settled(&self) -> Option<Reading> {
        let mut last = self.read();
        for _ in 0..5 {
            std::thread::sleep(Duration::from_millis(1));
            let now = self.read();
            if now == last {
                return Some(now);
            }
            last = now;
        }
        None
    }

    /// Adds the time since the last slice to the window.
    pub(super) fn slice(&mut self) {
        let Some(now) = self.settled() else { return };
        // Nothing before the clocks' first step.
        if now.at == 0 {
            return;
        }
        if let Some(last) = self.last
            && now.at > last.at
        {
            let real = (now.at - last.at) as f64 / self.hz;
            let kind = match slice(&last, &now, real) {
                Slice::Paused => Slice::Paused,
                _ if wool_gpu::overlay::perf::draws() < WORLD_DRAWS => Slice::NoWorld,
                kind => kind,
            };
            self.window.add(kind, real);
        }
        self.last = Some(now);
    }

    /// Ends the window: its line, and the warning.
    pub(super) fn window(&mut self, fps: f64, cap: u32) {
        let window = std::mem::take(&mut self.window);
        let speed = window.speed();
        let (say, warn) = self.history.next(speed, window.real);
        if say {
            tracing::info!("{}", window.line(fps, cap));
        }
        if let (true, Some(speed)) = (warn, speed) {
            tracing::warn!(
                "game speed: the game runs {:.1}% {} in two windows of the world in a row (it should be 1.00)",
                (speed - 1.0).abs() * 100.0,
                if speed > 1.0 { "fast" } else { "slow" }
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reading(ms: u32, steps: u32, last: f32, interface: u32, scale: f32) -> Reading {
        Reading { at: 0, world: (ms, steps, last), interface, scale }
    }

    #[test]
    fn a_slice_is_measured_only_at_full_speed() {
        let before = reading(1000, 10, 0.017, 20, 1.0);
        assert_eq!(slice(&before, &reading(1100, 16, 0.017, 26, 1.0), 0.1), Slice::Played(0.1));
        // The interface went on alone, all through or for a part of it.
        assert_eq!(slice(&before, &reading(1000, 10, 0.017, 26, 1.0), 0.1), Slice::Paused);
        assert_eq!(slice(&before, &reading(1050, 13, 0.017, 26, 1.0), 0.1), Slice::Paused);
        // Slow at its end, or still at its start.
        assert_eq!(slice(&before, &reading(1050, 16, 0.008, 26, 0.5), 0.1), Slice::SlowMotion);
        assert_eq!(slice(&reading(1000, 10, 0.008, 20, 0.5), &reading(1100, 16, 0.017, 26, 1.0), 0.1), Slice::SlowMotion);
        // A frame the title counted as 1/15 s: longer than its steps can hold, or the last one.
        assert_eq!(slice(&before, &reading(1084, 12, 0.017, 22, 1.0), 0.25), Slice::LongFrame);
        assert_eq!(slice(&before, &reading(1100, 13, 0.066_666_67, 23, 1.0), 0.12), Slice::LongFrame);
        // The clock's words wrap.
        assert_eq!(slice(&reading(u32::MAX - 49, u32::MAX, 0.017, 5, 1.0), &reading(50, 5, 0.017, 11, 1.0), 0.1), Slice::Played(0.1));
    }

    #[test]
    fn the_line_says_the_speed_and_what_was_left_out() {
        let mut w = Window::default();
        w.add(Slice::Played(5.0), 5.0);
        assert_eq!(w.line(59.94, 60), "game speed 1.00 at 59.9 fps, cap 60");
        w.add(Slice::Paused, 1.2);
        w.add(Slice::LongFrame, 0.1);
        w.add(Slice::SlowMotion, 0.01);
        assert_eq!(w.line(40.0, 40), "game speed 1.00 at 40.0 fps, cap 40 (left out: paused 1.2 s, frames over 66.7 ms 0.1 s)");
        let mut w = Window::default();
        w.add(Slice::Played(0.6), 0.5);
        w.add(Slice::SlowMotion, 4.5);
        assert_eq!(w.line(30.0, 0), "game speed not measured at 30.0 fps, no cap (left out: slow motion 4.5 s)");
        // Twice the speed is seen as that.
        let mut w = Window::default();
        w.add(Slice::Played(10.0), 5.0);
        assert_eq!(w.speed(), Some(2.0));
    }

    #[test]
    fn the_second_window_in_a_row_warns_once() {
        let mut h = History::default();
        assert_eq!(h.next(Some(1.015), 5.0), (true, false));
        assert_eq!(h.next(Some(1.03), 5.0), (true, false));
        // A window without a figure neither counts nor starts again.
        assert_eq!(h.next(None, 0.0), (true, false));
        assert_eq!(h.next(None, 0.0), (false, false));
        assert_eq!(h.next(Some(1.03), 5.0), (true, true));
        assert_eq!(h.next(Some(1.03), 5.0), (true, false));
        // One good window ends the row; slow counts as fast does.
        assert_eq!(h.next(Some(1.0), 5.0), (true, false));
        assert_eq!(h.next(Some(0.97), 5.0), (true, false));
        assert_eq!(h.next(Some(0.97), 5.0), (true, true));
    }

    /// The windows of one run around its load and its pauses, which warned
    /// twice: too little of each was measured to count. The game fast in
    /// play still warns, with such a window between.
    #[test]
    fn a_window_measured_for_a_moment_does_not_count() {
        let mut h = History::default();
        for (speed, real) in [(3.0, 1.2), (2.22, 2.5), (1.016, 4.8), (1.017, 4.9), (1.018, 2.7), (1.039, 1.1)] {
            assert_eq!(h.next(Some(speed), real), (true, false), "{speed}");
        }
        assert_eq!(h.next(Some(1.33), 5.0), (true, false));
        assert_eq!(h.next(Some(1.0), 1.5), (true, false));
        assert_eq!(h.next(Some(1.33), 4.2), (true, true));
    }

    #[test]
    fn the_time_with_no_world_drawn_is_left_out() {
        let mut w = Window::default();
        w.add(Slice::NoWorld, 5.0);
        assert_eq!(w.line(30.0, 30), "game speed not measured at 30.0 fps, cap 30 (left out: no world drawn 5.0 s)");
    }
}
