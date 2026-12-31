//! The sun's shadow map stays at its full size (`WOOL_SUN_SHADOWS_FULL`).
//!
//! The title makes two maps for the sun, one of the size its shadow quality
//! says and one of half that, 1,024 at least, and picks one of them each frame:
//! full or half, 1,536 or 1,024 a side at low, 1,280 or 1,024 at medium (the
//! Series S's), 2,048 or 1,024 at high (the Series X's), 4,096 or 2,048 at
//! ultra. It picks the half one for most frames of some streets, and just after
//! the world is entered, and then the shadows' edges are visibly blocky.
//!
//! Here the full one is picked always. Both maps are there in any case, so this
//! takes none of the card's memory; what it costs is the drawing of the larger
//! map. The title's own answer is still worked out and counted, for the log.
//!
//! Adapted from v0.8.1-shadowfix-3 of the sun shadow fix (GPL-3.0-or-later): of
//! its parts only this one.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};

/// The title build the offsets are of.
const BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";

/// Whether this frame has the half map: `fn(shadows) -> bool`, called from one
/// place, once a frame (+0x146e483), whose answer is the number of the map.
const HALF: usize = 0x0328_2450;
/// `push rsi ; push rdi ; sub rsp, 58h`.
const HALF_ENTRY: [u8; 6] = [0x56, 0x57, 0x48, 0x83, 0xec, 0x58];

type Half = extern "system" fn(*const c_void) -> u8;

/// The title's function, as the detour keeps it.
static TITLES: AtomicUsize = AtomicUsize::new(0);
/// Whether the full map is picked: always, but for the stretches in which
/// `WOOL_AB` has the switch off.
static FULL: AtomicBool = AtomicBool::new(true);
/// Frames asked for, and those the title wanted the half map in and did not get it.
static FRAMES: AtomicU64 = AtomicU64::new(0);
static KEPT: AtomicU64 = AtomicU64::new(0);

/// `WOOL_SUN_SHADOWS_FULL`: on unless it says otherwise.
fn asked(value: Option<&str>) -> bool {
    !value.is_some_and(|v| ["0", "off", "false", "no"].iter().any(|off| v.trim().eq_ignore_ascii_case(off)))
}

/// The map of a frame the title wants `half` in, and whether it is another one than that.
fn picked(half: u8, full: bool) -> (u8, bool) {
    if full { (0, half != 0) } else { (half, false) }
}

extern "system" fn half(shadows: *const c_void) -> u8 {
    // SAFETY: the function this stands in for, stored before the first call
    // can come here, with its argument.
    let titles: Half = unsafe { std::mem::transmute(TITLES.load(Ordering::Acquire)) };
    let (map, kept) = picked(titles(shadows), FULL.load(Ordering::Relaxed));
    let frames = FRAMES.fetch_add(1, Ordering::Relaxed) + 1;
    if kept {
        let kept = KEPT.fetch_add(1, Ordering::Relaxed) + 1;
        if kept.is_power_of_two() {
            tracing::info!(kept, frames, "sun shadows: frames that kept the full map where the title wanted half its size");
        }
    }
    map
}

/// Puts it in the title image at `base` whose hash is `hash`. Call before the title runs.
pub fn install(hash: &str, base: usize) {
    if !asked(std::env::var("WOOL_SUN_SHADOWS_FULL").ok().as_deref()) {
        tracing::info!("sun shadows: the title picks between its full and its half map (WOOL_SUN_SHADOWS_FULL=0)");
        return;
    }
    if !hash.eq_ignore_ascii_case(BUILD) {
        tracing::warn!("sun shadows: not this title build, it picks between its full and its half map");
        return;
    }
    // SAFETY: the image of that hash, mapped at `base`; no title thread runs yet.
    match unsafe { install_at(base + HALF, &TITLES) } {
        Ok(()) => {
            wool_gpu::on_ab_turn("WOOL_SUN_SHADOWS_FULL", |on| FULL.store(on, Ordering::Relaxed));
            tracing::info!("sun shadows: always the full map (WOOL_SUN_SHADOWS_FULL=0 leaves it to the title)");
        }
        Err(e) => tracing::warn!("sun shadows: title+{HALF:#x} not hooked, the title picks between its full and its half map: {e}"),
    }
}

/// # Safety
/// As [`wool_loader::detour`]'s: `at` is mapped code no thread runs yet.
unsafe fn install_at(at: usize, titles: &AtomicUsize) -> Result<(), wool_loader::DetourError> {
    // SAFETY: by contract; the bytes are compared first, are three whole
    // instructions with no operand relative to them, and `half` has the
    // function's signature.
    unsafe { wool_loader::detour(at, &HALF_ENTRY, &[], half as *const () as usize, titles) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_on_unless_it_is_turned_off() {
        for on in [None, Some(""), Some("1"), Some("on"), Some("full")] {
            assert!(asked(on), "{on:?}");
        }
        for off in ["0", " OFF ", "false", "No"] {
            assert!(!asked(Some(off)), "{off}");
        }
        assert!(FULL.load(Ordering::Relaxed));
    }

    #[test]
    fn only_a_frame_that_would_have_the_half_map_is_counted() {
        assert_eq!([picked(1, true), picked(0, true)], [(0, true), (0, false)]);
        // Left to the title (a stretch of `WOOL_AB`): its own answer.
        assert_eq!([picked(1, false), picked(0, false)], [(1, false), (0, false)]);
    }

    /// Code of our own with these bytes at its start, never run and never freed.
    fn code(entry: &[u8]) -> usize {
        let page: &'static mut [u8] = vec![0xccu8; 0x1000].leak();
        page[..entry.len()].copy_from_slice(entry);
        page.as_mut_ptr() as usize
    }

    #[test]
    fn the_titles_function_is_hooked_and_other_code_is_not() {
        let first = |at: usize| {
            // SAFETY: a page of `code`.
            unsafe { (at as *const [u8; 6]).read_volatile() }
        };
        let titles = AtomicUsize::new(0);
        let at = code(&HALF_ENTRY);
        // SAFETY: a page of our own nothing runs.
        unsafe { install_at(at, &titles) }.unwrap();
        assert_eq!(first(at)[0], 0xe9, "a jump to ours");
        assert_ne!(titles.load(Ordering::Acquire), 0);

        // Any one byte another: refused, and nothing written.
        for bad in 0..HALF_ENTRY.len() {
            let mut entry = HALF_ENTRY;
            entry[bad] ^= 1;
            let (at, titles) = (code(&entry), AtomicUsize::new(0));
            // SAFETY: as above.
            let e = unsafe { install_at(at, &titles) };
            assert!(matches!(e, Err(wool_loader::DetourError::OtherCode(_))), "{e:?}");
            assert_eq!((first(at), titles.load(Ordering::Acquire)), (entry, 0));
        }
    }

    #[test]
    fn another_build_is_left_alone() {
        // (Its address is not even looked at.)
        install(&"0".repeat(64), 0);
        assert_eq!(TITLES.load(Ordering::Acquire), 0);
    }
}
