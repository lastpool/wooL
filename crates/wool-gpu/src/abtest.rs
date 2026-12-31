//! `WOOL_AB=<switch>[+<switch>...][,<seconds>]`: turns switches on and off,
//! over and over, while the title runs (2 seconds each way unless said), so
//! that both ways are measured in one scene.
//!
//! Two runs of one save differ by more than most changes are worth: what
//! drives and walks past changes the draws of a frame, and 1,000 draws are
//! 1.7 ms (RTX 4080, DLSS Quality, standing in one street, 2026-12-21).
//!
//! Several switches (8 at most) go by patterns of their own ([`on_in`]): in
//! every 16 stretches each is on in 8, and any two are both on in 4, both
//! off in 4 and one of them on in 8, so each switch's part can be told from
//! the others' and is measured over the whole run.
//!
//! Each stretch's frames are logged at its end with their draws and the
//! time their submissions took to prepare:
//! `ab|<switches>|<1 or 0 for each>|<unix ms>|<us>:<draws>:<prep us> ...`.
//! The first frames of a stretch still have work of the one before in them;
//! whoever reads the lines leaves them out.
//!
//! Only for switches that ask here: the flags of `crate::perf_flags`, those
//! that call [`pick`], and those that are told ([`on_ab_turn`]). A switch must
//! be one that can change between two uses.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Switches at most: those [`on_in`] has a pattern for.
const MOST: usize = 8;

/// Whether `WOOL_AB` names a switch; false until [`frame`] first ran.
static ACTIVE: AtomicBool = AtomicBool::new(false);
/// The stretch it is.
static STRETCH: AtomicU32 = AtomicU32::new(0);

#[derive(Debug, PartialEq)]
struct Asked {
    switches: Vec<String>,
    lasts: Duration,
}

fn asked() -> Option<&'static Asked> {
    static ASKED: OnceLock<Option<Asked>> = OnceLock::new();
    ASKED.get_or_init(|| parse(&std::env::var("WOOL_AB").ok()?)).as_ref()
}

fn parse(value: &str) -> Option<Asked> {
    let (names, seconds) = value.split_once(',').unwrap_or((value, "2"));
    let seconds: f64 = seconds.trim().parse().ok().filter(|s| (0.2..=600.0).contains(s))?;
    let switches: Vec<_> = names.split('+').map(|n| n.trim().to_owned()).collect();
    (switches.len() <= MOST && switches.iter().all(|n| n.starts_with("WOOL_")))
        .then(|| Asked { switches, lasts: Duration::from_secs_f64(seconds) })
}

/// Whether switch number `switch` is on in stretch `stretch`: Walsh
/// functions, of those the ones that also change at every even stretch's
/// end, so that none is as slow as the scene.
fn on_in(switch: usize, stretch: u32) -> bool {
    (stretch & (2 * switch as u32 + 1)).count_ones() % 2 == 1
}

/// Whether `WOOL_AB` names `switch`: for what is made once, ahead of the
/// first present, and must be able to go both ways then.
#[cold]
pub(crate) fn names(switch: &str) -> bool {
    asked().is_some_and(|a| a.switches.iter().any(|name| name == switch))
}

/// The switch's value now: `normal` unless `WOOL_AB` names it.
#[inline]
pub(crate) fn pick(switch: &str, normal: bool) -> bool {
    if ACTIVE.load(Relaxed) { flipped(switch).unwrap_or(normal) } else { normal }
}

/// Which way `switch` is, if it is one `WOOL_AB` names.
#[cold]
fn flipped(switch: &str) -> Option<bool> {
    let at = asked()?.switches.iter().position(|name| name == switch)?;
    Some(on_in(at, STRETCH.load(Relaxed)))
}

/// A switch, and what is called with the way it goes.
type Told = (&'static str, fn(bool));

/// Those who are told of a switch's turns ([`on_ab_turn`]).
static TOLD: Mutex<Vec<Told>> = Mutex::new(Vec::new());

/// Has `tell` called with the way `switch` goes whenever `WOOL_AB` turns it:
/// for what stands as it was put, and so cannot ask [`pick`] at each use. The
/// first call comes at the first present and says off, as all switches begin.
/// The thread that presents calls it, between two frames: it must be quick.
/// `false`, and never a call, where `WOOL_AB` does not name `switch`.
pub fn on_ab_turn(switch: &'static str, tell: fn(bool)) -> bool {
    let named = names(switch);
    if named {
        TOLD.lock().unwrap_or_else(|e| e.into_inner()).push((switch, tell));
    }
    named
}

/// Tells those of `told` whose switch goes another way in stretch `now` than
/// in `was`; all of them at the first stretch (`was` is `None`).
fn tell(told: &[Told], switches: &[String], was: Option<u32>, now: u32) {
    for (switch, tell) in told {
        let Some(at) = switches.iter().position(|name| name == switch) else { continue };
        let way = on_in(at, now);
        if was.is_none_or(|was| on_in(at, was) != way) {
            tell(way);
        }
    }
}

struct Stretch {
    since: Instant,
    frames: Vec<[u32; 3]>,
}

/// Once per present: the time since the one before, the draws, and what the
/// submissions took to prepare.
pub(crate) fn frame(us: u32, draws: u64, prep_us: u64) {
    let Some(asked) = asked() else { return };
    if let Some((was, now)) = counted(asked, us, draws, prep_us) {
        // (A copy, so that no lock is held while they are called.)
        let told = TOLD.lock().unwrap_or_else(|e| e.into_inner()).clone();
        tell(&told, &asked.switches, was, now);
    }
}

/// Counts a frame. The stretch before and the one that begins, where one does
/// (none before the first).
fn counted(Asked { switches, lasts }: &Asked, us: u32, draws: u64, prep_us: u64) -> Option<(Option<u32>, u32)> {
    static NOW: Mutex<Option<Stretch>> = Mutex::new(None);
    let now = Instant::now();
    let mut stretch = NOW.lock().unwrap_or_else(|e| e.into_inner());
    let first = stretch.is_none();
    let stretch = stretch.get_or_insert_with(|| {
        tracing::info!(?switches, seconds = lasts.as_secs_f64(), "WOOL_AB: the switches go on and off");
        ACTIVE.store(true, Relaxed);
        Stretch { since: now, frames: Vec::new() }
    });
    stretch.frames.push([us, u32::try_from(draws).unwrap_or(u32::MAX), u32::try_from(prep_us).unwrap_or(u32::MAX)]);
    let number = STRETCH.load(Relaxed);
    if now - stretch.since < *lasts {
        return first.then_some((None, number));
    }
    let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let ways: String = (0..switches.len()).map(|i| if on_in(i, number) { '1' } else { '0' }).collect();
    let mut line = format!("ab|{}|{ways}|{unix}|", switches.join("+"));
    for [us, draws, prep] in stretch.frames.drain(..) {
        use std::fmt::Write;
        let _ = write!(line, "{us}:{draws}:{prep} ");
    }
    tracing::info!("{line}");
    stretch.since = now;
    let next = number.wrapping_add(1);
    STRETCH.store(next, Relaxed);
    Some((Some(number), next))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_switches_and_their_seconds_are_read() {
        let asked = |names: &[&str], ms| {
            Some(Asked { switches: names.iter().map(|&n| n.to_owned()).collect(), lasts: Duration::from_millis(ms) })
        };
        assert_eq!(parse("WOOL_X"), asked(&["WOOL_X"], 2000));
        assert_eq!(parse(" WOOL_X + WOOL_Y , 0.5 "), asked(&["WOOL_X", "WOOL_Y"], 500));
        for wrong in ["", "X", "WOOL_X,", "WOOL_X,0", "WOOL_X,no", "WOOL_X,-1", "WOOL_X+", "WOOL_X+Y"] {
            assert_eq!(parse(wrong), None, "{wrong}");
        }
        assert!(parse(&["WOOL_X"; MOST].join("+")).is_some() && parse(&["WOOL_X"; MOST + 1].join("+")).is_none());
    }

    #[test]
    fn nothing_flips_unless_asked() {
        assert!(pick("WOOL_ANY", true) && !pick("WOOL_ANY", false) && !names("WOOL_ANY"));
        assert_eq!(flipped("WOOL_ANY"), None);
        // Nor is anybody told, however many frames go by.
        assert!(!on_ab_turn("WOOL_ANY", |_| panic!("told without WOOL_AB")));
        assert!(TOLD.lock().unwrap().is_empty());
        (0..3).for_each(|_| frame(1, 1, 1));
        assert!(!ACTIVE.load(Relaxed));
    }

    #[test]
    fn a_switch_is_told_once_at_each_of_its_turns() {
        static HEARD: Mutex<Vec<(u8, bool)>> = Mutex::new(Vec::new());
        let told: [Told; 3] = [
            ("WOOL_A", |way| HEARD.lock().unwrap().push((0, way))),
            ("WOOL_B", |way| HEARD.lock().unwrap().push((1, way))),
            ("WOOL_NOT_NAMED", |_| panic!("not one of WOOL_AB")),
        ];
        let switches = ["WOOL_A".to_owned(), "WOOL_B".to_owned()];
        let mut was = None;
        for now in 0..16 {
            tell(&told, &switches, was, now);
            let heard = std::mem::take(&mut *HEARD.lock().unwrap());
            let turned = |at: usize| was.is_none_or(|was| on_in(at, was) != on_in(at, now));
            let due: Vec<_> = (0..2).filter(|&at| turned(at)).map(|at| (at as u8, on_in(at, now))).collect();
            assert_eq!(heard, due, "{now}");
            // All begin off, and the first turns at every stretch.
            assert!(now != 0 || heard == [(0, false), (1, false)]);
            assert_eq!(heard.first(), Some(&(0, now % 2 == 1)));
            was = Some(now);
        }
    }

    #[test]
    fn every_two_switches_go_their_own_ways() {
        for from in [0, 16, 160] {
            for a in 0..MOST {
                assert_eq!((from..from + 16).filter(|&s| on_in(a, s)).count(), 8, "{a}");
                for b in 0..a {
                    assert_eq!((from..from + 16).filter(|&s| on_in(a, s) && on_in(b, s)).count(), 4, "{a} {b}");
                }
            }
        }
    }
}
