//! The bell's CPU time (`crate::uniformblock`), with `WOOL_CARD_TIMES`: what
//! the binds of stages with a uniform block cost on the threads that record
//! (not in a submission's "preparing": `crate::submitzones` times that), and
//! what its copies of constants into scratch memory cost and where their
//! fills run. One in [`EVERY`] of each thread's binds and copies is timed,
//! and the line scales them up; counts are of every one.
//!
//! A timed stage bind is also split by where it goes ([`StageClock::lap`]:
//! its table lists, its block, the memory directory, user data, root views
//! and root UAVs), stages with no uniform block included in rows of their
//! own; and one in [`EVERY`] of each thread's calls into a title list's
//! state ([`call`], `crate::list`'s `with_state`) is timed whole and by its
//! wait for the list's lock, said per thread ([`calls_words`]), so that a
//! thread's time in the layer stands beside the frame's.
//!
//! Nothing is timed or counted without the switch.

use std::cell::{Cell, OnceCell};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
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

/// The laps of a timed stage bind ([`StageClock::lap`]), one after another
/// from its start: the table lists (or sampler tables; with the block's
/// dwords, [`DWORDS`]), the block (with its write, [`WRITE`]), the memory
/// directory, user data, the root CBVs and SRVs (with the block's constant
/// views, [`VIEWS`]), the root UAVs.
pub(crate) const TABLES: usize = 5;
pub(crate) const BLOCK: usize = 6;
pub(crate) const MEMORY: usize = 7;
pub(crate) const USER: usize = 8;
pub(crate) const ROOTS: usize = 9;
pub(crate) const UAVS: usize = 10;
/// Inside the table lists' lap ([`TABLES`]): each table's walk (`State::stand`), of it the
/// entries walked fresh (their slot taken, their memory made readable) and the walk's puts
/// of its list into scratch memory; after the walk, each table's twins and byte views and
/// the stage's own list words; the put of the stage's own lists; the copies of lists into
/// one scratch chunk.
pub(crate) const WALK: usize = 11;
pub(crate) const FRESH: usize = 12;
pub(crate) const WALK_PUT: usize = 13;
pub(crate) const AFTER_WALK: usize = 14;
pub(crate) const OWN_PUT: usize = 15;
pub(crate) const PLACE: usize = 16;
const COLUMNS: usize = 17;

/// Rows of [`BOUND`]: the kinds of stage with a uniform block, then the
/// same kinds with none.
const ROWS: usize = 2 * KINDS;

/// Since the last line, per row (`crate::uniformblock::kind`, then the same
/// kinds without a block): stage binds timed, then nanoseconds by
/// [`WHOLE`], [`DWORDS`], [`WRITE`], [`VIEWS`] and the laps.
static BOUND: [[AtomicU64; COLUMNS]; ROWS] = [const { [const { AtomicU64::new(0) }; COLUMNS] }; ROWS];

/// Since the last line, with the switch: the entries walked fresh with a record (`State::stand`,
/// every bind's, not only the timed ones), and of them those whose record (with its class and
/// whether the stage reads it) was walked fresh before in the same host list.
static REPEATS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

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
    row: usize,
    began: Instant,
    /// Where the last lap ended ([`StageClock::lap`]).
    lapped: Instant,
}

impl StageClock {
    /// The row of [`BOUND`] this bind's time goes to, for [`sub`].
    pub(crate) fn row(&self) -> usize {
        self.row
    }

    /// The bind's time since its last lap (or its start) goes to lap `lap`
    /// ([`TABLES`] .. [`UAVS`]).
    pub(crate) fn lap(&mut self, lap: usize) {
        let now = Instant::now();
        if (TABLES..COLUMNS).contains(&lap) {
            add(&BOUND[self.row][lap], now.duration_since(self.lapped).as_nanos() as u64);
        }
        self.lapped = now;
    }
}

impl Drop for StageClock {
    fn drop(&mut self) {
        let row = &BOUND[self.row];
        add(&row[0], 1);
        add(&row[WHOLE], self.began.elapsed().as_nanos() as u64);
    }
}

/// A bind of a stage of kind `kind` begins, with a uniform block or not
/// (`block`): with the switch, one in [`EVERY`] of the thread's is timed.
pub(crate) fn stage(kind: usize, block: bool) -> Option<StageClock> {
    if !on() || kind >= KINDS {
        return None;
    }
    let (binds, copies) = TICKS.get();
    TICKS.set((binds.wrapping_add(1), copies));
    binds.is_multiple_of(EVERY).then(|| {
        let now = Instant::now();
        StageClock { row: if block { kind } else { KINDS + kind }, began: now, lapped: now }
    })
}

/// Part `part` ([`DWORDS`], [`WRITE`], [`VIEWS`]) of a timed bind of kind
/// `kind` with a uniform block ran from `since`.
pub(crate) fn part(kind: usize, part: usize, since: Instant) {
    if kind < KINDS && (DWORDS..=VIEWS).contains(&part) {
        add(&BOUND[kind][part], since.elapsed().as_nanos() as u64);
    }
}

/// Part `part` ([`WALK`] .. [`PLACE`]) of a timed bind of row `row` ([`StageClock::row`]) took
/// `ns` nanoseconds.
pub(crate) fn sub(row: usize, part: usize, ns: u64) {
    if row < ROWS && (WALK..COLUMNS).contains(&part) {
        add(&BOUND[row][part], ns);
    }
}

/// A walk of a table (`State::stand`) took `fresh` entries fresh with a record, `repeats` of
/// them with one walked fresh before in the same host list.
pub(crate) fn walked(fresh: u64, repeats: u64) {
    if fresh > 0 {
        add(&REPEATS[0], fresh);
        add(&REPEATS[1], repeats);
    }
}

/// One thread's calls into title lists' state since the last line ([`call`]):
/// calls timed, their nanoseconds, the draws' and dispatches' among them timed
/// and their nanoseconds, and the nanoseconds the timed calls waited for the
/// list's lock.
struct Calls {
    thread: u32,
    sums: [AtomicU64; 5],
}

/// Every thread that has had a call timed ([`call`]).
static THREADS: Mutex<Vec<Arc<Calls>>> = Mutex::new(Vec::new());

thread_local! {
    /// This thread's entry in [`THREADS`].
    static MINE: OnceCell<Arc<Calls>> = const { OnceCell::new() };
    /// This thread's calls, for [`EVERY`].
    static CALL_TICKS: Cell<u32> = const { Cell::new(0) };
}

/// The id the system knows this thread by (the one the recording threads'
/// raise names in the log, `crate::list`), 0 where there is none.
pub(crate) fn thread_id() -> u32 {
    #[cfg(windows)]
    {
        // SAFETY: no arguments; it cannot fail.
        unsafe { windows::Win32::System::Threading::GetCurrentThreadId() }
    }
    #[cfg(not(windows))]
    {
        0
    }
}

/// A timed call's clock ([`call`]): counted when it goes.
pub(crate) struct CallClock {
    began: Instant,
    locked: Option<Instant>,
    draw: bool,
}

impl CallClock {
    /// The call holds the list's lock from now.
    pub(crate) fn locked(&mut self) {
        self.locked = Some(Instant::now());
    }
}

impl Drop for CallClock {
    fn drop(&mut self) {
        let ns = self.began.elapsed().as_nanos() as u64;
        let lock = self.locked.map_or(0, |at| at.duration_since(self.began).as_nanos() as u64);
        let draw = self.draw;
        MINE.with(|mine| {
            let calls = mine.get_or_init(|| {
                let calls = Arc::new(Calls { thread: thread_id(), sums: [const { AtomicU64::new(0) }; 5] });
                THREADS.lock().unwrap_or_else(|e| e.into_inner()).push(calls.clone());
                calls
            });
            add(&calls.sums[0], 1);
            add(&calls.sums[1], ns);
            if draw {
                add(&calls.sums[2], 1);
                add(&calls.sums[3], ns);
            }
            add(&calls.sums[4], lock);
        });
    }
}

/// A call into a title list's state begins (`crate::list`'s `with_state`;
/// `draw`: a draw or dispatch): with the switch, one in [`EVERY`] of the
/// thread's is timed.
pub(crate) fn call(draw: bool) -> Option<CallClock> {
    if !on() {
        return None;
    }
    let ticks = CALL_TICKS.get();
    CALL_TICKS.set(ticks.wrapping_add(1));
    ticks.is_multiple_of(EVERY).then(|| CallClock { began: Instant::now(), locked: None, draw })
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
    let repeats = REPEATS.each_ref().map(|c| c.swap(0, Ordering::Relaxed));
    let threads: Vec<(u32, [u64; 5])> = THREADS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .map(|c| (c.thread, c.sums.each_ref().map(|s| s.swap(0, Ordering::Relaxed))))
        .collect();
    if !on() || frames <= 0.0 {
        return;
    }
    tracing::info!("{}", words(&bound, &copies, &closed, crate::regions::known(), frames));
    tracing::info!("{}", tables_words(&bound, repeats, frames));
    tracing::info!("{}", calls_words(threads, frames));
}

/// The laps of a row of [`BOUND`] (`laps` of [`TABLES`] .. [`UAVS`] with
/// their words), each as µs a timed bind, and what the whole has besides.
fn laps_words(row: &[u64; COLUMNS], laps: &[(usize, &str)]) -> String {
    let each = |ns: u64| if row[0] == 0 { 0.0 } else { ns as f64 / 1e3 / row[0] as f64 };
    let mut said: Vec<String> = laps.iter().map(|&(lap, name)| format!("{name} {:.2}", each(row[lap]))).collect();
    let lapped: u64 = laps.iter().map(|&(lap, _)| row[lap]).sum();
    said.push(format!("other {:.2}", each(row[WHOLE].saturating_sub(lapped))));
    said.join(", ")
}

fn words(bound: &[[u64; COLUMNS]; ROWS], copies: &[u64; 8], closed: &[u64; 6], reservations: usize, frames: f64) -> String {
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
                 block's write {:.2}, its constant views {:.2}) by lap, µs a bind: {}",
                row[0] as f64 * every / frames,
                all(row[WHOLE]),
                each(row[WHOLE], row[0]),
                each(row[DWORDS], row[0]),
                each(row[WRITE], row[0]),
                each(row[VIEWS], row[0]),
                laps_words(
                    row,
                    &[
                        (TABLES, "table lists (with the block's dwords)"),
                        (BLOCK, "the block (with its write)"),
                        (MEMORY, "memory directory"),
                        (USER, "user data"),
                        (ROOTS, "root CBVs and SRVs (with the constant views)"),
                        (UAVS, "root UAVs"),
                    ]
                ),
            )
        })
        .collect::<Vec<_>>()
        .join("; ");
    let plain = crate::uniformblock::KINDS
        .iter()
        .zip(&bound[KINDS..])
        .map(|(name, row)| {
            format!(
                "{name} about {:.0} binds, {:.3} ms (a bind {:.2} µs) by lap, µs a bind: {}",
                row[0] as f64 * every / frames,
                all(row[WHOLE]),
                each(row[WHOLE], row[0]),
                laps_words(
                    row,
                    &[
                        (TABLES, "table lists"),
                        (MEMORY, "memory directory"),
                        (USER, "user data"),
                        (ROOTS, "root CBVs and SRVs"),
                        (UAVS, "root UAVs"),
                    ]
                ),
            )
        })
        .collect::<Vec<_>>()
        .join("; ");
    let mb = |b: u64| b as f64 / 1e6 / frames;
    let ms = |ns: u64| ns as f64 / 1e6 / frames;
    format!(
        "the bell's CPU time on the recording threads (WOOL_CARD_TIMES), per frame, from 1 in {EVERY} of each thread's \
         binds and copies scaled up: {kinds}; stages with no uniform block: {plain}; copies of constants into \
         scratch memory {:.0} ({:.0} of their fills \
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

/// The table lists' line: per row of [`BOUND`] with binds, the parts of its table lists' lap
/// ([`TABLES`]) as µs a timed bind, and what the lap has besides (the block's dwords, worked
/// out inside it, said apart for a stage with a block); then the fresh entries' repeats
/// ([`REPEATS`]: C4's question, how many fresh entries a memo of the host list's walked
/// records would have found).
fn tables_words(bound: &[[u64; COLUMNS]; ROWS], repeats: [u64; 2], frames: f64) -> String {
    let rows = (0..ROWS)
        .filter(|&r| bound[r][0] > 0)
        .map(|r| {
            let row = &bound[r];
            let each = |ns: u64| ns as f64 / 1e3 / row[0] as f64;
            let parts = row[WALK] + row[AFTER_WALK] + row[OWN_PUT] + row[PLACE] + row[DWORDS];
            format!(
                "{}{} {:.2} (the walk {:.2}, of it fresh entries {:.2} and its puts {:.2}; after the walk {:.2}; the \
                 stage's own put {:.2}; places into one chunk {:.2}; the block's dwords {:.2}; other {:.2})",
                crate::uniformblock::KINDS[r % KINDS],
                if r < KINDS { "" } else { " with no block" },
                each(row[TABLES]),
                each(row[WALK]),
                each(row[FRESH]),
                each(row[WALK_PUT]),
                each(row[AFTER_WALK]),
                each(row[OWN_PUT]),
                each(row[PLACE]),
                each(row[DWORDS]),
                each(row[TABLES].saturating_sub(parts)),
            )
        })
        .collect::<Vec<_>>();
    let [fresh, again] = repeats;
    format!(
        "the stage binds' table lists by part (WOOL_CARD_TIMES), µs a timed bind: {}; entries walked fresh with a \
         record {:.0} a frame, {:.0} of them ({:.1}%) with a record walked fresh before in the same host list",
        if rows.is_empty() { "none".to_owned() } else { rows.join("; ") },
        fresh as f64 / frames,
        again as f64 / frames,
        if fresh == 0 { 0.0 } else { again as f64 * 100.0 / fresh as f64 },
    )
}

/// The calls' line ([`call`]): per thread (`threads`: its id and its sums since the last line,
/// as [`Calls`]), the busiest twelve, the time inside the layer's state calls a frame, of it
/// the draws' and dispatches', and the waits for the list's lock; then all threads together.
fn calls_words(mut threads: Vec<(u32, [u64; 5])>, frames: f64) -> String {
    let every = f64::from(EVERY);
    let ms = |ns: u64| ns as f64 * every / 1e6 / frames;
    let n = |timed: u64| timed as f64 * every / frames;
    threads.retain(|(_, s)| s[0] > 0);
    threads.sort_by(|a, b| b.1[1].cmp(&a.1[1]).then(a.0.cmp(&b.0)));
    let shown = 12;
    let mut said: Vec<String> = threads
        .iter()
        .take(shown)
        .map(|(id, s)| {
            format!(
                "thread {id} {:.2} ms in about {:.0} calls (draws and dispatches {:.2} ms in {:.0}, the list's lock {:.3} ms)",
                ms(s[1]),
                n(s[0]),
                ms(s[3]),
                n(s[2]),
                ms(s[4]),
            )
        })
        .collect();
    if threads.len() > shown {
        let rest: u64 = threads[shown..].iter().map(|(_, s)| s[1]).sum();
        said.push(format!("{} more threads {:.2} ms", threads.len() - shown, ms(rest)));
    }
    let total = |i: usize| threads.iter().map(|(_, s)| s[i]).sum::<u64>();
    format!(
        "the layer's calls into title lists' state by thread (WOOL_CARD_TIMES), per frame, from 1 in {EVERY} of each \
         thread's calls scaled up: {}; all threads {:.2} ms in about {:.0} calls (draws and dispatches {:.2} ms in \
         {:.0}, the list's lock {:.3} ms)",
        if said.is_empty() { "none".to_owned() } else { said.join("; ") },
        ms(total(1)),
        n(total(0)),
        ms(total(3)),
        n(total(2)),
        ms(total(4)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_scales_the_timed_ones() {
        let mut bound = [[0u64; COLUMNS]; ROWS];
        // Mesh: 10 binds timed in 2 frames, 20 µs in all (2 µs each); its laps: tables 6 µs,
        // the block 3, the memory directory 1, user data 2, roots 4, UAVs 1 (17 of the 20).
        bound[1][..11].copy_from_slice(&[10, 20_000, 4_000, 2_000, 10_000, 6_000, 3_000, 1_000, 2_000, 4_000, 1_000]);
        // Compute with no block: 4 binds, 8 µs in all, all of it table lists.
        bound[KINDS + 2][..11].copy_from_slice(&[4, 8_000, 0, 0, 0, 8_000, 0, 0, 0, 0, 0]);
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
                "its constant views 1.00) by lap, µs a bind: table lists (with the block's dwords) 0.60, the block \
                 (with its write) 0.30, memory directory 0.10, user data 0.20, root CBVs and SRVs (with the constant \
                 views) 0.40, root UAVs 0.10, other 0.30"
            ),
            "{line}"
        );
        assert!(
            line.contains(
                "stages with no uniform block: pixel about 0 binds, 0.000 ms (a bind 0.00 µs) by lap, µs a bind: table \
                 lists 0.00"
            ),
            "{line}"
        );
        assert!(
            line.contains(
                "compute about 32 binds, 0.064 ms (a bind 2.00 µs) by lap, µs a bind: table lists 2.00, memory \
                 directory 0.00, user data 0.00, root CBVs and SRVs 0.00, root UAVs 0.00, other 0.00; copies"
            ),
            "{line}"
        );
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

    /// The table lists' line: each row's parts, what is left, and the repeats.
    #[test]
    fn tables_line_says_the_parts_and_the_repeats() {
        let mut bound = [[0u64; COLUMNS]; ROWS];
        // Mesh, 10 timed binds: tables 15 µs, of it the walk 9 (fresh 5, puts 1), after 2,
        // own put 1, places 1, dwords 1.
        bound[1][0] = 10;
        bound[1][TABLES] = 15_000;
        (bound[1][WALK], bound[1][FRESH], bound[1][WALK_PUT]) = (9_000, 5_000, 1_000);
        (bound[1][AFTER_WALK], bound[1][OWN_PUT], bound[1][PLACE], bound[1][DWORDS]) = (2_000, 1_000, 1_000, 1_000);
        // Pixel with no block, 2 binds, 4 µs of tables all in the walk.
        bound[KINDS][0] = 2;
        (bound[KINDS][TABLES], bound[KINDS][WALK]) = (4_000, 4_000);
        let line = tables_words(&bound, [300, 75], 2.0);
        assert!(
            line.contains(
                "µs a timed bind: mesh 1.50 (the walk 0.90, of it fresh entries 0.50 and its puts 0.10; after the walk \
                 0.20; the stage's own put 0.10; places into one chunk 0.10; the block's dwords 0.10; other 0.10); pixel \
                 with no block 2.00 (the walk 2.00,"
            ),
            "{line}"
        );
        assert!(line.ends_with("record 150 a frame, 38 of them (25.0%) with a record walked fresh before in the same host list"), "{line}");
        assert!(tables_words(&[[0; COLUMNS]; ROWS], [0, 0], 1.0).contains(": none; entries walked fresh with a record 0 a frame"));
    }

    /// The calls' line: the busiest threads first, scaled up by 1 in 16, the rest summed.
    #[test]
    fn calls_line_says_the_busiest_threads() {
        // 2 frames. Thread 7: 4 calls timed, 8 µs; of them 2 draws, 6 µs; 0.4 µs at the lock.
        let mut threads = vec![(7, [4, 8_000, 2, 6_000, 400]), (9, [0, 0, 0, 0, 0])];
        threads.extend((100..114).map(|id| (id, [1, 1_000 + u64::from(id), 0, 0, 0])));
        let line = calls_words(threads, 2.0);
        assert!(
            line.contains(
                "scaled up: thread 7 0.06 ms in about 32 calls (draws and dispatches 0.05 ms in 16, the list's lock \
                 0.003 ms); thread 113 0.01 ms"
            ),
            "{line}"
        );
        assert!(!line.contains("thread 9 "), "{line}");
        assert!(line.contains("; 3 more threads 0.03 ms; all threads 0.19 ms in about 144 calls"), "{line}");
        assert!(calls_words(Vec::new(), 1.0).contains("scaled up: none; all threads 0.00 ms"));
    }

    /// Without the switch nothing is timed.
    #[test]
    fn off_times_nothing() {
        if crate::cardzones::times() {
            return;
        }
        assert!(stage(0, true).is_none());
        assert!(call(true).is_none());
        assert!(copy_began().is_none());
        assert!(!WATCHING.get());
    }
}
