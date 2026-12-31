//! The blur of a face's decorations (issue #3259): the two programs take no more pairs of an offset
//! and a weight than their view holds, whatever count the title gives
//! (`by_hash::BOUNDED_SCALAR_READS`).
//!
//! The tests marked ignored read the title's own two programs from a `created-shaders.bin` that
//! `WOOL_STORED_SHADERS` names: none of the title's data is kept here.

use wool_shader::emit::{self, HostShader};

/// The programs whose scalar reads at an offset the code computes keep their view's end, as the
/// crate reads the list (`by_hash::BOUNDED_SCALAR_READS`).
const BOUNDED: &[u64] = include!("../src/emit/by_hash/bounded_scalar_reads.rs");

/// The two programs: horizontal, then vertical.
const BLURS: [u64; 2] = [0xfd67_a8f1_ed9d_bd52, 0x99c7_7b68_6a2d_332c];

#[test]
fn the_list_names_the_two_blurs_and_no_other() {
    assert_eq!(BOUNDED, BLURS);
}

/// What the host tells the translator of its view heap in these tests: nine slots, the title's
/// null slot at 5, the heap view behind it, the last slot null.
const TITLE_NULL: u32 = 5;
const LAST: u32 = 8;

fn as_the_host() {
    emit::set_host_max_wave(32);
    emit::set_view_title_limit(TITLE_NULL);
    emit::set_view_heap_limit(LAST);
}

/// The containers of the store `WOOL_STORED_SHADERS` names, each with its hash.
fn stored() -> Vec<(u64, Vec<u8>)> {
    let path = std::env::var_os("WOOL_STORED_SHADERS").expect("WOOL_STORED_SHADERS: a created-shaders.bin");
    let data = std::fs::read(&path).unwrap();
    let mut rest = &data[8..];
    let mut all = Vec::new();
    while let Some((len, tail)) = rest.split_first_chunk::<4>() {
        let Some((container, tail)) = tail.split_at_checked(u32::from_le_bytes(*len) as usize) else { break };
        let hash = u64::from_be_bytes(blake3::hash(container).as_bytes()[..8].try_into().unwrap());
        all.push((hash, container.to_vec()));
        rest = tail;
    }
    all
}

fn code_of(container: &[u8]) -> Option<Vec<u8>> {
    let c = wool_shader::Container::parse(container).ok()?;
    let part = c.part(wool_shader::FourCC::DXIL)?;
    Some(wool_shader::native_programs(part.data).ok()?.first()?.code.clone())
}

/// `container` with `edit` done on its unpacked native programs (the layout is in `native.rs`): the
/// stream is packed again without compression behind the rest of its part.
fn edited(container: &[u8], edit: impl FnOnce(&mut Vec<u8>)) -> Vec<u8> {
    let u32_at = |b: &[u8], at: usize| u32::from_le_bytes(b[at..at + 4].try_into().unwrap());
    let u64_at = |b: &[u8], at: usize| u64::from_le_bytes(b[at..at + 8].try_into().unwrap()) as usize;
    let count = u32_at(container, 28) as usize;
    let mut out = container[..32 + 4 * count].to_vec();
    let mut edit = Some(edit);
    for i in 0..count {
        let at = u32_at(container, 32 + 4 * i) as usize;
        let mut part = container[at + 8..at + 8 + u32_at(container, at + 4) as usize].to_vec();
        if &container[at..at + 4] == b"DXIL" {
            // +0x18 "XDAT", a count, then kind, offset and size of each entry from +0x24
            let entry = (0..u32_at(&part, 0x1C) as usize).map(|k| 0x24 + 12 * k).find(|&e| u32_at(&part, e) == 0x0D);
            let entry = entry.expect("a native program");
            let blob = u32_at(&part, entry + 4) as usize;
            let (packed, unpacked) = (u64_at(&part, blob + 8), u64_at(&part, blob + 16));
            let mut data = vec![0; unpacked];
            zlib_rs::Inflate::new(true, 15)
                .decompress(&part[blob + 24..blob + 24 + packed], &mut data, zlib_rs::InflateFlush::Finish)
                .unwrap();
            edit.take().unwrap()(&mut data);
            assert_eq!(data.len(), unpacked);
            let mut stream = vec![0x78, 0x01];
            let blocks = data.chunks(0xFFFF);
            let last = blocks.len() - 1;
            for (n, block) in blocks.enumerate() {
                let len = block.len() as u16;
                stream.push(u8::from(n == last));
                stream.extend(len.to_le_bytes());
                stream.extend((!len).to_le_bytes());
                stream.extend(block);
            }
            let (a, b) = data.iter().fold((1u32, 0u32), |(a, b), &x| {
                let a = (a + u32::from(x)) % 65521;
                (a, (b + a) % 65521)
            });
            stream.extend((b << 16 | a).to_be_bytes());
            part.resize(part.len().next_multiple_of(8), 0);
            let start = part.len();
            part.extend(b"XBCH");
            part.extend(3u32.to_le_bytes());
            part.extend((stream.len() as u64).to_le_bytes());
            part.extend((unpacked as u64).to_le_bytes());
            part.extend(stream);
            part.resize(part.len().next_multiple_of(4), 0);
            let size = part.len() - start;
            part[entry + 4..entry + 8].copy_from_slice(&(start as u32).to_le_bytes());
            part[entry + 8..entry + 12].copy_from_slice(&(size as u32).to_le_bytes());
        }
        let place = out.len() as u32;
        out[32 + 4 * i..36 + 4 * i].copy_from_slice(&place.to_le_bytes());
        out.extend(&container[at..at + 4]);
        out.extend((part.len() as u32).to_le_bytes());
        out.extend(part);
    }
    let size = out.len() as u32;
    out[24..28].copy_from_slice(&size.to_le_bytes());
    out
}

/// The title's program as it was translated before the entry: its padding `s_nop 0` at 0x148 made
/// `s_nop 1`, so that the code has another key and nothing else is different.
fn without_the_entry(container: &[u8]) -> Vec<u8> {
    let code = code_of(container).unwrap();
    let out = edited(container, |data| {
        let at = data.windows(code.len()).position(|w| w == code).unwrap() + 0x148;
        assert_eq!(data[at..at + 4], 0xBF80_0000u32.to_le_bytes());
        data[at] = 1;
    });
    let now = code_of(&out).unwrap();
    assert_eq!((now.len(), now[0x148]), (code.len(), 1));
    assert_ne!(emit::code_key(&now), emit::code_key(&code));
    out
}

/// Both programs are among the title's, and what the list is for is all that differs in them: the
/// pairs' view is taken as a slot of the heap, where the host puts a view with the title's end, and
/// no longer as a table of its own. The texture and the constants are bound as before.
#[test]
#[ignore = "reads the title's stored programs (WOOL_STORED_SHADERS)"]
fn only_the_pairs_view_is_bound_another_way() {
    as_the_host();
    let all = stored();
    for hash in BLURS {
        let container = &all.iter().find(|p| p.0 == hash).unwrap_or_else(|| panic!("{hash:016x} is not stored")).1;
        let new = emit::translate(container).unwrap();
        let old = emit::translate(&without_the_entry(container)).unwrap();
        assert_ne!(new.dxil, old.dxil, "{hash:016x}");
        assert_eq!((&old.slot_views[..], &old.root_srvs[..]), (&[][..], &[][..]), "{hash:016x}");
        assert_eq!((&new.slot_views[..], &new.root_srvs[..]), (&[(0, 0)][..], &[emit::SLOT_TABLES][..]), "{hash:016x}");
        // The pairs (entry 0, a raw buffer: 11), then the texture (entry 1, 2D: 2).
        assert_eq!(old.promoted_table_srvs, [(0, 0, 0, 11), (1, 0, 1, 2)], "{hash:016x}");
        assert_eq!(new.promoted_table_srvs, [(0, 0, 1, 2)], "{hash:016x}");
        let same = HostShader {
            dxil: old.dxil.clone(),
            slot_views: old.slot_views.clone(),
            root_srvs: old.root_srvs.clone(),
            user_data: old.user_data.clone(),
            promoted_table_srvs: old.promoted_table_srvs.clone(),
            raw_uav_shift_base: old.raw_uav_shift_base,
            packed_shifts: old.packed_shifts,
            ..new.clone()
        };
        assert_eq!(same, old, "{hash:016x}");
    }
}

#[cfg(feature = "host")]
#[path = "blur_pairs/draw.rs"]
mod draw;
