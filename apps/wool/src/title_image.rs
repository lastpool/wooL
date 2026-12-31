//! The title's program laid out in memory for tests, as Windows would. The file is only read:
//! `WOOL_TITLE_OPT_TEST_IMAGE` names it. Its entry never runs.
//!
//! Adapted from engine v1.0.0's `program_tests.rs` (GPL-3.0-or-later).

use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAlloc};

/// The title build the offsets in the tests are of.
const BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";

/// Where a fresh copy lies, never freed.
pub(crate) fn lay_out() -> usize {
    const PREFERRED: u64 = 0x1_4000_0000;
    let path = std::env::var_os("WOOL_TITLE_OPT_TEST_IMAGE").expect("retail image path");
    let file = std::fs::read(path).expect("read retail image");
    assert_eq!(blake3::hash(&file).to_hex().as_str(), BUILD, "another build of the title");
    let info = wool_pe::ImageInfo::parse(&file).expect("parse original image");
    // SAFETY: memory of the test's own, as large as the program says.
    let base = unsafe {
        VirtualAlloc(std::ptr::null(), info.size_of_image as usize, MEM_RESERVE | MEM_COMMIT, PAGE_EXECUTE_READWRITE)
    } as usize;
    assert_ne!(base, 0);
    let data = |s: &wool_pe::SectionInfo| &file[s.file_offset as usize..][..s.file_size.min(s.virtual_size) as usize];
    for section in &info.sections {
        let from = data(section);
        // SAFETY: the section lies in the program.
        unsafe { std::ptr::copy_nonoverlapping(from.as_ptr(), (base + section.rva as usize) as *mut u8, from.len()) };
    }
    // The program's own addresses, for where it lies now.
    let blocks = data(info.sections.iter().find(|s| s.name.starts_with(".reloc")).expect("it can be moved"));
    let u32_at = |at: usize| u32::from_le_bytes(blocks[at..at + 4].try_into().unwrap()) as usize;
    let mut at = 0;
    while at + 8 <= blocks.len() && u32_at(at + 4) >= 8 {
        let (page, bytes) = (u32_at(at), u32_at(at + 4));
        for entry in blocks[at + 8..at + bytes].chunks_exact(2).map(|e| u16::from_le_bytes([e[0], e[1]])) {
            if entry >> 12 == 10 {
                let place = (base + page + usize::from(entry & 0xfff)) as *mut u64;
                // SAFETY: the table names places in the program.
                unsafe { place.write_unaligned(place.read_unaligned() - PREFERRED + base as u64) };
            }
        }
        at += bytes;
    }
    base
}

/// Every change of the picture in one copy, behind two guards against crashes, in the order a run puts
/// them in: each finds the title's bytes, and none has written over another's.
#[test]
#[ignore = "requires WOOL_TITLE_OPT_TEST_IMAGE pointing at the retail image"]
fn the_changes_of_the_picture_fit_the_title_and_each_other() {
    let base = lay_out();
    let read = |rva: usize| {
        // SAFETY: inside the copy.
        unsafe { ((base + rva) as *const u64).read_unaligned() }
    };
    // The two guards'.
    // The selector's calls and entry, the group's, the two it hands on to, the batch and the masks;
    // the tree's five calls and slot; the fade's, the textures' and the trees' stand-in's places.
    let places = [
        0x04be_bb60, 0x0314_bc94,
        0x0005_1c8c, 0x000b_0760, 0x0008_fe30, 0x0005_1cbb, 0x0509_3f8c, 0x0006_e14f, 0x035a_3ff4, 0x04e5_8060,
        0x0529_0a8d, 0x00a5_de36, 0x023d_0d35, 0x04e6_9e11, 0x04f1_3cec, 0x0620_8230,
        0x03e5_7175, 0x0262_865b, 0x00b1_8f96, 0x00b1_8f8a, 0x035a_40d8,
    ];
    let title = places.map(read);
    // SAFETY: the program of this build, of which nothing runs.
    unsafe {
        wool_hle::vehicleguard::install(BUILD, base);
        wool_hle::vehicle_lod_distances::install(BUILD, base);
    }
    // SAFETY: as above.
    assert!(unsafe { crate::tree_quality::install(BUILD, base) }.unwrap());
    crate::tree_fade::install(BUILD, base);
    crate::fade_in::install(BUILD, base).unwrap();
    crate::texture_distance::install(BUILD, base).unwrap();
    crate::gradient::install(BUILD, base).unwrap();
    crate::tree_change::install(BUILD, base).unwrap();
    let ours = places.map(read);
    for ((rva, title), ours) in places.iter().zip(title).zip(ours) {
        assert_ne!(title, ours, "title+{rva:#x} is as it was");
    }
    // A second time none finds the title's bytes, and none writes.
    // SAFETY: as above.
    unsafe {
        wool_hle::vehicleguard::install(BUILD, base);
        wool_hle::vehicle_lod_distances::install(BUILD, base);
    }
    crate::fade_in::install(BUILD, base).unwrap();
    crate::texture_distance::install(BUILD, base).unwrap();
    crate::gradient::install(BUILD, base).unwrap();
    crate::tree_change::install(BUILD, base).unwrap();
    assert_eq!(places.map(read), ours);
}
