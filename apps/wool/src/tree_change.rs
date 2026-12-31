//! A tree does not turn into its flat stand-in and back at once (`WOOL_TREE_CHANGE`).
//!
//! The title leaves a tree's stand-in out as soon as its mesh has any opacity at all. Three things
//! follow from that, and are mended here:
//! - a mesh that is streamed in late takes the stand-in away before it is there itself, and stands
//!   there at once. The title is now told of the mesh only once it is solid, 12 frames later, and
//!   the mesh comes in over the stand-in meanwhile ([`report`]);
//! - the batches of props forget how opaque each one is, so a tree, a wall or a prop in one is there
//!   or not. The title's program for them can fade each by itself, and does now ([`write`]);
//! - a stand-in is measured from the near side of its sphere and a mesh from its middle, so a tree
//!   of more than 8 metres radius had neither for a stretch. Its mesh now reaches up to 40 metres
//!   farther, as far as it takes ([`late`]).
//!
//! The first two are done while something fades and cost next to nothing. The last draws the meshes
//! of large trees farther, which the card has to do. No other distance changes, and where
//! `tree_quality` is in, it has none of these places.
//!
//! Adapted from engine v1.0.0's `tree_change.rs`, itself adapted from engine/tree_change.rs and the
//! creation and parent-link hooks in engine/trees.rs of LarpSandwich Native by MochaMishu
//! (GPL-3.0-or-later).

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::*};

use crate::together::{self, Refused};

/// The title build the offsets are of.
const BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";

static BASE: AtomicUsize = AtomicUsize::new(0);
/// Whether things fade now: always, but for the stretches in which `WOOL_AB` has the switch off.
/// How far a large tree's mesh reaches is settled when the tree is made, and stays.
static ON: AtomicBool = AtomicBool::new(true);

const FRAME: usize = 0x077a_e494;
const VIEW: usize = 0x09c3_b740;
const LOOKUP: usize = 0x0529_0f80;
const ROW_COUNT: usize = 0x0767_65a4;
const ROWS: usize = 0x0767_65a8;
const BUCKETS: usize = 0x0767_65b0;
const MAP: usize = 0x0767_65b8;

const REGISTER_GROUP: usize = 0x0529_1600;
const INIT_SINGLE: usize = 0x0526_fd50;
const SINGLE_SLOT: usize = 0x0620_8230;
const LINK: usize = 0x0512_5910;
const LINK_AT_DISTANCE: usize = 0x0026_4080;
const REPORT: usize = 0x04e6_9e70;
const WRITE: usize = 0x04f1_48c0;
const ALLOC: usize = 0x04e3_33d0;

mod entity {
    pub const ARCHETYPE: usize = 0x20;
    pub const PARENT: usize = 0x80;
    pub const END: usize = 0x88;
    pub const CHILDREN: usize = 0x8c;
    pub const OPACITY: usize = 0x90;
    pub const READY: usize = 0x95;
    pub const LEVEL: usize = 0x96;
    pub const MEMBER_END: usize = 0xe8; // groups only
}

mod batch {
    pub const FRAME: usize = 0x10;
    pub const COUNT: usize = 0x228;
    pub const SHORT_FADE: usize = 0x2d0;
    pub const LIST: usize = 0x2f0;
    pub const WORDS: usize = 0x2f8;
    pub const BITS: usize = 0x2fc;
    pub const FLAGS: usize = 0x33c;
    pub const NEXT_COUNT: usize = 0x358;
}

type Ptr = *const u8;

// SAFETY: callers supply a live retail record with a field of this type at the offset.
#[inline]
unsafe fn field<T: Copy>(record: Ptr, offset: usize) -> T {
    unsafe { record.add(offset).cast::<T>().read_unaligned() }
}

// The imposter tests the nearest point of the sphere, while the mesh tests its center.
// The mesh stays solid for 10 m past its end. Keep 2 m of overlap and round outward.
fn late(radius: f32) -> u32 {
    if radius.is_finite() {
        (radius - 8.0).clamp(0.0, 40.0).ceil() as u32
    } else {
        0
    }
}

// The same retail model table as tree_quality. A level-zero entity needs a real
// imposter entry. A parent alone can just as well denote a block of houses.
unsafe fn near_tree(base: usize, object: Ptr) -> Option<(Ptr, f32)> {
    // SAFETY: the title owns the entity, its archetype and the table during lookup.
    unsafe {
        if field::<u8>(object, entity::LEVEL) & 15 != 0 {
            return None;
        }
        let kind = field::<Ptr>(object, entity::ARCHETYPE);
        if kind.is_null() {
            return None;
        }
        let handle = field::<u32>(kind, 0x5c);
        let rows = field::<Ptr>(base as Ptr, ROWS);
        let count = field::<u32>(base as Ptr, ROW_COUNT);
        if handle & 0x3f_ffff == 0x3f_ffff
            || rows.is_null()
            || !(1..=0xffff).contains(&count)
            || !field::<u32>(base as Ptr, BUCKETS).is_power_of_two()
            || field::<Ptr>(base as Ptr, MAP).is_null()
        {
            return None;
        }
        let lookup: unsafe extern "system" fn(u32) -> u32 = std::mem::transmute(base + LOOKUP);
        let id = lookup(handle);
        if id >= count {
            return None;
        }
        let row = rows.add(id as usize * 0xe0);
        let begins = field::<f32>(row, 0x58);
        if field::<u8>(row, 0x24) == 0 || !(0.0..=4000.0).contains(&begins) {
            return None;
        }
        Some((kind, begins))
    }
}

fn length([x, y, z]: [f32; 3], [a, b, c]: [f32; 3]) -> f32 {
    let (x, y, z) = (x - a, y - b, z - c);
    (x * x + y * y + z * z).sqrt()
}

// A group has an additional extent around its members. Grow both ends by the same
// amount. The kind's picture starts at least at unit scale even for a small instance.
unsafe fn extend(object: *mut u8, grouped: bool, begins: f32, radius: f32) {
    // SAFETY: only the constructing thread has this entity. Only a group has +0xe8.
    unsafe {
        let end = object.add(entity::END).cast::<u16>();
        let outer = u32::from(end.read_unaligned());
        let old = if grouped {
            field(object, entity::MEMBER_END)
        } else {
            outer
        };
        let new = old.max(begins.ceil() as u32).saturating_add(late(radius));
        if new != old {
            let extra = (new - old).min(u32::from(u16::MAX) - outer);
            end.write_unaligned((outer + extra) as u16);
            if grouped {
                object
                    .add(entity::MEMBER_END)
                    .cast::<u32>()
                    .write_unaligned(old + extra);
            }
        }
    }
}

/// Starts the record of a new tree and lets its mesh reach its stand-in.
unsafe fn born(base: usize, object: *mut u8, grouped: bool) {
    // SAFETY: this is the initialized, unpublished entity and its model bounds.
    unsafe {
        let Some((kind, begins)) = near_tree(base, object) else {
            // A pool slot previously used by a tree can now hold an unrelated prop.
            let slot = slot(object);
            let old = slot.load(Relaxed);
            if unpack(object, old).is_some() {
                let _ = slot.compare_exchange(old, 0, Relaxed, Relaxed);
            }
            return;
        };
        let radius = length(field(kind, 0x30), field(kind, 0x40)) * 0.5;
        extend(object, grouped, begins, radius);
        let young = Young {
            fading: false,
            since: frame(base),
        };
        slot(object).store(pack(object, young), Relaxed);
    }
}

unsafe extern "system" fn register_group(group: *mut u8) {
    let base = BASE.load(Acquire);
    // SAFETY: the group has both distances before retail registers it at +0x5290A8D.
    unsafe {
        born(base, group, true);
        let original: unsafe extern "system" fn(*mut u8) =
            std::mem::transmute(base + REGISTER_GROUP);
        original(group);
    }
}

type Init = unsafe extern "system" fn(*mut u8, Ptr, Ptr, u32, usize);

unsafe extern "system" fn init_single(
    object: *mut u8,
    from: Ptr,
    map: Ptr,
    index: u32,
    extra: usize,
) {
    let base = BASE.load(Acquire);
    // SAFETY: both retail callers use this signature. The original sets +0x88 and +0x96.
    unsafe {
        let original: Init = std::mem::transmute(base + INIT_SINGLE);
        original(object, from, map, index, extra);
        born(base, object, false);
    }
}

unsafe extern "system" fn link(object: *mut u8, record: Ptr, parent: *mut u8, limit: u8) {
    let base = BASE.load(Acquire);
    // SAFETY: +0x5125910 reads this map record and tail-calls +0x264080. Only substitute
    // a longer near-tree distance, so the parent also gets the corrected maximum at +0x8a.
    unsafe {
        let filed = field::<f32>(record, 0x60);
        let current = if object.is_null() {
            0.0
        } else {
            f32::from(field::<u16>(object, entity::END))
        };
        if !parent.is_null() && filed > 0.0 && current > filed && near_tree(base, object).is_some()
        {
            let at: unsafe extern "system" fn(*mut u8, f32, *mut u8, u16) =
                std::mem::transmute(base + LINK_AT_DISTANCE);
            at(object, current, parent, field(record, 0x5e));
        } else {
            let original: unsafe extern "system" fn(*mut u8, Ptr, *mut u8, u8) =
                std::mem::transmute(base + LINK);
            original(
                object,
                record,
                parent,
                if object.is_null() { 0 } else { limit },
            );
        }
    }
}

const STEPS: u16 = 12;
const GRACE: u16 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Young {
    fading: bool,
    since: u16,
}

impl Young {
    fn next(self, now: u16, ready: bool, opacity: u8) -> Option<Self> {
        let age = now.wrapping_sub(self.since);
        if self.fading {
            // The last step is fully visible. Keep one extra frame before handing off.
            (age <= STEPS).then_some(self)
        } else if !ready {
            Some(Self {
                fading: false,
                since: now,
            })
        } else if age <= GRACE && opacity != 0 {
            Some(Self {
                fading: true,
                since: now,
            })
        } else {
            // Already loaded off camera, or outside its draw distance.
            None
        }
    }

    // CS_Prop_BatchNoCull doubles this fraction and saturates it.
    fn part(self, now: u16) -> Option<f32> {
        let age = now.wrapping_sub(self.since);
        let step = match self.fading {
            true if age <= STEPS => (age + 1).min(STEPS),
            false if age <= GRACE => 1, // the batch was filled before the report
            _ => return None,
        };
        Some(0.5 * f32::from(step) / f32::from(STEPS))
    }
}

// One word per slot, tagged with the whole 47-bit user address. Collisions fall
// back to retail. A worker updating an older tree cannot evict a newer arrival.
const SLOTS: usize = 1 << 13;
static YOUNG: [AtomicU64; SLOTS] = [const { AtomicU64::new(0) }; SLOTS];

fn slot(object: Ptr) -> &'static AtomicU64 {
    let hash = (object as u64 >> 4).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    &YOUNG[(hash >> (64 - SLOTS.trailing_zeros())) as usize]
}

fn pack(object: Ptr, young: Young) -> u64 {
    (object as u64) << 17 | u64::from(young.fading) << 16 | u64::from(young.since)
}

fn unpack(object: Ptr, word: u64) -> Option<Young> {
    (word != 0 && word >> 17 == object as u64).then_some(Young {
        fading: word & (1 << 16) != 0,
        since: word as u16,
    })
}

unsafe fn frame(base: usize) -> u16 {
    // SAFETY: the retail frame counter is an aligned 32-bit word.
    unsafe { AtomicU32::from_ptr((base + FRAME) as *mut u32) }.load(Relaxed) as u16
}

type Report = unsafe extern "system" fn(*mut u8, *const [u64; 2], u64, u32, u8);

unsafe extern "system" fn report(
    object: *mut u8,
    seen: *const [u64; 2],
    mask: u64,
    all: u32,
    always: u8,
) {
    let base = BASE.load(Acquire);
    let slot = slot(object);
    let old = slot.load(Relaxed);
    // SAFETY: the caller owns this entity and supplies its 16-byte visibility record.
    unsafe {
        let original: Report = std::mem::transmute(base + REPORT);
        if ON.load(Relaxed)
            && let Some(young) = unpack(object, old) {
            let opacity = object.add(entity::OPACITY);
            let saved = opacity.read();
            let next = young.next(
                frame(base),
                object.add(entity::READY).read() & 1 != 0,
                saved,
            );
            let word = next.map_or(0, |y| pack(object, y));
            if (old == word || slot.compare_exchange(old, word, Relaxed, Relaxed).is_ok())
                && next.is_some_and(|y| y.fading)
            {
                // Report zero through both opacity inputs just for this call. Retail
                // still performs all its other bookkeeping. Preserve the caller's copy.
                let [first, second] = seen.read_unaligned();
                opacity.write(0);
                original(object, &[first & !0xff, second], mask, all, always);
                opacity.write(saved);
                return;
            }
        }
        original(object, seen, mask, all, always);
    }
}

const WRITTEN: usize = 0x3c;
const LONG: f32 = 10_000.0; // +0x6172274, for batches without the short-fade flag

// Invert the shader's saturate((distance - start) / LONG). Convert the start
// to a finite half, truncating toward zero. Subnormals are immaterial in metres.
fn written(distance: f32, opacity: f32) -> u16 {
    let bits = (distance - opacity * LONG).to_bits();
    let sign = (bits >> 16) as u16 & 0x8000;
    let exp = ((bits >> 23) & 0xff) as i32 - 127 + 15;
    match exp {
        ..=0 => sign,
        1..=30 => sign | (exp as u16) << 10 | ((bits >> 13) as u16 & 0x3ff),
        _ => sign | 0x7bff,
    }
}

type Alloc = unsafe extern "system" fn(u32, u32, u32, u32) -> *mut u32;

// The list lives in the title's frame arena. A single worker fills each batch.
unsafe fn mark(batch: *mut u8, fresh: bool, number: u32, alloc: Alloc) -> bool {
    // SAFETY: batch is exclusively held. The index comes from a 16-bit retail field.
    unsafe {
        let count = field::<u32>(
            batch,
            if fresh {
                batch::NEXT_COUNT
            } else {
                batch::COUNT
            },
        );
        if number >= count || count > 1 << 16 {
            return false;
        }
        let words = count.div_ceil(32);
        let list = batch.add(batch::LIST).cast::<*mut u32>();
        let mut bits = list.read();
        if bits.is_null() {
            bits = alloc(words * 4, 4, 1, 1);
            if bits.is_null() {
                return false;
            }
            bits.write_bytes(0, words as usize);
            list.write(bits);
            batch.add(batch::WORDS).cast::<u32>().write(words);
            batch.add(batch::BITS).cast::<u32>().write(words * 32);
        } else if field::<u32>(batch, batch::WORDS) < words
            || field::<u32>(batch, batch::BITS) < count
        {
            return false;
        }
        let word = bits.add(number as usize / 32);
        word.write(word.read() | (1 << (number % 32)));
        true
    }
}

// At +0x4F13CEC the original three arguments are in rcx, rdx and r8. The batch,
// member index and frame are live in rsi, r12d and ebx. The caller reserves the
// outgoing stack arguments and rewrites them before its next use.
#[unsafe(naked)]
unsafe extern "system" fn writes() {
    core::arch::naked_asm!(
        "mov r9, rsi",
        "mov [rsp + 0x28], r12d",
        "mov [rsp + 0x30], ebx",
        "jmp {}",
        sym write
    )
}

unsafe extern "system" fn write(
    flags: u64,
    instance: *mut u8,
    object: Ptr,
    batch: *mut u8,
    number: u32,
    now: u32,
) {
    let base = BASE.load(Acquire);
    // SAFETY: the original initializes +0x3e..40. Its caller supplies the entity,
    // the 64-byte instance and the batch being filled by this worker.
    unsafe {
        let original: unsafe extern "system" fn(u64, *mut u8, Ptr) =
            std::mem::transmute(base + WRITE);
        original(flags, instance, object);
        if *batch.add(batch::FLAGS) & 6 != 0 {
            return; // retail owns this list
        }
        let fresh = field::<u32>(batch, batch::FRAME) != now;
        let list = batch.add(batch::LIST).cast::<*mut u32>();
        if fresh && !list.read().is_null() {
            // Never follow an arena pointer from an earlier frame, even on an early return.
            list.write(std::ptr::null_mut());
            batch.add(batch::WORDS).cast::<u32>().write(0);
            batch.add(batch::BITS).cast::<u32>().write(0);
        }
        let cpu = *object.add(entity::OPACITY);
        if !ON.load(Relaxed)
            || cpu == 0
            || *batch.add(batch::SHORT_FADE) & 2 != 0
            || field::<u16>(object, entity::CHILDREN) != 0
        {
            return; // keep the fallback behind its children solid
        }
        // Only ramp a streamed model over an actual parent. For distance fades
        // keep the title's scaled opacity: the unscaled +0x88 alone would cut
        // trees off early at higher draw distances.
        let coming = if field::<Ptr>(object, entity::PARENT).is_null() {
            None
        } else {
            unpack(object, slot(object).load(Relaxed)).and_then(|y| y.part(now as u16))
        };
        let opacity = (f32::from(cpu) / 255.0).min(coming.unwrap_or(1.0));
        if opacity >= 0.5 {
            return; // already solid after the shader doubles it
        }
        let view = field::<Ptr>(base as Ptr, VIEW);
        if view.is_null() {
            return;
        }
        // The last column of the three transform rows is the instance position.
        let position = [12, 28, 44].map(|at| field(instance, at));
        let distance = length(position, field(view, 0x20));
        let alloc: Alloc = std::mem::transmute(base + ALLOC);
        if distance.is_finite() && mark(batch, fresh, number, alloc) {
            instance
                .add(WRITTEN)
                .cast::<u16>()
                .write_unaligned(written(distance, opacity));
        }
    }
}

// Verify the callees, caller register assignments, object fields, list layout
// and constants as well as every patch site before changing the first byte.
type Site = (usize, &'static [u8]);
const GUARDS: &[Site] = &[
    (
        LOOKUP,
        &[
            0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x8b, 0x05, 0x24, 0x56, 0x3e, 0x02,
        ],
    ),
    (
        REGISTER_GROUP,
        &[
            0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83,
            0xec, 0x78,
        ],
    ),
    (0x0529_068e, &[0x66, 0x89, 0x8e, 0x88, 0, 0, 0]),
    (0x0529_06bc, &[0x89, 0x8e, 0xe8, 0, 0, 0]),
    (0x0529_0a8a, &[0x48, 0x89, 0xf1]),
    (0x0529_162e, &[0xf6, 0x81, 0x96, 0, 0, 0, 0x0f]),
    (0x0529_1772, &[0x41, 0x80, 0x7f, 0x24, 0, 0x74, 0xb0]),
    (0x04e6_721f, &[0xc5, 0xfa, 0x10, 0x71, 0x58]),
    (
        INIT_SINGLE,
        &[0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x28],
    ),
    (0x0526_fda2, &[0x66, 0x41, 0x89, 0x8e, 0x96, 0, 0, 0]),
    (0x0526_fdaa, &[0x66, 0x41, 0x89, 0x86, 0x88, 0, 0, 0]),
    (0x023d_0d26, &[0x4c, 0x89, 0xfa, 0x49, 0x89, 0xc0]),
    (
        LINK,
        &[
            0x45, 0x84, 0xc9, 0x75, 0x0f, 0xc5, 0xfa, 0x10, 0x4a, 0x60, 0x44, 0x0f, 0xb7, 0x4a,
            0x5e, 0xe9, 0x5c, 0xe7, 0x13, 0xfb,
        ],
    ),
    (
        LINK_AT_DISTANCE,
        &[
            0x48, 0x85, 0xc9, 0x0f, 0x84, 0x40, 0x01, 0, 0, 0x0f, 0xb7, 0x81, 0x96, 0, 0, 0,
        ],
    ),
    (0x0026_40e9, &[0x66, 0x44, 0x89, 0x91, 0x88, 0, 0, 0]),
    (0x04ee_1290, &[0x8b, 0x05, 0xfe, 0xd1, 0x8c, 0x02, 0xc3]),
    (0x04f3_9425, &[0x48, 0x8b, 0x35, 0x14, 0x23, 0xd0, 0x04]),
    (0x04e6_9df5, &[0x48, 0x8b, 0x0f]),
    (0x04e6_9e00, &[0x48, 0x8d, 0x57, 0x10]),
    (
        REPORT,
        &[
            0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xec, 0x20,
            0x0f, 0xb6,
        ],
    ),
    (0x04e6_9fb2, &[0xf6, 0x81, 0x95, 0, 0, 0, 1]),
    (0x04e6_9fbb, &[0x80, 0xb9, 0x90, 0, 0, 0, 0]),
    (
        WRITE,
        &[
            0x56, 0x57, 0x48, 0x83, 0xec, 0x28, 0x48, 0x0f, 0xba, 0xe1, 0x33,
        ],
    ),
    (
        ALLOC,
        &[
            0x48, 0x83, 0xec, 0x28, 0x4c, 0x89, 0xc0, 0x41, 0x89, 0xd0, 0x44, 0x89, 0x4c, 0x24,
            0x20, 0x31,
        ],
    ),
    (0x04f1_3a85, &[0x44, 0x89, 0xc3, 0x48, 0x89, 0xce]),
    (0x04f1_3bad, &[0x45, 0x0f, 0xb7, 0x64, 0x24, 0x04]),
    (0x04f1_3cc3, &[0x4c, 0x89, 0xfa, 0x49, 0x89, 0xf8]),
    (0x04f1_3d6e, &[0x44, 0x89, 0xe0, 0xc1, 0xe0, 0x06]),
    (0x04f1_4101, &[0x48, 0x89, 0x86, 0xf0, 0x02, 0, 0]),
    (0x04f1_4349, &[0xc6, 0x86, 0x21, 0x01, 0, 0, 0xff]),
    (
        0x04f1_4381,
        &[0x8b, 0x8e, 0x58, 0x03, 0, 0, 0x89, 0x8e, 0x28, 0x02, 0, 0],
    ),
    (0x0617_2274, &LONG.to_le_bytes()),
];

fn calls() -> [(usize, [u8; 5], usize); 5] {
    let call = |at: usize, target: usize, hook: *const ()| {
        let [a, b, c, d] = (target as i32 - at as i32 - 5).to_le_bytes();
        (at, [0xe8, a, b, c, d], hook as usize)
    };
    [
        call(0x0529_0a8d, REGISTER_GROUP, register_group as *const ()),
        call(0x00a5_de36, INIT_SINGLE, init_single as *const ()),
        call(0x023d_0d35, LINK, link as *const ()),
        call(0x04e6_9e11, REPORT, report as *const ()),
        call(0x04f1_3cec, WRITE, writes as *const ()),
    ]
}

/// # Safety
/// An image with every place in it is mapped at `base`, and no thread runs its code yet.
unsafe fn install_at(base: usize) -> Result<(), Refused> {
    // SAFETY: by contract.
    if let Some((rva, _)) = GUARDS.iter().find(|(rva, bytes)| !unsafe { together::has(base, *rva, bytes) }) {
        return Err(Refused::Whole(format!("title+{rva:#x} is other code")));
    }
    let calls = calls();
    // The function that makes a single thing is in a table too.
    let slot = (base + INIT_SINGLE).to_le_bytes();
    let [a, b, c, d, e] = calls.each_ref().map(|(rva, old, _)| (*rva, &old[..]));
    // SAFETY: by contract; each call goes to a function of the same signature, and so does the slot.
    unsafe {
        together::put_in(base, [a, b, c, d, e, (SINGLE_SLOT, &slot[..])], |i, at, title| {
            match calls.get(i) {
                Some((_, old, hook)) => wool_loader::call_site(at, old, *hook),
                None => wool_loader::patch(at, title, &(init_single as *const () as usize).to_le_bytes()),
            }
            .map_err(|e| e.to_string())
        })
    }?;
    BASE.store(base, Release);
    Ok(())
}

/// `WOOL_TREE_CHANGE`: on unless it says otherwise.
fn asked(value: Option<&str>) -> bool {
    !value.is_some_and(|v| ["0", "off", "false", "no"].iter().any(|off| v.trim().eq_ignore_ascii_case(off)))
}

/// Puts it in the title image at `base` whose hash is `hash`. Call before the title runs. An error
/// means that the title must not start.
pub fn install(hash: &str, base: usize) -> anyhow::Result<()> {
    const WITHOUT: &str = "trees: a stand-in goes as soon as the mesh begins to come";
    if !asked(std::env::var("WOOL_TREE_CHANGE").ok().as_deref()) {
        tracing::info!("{WITHOUT} (WOOL_TREE_CHANGE=0)");
        return Ok(());
    }
    if !hash.eq_ignore_ascii_case(BUILD) {
        tracing::warn!("{WITHOUT}: not this title build");
        return Ok(());
    }
    // SAFETY: the image of that hash, mapped at `base`; no title thread runs yet.
    match unsafe { install_at(base) } {
        Ok(()) => {
            wool_gpu::on_ab_turn("WOOL_TREE_CHANGE", |on| ON.store(on, Relaxed));
            tracing::info!(
                "trees: a stand-in stays until the mesh is there, props fade one by one, and large trees \
                 reach their stand-ins (WOOL_TREE_CHANGE=0 for the title's own)"
            );
            Ok(())
        }
        Err(refused) => refused.said(WITHOUT),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn young(fading: bool, since: u16) -> Young {
        Young { fading, since }
    }

    // CS_Prop_BatchNoCull (fdd56d97a806bcca), single model with an individual bit.
    fn shown(distance: f32, half: u16, width: f32) -> f32 {
        let sign = if half >> 15 == 0 { 1.0 } else { -1.0 };
        let exp = i32::from((half >> 10) & 31);
        let frac = f32::from(half & 1023) / 1024.0;
        let start = if exp == 0 {
            0.0
        } else {
            sign * (1.0 + frac) * 2f32.powi(exp - 15)
        };
        (2.0 * (distance - start) / width).clamp(0.0, 1.0)
    }

    #[test]
    fn late_arrival_holds_until_the_model_is_solid() {
        let mut state = young(false, 100);
        for now in 101..120 {
            state = state.next(now, false, 255).unwrap();
            assert_eq!(state, young(false, now));
        }
        assert_eq!(state.part(120), Some(0.5 / 12.0)); // batch first
        for age in 0..=12 {
            let now = 120 + age;
            state = state.next(now, true, 255).unwrap();
            assert_eq!(state, young(true, 120));
            assert_eq!(state.part(now), Some(f32::from((age + 1).min(12)) / 24.0));
            assert_eq!(state.next(now, true, 255), Some(state)); // repeated pass
        }
        assert_eq!(state.next(133, true, 255), None);
        assert_eq!(state.part(133), None);
    }

    #[test]
    fn offscreen_and_out_of_range_models_do_not_replay_the_fade() {
        let new = young(false, 100);
        assert_eq!(new.next(104, true, 1), Some(young(true, 104)));
        assert_eq!(new.next(105, true, 255), None);
        assert_eq!(new.next(101, true, 0), None);
        assert_eq!(new.part(105), None);
        assert_eq!(young(true, 100).next(500, true, 255), None);
        assert_eq!(young(true, 100).part(500), None);
    }

    #[test]
    fn frame_wrap_and_slot_collisions_preserve_identity() {
        let new = young(false, u16::MAX);
        let active = young(true, u16::MAX - 1);
        assert_eq!(new.next(1, true, 200), Some(young(true, 1)));
        assert_eq!(active.next(5, true, 200), Some(active));
        assert_eq!(active.part(u16::MAX), Some(1.0 / 12.0));
        let a = 0x7fff_1234_5670usize as Ptr;
        let b = (1usize..100_000)
            .map(|i| (i * 16) as Ptr)
            .find(|&b| std::ptr::eq(slot(a), slot(b)))
            .unwrap();
        for y in [young(false, 0), new, active] {
            assert_eq!(unpack(a, pack(a, y)), Some(y));
            assert_eq!(unpack(b, pack(a, y)), None);
            assert_eq!(unpack(a, pack(b, y)), None);
        }
        assert_eq!(unpack(a, 0), None);
    }

    #[test]
    fn half_distance_tracks_the_requested_opacity_across_the_band() {
        assert_eq!(written(0.0, 0.0), 0);
        assert_eq!(written(1.0, 0.0), 0x3c00);
        assert_eq!(written(0.0, 2.0 / LONG), 0xc000);
        assert_eq!(written(1e9, 0.0), 0x7bff);
        for end in [40.0, 92.0, 212.0, 400.0] {
            for step in 0..=80 {
                let distance = end + step as f32 / 4.0;
                let part = (end + 20.0 - distance) / 20.0;
                let cpu = (255.0 * part) as u8;
                let encoded = written(distance, f32::from(cpu) / 255.0);
                assert!((shown(distance, encoded, LONG) - (2.0 * part).min(1.0)).abs() < 0.01);
            }
            for age in 0..=STEPS {
                let part = young(true, 0).part(age).unwrap();
                for distance in [2.0, end * 0.5, end] {
                    let encoded = written(distance, part);
                    assert!((shown(distance, encoded, LONG) - 2.0 * part).abs() < 0.001);
                }
            }
        }
        assert_eq!(shown(100.0, written(100.0, 0.3), 20.0), 1.0);
    }

    #[repr(align(16))]
    struct Bytes<const N: usize>([u8; N]);

    impl<const N: usize> Bytes<N> {
        fn at(&mut self) -> *mut u8 {
            self.0.as_mut_ptr()
        }

        fn put<T: Copy>(&mut self, offset: usize, value: T) {
            assert!(offset + size_of::<T>() <= N);
            unsafe { self.at().add(offset).cast::<T>().write_unaligned(value) }
        }

        fn get<T: Copy>(&self, offset: usize) -> T {
            assert!(offset + size_of::<T>() <= N);
            unsafe { field(self.0.as_ptr(), offset) }
        }
    }

    #[test]
    fn large_trees_extend_the_member_and_preserve_group_extent() {
        assert_eq!(
            [0.0, 8.0, 8.01, 15.0, 50.0, f32::NAN, f32::INFINITY].map(late),
            [0, 0, 1, 7, 40, 0, 0]
        );
        let mut tree = Bytes([0; 0x200]);
        tree.put(entity::END, 85u16);
        tree.put(entity::MEMBER_END, 60u32);
        unsafe { extend(tree.at(), true, 60.0, 15.0) };
        assert_eq!(tree.get::<u16>(entity::END), 92);
        assert_eq!(tree.get::<u32>(entity::MEMBER_END), 67);
        tree.put(entity::END, 42u16);
        unsafe { extend(tree.at(), false, 60.25, 8.0) };
        assert_eq!(tree.get::<u16>(entity::END), 61);
        assert_eq!(tree.get::<u32>(entity::MEMBER_END), 67);
        tree.put(entity::END, u16::MAX - 1);
        unsafe { extend(tree.at(), true, 60.0, 16.0) };
        assert_eq!(tree.get::<u16>(entity::END), u16::MAX);
        assert_eq!(tree.get::<u32>(entity::MEMBER_END), 68);
    }

    #[test]
    fn the_mesh_covers_the_imposter_start_for_all_native_fade_widths() {
        for begin in [20.0f32, 35.0, 60.0, 100.0, 200.0] {
            for size in [0.7f32, 1.0, 1.2, 1.43] {
                for radius in [1.0, 5.0, 8.0, 10.0, 13.0, 16.0, 22.0, 30.0] {
                    let mut tree = Bytes([0; 0x200]);
                    tree.put(entity::END, (begin * size) as u16);
                    unsafe { extend(tree.at(), false, begin, radius) };
                    let end = f32::from(tree.get::<u16>(entity::END));
                    for width in [5.0, 10.0, 15.0] {
                        let start = size.max(1.0) * (begin - width);
                        for quarter in 0..1600 {
                            let d = quarter as f32 * 0.25;
                            let mesh = ((end + 20.0 - d) / 10.0).clamp(0.0, 1.0);
                            let picture = (2.0 * (d - radius - start) / width).clamp(0.0, 1.0);
                            assert_eq!(
                                mesh.max(picture),
                                1.0,
                                "{begin} {size} {radius} {width} {d}"
                            );
                        }
                    }
                }
            }
        }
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
        // (Other tests of this process may have put it into a copy of the title.)
        let before = BASE.load(Acquire);
        let calls = calls();
        let mut image = vec![0u8; SINGLE_SLOT + 8];
        let base = image.as_mut_ptr() as usize;
        let slot = (base + INIT_SINGLE).to_le_bytes();
        let sites: Vec<(usize, &[u8])> = GUARDS
            .iter()
            .copied()
            .chain(calls.iter().map(|(at, bytes, _)| (*at, &bytes[..])))
            .chain([(SINGLE_SLOT, &slot[..])])
            .collect();
        for &(at, bytes) in &sites {
            image[at..at + bytes.len()].copy_from_slice(bytes);
        }
        for &(at, _) in &sites {
            image[at] ^= 1;
            // SAFETY: an image of our own nothing runs.
            assert!(matches!(unsafe { install_at(base) }, Err(Refused::Whole(_))), "{at:#x}");
            image[at] ^= 1;
            assert!(sites.iter().all(|&(at, bytes)| image[at..at + bytes.len()] == *bytes), "left as it was");
        }
        // Another build is not even looked at.
        install(&"0".repeat(64), 0).unwrap();
        assert_eq!(BASE.load(Acquire), before);
    }

    #[test]
    #[ignore = "requires WOOL_TITLE_OPT_TEST_IMAGE pointing at the retail image, and --test-threads=1"]
    fn the_titles_program_has_every_place() {
        let base = crate::title_image::lay_out();
        unsafe { install_at(base) }.unwrap();
        for (at, old, _) in calls() {
            assert!(!unsafe { together::has(base, at, &old) }, "{at:#x}");
        }
        let ours = (init_single as *const () as usize).to_le_bytes();
        assert!(unsafe { together::has(base, SINGLE_SLOT, &ours) });
    }

    // A single list with two words. The frame arena may return dirty memory.
    static ARENA: std::sync::atomic::AtomicPtr<u32> =
        std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());

    unsafe extern "system" fn allocate(bytes: u32, alignment: u32, a: u32, b: u32) -> *mut u32 {
        if (bytes, alignment, a, b) != (8, 4, 1, 1) {
            return std::ptr::null_mut();
        }
        ARENA.load(Relaxed)
    }

    #[test]
    fn invalid_counts_and_failed_allocations_never_publish_a_bit() {
        unsafe extern "system" fn fail(_: u32, _: u32, _: u32, _: u32) -> *mut u32 {
            std::ptr::null_mut()
        }
        let mut group = Bytes([0; 0x400]);
        for (count, index) in [(0, 0), (32, 32), (65_537, 1), (50, 33)] {
            group.put(batch::NEXT_COUNT, count as u32);
            assert!(!unsafe { mark(group.at(), true, index, fail) });
            assert_eq!(group.get::<usize>(batch::LIST), 0);
            assert_eq!(group.get::<u32>(batch::WORDS), 0);
        }
        let mut mask = [0u32; 2];
        group.put(batch::LIST, mask.as_mut_ptr());
        group.put(batch::COUNT, 50u32);
        group.put(batch::WORDS, 1u32);
        group.put(batch::BITS, 32u32);
        assert!(!unsafe { mark(group.at(), false, 33, fail) });
        assert_eq!(mask, [0; 2]);
        group.put(batch::WORDS, 2u32);
        group.put(batch::BITS, 64u32);
        for index in [0, 31, 32, 49] {
            assert!(unsafe { mark(group.at(), false, index, fail) });
        }
        assert_eq!(mask, [0x8000_0001, 0x0002_0001]);
    }

    // Recreate the calling registers and outgoing argument area of +0x4F13CEC.
    #[unsafe(naked)]
    unsafe extern "system" fn fill(
        flags: u64,
        instance: *mut u8,
        object: Ptr,
        batch: *mut u8,
        index: u64,
        frame: u64,
    ) {
        core::arch::naked_asm!(
            "push rsi", "push r12", "push rbx", "sub rsp, 0x30",
            "mov rsi, r9", "mov r12, [rsp + 0x70]", "mov rbx, [rsp + 0x78]",
            "call {}",
            "add rsp, 0x30", "pop rbx", "pop r12", "pop rsi", "ret",
            sym writes
        )
    }

    // Only this test calls the isolated retail routines. Its own model table, frame
    // storage and records stand in for a running title. No entry point or game loop.
    #[test]
    #[ignore = "requires WOOL_TITLE_OPT_TEST_IMAGE pointing at the retail image, and --test-threads=1"]
    fn retail_tree_link_report_and_instance_writer() {
        const PALM: u32 = 0x1234;
        let base = crate::title_image::lay_out();
        unsafe { install_at(base) }.unwrap();
        let mut map = Bytes([0x80; 0x90]);
        let mut row = Bytes([0; 0xe0]);
        map.put(0, (PALM & 0x7f) as u8);
        map.put(0x10, [PALM, 0]);
        row.put(0, PALM);
        row.put(0x24, 5u8);
        row.put(0x58, 60.0f32);
        let mut kind = Bytes([0; 0x80]);
        kind.put(0x5c, PALM);
        kind.put(0x40, [0.0f32, 0.0, 30.0]);
        let mut tree = Bytes([0; 0x200]);
        tree.put(entity::ARCHETYPE, kind.at());
        tree.put(entity::END, 60u16);
        tree.put(entity::READY, 9u8);
        tree.put(0xba, 0xabcdu16);
        let mut parent = Bytes([0; 0x200]);
        let mut parent_bits = [0u32; 2];
        parent.put(0x30, 12u8);
        parent.put(0x130, parent_bits.as_mut_ptr());
        parent.put(0x138, 2u32);
        parent.put(0x13c, 40u32);
        let mut record = Bytes([0; 0x80]);
        record.put(0x60, 60.0f32);
        record.put(0x5e, 3u16);
        let mut view = Bytes([0; 0x40]);
        view.put(0x20, [1.0f32, 2.0, 3.0]);
        let mut batch = Bytes([0; 0x400]);
        batch.put(batch::NEXT_COUNT, 50u32);
        let mut instance = Bytes([0; 64]);
        instance.put(12, 4.0f32);
        instance.put(28, 6.0f32);
        instance.put(44, 15.0f32); // distance 13 from the supplied camera
        let mut bits = [u32::MAX; 2];
        // SAFETY: verified private image. The four routines used here need only these
        // fields. Replace the allocator before exercising the batch writer.
        unsafe {
            wool_loader::replace(
                base + ALLOC,
                &[0x48, 0x83, 0xec, 0x28, 0x4c, 0x89, 0xc0],
                allocate as *const () as usize,
            )
            .unwrap();
            ((base + ROW_COUNT) as *mut u32).write(1);
            ((base + ROWS) as *mut Ptr).write(row.at());
            ((base + BUCKETS) as *mut u32).write(1);
            ((base + MAP) as *mut Ptr).write(map.at());
            ((base + VIEW) as *mut Ptr).write(view.at());
            ((base + FRAME) as *mut u32).write(20);
            born(base, tree.at(), false);
            assert_eq!(tree.get::<u16>(entity::END), 67);
            link(tree.at(), record.at(), parent.at(), 1);
            assert_eq!(tree.get::<u16>(entity::END), 67);
            assert_eq!(parent.get::<u16>(0x8a), 67);
            assert_eq!(tree.get::<u16>(0x92), 3);
            parent.put(0x30, 1u8);
            ARENA.store(bits.as_mut_ptr(), Relaxed);
            for age in 0..=14u32 {
                let now = 21 + age;
                ((base + FRAME) as *mut u32).write(now);
                tree.put(entity::OPACITY, 255u8);
                let seen = [0x1ff, 0];
                report(tree.at(), &seen, 1, 0, 0);
                assert_eq!(seen, [0x1ff, 0]);
                assert_eq!(tree.get::<u8>(entity::OPACITY), 255);
                assert_eq!(
                    parent_bits[0],
                    if age <= 12 { 0 } else { 1 << 3 },
                    "frame {age}"
                );
                instance.put(WRITTEN, 0xaaaa_5555u32);
                fill(0, instance.at(), tree.at(), batch.at(), 33, now.into());
                batch.put(batch::FRAME, now);
                batch.put(batch::COUNT, 50u32);
                assert_eq!(instance.get::<u16>(WRITTEN + 2), 0xabcd);
                if age < 11 {
                    assert_eq!(bits, [0, 2]);
                    assert_eq!(batch.get::<u32>(batch::WORDS), 2);
                    assert_eq!(batch.get::<u32>(batch::BITS), 64);
                    let visible = shown(13.0, instance.get(WRITTEN), LONG);
                    assert!((visible - (age + 1) as f32 / 12.0).abs() < 0.001);
                } else {
                    assert_eq!(batch.get::<usize>(batch::LIST), 0);
                    assert_eq!(instance.get::<u16>(WRITTEN), 0x5555);
                }
            }
            // A wall with a parent, then a standalone prop. Both keep the CPU fade.
            kind.put(0x5c, PALM + 1);
            tree.put(entity::OPACITY, 102u8);
            fill(0, instance.at(), tree.at(), batch.at(), 33, 100);
            assert!((shown(13.0, instance.get(WRITTEN), LONG) - 0.8).abs() < 0.001);
            batch.put(batch::FRAME, 100u32);
            tree.put(entity::PARENT, 0usize);
            tree.put(entity::OPACITY, 40u8);
            fill(0, instance.at(), tree.at(), batch.at(), 1, 100);
            assert_eq!(bits, [2, 2]);
            assert!((shown(13.0, instance.get(WRITTEN), LONG) - 80.0 / 255.0).abs() < 0.001);

            // Off for a stretch of `WOOL_AB`: the title's own, and no list of an earlier frame stays.
            ON.store(false, Relaxed);
            instance.put(WRITTEN, 0x5555u16);
            fill(0, instance.at(), tree.at(), batch.at(), 1, 101);
            assert_eq!((batch.get::<usize>(batch::LIST), instance.get::<u16>(WRITTEN)), (0, 0x5555));
            ON.store(true, Relaxed);
            fill(0, instance.at(), tree.at(), batch.at(), 1, 100);
            assert_eq!(bits, [2, 0]);
            bits = [2, 2];

            // Do not touch an engine-owned list. Clear our previous frame's list even
            // when the first member in a new frame does not need an individual fade.
            batch.put(batch::FLAGS, 6u8);
            fill(0, instance.at(), tree.at(), batch.at(), 2, 101);
            assert_eq!(batch.get::<*mut u32>(batch::LIST), bits.as_mut_ptr());
            assert_eq!(bits, [2, 2]);
            batch.put(batch::FLAGS, 0u8);
            batch.put(batch::SHORT_FADE, 2u8);
            fill(0, instance.at(), tree.at(), batch.at(), 2, 101);
            assert_eq!(batch.get::<usize>(batch::LIST), 0);
            batch.put(batch::SHORT_FADE, 0u8);
            tree.put(entity::CHILDREN, 2u16);
            fill(0, instance.at(), tree.at(), batch.at(), 2, 102);
            assert_eq!(batch.get::<usize>(batch::LIST), 0);
            tree.put(entity::CHILDREN, 0u16);
            ARENA.store(std::ptr::null_mut(), Relaxed);
            instance.put(WRITTEN, 0x5555u16);
            fill(0, instance.at(), tree.at(), batch.at(), 2, 103);
            assert_eq!(batch.get::<usize>(batch::LIST), 0);
            assert_eq!(instance.get::<u16>(WRITTEN), 0x5555);
        }
    }

    // Measure the two branches separately with warm records. The original writer is
    // included in the hooked timings. No arena allocation, GPU work or game loop.
    #[test]
    #[ignore = "a measurement: WOOL_TITLE_OPT_TEST_IMAGE, optimized, --test-threads=1 --nocapture"]
    fn bench_retail_instance_writer() {
        use std::hint::black_box;
        use std::time::Instant;

        fn median_ns(mut run: impl FnMut()) -> f64 {
            const N: usize = 250_000;
            let mut samples = [0.0; 9];
            for ns in &mut samples {
                let start = Instant::now();
                for _ in 0..N {
                    run();
                }
                *ns = start.elapsed().as_secs_f64() * 1e9 / N as f64;
            }
            samples.sort_by(f64::total_cmp);
            samples[4]
        }

        let base = crate::title_image::lay_out();
        let mut instance = Bytes([0; 64]);
        let mut tree = Bytes([0; 0x200]);
        let mut view = Bytes([0; 0x40]);
        let mut batch = Bytes([0; 0x400]);
        let mut mask = [0u32; 2];
        instance.put(12, 60f32);
        batch.put(batch::FRAME, 42u32);
        batch.put(batch::COUNT, 50u32);
        batch.put(batch::LIST, mask.as_mut_ptr());
        batch.put(batch::WORDS, 2u32);
        batch.put(batch::BITS, 64u32);
        tree.put(entity::OPACITY, 255u8);
        tree.put(entity::PARENT, 1usize);
        // SAFETY: only the verified writer's two-byte copy runs, on private records.
        unsafe {
            ((base + VIEW) as *mut Ptr).write(view.at());
            let original: unsafe extern "system" fn(u64, *mut u8, Ptr) =
                std::mem::transmute(base + WRITE);
            let previous = BASE.swap(base, AcqRel);
            let retail = median_ns(|| original(0, black_box(instance.at()), tree.at()));
            let solid = median_ns(|| write(0, black_box(instance.at()), tree.at(), batch.at(), 33, 42));
            tree.put(entity::OPACITY, 80u8);
            let partial =
                median_ns(|| write(0, black_box(instance.at()), tree.at(), batch.at(), 33, 42));
            BASE.store(previous, Release);
            assert_eq!(mask, [0, 2]);
            println!(
                "Median ns/instance (9 x 250000): retail {retail:.2}, solid {solid:.2}, fading {partial:.2}"
            );
        }
    }
}
