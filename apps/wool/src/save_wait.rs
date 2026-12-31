// SPDX-License-Identifier: GPL-3.0-or-later
//! How long a save waits for its memory: as long as at 30 frames a second, at any frame rate.
//!
//! Before the title saves, loads or keeps a photo it asks for a buffer that comes when there is room,
//! and looks for it once a frame. After 100 frames it gives up and the save fails as the title has
//! it fail; nothing has been written then. 100 frames are 3.3 s at the console's 30 frames a second
//! and 1.25 s at 80.
//!
//! What is done about it is as little as can be: when the title is about to give up
//! (`gave_up_q`, asked once a frame) before the 3.3 s are over by its own clock, it is told "not yet",
//! which is what it was told the frame before. Nothing else changes:
//! - the title's request, its deadline (still a count of frames) and its buffer are its own; nothing
//!   of the title's is written;
//! - it never gives up earlier than it would by itself, and at 30 frames a second or fewer it does so
//!   in the same frame, since the 3.3 s are over by then;
//! - by its own clock it never waits longer than 30 frames a second would have it wait. That clock
//!   counts a frame as 1/15 s at most, so it falls behind the PC's in a hitch, and it stands still
//!   with the count of frames in the pause menu. The real limit is therefore the title's own deadline
//!   and 3.3 s more by the PC's clock: the first question after that is the title's to answer;
//! - no save is made that the title could not have made: it takes the same way through the same steps
//!   as on a console whose memory came after 2 s. What goes into the save is gathered after the first
//!   buffer has come, and the second one is only for packing what was gathered.
//!
//! `WOOL_SAVE_WAIT=0` leaves the title alone. The log names every request that was held past the
//! title's own deadline, with both times, and every one that was given up. A save asks for two
//! buffers one after the other, and each has a wait of its own.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use wool_game::hooks::SaveWait;

/// The frames a second the title's count of frames was written for.
const CONSOLE_RATE: u64 = 30;
/// Requests kept at once. The title has four places that ask with a deadline, one of them for up to
/// sixteen buffers; past it the oldest is forgotten, which leaves it to the title.
const MOST: usize = 32;
/// How often a held request is looked at, and the silence after the title's last question that the
/// log speaks of. The title does not ask again once it has its memory, but a hitch is silent too.
const LOOK: Duration = Duration::from_millis(250);
const SILENCE: Duration = Duration::from_secs(1);

/// `buffer_ask_q` and `buffer_gave_up_q` as they were.
static ASK: AtomicUsize = AtomicUsize::new(0);
static GAVE_UP: AtomicUsize = AtomicUsize::new(0);
static TITLE: OnceLock<(SaveWait, usize)> = OnceLock::new();

/// The title's clock as its counts of frames and of milliseconds go: both stepped in the same place,
/// once a frame, and not while the title is paused.
#[derive(Clone, Copy, Debug)]
struct Clock {
    frames: u32,
    ms: u32,
}

fn clock() -> Option<Clock> {
    let (t, base) = TITLE.get()?;
    // SAFETY: two globals of the mapped image this table is for (`install`).
    let read = |rva: usize| unsafe { ((base + rva) as *const u32).read_volatile() };
    Some(Clock { frames: read(t.frames), ms: read(t.ms) })
}

/// A request with a deadline.
struct Wait {
    /// The title's handle, and the deadline it wrote beside it: together they name the request.
    handle: usize,
    deadline: u32,
    bytes: u64,
    asked_ms: u32,
    /// How long it may wait, in the title's milliseconds.
    allowed: u32,
    held: Option<Held>,
}

#[derive(Clone, Copy)]
struct Held {
    since: Instant,
    /// How long it had waited when the title would have given up, and at its last question.
    title_ms: u32,
    last_ms: u32,
    last: Instant,
    /// Whether the log has spoken of the silence since `last`. No more than that: the request stays.
    told: bool,
}

impl Held {
    /// Whether the title has not asked for [`SILENCE`] and the log is to say so, once a silence.
    fn silent(&mut self, now: Instant) -> bool {
        let silent = !self.told && now.saturating_duration_since(self.last) >= SILENCE;
        self.told |= silent;
        silent
    }
}

/// The milliseconds `frames` frames are at the console's rate.
fn allowed(frames: u32) -> u32 {
    (u64::from(frames) * 1000 / CONSOLE_RATE).min(i32::MAX as u64) as u32
}

impl Wait {
    /// Whether the title, which asks at `clock`, is to be told "not yet" where it would give up.
    fn holds(&mut self, clock: Clock, now: Instant) -> bool {
        // (The title's own question: `cmp [count], deadline; jbe`.)
        if clock.frames <= self.deadline {
            return false;
        }
        let waited = clock.ms.wrapping_sub(self.asked_ms);
        if waited >= self.allowed {
            return false;
        }
        let held = self.held.get_or_insert(Held { since: now, title_ms: waited, last_ms: waited, last: now, told: false });
        if now.saturating_duration_since(held.since) >= Duration::from_millis(u64::from(self.allowed)) {
            return false;
        }
        (held.last_ms, held.last, held.told) = (waited, now, false);
        true
    }
}

static WAITS: Mutex<Vec<Wait>> = Mutex::new(Vec::new());

fn waits() -> MutexGuard<'static, Vec<Wait>> {
    WAITS.lock().unwrap_or_else(PoisonError::into_inner)
}

fn find(waits: &[Wait], handle: usize, deadline: u32) -> Option<usize> {
    waits.iter().position(|w| (w.handle, w.deadline) == (handle, deadline))
}

fn keep(waits: &mut Vec<Wait>, wait: Wait) {
    // A handle has one request at a time: what it asked for before is over.
    waits.retain(|w| w.handle != wait.handle);
    if waits.len() >= MOST {
        waits.remove(0);
    }
    waits.push(wait);
}

/// In place of `buffer_ask_q(handle, bytes, kind, category, frames)`: the function as it was, and
/// where it wrote a deadline (`frames` not 0), when that was. (The last three are a byte, a word and a
/// dword; the registers go on as they came.)
extern "system" fn asks(handle: *mut u32, bytes: u64, kind: u64, category: u64, frames: u64) -> u64 {
    // SAFETY: the function as it was, of this signature.
    let original: extern "system" fn(*mut u32, u64, u64, u64, u64) -> u64 =
        unsafe { std::mem::transmute(ASK.load(Ordering::Acquire)) };
    let answer = original(handle, bytes, kind, category, frames);
    let frames = frames as u32;
    if frames != 0
        && let Some(clock) = clock()
    {
        // SAFETY: the handle's second dword, which the function just wrote.
        let deadline = unsafe { handle.add(1).read() };
        let wait =
            Wait { handle: handle as usize, deadline, bytes, asked_ms: clock.ms, allowed: allowed(frames), held: None };
        keep(&mut waits(), wait);
    }
    answer
}

/// In place of `buffer_gave_up_q(handle)`: 1 once the title gives up on the request, which the
/// function then lets go; 0 while it waits, or where there is no deadline. Answered 0 without the
/// function only where the function would answer 1 and [`Wait::holds`].
extern "system" fn gives_up(handle: *mut u32) -> u8 {
    // SAFETY: the title's handle: two dwords, the second the deadline.
    let deadline = unsafe { handle.add(1).read() };
    if deadline != 0
        && let Some(clock) = clock()
    {
        let mut waits = waits();
        if let Some(i) = find(&waits, handle as usize, deadline) {
            let first = waits[i].held.is_none();
            // (The thread that spoke of a silence is gone.)
            let watched = waits[i].held.is_some_and(|h| !h.told);
            if waits[i].holds(clock, Instant::now()) {
                let (bytes, allowed) = (waits[i].bytes, waits[i].allowed);
                drop(waits);
                if first {
                    tracing::info!(
                        bytes,
                        at_most_ms = allowed,
                        "save: its memory is not there and the title would give up now; it waits as long as at 30 frames a second"
                    );
                }
                if !watched {
                    watch(handle as usize, deadline, bytes);
                }
                return 0;
            }
        }
    }
    // SAFETY: the function as it was, of this signature.
    let original: extern "system" fn(*mut u32) -> u8 = unsafe { std::mem::transmute(GAVE_UP.load(Ordering::Acquire)) };
    let gave_up = original(handle);
    if gave_up != 0 {
        let mut waits = waits();
        if let Some(i) = find(&waits, handle as usize, deadline) {
            let w = waits.remove(i);
            drop(waits);
            let waited_ms = clock().map_or(0, |c| c.ms.wrapping_sub(w.asked_ms));
            tracing::warn!(
                bytes = w.bytes,
                waited_ms,
                title_ms = w.held.map_or(waited_ms, |h| h.title_ms),
                "save: its memory did not come and the title gave up (title_ms: when it would have by itself)"
            );
        }
    }
    gave_up
}

/// Has a thread say when the title has stopped asking for a held request. It only looks: whether the
/// memory came or the step that asks stands still is not known, so the request is left as it is, and
/// if the title asks again it is held for what is left of its time. (One that came harms nothing by
/// staying: the next request of its handle takes its place.)
fn watch(handle: usize, deadline: u32, bytes: u64) {
    let looks = move || {
        loop {
            std::thread::sleep(LOOK);
            let mut waits = waits();
            // Given up (said there), or asked for anew.
            let Some(i) = find(&waits, handle, deadline) else { return };
            let Some(h) = waits[i].held.as_mut() else { return };
            if !h.silent(Instant::now()) {
                continue;
            }
            let h = *h;
            drop(waits);
            tracing::info!(
                bytes,
                waited_ms = h.last_ms,
                title_ms = h.title_ms,
                "save: its memory was waited for past the title's own deadline and is not asked for again for a second: \
                 it came, or the step stands still (title_ms: when the title would have given up)"
            );
            return;
        }
    };
    if let Err(e) = std::thread::Builder::new().name("wool-save-wait".into()).spawn(looks) {
        tracing::warn!(error = %e, "save: when its memory is no longer asked for is not said");
    }
}

/// Places the two detours, both or neither. Call before the title runs.
pub fn install(blake3_hex: &str, base: usize) {
    if !crate::vehfree::on(std::env::var("WOOL_SAVE_WAIT").ok().as_deref(), true) {
        tracing::info!("hook: a save's wait for its memory is left to the title (WOOL_SAVE_WAIT=0)");
        return;
    }
    let Some(t) = wool_game::hooks::hooks(blake3_hex).and_then(|h| h.save_wait) else {
        tracing::warn!("hook: none for this build (a save's wait for its memory)");
        return;
    };
    for (rva, code) in t.guards {
        // SAFETY: the image is mapped at `base`; the table is for this exact image.
        if unsafe { std::slice::from_raw_parts((base + rva) as *const u8, code.len()) } != *code {
            tracing::warn!("hook: title+{rva:#x} is not the code the table names: a save's wait is left to the title");
            return;
        }
    }
    let _ = TITLE.set((t, base));
    // The question last: until it is there, a request that was noted changes nothing.
    for (f, hook, original) in [(t.ask, asks as *const () as usize, &ASK), (t.gave_up, gives_up as *const () as usize, &GAVE_UP)] {
        // SAFETY: the table is for this image, both functions compared whole above, and no title
        // code runs yet.
        if let Err(e) = unsafe { wool_loader::detour(base + f.rva, f.entry, f.rip_relative, hook, original) } {
            tracing::warn!("hook: title+{:#x} not placed: {e}; a save's wait is left to the title", f.rva);
            return;
        }
    }
    tracing::info!("hook: a save waits for its memory as long as at 30 frames a second (title+{:#x}; WOOL_SAVE_WAIT)", t.gave_up.rva);
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAMES: u32 = 100;

    fn wait(at: Clock) -> Wait {
        Wait { handle: 8, deadline: at.frames.wrapping_add(FRAMES), bytes: 1, asked_ms: at.ms, allowed: allowed(FRAMES), held: None }
    }

    /// The title's clock `frame` frames after `from`, at `rate` a second.
    fn after(from: Clock, frame: u32, rate: u32) -> Clock {
        Clock { frames: from.frames.wrapping_add(frame), ms: from.ms.wrapping_add((u64::from(frame) * 1000 / u64::from(rate)) as u32) }
    }

    /// The frame the title gives up in at `rate`: by itself, and with the hook.
    fn frames_until(from: Clock, rate: u32) -> (u32, u32) {
        let (mut w, start) = (wait(from), Instant::now());
        let deadline = w.deadline;
        let alone = (1..).find(|&f| after(from, f, rate).frames > deadline).unwrap();
        let hooked = (1..)
            .find(|&f| {
                let clock = after(from, f, rate);
                let now = start + Duration::from_micros(u64::from(f) * 1_000_000 / u64::from(rate));
                clock.frames > deadline && !w.holds(clock, now)
            })
            .unwrap();
        (alone, hooked)
    }

    #[test]
    fn at_30_frames_a_second_and_under_the_title_gives_up_in_its_own_frame() {
        let from = Clock { frames: 5_000, ms: 70_000 };
        for rate in [5, 15, 20, 24, 29, 30] {
            assert_eq!(frames_until(from, rate), (FRAMES + 1, FRAMES + 1), "{rate}");
        }
    }

    #[test]
    fn above_it_waits_the_same_time_and_no_longer() {
        let from = Clock { frames: 5_000, ms: 70_000 };
        for rate in [40, 60, 80, 120, 240] {
            let (alone, hooked) = frames_until(from, rate);
            assert_eq!(alone, FRAMES + 1);
            let ms = u64::from(hooked) * 1000 / u64::from(rate);
            assert!((3_333..=3_333 + 1_000 / u64::from(rate) + 1).contains(&ms), "{rate}: {ms} ms");
        }
    }

    #[test]
    fn while_the_title_would_wait_by_itself_it_is_left_alone() {
        let from = Clock { frames: 10, ms: 0 };
        let mut w = wait(from);
        for frame in 0..=FRAMES {
            assert!(!w.holds(after(from, frame, 80), Instant::now()), "the function as it was answers");
        }
        assert!(w.held.is_none());
        assert!(w.holds(after(from, FRAMES + 1, 80), Instant::now()));
        assert_eq!(w.held.unwrap().title_ms, 1_262);
    }

    #[test]
    fn a_clock_that_stands_still_ends_on_the_pcs() {
        let from = Clock { frames: 10, ms: 0 };
        let (mut w, start) = (wait(from), Instant::now());
        let stands = after(from, FRAMES + 1, 80);
        assert!(w.holds(stands, start));
        assert!(w.holds(stands, start + Duration::from_millis(3_332)));
        assert!(!w.holds(stands, start + Duration::from_millis(3_333)));
    }

    #[test]
    fn a_silence_is_told_and_the_request_stays() {
        let from = Clock { frames: 10, ms: 0 };
        let (mut list, start) = (Vec::new(), Instant::now());
        keep(&mut list, wait(from));
        let deadline = list[0].deadline;
        let at = |ms| start + Duration::from_millis(ms);
        let late = after(from, FRAMES + 1, 80);
        assert!(list[0].holds(late, start));
        assert!(!list[0].held.as_mut().unwrap().silent(at(999)));
        assert!(list[0].held.as_mut().unwrap().silent(at(1_500)));
        assert!(!list[0].held.as_mut().unwrap().silent(at(1_750)), "said once");

        // A hitch of 1.5 s is a frame of 1/15 s to the title: it asks again, with time left.
        let i = find(&list, 8, deadline).expect("not taken for one that came");
        let again = Clock { frames: late.frames + 1, ms: late.ms + 66 };
        assert!(list[i].holds(again, at(1_800)));
        let held = list[i].held.unwrap();
        assert_eq!((held.title_ms, held.last_ms, held.told), (1_262, 1_328, false));
        assert!(list[i].held.as_mut().unwrap().silent(at(2_800)), "the next silence is told too");

        // Its time is over: the title answers, and the request is there for the line that says so.
        assert!(!list[i].holds(again, at(3_333)));
        assert_eq!(find(&list, 8, deadline), Some(i));
    }

    #[test]
    fn both_counts_may_wrap() {
        // The milliseconds wrap within the wait; the deadline is past the wrap of neither.
        let from = Clock { frames: 7, ms: u32::MAX - 1_000 };
        let (alone, hooked) = frames_until(from, 80);
        assert_eq!((alone, hooked), (101, 267));
        assert_eq!(allowed(u32::MAX), i32::MAX as u32);
    }

    #[test]
    fn a_handle_asked_for_again_is_a_new_request_and_the_list_stays_short() {
        let mut list = Vec::new();
        let of = |handle, deadline| Wait { handle, deadline, ..wait(Clock { frames: 0, ms: 0 }) };
        keep(&mut list, of(1, 100));
        keep(&mut list, of(1, 300));
        assert_eq!(find(&list, 1, 100), None, "left to the title");
        assert_eq!(find(&list, 1, 300), Some(0));
        for handle in 2..100 {
            keep(&mut list, of(handle, 100));
        }
        assert_eq!(list.len(), MOST);
        assert_eq!((find(&list, 1, 300), find(&list, 99, 100)), (None, Some(MOST - 1)));
    }
}
