//! Fills of table constant views done at the list's close, on the thread
//! that records it, instead of by the submitting thread at submission.
//! A fill the close does not take stays a step of the submission.
//!
//! A table's constant view reads its bytes from the list's scratch memory,
//! filled from title memory (`draw.rs` `table_constants`). A fill whose
//! source lies in the transient pool, the one reservation labelled GPU
//! execute-read (`crate::regions::in_execute_read`), is done when the
//! title closes the list (`HostList::close`, at the title's Close or at a
//! cut): the GPU never writes that memory, so no title copy, shader or
//! flight changes it and no step of a submission orders against it; its
//! pages are reused only once the GPU passed the submission that released
//! them; the title's upload functions write a range before they bind it;
//! and what the title hands its callers to write is written by the
//! recording context before it closes the list (the premise; the check
//! below counts it).
//!
//! The uniform block's copies of constant views (`StepFrom::FillBlock`,
//! `crate::draw` `scratch_copy`) read the fed graphics heap's frame heaps
//! and pools, not the transient pool. `WOOL_BELL_FILL_AT_CLOSE` decides
//! theirs ([`block_fills`]): held for the close where their bytes lie in the
//! fed heap outside the ranges the card alone writes, whose title memory
//! only the CPU writes (the default, or `1`); at the submission as every
//! other fill (`0`); or at the submission with their bytes taken at the
//! close too and compared at the submission, counted and the first ones
//! said (`check`), to show whether the CPU writes any of them between a
//! list's close and its submission.

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::OnceLock;

/// Where the uniform block's fills are done ([`block_fills`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum BlockFills {
    /// At the submission, as every other fill (`WOOL_BELL_FILL_AT_CLOSE=0`).
    Submission,
    /// At the submission, their bytes also taken at the close and compared
    /// (`check`).
    Check,
    /// Held for the close where only the CPU writes their bytes (the
    /// default, or `1`).
    Close,
}

/// `WOOL_BELL_FILL_AT_CLOSE`, read once and said once.
pub(crate) fn block_fills() -> BlockFills {
    static MODE: OnceLock<BlockFills> = OnceLock::new();
    *MODE.get_or_init(|| {
        let value = std::env::var("WOOL_BELL_FILL_AT_CLOSE").ok();
        let mode = block_fills_of(value.as_deref());
        let switch = crate::switches::of("WOOL_BELL_FILL_AT_CLOSE", value.as_deref().filter(|v| !is_check(v)), true);
        tracing::info!(
            "the uniform block's copies of constant views, held for the list's close: {} ({})",
            match mode {
                BlockFills::Check => "off (from the environment, WOOL_BELL_FILL_AT_CLOSE=check)".to_owned(),
                _ => switch.said("WOOL_BELL_FILL_AT_CLOSE"),
            },
            match mode {
                BlockFills::Submission => "filled at the submission",
                BlockFills::Check => "filled at the submission, their bytes taken at the close too and compared",
                BlockFills::Close => "where only the CPU writes their bytes",
            }
        );
        mode
    })
}

/// [`block_fills`] of the switch's value, the spaces around it left out:
/// `check` compares, an off value (`0`, `off`, `false`, `no`) fills at the
/// submission, anything else (unset included) holds them for the close.
fn block_fills_of(value: Option<&str>) -> BlockFills {
    if value.is_some_and(is_check) {
        return BlockFills::Check;
    }
    match wool_shader::switch_value(value) {
        Some(false) => BlockFills::Submission,
        _ => BlockFills::Close,
    }
}

/// Whether a value of `WOOL_BELL_FILL_AT_CLOSE` is `check`.
fn is_check(value: &str) -> bool {
    value.trim().eq_ignore_ascii_case("check")
}

/// Since the last line, with [`BlockFills::Check`]: the uniform block's
/// fills compared, those whose bytes differed and their bytes; of those
/// that differed, the ones in the card's own ranges and the ones outside
/// the fed heap; of all compared, those in the card's own ranges and
/// those outside the fed heap; fills with no close to compare against.
static CHECKED: [AtomicU64; 8] = [const { AtomicU64::new(0) }; 8];
mod checked {
    pub(super) const COMPARED: usize = 0;
    pub(super) const DIFFERED: usize = 1;
    pub(super) const DIFFERED_BYTES: usize = 2;
    pub(super) const DIFFERED_OWN: usize = 3;
    pub(super) const DIFFERED_OUTSIDE: usize = 4;
    pub(super) const OWN: usize = 5;
    pub(super) const OUTSIDE: usize = 6;
    pub(super) const UNCLOSED: usize = 7;
}

fn checked(at: usize, n: u64) {
    CHECKED[at].fetch_add(n, Relaxed);
}

/// Since the last report: fills done at a close and their bytes, their
/// microseconds summed over threads, the closes that did any; fills left
/// to the submission with the source outside the transient pool, and the
/// bytes of those left; fills held for a
/// close that the submission did (no close came); the check's fills
/// compared, different and their bytes that differ.
#[cfg(feature = "diagnostics")]
static COUNTS: [AtomicU64; 11] = [const { AtomicU64::new(0) }; 11];

#[cfg(feature = "diagnostics")]
mod at {
    pub(super) const DONE: usize = 0;
    pub(super) const DONE_BYTES: usize = 1;
    pub(super) const DONE_US: usize = 2;
    pub(super) const CLOSES: usize = 3;
    pub(super) const LEFT_ELSEWHERE: usize = 4;
    pub(super) const LEFT: usize = 5;
    pub(super) const LEFT_BYTES: usize = 6;
    pub(super) const UNCLOSED: usize = 7;
    pub(super) const COMPARED: usize = 8;
    pub(super) const DIFFERENT: usize = 9;
    pub(super) const DIFFERENT_BYTES: usize = 10;
}

#[cfg(feature = "diagnostics")]
fn add(i: usize, n: u64) {
    COUNTS[i].fetch_add(n, Relaxed);
}

/// A list's fills held for its close: (destination in its scratch memory,
/// source in title memory, bytes); with the check, the bytes each copied
/// and where they are kept.
#[derive(Default)]
pub(crate) struct AtClose {
    fills: Vec<(usize, usize, usize)>,
    /// With [`BlockFills::Check`]: the uniform block's fills left to the
    /// submission (source, bytes), their bytes at the close one after
    /// another, and how many of them the close took.
    checks: Vec<(usize, usize)>,
    checks_kept: Vec<u8>,
    checks_taken: usize,
    #[cfg(feature = "diagnostics")]
    kept: Vec<u8>,
    /// (source, bytes, offset in `kept`).
    #[cfg(feature = "diagnostics")]
    copied: Vec<(usize, usize, usize)>,
}

impl AtClose {
    /// Whether a fill of `len` bytes from `src` (made by `from`) is held for
    /// the close, then held; else it stays a step of the submission.
    pub(crate) fn hold(&mut self, dst: usize, src: usize, len: usize, from: crate::host::StepFrom) -> bool {
        let block = from == crate::host::StepFrom::FillBlock;
        if !block && from != crate::host::StepFrom::FillTable {
            return false;
        }
        self.hold_as(dst, src, len, if block { block_fills() } else { BlockFills::Submission })
    }

    /// [`Self::hold`] of a table's fill (`mode` [`BlockFills::Submission`])
    /// or a uniform block's (`mode` as the switch says).
    fn hold_as(&mut self, dst: usize, src: usize, len: usize, mode: BlockFills) -> bool {
        if mode == BlockFills::Close && crate::heapfeed::cpu_written(src, len) {
            self.fills.push((dst, src, len));
            return true;
        }
        if !crate::bellcpu::regions(|| crate::regions::in_execute_read(src, len)) {
            if mode == BlockFills::Check {
                self.checks.push((src, len));
            }
            #[cfg(feature = "diagnostics")]
            {
                add(at::LEFT_ELSEWHERE, 1);
                add(at::LEFT, 1);
                add(at::LEFT_BYTES, len as u64);
            }
            return false;
        }
        self.fills.push((dst, src, len));
        true
    }

    /// The held fills, done now on this thread: at the list's close, or
    /// (`closed` false) by the submission for a list that came to it
    /// without one.
    pub(crate) fn run(&mut self, closed: bool) {
        if closed {
            self.take_checks();
        }
        if self.fills.is_empty() {
            return;
        }
        let _zone = wool_tracy::zone!("list: fills of table constant views at the close");
        // With `WOOL_CARD_TIMES`: their time (`crate::bellcpu`).
        let timed = crate::bellcpu::timing().then(std::time::Instant::now);
        #[cfg(feature = "diagnostics")]
        let started = std::time::Instant::now();
        for &(dst, src, len) in &self.fills {
            // Its source in place where views the runtime mapped show it
            // (`crate::safecopy::read`), as the step at submission reads it.
            let read = crate::safecopy::step();
            // With the check, the bytes are kept for [`Self::check`].
            #[cfg(feature = "diagnostics")]
            {
                let offset = self.kept.len();
                self.kept.resize(offset + len, 0);
                crate::host::copy_mapped(self.kept[offset..].as_mut_ptr(), src as *const u8, len, false);
                // SAFETY: `dst` is `len` bytes of the list's scratch memory,
                // which it holds until its reset; `kept` is ours.
                unsafe { std::ptr::copy_nonoverlapping(self.kept[offset..].as_ptr(), dst as *mut u8, len) };
                self.copied.push((src, len, offset));
            }
            #[cfg(not(feature = "diagnostics"))]
            crate::host::copy_mapped(dst as *mut u8, src as *const u8, len, false);
            #[cfg(feature = "diagnostics")]
            crate::safecopy::count_step(crate::host::StepFrom::FillTable, read.how(), len);
            drop(read);
            #[cfg(feature = "diagnostics")]
            add(if closed { at::DONE_BYTES } else { at::LEFT_BYTES }, len as u64);
        }
        #[cfg(feature = "diagnostics")]
        {
            let n = self.fills.len() as u64;
            if closed {
                add(at::DONE, n);
                add(at::CLOSES, 1);
                add(at::DONE_US, started.elapsed().as_micros() as u64);
            } else {
                add(at::UNCLOSED, n);
                add(at::LEFT, n);
            }
        }
        #[cfg(not(feature = "diagnostics"))]
        let _ = closed;
        if let Some(timed) = timed {
            let bytes = self.fills.iter().map(|f| f.2 as u64).sum();
            crate::bellcpu::closed(closed, self.fills.len() as u64, bytes, timed);
        }
        self.fills.clear();
    }

    /// Diagnostics builds, at the list's submission: each fill's bytes, kept
    /// at the close, against its source now, which the fill at submission
    /// would copy.
    #[cfg(feature = "diagnostics")]
    pub(crate) fn check(&mut self) {
        if self.copied.is_empty() {
            return;
        }
        static SAID: AtomicU64 = AtomicU64::new(0);
        let mut now: Vec<u8> = Vec::new();
        for &(src, len, offset) in &self.copied {
            now.clear();
            now.resize(len, 0);
            // Read as the fill at submission reads it.
            let read = crate::safecopy::step();
            crate::host::copy_mapped(now.as_mut_ptr(), src as *const u8, len, false);
            drop(read);
            add(at::COMPARED, 1);
            let then = &self.kept[offset..offset + len];
            if then != now.as_slice() {
                let differ = then.iter().zip(&now).filter(|(a, b)| a != b).count();
                let first = then.iter().zip(&now).position(|(a, b)| a != b).unwrap_or(0);
                add(at::DIFFERENT, 1);
                add(at::DIFFERENT_BYTES, differ as u64);
                if SAID.fetch_add(1, Relaxed) < 16 {
                    tracing::warn!(
                        "fills of table constant views: one filled at its list's close differs from its source at \
                         submission: {src:#x}+{len:#x}, {differ} bytes, the first at +{first:#x} ({}) (the first 16)",
                        crate::regions::describe(crate::regions::base_of(src))
                    );
                }
            }
        }
        self.kept.clear();
        self.copied.clear();
    }

    /// With [`BlockFills::Check`], at the list's close: the bytes of the
    /// uniform block's fills left to the submission, as they are now.
    fn take_checks(&mut self) {
        if self.checks_taken == self.checks.len() {
            return;
        }
        for &(src, len) in &self.checks[self.checks_taken..] {
            let at = self.checks_kept.len();
            self.checks_kept.resize(at + len, 0);
            // Read as the fill at submission reads it.
            let read = crate::safecopy::step();
            crate::host::copy_mapped(self.checks_kept[at..].as_mut_ptr(), src as *const u8, len, false);
            drop(read);
        }
        self.checks_taken = self.checks.len();
    }

    /// With [`BlockFills::Check`], at the list's submission (before its
    /// fills): each of the uniform block's fills taken at the close against
    /// its source now, which the fill at submission copies. Counted
    /// ([`CHECKED`]); the first that differ are said.
    pub(crate) fn compare(&mut self) {
        if self.checks.is_empty() {
            return;
        }
        static SAID: AtomicU64 = AtomicU64::new(0);
        let mut now: Vec<u8> = Vec::new();
        let mut at = 0;
        for (i, &(src, len)) in self.checks.iter().enumerate() {
            if i >= self.checks_taken {
                checked(checked::UNCLOSED, 1);
                continue;
            }
            let own = crate::heapfeed::cards_own_meets(src, len);
            let outside = !crate::heapfeed::holds(src as u64, len as u64);
            checked(checked::COMPARED, 1);
            checked(checked::OWN, u64::from(own));
            checked(checked::OUTSIDE, u64::from(outside));
            now.clear();
            now.resize(len, 0);
            let read = crate::safecopy::step();
            crate::host::copy_mapped(now.as_mut_ptr(), src as *const u8, len, false);
            drop(read);
            let then = &self.checks_kept[at..at + len];
            at += len;
            if then == now.as_slice() {
                continue;
            }
            let differ = then.iter().zip(&now).filter(|(a, b)| a != b).count();
            checked(checked::DIFFERED, 1);
            checked(checked::DIFFERED_BYTES, differ as u64);
            checked(checked::DIFFERED_OWN, u64::from(own));
            checked(checked::DIFFERED_OUTSIDE, u64::from(outside));
            if SAID.fetch_add(1, Relaxed) < 16 {
                let first = then.iter().zip(&now).position(|(a, b)| a != b).unwrap_or(0);
                tracing::warn!(
                    "the uniform block's fills (WOOL_BELL_FILL_AT_CLOSE=check): one taken at its list's close differs \
                     from its source at submission: {src:#x}+{len:#x}, {differ} bytes, the first at +{first:#x}; in the \
                     card's own ranges {own}, outside the fed heap {outside} (the first 16)"
                );
            }
        }
        self.checks.clear();
        self.checks_kept.clear();
        self.checks_taken = 0;
    }

    /// Whether no fill is held (nor any kept for the check).
    pub(crate) fn is_empty(&self) -> bool {
        self.fills.is_empty() && self.checks.is_empty()
    }

    /// At the list's reset.
    pub(crate) fn reuse(&mut self) {
        use crate::host::Reuse;
        self.fills.reuse();
        self.checks.reuse();
        self.checks_kept.reuse();
        self.checks_taken = 0;
        #[cfg(feature = "diagnostics")]
        {
            self.kept.reuse();
            self.copied.reuse();
        }
    }
}

/// Diagnostics: the report's line, per frame.
#[cfg(feature = "diagnostics")]
pub(crate) fn line(frames: f64) {
    let c: Vec<f64> = COUNTS.iter().map(|c| c.swap(0, Relaxed) as f64).collect();
    let f = |i: usize| c[i] / frames;
    if f(at::DONE) + f(at::LEFT) == 0.0 {
        return;
    }
    let check = format!(
        "; check: {:.0} compared with their source at submission, {:.1} different ({:.0} bytes)",
        f(at::COMPARED),
        f(at::DIFFERENT),
        f(at::DIFFERENT_BYTES)
    );
    tracing::debug!(
        "  fills of table constant views per frame: {:.0} done at their list's close ({:.2} MB, {:.2} ms summed over the \
         recording threads, at {:.0} closes); {:.0} left to the submission ({:.2} MB): {:.0} with the source \
         outside the transient pool, {:.0} held for a close that did not come{check}",
        f(at::DONE),
        f(at::DONE_BYTES) / 1e6,
        f(at::DONE_US) / 1e3,
        f(at::CLOSES),
        f(at::LEFT),
        f(at::LEFT_BYTES) / 1e6,
        f(at::LEFT_ELSEWHERE),
        f(at::UNCLOSED),
    );
}

/// With [`BlockFills::Check`], with the frame line: the check's counts since
/// the last line, per frame.
pub(crate) fn block_line(frames: f64) {
    let c = CHECKED.each_ref().map(|c| c.swap(0, Relaxed));
    if block_fills() != BlockFills::Check || frames <= 0.0 {
        return;
    }
    let since = DIFFERED_SINCE.fetch_add(c[checked::DIFFERED], Relaxed) + c[checked::DIFFERED];
    tracing::info!("{}", block_words(&c, since, frames));
}

fn block_words(c: &[u64; 8], since: u64, frames: f64) -> String {
    let n = |v: u64| v as f64 / frames;
    format!(
        "the uniform block's fills (WOOL_BELL_FILL_AT_CLOSE=check), per frame: {:.1} compared between their list's close \
         and its submission, {:.2} differed ({:.1} bytes; in the card's own ranges {:.2}, outside the fed heap {:.2}); of \
         those compared, in the card's own ranges {:.1}, outside the fed heap {:.1}; with no close to compare against \
         {:.1}; since the start: {since} differed",
        n(c[checked::COMPARED]),
        n(c[checked::DIFFERED]),
        n(c[checked::DIFFERED_BYTES]),
        n(c[checked::DIFFERED_OWN]),
        n(c[checked::DIFFERED_OUTSIDE]),
        n(c[checked::OWN]),
        n(c[checked::OUTSIDE]),
        n(c[checked::UNCLOSED]),
    )
}

/// [`BlockFills::Check`]'s fills that differed since the start.
static DIFFERED_SINCE: AtomicU64 = AtomicU64::new(0);

#[cfg(test)]
mod block_tests {
    use super::*;

    #[test]
    fn switch_values() {
        assert_eq!(block_fills_of(None), BlockFills::Close, "unset: on");
        for on in ["", "1", " 1 ", "on", "2", "yes"] {
            assert_eq!(block_fills_of(Some(on)), BlockFills::Close, "{on:?}");
        }
        for off in ["0", " 0 ", "off", "false", "no"] {
            assert_eq!(block_fills_of(Some(off)), BlockFills::Submission, "{off:?}");
        }
        for check in ["check", "CHECK", " Check "] {
            assert_eq!(block_fills_of(Some(check)), BlockFills::Check, "{check:?}");
        }
    }

    /// A check taken at the close against the source now: the same bytes
    /// count nothing that differs; a byte written after the close does.
    #[test]
    fn compare_counts_bytes_written_after_the_close() {
        let source: Vec<u8> = (0..64u8).collect();
        let mut at_close = AtClose::default();
        at_close.checks.push((source.as_ptr() as usize, 32));
        at_close.checks.push((source.as_ptr() as usize + 32, 32));
        at_close.take_checks();
        assert_eq!(at_close.checks_taken, 2);
        assert_eq!(&at_close.checks_kept[..], &source[..]);
        assert!(!at_close.is_empty());
        // One byte of the second written after the close: the kept bytes differ there.
        at_close.checks_kept[40] ^= 0xff;
        let then = (CHECKED[checked::COMPARED].load(Relaxed), CHECKED[checked::DIFFERED].load(Relaxed));
        at_close.compare();
        let now = (CHECKED[checked::COMPARED].load(Relaxed), CHECKED[checked::DIFFERED].load(Relaxed));
        assert!(now.0 >= then.0 + 2 && now.1 > then.1);
        assert!(at_close.is_empty() && at_close.checks_kept.is_empty() && at_close.checks_taken == 0);
    }

    /// Where a fill goes by mode, for a source outside the fed heap and the
    /// transient pool (no heap or reservation is known in a test): left to
    /// the submission in every mode, and kept for the check in `check`.
    #[test]
    fn hold_rule_by_mode() {
        let source = [0u8; 16];
        let src = source.as_ptr() as usize;
        for mode in [BlockFills::Submission, BlockFills::Check, BlockFills::Close] {
            let mut at_close = AtClose::default();
            assert!(!at_close.hold_as(0x1000, src, 16, mode), "{mode:?}");
            assert!(at_close.fills.is_empty(), "{mode:?}");
            assert_eq!(at_close.checks.len(), usize::from(mode == BlockFills::Check), "{mode:?}");
        }
        // A table's fill is never kept for the check.
        let mut at_close = AtClose::default();
        assert!(!at_close.hold(0x1000, src, 16, crate::host::StepFrom::FillTable));
        assert!(at_close.checks.is_empty());
        // Neither are other steps' fills held.
        assert!(!at_close.hold(0x1000, src, 16, crate::host::StepFrom::FillRoot));
    }

    #[test]
    fn line_says_every_count() {
        let c = [3000, 2, 40, 1, 0, 5, 7, 4];
        let line = block_words(&c, 9, 2.0);
        assert_eq!(
            line,
                "the uniform block's fills (WOOL_BELL_FILL_AT_CLOSE=check), per frame: 1500.0 compared between their \
                 list's close and its submission, 1.00 differed (20.0 bytes; in the card's own ranges 0.50, outside the \
                 fed heap 0.00); of those compared, in the card's own ranges 2.5, outside the fed heap 3.5; with no close \
                 to compare against 2.0; since the start: 9 differed"
        );
    }
}
