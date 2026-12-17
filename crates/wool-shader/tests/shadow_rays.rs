//! The rules by hash of the screen-space shadow rays and the ray-traced local shadows' tile
//! classifier (vodka #468), read from their data files as `emit::by_hash` reads them
//! (`include!`).
//!
//! Here, not in `src/emit/by_hash.rs`: that file is among the translator's sources
//! (`wool_shader::sources`), and a test added to it would change the key of every kept
//! translation. The data files are not.

/// The names the entries of `WHOLE` give their rule by (`by_hash::Rule`, which is the
/// crate's own).
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rule {
    WaveWide,
    LanePairs,
    ConsoleBranches,
    WaveWideMade,
    LocalWaves,
}

const WHOLE: &[(u64, Rule)] = include!("../src/emit/by_hash/whole.rs");
const IDLE_LDS_READS: &[u64] = include!("../src/emit/by_hash/idle_lds_reads.rs");

const TRACE_SHADOW_RAYS: u64 = 0xeb9a057a81d18c42;
const RT_SHADOW_CLASSIFIER: u64 = 0x2620618869072a85;

/// Both choose for the whole console wave (an 8 x 8 tile, or a wave of tile pairs): on a
/// host of 32-lane waves, `WaveWide` before any other form.
#[test]
fn shadow_rays_and_rt_shadow_classifier_are_wave_wide() {
    for (hash, name) in [
        (TRACE_SHADOW_RAYS, "CS_TraceShadowRays_ScreenSpaceOnlyFullRes"),
        (RT_SHADOW_CLASSIFIER, "CS_RTConstantCostShadowsTileClassificationNormalCones"),
    ] {
        let rule = WHOLE.iter().find(|e| e.0 == hash).map(|e| e.1);
        assert_eq!(rule, Some(Rule::WaveWide), "{name} ({hash:016x})");
    }
}

/// The shadow rays' LDS[0] read stays inside the group's memory in the lanes outside EXEC.
/// vodka #468 lists the shadow rays alone there, and so does this port.
#[test]
fn shadow_rays_guard_their_idle_lds_read() {
    assert!(IDLE_LDS_READS.contains(&TRACE_SHADOW_RAYS));
    assert!(!IDLE_LDS_READS.contains(&RT_SHADOW_CLASSIFIER));
}
