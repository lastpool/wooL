//! The lists' resets: `WOOL_STATE_CLEAR_ONCE` ([`clear_once`]: a title list's
//! draw state the lander cleared, and that nothing used since, is not cleared
//! again at the title's Reset; upstream #4219), and with `WOOL_CARD_TIMES`
//! what the resets cost: the draw states cleared at the title's Reset (on
//! the recording threads) and those not cleared again, and the lander's
//! work for each landed list (`crate::list::recycle`, thread `wool-land`).

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

/// `WOOL_STATE_CLEAR_ONCE`, read once and said once: on unless `0` (or
/// `off`, `false`, `no`) turns it off.
pub(crate) fn clear_once() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let switch = crate::switches::read("WOOL_STATE_CLEAR_ONCE", true);
        tracing::info!(
            on = switch.on,
            "lists: a draw state the lander cleared and nothing used since is not cleared again at the title's Reset: {}",
            switch.said("WOOL_STATE_CLEAR_ONCE")
        );
        switch.on
    })
}

#[cfg(test)]
fn clear_once_of(value: Option<&str>) -> bool {
    crate::switches::of("WOOL_STATE_CLEAR_ONCE", value, true).on
}

/// Since the last line: at the title's Reset, draw states cleared and their
/// nanoseconds, and those not cleared again; on the lander, lists landed,
/// nanoseconds of their draw states' clears, of their host lists' clears
/// (scratch chunks given back), of their uploads let go; the longest from a
/// landing to its reset in microseconds.
static RESETS: [AtomicU64; 8] = [const { AtomicU64::new(0) }; 8];
const CLEARED: usize = 0;
const CLEARED_NS: usize = 1;
const SKIPPED: usize = 2;
const LANDED: usize = 3;
const LAND_STATE_NS: usize = 4;
const LAND_HOST_NS: usize = 5;
const LAND_UPLOADS_NS: usize = 6;
const LONGEST_US: usize = 7;

fn add(at: usize, n: u64) {
    RESETS[at].fetch_add(n, Ordering::Relaxed);
}

/// Whether the resets are timed (`WOOL_CARD_TIMES`).
pub(crate) fn timing() -> bool {
    crate::cardzones::times()
}

/// At the title's Reset: a draw state was cleared from `since` (timed), or
/// not cleared again (`since` none).
pub(crate) fn at_reset(since: Option<Instant>) {
    match since {
        Some(since) => {
            add(CLEARED, 1);
            add(CLEARED_NS, since.elapsed().as_nanos() as u64);
        }
        None => add(SKIPPED, 1),
    }
}

/// The lander reset `lists` landed lists: nanoseconds of their draw states'
/// clears, of their host lists' clears and of their uploads let go.
pub(crate) fn landed(lists: u64, state_ns: u64, host_ns: u64, uploads_ns: u64) {
    add(LANDED, lists);
    add(LAND_STATE_NS, state_ns);
    add(LAND_HOST_NS, host_ns);
    add(LAND_UPLOADS_NS, uploads_ns);
}

/// A landing was reset `us` microseconds after it landed.
pub(crate) fn reset_after(us: u64) {
    RESETS[LONGEST_US].fetch_max(us, Ordering::Relaxed);
}

/// With the frame line and `WOOL_CARD_TIMES`: the resets since the last
/// line, per frame.
pub(crate) fn line(frames: f64) {
    let c = RESETS.each_ref().map(|c| c.swap(0, Ordering::Relaxed));
    if !timing() || frames <= 0.0 {
        return;
    }
    tracing::info!("{}", words(&c, frames));
}

fn words(c: &[u64; 8], frames: f64) -> String {
    let n = |v: u64| v as f64 / frames;
    let ms = |ns: u64| ns as f64 / 1e6 / frames;
    format!(
        "the lists' resets (WOOL_CARD_TIMES), per frame: at the title's Reset, on the recording threads, draw states \
         cleared {:.1} in {:.3} ms, not cleared again {:.1} (WOOL_STATE_CLEAR_ONCE); on the lander thread, lists landed \
         {:.1}, their draw states cleared in {:.3} ms, their host lists cleared (scratch chunks given back) in {:.3} ms, \
         their uploads let go in {:.3} ms; the longest from a landing to its reset {:.2} ms",
        n(c[CLEARED]),
        ms(c[CLEARED_NS]),
        n(c[SKIPPED]),
        n(c[LANDED]),
        ms(c[LAND_STATE_NS]),
        ms(c[LAND_HOST_NS]),
        ms(c[LAND_UPLOADS_NS]),
        c[LONGEST_US] as f64 / 1e3,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switch_is_on_unless_turned_off() {
        for on in [None, Some(""), Some("1"), Some(" 1 "), Some("on"), Some("2")] {
            assert!(clear_once_of(on), "{on:?}");
        }
        for off in ["0", " 0 ", "off", "false", "no"] {
            assert!(!clear_once_of(Some(off)), "{off:?}");
        }
    }

    #[test]
    fn line_says_every_count() {
        let c = [400, 2_000_000, 40, 444, 4_000_000, 2_000_000, 1_000_000, 3_500];
        assert_eq!(
            words(&c, 2.0),
            "the lists' resets (WOOL_CARD_TIMES), per frame: at the title's Reset, on the recording threads, draw states \
             cleared 200.0 in 1.000 ms, not cleared again 20.0 (WOOL_STATE_CLEAR_ONCE); on the lander thread, lists landed \
             222.0, their draw states cleared in 2.000 ms, their host lists cleared (scratch chunks given back) in 1.000 ms, \
             their uploads let go in 0.500 ms; the longest from a landing to its reset 3.50 ms"
        );
    }
}
