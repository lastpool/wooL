//! A mesh gives way to the next one slowly, not at once (`WOOL_LOD_GRADIENT`).
//!
//! The title has up to four meshes for a thing and picks one by its distance. It draws two of them,
//! each on a part of the pixels, only for the last metres before a limit: 5, or 20 before the last
//! mesh. A car passes those in a moment, and the pattern of the pixels has five steps and comes
//! back every fourth picture, so things seem to jump from one shape to another. Here
//! - a thing that is drawn by itself changes over 400 ms, however fast it is passed, and back from
//!   where it was if it turns round. Its history is kept for each view ([`resolve`]);
//! - things drawn together, which the card picks the meshes for, change over a quarter of the
//!   distance to the limit ([`widths`]);
//! - the pattern has 16 steps and keeps in step with none of an upscaler's jitter positions, so that
//!   each of them sees both meshes at every pixel ([`pixels`]).
//!
//! No mesh reaches farther than before, and a tree's flat stand-in is not touched. For the shadows
//! the title goes on picking one mesh: it takes a change out of those passes after ours is in. What
//! it costs is that both meshes are drawn while they change.
//!
//! `tree_quality` owns the three calls of the selector, those of the bounds and three slots of the
//! drawables' tables. This goes in after it, at the selector's entry, and gets the scale it chose.
//! The selector is given no object: the next call on each path still has it, and the selector's
//! outputs ([`finish`]).
//!
//! Adapted from engine v1.0.0's `gradient.rs`, itself adapted from gradient.rs, trees.rs and their
//! tests in LarpSandwich Native by MochaMishu (GPL-3.0-or-later).

use std::cell::Cell;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::*};
use std::time::Instant;

use crate::together::{self, Refused};

/// The title build the offsets are of.
const BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";

/// Whether it is on now: always, but for the stretches in which `WOOL_AB` has the switch off. Then
/// each hook does what the title's code did.
static ON: AtomicBool = AtomicBool::new(true);

const SHARE: f32 = 0.25;
const DURATION_MS: u16 = 400;
const SLACK: f32 = 0.03;
const EXPIRE_FRAMES: u16 = 20;
const FRAME: usize = 0x77A_E494;
const MODELS_IN_FRAME: usize = 0xA15_E128;

/// Band widths in metres. No band crosses the preceding LOD boundary.
fn widths(ends: &[f32; 4], last: usize, share: f32) -> [f32; 3] {
    std::array::from_fn(|i| {
        if i >= last.min(3) {
            return -1.0;
        }
        let step = ends[i] - if i == 0 { 0.0 } else { ends[i - 1] };
        // Original widths at +0x5579ce0 are a lower bound.
        let engines = (if i + 1 == last { 20.0f32 } else { 5.0 }).min(step * 0.5);
        (ends[i] * share).max(engines).min(step)
    })
}

/// Draw the finer model with its neighbour. A fade of -1 draws just one model.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Shown {
    which: u32,
    fade: i32,
}

/// Keep a previously selected coarse mesh just inside its boundary.
fn at_limit(distance: f32, end: f32) -> bool {
    distance < end && distance > end * (1.0 - SLACK)
}

/// One object in one view, packed with a 30-bit tag into a single atomic word.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Transition {
    /// Equal endpoints mean the transition has finished.
    to: u8,
    from: u8,
    /// Millisecond timestamp and the low 14 bits of the last frame seen.
    began: u16,
    seen: u16,
}

const FRAME_MASK: u16 = (1 << 14) - 1;

impl Transition {
    fn new(which: u8, seen: u16) -> Transition {
        Transition {
            to: which,
            from: which,
            began: 0,
            seen: seen & FRAME_MASK,
        }
    }

    /// Advance once per frame. Discard history after a long absence.
    fn next(self, choice: u8, slack: bool, frame: u16, now: u16) -> Transition {
        let seen = frame & FRAME_MASK;
        if seen.wrapping_sub(self.seen) & FRAME_MASK > EXPIRE_FRAMES {
            return Transition::new(choice, frame);
        }
        let elapsed = now.wrapping_sub(self.began);
        let current = if self.from != self.to && elapsed >= DURATION_MS {
            Transition { from: self.to, seen, ..self }
        } else {
            Transition { seen, ..self }
        };
        // A second draw in the same frame must not retarget an active blend.
        if choice == current.to || (slack && choice + 1 == current.to) || seen == self.seen {
            return current;
        }
        if current.from == current.to {
            // The draw format can only represent adjacent levels.
            let from = if choice > current.to { choice - 1 } else { choice + 1 };
            return Transition {
                to: choice,
                from,
                began: now,
                seen,
            };
        }
        // Reverse continuously. Defer a third model until this transition ends.
        if choice == current.from {
            Transition {
                to: current.from,
                from: current.to,
                began: now.wrapping_sub(DURATION_MS - elapsed),
                seen,
            }
        } else {
            current
        }
    }

    fn shown(self, now: u16) -> Shown {
        let elapsed = now.wrapping_sub(self.began);
        if self.from == self.to || elapsed >= DURATION_MS {
            return Shown {
                which: self.to.into(),
                fade: -1,
            };
        }
        let done = i32::from(elapsed) * 255 / i32::from(DURATION_MS);
        let finer = self.to < self.from;
        Shown {
            which: self.to.min(self.from).into(),
            fade: if finer { done } else { 255 - done }.min(254),
        }
    }

    fn pack(self, tag: u64) -> u64 {
        tag << 34 | u64::from(self.to & 3) << 32 | u64::from(self.from & 3) << 30 | u64::from(self.began) << 14 | u64::from(self.seen & FRAME_MASK)
    }

    fn unpack(word: u64) -> Transition {
        Transition {
            to: (word >> 32 & 3) as u8,
            from: (word >> 30 & 3) as u8,
            began: (word >> 14) as u16,
            seen: word as u16 & FRAME_MASK,
        }
    }
}

/// Four slots per bucket, oldest replaced first. Fixed 256 KiB shared by all workers.
const SLOTS: usize = 1 << 15;
static HISTORY: [AtomicU64; SLOTS] = [const { AtomicU64::new(0) }; SLOTS];

fn place(thing: usize, view: u32) -> (usize, u64) {
    let hash = ((thing as u64 >> 4) ^ u64::from(view).wrapping_mul(0xD6E8_FEB8_6659_FD93)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    // Reserve zero for empty slots.
    ((hash >> 51) as usize * 4 % SLOTS, (hash >> 20 & ((1 << 30) - 1)) | 1)
}

fn resolve(thing: usize, view: u32, choice: u32, slack: bool, frame: u16, now: u16) -> Shown {
    if choice > 3 {
        return Shown { which: choice, fade: -1 };
    }
    let (first, tag) = place(thing, view);
    let four = &HISTORY[first..first + 4];
    let (at, was) = match four.iter().map(|at| (at, at.load(Relaxed))).find(|(_, word)| word >> 34 == tag) {
        Some((at, word)) => (at, Some(word)),
        None => (four.iter().max_by_key(|at| age(at.load(Relaxed), frame)).unwrap_or(&four[0]), None),
    };
    let kept = was.map_or_else(
        || Transition::new(choice as u8, frame),
        |word| Transition::unpack(word).next(choice as u8, slack, frame, now),
    );
    // Each word is self-contained. Skip dirtying the cache line on repeated draws.
    let next = kept.pack(tag);
    if was != Some(next) {
        at.store(next, Relaxed);
    }
    let other = kept.from == kept.to && u32::from(kept.to) != choice && !(slack && choice + 1 == u32::from(kept.to));
    if other { Shown { which: choice, fade: -1 } } else { kept.shown(now) }
}

fn age(word: u64, frame: u16) -> u16 {
    if word == 0 {
        u16::MAX
    } else {
        (frame & FRAME_MASK).wrapping_sub(Transition::unpack(word).seen) & FRAME_MASK
    }
}

/// Share a monotonic timestamp across all requests in one engine frame.
///
/// # Safety
/// The program is mapped at `base`.
unsafe fn now(base: usize) -> (u16, u16) {
    static BEGAN: OnceLock<Instant> = OnceLock::new();
    static AT: AtomicU64 = AtomicU64::new(u64::MAX);
    // SAFETY: by contract; a variable of the program's, aligned.
    let frame = unsafe { AtomicU32::from_ptr((base + FRAME) as *mut u32) }.load(Relaxed);
    let at = AT.load(Relaxed);
    if (at >> 32) as u32 == frame {
        return (frame as u16, at as u16);
    }
    let ms = BEGAN.get_or_init(Instant::now).elapsed().as_millis() as u32;
    // Concurrent first requests for this frame should see the same timestamp.
    if let Err(other) = AT.compare_exchange(at, u64::from(frame) << 32 | u64::from(ms), Relaxed, Relaxed) {
        if (other >> 32) as u32 == frame {
            return (frame as u16, other as u16);
        }
    }
    (frame as u16, ms as u16)
}

// Each of the four lanes is either 0 or 0xffff. Rotate the four pixel ranks
// and the four substeps independently. Precompute the result so drawing only
// needs one small lookup, even when both models are visible.
static MASKS: [[u64; 17]; 16] = {
    const ORDER: [[usize; 4]; 4] = [[0, 2, 3, 1], [3, 0, 1, 2], [1, 3, 2, 0], [2, 1, 0, 3]];
    const FINER: [usize; 4] = [0, 2, 1, 3];
    let mut masks = [[0; 17]; 16];
    let mut turn = 0;
    while turn < 16 {
        let mut i = 0;
        while i < 4 {
            let rank = ORDER[turn % 4][i] * 4 + FINER[(turn / 4 + i) % 4];
            let mut n = rank + 1;
            while n <= 16 {
                masks[turn][n] |= 0xffff << (16 * i);
                n += 1;
            }
            i += 1;
        }
        turn += 1;
    }
    masks
};

fn pixels(fade: u32, rest: bool, picture: u32) -> u64 {
    // Slip one phase per 32 pictures so DLSS jitter never locks to a single mask.
    let turn = picture.wrapping_add(picture >> 5) as usize & 15;
    let fade = fade.min(255);
    let amount = if rest { (2 * fade).saturating_sub(255) } else { fade };
    let bits = MASKS[turn][((amount * 16 + 127) / 255) as usize];
    if rest { !bits } else { bits }
}

/// The title's count of the pictures of the view being drawn.
const PICTURE: usize = 0x4E5_8110;
static BASE: AtomicUsize = AtomicUsize::new(0);
static MASK_ORIGINAL: AtomicUsize = AtomicUsize::new(0);

extern "win64" fn mask(fade: u32, rest: u32) -> u64 {
    if !ON.load(Relaxed) {
        // SAFETY: the function this stands in for, stored before the first call can come here.
        let titles: extern "win64" fn(u32, u32) -> u64 = unsafe { std::mem::transmute(MASK_ORIGINAL.load(Acquire)) };
        return titles(fade, rest);
    }
    // SAFETY: the checked engine getter returns the picture being drawn for this view.
    let picture: extern "win64" fn() -> u32 = unsafe { std::mem::transmute(BASE.load(Acquire) + PICTURE) };
    pixels(fade, rest as u8 != 0, picture())
}

// +0xB0760 has other callers too. Keep only the scalar inputs for the immediately
// following consumer on this worker. Addresses are comparison keys, never followed.
// Each consumer uses its own live arguments. Explicit or locked LODs pass through.
type Ptr = *const u8;
type Scalar = unsafe extern "win64" fn(*mut u32, *mut i32, Ptr, u32, u32, u32, f32, u32, u8, f32);
type Finish = unsafe extern "win64" fn(*mut u32, *mut i32, Ptr, u32, u32, u32, u8, u32);
type Levels = unsafe extern "win64" fn(Ptr, Ptr, Ptr, u8, *mut u16);
type Far = unsafe extern "win64" fn(Ptr, f32, Ptr, u32, u32, f32) -> u32;
type Draw = unsafe extern "win64" fn(Ptr, *mut f32, *mut f32) -> u32;
const FINISH: usize = 0xA1_FE20;
const FAR: usize = 0x35A_4BF0;
static SCALAR_ORIGINAL: AtomicUsize = AtomicUsize::new(0);
static LEVELS_ORIGINAL: AtomicUsize = AtomicUsize::new(0);

#[derive(Clone, Copy)]
struct Selection {
    output: usize,
    models: usize,
    last: u32,
    distance: f32,
    factor: f32,
    view: u32,
}

thread_local! {
    static SELECTED: Cell<Option<Selection>> = const { Cell::new(None) };
}

fn selected(models: Ptr) -> Option<Selection> {
    SELECTED.try_with(Cell::take).ok().flatten().filter(|s| s.models == models as usize)
}

unsafe extern "win64" fn select(
    index: *mut u32,
    fade: *mut i32,
    models: Ptr,
    flags: u32,
    shift: u32,
    last: u32,
    distance: f32,
    least: u32,
    fixed: u8,
    factor: f32,
) {
    // SAFETY: same arguments, including the scale chosen by tree quality.
    unsafe {
        let original: Scalar = std::mem::transmute(SCALAR_ORIGINAL.load(Acquire));
        original(index, fade, models, flags, shift, last, distance, least, fixed, factor);
    }
    let by_distance = flags.checked_shr(shift).is_some_and(|bits| bits & 7 == 7);
    let eligible = ON.load(Relaxed)
        && by_distance && fixed == 0 && (1..=3).contains(&last) && !models.is_null() && distance.is_finite() && factor.is_finite() && factor > 0.0;
    let _ = SELECTED.try_with(|slot| {
        slot.set(eligible.then_some(Selection {
            output: index as usize,
            models: models as usize,
            last,
            distance,
            factor,
            view: (shift & 15) | (least & 7) << 4,
        }))
    });
}

impl Selection {
    // The four slots are contiguous. Streaming may leave a slot empty before
    // the object's cached last index changes.
    unsafe fn available(self, models: Ptr, i: u32) -> bool {
        // SAFETY: last is 1..=3 and models is the live mesh table for this call.
        i <= self.last && !unsafe { models.add(0x50 + 8 * i as usize).cast::<Ptr>().read_unaligned() }.is_null()
    }

    // SAFETY: models is the live mesh table just read by the engine. Only the
    // ends preceding the final model participate in mesh-to-mesh transitions.
    unsafe fn ends(self, models: Ptr) -> [f32; 4] {
        let base = BASE.load(Acquire);
        let scale = unsafe { AtomicU32::from_ptr((base + MODELS_IN_FRAME) as *mut u32) }.load(Relaxed);
        let ends = unsafe { models.add(0x70).cast::<[f32; 4]>().read_unaligned() };
        ends.map(|end| end * (self.factor * f32::from_bits(scale)))
    }
}

// The two calls to +0xA1FE20 have the same outputs as the preceding selector.
// The stub passes the object in its now unused ninth stack argument. Let the
// title apply its pass restrictions and any streaming opacity *after* the blend.
unsafe extern "win64" fn finish(
    index: *mut u32,
    fade: *mut i32,
    models: Ptr,
    flags: u32,
    pass: u32,
    shift: u32,
    fixed: u8,
    opacity: u32,
    object: Ptr,
) {
    let base = BASE.load(Acquire);
    // SAFETY: checked calls, the object register and the selector outputs are still live.
    unsafe {
        if let Some(s) = selected(models).filter(|s| s.output == index as usize) {
            let choice = index.read_unaligned();
            if choice <= s.last {
                let slack = choice < s.last && at_limit(s.distance, s.ends(models)[choice as usize]);
                let (frame, ms) = now(base);
                // A newly streamed object may reuse a recently vacated address.
                let key = object as usize ^ s.models.rotate_left(23);
                let shown = resolve(key, s.view, choice, slack, frame, ms);
                if s.available(models, shown.which) && (shown.fade < 0 || s.available(models, shown.which + 1)) {
                    index.write_unaligned(shown.which);
                    fade.write_unaligned(shown.fade);
                }
            }
        }
        let original: Finish = std::mem::transmute(base + FINISH);
        original(index, fade, models, flags, pass, shift, fixed, opacity);
    }
}

// The GPU selects by centre distance. The CPU measures to the near side of
// the box, so a broad instance may need three meshes. Only add coarser ones.
fn between(near: f32, far: f32, ends: &[f32; 4], widths: &[f32; 3], last: usize) -> u16 {
    (0..=last)
        .filter(|&i| (i == 0 || far > ends[i - 1] - widths[i - 1]) && (i == last || near < ends[i]))
        .fold(0, |all, i| all | 1 << i)
}

unsafe extern "win64" fn levels(object: Ptr, thing: Ptr, pass: Ptr, all: u8, bits: *mut u16) {
    let _ = SELECTED.try_with(|slot| slot.set(None));
    // SAFETY: the original group selector reads this object's mesh table and
    // writes the pass bits. Only the group class has the radius at +0x2bc.
    unsafe {
        let original: Levels = std::mem::transmute(LEVELS_ORIGINAL.load(Acquire));
        original(object, thing, pass, all, bits);
        let models = object.add(8).cast::<Ptr>().read_unaligned();
        let Some(s) = selected(models) else { return };
        let was = bits.read_unaligned();
        let first = (was & 15).trailing_zeros();
        if first >= s.last {
            return;
        }
        let radius = object.add(0x2bc).cast::<f32>().read_unaligned();
        let broad = if (0.0..=100.0).contains(&radius) { 2.0 * radius } else { 0.0 };
        let ends = s.ends(models);
        let wide = widths(&ends, s.last as usize, SHARE);
        let needed = between(s.distance, s.distance + broad, &ends, &wide, s.last as usize);
        let mut extra = needed & !was & (u16::MAX << first);
        let mut result = was;
        while extra != 0 {
            let i = extra.trailing_zeros();
            if !s.available(models, i) {
                break;
            }
            result |= 1 << i;
            extra &= extra - 1;
        }
        bits.write_unaligned(result);
    }
}

// Bounds request a contiguous set. Extend only the far end, before the title
// filters the set for this pass. This avoids running the whole bounds test twice.
unsafe extern "win64" fn far(pass: Ptr, distance: f32, models: Ptr, flags: u32, last: u32, scale: f32) -> u32 {
    // SAFETY: the far-point call inside +0x6dfe0 uses this signature and the same meshes.
    unsafe {
        let original: Far = std::mem::transmute(BASE.load(Acquire) + FAR);
        let i = original(pass, distance, models, flags, last, scale);
        if let Some(s) = selected(models).filter(|s| s.last == last && i < last && s.distance == distance) {
            let ends = s.ends(models);
            let wide = widths(&ends, last as usize, SHARE);
            if distance > ends[i as usize] - wide[i as usize] && s.available(models, i + 1) {
                return i + 1;
            }
        }
        i
    }
}

fn widen(ends: &[f32; 4], fades: &mut [f32; 4], last: usize) {
    let wide = widths(ends, last, SHARE);
    let mut previous = 0.0;
    for i in 0..last {
        let step = ends[i] - previous;
        if step.is_finite() && step > 0.0 {
            fades[i] = fades[i].min(step).max(wide[i]);
        }
        previous = ends[i];
    }
}

// At +0x35a3ff4 the original virtual call supplies both arrays for the batch.
// Forward through the live vtable, including any distance scaling already installed.
unsafe extern "win64" fn batch(object: Ptr, ends: *mut f32, fades: *mut f32, table: usize) -> u32 {
    // SAFETY: the checked caller passes its vtable in r9 and two four-float outputs.
    unsafe {
        let original = ((table + 0x188) as *const Draw).read_unaligned();
        let last = original(object, ends, fades);
        let class = table.wrapping_sub(BASE.load(Acquire));
        if ON.load(Relaxed) && matches!(class, 0x646_D060 | 0x646_D6D0 | 0x646_DD30) && (1..=3).contains(&last) {
            let ends = ends.cast::<[f32; 4]>().read_unaligned();
            let mut widths = fades.cast::<[f32; 4]>().read_unaligned();
            widen(&ends, &mut widths, last as usize);
            fades.cast::<[f32; 4]>().write_unaligned(widths);
        }
        last
    }
}

type Site = (usize, &'static [u8]);

// Where the hooks go, whole instructions of the title's. Neither the selector's calls nor the slots
// that `tree_quality` patches are among them.
const SCALAR: Site = (0xB_0760, &[0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53]);
const LEVELS: Site = (0x8_FE30, &[0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57]);
const ORDINARY: Site = (0x5_1CBB, &[0xE8, 0x60, 0xE1, 0x9C, 0]);
const RESELECT: Site = (0x509_3F8C, &[0xE8, 0x8F, 0xBE, 0x98, 0xFB]);
const FARTHEST: Site = (0x6_E14F, &[0xE8, 0x9C, 0x6A, 0x53, 3]);
const BATCH: Site = (0x35A_3FF4, &[0xFF, 0x90, 0x88, 1, 0, 0]);
const MASK: Site = (0x4E5_8060, &[0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x20, 0x89, 0xD3, 0x89, 0xCE]);
const PLACES: [Site; 7] = [SCALAR, LEVELS, ORDINARY, RESELECT, FARTHEST, BATCH, MASK];

/// What the hooks go by: the functions they call, the registers that hold the object and the stack
/// room they use at the calls of [`FINISH`], and the count of frames.
const GUARDS: [Site; 10] = [
    (PICTURE, &[0x56, 0x48, 0x83, 0xEC, 0x20, 0x80, 0x3D]),
    (FINISH, &[0x56, 0x44, 0x8B, 0x54, 0x24, 0x30]),
    (FAR, &[0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54]),
    (0x35A_4CC7, &[0xE8, 0x94, 0xBA, 0xB0, 0xFC]),
    (0x5_1C91, &[0x44, 0x0F, 0xB7, 0x4B, 0x14]),
    (0x509_3F4F, &[0x45, 0x0F, 0xB7, 0x4E, 0x14]),
    (0x5_1C76, &[0xC7, 0x44, 0x24, 0x48, 0, 0, 0x80, 0x3F]),
    (0x509_3F36, &[0xC7, 0x44, 0x24, 0x48, 0, 0, 0x80, 0x3F]),
    (0x35A_3FEE, &[0x49, 0x8B, 0x07, 0xC5, 0xF8, 0x77]),
    (0x267_86C9, &[0xFF, 0x05, 0xC5, 0x5D, 0x13, 0x05]),
];

/// A stub that does `prefix` and goes on in `to`, which returns to the title.
fn stub(prefix: &[u8], to: usize) -> Vec<u8> {
    [prefix, &[0xff, 0x25, 0, 0, 0, 0], &to.to_le_bytes()].concat()
}

/// # Safety
/// An image with every place in it is mapped at `base`, and no thread runs its code yet.
unsafe fn install_at(base: usize) -> Result<(), Refused> {
    // SAFETY: by contract.
    if let Some((rva, _)) = GUARDS.iter().find(|(rva, bytes)| !unsafe { together::has(base, *rva, bytes) }) {
        return Err(Refused::Whole(format!("title+{rva:#x} is other code")));
    }
    BASE.store(base, Release);
    // SAFETY: by contract. Each displaced entry is whole instructions that hold no address, and each
    // stub keeps the call's arguments and uses only room its caller has already made.
    unsafe {
        together::put_in(base, PLACES, |i, at, title| {
            match i {
                0 => wool_loader::detour(at, title, &[], select as *const () as usize, &SCALAR_ORIGINAL),
                1 => wool_loader::detour(at, title, &[], levels as *const () as usize, &LEVELS_ORIGINAL),
                // mov [rsp + 48h], rbx ; mov [rsp + 48h], r14: the object, where the ninth argument is.
                2 => wool_loader::call_stub(at, title, &stub(&[0x48, 0x89, 0x5c, 0x24, 0x48], finish as *const () as usize)),
                3 => wool_loader::call_stub(at, title, &stub(&[0x4c, 0x89, 0x74, 0x24, 0x48], finish as *const () as usize)),
                4 => wool_loader::call_stub(at, title, &stub(&[], far as *const () as usize)),
                // mov r9, rax: the drawable's table, as the fourth argument.
                5 => wool_loader::call_stub(at, title, &stub(&[0x49, 0x89, 0xc1], batch as *const () as usize)),
                _ => wool_loader::detour(at, title, &[], mask as *const () as usize, &MASK_ORIGINAL),
            }
            .map_err(|e| e.to_string())
        })
    }
}

/// `WOOL_LOD_GRADIENT`: on unless it says otherwise.
fn asked(value: Option<&str>) -> bool {
    !value.is_some_and(|v| ["0", "off", "false", "no"].iter().any(|off| v.trim().eq_ignore_ascii_case(off)))
}

/// Puts it in the title image at `base` whose hash is `hash`. Call before the title runs and after
/// `tree_quality`. An error means that the title must not start.
pub fn install(hash: &str, base: usize) -> anyhow::Result<()> {
    const WITHOUT: &str = "meshes: one gives way to the next within the title's own few metres";
    if !asked(std::env::var("WOOL_LOD_GRADIENT").ok().as_deref()) {
        tracing::info!("{WITHOUT} (WOOL_LOD_GRADIENT=0)");
        return Ok(());
    }
    if !hash.eq_ignore_ascii_case(BUILD) {
        tracing::warn!("{WITHOUT}: not this title build");
        return Ok(());
    }
    // SAFETY: the image of that hash, mapped at `base`; no title thread runs yet.
    match unsafe { install_at(base) } {
        Ok(()) => {
            wool_gpu::on_ab_turn("WOOL_LOD_GRADIENT", |on| ON.store(on, Relaxed));
            tracing::info!(
                "meshes: one gives way to the next over {DURATION_MS} ms, or a quarter of the way where the card picks \
                 (WOOL_LOD_GRADIENT=0 for the title's own)"
            );
            Ok(())
        }
        Err(refused) => refused.said(WITHOUT),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bands_are_proportional_and_never_overlap() {
        assert_eq!(widths(&[36.0, 60.0, 90.0, 9998.0], 3, SHARE), [9.0, 15.0, 22.5]);
        // Two ends beside each other: what is between them. Small things: the engine's own, half the step or five metres.
        assert_eq!(widths(&[40.0, 45.0, 200.0, 9998.0], 3, SHARE), [10.0, 5.0, 50.0]);
        assert_eq!(widths(&[8.0, 16.0, 0.0, 0.0], 1, SHARE), [4.0, -1.0, -1.0]);
        assert_eq!(widths(&[18.0, 30.0, 45.0, 9998.0], 3, 0.0), [5.0, 5.0, 7.5], "as the engine has it");
    }

    #[test]
    fn a_group_blends_for_over_half_a_second_at_100_kmh() {
        let width = widths(&[36.0, 60.0, 90.0, 9998.0], 3, SHARE)[1];
        assert!((1.0..1.2).contains(&(width / 13.9)) && (0.5..0.6).contains(&(width / 27.8)));
    }

    /// Simulate one request per 16 ms frame.
    fn film(mut choice: impl FnMut(u16) -> (u8, bool), frames: u16) -> Vec<Shown> {
        let mut kept = Transition::new(choice(0).0, 0);
        (0..frames)
            .map(|frame| {
                let (to, slack) = choice(frame);
                kept = kept.next(to, slack, frame, frame * 16);
                kept.shown(frame * 16)
            })
            .collect()
    }

    #[test]
    fn both_directions_blend_for_400_ms_then_draw_one_model() {
        for (from, to) in [(0u8, 1u8), (1, 0)] {
            let film = film(|frame| (if frame < 10 { from } else { to }, false), 60);
            assert!(film[..10].iter().all(|s| *s
                == Shown {
                    which: from.into(),
                    fade: -1
                }));
            let changing: Vec<i32> = film.iter().filter(|s| s.fade >= 0).map(|s| s.fade).collect();
            assert_eq!(changing.len(), usize::from(DURATION_MS) / 16);
            assert!(
                changing.windows(2).all(|w| if to > from { w[0] >= w[1] } else { w[0] <= w[1] })
                    && film.iter().filter(|s| s.fade >= 0).all(|s| s.which == 0)
            );
            assert_eq!(film.last(), Some(&Shown { which: to.into(), fade: -1 }));
        }
    }

    #[test]
    fn reversing_mid_transition_preserves_opacity() {
        let film = film(|frame| (u8::from((10..20).contains(&frame)), false), 60);
        let steps: Vec<i32> = film.iter().map(|s| if s.fade < 0 { 255 } else { s.fade }).collect();
        assert!(steps.windows(2).all(|w| (w[0] - w[1]).abs() <= 12), "{steps:?}");
        assert_eq!(film.last(), Some(&Shown { which: 0, fade: -1 }));
    }

    #[test]
    fn camera_sway_inside_the_slack_does_not_restart_a_transition() {
        assert_eq!([95.0, 98.0, 100.0, 101.0].map(|d| at_limit(d, 100.0)), [false, true, false, false]);
        // A camera that sways by a metre at a hundred: it changes once.
        let film = film(
            |frame| {
                let d = if frame % 20 < 10 { 100.5 } else { 99.0 };
                (u8::from(d >= 100.0), at_limit(d, 100.0))
            },
            200,
        );
        assert!(film[30..].iter().all(|s| *s == Shown { which: 1, fade: -1 }));
    }

    #[test]
    fn two_models_that_are_not_neighbours_are_never_blended() {
        let film = film(|frame| (if frame < 10 { 0 } else { 3 }, false), 60);
        assert!(film[10..].iter().all(|s| s.which >= 2) && film[10].fade > 240 && film.last() == Some(&Shown { which: 3, fade: -1 }));
    }

    #[test]
    fn reappearing_objects_start_without_a_blend() {
        let kept = Transition::new(0, 5);
        assert_eq!(kept.next(2, false, 5 + EXPIRE_FRAMES + 1, 999).shown(999), Shown { which: 2, fade: -1 });
        assert_eq!(
            Transition::new(0, FRAME_MASK).next(1, false, 2, 999).from,
            0,
            "(the number of the frame begins anew)"
        );
    }

    fn count(mask: u64) -> u32 {
        (0..4)
            .map(|i| (mask >> (16 * i)) as u16)
            .inspect(|p| assert!([0, 0xFFFF].contains(p)))
            .filter(|&p| p != 0)
            .count() as u32
    }

    #[test]
    fn masks_rotate_without_gaps_and_the_second_is_full_at_midpoint() {
        for picture in 0..200 {
            assert_eq!(
                [
                    pixels(0, false, picture),
                    pixels(255, false, picture),
                    pixels(255, true, picture),
                    pixels(0, true, picture)
                ],
                [0, u64::MAX, 0, u64::MAX]
            );
            for fade in 0..=255 {
                let (one, other) = (pixels(fade, false, picture), pixels(fade, true, picture));
                assert_eq!(one | other, u64::MAX, "{fade} {picture}");
                assert!(fade > 128 || other == u64::MAX, "from the middle on the next one is whole");
            }
        }
        // Over sixteen pictures every pixel has as many as it should, to a sixteenth, and no two in a row are alike.
        for fade in [20u32, 64, 100, 128, 200, 240] {
            for i in 0..4 {
                let has = (0..16).filter(|&picture| pixels(fade, false, picture) >> (16 * i) & 1 != 0).count() as f32 / 16.0;
                assert!((has - fade as f32 / 255.0).abs() <= 1.0 / 16.0, "{fade}: {has}");
            }
        }
        assert!((0..16).all(|picture| pixels(128, false, picture) != pixels(128, false, picture + 1) && count(pixels(128, false, picture)) == 2));
    }

    /// Each DLSS jitter phase must eventually see both states of the same pixel.
    #[test]
    fn masks_do_not_lock_to_any_dlss_jitter_phase() {
        let seen = |phase: u32| (0..64).filter(|round| pixels(100, false, phase + 32 * round) & 1 != 0).count() as f32 / 64.0;
        assert!((0..32).all(|phase| (seen(phase) - 100.0 / 255.0).abs() < 0.07));
    }

    #[test]
    fn group_bands_keep_custom_widths_and_cover_broad_instances() {
        let ends = [18.0, 30.0, 45.0, 9998.0];
        let wide = widths(&ends, 3, SHARE);
        assert_eq!(
            [(5.0, 5.0), (14.0, 14.0), (14.0, 26.0), (31.0, 31.0), (50.0, 90.0)].map(|(near, far)| between(near, far, &ends, &wide, 3)),
            [1, 3, 7, 4, 8]
        );
        let mut fades = [6.0, 5.0, 70.0, -1.0];
        widen(&ends, &mut fades, 3);
        assert_eq!(fades, [6.0, 7.5, 15.0, -1.0]);
        for scale in [1.0, 1.5, 2.0] {
            let ends = ends.map(|end| end * scale);
            let wide = widths(&ends, 3, SHARE);
            for n in 0..400 {
                let near = n as f32 * 0.25;
                let requested = between(near, near + 12.0, &ends, &wide, 3);
                for i in 0..=48 {
                    let centre = near + i as f32 * 0.25;
                    let which = ends.iter().position(|&end| end > centre).unwrap();
                    let card = if which < 3 && centre > ends[which] - wide[which] { 3 } else { 1 } << which;
                    assert_eq!(requested & card, card);
                }
            }
        }
    }

    #[test]
    fn elapsed_time_wraps_and_repeated_views_do_not_restart_the_fade() {
        let start = Transition::new(0, 1).next(1, false, 2, 65_400);
        assert_eq!(start.shown(64), Shown { which: 0, fade: 128 });
        assert_eq!(start.next(0, false, 2, 64), start);
        assert_eq!(start.next(1, false, 3, 264).shown(264), Shown { which: 1, fade: -1 });
        assert_ne!(place(0x12340, 0), place(0x12340, 64));
    }

    #[test]
    fn it_is_on_unless_it_is_turned_off() {
        assert!(asked(None) && asked(Some("")) && asked(Some("1")) && asked(Some("on")));
        for off in ["0", " OFF ", "false", "No"] {
            assert!(!asked(Some(off)), "{off}");
        }
    }

    #[test]
    fn every_place_is_checked_before_any_hook_goes_in() {
        let sites = || PLACES.into_iter().chain(GUARDS);
        let mut image = vec![0u8; sites().map(|(at, bytes)| at + bytes.len()).max().unwrap()];
        let base = image.as_mut_ptr() as usize;
        for (at, bytes) in sites() {
            image[at..at + bytes.len()].copy_from_slice(bytes);
        }
        for (at, _) in sites() {
            image[at] ^= 1;
            // SAFETY: an image of our own nothing runs.
            assert!(matches!(unsafe { install_at(base) }, Err(Refused::Whole(_))), "{at:#x}");
            image[at] ^= 1;
            assert!(sites().all(|(at, bytes)| image[at..at + bytes.len()] == *bytes), "left as it was");
        }
        // Another build is not even looked at.
        install(&"0".repeat(64), 0).unwrap();
    }

    #[test]
    #[ignore = "requires WOOL_TITLE_OPT_TEST_IMAGE pointing at the retail image, and --test-threads=1"]
    fn retail_masks_and_selectors_compose_with_tree_quality() {
        let base = crate::title_image::lay_out();
        // SAFETY: only isolated functions on a private, hash-checked copy. The title never starts.
        unsafe {
            let masks: extern "win64" fn(u32, u32) -> u64 = std::mem::transmute(base + MASK.0);
            let sample = || [100, 200].map(|fade| [0, 1].map(|rest| masks(fade, rest)));
            let stock = sample();
            assert_eq!(stock, [[0xffff, !0xffff], [0xffff_0000_ffff_ffff, 0x0000_ffff_0000_0000]]);
            assert!(crate::tree_quality::install(BUILD, base).unwrap());
            let tree_sites = || {
                [0x5_1C8C, 0x8_FF2C, 0x509_3F4A, 0x4EC_70D1, 0x557_9B17, 0x646_D1E8, 0x646_D858, 0x646_DEB8]
                    .map(|at| ((base + at) as *const u64).read_unaligned())
            };
            let before = tree_sites();
            install("unknown", base).unwrap();
            assert!(PLACES.iter().chain(&GUARDS).all(|(at, bytes)| together::has(base, *at, bytes)));
            install_at(base).unwrap();
            assert_eq!(tree_sites(), before);
            assert_eq!([0, 1].map(|rest| masks(128, rest)), [pixels(128, false, 0), pixels(128, true, 0)]);
            for (at, bytes) in PLACES {
                assert!(!together::has(base, at, bytes), "{at:#x}");
            }
            // Off for a stretch of `WOOL_AB`: the title's own patterns.
            ON.store(false, Relaxed);
            assert_eq!(sample(), stock);
            ON.store(true, Relaxed);
            exercise_selectors(base, What::Trees);
        }
    }

    #[test]
    #[ignore = "requires WOOL_TITLE_OPT_TEST_IMAGE pointing at the retail image, and --test-threads=1"]
    fn the_titles_selectors_change_slowly_without_tree_quality_too() {
        let base = crate::title_image::lay_out();
        // SAFETY: as above.
        unsafe {
            install_at(base).unwrap();
            exercise_selectors(base, What::Plain);
        }
    }

    #[test]
    #[ignore = "a measurement: WOOL_TITLE_OPT_TEST_IMAGE, optimized, --test-threads=1 --nocapture"]
    fn bench_retail_lod_paths() {
        let base = crate::title_image::lay_out();
        // SAFETY: benchmark only the isolated test fixture.
        unsafe {
            assert!(crate::tree_quality::install(BUILD, base).unwrap());
            exercise_selectors(base, What::Bench);
        }
    }

    /// The median time of a call in nanoseconds, of nine rounds of 100,000.
    fn median_ns<T>(mut call: impl FnMut(u32) -> T) -> f64 {
        let mut samples = [0.0; 9];
        for ns in &mut samples {
            let start = Instant::now();
            for i in 0..100_000 {
                std::hint::black_box(call(i));
            }
            *ns = start.elapsed().as_secs_f64() * 1e9 / 100_000.0;
        }
        samples.sort_by(f64::total_cmp);
        samples[4]
    }

    #[derive(Clone, Copy, PartialEq)]
    enum What {
        /// With `tree_quality` in, at its second factor.
        Trees,
        /// Without it.
        Plain,
        Bench,
    }

    /// A four-mesh palm and a pass with no forced LOD. Use a fixed camera distance
    /// and frame scale in the test copy so the title needs no live scene or TLS.
    unsafe fn exercise_selectors(base: usize, what: What) {
        unsafe fn put<T>(at: usize, value: T) {
            // SAFETY: the test's copy of the program or its own records.
            unsafe { (at as *mut T).write_unaligned(value) };
        }
        extern "win64" fn none(_: Ptr) -> u32 {
            0
        }
        extern "win64" fn unit(_: Ptr) -> f32 {
            1.0
        }
        unsafe extern "win64" fn distance(thing: Ptr) -> f32 {
            unsafe { thing.cast::<f32>().read_unaligned() }
        }
        // SAFETY: synthetic, 16-byte aligned records of the indicated sizes, used only here.
        unsafe {
            let head = &[0x56, 0x57, 0x48, 0x83, 0xEC, 0x38];
            wool_loader::replace(base + 0x4F3_9410, head, distance as *const () as usize).unwrap();
            wool_loader::replace(base + 0x4E6_56E0, head, unit as *const () as usize).unwrap();
            // Jump to the distance helper's alternate view (+0x3e555c4) to
            // skip title TLS. Both frame scales are 1 for this test.
            wool_loader::patch(base + 0x3E5_54B5, &[0x8b, 0x05, 0x71, 0x36, 0xfb, 0x02], &[0xe9, 0x0a, 0x01, 0, 0, 0x90]).unwrap();
            put(base + MODELS_IN_FRAME, 1.0f32);
            put(base + MODELS_IN_FRAME + 0x80, 1.0f32);
            let mut storage = [0u128; 0x120];
            let object = storage.as_mut_ptr() as usize;
            let (mesh, thing, pass, manager) = (object + 0x400, object + 0x500, object + 0x700, object + 0x800);
            let (map, row) = (object + 0xe00, object + 0xf00);
            let table = base + 0x646_D060;
            put(object, table);
            put(object + 8, mesh);
            put(object + 0x14, 7u16);
            put(object + 0x100, 0x1234u32);
            put(object + 0x127, 3u8);
            put(object + 0x2bc, 6.0f32);
            put(mesh + 0x50, [1usize; 4]);
            put(mesh + 0x70, [18.0f32, 30.0, 45.0, 9998.0]);
            put(thing + 0x90, 255u8);
            put(thing + 0x94, 1u8);
            put(pass, pass + 0x40);
            put(pass + 0x60, none as *const () as usize);
            put(pass + 0x68, none as *const () as usize);
            put(base + 0x9C3_B740, manager);
            put(manager + 0x520, manager + 0x530);
            put(map, [0x80u8; 0x90]);
            put(map, 0x34u8);
            put(map + 0x10, [0x1234u32, 0]);
            put(row, 0x1234u32);
            put(row + 0x10, 0x180d_045c_67d3_186bu64);
            put(row + 0x24, 1u8);
            put(base + 0x767_65A4, 1u32);
            put(base + 0x767_65A8, row);
            put(base + 0x767_65B0, 1u32);
            put(base + 0x767_65B8, map);
            put(base + 0x68B_D138, 2.0f32);

            let ordinary: extern "win64" fn(usize, usize, usize, usize, &mut u16) = std::mem::transmute(base + 0x5_1BC0);
            let group: Levels = std::mem::transmute(base + LEVELS.0);
            if what == What::Bench {
                let masks: extern "win64" fn(u32, u32) -> u64 = std::mem::transmute(base + MASK.0);
                put(thing, 35.0f32);
                for enabled in [false, true] {
                    if enabled {
                        install_at(base).unwrap();
                    }
                    let pixel = median_ns(|i| masks(i & 255, i & 1));
                    let single = median_ns(|i| {
                        put(base + FRAME, i / 1000);
                        let mut bits = 0;
                        ordinary(object, thing, pass, mesh, &mut bits);
                        bits
                    });
                    let grouped = median_ns(|_| {
                        let mut bits = 0;
                        group(object as Ptr, thing as Ptr, pass as Ptr, 1, &mut bits);
                        bits
                    });
                    println!("gradient={enabled} median ns a call: mask {pixel:.2}, standalone {single:.2}, grouped {grouped:.2}");
                }
                return;
            }
            if what == What::Plain {
                let at = |frame: u32, d: f32| {
                    put(base + FRAME, frame);
                    put(thing, d);
                    let mut bits = 0;
                    ordinary(object, thing, pass, mesh, &mut bits);
                    (bits & 31, (bits >> 5) & 255, bits & 0x2000 != 0)
                };
                // The limits as the mesh has them: 18 and 30 metres.
                assert_eq!(at(2000, 17.0), (1, 255, false));
                assert_eq!(at(2001, 18.5), (1, 254, true));
                assert_eq!(at(2100, 20.0), (2, 255, false));
                assert_eq!(at(2101, 17.0), (1, 0, true));
                return;
            }
            let mut out = [0u128; 2];
            let ends = out.as_mut_ptr().cast::<f32>();
            let fades = ends.add(4);
            assert_eq!(batch(object as Ptr, ends, fades, table), 3);
            assert_eq!(ends.cast::<[f32; 4]>().read(), [36.0, 60.0, 90.0, 9998.0]);
            assert_eq!(fades.cast::<[f32; 3]>().read(), [9.0, 15.0, 22.5]);

            let at = |frame: u32, d: f32| {
                put(base + FRAME, frame);
                put(thing, d);
                let mut bits = 0;
                ordinary(object, thing, pass, mesh, &mut bits);
                (bits & 31, (bits >> 5) & 255, bits & 0x2000 != 0)
            };
            assert_eq!(at(1000, 35.0), (1, 255, false));
            assert_eq!(at(1001, 36.5), (1, 254, true));
            assert_eq!(at(1100, 40.0), (2, 255, false));
            assert_eq!(at(1101, 35.5), (2, 255, false));
            assert_eq!(at(1102, 30.0), (1, 0, true));
            put(object + 0x14, 6u16);
            assert_eq!(at(1103, 30.0), (4, 255, false));
            put(object + 0x14, 7u16);
            // Off, the title's own at once, and its five metres; on again, no change is made up.
            ON.store(false, Relaxed);
            assert_eq!([at(1200, 30.0), at(1201, 36.5)].map(|(bits, ..)| bits), [1, 2]);
            ON.store(true, Relaxed);
            assert_eq!(at(1300, 36.5), (2, 255, false));

            let bounds: extern "win64" fn(usize, usize, usize, f32, &mut u16) = std::mem::transmute(base + 0x6_DFE0);
            for (d, expected) in [(10.0f32, 1), (33.5, 7), (50.0, 6), (95.0, 8)] {
                let mut bits = 0;
                put(thing, d);
                group(object as Ptr, thing as Ptr, pass as Ptr, 1, &mut bits);
                assert_eq!(bits & 15, expected, "group at {d}");
                put(object + 0x140, [d, 0.0, 0.0, 0.0]);
                put(object + 0x150, [d + 12.0, 0.0, 0.0, 0.0]);
                bounds(object, thing, pass, 2.0, &mut bits);
                assert_eq!(bits & 15, expected, "bounds at {d}");
            }
            // With the fourth slot absent, neither path may request it in the
            // widened part of the last band. Use the unscaled 45 m boundary.
            put(mesh + 0x68, 0usize);
            put(thing, 24.0f32);
            let mut bits = 0;
            group(object as Ptr, thing as Ptr, pass as Ptr, 1, &mut bits);
            assert_eq!(bits & 15, 6);
            put(object + 0x140, [24.0f32, 0.0, 0.0, 0.0]);
            put(object + 0x150, [36.0f32, 0.0, 0.0, 0.0]);
            bounds(object, thing, pass, 1.0, &mut bits);
            assert_eq!(bits & 15, 6);
        }
    }

    #[test]
    fn histories_are_independent_across_objects_and_views() {
        let things: Vec<usize> = (0..2000).map(|i| 0x1_4000_0000 + i * 0x150).collect();
        let all = |choice: u32, frame: u16| {
            things
                .iter()
                .flat_map(|&t| [0, 1].map(|view| resolve(t, view, (choice + view) % 2, false, frame, frame * 16)))
                .collect::<Vec<_>>()
        };
        assert!(all(0, 100).iter().all(|s| s.fade == -1));
        let changing = all(1, 101).iter().filter(|s| s.fade >= 0).count();
        assert!(changing > 3900, "{changing} of 4000: some few share a place");
        let kept = Transition {
            to: 2,
            from: 3,
            began: 54_321,
            seen: 12_345,
        };
        assert_eq!((Transition::unpack(kept.pack(77)), kept.pack(77) >> 34), (kept, 77));
    }
}
