//! An `.ico` as a compiled resource file (`.res`, an icon group and its
//! images) that MSVC's linker takes as an input. No resource compiler is
//! needed. Used by the build scripts of the launcher and of `wool.exe`.

use std::path::PathBuf;

/// Resource types, and the icon group's id (the first group is the
/// executable's icon).
const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;
const GROUP_ID: u16 = 1;

/// Puts the icon at `ico` into the programs of the package being built, as
/// their first icon group. Does nothing for a linker other than MSVC's.
pub fn embed(ico: &str) {
    println!("cargo:rerun-if-changed={ico}");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    let bytes = std::fs::read(ico).unwrap_or_else(|e| panic!("{ico}: {e}"));
    let res = res_of(&bytes).unwrap_or_else(|| panic!("{ico} is not an icon file"));
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR")).join("icon.res");
    std::fs::write(&out, res).expect("the resource file written");
    println!("cargo:rustc-link-arg-bins={}", out.display());
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// One resource: its header (type and name by number) and its data, padded
/// to four bytes.
fn resource(out: &mut Vec<u8>, kind: u16, id: u16, flags: u16, data: &[u8]) {
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(32u32.to_le_bytes());
    out.extend([0xFF, 0xFF]);
    out.extend(kind.to_le_bytes());
    out.extend([0xFF, 0xFF]);
    out.extend(id.to_le_bytes());
    out.extend(0u32.to_le_bytes()); // data version
    out.extend(flags.to_le_bytes());
    out.extend(0u16.to_le_bytes()); // language: neutral
    out.extend(0u32.to_le_bytes()); // version
    out.extend(0u32.to_le_bytes()); // characteristics
    out.extend(data);
    while !out.len().is_multiple_of(4) {
        out.push(0);
    }
}

/// The `.res` of an `.ico`: each image an icon resource, and a group naming
/// them all.
fn res_of(ico: &[u8]) -> Option<Vec<u8>> {
    if u16_at(ico, 0)? != 0 || u16_at(ico, 2)? != 1 {
        return None;
    }
    let count = u16_at(ico, 4)?;
    // A `.res` starts with an empty resource.
    let mut out = Vec::new();
    resource(&mut out, 0, 0, 0, &[]);
    let mut group = Vec::new();
    group.extend(0u16.to_le_bytes());
    group.extend(1u16.to_le_bytes());
    group.extend(count.to_le_bytes());
    for i in 0..count {
        let at = 6 + usize::from(i) * 16;
        let entry = ico.get(at..at + 16)?;
        let size = u32_at(ico, at + 8)? as usize;
        let offset = u32_at(ico, at + 12)? as usize;
        let image = ico.get(offset..offset + size)?;
        let id = i + 1;
        resource(&mut out, RT_ICON, id, 0x1010, image);
        // The group's entry: the file's entry with the image's id in place of its offset.
        group.extend(&entry[..12]);
        group.extend(id.to_le_bytes());
    }
    resource(&mut out, RT_GROUP_ICON, GROUP_ID, 0x1030, &group);
    Some(out)
}
