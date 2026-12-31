//! A tree changes between its flat stand-in and its mesh over 10 metres
//! (`WOOL_TREE_FADE`).
//!
//! The title draws both for a stretch of the way and fades the one into the
//! other. For trees alone the stretch is a number of the object that draws
//! them, and that is 5 metres: a quarter of a second at the speed of a car, so
//! it looks as if the tree jumped. Here the one instruction that loads it loads
//! a constant 10 of the title's instead. Nothing but trees goes by it, and what it
//! costs is that some trees are drawn both ways for 5 metres more.
//!
//! Adapted from v0.8.2 of the native engine's `tree_fade.rs` (GPL-3.0-or-later).

/// The title build the offsets are of.
const BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";

/// `vmovss xmm0, dword ptr [r15 + 334h]`: only for the two kinds of drawable
/// that are trees (the branch at +0x35a40d1 comes to its first byte), and then a
/// jump past the load all others have.
const LOAD: usize = 0x035a_40d8;
const STOCK: [u8; 9] = [0xc4, 0xc1, 0x7a, 0x10, 0x87, 0x34, 0x03, 0x00, 0x00];
/// A constant 10 of the title's.
const TEN: usize = 0x0615_9bd0;
/// `vmovss xmm0, dword ptr [TEN] ; nop`.
const LONGER: [u8; 9] = [0xc5, 0xfa, 0x10, 0x05, 0xf0, 0x5a, 0xbb, 0x02, 0x90];

/// `WOOL_TREE_FADE`: whether the change is the longer one; on unless it says otherwise.
fn asked(value: Option<&str>) -> bool {
    match value.unwrap_or_default().trim().to_ascii_lowercase().as_str() {
        "0" | "5" | "off" | "false" | "no" => false,
        "" | "1" | "10" | "on" | "true" | "yes" => true,
        other => {
            tracing::warn!("trees: WOOL_TREE_FADE={other} is not known (10 or 5); 10");
            true
        }
    }
}

/// Puts it in the title image at `base` whose hash is `hash`. Call before the title runs.
pub fn install(hash: &str, base: usize) {
    if !asked(std::env::var("WOOL_TREE_FADE").ok().as_deref()) {
        tracing::info!("trees: they change into their stand-ins over the title's own 5 m (WOOL_TREE_FADE=0)");
        return;
    }
    if !hash.eq_ignore_ascii_case(BUILD) {
        tracing::warn!("trees: not this title build, they change into their stand-ins over 5 m");
        return;
    }
    // SAFETY: the image of that hash, mapped at `base`; no title thread runs yet.
    match unsafe { install_at(base) } {
        Ok(()) => tracing::info!("trees: they change into their stand-ins over 10 m, not 5 (WOOL_TREE_FADE=0 for the title's own)"),
        Err(e) => tracing::warn!("trees: they change into their stand-ins over 5 m: {e}"),
    }
}

/// # Safety
/// An image with [`LOAD`] and [`TEN`] in it is mapped at `base`, and no thread runs its code yet.
unsafe fn install_at(base: usize) -> Result<(), String> {
    // SAFETY: inside the image, by contract.
    let ten = unsafe { ((base + TEN) as *const f32).read_unaligned() };
    if ten != 10.0 {
        return Err(format!("title+{TEN:#x} is not the constant 10"));
    }
    // SAFETY: by contract; one whole instruction, compared first, gives way to
    // one and a `nop`, and nothing jumps between them.
    unsafe { wool_loader::patch(base + LOAD, &STOCK, &LONGER) }.map_err(|e| format!("title+{LOAD:#x} not patched: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ten_metres_unless_the_titles_own_are_asked_for() {
        for ten in [None, Some(""), Some("1"), Some(" ON "), Some("10"), Some("30")] {
            assert!(asked(ten), "{ten:?}");
        }
        for five in ["0", "5", " Off ", "false", "no"] {
            assert!(!asked(Some(five)), "{five}");
        }
    }

    #[test]
    fn the_load_reads_the_constant() {
        // `vmovss xmm0, [rip + d32]` is eight bytes, and the `nop` makes up for the ninth.
        assert_eq!((&LONGER[..4], LONGER[8]), (&[0xc5, 0xfa, 0x10, 0x05][..], 0x90));
        let away = i32::from_le_bytes(LONGER[4..8].try_into().unwrap());
        assert_eq!((LOAD + 8).wrapping_add_signed(away as isize), TEN);
        assert_eq!(i32::from_le_bytes(STOCK[5..].try_into().unwrap()), 0x334);
    }

    /// A part of an image that has nothing in it but the two places.
    fn image(load: &[u8; 9], ten: f32) -> Vec<u8> {
        let mut image = vec![0u8; TEN + 4];
        image[LOAD..LOAD + 9].copy_from_slice(load);
        image[TEN..].copy_from_slice(&ten.to_le_bytes());
        image
    }

    #[test]
    fn only_the_titles_own_bytes_are_replaced() {
        let mut right = image(&STOCK, 10.0);
        // SAFETY: an image of our own nothing runs.
        unsafe { install_at(right.as_mut_ptr() as usize) }.unwrap();
        assert_eq!((&right[LOAD..LOAD + 9], &right[TEN..]), (&LONGER[..], &10f32.to_le_bytes()[..]));

        let mut code = STOCK;
        code[5] = 0x38;
        for (load, ten) in [(code, 10.0), (STOCK, 15.0), (LONGER, 10.0)] {
            let mut other = image(&load, ten);
            // SAFETY: as above.
            assert!(unsafe { install_at(other.as_mut_ptr() as usize) }.is_err());
            assert_eq!(other[LOAD..LOAD + 9], load, "left as it was");
        }
    }
}
