//! SysDependency job-system policy (ported from LMB v0.6.3,
//! GPL-3.0-or-later), for the user-space futex that replaces the title's
//! worker events (`crate::hooks` `install_sysdep_futex`, `WOOL_JOB_FUTEX`):
//!
//! - `WOOL_PHASE_AWARE_SPIN` (default on): a sleeping worker spins 128
//!   iterations before `WaitOnAddress` in the update half and none while the
//!   render half runs (`wool_core::phase::in_run_phases`), where its core is
//!   wanted by the recording threads.
//! - `WOOL_SYSDEP_EXACT_WAKE` (default on): a wake claims exactly the
//!   sleepers it needs (`ask` minus those awake), behind a Dekker fence
//!   that pairs with the sleeper's own store, so no queued job is left with
//!   every worker asleep.
//! - `WOOL_SYSDEP_LINKED_RECHECK` (default on): before it sleeps, a worker
//!   looks once more at the pool its pool is linked to, so a job pushed
//!   there is not stranded until the next wake.
//! - `WOOL_SYSDEP_RENDER_PARK` (opt-in): no spin in the render half even
//!   with the phase-aware spin off.
//! - `WOOL_JOB_SPIN` (opt-in): while the world is drawn, a worker looks out
//!   for its next job for up to 30 microseconds before it sleeps, in both
//!   halves of the frame ([`look_out`]). A frame's work is thousands of jobs of
//!   some 20 microseconds, and to sleep and be woken costs as much as one,
//!   half of it on the thread that has the job. Never in menus and while
//!   loading, nor where the title has fewer than [`SPIN_PROCESSORS`].

use std::cell::Cell;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering, fence};
use std::time::{Duration, Instant};

const SYSDEP_SPIN_ITERS: u32 = 16;
const UPDATE_SPIN_ITERS: u32 = 128;
const MAX_EXACT_SLOTS: usize = 64;
/// A worker's slot and a pool are as long.
const SLOT_BYTES: usize = 0x40;
const POOL_BYTES: usize = 0x40;
const SLOT_POOL: usize = 0x08;
const POOL_QUEUES: usize = 0x08;
const POOL_WORKERS: usize = 0x14;
const POOL_TOP_PRIORITY: usize = 0x18;
const POOL_LINKED: usize = 0x30;
const QUEUE_STRIDE: usize = 0x6008;
const QUEUE_DEQUEUE: usize = 0x04;
const QUEUE_SEQS: usize = 0x08;
const QUEUE_MASK: u32 = 0x7FF;

fn parse_render_park(raw: Option<&str>) -> bool {
    raw.is_some_and(|value| {
        let value = value.trim();
        value == "1" || value.eq_ignore_ascii_case("on")
    })
}

pub(crate) fn parse_default_on(raw: Option<&str>) -> bool {
    !raw.is_some_and(|value| matches!(value.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no"))
}

fn render_park_enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED
        .get_or_init(|| parse_render_park(std::env::var("WOOL_SYSDEP_RENDER_PARK").ok().as_deref()))
}

fn phase_aware_enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| parse_default_on(std::env::var("WOOL_PHASE_AWARE_SPIN").ok().as_deref()))
}

pub(crate) fn exact_wake_enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| parse_default_on(std::env::var("WOOL_SYSDEP_EXACT_WAKE").ok().as_deref()))
}

pub(crate) fn linked_recheck_enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| parse_default_on(std::env::var("WOOL_SYSDEP_LINKED_RECHECK").ok().as_deref()))
}

unsafe fn queue_head_published(queue: usize) -> bool {
    let dequeue = unsafe { &*((queue + QUEUE_DEQUEUE) as *const AtomicU32) }.load(Ordering::Acquire);
    let seq = unsafe { &*((queue + QUEUE_SEQS + 4 * (dequeue & QUEUE_MASK) as usize) as *const AtomicU32) };
    seq.load(Ordering::Acquire) == dequeue.wrapping_add(1)
}

pub(crate) unsafe fn pool_has_published_job(pool: usize) -> bool {
    if pool == 0 {
        return false;
    }
    let top = unsafe { ((pool + POOL_TOP_PRIORITY) as *const i32).read_volatile() };
    let queues = unsafe { ((pool + POOL_QUEUES) as *const usize).read_volatile() };
    if top < 0 || queues == 0 {
        return false;
    }
    (0..=top as usize)
        .rev()
        .any(|priority| unsafe { queue_head_published(queues + priority * QUEUE_STRIDE) })
}

pub(crate) unsafe fn linked_job_waiting(slot: usize) -> bool {
    fence(Ordering::SeqCst);
    let pool = unsafe { ((slot + SLOT_POOL) as *const usize).read_volatile() };
    if pool == 0 {
        return false;
    }
    let linked = unsafe { &*((pool + POOL_LINKED) as *const AtomicUsize) }.load(Ordering::Acquire);
    unsafe { pool_has_published_job(linked) }
}

pub(crate) fn note_linked_recheck_hit() -> u64 {
    static HITS: AtomicU64 = AtomicU64::new(0);
    let hits = HITS.fetch_add(1, Ordering::Relaxed) + 1;
    if hits.is_power_of_two() {
        tracing::info!(hits, "SysDependency linked-pool recheck kept a worker awake for a queued linked-pool job");
    }
    hits
}

fn spin_iters(phase_aware: bool, render_park: bool, in_run_phases: bool) -> u32 {
    match (phase_aware, in_run_phases) {
        (true, true) => 0,
        (true, false) => UPDATE_SPIN_ITERS,
        (false, true) if render_park => 0,
        _ => SYSDEP_SPIN_ITERS,
    }
}

#[inline]
pub(crate) fn sysdep_spin_iters() -> u32 {
    let phase_aware = phase_aware_enabled();
    let render_park = render_park_enabled();
    spin_iters(
        phase_aware,
        render_park,
        (phase_aware || render_park) && wool_core::phase::in_run_phases(),
    )
}

/// The time `WOOL_JOB_SPIN` stands for when it gives none.
const SPIN_US: u32 = 30;
/// The times it takes.
const SPIN_RANGE: std::ops::RangeInclusive<u32> = 5..=200;
/// Processors the workers and the recording threads need between them for a
/// worker to keep one busy with nothing.
const SPIN_PROCESSORS: usize = 16;

/// How long a worker looks out before it sleeps, in microseconds; 0: not at all.
static JOB_SPIN_US: AtomicU32 = AtomicU32::new(0);

/// `WOOL_JOB_SPIN` in microseconds: 0 off (the default), `on` [`SPIN_US`].
/// `None` for what is neither.
fn parse_job_spin(raw: Option<&str>) -> Option<u32> {
    match raw.unwrap_or_default().trim().to_ascii_lowercase().as_str() {
        "" | "0" | "off" | "false" | "no" => Some(0),
        "1" | "on" | "true" | "yes" => Some(SPIN_US),
        us => us.parse().ok().filter(|us| SPIN_RANGE.contains(us)),
    }
}

/// What `WOOL_JOB_SPIN` comes to: the time while the switch is on, and the time
/// this run begins with. The first is there also where nothing was asked for, for
/// `WOOL_AB` to turn it on; both are 0 on `processors` too few.
fn job_spin_for(asked: u32, processors: usize) -> (u32, u32) {
    if processors < SPIN_PROCESSORS {
        return (0, 0);
    }
    (if asked == 0 { SPIN_US } else { asked }, asked)
}

fn job_spin_asked() -> u32 {
    static ASKED: OnceLock<u32> = OnceLock::new();
    *ASKED.get_or_init(|| {
        let raw = std::env::var("WOOL_JOB_SPIN").ok();
        parse_job_spin(raw.as_deref()).unwrap_or_else(|| {
            tracing::warn!(?raw, "WOOL_JOB_SPIN: not used (on, off, or {SPIN_RANGE:?} microseconds)");
            0
        })
    })
}

fn job_spin_processors() -> usize {
    wool_hle::modules::placement::effective_frame_threads()
}

/// Puts `WOOL_JOB_SPIN` in force, and lets `WOOL_AB` turn it. Call once the
/// futex is in place, for only its wait looks out, and before the title runs.
pub(crate) fn start_job_spin() {
    let processors = job_spin_processors();
    let (on, begins) = job_spin_for(job_spin_asked(), processors);
    if on == 0 {
        if job_spin_asked() != 0 {
            tracing::info!(processors, needs = SPIN_PROCESSORS, "WOOL_JOB_SPIN: not on this processor, a worker sleeps at once");
        }
        return;
    }
    JOB_SPIN_US.store(begins, Ordering::Relaxed);
    let turned = wool_gpu::on_ab_turn("WOOL_JOB_SPIN", |on| {
        let (us, _) = job_spin_for(job_spin_asked(), job_spin_processors());
        JOB_SPIN_US.store(if on { us } else { 0 }, Ordering::Relaxed);
    });
    if begins != 0 || turned {
        tracing::info!(us = on, processors, "WOOL_JOB_SPIN: a worker looks out for its next job so long before it sleeps, while the world is drawn");
    }
}

/// How long the worker of `slot`, which has nothing to do, looks out before it
/// sleeps, if it does now.
///
/// # Safety
/// `slot` is a live worker slot.
#[inline]
pub(crate) unsafe fn job_spin(slot: usize) -> Option<Duration> {
    let us = JOB_SPIN_US.load(Ordering::Relaxed);
    // SAFETY: by contract.
    (us != 0 && unsafe { one_of_many(slot) } && wool_gpu::world_drawn_for().is_some()).then(|| Duration::from_micros(us.into()))
}

/// Whether the pool of `slot` has other workers. The audio mixer waits in the same
/// place and has a pool of its own: it has work now and then, and sleeps at once.
///
/// # Safety
/// `slot` is a live worker slot.
unsafe fn one_of_many(slot: usize) -> bool {
    // SAFETY: the slot's pool, and how many workers that has.
    unsafe {
        let pool = ((slot + SLOT_POOL) as *const usize).read_volatile();
        pool != 0 && ((pool + POOL_WORKERS) as *const u32).read_volatile() > 1
    }
}

/// The workers that look out just now, a bit for each slot of a pool. The two
/// pools with more than one worker stand one behind the other and so have a word
/// each. Only a hint of whom to wake first: whatever it says, a worker is
/// claimed by its awake word alone.
static LOOKING_OUT: [LookingOut; 2] = [const { LookingOut(AtomicU64::new(0)) }; 2];

/// (On a line of its own: every worker writes it.)
#[repr(align(128))]
struct LookingOut(AtomicU64);

/// The word of `pool` in [`LOOKING_OUT`].
fn looking_out_at(pool: usize) -> &'static AtomicU64 {
    &LOOKING_OUT[pool / POOL_BYTES % 2].0
}

/// Which of a pool's workers look out before they sleep, by their slots.
#[inline]
pub(crate) fn looking_out(pool: usize) -> u64 {
    looking_out_at(pool).load(Ordering::Relaxed)
}

/// A worker's bit in [`LOOKING_OUT`], there as long as this is.
struct Lookout(&'static AtomicU64, u64);

impl Lookout {
    /// `None` where the slot is not one of its pool's first 64.
    ///
    /// # Safety
    /// `slot` is a live worker slot.
    unsafe fn at(slot: usize) -> Option<Self> {
        // SAFETY: the slot's pool, and the pool's worker array.
        let (pool, slots) = unsafe {
            let pool = ((slot + SLOT_POOL) as *const usize).read_volatile();
            (pool, if pool == 0 { 0 } else { (pool as *const usize).read_volatile() })
        };
        let number = slot.checked_sub(slots).filter(|_| slots != 0)? / SLOT_BYTES;
        (number < MAX_EXACT_SLOTS).then(|| {
            let bit = 1 << number;
            looking_out_at(pool).fetch_or(bit, Ordering::Relaxed);
            Self(looking_out_at(pool), bit)
        })
    }
}

impl Drop for Lookout {
    fn drop(&mut self) {
        self.0.fetch_and(!self.1, Ordering::Relaxed);
    }
}

/// Waits for a wake without sleeping, for `long` at most. Whether it came. The
/// worker counts as asleep all the while, as it does in the wait that follows, so
/// whoever has a job for it claims it the same way.
///
/// # Safety
/// `slot` is the calling worker's own, and `awake` its awake word.
pub(crate) unsafe fn look_out(slot: usize, awake: &AtomicU32, long: Duration) -> bool {
    /// Between two looks: about a tenth of a microsecond, in which the processor is its neighbour's.
    const PAUSES: u32 = 8;
    // SAFETY: by contract.
    let _there = unsafe { Lookout::at(slot) };
    let begun = Instant::now();
    let woken = loop {
        if awake.load(Ordering::Acquire) != 0 {
            break true;
        }
        if begun.elapsed() >= long {
            break false;
        }
        (0..PAUSES).for_each(|_| std::hint::spin_loop());
    };
    note_look_out(woken);
    woken
}

/// Counts how often it paid to look out. Each thread counts for itself and only now and then for all.
fn note_look_out(woken: bool) {
    const EACH: u32 = 4096;
    static LOOKS: AtomicU64 = AtomicU64::new(0);
    static WOKEN: AtomicU64 = AtomicU64::new(0);
    thread_local! {
        static MINE: Cell<(u32, u32)> = const { Cell::new((0, 0)) };
    }
    let (looks, paid) = MINE.get();
    let (looks, paid) = (looks + 1, paid + u32::from(woken));
    if looks < EACH {
        return MINE.set((looks, paid));
    }
    MINE.set((0, 0));
    let woken = WOKEN.fetch_add(paid.into(), Ordering::Relaxed) + u64::from(paid);
    let looks = LOOKS.fetch_add(looks.into(), Ordering::Relaxed) + u64::from(looks);
    if (looks / u64::from(EACH)).is_power_of_two() {
        tracing::info!(looks, woken, percent = woken * 100 / looks, "WOOL_JOB_SPIN: workers were woken before they slept");
    }
}

/// Claims and wakes as many of `n` workers as `ask` still needs. Those whose bit is
/// in `first` go first: they look out ([`looking_out`]) and are there at once.
pub(crate) fn wake_exact<'a>(
    n: usize,
    ask: i32,
    first: u64,
    slot: impl Fn(usize) -> &'a AtomicU32,
    mut wake: impl FnMut(usize),
) -> Option<u32> {
    if n > MAX_EXACT_SLOTS {
        return None;
    }
    fence(Ordering::SeqCst);
    let mut need = i64::from(ask).min(n as i64);
    let mut asleep = [0u8; MAX_EXACT_SLOTS];
    let mut sleepers = 0;
    for i in 0..n {
        if slot(i).load(Ordering::SeqCst) != 0 {
            need -= 1;
        } else {
            asleep[sleepers] = i as u8;
            sleepers += 1;
        }
    }
    let mut woken = 0;
    let asleep = &asleep[..sleepers];
    let of = |ahead: bool| asleep.iter().filter(move |&&i| (first >> i & 1 != 0) == ahead);
    for &i in of(true).chain(of(false)) {
        if need <= 0 {
            break;
        }
        let i = usize::from(i);
        if slot(i).compare_exchange(0, 1, Ordering::SeqCst, Ordering::Relaxed).is_ok() {
            wake(i);
            woken += 1;
        }
        need -= 1;
    }
    Some(woken)
}

/// Logs the policy and turns on render-phase tracking when the spin needs
/// it. Call once before the title runs (after `wool_core::thread_policy::init`).
pub(crate) fn start() {
    let phase_aware = phase_aware_enabled();
    let render_park = render_park_enabled();
    if phase_aware || render_park {
        wool_core::phase::enable_run_phases_tracking();
    }
    if phase_aware {
        tracing::info!(
            update = UPDATE_SPIN_ITERS,
            render = 0,
            "WOOL_PHASE_AWARE_SPIN=1: SysDependency spin before futex wait depends on run_phases"
        );
    } else if render_park {
        tracing::info!("WOOL_SYSDEP_RENDER_PARK requested for SysDependency futex waits");
    }
    tracing::info!(enabled = linked_recheck_enabled(), "WOOL_SYSDEP_LINKED_RECHECK: SysDependency workers recheck the linked pool before sleeping");
}

#[cfg(test)]
pub(crate) mod sysdep_fake {
    use std::cell::UnsafeCell;

    const SLOT_POOL: usize = 0x08;
    const SLOT_AWAKE: usize = 0x10;
    const POOL_QUEUES: usize = 0x08;
    const POOL_TOP_PRIORITY: usize = 0x18;
    const POOL_LINKED: usize = 0x30;
    const QUEUE_STRIDE: usize = 0x6008;
    const QUEUE_DEQUEUE: usize = 0x04;
    const QUEUE_SEQS: usize = 0x08;
    const QUEUE_ITEMS: usize = 0x2008;
    pub(crate) const QUEUE_SLOTS: u32 = 2048;

    struct Words(Box<[UnsafeCell<u64>]>);

    impl Words {
        fn new(count: usize) -> Self {
            Self((0..count).map(|_| UnsafeCell::new(0)).collect())
        }

        fn at(&self) -> usize {
            UnsafeCell::raw_get(self.0.as_ptr()) as usize
        }
    }

    fn read_u32(at: usize) -> u32 {
        unsafe { (at as *const u32).read_volatile() }
    }

    fn write_u32(at: usize, value: u32) {
        unsafe { (at as *mut u32).write_volatile(value) }
    }

    fn write_u64(at: usize, value: u64) {
        unsafe { (at as *mut u64).write_volatile(value) }
    }

    fn seq_at(queue: usize, pos: u32) -> usize {
        queue + QUEUE_SEQS + 4 * (pos % QUEUE_SLOTS) as usize
    }

    fn item_at(queue: usize, pos: u32) -> usize {
        queue + QUEUE_ITEMS + 8 * (pos % QUEUE_SLOTS) as usize
    }

    pub(crate) struct Pool {
        words: Words,
        queues: Words,
    }

    impl Pool {
        pub(crate) fn new(top: i32) -> Self {
            let count = usize::try_from(top + 1).unwrap_or(0).max(1);
            let pool = Self { words: Words::new(8), queues: Words::new(count * QUEUE_STRIDE / 8) };
            for queue in 0..count {
                for i in 0..QUEUE_SLOTS {
                    write_u32(seq_at(pool.queue(queue), i), i);
                }
            }
            write_u64(pool.at() + POOL_QUEUES, pool.queues.at() as u64);
            pool.set_top(top);
            pool
        }

        pub(crate) fn at(&self) -> usize {
            self.words.at()
        }

        /// Gives the pool a worker array that begins at `slots`.
        pub(crate) fn set_workers(&self, slots: usize) {
            write_u64(self.at(), slots as u64);
        }

        /// Says how many workers it has.
        pub(crate) fn set_count(&self, count: u32) {
            write_u32(self.at() + 0x14, count);
        }

        fn queue(&self, priority: usize) -> usize {
            self.queues.at() + priority * QUEUE_STRIDE
        }

        pub(crate) fn set_top(&self, top: i32) {
            write_u32(self.at() + POOL_TOP_PRIORITY, top as u32);
        }

        pub(crate) fn clear_queues(&self) {
            write_u64(self.at() + POOL_QUEUES, 0);
        }

        pub(crate) fn link_to(&self, other: Option<&Pool>) {
            write_u64(self.at() + POOL_LINKED, other.map_or(0, |p| p.at() as u64));
        }

        pub(crate) fn reserve(&self, priority: usize) -> u32 {
            let queue = self.queue(priority);
            let pos = read_u32(queue);
            assert_eq!(read_u32(seq_at(queue, pos)), pos);
            write_u32(queue, pos.wrapping_add(1));
            pos
        }

        pub(crate) fn publish(&self, priority: usize, pos: u32, job: u64) {
            let queue = self.queue(priority);
            write_u64(item_at(queue, pos), job);
            write_u32(seq_at(queue, pos), pos.wrapping_add(1));
        }

        pub(crate) fn push(&self, priority: usize, job: u64) {
            let pos = self.reserve(priority);
            self.publish(priority, pos, job);
        }

        pub(crate) fn pop(&self, priority: usize) -> Option<u64> {
            let queue = self.queue(priority);
            let pos = read_u32(queue + QUEUE_DEQUEUE);
            if read_u32(seq_at(queue, pos)) != pos.wrapping_add(1) {
                return None;
            }
            write_u32(queue + QUEUE_DEQUEUE, pos.wrapping_add(1));
            let job = unsafe { (item_at(queue, pos) as *const u64).read_volatile() };
            write_u32(seq_at(queue, pos), pos.wrapping_add(QUEUE_SLOTS));
            Some(job)
        }
    }

    pub(crate) struct Worker {
        words: Words,
    }

    impl Worker {
        pub(crate) fn of(pool: Option<&Pool>) -> Self {
            let worker = Self { words: Words::new(8) };
            write_u64(worker.at() + SLOT_POOL, pool.map_or(0, |p| p.at() as u64));
            worker
        }

        pub(crate) fn at(&self) -> usize {
            self.words.at()
        }

        pub(crate) fn awake(&self) -> u32 {
            read_u32(self.at() + SLOT_AWAKE)
        }

        pub(crate) fn set_awake(&self, value: u32) {
            write_u32(self.at() + SLOT_AWAKE, value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::AtomicUsize;
    use std::time::Duration;

    fn linked_pair(top: i32) -> (sysdep_fake::Pool, sysdep_fake::Pool, sysdep_fake::Worker) {
        let local = sysdep_fake::Pool::new(top);
        let linked = sysdep_fake::Pool::new(top);
        local.link_to(Some(&linked));
        let worker = sysdep_fake::Worker::of(Some(&local));
        (local, linked, worker)
    }

    #[test]
    fn linked_recheck_sees_a_published_linked_job_at_every_priority() {
        for priority in 0..=3usize {
            let (_local, linked, worker) = linked_pair(3);
            assert!(!unsafe { linked_job_waiting(worker.at()) });
            linked.push(priority, 0x1000 + priority as u64);
            assert!(unsafe { linked_job_waiting(worker.at()) }, "priority {priority}");
            assert_eq!(linked.pop(priority), Some(0x1000 + priority as u64));
            assert!(!unsafe { linked_job_waiting(worker.at()) }, "priority {priority} after pop");
        }
    }

    #[test]
    fn linked_recheck_ignores_a_reserved_slot_the_guest_pop_cannot_take_yet() {
        let (_local, linked, worker) = linked_pair(2);
        let pos = linked.reserve(1);
        assert!(!unsafe { linked_job_waiting(worker.at()) });
        assert_eq!(linked.pop(1), None);
        linked.publish(1, pos, 7);
        assert!(unsafe { linked_job_waiting(worker.at()) });
        assert_eq!(linked.pop(1), Some(7));
    }

    #[test]
    fn linked_recheck_looks_only_at_the_linked_pool_while_linked() {
        let (local, linked, worker) = linked_pair(1);
        local.push(0, 1);
        assert!(!unsafe { linked_job_waiting(worker.at()) });
        linked.push(0, 2);
        local.link_to(None);
        assert!(!unsafe { linked_job_waiting(worker.at()) });
        local.link_to(Some(&linked));
        assert!(unsafe { linked_job_waiting(worker.at()) });
        let orphan = sysdep_fake::Worker::of(None);
        assert!(!unsafe { linked_job_waiting(orphan.at()) });
    }

    #[test]
    fn linked_recheck_follows_the_queue_across_its_ring_wrap() {
        let (_local, linked, worker) = linked_pair(0);
        for job in 0..(3 * u64::from(sysdep_fake::QUEUE_SLOTS) + 5) {
            linked.push(0, job);
            assert!(unsafe { linked_job_waiting(worker.at()) }, "job {job}");
            assert_eq!(linked.pop(0), Some(job));
            assert!(!unsafe { linked_job_waiting(worker.at()) }, "job {job} after pop");
        }
    }

    #[test]
    fn linked_recheck_scans_every_queue_up_to_the_pool_top_priority() {
        let (_local, linked, worker) = linked_pair(19);
        linked.push(19, 5);
        assert!(unsafe { linked_job_waiting(worker.at()) });
        assert_eq!(linked.pop(19), Some(5));
        assert!(!unsafe { linked_job_waiting(worker.at()) });
    }

    #[test]
    fn linked_recheck_declines_a_pool_without_queues() {
        let (_local, linked, worker) = linked_pair(1);
        linked.push(1, 9);
        linked.set_top(0);
        assert!(!unsafe { linked_job_waiting(worker.at()) });
        linked.set_top(-1);
        assert!(!unsafe { linked_job_waiting(worker.at()) });
        linked.set_top(1);
        assert!(unsafe { linked_job_waiting(worker.at()) });
        linked.clear_queues();
        assert!(!unsafe { linked_job_waiting(worker.at()) });
        assert!(!unsafe { pool_has_published_job(0) });
    }

    #[test]
    fn render_park_is_opt_in() {
        for value in [None, Some(""), Some("0"), Some("off"), Some("typo")] {
            assert!(!parse_render_park(value), "{value:?}");
        }
        for value in [Some("1"), Some("on"), Some(" ON ")] {
            assert!(parse_render_park(value), "{value:?}");
        }
    }

    #[test]
    fn phase_aware_and_exact_wake_default_on_with_zero_fallback() {
        for value in [None, Some(""), Some("1"), Some("on"), Some("typo")] {
            assert!(parse_default_on(value), "{value:?}");
        }
        for value in [Some("0"), Some(" OFF "), Some("false"), Some("no")] {
            assert!(!parse_default_on(value), "{value:?}");
        }
    }

    #[test]
    fn legacy_spin_budget_changes_only_during_render_with_render_park() {
        for active in [false, true, false] {
            assert_eq!(spin_iters(false, false, active), 16);
            assert_eq!(spin_iters(false, true, active), if active { 0 } else { 16 });
        }
    }

    #[test]
    fn phase_aware_spin_is_long_in_update_and_zero_in_render() {
        for render_park in [false, true] {
            assert_eq!(spin_iters(true, render_park, false), UPDATE_SPIN_ITERS);
            assert_eq!(spin_iters(true, render_park, true), 0);
        }
        assert!((64..=128).contains(&UPDATE_SPIN_ITERS));
    }

    fn slots(awake: &[u32]) -> Vec<AtomicU32> {
        awake.iter().map(|&a| AtomicU32::new(a)).collect()
    }

    fn woken_by(awake: &[u32], ask: i32) -> (Option<u32>, Vec<usize>, Vec<u32>) {
        let s = slots(awake);
        let mut hit = Vec::new();
        let r = wake_exact(s.len(), ask, 0, |i| &s[i], |i| hit.push(i));
        (r, hit, s.iter().map(|a| a.load(Ordering::SeqCst)).collect())
    }

    #[test]
    fn exact_wake_takes_those_that_look_out_first() {
        let woken = |awake: &[u32], ask, first| {
            let s = slots(awake);
            let mut hit = Vec::new();
            let r = wake_exact(s.len(), ask, first, |i| &s[i], |i| hit.push(i));
            (r, hit)
        };
        let all = [0, 1, 0, 0, 0];
        assert_eq!(woken(&all, 2, 0b1_0000), (Some(1), vec![4]));
        assert_eq!(woken(&all, 4, 0b1_1000), (Some(3), vec![3, 4, 0]));
        assert_eq!(woken(&all, 9, 0b0_0100), (Some(4), vec![2, 0, 3, 4]));
        // A hint that is out of date claims nobody twice, and none past the last slot.
        assert_eq!(woken(&all, 2, 0b0_0010), (Some(1), vec![0]));
        assert_eq!(woken(&all, 9, u64::MAX), (Some(4), vec![0, 2, 3, 4]));
        // The last slot there can be has a bit too.
        assert_eq!(woken(&[0; MAX_EXACT_SLOTS], 1, 1 << 63), (Some(1), vec![63]));
    }

    #[test]
    fn job_spin_is_off_unless_asked_for() {
        for off in [None, Some(""), Some("0"), Some(" OFF "), Some("false"), Some("no")] {
            assert_eq!(parse_job_spin(off), Some(0), "{off:?}");
        }
        for on in ["1", " on ", "TRUE", "yes", "30"] {
            assert_eq!(parse_job_spin(Some(on)), Some(SPIN_US), "{on}");
        }
        assert_eq!([5, 60, 200].map(|us: u32| parse_job_spin(Some(&us.to_string()))), [Some(5), Some(60), Some(200)]);
        for not in ["2", "4", "201", "-1", "30us", "x"] {
            assert_eq!(parse_job_spin(Some(not)), None, "{not}");
        }
        // (No test sets it.)
        let pool = sysdep_fake::Pool::new(0);
        pool.set_count(8);
        // SAFETY: a worker of that pool.
        assert_eq!(unsafe { job_spin(sysdep_fake::Worker::of(Some(&pool)).at()) }, None);
    }

    #[test]
    fn a_pools_only_worker_never_looks_out() {
        let pool = sysdep_fake::Pool::new(0);
        let worker = sysdep_fake::Worker::of(Some(&pool));
        let many = [0, 1, 2, 8].map(|count| {
            pool.set_count(count);
            // SAFETY: a worker of that pool.
            unsafe { one_of_many(worker.at()) }
        });
        assert_eq!(many, [false, false, true, true]);
        // SAFETY: a worker of no pool.
        assert!(!unsafe { one_of_many(sysdep_fake::Worker::of(None).at()) });
    }

    #[test]
    fn job_spin_needs_processors_to_spare() {
        // Off, `WOOL_AB` can still turn it on.
        assert_eq!(job_spin_for(0, 16), (SPIN_US, 0));
        assert_eq!(job_spin_for(60, 32), (60, 60));
        // Twelve or fewer (six cores): never, whatever was asked for.
        for few in [1, 8, 12, 15] {
            assert_eq!((job_spin_for(0, few), job_spin_for(60, few)), ((0, 0), (0, 0)), "{few}");
        }
    }

    /// One crew at a time: they share the words of [`LOOKING_OUT`].
    static CREW: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// Three workers of one pool, by slots of their own.
    fn crew() -> (sysdep_fake::Pool, Vec<u64>, [usize; 3]) {
        let pool = sysdep_fake::Pool::new(0);
        let mut slots = vec![0u64; 3 * SLOT_BYTES / 8];
        let first = slots.as_mut_ptr() as usize;
        let at = [0, 1, 2].map(|i| first + i * SLOT_BYTES);
        for slot in at {
            // SAFETY: a word of `slots`.
            unsafe { ((slot + SLOT_POOL) as *mut usize).write_volatile(pool.at()) };
        }
        pool.set_workers(at[0]);
        (pool, slots, at)
    }

    #[test]
    fn a_worker_looks_out_for_its_time_and_no_longer() {
        let _alone = CREW.lock().unwrap_or_else(|e| e.into_inner());
        let (pool, _slots, at) = crew();
        let awake = AtomicU32::new(0);
        let long = Duration::from_micros(300);
        let begun = Instant::now();
        // SAFETY: a slot of the crew's.
        assert!(!unsafe { look_out(at[1], &awake, long) });
        assert!(begun.elapsed() >= long);
        assert_eq!((awake.load(Ordering::SeqCst), looking_out(pool.at())), (0, 0), "it still counts as asleep");
        // Woken already: it does not wait at all, however long it might.
        awake.store(1, Ordering::SeqCst);
        // SAFETY: as above.
        assert!(unsafe { look_out(at[1], &awake, Duration::from_secs(3600)) });
    }

    #[test]
    fn one_that_looks_out_is_seen_and_woken_first() {
        let _alone = CREW.lock().unwrap_or_else(|e| e.into_inner());
        let (pool, _slots, at) = crew();
        let awake = slots(&[0, 0, 0]);
        std::thread::scope(|scope| {
            // SAFETY: a slot of the crew's.
            let looks = scope.spawn(|| unsafe { look_out(at[2], &awake[2], Duration::from_secs(60)) });
            while looking_out(pool.at()) == 0 {
                std::hint::spin_loop();
            }
            assert_eq!(looking_out(pool.at()), 0b100);
            let woken = wake_exact(3, 1, looking_out(pool.at()), |i| &awake[i], |i| assert_eq!(i, 2));
            assert_eq!(woken, Some(1));
            assert!(looks.join().unwrap());
        });
        assert_eq!(looking_out(pool.at()), 0);
        assert_eq!([0, 1, 2].map(|i| awake[i].load(Ordering::SeqCst)), [0, 0, 1]);
    }

    #[test]
    fn a_slot_that_is_no_pools_has_no_bit() {
        let _alone = CREW.lock().unwrap_or_else(|e| e.into_inner());
        let (pool, _slots, at) = crew();
        // SAFETY: slots of the crew's and a worker of no pool.
        unsafe {
            assert!(Lookout::at(sysdep_fake::Worker::of(None).at()).is_none());
            pool.set_workers(0);
            assert!(Lookout::at(at[0]).is_none());
            pool.set_workers(at[1]);
            assert!(Lookout::at(at[0]).is_none(), "before the array");
            pool.set_workers(at[0].saturating_sub(MAX_EXACT_SLOTS * SLOT_BYTES));
            assert!(Lookout::at(at[0]).is_none(), "past the last bit");
            pool.set_workers(at[0]);
            let there = Lookout::at(at[0]);
            assert_eq!(looking_out(pool.at()), 1);
            drop(there);
        }
        assert_eq!(looking_out(pool.at()), 0);
    }

    #[test]
    fn exact_wake_claims_only_ask_minus_awake_sleepers() {
        assert_eq!(woken_by(&[1, 0, 0, 1, 0], 2), (Some(0), vec![], vec![1, 0, 0, 1, 0]));
        assert_eq!(woken_by(&[1, 0, 0, 1, 0], 4), (Some(2), vec![1, 2], vec![1, 1, 1, 1, 0]));
        assert_eq!(woken_by(&[1, 0, 0, 1, 0], 99), (Some(3), vec![1, 2, 4], vec![1; 5]));
        assert_eq!(woken_by(&[0, 0, 0], 0), (Some(0), vec![], vec![0, 0, 0]));
        assert_eq!(woken_by(&[0, 0, 0], -3), (Some(0), vec![], vec![0, 0, 0]));
        assert_eq!(woken_by(&[], 5), (Some(0), vec![], vec![]));
    }

    #[test]
    fn exact_wake_counts_a_slot_that_woke_after_the_scan_toward_the_ask() {
        let s = slots(&[0, 0, 0]);
        let calls = std::cell::Cell::new(0);
        let mut hit = Vec::new();
        let woken = wake_exact(
            s.len(),
            1,
            0,
            |i| {
                if calls.replace(calls.get() + 1) == s.len() {
                    s[i].store(1, Ordering::SeqCst);
                }
                &s[i]
            },
            |i| hit.push(i),
        );
        assert_eq!(woken, Some(0));
        assert!(hit.is_empty());
        assert_eq!([1u32, 0, 0], [0, 1, 2].map(|i| s[i].load(Ordering::SeqCst)));
    }

    #[test]
    fn exact_wake_declines_pools_larger_than_its_table() {
        let s = slots(&[0; MAX_EXACT_SLOTS + 1]);
        let mut calls = 0;
        assert_eq!(wake_exact(s.len(), 1, 0, |i| &s[i], |_| calls += 1), None);
        assert_eq!(calls, 0);
        assert!(s.iter().all(|a| a.load(Ordering::SeqCst) == 0));
    }

    #[test]
    fn exact_wake_with_dekker_fence_never_loses_a_wake_under_contention() {
        const WORKERS: usize = 12;
        const BATCHES: usize = 4000;
        let awake = Arc::new((0..WORKERS).map(|_| AtomicU32::new(1)).collect::<Vec<_>>());
        let signaled = Arc::new((0..WORKERS).map(|_| std::sync::atomic::AtomicBool::new(false)).collect::<Vec<_>>());
        let pushed = Arc::new(AtomicUsize::new(0));
        let taken = Arc::new(AtomicUsize::new(0));
        let lost = Arc::new(AtomicUsize::new(0));
        let done = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let take = |pushed: &AtomicUsize, taken: &AtomicUsize| loop {
            let t = taken.load(Ordering::SeqCst);
            if t >= pushed.load(Ordering::SeqCst) {
                return false;
            }
            if taken.compare_exchange(t, t + 1, Ordering::SeqCst, Ordering::SeqCst).is_ok() {
                return true;
            }
        };
        let signaled_before_done = |flag: &std::sync::atomic::AtomicBool, done: &std::sync::atomic::AtomicBool| {
            while !flag.load(Ordering::SeqCst) && !done.load(Ordering::SeqCst) {
                std::thread::yield_now();
            }
            flag.load(Ordering::SeqCst)
        };
        let handles: Vec<_> = (0..WORKERS)
            .map(|i| {
                let (awake, signaled, pushed, taken, lost, done) = (
                    Arc::clone(&awake),
                    Arc::clone(&signaled),
                    Arc::clone(&pushed),
                    Arc::clone(&taken),
                    Arc::clone(&lost),
                    Arc::clone(&done),
                );
                std::thread::spawn(move || {
                    while !done.load(Ordering::SeqCst) {
                        if take(&pushed, &taken) {
                            continue;
                        }
                        signaled[i].store(false, Ordering::SeqCst);
                        awake[i].swap(0, Ordering::SeqCst);
                        if take(&pushed, &taken) {
                            awake[i].store(1, Ordering::SeqCst);
                            continue;
                        }
                        let mut pushed_before = None;
                        let mut gave_up = false;
                        while awake[i].load(Ordering::SeqCst) == 0 && !done.load(Ordering::SeqCst) {
                            std::thread::park_timeout(Duration::from_millis(200));
                            if awake[i].load(Ordering::SeqCst) != 0 {
                                break;
                            }
                            if pushed_before.is_some_and(|p| taken.load(Ordering::SeqCst) < p) {
                                lost.fetch_add(1, Ordering::SeqCst);
                                awake[i].store(1, Ordering::SeqCst);
                                gave_up = true;
                                break;
                            }
                            pushed_before = Some(pushed.load(Ordering::SeqCst));
                        }
                        if !gave_up && awake[i].load(Ordering::SeqCst) != 0 && !signaled_before_done(&signaled[i], &done) {
                            lost.fetch_add(1, Ordering::SeqCst);
                        }
                    }
                })
            })
            .collect();
        let threads: Vec<_> = handles.iter().map(|h| h.thread().clone()).collect();
        let mut woken_total = 0u64;
        for batch in 0..BATCHES {
            let k = 1 + batch % 5;
            let p = pushed.load(Ordering::Relaxed);
            pushed.store(p + k, Ordering::Relaxed);
            // (A hint as wrong as can be: it must not lose a wake either.)
            let woken = wake_exact(WORKERS, k as i32, (batch as u64).wrapping_mul(0x9e37_79b9), |i| &awake[i], |i| {
                signaled[i].store(true, Ordering::SeqCst);
                threads[i].unpark();
            })
            .unwrap();
            assert!(woken as usize <= k);
            woken_total += u64::from(woken);
            if batch % 64 == 0 {
                std::thread::yield_now();
            }
        }
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while taken.load(Ordering::SeqCst) < pushed.load(Ordering::SeqCst) && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(1));
        }
        done.store(true, Ordering::SeqCst);
        for t in &threads {
            t.unpark();
        }
        for h in handles {
            h.join().unwrap();
        }
        println!("exact wake stress: pushed={} woken={woken_total} lost={}", pushed.load(Ordering::SeqCst), lost.load(Ordering::SeqCst));
        assert_eq!(taken.load(Ordering::SeqCst), pushed.load(Ordering::SeqCst));
        assert_eq!(lost.load(Ordering::SeqCst), 0, "a sleeping worker missed queued work");
    }
}
