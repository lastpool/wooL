//! Power cables keep their own width, near and far (`WOOL_CABLES`).
//!
//! A cable is a strip of triangles along the wire. The title's mesh programs make a thin one up to
//! half a pixel wider than it is (`w += 0.5 * saturate(w)`, for this frame and for the last one),
//! and its pixel programs take pixels back out of it by a noise that changes with every frame,
//! against its coverage. The console's own smoothing over time makes a line of that again; an
//! upscaler gets loose pixels for a wire and makes a frayed, crawling rope of them. Here a cable
//! keeps its own width, and its coverage counts twice: from a half on no pixel goes, and what is
//! thinner still, far away, fades as the title has it. The programs of mirrors, of the forward
//! pass (which blends by the coverage) and of the shadows stay as they are.
//!
//! After PengVIn c9d6c639 (crates/pengvin-gpu/src/d3d12x/cables.rs), GPL-3.0-or-later; the words
//! as in engine v1.0.0 (GPL-3.0-or-later), which has them among its translator's rules by hash.
//!
//! Here they are put into the program before the translator sees it ([`drawn`]). A switch among
//! the translator's own rules would be part of its sources, and so of the name of every
//! translation on disk: all of them would be made again. This way the four programs have
//! translations and pipelines of their own, and `WOOL_CABLES=0` finds the earlier ones.

use std::borrow::Cow;
use std::sync::OnceLock;

use wool_shader::{Container, FourCC};

/// A word of a program's code: its place in the unpacked native data, the title's and ours.
type Word = (usize, u32, u32);

/// One of the programs: the first eight bytes of its container's BLAKE3 (the name it is logged
/// by), the container's length, and the words.
struct Cable {
    hash: u64,
    len: usize,
    words: &'static [Word],
}

/// `s_waitcnt lgkmcnt(0)`, which does nothing where it stands in the two pixel programs: right
/// behind the instruction that interpolates the coverage.
const WAIT: u32 = 0xbf8c_c07f;
/// `v_add_f32 v7, v7, v7`: the coverage counts twice.
const TWICE: u32 = 0x060e_0f07;

/// Every program of the title's that draws a cable into the scene's own pass.
const CABLES: [Cable; 4] = [
    // PS_Cable_Deferred, its code at 3,848, and the one of tessellated cables.
    Cable { hash: 0xd42a_2d8a_9d2c_954a, len: 5352, words: &[(3848 + 0x50, WAIT, TWICE)] },
    Cable { hash: 0xff25_dd14_b2e3_c94b, len: 5352, words: &[(3848 + 0x50, WAIT, TWICE)] },
    // MSNC_VS_Cable, its code at 1,392: the width takes 0 times its own half, not 0.5
    // (`v_fmac_f32`), in this frame (v31) and in the last (v18).
    Cable {
        hash: 0x38ad_582f_523f_d7cf,
        len: 5364,
        words: &[(1392 + 0x538, 0x563e_2cf0, 0x563e_2c80), (1392 + 0x724, 0x5624_3ef0, 0x5624_3e80)],
    },
    // MSTS_VS_PNTri, the tessellated one, its code at 336: v32 and v52.
    Cable {
        hash: 0x124a_1580_cd80_cde1,
        len: 5696,
        words: &[(336 + 0x530, 0x5640_26f0, 0x5640_2680), (336 + 0x768, 0x5668_34f0, 0x5668_3480)],
    },
];

/// Whether `WOOL_CABLES` leaves the cables as they should be drawn: on unless it says otherwise.
fn asked(value: Option<&str>) -> bool {
    !value.is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no"))
}

fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = asked(std::env::var("WOOL_CABLES").ok().as_deref());
        if on {
            tracing::info!("power cables: they keep their own width and most of their pixels (WOOL_CABLES=0 for the title's)");
        } else {
            tracing::info!("power cables: as the title draws them (WOOL_CABLES=0)");
        }
        on
    })
}

/// The container to translate for `container`, one the title passed: itself but for the four
/// programs that draw cables. A program whose words are others than expected stays as it is, all
/// of it, with a warning.
pub(crate) fn drawn(container: &[u8]) -> Cow<'_, [u8]> {
    // The lengths first: no other program is hashed for this.
    if !CABLES.iter().any(|c| c.len == container.len()) || !on() {
        return Cow::Borrowed(container);
    }
    let hash = u64::from_be_bytes(*blake3::hash(container).as_bytes().first_chunk().expect("32 bytes"));
    let Some(cable) = CABLES.iter().find(|c| c.hash == hash && c.len == container.len()) else {
        return Cow::Borrowed(container);
    };
    match with_words(container, cable.words) {
        Ok(ours) => Cow::Owned(ours),
        Err(why) => {
            tracing::warn!("power cables: program {hash:016x} stays as the title has it: {why}");
            Cow::Borrowed(container)
        }
    }
}

/// Where the `DXIL` part's data lists what it holds: a tag, a count, a word, then kind, offset and
/// size of each entry (`wool_shader::native`).
const LISTED: usize = 24;
const LIST_TAG: &[u8; 4] = b"XDAT";
/// The header of an entry's packed data: a tag, a version, then the packed and the unpacked size.
const PACKED_TAG: &[u8; 4] = b"XBCH";
const PACKED_HEADER: usize = 24;
/// More than any of the programs unpacks to.
const MOST: usize = 1 << 20;

fn u32_at(bytes: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(*bytes.get(at..)?.first_chunk()?) as usize)
}

fn put(bytes: &mut [u8], at: usize, value: usize) -> Option<()> {
    *bytes.get_mut(at..)?.first_chunk_mut()? = u32::try_from(value).ok()?.to_le_bytes();
    Some(())
}

/// `container` with `words` in the one packed entry that has all of them. The entry is packed
/// again behind everything else in its part, so nothing in the part moves, and the parts behind
/// that one move by as much as it grew.
fn with_words(container: &[u8], words: &[Word]) -> Result<Vec<u8>, String> {
    let c = Container::parse(container).map_err(|e| e.to_string())?;
    if c.size != container.len() {
        return Err("bytes behind the container".to_owned());
    }
    let part = c.part(FourCC::DXIL).ok_or("no DXIL part")?;
    if part.data.get(LISTED..LISTED + 4) != Some(LIST_TAG) {
        return Err("a program without native code".to_owned());
    }
    let count = u32_at(part.data, LISTED + 4).filter(|&n| n <= 16).ok_or("a list cut short")?;
    let mut found = None;
    for entry in (0..count).map(|i| LISTED + 12 + 12 * i + 4) {
        let Some(mut native) = unpacked(part.data, entry) else { continue };
        if !words.iter().all(|&(at, title, _)| u32_at(&native, at) == Some(title as usize)) {
            continue;
        }
        for &(at, _, ours) in words {
            put(&mut native, at, ours as usize).ok_or("a word out of bounds")?;
        }
        if found.replace((entry, native)).is_some() {
            return Err("the words are there twice".to_owned());
        }
    }
    let (entry, native) = found.ok_or("the words are not the title's")?;

    let mut packed = vec![0u8; zlib_rs::compress_bound(native.len())];
    let (stream, code) = zlib_rs::compress_slice(&mut packed, &native, zlib_rs::DeflateConfig::new(6));
    if code != zlib_rs::ReturnCode::Ok {
        return Err(format!("not packed: {code:?}"));
    }
    let was = u32_at(part.data, entry).ok_or("a list cut short")?;
    let mut blob = part.data[was..was + 8].to_vec();
    blob.extend((stream.len() as u64).to_le_bytes());
    blob.extend((native.len() as u64).to_le_bytes());
    blob.extend_from_slice(stream);
    blob.resize(blob.len().next_multiple_of(4), 0);

    let start = part.offset + 8;
    let (end, size) = (start + part.data.len(), part.data.len());
    if size % 4 != 0 {
        return Err("a part of an odd size".to_owned());
    }
    let mut out = container[..end].to_vec();
    out.extend_from_slice(&blob);
    out.extend_from_slice(&container[end..]);
    let patched = (|| {
        put(&mut out, start + entry, size)?;
        put(&mut out, start + entry + 4, blob.len())?;
        put(&mut out, part.offset + 4, size + blob.len())?;
        for (i, other) in c.parts.iter().enumerate() {
            if other.offset > part.offset {
                put(&mut out, 0x20 + 4 * i, other.offset + blob.len())?;
            }
        }
        let total = out.len();
        put(&mut out, 0x18, total)
    })();
    patched.ok_or("a header cut short")?;
    // What the translator will read, before it does.
    let whole = Container::parse(&out).map_err(|e| e.to_string())?;
    let again = whole.part(FourCC::DXIL).and_then(|p| unpacked(p.data, entry));
    if whole.size != out.len() || again.as_deref() != Some(&native[..]) {
        return Err("it does not read back".to_owned());
    }
    Ok(out)
}

/// The entry of `part`'s list whose offset and size stand at `entry`, unpacked; `None` for one
/// that is not packed or does not unpack to what it says.
fn unpacked(part: &[u8], entry: usize) -> Option<Vec<u8>> {
    let (at, size) = (u32_at(part, entry)?, u32_at(part, entry + 4)?);
    let blob = part.get(at..at.checked_add(size)?)?;
    if blob.get(..4)? != PACKED_TAG {
        return None;
    }
    let long = |at: usize| Some(u64::from_le_bytes(*blob.get(at..)?.first_chunk()?) as usize);
    let (packed, whole) = (long(8)?, long(16)?);
    if whole == 0 || whole > MOST {
        return None;
    }
    let stream = blob.get(PACKED_HEADER..PACKED_HEADER.checked_add(packed)?)?;
    let mut out = vec![0u8; whole];
    let (read, code) = zlib_rs::decompress_slice(&mut out, stream, zlib_rs::InflateConfig::default());
    (code == zlib_rs::ReturnCode::Ok && read.len() == whole).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One word each for the pixel programs, two for the mesh programs, and nothing else.
    #[test]
    fn a_cable_keeps_its_width_and_its_coverage_counts_twice() {
        for cable in &CABLES {
            for &(at, title, ours) in cable.words {
                assert_eq!(at % 4, 0);
                if title == WAIT {
                    // `v_add_f32` of one register (the coverage) to itself.
                    let register = ours >> 17 & 0xff;
                    assert_eq!((ours >> 25, ours & 0x1ff, ours >> 9 & 0xff), (3, 0x100 | register, register));
                } else {
                    // `v_fmac_f32`: 0 in the place of 0.5; what it adds to stays as it is.
                    assert_eq!((title >> 9, title & 0x1ff, ours & 0x1ff), (ours >> 9, 0xf0, 0x80));
                }
            }
        }
        assert_eq!(CABLES.each_ref().map(|c| c.words.len()), [1, 1, 2, 2]);
    }

    #[test]
    fn on_unless_it_says_otherwise() {
        assert!(asked(None) && asked(Some("")) && asked(Some("1")) && asked(Some("on")));
        for off in ["0", " OFF ", "false", "No"] {
            assert!(!asked(Some(off)), "{off}");
        }
    }

    fn packed(native: &[u8]) -> Vec<u8> {
        let mut room = vec![0u8; zlib_rs::compress_bound(native.len())];
        let (stream, _) = zlib_rs::compress_slice(&mut room, native, zlib_rs::DeflateConfig::new(9));
        let mut blob = PACKED_TAG.to_vec();
        blob.extend(1u32.to_le_bytes());
        blob.extend((stream.len() as u64).to_le_bytes());
        blob.extend((native.len() as u64).to_le_bytes());
        blob.extend_from_slice(stream);
        blob
    }

    /// A container of three parts, the middle one with two packed entries.
    fn container(first: &[u8], second: &[u8]) -> Vec<u8> {
        let mut dxil = vec![0u8; LISTED];
        dxil.extend(LIST_TAG);
        dxil.extend(2u32.to_le_bytes());
        dxil.extend(0u32.to_le_bytes());
        let blobs = [packed(first), packed(second)];
        let mut at = dxil.len() + 24;
        for blob in &blobs {
            for word in [7, at, blob.len()] {
                dxil.extend((word as u32).to_le_bytes());
            }
            at += blob.len();
        }
        dxil.extend(blobs.concat());
        dxil.resize(dxil.len().next_multiple_of(4), 0);
        let parts: [(&[u8; 4], &[u8]); 3] = [(b"SFI0", &[1; 8]), (b"DXIL", &dxil), (b"PRIV", &[2; 12])];
        let mut out = b"DXBC".to_vec();
        out.extend([3; 16]);
        out.extend(1u32.to_le_bytes());
        let size = 0x20 + 12 + parts.iter().map(|(_, d)| 8 + d.len()).sum::<usize>();
        out.extend((size as u32).to_le_bytes());
        out.extend(3u32.to_le_bytes());
        let mut at = 0x2c;
        for (_, data) in parts {
            out.extend((at as u32).to_le_bytes());
            at += 8 + data.len();
        }
        for (tag, data) in parts {
            out.extend(tag);
            out.extend((data.len() as u32).to_le_bytes());
            out.extend(data);
        }
        assert_eq!(out.len(), size);
        out
    }

    fn native(words: &[(usize, u32)]) -> Vec<u8> {
        let mut bytes: Vec<u8> = (0..4096u32).flat_map(|n| (n.wrapping_mul(0x9e37_79b9)).to_le_bytes()).collect();
        for &(at, word) in words {
            bytes[at..at + 4].copy_from_slice(&word.to_le_bytes());
        }
        bytes
    }

    #[test]
    fn only_the_words_change_and_the_other_parts_keep_theirs() {
        const WORDS: [Word; 2] = [(0x40, 0x1111_1111, 0xaaaa_aaaa), (0x204, 0x2222_2222, 0xbbbb_bbbb)];
        let title = [(0x40, 0x1111_1111), (0x204, 0x2222_2222)];
        let whole = container(&native(&[]), &native(&title));
        let ours = with_words(&whole, &WORDS).unwrap();
        let (a, b) = (Container::parse(&whole).unwrap(), Container::parse(&ours).unwrap());
        assert_eq!((b.size, b.digest, b.version, b.parts.len()), (ours.len(), a.digest, a.version, 3));
        for (part, other) in a.parts.iter().zip(&b.parts) {
            assert_eq!(part.fourcc, other.fourcc);
            if part.fourcc != FourCC::DXIL {
                assert_eq!(part.data, other.data);
            }
        }
        let entry = |c: &Container, i: usize| unpacked(c.part(FourCC::DXIL).unwrap().data, LISTED + 12 + 12 * i + 4);
        assert_eq!(entry(&b, 0), entry(&a, 0));
        assert_eq!(entry(&a, 1), Some(native(&title)));
        assert_eq!(entry(&b, 1), Some(native(&[(0x40, 0xaaaa_aaaa), (0x204, 0xbbbb_bbbb)])));
        // Done once: ours are not the title's any more.
        assert!(with_words(&ours, &WORDS).is_err());
    }

    #[test]
    fn a_program_with_other_words_is_left_alone() {
        const WORDS: [Word; 2] = [(0x40, 0x1111_1111, 0), (0x204, 0x2222_2222, 0)];
        // One of the two alone, both in two entries, a place past the end.
        let one = container(&native(&[]), &native(&[(0x40, 0x1111_1111)]));
        assert!(with_words(&one, &WORDS).is_err());
        let both = native(&[(0x40, 0x1111_1111), (0x204, 0x2222_2222)]);
        assert!(with_words(&container(&both, &both), &WORDS).is_err());
        assert!(with_words(&one, &[(1 << 16, 0, 0)]).is_err());
        assert!(with_words(b"DXBC", &WORDS).is_err());
        assert!(matches!(drawn(&one), Cow::Borrowed(_)));
    }

    /// `WOOL_TEST_CABLE_CONTAINERS`: a folder with the four programs' containers, `<hash>.cdxil`.
    #[test]
    #[ignore = "needs the title's four programs"]
    fn the_titles_own_programs_take_the_words_and_still_translate() {
        let dir = std::path::PathBuf::from(std::env::var_os("WOOL_TEST_CABLE_CONTAINERS").expect("their folder"));
        for cable in &CABLES {
            let title = std::fs::read(dir.join(format!("{:016x}.cdxil", cable.hash))).unwrap();
            let ours = drawn(&title);
            assert!(matches!(ours, Cow::Owned(_)), "{:016x}", cable.hash);
            let code = |c: &[u8]| {
                let c = Container::parse(c).unwrap();
                let programs = wool_shader::native_programs(c.part(FourCC::DXIL).unwrap().data).unwrap();
                programs.iter().map(|p| p.code.clone()).collect::<Vec<_>>()
            };
            let (was, is) = (code(&title), code(&ours));
            assert_eq!(was.iter().map(Vec::len).collect::<Vec<_>>(), is.iter().map(Vec::len).collect::<Vec<_>>());
            let differ = was.concat().chunks_exact(4).zip(is.concat().chunks_exact(4)).filter(|(a, b)| a != b).count();
            assert_eq!(differ, cable.words.len(), "{:016x}", cable.hash);
            let (was, is) = (wool_shader::emit::translate(&title).unwrap(), wool_shader::emit::translate(&ours).unwrap());
            assert_ne!(was.dxil, is.dxil, "{:016x}", cable.hash);
            // The same bindings: nothing around the program changes.
            let around = |mut s: wool_shader::emit::HostShader| {
                s.dxil.clear();
                s
            };
            assert_eq!(around(was), around(is), "{:016x}", cable.hash);
        }
    }
}
