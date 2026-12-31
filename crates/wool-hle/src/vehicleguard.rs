//! A guard for the supported build against a person with a part missing, in
//! the title's search for the closest person.
//!
//! Adapted from engine v1.0.0's `vehicleguard.rs` (GPL-3.0-or-later). Changed:
//! the place the search goes on at is compared as well. The file and the switch
//! have its names, but it is people that are searched, not vehicles: the search
//! takes entities of kind 3 alone (`+0x4beba81`), and the lookup reads the
//! tables of people's parts (`PED_COMP_*` in `vehicle.rs`).
//!
//! The search, which scripts ask for, looks at each person near a place
//! (`+0x4beba70`), asks for one part of theirs (`+0x4bebb5b: call +0x4da10f0`
//! with the handle at `+0x9c`) and reads `+0x650` of it at once. The lookup
//! gives null for a person who has no such part, and the title faults with
//! `0xc0000005 (read 0x650)` at `+0x4bebb60`. That was seen elsewhere three
//! times, 5 to 20 s after a scene had put the player on a busy road, as those
//! left behind were let go.
//!
//! This passes such a person over instead, as the search passes over one it
//! does not want (`+0x4bebbb1`, "no"). Off with `WOOL_VEHICLE_SEARCH_GUARD=0`.
//! RVAs are from the preferred base `0x140000000`; the image's BLAKE3 hash is
//! checked, and the bytes of both places before anything is written.

use crate::title_code::{self, Site};

/// `mov rax, [rax+0x650]`, just after the part is looked up.
/// Nothing branches into it.
const READ: Site =
    Site { at: 0x04be_bb60, bytes: &[0x48, 0x8b, 0x80, 0x50, 0x06, 0x00, 0x00] };
/// The search's "not this one": `xor edi, edi; mov eax, edi`, and the way out,
/// which needs nothing but the stack as it is at [`READ`].
const NOT_THIS_ONE: Site = Site {
    at: 0x04be_bbb1,
    bytes: &[0x31, 0xff, 0x89, 0xf8, 0x48, 0x83, 0xc4, 0x28, 0x5b, 0x5d, 0x5f, 0x5e, 0xc3],
};
const SITES: [&Site; 2] = [&READ, &NOT_THIS_ONE];

/// Stand-in for [`READ`]: no part, or nothing at `+0x650` of it (read at
/// `+0x4bebb67` next), passes the person over (the return goes to
/// [`NOT_THIS_ONE`], 0x4c past the return address `+0x4bebb65`); anything else
/// reads on as before.
///
/// ```text
/// test rax, rax; jz skip
/// mov rax, [rax+0x650]
/// test rax, rax; jz skip
/// ret
/// skip: add qword [rsp], 0x4c; ret
/// ```
const READ_STUB: [u8; 24] = [
    0x48, 0x85, 0xc0, 0x74, 0x0d, 0x48, 0x8b, 0x80, 0x50, 0x06, 0x00, 0x00, 0x48, 0x85, 0xc0, 0x74,
    0x01, 0xc3, 0x48, 0x83, 0x04, 0x24, 0x4c, 0xc3,
];

/// Compares both places, and then puts the call of the stub over the read.
///
/// # Safety
/// `base` is a mapped image that reaches past both, and no title code runs yet.
unsafe fn place(base: usize) -> Result<(), String> {
    // SAFETY: by the contract.
    unsafe { title_code::compare(base, &SITES) }?;
    // SAFETY: one whole instruction, just compared, that no branch enters
    // inside; the stub changes rax as it does, and the flags, which the next
    // instruction but one sets.
    unsafe { wool_loader::call_stub(base + READ.at, READ.bytes, &READ_STUB) }
        .map_err(|e| e.to_string())
}

/// # Safety
/// `base` is the mapped title image and no title thread runs yet.
pub unsafe fn install(blake3_hex: &str, base: usize) {
    title_code::guard(
        "WOOL_VEHICLE_SEARCH_GUARD",
        "closest person search guard",
        "a search that meets a person who is being let go can end the title",
        blake3_hex,
        // SAFETY: by the contract, and the image is the build the places are of.
        || unsafe { place(base) },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::title_code::image::Image;

    #[test]
    fn the_stub_jumps_land_where_they_should() {
        // first jz: from 5 to the skip at 18; second: from 17 to 18
        assert_eq!(READ_STUB[4] as usize, 18 - 5);
        assert_eq!(READ_STUB[16] as usize, 18 - 17);
        assert_eq!(&READ_STUB[18..], &[0x48, 0x83, 0x04, 0x24, 0x4c, 0xc3]);
        // the return address is the site + 5
        assert_eq!(READ.at + 5 + 0x4c, NOT_THIS_ONE.at);
        assert_eq!(&READ_STUB[5..12], READ.bytes);
    }

    #[test]
    fn a_person_without_the_part_is_passed_over_and_any_other_is_read() {
        let image = Image::new(&SITES);
        let before = [
            &[0x56u8, 0x57, 0x55, 0x53][..], // push rsi; push rdi; push rbp; push rbx
            &[0x48, 0x83, 0xec, 0x28],       // sub rsp, 28h: the title's own frame
            &[0x48, 0x89, 0xc8],             // mov rax, rcx: what the lookup gave
        ]
        .concat();
        let start = READ.at - before.len();
        image.write(start, &before);
        // Where the title reads on: the count at +10h, and out with it.
        let after = READ.at + READ.bytes.len();
        let mut on = vec![0x8b, 0x78, 0x10, 0xe9]; // mov edi, [rax+10h]; jmp to `mov eax, edi`
        on.extend(((NOT_THIS_ONE.at + 2 - (after + on.len() + 4)) as u32).to_le_bytes());
        image.write(after, &on);
        // SAFETY: the code just written, for this signature.
        let search = unsafe {
            std::mem::transmute::<usize, extern "system" fn(*const u64) -> u32>(image.base + start)
        };

        let list = [0u64, 0, 7];
        let mut part = [0u64; 0x658 / 8];
        part[0x650 / 8] = list.as_ptr() as u64;
        assert_eq!(search(part.as_ptr()), 7, "the title's own code");

        // SAFETY: the code of the test's own image, which nothing runs now.
        unsafe { place(image.base) }.unwrap();
        assert_eq!(image.read(READ.at, 7)[..1], [0xe8]);
        assert_eq!(image.read(READ.at, 7)[5..], [0x90, 0x90]);
        assert_eq!(search(part.as_ptr()), 7, "read as before");
        assert_eq!(search(std::ptr::null()), 0, "no part");
        part[0x650 / 8] = 0;
        assert_eq!(search(part.as_ptr()), 0, "nothing at +0x650 of it");
    }

    #[test]
    fn other_code_is_left_as_it_is() {
        Image::new(&SITES).refuses_other_code(&SITES, place);
    }

    #[test]
    #[ignore = "requires WOOL_TITLE_OPT_TEST_IMAGE pointing at the retail image"]
    fn it_fits_the_title() {
        let image = Image::of_the_title();
        // SAFETY: the code of the test's own copy, which nothing runs.
        unsafe { place(image.base) }.unwrap();
        assert_eq!(image.read(READ.at, 1), [0xe8]);
        // SAFETY: as above.
        unsafe { place(image.base) }.expect_err("in already");
    }
}
