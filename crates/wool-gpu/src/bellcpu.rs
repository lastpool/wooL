//! The bell's CPU time (`crate::uniformblock`), with `WOOL_CARD_TIMES`: what
//! the binds of stages with a uniform block cost on the threads that record
//! (not in a submission's "preparing": `crate::submitzones` times that), and
//! what its copies of constants into scratch memory cost and where their
//! fills run. One in [`EVERY`] of each thread's binds and copies is timed,
//! and the line scales them up; counts are of every one.
//!
//! Nothing is timed or counted without the switch.

use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

/// One bind (and one copy) in this many of a thread's is timed.
const EVERY: u32 = 16;

const KINDS: usize = crate::uniformblock::KIND_COUNT;

/// Of a timed stage bind ([`stage`], [`part`]): the bind's whole time, and
/// of it the block's dwords worked out, the block's write and its constant
/// views bound as root views.
pub(crate) const WHOLE: usize = 1;
pub(crate) const DWORDS: usize = 2;
pub(crate) const WRITE: usize = 3;
pub(crate) const VIEWS: usize = 4;

/// Since the last line, per kind (`crate::uniformblock::kind`): stage binds
/// timed, then nanoseconds by [`WHOLE`], [`DWORDS`], [`WRITE`], [`VIEWS`].
static BOUND: [[AtomicU64; 5]; KINDS] = [const { [const { AtomicU64::new(0) }; 5] }; KINDS];

/// Since the last line, of the copies into scratch memory: copies timed and
/// nanoseconds in all, in the scratch memory's taking, in the deferred fill's
/// noting; the reservations' checks timed and their nanoseconds; then every
/// copy whose fill was held for the list's close, and every one left to the
/// submission.
static COPIES: [AtomicU64; 8] = [const { AtomicU64::new(0) }; 8];
const C_TIMED: usize = 0;
const C_WHOLE: usize = 1;
const C_SCRATCH: usize = 2;
const C_DEFER: usize = 3;
const C_REGIONS: usize = 4;
const C_REGIONS_NS: usize = 5;
const C_HELD: usize = 6;
const C_LEFT: usize = 7;

/// Since the last line, the fills a list held for its close
/// (`crate::fillclose`: tables' constant views, the bell's copies among them),
/// run at the close and, for a list that came to a submission without one,
/// by the submission: fills, bytes and nanoseconds of each.
static CLOSED: [AtomicU64; 6] = [const { AtomicU64::new(0) }; 6];

thread_local! {
    /// This thread's binds with a block and copies, for [`EVERY`].
    static TICKS: Cell<(u32, u32)> = const { Cell::new((0, 0)) };
    /// Whether the reservations' check now runs inside a timed copy.
    static WATCHING: Cell<bool> = const { Cell::new(false) };
}

fn on() -> bool {
    crate::cardzones::times()
}

fn add(counter: &AtomicU64, n: u64) {
    counter.fetch_add(n, Ordering::Relaxed);
}

/// A timed stage bind's clock ([`stage`]): its whole time is counted when
/// it goes, however the bind ends.
pub(crate) struct StageClock {
    kind: usize,
    began: Instant,
}

impl Drop for StageClock {
    fn drop(&mut self) {
        let row = &BOUND[self.kind];
        add(&row[0], 1);
        add(&row[WHOLE], self.began.elapsed().as_nanos() as u64);
    }
}

/// A bind of a stage with a uniform block, of kind `kind`, begins: with the
/// switch, one in [`EVERY`] of the thread's is timed.
pub(crate) fn stage(kind: usize) -> Option<StageClock> {
    if !on() || kind >= KINDS {
        return None;
    }
    let (binds, copies) = TICKS.get();
    TICKS.set((binds.wrapping_add(1), copies));
    binds.is_multiple_of(EVERY).then(|| StageClock { kind, began: Instant::now() })
}

/// Part `part` ([`DWORDS`], [`WRITE`], [`VIEWS`]) of a timed bind of kind
/// `kind` ran from `since`.
pub(crate) fn part(kind: usize, part: usize, since: Instant) {
    if kind < KINDS && part < 5 {
        add(&BOUND[kind][part], since.elapsed().as_nanos() as u64);
    }
}

/// A copy of constants into scratch memory begins: with the switch, one in
/// [`EVERY`] of the thread's is timed (its start), and the reservations'
/// check inside it with it ([`regions`]).
pub(crate) fn copy_began() -> Option<Instant> {
    if !on() {
        return None;
    }
    let (binds, copies) = TICKS.get();
    TICKS.set((binds, copies.wrapping_add(1)));
    if !copies.is_multiple_of(EVERY) {
        return None;
    }
    WATCHING.set(true);
    Some(Instant::now())
}

/// A copy ended: with the switch, whether its fill was held for the list's
/// close; a timed one ([`copy_began`]), its scratch memory taken by `taken`
/// and its fill noted by `noted`.
pub(crate) fn copy_ended(held: bool, timed: Option<(Instant, Instant, Instant)>) {
    if !on() {
        return;
    }
    add(&COPIES[if held { C_HELD } else { C_LEFT }], 1);
    if let Some((began, taken, noted)) = timed {
        WATCHING.set(false);
        add(&COPIES[C_TIMED], 1);
        add(&COPIES[C_WHOLE], noted.duration_since(began).as_nanos() as u64);
        add(&COPIES[C_SCRATCH], taken.duration_since(began).as_nanos() as u64);
        add(&COPIES[C_DEFER], noted.duration_since(taken).as_nanos() as u64);
    }
}

/// A timed copy ([`copy_began`]) did not happen (no scratch memory).
pub(crate) fn copy_abandoned() {
    WATCHING.set(false);
}

/// The reservations' check of a fill held for the close
/// (`crate::regions::in_execute_read`): timed inside a timed copy.
pub(crate) fn regions<R>(check: impl FnOnce() -> R) -> R {
    if !WATCHING.get() {
        return check();
    }
    let began = Instant::now();
    let r = check();
    add(&COPIES[C_REGIONS], 1);
    add(&COPIES[C_REGIONS_NS], began.elapsed().as_nanos() as u64);
    r
}

/// A list's held fills ran (`closed`: at its close; else by the
/// submission): `fills` of `bytes` from `since`.
pub(crate) fn closed(closed: bool, fills: u64, bytes: u64, since: Instant) {
    let at = if closed { 0 } else { 3 };
    add(&CLOSED[at], fills);
    add(&CLOSED[at + 1], bytes);
    add(&CLOSED[at + 2], since.elapsed().as_nanos() as u64);
}

/// Whether held fills are timed ([`closed`]).
pub(crate) fn timing() -> bool {
    on()
}

/// With the frame line and the switch: the bell's CPU time since the last,
/// per frame.
pub(crate) fn line(frames: f64) {
    let bound = BOUND.each_ref().map(|row| row.each_ref().map(|c| c.swap(0, Ordering::Relaxed)));
    let copies = COPIES.each_ref().map(|c| c.swap(0, Ordering::Relaxed));
    let closed = CLOSED.each_ref().map(|c| c.swap(0, Ordering::Relaxed));
    if !on() || frames <= 0.0 {
        return;
    }
    tracing::info!("{}", words(&bound, &copies, &closed, crate::regions::known(), frames));
}

fn words(bound: &[[u64; 5]; KINDS], copies: &[u64; 8], closed: &[u64; 6], reservations: usize, frames: f64) -> String {
    let every = f64::from(EVERY);
    // A timed thing's average in µs; all of them a frame, scaled up, in ms.
    let each = |ns: u64, n: u64| if n == 0 { 0.0 } else { ns as f64 / 1e3 / n as f64 };
    let all = |ns: u64| ns as f64 * every / 1e6 / frames;
    let kinds = crate::uniformblock::KINDS
        .iter()
        .zip(bound)
        .map(|(name, row)| {
            format!(
                "{name} stages about {:.0} binds, {:.3} ms (a bind {:.2} µs, of it the block's dwords {:.2}, the \
                 block's write {:.2}, its constant views {:.2})",
                row[0] as f64 * every / frames,
                all(row[WHOLE]),
                each(row[WHOLE], row[0]),
                each(row[DWORDS], row[0]),
                each(row[WRITE], row[0]),
                each(row[VIEWS], row[0]),
            )
        })
        .collect::<Vec<_>>()
        .join("; ");
    let mb = |b: u64| b as f64 / 1e6 / frames;
    let ms = |ns: u64| ns as f64 / 1e6 / frames;
    format!(
        "the bell's CPU time on the recording threads (WOOL_CARD_TIMES), per frame, from 1 in {EVERY} of each thread's \
         binds and copies scaled up: {kinds}; copies of constants into scratch memory {:.0} ({:.0} of their fills \
         held for the list's close, {:.0} left to the submission), {:.3} ms (a copy {:.2} µs, of it taking scratch \
         memory {:.2}, noting its fill {:.2}; a check of the reservations {:.2} µs over {reservations} reservations); \
         fills held for a list's close {:.0} ({:.2} MB) run at the close in {:.3} ms, and by a submission for a list \
         not closed {:.0} ({:.2} MB) in {:.3} ms",
        (copies[C_HELD] + copies[C_LEFT]) as f64 / frames,
        copies[C_HELD] as f64 / frames,
        copies[C_LEFT] as f64 / frames,
        all(copies[C_WHOLE]),
        each(copies[C_WHOLE], copies[C_TIMED]),
        each(copies[C_SCRATCH], copies[C_TIMED]),
        each(copies[C_DEFER], copies[C_TIMED]),
        each(copies[C_REGIONS_NS], copies[C_REGIONS]),
        closed[0] as f64 / frames,
        mb(closed[1]),
        ms(closed[2]),
        closed[3] as f64 / frames,
        mb(closed[4]),
        ms(closed[5]),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_scales_the_timed_ones() {
        let mut bound = [[0u64; 5]; KINDS];
        // Mesh: 10 binds timed in 2 frames, 20 µs in all (2 µs each).
        bound[1] = [10, 20_000, 4_000, 2_000, 10_000];
        // 5 copies timed, 1 µs each; 3 reservation checks of 0.5 µs.
        let copies = [5, 5_000, 1_000, 3_000, 3, 1_500, 60, 40];
        let closed = [100, 2_000_000, 1_000_000, 0, 0, 0];
        let line = words(&bound, &copies, &closed, 1234, 2.0);
        assert!(
            line.contains(
                "mesh stages about 80 binds, 0.160 ms (a bind 2.00 µs, of it the block's dwords 0.40, the block's write \
                 0.20, its constant views 1.00)"
            ),
            "{line}"
        );
        assert!(line.contains("pixel stages about 0 binds, 0.000 ms"), "{line}");
        assert!(
            line.contains(
                "copies of constants into scratch memory 50 (30 of their fills held for the list's close, 20 left to the \
                 submission), 0.040 ms (a copy 1.00 µs, of it taking scratch memory 0.20, noting its fill 0.60; a check \
                 of the reservations 0.50 µs over 1234 reservations)"
            ),
            "{line}"
        );
        assert!(
            line.contains("fills held for a list's close 50 (1.00 MB) run at the close in 0.500 ms, and by a submission"),
            "{line}"
        );
    }

    /// Without the switch nothing is timed.
    #[test]
    fn off_times_nothing() {
        if crate::cardzones::times() {
            return;
        }
        assert!(stage(0).is_none());
        assert!(copy_began().is_none());
        assert!(!WATCHING.get());
    }
}
