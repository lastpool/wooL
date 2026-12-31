// The entries of `by_hash::RR_RAW`, the programs of the raw reflections, and the sites their
// edits go to. This text is in the key of these programs' own translations ([`feed_rr_raw`])
// and in no other's: an edit here makes these five again, and nothing else.

use super::Feed;

pub(in crate::emit) const OPAQUE: u64 = 0xfd83_93c7_f4e0_e3da;
pub(in crate::emit) const WATER: u64 = 0x0494_59e0_c78e_0d50;
pub(in crate::emit) const WATER_SSR: u64 = 0x1127_6d0c_8bbe_180a;
pub(in crate::emit) const CULL: u64 = 0x03e3_e267_83a5_799b;
pub(in crate::emit) const MATERIAL: u64 = 0xf0c9_1b4d_2578_f5bf;
pub const RR_RAW: [u64; 5] = [OPAQUE, WATER, WATER_SSR, CULL, MATERIAL];
pub(super) const RR_RAW_TAG: u64 = 0x5252_5f52_4157_0001;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct RrRaw {
    pub keep: u16,
}

impl Default for RrRaw {
    fn default() -> Self {
        Self { keep: 0x444 }
    }
}

pub fn rr_raw(hash: u64) -> bool {
    RR_RAW.contains(&hash)
}

thread_local! {
    static RR_RAW_SCOPE: std::cell::Cell<Option<RrRaw>> = const { std::cell::Cell::new(None) };
}

pub(in crate::emit) fn with_rr_raw<R>(raw: RrRaw, f: impl FnOnce() -> R) -> R {
    crate::with_translation_setting(&RR_RAW_SCOPE, Some(raw), f)
}

pub(in crate::emit) fn scoped_rr_raw(hash: u64) -> Option<RrRaw> {
    RR_RAW_SCOPE
        .get()
        .filter(|_| rr_raw(hash))
        .map(|raw| RrRaw {
            keep: if hash == CULL { raw.keep & 0xfff } else { 0 },
        })
}

pub(super) fn feed_rr_raw(hash: u64, f: &mut Feed) -> bool {
    let Some(raw) = scoped_rr_raw(hash) else {
        return false;
    };
    f.u64(RR_RAW_TAG);
    feed_text(include_str!("rr_raw.rs"), f);
    if hash == CULL {
        f.u32(u32::from(raw.keep));
    }
    true
}

/// (However the file's lines end, which a checkout may change.)
fn feed_text(text: &str, f: &mut Feed) {
    f.0.update(blake3::hash(text.replace('\r', "").as_bytes()).as_bytes());
}

pub(in crate::emit) const DITHER: [usize; 8] = [
    0x334c, 0x3408, 0x34b8, 0x3730, 0x37dc, 0x3a68, 0x3b14, 0x3bc4,
];

#[derive(Clone, Copy)]
pub(in crate::emit) struct Prepass {
    pub frame: (usize, u8),
    pub constants: usize,
    pub table: usize,
    pub cvt: [usize; 2],
}

pub(in crate::emit) fn prepass(hash: u64) -> Option<Prepass> {
    Some(match hash {
        OPAQUE => Prepass {
            frame: (0x19dc, 56),
            constants: 0x1960,
            table: 0x1aac,
            cvt: [0x1abc, 0x1ab8],
        },
        WATER => Prepass {
            frame: (0x654, 4),
            constants: 0x5c8,
            table: 0x6dc,
            cvt: [0x6e8, 0x6ec],
        },
        WATER_SSR => Prepass {
            frame: (0x7b0, 26),
            constants: 0x74c,
            table: 0x80c,
            cvt: [0x818, 0x81c],
        },
        _ => return None,
    })
}

#[cfg(test)]
mod key_tests {
    use super::*;

    /// An edit of this file must not leave the translations made before it.
    #[test]
    fn the_text_of_this_file_is_in_the_key_of_its_own_programs_alone() {
        let key = |text: &str| {
            let mut f = Feed(blake3::Hasher::new());
            f.u64(RR_RAW_TAG);
            feed_text(text, &mut f);
            *f.0.finalize().as_bytes()
        };
        let own = include_str!("rr_raw.rs");
        let fed = |hash| {
            let mut f = Feed(blake3::Hasher::new());
            feed_rr_raw(hash, &mut f).then(|| *f.0.finalize().as_bytes())
        };
        assert_eq!(with_rr_raw(RrRaw::default(), || fed(OPAQUE)), Some(key(own)));
        assert_eq!(with_rr_raw(RrRaw::default(), || fed(OPAQUE + 1)), None);
        assert_eq!(fed(OPAQUE), None);
        assert_ne!(key(own), key(&own.replacen("444", "445", 1)));
        assert_eq!(key("a\r\nb\r\n"), key("a\nb\n"));
    }
}
