//! The byte of the shadow mask atlas (issue #2806): the seven replacements and the two translated
//! programs that store or read it hold one layout, `round(63 sqrt(v)) << 2 | min(class, 3)`, the
//! tiled lighting reads the visibility out of it, and the list reservations beside it take one lane
//! mask (#3958).
//!
//! Here, not in `src/emit/by_hash.rs`: that file is among the translator's sources
//! (`wool_shader::sources`), and a test added to it would change the key of every kept
//! translation. The data file read here is not.

use std::collections::HashMap;
use std::path::Path;

use wool_shader::gfx10;

/// An entry of `by_hash::CODE` (the crate's own type), as its data file names it.
#[allow(dead_code)]
struct Code {
    len: usize,
    fnv: u64,
    from: usize,
    to: usize,
    words: &'static [u32],
    every_host: bool,
}

/// Another entry's words, which the data file names.
const DEFRAG_SCAN: &[u32] = &[];
const CODE: &[Code] = include!("../src/emit/by_hash/code.rs");

/// The length and key of the console code of the two translated writers.
const SCREEN_SPACE_FULL: (usize, u64) = (29632, 0x40c3_10aa_bce1_82f4); // eb9a057a81d18c42
const SCREEN_SPACE_CHECKERBOARD: (usize, u64) = (32896, 0x342a_9848_c7dc_1377); // e6ac855a4cddb16d

/// The replacements that hold the byte: how often each stores it, reads it, and takes a list's
/// mask from before the branch.
const REPLACEMENTS: [(&str, usize, usize, usize); 7] = [
    ("96ccb14ef981fd85", 4, 8, 2),
    ("0e64f14fae060d04", 4, 4, 2),
    ("002e93a6cc2aa355", 2, 2, 2),
    ("07c93bfb77fecebb", 1, 1, 0),
    ("dbdbf36298727135", 2, 2, 2),
    ("b1eb5db361c10621", 2, 9, 0),
    ("c07823591d4c66c0", 2, 9, 0),
];

/// The replacement's code, its comments left out.
fn replacement(hash: &str) -> Vec<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../shaders/replace/{hash}.compute.hlsl"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    text.lines().map(|l| l.split("//").next().unwrap_or("").trim().to_owned()).filter(|l| !l.is_empty()).collect()
}

fn count(code: &[String], has: impl Fn(&str) -> bool) -> usize {
    code.iter().filter(|l| has(l)).count()
}

/// The layout, as every store of it makes it.
fn packed(v: f32, class: u32) -> u8 {
    let value = (63.0f32.mul_add(v.sqrt(), 0.5)) as u32;
    u8::try_from(value << 2 | class.min(3)).expect("the byte holds the value and the class")
}

/// What a read of it gives back: the visibility and the class.
fn unpacked(byte: u8) -> (f32, u32) {
    let root = f32::from(byte >> 2) / 63.0;
    (root * root, u32::from(byte & 3))
}

/// What the tiled lighting takes the byte for (1cd9bc634417a981, 0x2aac-0x2ab0).
fn lit(byte: u8) -> f32 {
    f32::from(byte) / 255.0
}

/// The visibilities the tests go over: full shadow, full light, the least steps beside both, and
/// the ninths a shadow's edge gives.
fn visibilities() -> Vec<f32> {
    let mut v = vec![0.0, 1.0, 1.0 / 3969.0, 1.0 / 255.0, 254.0 / 255.0, 0.25, 0.5, 0.75];
    v.extend((1..9).map(|n| n as f32 / 9.0));
    v
}

#[test]
fn the_byte_gives_back_what_was_stored() {
    for v in visibilities() {
        for class in 0..=5 {
            let (back, k) = unpacked(packed(v, class));
            assert!((back.sqrt() - v.sqrt()).abs() <= 0.5 / 63.0 + 1e-6, "{v} came back as {back}");
            assert_eq!(k, class.min(3));
        }
    }
    for class in 0..4 {
        assert_eq!(unpacked(packed(0.0, class)), (0.0, class), "full shadow");
        assert_eq!(unpacked(packed(1.0, class)), (1.0, class), "full light");
    }
    for byte in 0..=255 {
        let (v, class) = unpacked(byte);
        assert_eq!(packed(v, class), byte, "a byte read and stored again");
    }
}

#[test]
fn the_lighting_reads_the_visibility_whatever_the_class() {
    for v in visibilities() {
        for class in 0..4 {
            let off = (lit(packed(v, class)) - v.sqrt()).abs();
            assert!(off <= 3.0 / 255.0 + 0.5 / 63.0 + 1e-6, "{v}, class {class}: {off} off");
        }
    }
    // The console's layout: a pixel in full shadow of class 3 is 192/255 lit, a lit one of class 0
    // no more than 63/255.
    let console = |v: f32, class: u8| class << 6 | (63.0 * v.sqrt() + 0.5) as u8;
    assert!(lit(console(0.0, 3)) > 0.75 && lit(console(1.0, 0)) < 0.25);
    assert!(lit(packed(0.0, 3)) < 0.012 && lit(packed(1.0, 0)) > 0.988);
}

/// Every store and read in the replacements holds the layer's layout, none the console's.
#[test]
fn the_replacements_hold_one_layout() {
    for (hash, stores, reads, _) in REPLACEMENTS {
        let code = replacement(hash);
        let stored = |l: &str| l.contains("mad(63.0f,") && l.contains("<< 2u) | ");
        assert_eq!(count(&code, stored), stores, "{hash}: stores");
        assert_eq!(count(&code, |l| l.contains("63.0f")), stores, "{hash}: 63 times a root elsewhere");
        assert_eq!(count(&code, |l| l.contains(">> 2u) & 255u)")), reads, "{hash}: values read");
        let class = |l: &str| l.contains(" & 3u) & 255u)") || (l.starts_with("uint _") && l.ends_with(" & 3u;") && !l.contains(">>"));
        assert_eq!(count(&code, class), reads, "{hash}: classes read");
        assert_eq!(count(&code, |l| l.contains("<< 6u") || l.contains(">> 6u) & 3u")), 0, "{hash}: the console's layout");
    }
}

/// The nine samples are summed at most to 9: their mean is what is packed (#4057).
#[test]
fn the_denoisers_pack_the_mean_of_nine_samples() {
    for hash in ["b1eb5db361c10621", "c07823591d4c66c0"] {
        let code = replacement(hash);
        assert_eq!(count(&code, |l| l.ends_with("* (1.0f / 9.0f);")), 1, "{hash}");
    }
    for lit_samples in 0..=9 {
        let mean = lit_samples as f32 * (1.0 / 9.0);
        let (back, _) = unpacked(packed(mean, 0));
        assert!((back.sqrt() - mean.sqrt()).abs() <= 0.5 / 63.0 + 1e-6);
    }
    // The sum itself passes the six bits as soon as two samples are lit.
    assert!((63.0 * 2.0f32.sqrt() + 0.5) as u32 > 63);
}

/// The instructions of a replaced stretch, by the text of each.
fn listing(key: (usize, u64), from: usize) -> Vec<String> {
    let found: Vec<&Code> = CODE.iter().filter(|c| (c.len, c.fnv) == key && c.from == from).collect();
    let [entry] = found[..] else { panic!("{} entries at {from:#x}", found.len()) };
    assert!(entry.every_host && entry.words.len() * 4 == entry.to - entry.from, "{from:#x} is filled to its end");
    let mut bytes: Vec<u8> = entry.words.iter().flat_map(|w| w.to_le_bytes()).collect();
    bytes.extend(0xBF81_0000u32.to_le_bytes()); // s_endpgm
    let wave64 = key == SCREEN_SPACE_FULL;
    let mut text: Vec<String> = gfx10::decode(&bytes).unwrap().iter().map(|i| i.text(wave64).to_string()).collect();
    assert_eq!(text.pop().as_deref(), Some("s_endpgm"));
    text
}

/// Runs the vector instructions of `text` on one lane's registers.
fn run(text: &[String], regs: &mut HashMap<String, u32>) {
    for line in text {
        let (name, rest) = line.split_once(' ').unwrap();
        let args: Vec<&str> = rest.split(", ").map(str::trim).collect();
        let value = |a: &str, regs: &HashMap<String, u32>| match a {
            "0.5" => 0.5f32.to_bits(),
            _ if a.starts_with("lit(0x") => u32::from_str_radix(&a[6..a.len() - 1], 16).unwrap(),
            _ => a.parse().unwrap_or_else(|_| regs[a]),
        };
        let out = match name {
            "v_fma_f32" => {
                let [a, b, c] = [1, 2, 3].map(|i| f32::from_bits(value(args[i], regs)));
                a.mul_add(b, c).to_bits()
            }
            "v_cvt_u32_f32" => f32::from_bits(value(args[1], regs)) as u32,
            "v_lshlrev_b32" => value(args[2], regs) << value(args[1], regs),
            "v_lshl_or_b32" => value(args[1], regs) << value(args[2], regs) | value(args[3], regs),
            _ if name.starts_with("s_") => continue,
            _ => panic!("{line}"),
        };
        regs.insert(args[0].to_owned(), out);
    }
}

/// The two translated writers store the layer's layout: the replaced stretches, run.
#[test]
fn the_translated_writers_store_the_layout() {
    let full = listing(SCREEN_SPACE_FULL, 0x60d8);
    let own = listing(SCREEN_SPACE_CHECKERBOARD, 0x6cd4);
    let other = listing(SCREEN_SPACE_CHECKERBOARD, 0x6f94);
    for v in visibilities() {
        let root = v.sqrt().to_bits();
        let mut regs = HashMap::from([("v5".to_owned(), root)]);
        run(&full, &mut regs);
        assert_eq!(regs["v5"], u32::from(packed(v, 0)), "eb9a057a81d18c42, {v}");
        let mut regs = HashMap::from([("v9".to_owned(), root)]);
        run(&own, &mut regs);
        assert_eq!(regs["v5"], u32::from(packed(v, 0)), "e6ac855a4cddb16d, the lane's own, {v}");
        for class in 0..4 {
            let value = u32::from(packed(v, 0) >> 2);
            let mut regs = HashMap::from([("v6".to_owned(), value), ("v7".to_owned(), class)]);
            run(&other, &mut regs);
            assert_eq!(regs["v6"], u32::from(packed(v, class)), "e6ac855a4cddb16d, the other pixel, {v}, class {class}");
        }
    }
}

/// What the stretches hold beside the byte stays as it was.
#[test]
fn the_translated_writers_keep_their_masks() {
    let full = listing(SCREEN_SPACE_FULL, 0x60d8);
    assert_eq!(full[0], "s_mov_b64 s[36:37], exec");
    assert_eq!(listing(SCREEN_SPACE_FULL, 0x6318), ["s_mov_b64 exec, s[36:37]"]);
    let own = listing(SCREEN_SPACE_CHECKERBOARD, 0x6cd4);
    assert_eq!(own[..2], ["s_and_b32 s39, s80, exec_lo", "s_mov_b32 s36, exec_lo"]);
}

/// Each list reservation uses the mask of before its branch, and that mask is of the same lanes.
#[test]
fn each_reservation_takes_its_mask_once() {
    for (hash, _, _, reused) in REPLACEMENTS {
        let text = std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../shaders/replace/{hash}.compute.hlsl")),
        )
        .unwrap();
        let marked: Vec<&str> = text.lines().filter(|l| l.ends_with("; // #3958: reuse pre-branch ballot")).collect();
        assert_eq!(marked.len(), reused, "{hash}");
        for line in marked {
            let source = line.split(" = ").nth(1).unwrap().split(';').next().unwrap();
            let made = format!("uint4 {source} = WaveActiveBallot(");
            let at = text.find(&made).unwrap_or_else(|| panic!("{hash}: {source} is no ballot"));
            assert!(at < text.find(line).unwrap(), "{hash}: {source} is made after its use");
            let lanes = text[at + made.len()..].split(')').next().unwrap();
            assert_eq!(text.matches(&format!("WaveActiveBallot({lanes})")).count(), 1, "{hash}: {lanes} is counted twice");
        }
    }
}

/// A 32-lane wave reserving places in a list: with one mask every lane that asks gets a place of
/// its own; with a mask taken in each arm of the branch around the counter two lanes share one.
#[test]
fn one_mask_gives_each_of_32_lanes_its_own_place() {
    let places = |ask: u32, split: bool| -> Vec<u32> {
        let first = ask.trailing_zeros();
        let lanes = (0..32).filter(|&l| ask >> l & 1 == 1);
        lanes
            .map(|l| {
                let mask = match split {
                    false => ask,
                    true if l == first => 1 << first,
                    true => ask & !(1 << first),
                };
                (mask & ((1u32 << l) - 1)).count_ones()
            })
            .collect()
    };
    for ask in [0b1, 0b101, 0x8000_0001, 0x0005_0005, 0xFFFF_0000, u32::MAX] {
        let want: Vec<u32> = (0..ask.count_ones()).collect();
        assert_eq!(places(ask, false), want, "{ask:#x}");
        if ask.count_ones() > 1 {
            let split = places(ask, true);
            assert_eq!(split[0], split[1], "{ask:#x}: the split mask");
        }
    }
}

/// The full-rate program's tile is the 64 lanes of a console wave: what decides whether it is of
/// one value comes from both host waves, and no reduction of one host wave is used alone.
#[test]
fn the_full_rate_program_decides_from_both_halves_of_its_tile() {
    let code = replacement("07c93bfb77fecebb");
    let own = |l: &str| ["WaveActiveMin(", "WaveActiveMax(", "WaveActiveSum(", "WaveActiveAnyTrue("].iter().any(|w| l.contains(w));
    // Every reduction of the program is one that each host wave puts down for the other to read.
    assert_eq!(count(&code, own), 5, "the tile's reductions");
    assert_eq!(count(&code, |l| own(l) && (l.starts_with("part.") || l.starts_with("bool vote = "))), 5, "put down by each host wave");
    // Read together, field by field, only behind the barrier.
    assert_eq!(count(&code, |l| l == "ShadowTileStats a = shadowHalves[0], b = shadowHalves[1];"), 1);
    for field in ["visibilityRange", "classRange", "moments", "nearest"] {
        let (low, high) = (format!("a.{field}"), format!("b.{field}"));
        assert_eq!(count(&code, |l| l.starts_with(&format!("tile.{field} = ")) && l.contains(&low) && l.contains(&high)), 1, "{field}");
    }
    assert_eq!(count(&code, |l| l == "return (shadowVotes[0] | shadowVotes[1]) != 0u;"), 1);
    for put in ["shadowHalves[halfIndex] = part;", "shadowVotes[halfIndex] = uint(vote);"] {
        let at = code.iter().position(|l| l == put).unwrap();
        assert_eq!(code[at + 1], "GroupMemoryBarrierWithGroupSync();", "{put}");
    }
    // Used by the program: the stats once, the vote once, each with the lane's own half.
    assert_eq!(count(&code, |l| l.contains(" = shadow_tile_stats(_150 >> 5u, ")), 1);
    assert_eq!(count(&code, |l| l.contains("shadow_tile_any(_150 >> 5u, ")), 1);
}
