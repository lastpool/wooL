//! Near geometry and props that are streamed into view fade in (`WOOL_FADE_IN`).
//!
//! The title has the fade: +0x2628250 begins a newly loaded thing at no opacity if its level's bit
//! is in a mask, and adds to it each frame. But it clears that mask every frame, so a house or a
//! wall is there at once. Here the mask has the near level and the props, and the fade takes 15
//! frames in place of 5. The far model stays until the near one is there, and a jump of the camera
//! still shows all at once: both are the title's own.
//!
//! The levels between, 1 to 4, stay out of the mask: with them the coarse roads and walls can stay
//! over what replaces them.
//!
//! Adapted from engine v1.0.0's `fade_in.rs`, itself adapted from LarpSandwich Native by MochaMishu
//! (GPL-3.0-or-later).

use crate::together::{self, Refused};

/// The title build the offsets are of.
const BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";

/// The near level's bit, and the props'.
const NEAR: u8 = 1 << 0;
const PROPS: u8 = 1 << 5;

/// A place: its offset, the title's bytes and ours.
type Change = (usize, &'static [u8], &'static [u8]);
/// `mov dword ptr [rip + 5fa01b1h], 0`: the mask (+0x9df7330), written each frame.
const MASK: Change = (
    0x03e5_7175,
    &[0xc7, 0x05, 0xb1, 0x01, 0xfa, 0x05, 0, 0, 0, 0],
    &[0xc7, 0x05, 0xb1, 0x01, 0xfa, 0x05, NEAR | PROPS, 0, 0, 0],
);
/// `add ecx, 51`: a frame's part of the 255. Ours is 17.
const STEP: Change = (0x0262_865b, &[0x83, 0xc1, 0x33], &[0x83, 0xc1, 0x11]);

/// `WOOL_FADE_IN`: on unless it says otherwise.
fn asked(value: Option<&str>) -> bool {
    !value.is_some_and(|v| ["0", "off", "false", "no"].iter().any(|off| v.trim().eq_ignore_ascii_case(off)))
}

/// Puts it in the title image at `base` whose hash is `hash`. Call before the title runs. An error
/// means that the title must not start.
pub fn install(hash: &str, base: usize) -> anyhow::Result<()> {
    const WITHOUT: &str = "fade in: what is streamed in is there at once, as the title has it";
    if !asked(std::env::var("WOOL_FADE_IN").ok().as_deref()) {
        tracing::info!("{WITHOUT} (WOOL_FADE_IN=0)");
        return Ok(());
    }
    if !hash.eq_ignore_ascii_case(BUILD) {
        tracing::warn!("{WITHOUT}: not this title build");
        return Ok(());
    }
    // SAFETY: the image of that hash, mapped at `base`; no title thread runs yet.
    match unsafe { install_at(base) } {
        Ok(()) => {
            tracing::info!("fade in: near geometry and props take 15 frames to come (WOOL_FADE_IN=0 for the title's own)");
            Ok(())
        }
        Err(refused) => refused.said(WITHOUT),
    }
}

/// # Safety
/// An image with both places in it is mapped at `base`, and no thread runs its code yet.
unsafe fn install_at(base: usize) -> Result<(), Refused> {
    let changes = [STEP, MASK];
    // SAFETY: by contract; each is one whole instruction with another number in it.
    unsafe {
        together::put_in(base, changes.map(|(rva, title, _)| (rva, title)), |i, at, title| {
            wool_loader::patch(at, title, changes[i].2).map_err(|e| e.to_string())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_on_unless_it_is_turned_off() {
        for on in [None, Some(""), Some("1"), Some("on")] {
            assert!(asked(on), "{on:?}");
        }
        for off in ["0", " OFF ", "false", "No"] {
            assert!(!asked(Some(off)), "{off}");
        }
    }

    #[test]
    fn only_near_things_and_props_are_in_the_mask() {
        assert_eq!(MASK.2[6..], [0b10_0001, 0, 0, 0]);
        assert_eq!((MASK.1.len(), &MASK.1[..6]), (MASK.2.len(), &MASK.2[..6]));
        let to = MASK.0 + MASK.1.len() + u32::from_le_bytes(MASK.1[2..6].try_into().unwrap()) as usize;
        assert_eq!(to, 0x09df_7330);
        // The same instruction with another number, and both end at 255.
        assert_eq!(STEP.1[..2], STEP.2[..2]);
        assert_eq!((u32::from(STEP.1[2]) * 5, u32::from(STEP.2[2]) * 15), (255, 255));
    }

    #[test]
    fn both_go_in_or_neither() {
        let mut image = vec![0u8; MASK.0 + MASK.1.len()];
        let base = image.as_mut_ptr() as usize;
        for (rva, title, _) in [STEP, MASK] {
            image[rva..rva + title.len()].copy_from_slice(title);
        }
        let is = |image: &[u8], ours: bool| {
            [STEP, MASK].iter().all(|&(rva, title, new)| image[rva..rva + title.len()] == *if ours { new } else { title })
        };
        for (rva, ..) in [STEP, MASK] {
            image[rva] ^= 1;
            // SAFETY: an image of our own nothing runs.
            assert!(matches!(unsafe { install_at(base) }, Err(Refused::Whole(_))));
            image[rva] ^= 1;
            assert!(is(&image, false), "left as it was");
        }
        // Another build is not even looked at.
        install(&"0".repeat(64), 0).unwrap();
        // SAFETY: as above.
        unsafe { install_at(base) }.unwrap();
        assert!(is(&image, true));
    }

    const SIZE: usize = 0x200;
    type First = extern "system" fn(*mut u8, *const u64, u64, u64, u8, u8, u8);
    type Second = extern "system" fn(*mut u8, *const u64, u64, u32, u8);

    /// A thing with what the title's two functions read. (Things lie at multiples of 16.)
    struct Thing([u128; SIZE / 16]);

    impl Thing {
        fn at(&mut self) -> *mut u8 {
            self.0.as_mut_ptr().cast()
        }

        fn put<T: Copy>(&mut self, at: usize, value: T) {
            assert!(at + size_of::<T>() <= SIZE);
            // SAFETY: within the thing.
            unsafe { self.at().add(at).cast::<T>().write_unaligned(value) };
        }

        fn opacity(&mut self) -> u8 {
            // SAFETY: as above.
            unsafe { self.at().add(0x90).read() }
        }
    }

    /// The opacity of a house and of its coarse model over 24 frames, by the title's functions for
    /// what is in sight and how opaque it is, from the frame in which the house is loaded.
    fn film(base: usize) -> Vec<(u8, u8)> {
        let drawing = Box::new([0u128; 0x20]);
        let mut pair = [Thing([0; SIZE / 16]), Thing([0; SIZE / 16])];
        let far = pair[1].at() as usize;
        for thing in &mut pair {
            thing.put(0x30, 1u8);
            thing.put(0x92, 0xffffu16);
            thing.put(0x28, drawing.as_ptr() as usize);
        }
        pair[0].put(0x80, far);
        pair[0].put(0x94, 0x40u8);
        for (at, value) in [(0x8c, 1u16), (0x8e, 1), (0x96, 1)] {
            pair[1].put(at, value);
        }
        // SAFETY: two functions of a copy of the program, with the arguments the title gives them.
        let (sight, opaque): (First, Second) =
            unsafe { (std::mem::transmute(base + 0x0262_8250), std::mem::transmute(base + 0x04e6_9e70)) };
        // All there by distance, and in sight, in the frame before too.
        let seen = [255u64 | 1 << 8, 4];
        (0..24)
            .map(|_| {
                // SAFETY: the mask as the instruction at `MASK` writes it each frame.
                unsafe { ((base + 0x09df_7330) as *mut u32).write(((base + MASK.0 + 6) as *const u32).read_unaligned()) };
                for thing in pair.iter_mut().rev() {
                    sight(thing.at(), seen.as_ptr(), 1, 0, 0, 1, 0);
                }
                for thing in &mut pair {
                    opaque(thing.at(), seen.as_ptr(), 0, 0, 0);
                }
                (pair[0].opacity(), pair[1].opacity())
            })
            .collect()
    }

    #[test]
    #[ignore = "requires WOOL_TITLE_OPT_TEST_IMAGE pointing at the retail image"]
    fn a_house_fades_in_over_its_coarse_model_without_a_gap() {
        let base = crate::title_image::lay_out();
        // The camera has not jumped.
        // SAFETY: a flag in the test's copy.
        unsafe { ((base + 0x09df_7334) as *mut u8).write(1) };
        let titles = film(base);
        assert_eq!(titles[0].0, 255, "the title by itself: at once: {titles:?}");
        // SAFETY: the copy, of which nothing runs.
        unsafe { install_at(base) }.unwrap();
        let ours = film(base);
        let near: Vec<u8> = ours.iter().map(|f| f.0).collect();
        assert_eq!(near[..15], std::array::from_fn::<u8, 15, _>(|i| (i as u8 + 1) * 17), "{ours:?}");
        assert!(near[15..].iter().all(|&n| n == 255), "{ours:?}");
        assert!(
            ours[..14].iter().all(|f| f.1 == 255 || f.0.saturating_add(f.1) == 255),
            "nothing is missing while it comes: {ours:?}"
        );
        assert_eq!(ours[23], (255, 0), "then the house alone");
    }
}
