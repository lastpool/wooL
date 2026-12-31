//! Trees keep their mesh farther away in ray traced reflections (`WOOL_RT_TREE_DISTANCE`, twice as far).
//!
//! The scene the rays are traced in has its own distance at which a tree gives way to its flat
//! stand-in: that of its kind, times its scale, which counts as 1 at least. Beyond it a ray finds
//! two crossed cards of coarse squares and stops at one whether the tree has leaves there or not,
//! so a tree in a window or in a parked car's side is made of blocks from some tens of metres on.
//!
//! Here the least factor is 2 (or the 3 or 4 asked for), so the mesh stays so many times as far.
//! Nothing the picture itself draws changes, and nothing but trees. More of the scene's meshes cost
//! the card time: standing still with 2 it was lost in the noise (0.06 ms less, give or take 0.18),
//! on the move it has not been measured. `0` leaves the title's own distance.
//!
//! Adapted from engine v1.0.0's `tree_reflections.rs` (GPL-3.0-or-later). There one of the title's
//! own constants is read; here a number of ours, so that `WOOL_AB` can turn it while the title runs.

use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

/// The title build the offsets are of.
const BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";

/// `vmovss xmm2, [rip + 2d62517h]`: the least factor, the title's constant 1.
const LOAD: usize = 0x0326_49b9;
const STOCK: [u8; 8] = [0xc5, 0xfa, 0x10, 0x15, 0x17, 0x25, 0xd6, 0x02];
/// What follows: the scale's copy, the larger of both, its product with the kind's distance, and
/// the load of the scene's own limit.
const AFTER: [u8; 16] =
    [0xc5, 0xf8, 0x28, 0xc3, 0xc5, 0xea, 0x5f, 0xd3, 0xc5, 0xf2, 0x59, 0xca, 0xc5, 0xfa, 0x10, 0x96];

/// Where the number is that the title reads (0: the title reads its own), and the one asked for.
static NUMBER: AtomicUsize = AtomicUsize::new(0);
static TIMES: AtomicU32 = AtomicU32::new(0);

/// `WOOL_RT_TREE_DISTANCE`: how many times as far, `None` for the title's own distance.
fn asked(value: Option<&str>) -> Option<f32> {
    match value.unwrap_or_default().trim() {
        "" | "2" => Some(2.0),
        "3" => Some(3.0),
        "4" => Some(4.0),
        "0" | "1" => None,
        other if ["off", "false", "no"].iter().any(|off| other.eq_ignore_ascii_case(off)) => None,
        other => {
            tracing::warn!("trees in reflections: WOOL_RT_TREE_DISTANCE={other} is not known (0, 2, 3 or 4); 0");
            None
        }
    }
}

/// The factor the title reads from now on: the one asked for, or its own.
fn turn(on: bool) {
    let at = NUMBER.load(Ordering::Acquire);
    if at != 0 {
        let factor = if on { TIMES.load(Ordering::Relaxed) } else { 1f32.to_bits() };
        // SAFETY: four aligned bytes of ours, never freed, that the title only reads.
        unsafe { &*(at as *const AtomicU32) }.store(factor, Ordering::Relaxed);
    }
}

/// Puts it in the title image at `base` whose hash is `hash`. Call before the title runs.
pub fn install(hash: &str, base: usize) {
    let Some(times) = asked(std::env::var("WOOL_RT_TREE_DISTANCE").ok().as_deref()) else { return };
    if !hash.eq_ignore_ascii_case(BUILD) {
        tracing::warn!("trees in reflections: not this title build, they keep the title's distance");
        return;
    }
    // SAFETY: the image of that hash, mapped at `base`; no title thread runs yet.
    match unsafe { install_at(base, times) } {
        Ok(at) => {
            TIMES.store(times.to_bits(), Ordering::Relaxed);
            NUMBER.store(at, Ordering::Release);
            wool_gpu::on_ab_turn("WOOL_RT_TREE_DISTANCE", turn);
            tracing::info!("trees in reflections: they keep their mesh {times} times as far (WOOL_RT_TREE_DISTANCE)");
        }
        Err(e) => tracing::warn!("trees in reflections: they keep the title's distance: {e}"),
    }
}

/// Where the number is that is read instead of the title's.
///
/// # Safety
/// An image with [`LOAD`] in it is mapped at `base`, and no thread runs its code yet.
unsafe fn install_at(base: usize, times: f32) -> Result<usize, String> {
    // SAFETY: inside the image, by contract.
    if !unsafe { crate::together::has(base, LOAD, &STOCK) && crate::together::has(base, LOAD + 8, &AFTER) } {
        return Err(format!("title+{LOAD:#x} is other code"));
    }
    let at = wool_loader::near_data(base + LOAD, 8).map_err(|e| e.to_string())?.next_multiple_of(4);
    let away = i32::try_from(at as i64 - (base + LOAD + STOCK.len()) as i64).map_err(|_| "no room near enough".to_owned())?;
    // SAFETY: eight bytes of ours, four of them from a multiple of four on.
    unsafe { (at as *mut f32).write(times) };
    let mut load = STOCK;
    load[4..].copy_from_slice(&away.to_le_bytes());
    // SAFETY: by contract; the same instruction with another address, of four readable bytes.
    unsafe { wool_loader::patch(base + LOAD, &STOCK, &load) }.map_err(|e| format!("title+{LOAD:#x} not patched: {e}"))?;
    Ok(at)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_twice_as_far_unless_another_is_asked_for() {
        assert_eq!([None, Some(""), Some(" ")].map(asked), [Some(2.0); 3]);
        for off in [Some("0"), Some("1"), Some("off"), Some("NO"), Some("on"), Some("5"), Some("-2")] {
            assert_eq!(asked(off), None, "{off:?}");
        }
        assert_eq!(["2", " 3 ", "4"].map(|n| asked(Some(n))), [Some(2.0), Some(3.0), Some(4.0)]);
    }

    /// What the instruction at [`LOAD`] reads.
    fn read(base: usize) -> f32 {
        // SAFETY: an image of the tests' own; the address lies in it or in `near_data`'s.
        unsafe {
            let away = ((base + LOAD + 4) as *const i32).read_unaligned();
            ((base + LOAD + STOCK.len()).wrapping_add_signed(away as isize) as *const f32).read_unaligned()
        }
    }

    #[test]
    fn the_title_reads_our_number_and_ab_turns_it() {
        const ONE: usize = 0x05fc_6ed8;
        assert_eq!(LOAD + 8 + u32::from_le_bytes(STOCK[4..].try_into().unwrap()) as usize, ONE);
        let mut image = vec![0u8; ONE + 4];
        let base = image.as_mut_ptr() as usize;
        image[LOAD..LOAD + 8].copy_from_slice(&STOCK);
        image[LOAD + 8..LOAD + 24].copy_from_slice(&AFTER);
        image[ONE..].copy_from_slice(&1f32.to_le_bytes());
        assert_eq!(read(base), 1.0);
        for at in [LOAD, LOAD + 7, LOAD + 8, LOAD + 23] {
            image[at] ^= 1;
            let was = image[LOAD..LOAD + 24].to_vec();
            // SAFETY: an image of our own nothing runs.
            assert!(unsafe { install_at(base, 2.0) }.is_err());
            assert_eq!(image[LOAD..LOAD + 24], was);
            image[at] ^= 1;
        }
        // SAFETY: as above.
        let at = unsafe { install_at(base, 3.0) }.unwrap();
        assert_eq!((read(base), &image[LOAD..LOAD + 4], &image[LOAD + 8..LOAD + 24]), (3.0, &STOCK[..4], &AFTER[..]));
        turn(false);
        assert_eq!(read(base), 3.0, "not told of it yet");
        TIMES.store(3f32.to_bits(), Ordering::Relaxed);
        NUMBER.store(at, Ordering::Release);
        turn(false);
        assert_eq!(read(base), 1.0);
        turn(true);
        assert_eq!(read(base), 3.0);
        NUMBER.store(0, Ordering::Release);
    }

    #[test]
    #[ignore = "requires WOOL_TITLE_OPT_TEST_IMAGE pointing at the retail image"]
    fn the_titles_program_has_the_place() {
        let base = crate::title_image::lay_out();
        assert_eq!(read(base), 1.0);
        // SAFETY: a copy of the program of which nothing runs.
        unsafe { install_at(base, 4.0) }.unwrap();
        assert_eq!(read(base), 4.0);
    }
}
