//! Two rows in the title's pause menu, under its Settings row: "wooL
//! Settings", which opens the layer's settings menu (the one `F1` opens),
//! and "Exit Game", which asks whether to quit and quits the way the title
//! is ended at any quit (its saves and settings written). The title's own
//! Store row opens the layer's page of the add-ons owned
//! (`crate::settings::ask_addons`): the title's page asks its services first
//! and stops at a connection error. `WOOL_PAUSE_STORE=title` leaves it the
//! title's, `=0` hides it. Build 1.0.2.1 only, all in memory while the
//! title runs: no file of the title's is read or changed for it.
//! `WOOL_PAUSE_ENTRY=0` turns all of it off.
//!
//! The title builds its pause menu as a tree of UI nodes each time the menu
//! opens (its page attaches to the UI tree) and frees it when the menu goes
//! (its sidebar grid is destroyed). Six places of the title's are hooked,
//! each only if its bytes are the ones expected:
//!
//! - the page's attach (a slot of the page class's table): on the pause
//!   page, the Settings row is cloned twice with the title's own clone
//!   function, each clone's ids are made its own, its accept behaviour is
//!   given an event of ours, and the clones are inserted after Settings. The
//!   grid's array of rows is first copied into a larger one of the title's
//!   allocator, so the title's own array is never written;
//! - the page's detach: what was noted of the page is forgotten;
//! - the grid's destructor (a slot of the grid class's table): the title's
//!   own array, count and capacity are put back before the grid is torn
//!   down, so the teardown sees the grid as the title made it;
//! - the text node's apply-text function: the clones' labels become ours,
//!   and the Store row, if it is to be hidden, is when its label is applied
//!   (the title shows its rows again after the page attaches);
//! - the image node's display update (a slot of the image class's table):
//!   the clones' icons are drawn as our outlines ([`icons`]) with the UI
//!   runtime's own vector shapes, white, and dark on the highlighted row;
//! - the UI flow's event trigger: our events open the layer's menu (or its
//!   question whether to quit) and are answered as handled, so the title's
//!   flow never sees them. The title's pause menu stays open under ours, as
//!   with `F1`.
//!
//! Where the places and the nodes' fields are: as another port of this
//! build found them, commit bd66bed, its pause menu module (read, not copied).

mod icons;

use std::ffi::c_void;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, AtomicUsize, Ordering};

/// The build whose places these are (its blake3).
const BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";

// The classes' tables and the functions in their slots, as RVAs.
const VT_PAGE: usize = 0x61a_1ac0;
const SLOT_PAGE_ATTACH: usize = 26;
const FN_PAGE_ATTACH: usize = 0x594_9b30;
const SLOT_PAGE_DETACH: usize = 51;
const FN_PAGE_DETACH: usize = 0x22b_c450;
const VT_GRID: usize = 0x631_ad00;
const SLOT_GRID_DTOR: usize = 0;
const FN_GRID_DTOR: usize = 0x22c_c910;
const VT_IMAGE: usize = 0x619_dba0;
const SLOT_IMAGE_UPDATE: usize = 31;
const FN_IMAGE_UPDATE: usize = 0x22c_aa20;
const VT_LIST_ITEM: usize = 0x631_0470;
/// The list item's table slot that gives its parser structure (for the clone).
const SLOT_PAR_STRUCTURE: usize = 2;
const VT_TEXT: usize = 0x61a_2c90;
const VT_BEHAVIOUR: usize = 0x61b_ed90;

// Functions of the title's that are called.
const FN_DEEP_CLONE: usize = 0x19d_49e0;
const FN_POST_CLONE_INIT: usize = 0x195_c2c0;
const FN_SET_VISIBLE: usize = 0x0b8_44a0;
const FN_INSERT_CHILD: usize = 0x199_8580;
const FN_ALLOC_SCOPE_PUSH: usize = 0x4fc_9930;
const FN_ALLOC_SCOPE_POP: usize = 0x4fd_9d80;
const FN_ALLOC: usize = 0x4d9_c140;
/// The UI's allocator (a pointer in the title's data).
const UI_ALLOCATOR: usize = 0x697_35f0;
// The display update every UI node has (the image's own is not run for ours),
// a node's laid-out size, and whether a display object is live.
const FN_NODE_UPDATE: usize = 0x059_1980;
const FN_LAYOUT_SIZE: usize = 0x059_3e30;
const FN_DISPLAY_VALID: usize = 0x530_d6f0;
// The UI runtime's heap (a pointer in the title's data) and its vector shapes.
const UI_RUNTIME_HEAP: usize = 0xabc_c310;
const VT_SHAPE: usize = 0x663_ef50;
const FN_SHAPE_FILLS: usize = 0x025_ea80;
const FN_SHAPE_START_PATH: usize = 0x059_a140;
const FN_SHAPE_MOVE_TO: usize = 0x059_adf0;
const FN_SHAPE_LINE_TO: usize = 0x059_8eb0;
const FN_SET_SHAPE: usize = 0x059_8d50;

// Hooked function entries and their first instructions (whole, position independent).
const FN_APPLY_TEXT: usize = 0x1f6_9aa0;
const APPLY_TEXT_ENTRY: [u8; 8] = [0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x28];
const FN_TRIGGER_FLOW: usize = 0x230_bb90;
const TRIGGER_FLOW_ENTRY: [u8; 6] = [0x56, 0x57, 0x48, 0x83, 0xEC, 0x28];

// Ids of the pause menu's nodes (the low half is the pause app's hash).
const PAUSE_APP: u32 = 0x770f_1a11;
const PAUSE_PAGE: u64 = 0xf513_ba6d_770f_1a11;
const PAUSE_GRID: u64 = 0x10e9_604e_770f_1a11;
const SETTINGS_ROW: u64 = 0xb662_fc4e_770f_1a11;
const STORE_ROW: u64 = 0x5575_29ee_770f_1a11;
/// The Store row's accept event ("to_store"), taken by the title's pause flow
/// only, which would first turn the input off for its own page.
const STORE_EVENT: u32 = 0x5f12_92f6;
/// The accept behaviour among a row's components.
const ACCEPT_BEHAVIOUR: u32 = 0xc427_433c;
/// The trigger's flags of a press that runs an event.
const TRIGGER_PRESS: u32 = 0x48;

// Fields of a UI node.
const NODE_PARENT: usize = 0x70;
const NODE_COMPONENTS: usize = 0x78;
const NODE_ID: usize = 0x80;
const NODE_FLAGS: usize = 0x14c;
const NODE_SHOWN: usize = 0x154;
const NODE_CHILD_CAPACITY: usize = 0x168;
const NODE_CHILD_COUNT: usize = 0x16c;
const NODE_CHILDREN: usize = 0x170;
// Fields of a component.
const COMPONENT_HASH: usize = 0x38;
const COMPONENT_EVENT: usize = 0x78;

/// Twips (the UI runtime's unit) to a pixel.
const TWIPS: f32 = 20.0;
/// The part of an icon node's side the drawings' box takes.
const ICON_FIT: f32 = 0.8;
/// The icon's colour (ARGB): white, and dark on the highlighted (white) row.
const ICON_COLOUR: u32 = 0xFFFF_FFFF;
const ICON_COLOUR_HIGHLIGHTED: u32 = 0xFF00_0000;

/// One of our rows and what is known of it in the open pause menu.
struct Row {
    /// The label, as the apply-text function takes it.
    label: &'static [u8],
    /// Its accept event, and what its ids' high halves are XORed with.
    event: u32,
    icon: fn() -> Vec<(f32, f32)>,
    outline: OnceLock<Vec<(f32, f32)>>,
    text: AtomicUsize,
    /// Its icon's image nodes, as the row is and highlighted.
    image: AtomicUsize,
    image_highlighted: AtomicUsize,
    /// The display objects last drawn on.
    drawn: AtomicUsize,
    drawn_highlighted: AtomicUsize,
}

impl Row {
    const fn new(label: &'static [u8], event: u32, icon: fn() -> Vec<(f32, f32)>) -> Row {
        Row {
            label,
            event,
            icon,
            outline: OnceLock::new(),
            text: AtomicUsize::new(0),
            image: AtomicUsize::new(0),
            image_highlighted: AtomicUsize::new(0),
            drawn: AtomicUsize::new(0),
            drawn_highlighted: AtomicUsize::new(0),
        }
    }

    fn id(&self) -> u64 {
        SETTINGS_ROW ^ (u64::from(self.event) << 32)
    }

    fn name(&self) -> &str {
        std::str::from_utf8(&self.label[..self.label.len() - 1]).unwrap_or("?")
    }

    fn forget(&self) {
        for a in [&self.text, &self.image, &self.image_highlighted, &self.drawn, &self.drawn_highlighted] {
            a.store(0, Ordering::Release);
        }
    }
}

/// Our rows, in their order under Settings.
static ROWS: [Row; 2] = [
    // "wooL" in ASCII.
    Row::new(b"wooL Settings\0", 0x776f_6f4c, icons::settings),
    // "Exit" in ASCII.
    Row::new(b"Exit Game\0", 0x4578_6974, icons::exit),
];

static BASE: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL_ATTACH: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL_DETACH: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL_GRID_DTOR: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL_IMAGE_UPDATE: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL_APPLY_TEXT: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL_TRIGGER_FLOW: AtomicUsize = AtomicUsize::new(0);

static STORE_ITEM: AtomicUsize = AtomicUsize::new(0);
static STORE_TEXT: AtomicUsize = AtomicUsize::new(0);
static STORE_HIDDEN: AtomicBool = AtomicBool::new(false);
/// What the Store row does ([`Store`]).
static STORE: AtomicU8 = AtomicU8::new(Store::Ours as u8);
/// The open pause menu's Store row has the event expected, so that its press is ours.
static STORE_TAKEN: AtomicBool = AtomicBool::new(false);
/// The grid whose array was replaced, and the title's own array, count and capacity.
static GRID: AtomicUsize = AtomicUsize::new(0);
static GRID_ARRAY: AtomicUsize = AtomicUsize::new(0);
static GRID_COUNT: AtomicU32 = AtomicU32::new(0);
static GRID_CAPACITY: AtomicU32 = AtomicU32::new(0);
/// Pause menu openings with the rows put in, and icons drawn, for the log.
static INSERTED: AtomicU32 = AtomicU32::new(0);
static ICONS_DRAWN: AtomicU32 = AtomicU32::new(0);

/// The value of the switch `name`: on unless `0`, `off`, `false` or `no`.
fn wanted(name: &str, value: Option<&str>) -> (bool, bool) {
    match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        None | Some("") => (true, false),
        Some("0" | "off" | "false" | "no") => (false, true),
        Some("1" | "on" | "true" | "yes") => (true, true),
        Some(other) => {
            tracing::warn!("{name}={other}: not 0, off, false, no, 1, on, true or yes; the default (on) taken");
            (true, false)
        }
    }
}

/// `WOOL_PAUSE_STORE`: what the title's Store row does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
enum Store {
    /// Hidden.
    Hidden,
    /// Opens the layer's page of the add-ons owned (the default).
    Ours,
    /// Opens the title's own page.
    Title,
}

impl Store {
    fn of(value: Option<&str>) -> Store {
        if value.is_some_and(|v| v.trim().eq_ignore_ascii_case("title")) {
            Store::Title
        } else if wanted("WOOL_PAUSE_STORE", value).0 {
            Store::Ours
        } else {
            Store::Hidden
        }
    }

    fn is(self) -> bool {
        STORE.load(Ordering::Acquire) == self as u8
    }
}

/// Places the hooks, before the title runs, if the switch is on and the
/// image is the known build; each place is checked first, and a place that
/// differs leaves everything off.
///
/// # Safety
/// `base` is the mapped title image and no title thread runs yet.
pub unsafe fn install(blake3_hex: &str, base: usize) {
    let (on, from_env) = wanted("WOOL_PAUSE_ENTRY", std::env::var("WOOL_PAUSE_ENTRY").ok().as_deref());
    let store = Store::of(std::env::var("WOOL_PAUSE_STORE").ok().as_deref());
    STORE.store(store as u8, Ordering::Release);
    let store_said = match store {
        Store::Hidden => "hidden",
        Store::Ours => "opens the add-ons owned",
        Store::Title => "left to the title",
    };
    let said = match (on, from_env) {
        (true, false) => "on (the default; WOOL_PAUSE_ENTRY=0 turns it off)",
        (false, _) => "off (from the environment, WOOL_PAUSE_ENTRY)",
        (true, true) => "on (from the environment, WOOL_PAUSE_ENTRY)",
    };
    tracing::info!("pause menu entry: the wooL Settings and Exit Game rows: {said}; the Store row {store_said} (WOOL_PAUSE_STORE)");
    if !on {
        return;
    }
    if !blake3_hex.eq_ignore_ascii_case(BUILD) {
        tracing::info!("pause menu entry: not placed, not the build its places are known for");
        return;
    }
    // SAFETY: the caller's promise.
    match unsafe { place(base) } {
        Ok(()) => {
            BASE.store(base, Ordering::Release);
            tracing::info!(
                "pause menu entry: hooks placed (page attach and detach, grid teardown, icon update, apply-text, flow trigger)"
            );
        }
        Err(why) => tracing::warn!("pause menu entry: not placed: {why}"),
    }
}

/// Checks every place, then writes them. Nothing is written unless all match.
///
/// # Safety
/// As [`install`].
unsafe fn place(base: usize) -> Result<(), String> {
    // The attach last: no row goes in before its teardown, detach and icon are hooked.
    let slots = [
        (VT_GRID, SLOT_GRID_DTOR, FN_GRID_DTOR, grid_destroyed as *const () as usize, &ORIGINAL_GRID_DTOR, "grid teardown"),
        (VT_IMAGE, SLOT_IMAGE_UPDATE, FN_IMAGE_UPDATE, image_updated as *const () as usize, &ORIGINAL_IMAGE_UPDATE, "icon update"),
        (VT_PAGE, SLOT_PAGE_DETACH, FN_PAGE_DETACH, page_detached as *const () as usize, &ORIGINAL_DETACH, "page detach"),
        (VT_PAGE, SLOT_PAGE_ATTACH, FN_PAGE_ATTACH, page_attached as *const () as usize, &ORIGINAL_ATTACH, "page attach"),
    ];
    for &(table, slot, function, _, _, name) in &slots {
        let at = base + table + slot * 8;
        if read_u64(at) != Some((base + function) as u64) {
            return Err(format!("the {name} slot at title+{:#x} is not the function expected", table + slot * 8));
        }
    }
    for (entry, bytes, name) in [(FN_APPLY_TEXT, &APPLY_TEXT_ENTRY[..], "apply-text"), (FN_TRIGGER_FLOW, &TRIGGER_FLOW_ENTRY[..], "flow trigger")] {
        if read_bytes(base + entry, bytes.len()).as_deref() != Some(bytes) {
            return Err(format!("the {name} entry at title+{entry:#x} is not the code expected"));
        }
    }
    // SAFETY: the entries were checked just above, are whole instructions
    // with no relative operand, and no title thread runs yet.
    unsafe {
        wool_loader::detour(base + FN_APPLY_TEXT, &APPLY_TEXT_ENTRY, &[], text_applied as *const () as usize, &ORIGINAL_APPLY_TEXT)
            .map_err(|e| format!("apply-text: {e}"))?;
        wool_loader::detour(base + FN_TRIGGER_FLOW, &TRIGGER_FLOW_ENTRY, &[], flow_triggered as *const () as usize, &ORIGINAL_TRIGGER_FLOW)
            .map_err(|e| format!("flow trigger: {e}"))?;
    }
    for (table, slot, function, hook, original, name) in slots {
        let at = base + table + slot * 8;
        original.store(base + function, Ordering::Release);
        // SAFETY: the slot was checked to hold the function; the class
        // tables are the title's read-only data, made writable for this.
        unsafe { wool_loader::patch(at, &((base + function) as u64).to_le_bytes(), &(hook as u64).to_le_bytes()) }
            .map_err(|e| format!("{name}: {e}"))?;
    }
    Ok(())
}

// ------------------------------------------------------------------ reads

/// `len` bytes at `at`, or none where they cannot be read.
fn read_bytes(at: usize, len: usize) -> Option<Vec<u8>> {
    use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    if at < 0x1_0000 {
        return None;
    }
    let mut out = vec![0u8; len];
    let mut got = 0usize;
    // SAFETY: reads this process's memory into our buffer; a page that is
    // not readable makes the call fail instead of faulting.
    let ok = unsafe { ReadProcessMemory(GetCurrentProcess(), at as *const c_void, out.as_mut_ptr().cast(), len, &mut got) };
    (ok != 0 && got == len).then_some(out)
}

fn read_u64(at: usize) -> Option<u64> {
    read_bytes(at, 8).map(|b| u64::from_le_bytes(b.try_into().expect("eight bytes")))
}

fn read_u32(at: usize) -> Option<u32> {
    read_bytes(at, 4).map(|b| u32::from_le_bytes(b.try_into().expect("four bytes")))
}

/// A pointer field that holds a plausible address.
fn read_ptr(at: usize) -> Option<usize> {
    read_u64(at).map(|v| v as usize).filter(|&p| p >= 0x1_0000 && p >> 47 == 0)
}

/// The RVA of the class table a node points to, if it is in the image.
fn class_of(base: usize, node: usize) -> Option<usize> {
    read_ptr(node).and_then(|t| t.checked_sub(base))
}

/// A container's child in slot `i`.
fn child_slot(node: usize, i: usize) -> Option<usize> {
    let count = read_u32(node + NODE_CHILD_COUNT)? as usize;
    if i >= count || count > 64 {
        return None;
    }
    read_ptr(read_ptr(node + NODE_CHILDREN)? + i * 8)
}

/// The attached children of `node`, with their slots: only those that name
/// it as their parent (on a node that is no container those fields are
/// something else).
fn children(node: usize) -> Vec<(usize, usize)> {
    let count = read_u32(node + NODE_CHILD_COUNT).unwrap_or(0) as usize;
    (0..count.min(64))
        .filter_map(|i| child_slot(node, i).map(|c| (i, c)))
        .filter(|&(_, c)| read_ptr(c + NODE_PARENT) == Some(node))
        .collect()
}

/// The first node under `root` (itself included) of class `class` and, when
/// `id` is not 0, of that id; depth first, a bounded walk.
fn find(base: usize, root: usize, class: usize, id: u64, depth: usize, seen: &mut usize) -> Option<usize> {
    if *seen >= 512 {
        return None;
    }
    *seen += 1;
    if class_of(base, root) == Some(class) && (id == 0 || read_u64(root + NODE_ID) == Some(id)) {
        return Some(root);
    }
    if depth == 0 {
        return None;
    }
    children(root).into_iter().find_map(|(_, c)| find(base, c, class, id, depth - 1, seen))
}

/// Every node of class `class` under an attached `root`, depth first.
fn find_all(base: usize, root: usize, class: usize, depth: usize, out: &mut Vec<usize>) {
    if out.len() >= 8 {
        return;
    }
    if class_of(base, root) == Some(class) {
        out.push(root);
    }
    if depth > 0 {
        for (_, c) in children(root) {
            find_all(base, c, class, depth - 1, out);
        }
    }
}

// ------------------------------------------------------------------ hooks

type PageFn = unsafe extern "C" fn(usize);
type GridDtorFn = unsafe extern "C" fn(usize, u32) -> usize;
type UpdateFn = unsafe extern "C" fn(usize, usize, usize);
type ApplyTextFn = unsafe extern "C" fn(usize, usize, usize, u32);
type TriggerFlowFn = unsafe extern "C" fn(*const u32, *const c_void, u32) -> u32;

/// A page attached to the UI tree: after the title's own attach, the pause
/// page gets our rows.
unsafe extern "C" fn page_attached(page: usize) {
    // SAFETY: the original's address, stored before the slot was written.
    let original: PageFn = unsafe { std::mem::transmute(ORIGINAL_ATTACH.load(Ordering::Acquire)) };
    // SAFETY: the title's own call, passed on.
    unsafe { original(page) };
    if read_u64(page + NODE_ID) == Some(PAUSE_PAGE) {
        forget_rows();
        let base = BASE.load(Ordering::Acquire);
        // SAFETY: the pause page the title has just attached, on its UI thread.
        match unsafe { insert_rows(base, page) } {
            Ok(store) => {
                let n = INSERTED.fetch_add(1, Ordering::Relaxed) + 1;
                let line = format!("pause menu entry: the wooL Settings and Exit Game rows inserted under Settings{store} (opening {n})");
                if n == 1 { tracing::info!("{line}") } else { tracing::debug!("{line}") }
            }
            Err(why) => tracing::info!("pause menu entry: skipped at this opening: {why}"),
        }
    }
}

/// A page detached: the pause page's rows are forgotten.
unsafe extern "C" fn page_detached(page: usize) {
    if read_u64(page + NODE_ID) == Some(PAUSE_PAGE) {
        forget_rows();
    }
    // SAFETY: as in `page_attached`.
    let original: PageFn = unsafe { std::mem::transmute(ORIGINAL_DETACH.load(Ordering::Acquire)) };
    // SAFETY: the title's own call, passed on.
    unsafe { original(page) };
}

/// A grid torn down: the one whose array we replaced gets the title's own
/// back first.
unsafe extern "C" fn grid_destroyed(grid: usize, flags: u32) -> usize {
    if grid != 0 && GRID.compare_exchange(grid, 0, Ordering::AcqRel, Ordering::Acquire).is_ok() {
        let array = GRID_ARRAY.swap(0, Ordering::AcqRel);
        // SAFETY: the grid the title is about to tear down, whose array,
        // count and capacity were saved when ours replaced them.
        unsafe {
            std::ptr::write_volatile((grid + NODE_CHILDREN) as *mut usize, array);
            std::ptr::write_volatile((grid + NODE_CHILD_COUNT) as *mut u32, GRID_COUNT.load(Ordering::Acquire));
            std::ptr::write_volatile((grid + NODE_CHILD_CAPACITY) as *mut u32, GRID_CAPACITY.load(Ordering::Acquire));
        }
        forget_rows();
        tracing::debug!("pause menu entry: the grid's own rows put back before its teardown");
    }
    // SAFETY: as in `page_attached`.
    let original: GridDtorFn = unsafe { std::mem::transmute(ORIGINAL_GRID_DTOR.load(Ordering::Acquire)) };
    // SAFETY: the title's own call, passed on.
    unsafe { original(grid, flags) }
}

/// An image node's display updated: our icons are drawn as our outlines,
/// in place of the cloned image's own picture.
unsafe extern "C" fn image_updated(node: usize, display: usize, dirty: usize) {
    let ours = (node != 0)
        .then(|| {
            ROWS.iter().find_map(|r| {
                if node == r.image.load(Ordering::Acquire) {
                    Some((r, false))
                } else if node == r.image_highlighted.load(Ordering::Acquire) {
                    Some((r, true))
                } else {
                    None
                }
            })
        })
        .flatten();
    let base = BASE.load(Ordering::Acquire);
    let Some((row, highlighted)) = ours.filter(|_| base != 0) else {
        // SAFETY: as in `page_attached`.
        let original: UpdateFn = unsafe { std::mem::transmute(ORIGINAL_IMAGE_UPDATE.load(Ordering::Acquire)) };
        // SAFETY: the title's own call, passed on.
        unsafe { original(node, display, dirty) };
        return;
    };
    // SAFETY: the title's functions at their RVAs in the known build, on a
    // node of the open pause menu and the display object it is given.
    unsafe {
        let node_update: UpdateFn = std::mem::transmute(base + FN_NODE_UPDATE);
        node_update(node, display, dirty);
        let valid: unsafe extern "C" fn(usize) -> u8 = std::mem::transmute(base + FN_DISPLAY_VALID);
        if display == 0 || valid(display) == 0 {
            return;
        }
    }
    let drawn = if highlighted { &row.drawn_highlighted } else { &row.drawn };
    let changed = (read_u32(node + NODE_FLAGS).unwrap_or(0) >> 8) & 6 != 0;
    if drawn.load(Ordering::Acquire) == display && !changed {
        return;
    }
    // SAFETY: as above.
    if unsafe { draw_icon(base, row, node, display, highlighted) } {
        drawn.store(display, Ordering::Release);
    }
}

/// A text node's text applied: ours read their labels; the Store row is hidden if it is to be.
unsafe extern "C" fn text_applied(node: usize, display: usize, mut text: usize, dirty: u32) {
    if node != 0 {
        if let Some(row) = ROWS.iter().find(|r| node == r.text.load(Ordering::Acquire)) {
            text = row.label.as_ptr() as usize;
        } else if node == STORE_TEXT.load(Ordering::Acquire) {
            hide_store();
        }
    }
    // SAFETY: as in `page_attached`.
    let original: ApplyTextFn = unsafe { std::mem::transmute(ORIGINAL_APPLY_TEXT.load(Ordering::Acquire)) };
    // SAFETY: the title's own call, its text or our label (a static C string).
    unsafe { original(node, display, text, dirty) }
}

/// A UI flow event triggered: ours open the layer's menu (its question
/// whether to quit, or for the Store row its page of the add-ons owned) and
/// are handled.
unsafe extern "C" fn flow_triggered(event: *const u32, context: *const c_void, flags: u32) -> u32 {
    if !event.is_null() && flags & TRIGGER_PRESS != 0 {
        // SAFETY: the title passes its event's hash by pointer.
        let hash = unsafe { event.read() };
        if hash == ROWS[0].event {
            tracing::info!("pause menu entry: wooL Settings chosen, opening the settings menu");
            crate::settings::ask_open();
            return 1;
        }
        if hash == ROWS[1].event {
            tracing::info!("pause menu entry: Exit Game chosen, asking whether to quit");
            crate::settings::ask_quit();
            return 1;
        }
        if hash == STORE_EVENT && STORE_TAKEN.load(Ordering::Acquire) {
            tracing::info!("pause menu entry: Store chosen, opening the add-ons owned");
            crate::settings::ask_addons();
            return 1;
        }
    }
    // SAFETY: as in `page_attached`.
    let original: TriggerFlowFn = unsafe { std::mem::transmute(ORIGINAL_TRIGGER_FLOW.load(Ordering::Acquire)) };
    // SAFETY: the title's own call, passed on.
    unsafe { original(event, context, flags) }
}

// ------------------------------------------------------------------ the icons

/// Draws `row`'s outline on `display`, `node`'s display object, as one filled
/// path of the UI runtime's vector shapes. False if it could not.
///
/// # Safety
/// `base` is the known build's image; `node` and `display` the title's live
/// image node and its display object, on the title's UI thread.
unsafe fn draw_icon(base: usize, row: &Row, node: usize, display: usize, highlighted: bool) -> bool {
    // The node's laid-out size, in pixels.
    // SAFETY: the title's function at its RVA, on its node.
    let (w, h) = unsafe {
        let size: unsafe extern "C" fn(usize) -> *const [f32; 2] = std::mem::transmute(base + FN_LAYOUT_SIZE);
        let s = size(node);
        if s.is_null() { (64.0, 64.0) } else { ((*s)[0], (*s)[1]) }
    };
    if !(w > 1.0 && h > 1.0 && w < 4096.0 && h < 4096.0) {
        return false;
    }
    let Some(heap) = read_ptr(base + UI_RUNTIME_HEAP) else { return false };
    let Some(heap_table) = read_ptr(heap) else { return false };
    let (Some(alloc), Some(realloc)) = (read_ptr(heap_table + 0x50), read_ptr(heap_table + 0x58)) else { return false };
    // SAFETY: the UI runtime heap's own allocation functions (its table's
    // slots), the shape functions at their RVAs, on a shape made here.
    unsafe {
        let alloc: unsafe extern "C" fn(usize, usize, usize) -> usize = std::mem::transmute(alloc);
        let realloc: unsafe extern "C" fn(usize, usize, usize) -> usize = std::mem::transmute(realloc);
        let shape = alloc(heap, 0x80, 0);
        if shape == 0 {
            return false;
        }
        // An empty shape: its class, one reference, its commands inline.
        std::ptr::write_bytes(shape as *mut u8, 0, 0x80);
        std::ptr::write_volatile(shape as *mut usize, base + VT_SHAPE);
        std::ptr::write_volatile((shape + 0x08) as *mut u32, 1);
        std::ptr::write_volatile((shape + 0x48) as *mut usize, shape + 0x68);
        // One solid fill.
        let fills: unsafe extern "C" fn(usize, usize, usize) = std::mem::transmute(base + FN_SHAPE_FILLS);
        fills(shape + 0x18, shape + 0x18, 1);
        let Some(fill) = read_ptr(shape + 0x18) else { return false };
        std::ptr::write_volatile(fill as *mut u32, if highlighted { ICON_COLOUR_HIGHLIGHTED } else { ICON_COLOUR });
        std::ptr::write_volatile((fill + 0x08) as *mut usize, 0);
        // The outline, centred, the drawings' box a part of the node's smaller side.
        let scale = w.min(h) * ICON_FIT / icons::BOX;
        let (ox, oy) = ((w - icons::BOX * scale) / 2.0, (h - icons::BOX * scale) / 2.0);
        let at = |(x, y): (f32, f32)| ((ox + x * scale) * TWIPS, (oy + y * scale) * TWIPS);
        let start: unsafe extern "C" fn(usize, u32, u32) = std::mem::transmute(base + FN_SHAPE_START_PATH);
        let move_to: unsafe extern "C" fn(usize, f32, f32) = std::mem::transmute(base + FN_SHAPE_MOVE_TO);
        let line_to: unsafe extern "C" fn(usize, f32, f32) = std::mem::transmute(base + FN_SHAPE_LINE_TO);
        let outline = row.outline.get_or_init(row.icon);
        start(shape, 1, 0);
        let first = at(outline[0]);
        move_to(shape, first.0, first.1);
        for &p in &outline[1..] {
            let (x, y) = at(p);
            line_to(shape, x, y);
        }
        line_to(shape, first.0, first.1);
        // The shape's end: one more command byte (6), then its state (5).
        let commands = shape + 0x68;
        let (Some(data), Some(len), Some(room)) = (read_u64(commands), read_u64(commands + 8), read_u64(commands + 0x10)) else {
            return false;
        };
        let (mut data, len, room) = (data as usize, len as usize, room as usize);
        if room < len + 1 {
            let bigger = ((len + 1) + ((len + 1) >> 2) + 3) & !3;
            data = if data != 0 { realloc(heap, data, bigger) } else { alloc(heap, bigger, 0) };
            if data == 0 {
                return false;
            }
            std::ptr::write_volatile(commands as *mut usize, data);
            std::ptr::write_volatile((commands + 0x10) as *mut usize, bigger);
        }
        std::ptr::write_volatile((data + len) as *mut u8, 6);
        std::ptr::write_volatile((commands + 8) as *mut usize, len + 1);
        std::ptr::write_volatile((shape + 0x10) as *mut u32, 5);
        let set_shape: unsafe extern "C" fn(usize, usize) = std::mem::transmute(base + FN_SET_SHAPE);
        set_shape(display, shape);
    }
    if ICONS_DRAWN.fetch_add(1, Ordering::Relaxed) < 4 {
        tracing::debug!(
            "pause menu entry: icon drawn for {} ({}, {w:.0} x {h:.0})",
            row.name(),
            if highlighted { "highlighted" } else { "as it is" }
        );
    }
    true
}

// ------------------------------------------------------------------ the rows

fn forget_rows() {
    for r in &ROWS {
        r.forget();
    }
    STORE_ITEM.store(0, Ordering::Release);
    STORE_TEXT.store(0, Ordering::Release);
    STORE_HIDDEN.store(false, Ordering::Relaxed);
    STORE_TAKEN.store(false, Ordering::Release);
}

fn set_visible(node: usize, visible: bool) {
    let base = BASE.load(Ordering::Acquire);
    if base == 0 || node < 0x1_0000 {
        return;
    }
    // SAFETY: the title's own setter at its RVA in the known build.
    let f: unsafe extern "C" fn(usize, u8) = unsafe { std::mem::transmute(base + FN_SET_VISIBLE) };
    // SAFETY: a node of the open pause menu.
    unsafe { f(node, u8::from(visible)) };
}

/// Hides the Store row, if it is still the Store row.
fn hide_store() {
    let row = STORE_ITEM.load(Ordering::Acquire);
    if row == 0 || read_u64(row + NODE_ID) != Some(STORE_ROW) {
        return;
    }
    set_visible(row, false);
    if !STORE_HIDDEN.swap(true, Ordering::Relaxed) {
        tracing::debug!("pause menu entry: the Store row hidden");
    }
}

/// Visits `clone` in step with `source`, the row it was cloned from: a
/// fresh clone's children do not name it as their parent yet, so its child
/// slots are those of the source's, and each must have its source's class.
fn walk_clone(source: usize, clone: usize, depth: usize, visit: &mut impl FnMut(usize, usize)) {
    if depth > 8 {
        return;
    }
    visit(source, clone);
    for (i, s) in children(source) {
        if let Some(c) = child_slot(clone, i)
            && read_u64(c).is_some()
            && read_u64(c) == read_u64(s)
        {
            walk_clone(s, c, depth + 1, visit);
        }
    }
}

/// The accept behaviour component of a row.
fn accept_behaviour(base: usize, row: usize) -> Option<usize> {
    let bag = read_ptr(row + NODE_COMPONENTS)?;
    let array = read_ptr(bag)?;
    let count = (read_u32(bag + 8)? & 0xffff) as usize;
    if count == 0 || count > 32 {
        return None;
    }
    (0..count)
        .filter_map(|i| read_ptr(array + i * 8))
        .find(|&c| class_of(base, c) == Some(VT_BEHAVIOUR) && read_u32(c + COMPONENT_HASH) == Some(ACCEPT_BEHAVIOUR))
}

/// Notes a row's icon nodes, in the order they were found: the one shown
/// as the row is, and the one shown when it is highlighted (the row's
/// first image is that one when it starts hidden and the second shown).
fn note_icons(row: &Row, images: &[usize]) {
    let shown = |n: usize| read_u32(n + NODE_SHOWN).unwrap_or(0) & 0xff;
    let (plain, highlighted) = match *images {
        [a, b, ..] if shown(a) == 0 && shown(b) != 0 => (b, a),
        [a, b, ..] => (a, b),
        [a] => (a, 0),
        [] => (0, 0),
    };
    row.image.store(plain, Ordering::Release);
    row.image_highlighted.store(highlighted, Ordering::Release);
}

/// A clone of the Settings row made one of ours: its ids, its label node,
/// its icon nodes and its accept event. Not yet in the grid.
///
/// # Safety
/// As [`insert_rows`]; `settings` is the grid's Settings row.
unsafe fn clone_row(base: usize, settings: usize, structure: usize, allocator: usize, row: &Row) -> Result<usize, String> {
    let mut clone = 0usize;
    // SAFETY: the title's clone and its initialisation at their RVAs in the
    // known build, on the Settings row with its structure and the UI's allocator.
    unsafe {
        let deep_clone: unsafe extern "C" fn(usize, usize, *mut usize, usize) -> u8 = std::mem::transmute(base + FN_DEEP_CLONE);
        deep_clone(settings, structure, &mut clone, allocator);
        if clone == 0 || clone == settings {
            return Err(format!("the Settings row could not be cloned for {}", row.name()));
        }
        let init: unsafe extern "C" fn(usize) = std::mem::transmute(base + FN_POST_CLONE_INIT);
        init(clone);
    }
    let mut seen = 0;
    let settings_text = find(base, settings, VT_TEXT, 0, 8, &mut seen).unwrap_or(0);
    let (mut text, mut images) = (0, Vec::new());
    walk_clone(settings, clone, 0, &mut |source, node| {
        if settings_text != 0 && source == settings_text {
            text = node;
        }
        if class_of(base, node) == Some(VT_IMAGE) && images.len() < 8 {
            images.push(node);
        }
        if let Some(id) = read_u64(node + NODE_ID)
            && id as u32 == PAUSE_APP
        {
            // SAFETY: a node of the fresh clone, of its source's class.
            unsafe { std::ptr::write_volatile((node + NODE_ID) as *mut u64, id ^ (u64::from(row.event) << 32)) };
        }
    });
    if text == 0 {
        return Err(format!("the clone for {} has no label node", row.name()));
    }
    let behaviour = accept_behaviour(base, clone).ok_or_else(|| format!("the clone for {} has no accept behaviour", row.name()))?;
    // SAFETY: the clone's own component, found just above.
    unsafe { std::ptr::write_volatile((behaviour + COMPONENT_EVENT) as *mut u32, row.event) };
    set_visible(clone, true);
    row.text.store(text, Ordering::Release);
    note_icons(row, &images);
    Ok(clone)
}

/// Puts our rows after Settings in the pause page's grid. Ok: what was done
/// with the Store row, for the log.
///
/// # Safety
/// `page` is the pause page the title has just attached, on its UI thread.
unsafe fn insert_rows(base: usize, page: usize) -> Result<&'static str, String> {
    if base == 0 {
        return Err("not placed".into());
    }
    let mut seen = 0;
    let grid = find(base, page, VT_GRID, PAUSE_GRID, 10, &mut seen).ok_or("the sidebar grid was not found")?;
    let count = read_u32(grid + NODE_CHILD_COUNT).ok_or("the grid's rows cannot be read")? as usize;
    let capacity = read_u32(grid + NODE_CHILD_CAPACITY).ok_or("the grid's rows cannot be read")? as usize;
    let array = read_ptr(grid + NODE_CHILDREN).ok_or("the grid has no rows")?;
    if count == 0 || count > 32 || capacity < count {
        return Err(format!("the grid has {count} rows of {capacity}"));
    }
    let mut settings = None;
    let mut already = 0;
    for i in 0..count {
        let Some(node) = read_ptr(array + i * 8) else { continue };
        if class_of(base, node) != Some(VT_LIST_ITEM) {
            continue;
        }
        let id = read_u64(node + NODE_ID);
        if let Some(row) = ROWS.iter().find(|r| Some(r.id()) == id) {
            // The grid outlived an earlier opening: the row needs its nodes noted again.
            let mut seen = 0;
            row.text.store(find(base, node, VT_TEXT, 0, 8, &mut seen).unwrap_or(0), Ordering::Release);
            let mut images = Vec::new();
            find_all(base, node, VT_IMAGE, 8, &mut images);
            note_icons(row, &images);
            already += 1;
        } else if id == Some(SETTINGS_ROW) {
            settings = Some((i, node));
        } else if id == Some(STORE_ROW) && Store::Hidden.is() {
            let mut seen = 0;
            STORE_TEXT.store(find(base, node, VT_TEXT, 0, 8, &mut seen).unwrap_or(0), Ordering::Release);
            STORE_ITEM.store(node, Ordering::Release);
        } else if id == Some(STORE_ROW) && Store::Ours.is() {
            let event = accept_behaviour(base, node).and_then(|b| read_u32(b + COMPONENT_EVENT));
            STORE_TAKEN.store(event == Some(STORE_EVENT), Ordering::Release);
            if event != Some(STORE_EVENT) {
                tracing::warn!("pause menu entry: the Store row's event is {event:x?}, not {STORE_EVENT:#x}: left to the title");
            }
        }
    }
    if already == ROWS.len() {
        return Ok(" (already there)");
    }
    if already != 0 {
        return Err("the grid has only some of our rows".into());
    }
    let (at, settings) = settings.ok_or("the Settings row was not found")?;
    let allocator = read_ptr(base + UI_ALLOCATOR).ok_or("the UI allocator is not there yet")?;
    let structure_fn = read_ptr(base + VT_LIST_ITEM + SLOT_PAR_STRUCTURE * 8).ok_or("the row class has no parser structure")?;
    // SAFETY: the list item class's own function, on one of its rows.
    let structure = unsafe { std::mem::transmute::<usize, unsafe extern "C" fn(usize) -> usize>(structure_fn)(settings) };
    if structure == 0 {
        return Err("the Settings row has no parser structure".into());
    }
    let mut clones = Vec::with_capacity(ROWS.len());
    for row in &ROWS {
        // SAFETY: the caller's promise.
        match unsafe { clone_row(base, settings, structure, allocator, row) } {
            Ok(clone) => clones.push(clone),
            Err(why) => {
                forget_rows();
                return Err(why);
            }
        }
    }

    // A larger array of the title's allocator in place of the grid's own,
    // which is put back at the grid's teardown and never written.
    let bigger = (count + 4).max(16);
    // SAFETY: the title's allocator scope and allocation at their RVAs in the known build.
    let new_array = unsafe {
        let push: unsafe extern "C" fn(*mut usize, u32) = std::mem::transmute(base + FN_ALLOC_SCOPE_PUSH);
        let alloc: unsafe extern "C" fn(usize, usize) -> usize = std::mem::transmute(base + FN_ALLOC);
        let pop: unsafe extern "C" fn(usize) = std::mem::transmute(base + FN_ALLOC_SCOPE_POP);
        let mut scope = [0usize; 4];
        push(scope.as_mut_ptr(), 0);
        let new_array = alloc(8, bigger * 8);
        pop(scope[0]);
        new_array
    };
    if new_array < 0x1_0000 {
        return Err("no memory for the grid's rows".into());
    }
    let earlier = GRID.load(Ordering::Acquire);
    if earlier != 0 && earlier != grid {
        tracing::debug!("pause menu entry: an earlier grid {earlier:#x} was not torn down; its rows stay ours");
    }
    GRID_ARRAY.store(array, Ordering::Release);
    GRID_COUNT.store(count as u32, Ordering::Release);
    GRID_CAPACITY.store(capacity as u32, Ordering::Release);
    GRID.store(grid, Ordering::Release);
    // SAFETY: the new array holds `bigger` pointers; the grid is the open
    // pause menu's, on the title's UI thread.
    unsafe {
        std::ptr::copy_nonoverlapping(array as *const usize, new_array as *mut usize, count);
        std::ptr::write_volatile((grid + NODE_CHILDREN) as *mut usize, new_array);
        std::ptr::write_volatile((grid + NODE_CHILD_CAPACITY) as *mut u32, bigger as u32);
    }
    for (n, (clone, row)) in clones.into_iter().zip(&ROWS).enumerate() {
        // SAFETY: the title's insert at its RVA in the known build, with room in the array.
        let inserted = unsafe {
            let insert: unsafe extern "C" fn(usize, usize, i32) -> u8 = std::mem::transmute(base + FN_INSERT_CHILD);
            insert(grid, clone, (at + 1 + n) as i32)
        };
        if inserted == 0 {
            row.forget();
            return Err(format!("the title refused the {} row", row.name()));
        }
    }
    Ok(if Store::Title.is() {
        ", the Store row left to the title"
    } else if STORE_TAKEN.load(Ordering::Acquire) {
        ", the Store row to open the add-ons owned"
    } else if STORE_ITEM.load(Ordering::Acquire) != 0 {
        ", the Store row hidden"
    } else {
        " (no Store row found)"
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_switch_is_on_unless_turned_off() {
        assert_eq!(wanted("X", None), (true, false));
        assert_eq!(wanted("X", Some(" ")), (true, false));
        for off in ["0", "off", "FALSE", " no "] {
            assert_eq!(wanted("X", Some(off)), (false, true), "{off}");
        }
        assert_eq!(wanted("X", Some("1")), (true, true));
        assert_eq!(wanted("X", Some("maybe")), (true, false));
    }

    #[test]
    fn the_store_row_is_ours_the_titles_or_hidden() {
        for ours in [None, Some(""), Some("1"), Some("on"), Some("maybe")] {
            assert_eq!(Store::of(ours), Store::Ours, "{ours:?}");
        }
        assert_eq!(Store::of(Some(" Title ")), Store::Title);
        for off in ["0", "off", "false", "no"] {
            assert_eq!(Store::of(Some(off)), Store::Hidden, "{off}");
        }
    }

    #[test]
    fn our_ids_and_events_are_apart_from_the_titles_and_each_other() {
        let ids: Vec<u64> = ROWS.iter().map(Row::id).collect();
        assert_ne!(ids[0], ids[1]);
        assert_ne!(ROWS[0].event, ROWS[1].event);
        assert!(ROWS.iter().all(|r| r.event != STORE_EVENT));
        for id in &ids {
            assert_eq!(*id as u32, PAUSE_APP);
            assert!(![SETTINGS_ROW, STORE_ROW, PAUSE_GRID, PAUSE_PAGE].contains(id));
        }
        for r in &ROWS {
            assert_eq!(r.label.last(), Some(&0));
            assert!(!r.label[..r.label.len() - 1].contains(&0));
        }
        assert_eq!(ROWS[0].name(), "wooL Settings");
        assert_eq!(ROWS[1].name(), "Exit Game");
    }

    #[test]
    fn reads_of_bad_addresses_give_none() {
        assert_eq!(read_u64(0), None);
        assert_eq!(read_u64(0x10), None);
        let v = 0x1122_3344_5566_7788u64;
        assert_eq!(read_u64(&v as *const u64 as usize), Some(v));
    }
}
