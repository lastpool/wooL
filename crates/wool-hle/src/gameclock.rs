//! The title's game clocks against the real one: the game's speed in the log
//! ([`speed`]), and every clock in full with `WOOL_GAME_CLOCK=1`.
//!
//! The title steps nine clocks once a frame (`0x22264d0`), each by
//! `0x2226040`: the real time since the last step (QueryPerformanceCounter),
//! raised to the least step (1 / the cap, `0x6849844`, which the display
//! apply makes from the cap) and lowered to 1/15 s for seven of them, times
//! a time scale. So a frame shorter than 1 / the cap counts as a whole least
//! step and the game runs ahead of the real clock; at a cap of 60 with
//! frames of about 33 ms it should not. Each clock: +0 the game time in ms
//! (u32), +4 its steps (u32), +0xC the last step in seconds (f32).
//!
//! With `WOOL_GAME_CLOCK=1`, every five seconds a line says, for each clock, the game time it went
//! through per real second, its steps and its last step, with the frames
//! begun (the title's origin events), the least step and the time scales.
//! The addresses are this build's: the step's first bytes are compared
//! first, and nothing is read where they differ. A thread of ours reads a
//! few words of the title's data ten times a second; the title's threads
//! are not touched.
//!
//! While the title's own pause menu is open, five clocks take no step
//! (one run: 20 s of none) and four go on, among them the first, the
//! interface's: [`steps`] gives the world's and the interface's, which tell
//! a paused title from a running one (`F1` pausing it, `gameinput::pause`).

mod speed;

use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// The clock step (`0x2226040`) and its first bytes, which also name the
/// least step's address (`vmovss xmm4, [rip+..]` at +0x1A).
const STEP: usize = 0x222_6040;
const STEP_BYTES: [u8; 34] = [
    0x45, 0x84, 0xc9, 0x74, 0x51, 0xc5, 0xfa, 0x10, 0x1d, 0x73, 0x3e, 0xf3, 0x03, 0x80, 0x3d, 0x6c, 0xdc, 0x22,
    0x05, 0x00, 0xc5, 0xe2, 0x5d, 0xc1, 0x74, 0x42, 0xc5, 0xfa, 0x10, 0x25, 0xe2, 0x37, 0x62, 0x04,
];
/// The least step (f32 seconds), the byte that has the step raise to it,
/// and the time scales the update takes the largest or least of (seven f32).
const LEAST_STEP: usize = 0x684_9844;
const LEAST_FLAG: usize = 0x745_3cc0;
const SCALES: usize = 0x6dd_88f0;
/// The clocks, in the order the update steps them.
const CLOCKS: [usize; 9] =
    [0xab5_d010, 0xabb_ef40, 0x74f_a558, 0xa94_3768, 0x856_c6b4, 0xa94_3788, 0xa95_8358, 0xa95_8380, 0xab7_3138];
const EVERY: Duration = Duration::from_secs(5);
/// The world's clock, one of the five that stop while the title is
/// paused, and the interface's, which steps every frame, paused or not.
const WORLD: usize = 0xabb_ef40;
const INTERFACE: usize = 0xab5_d010;

/// Whether the title's clock step is where this build has it.
fn this_build(base: usize) -> bool {
    // SAFETY: the title's code, mapped at `base` for the whole run.
    let code = unsafe { std::slice::from_raw_parts((base + STEP) as *const u8, STEP_BYTES.len()) };
    code == STEP_BYTES
}

/// The steps the world's clock and the interface's have taken, once the
/// title's image is there and of this build (`None` otherwise).
pub fn steps() -> Option<(u32, u32)> {
    static BASE: OnceLock<Option<usize>> = OnceLock::new();
    let base = match BASE.get() {
        Some(base) => (*base)?,
        None => {
            let base = crate::runtime::main_image()?;
            (*BASE.get_or_init(|| this_build(base).then_some(base)))?
        }
    };
    Some((clock(base, WORLD).1, clock(base, INTERFACE).1))
}

/// Starts the watch: the game's speed, and every clock if `WOOL_GAME_CLOCK`
/// asks for it. The layer is given [`steps`], to know a paused title.
pub fn start() {
    wool_gpu::title_clocks_with(steps);
    let every_clock = on(std::env::var("WOOL_GAME_CLOCK").ok().as_deref());
    if let Err(error) = std::thread::Builder::new().name("wool-game-clock".into()).spawn(move || watch(every_clock)) {
        tracing::warn!(%error, "game clock: the watch could not start");
    }
}

/// Set and not `0`, `off`, `false` or `no`.
fn on(value: Option<&str>) -> bool {
    let Some(value) = value.map(str::trim).filter(|v| !v.is_empty()) else { return false };
    !matches!(value.to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no")
}

/// A clock's game time in ms, its steps, its last step in seconds.
fn clock(base: usize, rva: usize) -> (u32, u32, f32) {
    let at = base + rva;
    // SAFETY: the title's data, mapped while its image is; words the title
    // writes whole, read as they are.
    unsafe {
        (
            std::ptr::read_volatile(at as *const u32),
            std::ptr::read_volatile((at + 4) as *const u32),
            std::ptr::read_volatile((at + 0xC) as *const f32),
        )
    }
}

fn f32_at(base: usize, rva: usize) -> f32 {
    // SAFETY: as in `clock`.
    unsafe { std::ptr::read_volatile((base + rva) as *const f32) }
}

fn watch(every_clock: bool) {
    let base = loop {
        if let Some(base) = crate::runtime::main_image() {
            break base;
        }
        std::thread::sleep(Duration::from_millis(500));
    };
    if !this_build(base) {
        tracing::warn!("game clock: the title's clock step is not where this build has it; the game's speed is not read");
        return;
    }
    if every_clock {
        tracing::info!("game clock: a line every 5 s with the title's game clocks against the real one (WOOL_GAME_CLOCK)");
    }
    let mut speed = speed::Watch::new(base);
    let mut then = Instant::now();
    let mut frames = wool_gpu::frame::current();
    let mut clocks = CLOCKS.map(|rva| clock(base, rva));
    loop {
        while then.elapsed() < EVERY {
            std::thread::sleep(speed::SLICE);
            speed.slice();
        }
        let now = Instant::now();
        let real = now.duration_since(then).as_secs_f64();
        let frames_now = wool_gpu::frame::current();
        let begun = frames_now.wrapping_sub(frames);
        speed.window(begun as f64 / real, wool_gpu::frame::cap());
        if every_clock {
            let clocks_now = CLOCKS.map(|rva| clock(base, rva));
            every_clock_line(base, real, begun, &clocks, &clocks_now);
            clocks = clocks_now;
        }
        (then, frames) = (now, frames_now);
    }
}

/// The line of every clock over `real` seconds with `begun` frames.
fn every_clock_line(base: usize, real: f64, begun: u64, clocks: &[(u32, u32, f32); 9], clocks_now: &[(u32, u32, f32); 9]) {
    let least = f32_at(base, LEAST_STEP);
    // SAFETY: as in `clock`.
    let flag = unsafe { std::ptr::read_volatile((base + LEAST_FLAG) as *const u8) };
    let scales: Vec<String> = (0..7).map(|i| format!("{:.2}", f32_at(base, SCALES + 4 * i))).collect();
    let each: Vec<String> = CLOCKS
        .iter()
        .zip(clocks.iter().zip(clocks_now.iter()))
        .map(|(rva, (before, after))| line_of(*rva, real, *before, *after))
        .collect();
    tracing::info!(
        "game clock over {real:.2} s: {begun} frames begun ({:.1} a second); least step {:.2} ms (cap {:.0}), \
         raise flag {flag}; time scales {}; clocks, game seconds per real second (steps, last step ms): {}",
        begun as f64 / real,
        least * 1000.0,
        if least > 0.0 { 1.0 / least } else { 0.0 },
        scales.join(" "),
        each.join(", ")
    );
}

/// One clock's part of the line.
fn line_of(rva: usize, real: f64, before: (u32, u32, f32), after: (u32, u32, f32)) -> String {
    let game = f64::from(after.0.wrapping_sub(before.0)) / 1000.0;
    let steps = after.1.wrapping_sub(before.1);
    format!("{rva:#x} {:.3} ({steps}, {:.1})", game / real, after.2 * 1000.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_switch_and_a_clock_s_part() {
        assert!(!on(None));
        assert!(!on(Some(" ")));
        assert!(!on(Some("0")));
        assert!(!on(Some("Off")));
        assert!(on(Some("1")));
        assert_eq!(line_of(0xab5_d010, 5.0, (1000, 10, 0.0), (6500, 160, 0.0333)), "0xab5d010 1.100 (150, 33.3)");
        assert_eq!(line_of(0x10, 5.0, (u32::MAX - 999, 0, 0.0), (4000, 150, 0.0)), "0x10 1.000 (150, 0.0)");
    }
}
