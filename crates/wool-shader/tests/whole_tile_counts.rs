//! A wave operation of a replacement shader that asks something of a whole tile runs in every lane
//! of it: never to the right of `&&`, `||` or `?`, whose right side HLSL 2021 (`-HV 2021`,
//! `apps/wool/build.rs`) runs only in the lanes the left side leaves it to. Two of the local
//! shadows' ray programs counted the lanes that differ there, the count left those very lanes
//! out, and 8 x 8 tiles with a shadow's edge came out all black or all lit.

use std::path::Path;

/// The replacements that decide for a whole tile of the shadow mask.
const TILE_PROGRAMS: [&str; 7] = [
    "96ccb14ef981fd85",
    "0e64f14fae060d04",
    "002e93a6cc2aa355",
    "07c93bfb77fecebb",
    "dbdbf36298727135",
    "b1eb5db361c10621",
    "c07823591d4c66c0",
];

/// The wave operations; `WaveGetLaneIndex` and `WaveGetLaneCount` are none, a lane has them alone.
const WAVE: [&str; 4] = ["WaveActive", "WaveReadLane", "WavePrefix", "WaveAllEqual"];

/// Whether `line` (one statement a line, as these files are written) has a wave operation that
/// only some lanes may run: going left from the call, out of the brackets around it, an `&&`,
/// an `||` or a `?` comes before the statement's start.
fn runs_in_some_lanes(line: &str) -> bool {
    let code = line.split("//").next().unwrap_or("").as_bytes();
    let calls = (0..code.len()).filter(|&i| WAVE.iter().any(|w| code[i..].starts_with(w.as_bytes())));
    calls.into_iter().any(|call| {
        let mut inside = 0u32;
        for i in (0..call).rev() {
            match code[i] {
                b')' => inside += 1,
                b'(' => inside = inside.saturating_sub(1),
                _ if inside > 0 => {}
                b'?' => return true,
                b'&' | b'|' if i > 0 && code[i - 1] == code[i] => return true,
                b';' | b'{' => return false,
                _ => {}
            }
        }
        false
    })
}

#[test]
fn a_whole_tile_is_asked_in_every_lane() {
    for hash in TILE_PROGRAMS {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../shaders/replace/{hash}.compute.hlsl"));
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        for (n, line) in text.lines().enumerate() {
            assert!(!runs_in_some_lanes(line), "{hash}, line {}: {}", n + 1, line.trim());
        }
    }
}

/// The two ray programs' tests keep their question, on a line of its own right before the `&&`: one
/// counts the lanes that differ, the other asks whether all are equal.
#[test]
fn the_ray_programs_count_first() {
    for (hash, kind, asks, used) in [
        ("002e93a6cc2aa355", "uint differ_", " = countbits(WaveActiveBallot(", "&& ((({} != 0u)"),
        ("dbdbf36298727135", "bool whole_", " = WaveActiveAllEqual(", "&& {}) ?"),
    ] {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../shaders/replace/{hash}.compute.hlsl"));
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let lines: Vec<&str> = text.lines().map(str::trim).collect();
        let counts: Vec<usize> = (0..lines.len()).filter(|&i| lines[i].starts_with(kind)).collect();
        assert_eq!(counts.len(), 2, "{hash}");
        for i in counts {
            let name = lines[i][5..].split(' ').next().unwrap();
            assert!(lines[i].contains(asks), "{hash}: {}", lines[i]);
            assert!(lines[i + 1].contains(&used.replace("{}", name)), "{hash}: {}", lines[i + 1]);
        }
    }
}

#[test]
fn the_search_tells_the_two_ways_apart() {
    assert!(runs_in_some_lanes("a = ((b == c) && (((countbits(WaveActiveBallot(!d).x) != 0u) ? 0u : 1u) != 0u)) ? 1u : 0u;"));
    assert!(runs_in_some_lanes("a = (b || WaveActiveAnyTrue(c)) ? 1u : 0u;"));
    assert!(runs_in_some_lanes("a = b ? WaveReadLaneFirst(c) : d;"));
    assert!(!runs_in_some_lanes("uint n = countbits(WaveActiveBallot(!d).x);"));
    assert!(!runs_in_some_lanes("a = WaveActiveMin((b < c) ? b : c);"));
    assert!(!runs_in_some_lanes("bool a = WaveActiveAnyTrue(b && c) ? d : e;"));
    assert!(!runs_in_some_lanes("a = b && c; // WaveActiveAnyTrue(d)"));
}
