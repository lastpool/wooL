//! The submit path's zones in the profiler (builds that are its client,
//! `wool_tracy::ON`; nothing otherwise): the title's queue calls and
//! present, the frame event wait, the layer's places around a submission
//! ([`enter`]), the stages of a submission one after another inside it
//! ([`submission`], [`to`]), and the waits and host calls inside those
//! ([`within`], [`host`]).
//!
//! A place entered is a zone until its guard goes; a stage is a zone from
//! its [`to`] until the next one or the end of the place it is in. A place
//! entered inside a stage is a zone inside the stage's, its own stages end
//! with it, and the stage goes on after it: zones end in the order they
//! began.
//! A reader of the trace finds the frames by "the title's present".
//!
//! With `WOOL_CARD_TIMES` (any build), the same places, stages and waits
//! are timed on the CPU: each its own time, without the places, stages
//! and waits inside it, threads added up, said per frame with the frame
//! line ([`line`]). That splits the layer's "preparing" by where it goes.

use std::cell::RefCell;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;
use wool_tracy::Zone;

/// A place or stage that has a zone.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Place {
    // `Host::submit`, stage by stage.
    /// Waiting for the submission lock.
    Lock,
    /// `plan_card_order`.
    Plan,
    /// `late_blocked` and the settle or wait it asks for.
    Blocked,
    /// The sweep, with the settle made for it.
    Sweep,
    /// `make_waiting`, `shadow::preparing`.
    Begin,
    /// The one write-watch asking, its rechecks and the settles they ask for.
    AskOnce,
    /// `run_deferred` of each list (with its planned fills' wait).
    Steps,
    /// `prelude` of each list.
    Preludes,
    /// `Batch::flush`.
    Flush,
    /// `ask_once_end`, `take_snapshots`, the settle for card results.
    Snapshots,
    PiecesSend,
    TextureSend,
    SmallSend,
    CardBefore,
    /// The host's `ExecuteCommandLists` of the lists, its `Signal`, the
    /// card clock's signal.
    Execute,
    /// After the send: the ranges the flight declares, until the return.
    After,
    /// A submission that is waited for: from its execute to the return.
    Sync,
    // Outside `Host::submit`.
    /// The title's `ExecuteCommandLists`, outside what is below.
    Queue,
    /// `execute_late` around its submission: joining the line of flights.
    Join,
    /// `execute_late` after the join: the settle or wait it asks for
    /// (fewer than 256 lists in the air; bottom-of-pipe writes).
    Most,
    /// `land`: landed flights' lists reset and kept.
    Land,
    /// `queue::release_held`, outside the submissions it makes.
    Release,
    /// The title's present, outside the above.
    Present,
    /// The title's queue `Signal`.
    Signal,
    /// The title's queue `Wait`.
    Wait,
    /// The frame event wait (`frame::wait`, sleeping to the tick).
    FrameWait,
}

/// A wait or host call inside a place ([`within`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    /// Waiting for flights to land, or for the card.
    Landings,
    /// Waiting for the submission lock outside a submission.
    Lock,
    /// A host call of the layer's own: list resets and closes,
    /// `ExecuteCommandLists`, `UpdateTileMappings`, signals.
    Host,
}

thread_local! {
    /// The zone of the stage this thread is in.
    static STAGE: RefCell<Option<Zone>> = const { RefCell::new(None) };
    /// With [`timed`]: the places and waits this thread is in, innermost
    /// last, each (a place by its stage) with when its time began again.
    static CLOCK: RefCell<Vec<(Slot, Instant)>> = const { RefCell::new(Vec::new()) };
}

/// What a [`CLOCK`] entry's time goes to.
#[derive(Clone, Copy)]
enum Slot {
    At(Place),
    Waiting(Kind),
}

/// How many [`Place`]s and [`Kind`]s there are.
const PLACES: usize = 26;
const KINDS: usize = 3;

/// With [`timed`], since the last [`line`]: nanoseconds in each place or
/// stage (its own), and in each kind of wait or host call.
static SPENT: [AtomicU64; PLACES] = [const { AtomicU64::new(0) }; PLACES];
static WAITED: [AtomicU64; KINDS] = [const { AtomicU64::new(0) }; KINDS];

/// Whether the places are timed (`WOOL_CARD_TIMES`).
fn timed() -> bool {
    crate::cardzones::times()
}

fn spent(slot: Slot, since: Instant, now: Instant) {
    let ns = now.duration_since(since).as_nanos() as u64;
    match slot {
        Slot::At(place) => SPENT[place as usize].fetch_add(ns, Ordering::Relaxed),
        Slot::Waiting(kind) => WAITED[kind as usize].fetch_add(ns, Ordering::Relaxed),
    };
}

/// `slot` begins inside the innermost entry, whose own time stops until it
/// ends ([`clock_leave`]).
fn clock_push(slot: Slot) {
    clock_push_at(slot, Instant::now());
}

fn clock_push_at(slot: Slot, now: Instant) {
    CLOCK.with_borrow_mut(|clock| {
        if let Some(&(outer, since)) = clock.last() {
            spent(outer, since, now);
        }
        clock.push((slot, now));
    });
}

/// A place (or a submission, whose first stage is `place`) begins.
fn clock_enter(place: Place) -> bool {
    if !timed() {
        return false;
    }
    clock_push(Slot::At(place));
    true
}

/// The innermost entry ends; the one around it counts again.
fn clock_leave() {
    clock_leave_at(Instant::now());
}

fn clock_leave_at(now: Instant) {
    CLOCK.with_borrow_mut(|clock| {
        if let Some((slot, since)) = clock.pop() {
            spent(slot, since, now);
        }
        if let Some(outer) = clock.last_mut() {
            outer.1 = now;
        }
    });
}

fn of(place: Place) -> Zone {
    use wool_tracy::location as at;
    if !wool_tracy::connected() {
        return Zone::off();
    }
    Zone::at(match place {
        Place::Lock => at!("submit: the submission lock"),
        Place::Plan => at!("submit: plan_card_order"),
        Place::Blocked => at!("submit: late_blocked"),
        Place::Sweep => at!("submit: sweep"),
        Place::Begin => at!("submit: make_waiting"),
        Place::AskOnce => at!("submit: the write-watch asking"),
        Place::Steps => at!("submit: steps (copies, refreshes, fills)"),
        Place::Preludes => at!("submit: preludes"),
        Place::Flush => at!("submit: flushes"),
        Place::Snapshots => at!("submit: snapshots"),
        Place::PiecesSend => at!("submit: pieces_send"),
        Place::TextureSend => at!("submit: texture_send"),
        Place::SmallSend => at!("submit: small_send"),
        Place::CardBefore => at!("submit: card_before"),
        Place::Execute => at!("submit: execute and signal"),
        Place::After => at!("submit: after the send"),
        Place::Sync => at!("submit: waited-for submission"),
        Place::Queue => at!("the title's ExecuteCommandLists"),
        Place::Join => at!("execute_late: join the line"),
        Place::Most => at!("execute_late: the wait under 256 lists"),
        Place::Land => at!("land: lists reset"),
        Place::Release => at!("release_held"),
        Place::Present => at!("the title's present"),
        Place::Signal => at!("the title's queue Signal"),
        Place::Wait => at!("the title's queue Wait"),
        Place::FrameWait => at!("frame event wait"),
    })
}

/// A place's zone and the stage it interrupts, until the guard goes.
#[must_use]
pub(crate) struct Opened {
    zone: Option<Zone>,
    outer: Option<Zone>,
    /// Timed ([`timed`]): its time ends with the guard.
    timed: bool,
}

/// In `place` until the guard goes.
pub(crate) fn enter(place: Place) -> Opened {
    let timed = clock_enter(place);
    if !wool_tracy::ON {
        return Opened { zone: None, outer: None, timed };
    }
    let zone = of(place);
    let outer = STAGE.with(|s| s.take());
    Opened { zone: Some(zone), outer, timed }
}

/// `Host::submit` until the guard goes: its first stage is the lock.
pub(crate) fn submission() -> Opened {
    let timed = clock_enter(Place::Lock);
    if !wool_tracy::ON {
        return Opened { zone: None, outer: None, timed };
    }
    let zone = wool_tracy::zone!("submission");
    let outer = STAGE.with(|s| s.replace(Some(of(Place::Lock))));
    Opened { zone: Some(zone), outer, timed }
}

impl Drop for Opened {
    fn drop(&mut self) {
        if self.timed {
            clock_leave();
        }
        if !wool_tracy::ON {
            return;
        }
        // Its last stage, then itself, then the stage it interrupted
        // goes on: zones end in the order they began.
        drop(STAGE.with(|s| s.take()));
        drop(self.zone.take());
        let outer = self.outer.take();
        STAGE.with(|s| *s.borrow_mut() = outer);
    }
}

/// The next stage of a submission (or the next part of a place).
pub(crate) fn to(place: Place) {
    if timed() {
        let now = Instant::now();
        CLOCK.with_borrow_mut(|clock| {
            if let Some(last) = clock.last_mut()
                && let (Slot::At(_), since) = *last
            {
                spent(last.0, since, now);
                *last = (Slot::At(place), now);
            }
        });
    }
    if !wool_tracy::ON {
        return;
    }
    drop(STAGE.with(|s| s.take()));
    let next = of(place);
    STAGE.with(|s| *s.borrow_mut() = Some(next));
}

/// A wait or host call's zone, and with [`timed`] its time, until the
/// guard goes.
#[must_use]
pub(crate) struct Within {
    _zone: Zone,
    timed: bool,
}

impl Drop for Within {
    fn drop(&mut self) {
        if self.timed {
            clock_leave();
        }
    }
}

/// A wait or host call, a zone until it goes.
pub(crate) fn within(kind: Kind) -> Within {
    use wool_tracy::location as at;
    let timed = timed();
    if timed {
        clock_push(Slot::Waiting(kind));
    }
    if !wool_tracy::connected() {
        return Within { _zone: Zone::off(), timed };
    }
    let zone = Zone::at(match kind {
        Kind::Landings => at!("wait: landings or the card"),
        Kind::Lock => at!("wait: the submission lock"),
        Kind::Host => at!("host call"),
    });
    Within { _zone: zone, timed }
}

/// `f`, a host call of the layer's own ([`Kind::Host`]).
pub(crate) fn host<R>(f: impl FnOnce() -> R) -> R {
    let _host = within(Kind::Host);
    f()
}

/// Every [`Place`], in order, and its words in [`line`]: those of a
/// submission's stages first (through [`Place::Sync`]).
const ALL: [(Place, &str); PLACES] = [
    (Place::Lock, "the submission lock"),
    (Place::Plan, "plan_card_order"),
    (Place::Blocked, "late_blocked"),
    (Place::Sweep, "sweep"),
    (Place::Begin, "make_waiting"),
    (Place::AskOnce, "the write-watch asking"),
    (Place::Steps, "steps (copies, refreshes, fills)"),
    (Place::Preludes, "preludes"),
    (Place::Flush, "flushes"),
    (Place::Snapshots, "snapshots"),
    (Place::PiecesSend, "pieces_send"),
    (Place::TextureSend, "texture_send"),
    (Place::SmallSend, "small_send"),
    (Place::CardBefore, "card_before"),
    (Place::Execute, "execute and signal"),
    (Place::After, "after the send"),
    (Place::Sync, "a waited-for submission"),
    (Place::Queue, "the title's ExecuteCommandLists, outside its submissions"),
    (Place::Join, "execute_late: joining the line"),
    (Place::Most, "execute_late: the wait under 256 lists"),
    (Place::Land, "landed lists reset"),
    (Place::Release, "release_held"),
    (Place::Present, "the title's present"),
    (Place::Signal, "the title's queue Signal"),
    (Place::Wait, "the title's queue Wait"),
    (Place::FrameWait, "the frame event wait"),
];

/// With the frame line and [`timed`]: each place's, stage's and wait's own
/// CPU time since the last line, per frame.
pub(crate) fn line(frames: f64) {
    let spent = SPENT.each_ref().map(|c| c.swap(0, Ordering::Relaxed));
    let waited = WAITED.each_ref().map(|c| c.swap(0, Ordering::Relaxed));
    if !timed() || frames <= 0.0 {
        return;
    }
    tracing::info!("{}", line_words(&spent, &waited, frames));
}

/// [`line`]'s words for nanoseconds `spent` and `waited` over `frames`:
/// the places of each group from the most time down, those under 5
/// microseconds a frame left out.
fn line_words(spent: &[u64; PLACES], waited: &[u64; KINDS], frames: f64) -> String {
    let ms = |ns: u64| ns as f64 / 1e6 / frames;
    let group = |range: std::ops::Range<usize>| {
        let mut items: Vec<(usize, f64)> = range.map(|i| (i, ms(spent[i]))).filter(|&(_, v)| v >= 0.005).collect();
        items.sort_by(|a, b| b.1.total_cmp(&a.1));
        let sum: f64 = items.iter().map(|i| i.1).sum();
        let list = items.iter().map(|&(i, v)| format!("{} {v:.3}", ALL[i].1)).collect::<Vec<_>>().join(", ");
        (sum, if list.is_empty() { "none".to_owned() } else { list })
    };
    let sync = Place::Sync as usize;
    let (inside, inside_list) = group(0..sync + 1);
    let (around, around_list) = group(sync + 1..PLACES);
    format!(
        "the layer's CPU time in the title's queue calls by where it went (WOOL_CARD_TIMES), per frame in ms, each \
         its own without the places and waits inside it, threads added up: in submissions {inside:.3} ({inside_list}); \
         around them {around:.3} ({around_list}); waiting for landings or the card {:.3}, for the submission lock \
         {:.3}; the layer's host calls {:.3}",
        ms(waited[Kind::Landings as usize]),
        ms(waited[Kind::Lock as usize]),
        ms(waited[Kind::Host as usize]),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every place is in [`ALL`] once, at its own index, and the counts
    /// match the enums.
    #[test]
    fn places_are_listed_in_order() {
        for (i, &(place, _)) in ALL.iter().enumerate() {
            assert_eq!(place as usize, i, "{place:?}");
        }
        assert_eq!(Place::FrameWait as usize + 1, PLACES);
        assert_eq!(Kind::Host as usize + 1, KINDS);
    }

    #[test]
    fn line_says_each_group_from_the_most_down() {
        let mut spent = [0u64; PLACES];
        spent[Place::Steps as usize] = 3_000_000;
        spent[Place::Plan as usize] = 1_000_000;
        spent[Place::Sweep as usize] = 4_000; // under 5 µs a frame over 2 frames: left out
        spent[Place::Queue as usize] = 2_000_000;
        let waited = [500_000, 0, 1_200_000];
        assert_eq!(
            line_words(&spent, &waited, 2.0),
            "the layer's CPU time in the title's queue calls by where it went (WOOL_CARD_TIMES), per frame in ms, each \
             its own without the places and waits inside it, threads added up: in submissions 2.000 (steps (copies, \
             refreshes, fills) 1.500, plan_card_order 0.500); around them 1.000 (the title's ExecuteCommandLists, \
             outside its submissions 1.000); waiting for landings or the card 0.250, for the submission lock 0.000; \
             the layer's host calls 0.600"
        );
    }

    /// The clock: a place inside a stage, and a wait inside a wait, each
    /// time counted once.
    #[test]
    fn nested_places_and_waits_count_once() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + std::time::Duration::from_millis(ms);
        let before = (SPENT[Place::Steps as usize].load(Ordering::Relaxed), WAITED[Kind::Host as usize].load(Ordering::Relaxed));
        // A stage from 0 to 12, with a wait inside it from 2 to 7, and a host call
        // inside that wait from 3 to 5.
        clock_push_at(Slot::At(Place::Steps), at(0));
        clock_push_at(Slot::Waiting(Kind::Lock), at(2));
        clock_push_at(Slot::Waiting(Kind::Host), at(3));
        clock_leave_at(at(5));
        clock_leave_at(at(7));
        clock_leave_at(at(12));
        assert!(CLOCK.with_borrow(Vec::is_empty));
        let after = (SPENT[Place::Steps as usize].load(Ordering::Relaxed), WAITED[Kind::Host as usize].load(Ordering::Relaxed));
        // The stage: 0-2 and 7-12; the host call 3-5 (the lock's 2-3 and 5-7 are its own).
        assert_eq!(after.0 - before.0, 7_000_000);
        assert_eq!(after.1 - before.1, 2_000_000);
    }
}
