//! A correction of the title's own: an address that one part of a character
//! keeps is moved along when the list it lies in moves.
//!
//! **The mistake [exe].** Each character has a manager (up to 30 parts that
//! move it: a bit each at `+0`, their addresses at `+0x10`) with a list of
//! their requests: room `+0x108`, count `+0x10c`, address `+0x110`, the first
//! four inside the manager at `+0x118`, `0xd8` bytes each. A part asks for one
//! at `+0x4dc2d50`. If the list is full it moves to a larger place, and the
//! old one is given back (`+0x4dc3130`). The other parts remember a request by
//! its number and count. Part 19 (table `+0x66cd4a0`) keeps its address, at
//! `+0xa0` in itself (`+0x4a64094`), and is not told of the move. Nor does it
//! forget the request when that has ended, since it goes by the address
//! (`+0x4a63fd0`). When it ends the request itself (`+0x4a642a7`, to
//! `+0x2f1ec0`), it writes a 1 into memory that may be anything by then, and
//! calls through it: `0xc0000005` at `+0x2f1edf`, seen on 2026-12-26.
//!
//! **The correction.** After each request the list's address is compared with
//! the one before. If it has moved, and part 19 keeps an address in the old
//! list, that address moves by the same distance. It runs inside the title's
//! own call, on its thread: the list has no lock, so the title itself relies
//! on nobody else touching it meanwhile.
//!
//! A request is used again only once it has ended (`+0xd2`), unless it is held
//! back (`+0xd5`). It is ended at one place (`+0x2f1ec0`), which tells its owner
//! in the same step. So with the right address part 19 never keeps one that has
//! become somebody else's.
//!
//! That this is what happened on 2026-12-26 is likely, not proven. So the counts
//! are kept apart: lists that moved, those that left a place given back (only
//! they can crash), those with part 19 running, and an address of its that is in
//! no list. The last would be another way to a bad address than the one mended
//! here. The first of them is told in the log.
//!
//! The log says the counts now and then, and the reports always ([`said`]). Off with `WOOL_KEPT_REQUEST_FIX=0`. The image's BLAKE3 is
//! checked, and the bytes of every place relied on.

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

/// The first 16 hex digits of the supported build's BLAKE3.
const KNOWN_BUILD: &str = "b99f876b74d4a77f";

/// `request(manager, owner)`: gives the address of a new request.
const ASK: usize = 0x4dc_2d50;
/// Its first four instructions, four pushes.
const ASK_ENTRY: [u8; 8] = [0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54];
/// Part 19's table of functions, and the one at `+0x28` in it.
const PART_TABLE: usize = 0x66c_d4a0;
const PART_UPDATE: usize = 0x4a6_3c50;

/// What is relied on, and where the title says it.
const CHECKS: [(usize, &[u8], &str); 9] = [
    (0x4dc_2dcf, &[0x48, 0x69, 0xc0, 0xd8, 0, 0, 0], "the size of a request"),
    (0x4dc_310d, &[0x48, 0x8b, 0x86, 0x10, 1, 0, 0], "the list's address"),
    (0x4dc_313a, &[0x48, 0x89, 0x8e, 0x10, 1, 0, 0], "the list's new address"),
    (0x4dc_1d35, &[0x48, 0x8b, 0x4c, 0xc1, 0x10], "the parts' addresses"),
    (0x4a6_4000, &[0xba, 0x13, 0, 0, 0], "part 19"),
    (0x4a6_4088, &[0x48, 0x8b, 0x4e, 0x10], "the part's manager"),
    (0x4a6_4094, &[0x48, 0x89, 0x86, 0xa0, 0, 0, 0], "where it keeps the address"),
    (0x4a6_3fd0, &[0x48, 0x39, 0x91, 0xa0, 0, 0, 0], "how it forgets it"),
    (0x2f_1ec0, &[0x80, 0xb9, 0xd2, 0, 0, 0, 0], "how a request ends"),
];

const REQUEST: usize = 0xd8;
const COUNT: usize = 0x10c;
const LIST: usize = 0x110;
const FIRST_FOUR: usize = 0x118;
const PART: usize = 19;
const PARTS: usize = 0x10;
const KEPT: usize = 0xa0;

/// The title's function, once detoured.
static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
static TABLE: AtomicUsize = AtomicUsize::new(0);
static ON: AtomicBool = AtomicBool::new(false);
/// What was counted, by [`Count`].
static COUNTS: [AtomicU64; 6] = [const { AtomicU64::new(0) }; 6];

/// The places in [`COUNTS`].
#[derive(Clone, Copy)]
enum Count {
    /// Lists that moved.
    Moved,
    /// Those of them out of a place that is given back.
    Left,
    /// Those with part 19 running.
    Running,
    /// Its address corrected.
    Corrected,
    /// Those out of a place that is given back.
    Saved,
    /// Its address was in no list that this one had.
    Outside,
}

/// A manager's list: where it lies and how many requests it has had.
#[derive(Clone, Copy, Debug, PartialEq)]
struct List {
    at: usize,
    count: usize,
}

impl List {
    /// # Safety
    /// `manager` is one of the title's managers, alive.
    unsafe fn of(manager: usize) -> List {
        // SAFETY: the caller's promise.
        unsafe { List { at: ((manager + LIST) as *const usize).read(), count: ((manager + COUNT) as *const u32).read() as usize } }
    }
}

/// A list that a request has moved.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Move {
    /// Out of a place given back; not so the first four, inside the manager.
    left: bool,
    /// What part 19 keeps; `None` if it does not run.
    part: Option<Kept>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kept {
    Nothing,
    /// A request of this list: the address went along.
    Corrected,
    /// An address that is none of this list's requests, left as it is.
    Outside(usize),
}

/// Moves the address that part 19 of `manager` keeps along, if the list has
/// moved since it was `before`. `table`: that part's.
///
/// # Safety
/// `manager` is one of the title's managers, alive, and nobody else is
/// changing its list or its parts.
unsafe fn follow(manager: usize, before: List, table: usize) -> Option<Move> {
    // SAFETY: the caller's manager; a part whose bit is set is alive.
    unsafe {
        let now = List::of(manager).at;
        if now == before.at || before.at == 0 {
            return None;
        }
        let left = before.at != manager + FIRST_FOUR;
        let part = ((manager + PARTS + PART * 8) as *const usize).read();
        if (manager as *const u32).read() & 1 << PART == 0 || part == 0 || (part as *const usize).read() != table {
            return Some(Move { left, part: None });
        }
        let at = (part + KEPT) as *mut usize;
        let kept = at.read();
        let from = kept.wrapping_sub(before.at);
        let kept = if kept == 0 {
            Kept::Nothing
        } else if from < before.count * REQUEST && from.is_multiple_of(REQUEST) {
            at.write(now + from);
            Kept::Corrected
        } else {
            Kept::Outside(kept)
        };
        Some(Move { left, part: Some(kept) })
    }
}

/// In place of the title's function.
unsafe extern "system" fn ask(manager: usize, owner: usize) -> usize {
    // SAFETY: the title's own call: its manager, and its function as it was.
    unsafe {
        let original: unsafe extern "system" fn(usize, usize) -> usize = std::mem::transmute(ORIGINAL.load(Relaxed));
        let before = List::of(manager);
        let made = original(manager, owner);
        if let Some(moved) = follow(manager, before, TABLE.load(Relaxed))
            && note(&COUNTS, moved)
        {
            if let Some(Kept::Outside(kept)) = moved.part {
                let now = List::of(manager);
                tracing::warn!(
                    "kept request fix: part 19 keeps {kept:#x}, which is none of its list's {} requests at {:#x} (now at {:#x}); left as it is",
                    before.count, before.at, now.at
                );
            }
            tracing::info!("{}", said());
        }
        made
    }
}

/// Counts `moved` in `counts`; whether to say so: at the first, second,
/// fourth, eighth ... move and correction, and at the first address outside.
#[cold]
fn note(counts: &[AtomicU64; 6], Move { left, part }: Move) -> bool {
    let one = |count: Count| counts[count as usize].fetch_add(1, Relaxed) + 1;
    let mut say = one(Count::Moved).is_power_of_two();
    if left {
        one(Count::Left);
    }
    if part.is_some() {
        one(Count::Running);
    }
    match part {
        Some(Kept::Corrected) => {
            if left {
                one(Count::Saved);
            }
            say |= one(Count::Corrected).is_power_of_two();
        }
        Some(Kept::Outside(_)) => say |= one(Count::Outside) == 1,
        _ => {}
    }
    say
}

fn text(on: bool, counts: &[AtomicU64; 6]) -> String {
    if !on {
        return "kept request fix: off".into();
    }
    let n = |count: Count| counts[count as usize].load(Relaxed);
    format!(
        "kept request fix: {} addresses corrected so far, {} of them out of memory given back; {} lists moved, {} out of memory \
         given back, {} with part 19 running; {} times it kept an address outside the list",
        n(Count::Corrected),
        n(Count::Saved),
        n(Count::Moved),
        n(Count::Left),
        n(Count::Running),
        n(Count::Outside)
    )
}

/// The counts, for a report.
pub fn said() -> String {
    text(ON.load(Relaxed), &COUNTS)
}

fn wanted(value: Option<&str>) -> bool {
    value.is_none_or(|v| !matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "off"))
}

/// Puts the correction in, before the title runs; nothing is changed if the
/// build or a byte is another.
///
/// # Safety
/// `base` maps the image whose BLAKE3 is `hash`, and no title code runs yet.
pub unsafe fn install(hash: &str, base: usize) {
    if !wanted(std::env::var("WOOL_KEPT_REQUEST_FIX").ok().as_deref()) {
        tracing::info!("kept request fix: off (WOOL_KEPT_REQUEST_FIX=0)");
        return;
    }
    if !hash.get(..KNOWN_BUILD.len()).is_some_and(|h| h.eq_ignore_ascii_case(KNOWN_BUILD)) {
        tracing::info!("kept request fix: not for this build of the title");
        return;
    }
    // SAFETY: places inside the image of this build.
    let other = unsafe {
        let code = |rva: usize, len: usize| std::slice::from_raw_parts((base + rva) as *const u8, len);
        CHECKS.iter().find(|(rva, bytes, _)| code(*rva, bytes.len()) != *bytes).map(|c| (c.0, c.2)).or_else(|| {
            let update = ((base + PART_TABLE + 0x28) as *const usize).read();
            (update != base + PART_UPDATE).then_some((PART_TABLE, "part 19's table"))
        })
    };
    if let Some((rva, what)) = other {
        tracing::warn!("kept request fix: not placed, title+{rva:#x} is not as known ({what})");
        return;
    }
    TABLE.store(base + PART_TABLE, Relaxed);
    // SAFETY: the function's first whole instructions, compared by `detour`,
    // with nothing relative; `ask` has its signature. No title code runs yet.
    match unsafe { wool_loader::detour(base + ASK, &ASK_ENTRY, &[], ask as *const () as usize, &ORIGINAL) } {
        Ok(()) => {
            ON.store(true, Relaxed);
            tracing::info!("kept request fix: on; the address part 19 of a character keeps follows its list (WOOL_KEPT_REQUEST_FIX=0 turns it off)");
        }
        Err(e) => tracing::warn!("kept request fix: not placed: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: usize = 0x1_466c_d4a0;

    /// A manager with its parts and its list, as the title lays them out.
    struct Made {
        manager: Vec<u64>,
        part: Vec<u64>,
        /// The list's places so far; none is freed, so that no address comes again.
        places: Vec<Vec<u8>>,
    }

    impl Made {
        fn new(table: usize) -> Made {
            let mut made = Made { manager: vec![0; 0x4a0 / 8], part: vec![0; 0xc0 / 8], places: Vec::new() };
            made.part[0] = table as u64;
            let part = made.part.as_ptr() as usize;
            made.put(PARTS + PART * 8, part);
            made.manager[0] = 1 << PART;
            made.put(LIST, made.at() + FIRST_FOUR);
            made
        }

        fn at(&self) -> usize {
            self.manager.as_ptr() as usize
        }

        fn put(&mut self, offset: usize, value: usize) {
            assert_eq!(offset % 8, 0);
            self.manager[offset / 8] = value as u64;
        }

        fn list(&self) -> List {
            // SAFETY: the test's own manager.
            unsafe { List::of(self.at()) }
        }

        /// One request more, as the title makes it: its address.
        fn ask(&mut self) -> usize {
            let count = self.list().count;
            let room = [4, 6, 9, 13, 19].into_iter().find(|&room| count < room).unwrap();
            if count == 4 || count == 6 || count == 9 || count == 13 {
                self.places.push(vec![0; room * REQUEST]);
                let place = self.places.last().unwrap().as_ptr() as usize;
                self.put(LIST, place);
            }
            // Room and count are halves of one word.
            self.put(0x108, room | (count + 1) << 32);
            self.list().at + count * REQUEST
        }

        /// [`Made::ask`] with the correction behind it.
        fn asked(&mut self) -> (usize, Option<Move>) {
            let before = self.list();
            let made = self.ask();
            // SAFETY: the test's own manager, on its own thread.
            (made, unsafe { follow(self.at(), before, TABLE) })
        }

        fn kept(&self) -> usize {
            self.part[KEPT / 8] as usize
        }

        fn keep(&mut self, at: usize) {
            self.part[KEPT / 8] = at as u64;
        }
    }

    /// A move with part 19 running.
    fn went(left: bool, kept: Kept) -> Option<Move> {
        Some(Move { left, part: Some(kept) })
    }

    #[test]
    fn the_kept_address_follows_the_list_out_of_the_manager_and_on() {
        let mut m = Made::new(TABLE);
        m.asked();
        let third = {
            m.asked();
            m.asked().0
        };
        m.keep(third);
        assert_eq!(m.asked().1, None);
        // The fifth: out of the first four, which stay readable.
        assert_eq!(m.asked().1, went(false, Kept::Corrected));
        assert_eq!(m.kept(), m.list().at + 2 * REQUEST);
        assert_eq!(m.asked().1, None);
        // The seventh and the tenth: out of places that are given back.
        assert_eq!(m.asked().1, went(true, Kept::Corrected));
        assert_eq!(m.kept(), m.list().at + 2 * REQUEST);
        assert_eq!((m.asked().1, m.asked().1), (None, None));
        assert_eq!(m.asked().1, went(true, Kept::Corrected));
        assert_eq!(m.kept(), m.list().at + 2 * REQUEST);
    }

    #[test]
    fn nothing_is_written_where_there_is_nothing_to_correct() {
        // The part keeps none; one that is not of this list; one inside a request.
        let own = Box::new([0u8; REQUEST]);
        for (what, kept) in [("none", 0), ("another's", own.as_ptr() as usize), ("not a request", usize::MAX), ("just past the list", usize::MAX - 1)] {
            let mut m = Made::new(TABLE);
            (0..4).for_each(|_| assert_eq!(m.asked().1, None));
            let kept = match what {
                "not a request" => m.list().at + 8,
                "just past the list" => m.list().at + 4 * REQUEST,
                _ => kept,
            };
            m.keep(kept);
            let want = if kept == 0 { Kept::Nothing } else { Kept::Outside(kept) };
            assert_eq!(m.asked().1, went(false, want), "{what}");
            assert_eq!(m.kept(), kept, "{what}");
        }
    }

    #[test]
    fn a_part_that_is_off_missing_or_another_is_left_alone() {
        for what in ["off", "missing", "another"] {
            let mut m = Made::new(if what == "another" { TABLE + 0x100 } else { TABLE });
            let first = m.asked().0;
            m.keep(first);
            match what {
                "off" => m.manager[0] = !(1 << PART) & 0x3fff_ffff,
                "missing" => m.put(PARTS + PART * 8, 0),
                _ => {}
            }
            (0..3).for_each(|_| assert_eq!(m.asked().1, None));
            assert_eq!(m.asked().1, Some(Move { left: false, part: None }), "{what}");
            assert_eq!(m.kept(), first, "{what}");
        }
    }

    #[test]
    fn the_places_are_apart_and_the_entry_is_whole_pushes() {
        assert!(ASK_ENTRY.chunks(2).all(|push| push[0] == 0x41 && (0x54..=0x57).contains(&push[1])));
        let mut places: Vec<_> = CHECKS.iter().map(|c| (c.0, c.0 + c.1.len())).chain([(ASK, ASK + ASK_ENTRY.len())]).collect();
        places.sort();
        assert!(places.windows(2).all(|p| p[0].1 <= p[1].0));
    }

    #[test]
    fn each_kind_of_move_is_counted_apart_and_the_first_outside_is_told() {
        let counts = [const { AtomicU64::new(0) }; 6];
        let part = |left, kept| Move { left, part: Some(kept) };
        let off = |left| Move { left, part: None };
        let said: Vec<bool> = [
            off(false),
            off(true),
            part(true, Kept::Nothing),
            part(false, Kept::Corrected),
            part(true, Kept::Nothing),
            part(true, Kept::Outside(0x40)),
            part(true, Kept::Outside(0x40)),
            part(true, Kept::Corrected),
            part(true, Kept::Corrected),
        ]
        .map(|moved| note(&counts, moved))
        .into();
        //          1st   2nd   3rd    4th   5th    first outside     8th   9th, the third correction
        assert_eq!(said, [true, true, false, true, false, true, false, true, false]);
        assert_eq!(
            text(true, &counts),
            "kept request fix: 3 addresses corrected so far, 2 of them out of memory given back; 9 lists moved, 7 out of memory \
             given back, 7 with part 19 running; 2 times it kept an address outside the list"
        );
        assert_eq!(text(false, &counts), "kept request fix: off");
    }

    #[test]
    fn the_switch_is_read() {
        assert!(wanted(None) && wanted(Some("1")) && wanted(Some("")));
        assert!(!wanted(Some(" 0 ")) && !wanted(Some("Off")));
    }
}
