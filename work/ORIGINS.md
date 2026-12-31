# Where the engine's code comes from

The engine under `crates/`, `apps/wool/` and `shaders/` was taken over from **Tequila v0.6.0** (recompdev, Xmarc;
GPL-3.0-or-later) and renamed on 2026-12-25. In the code a comment names a pull request, an issue or a commit. This list keeps
what each such line said before the renaming, by the file's name here and the line's number in the original file, so that every
author and project can still be found.

Taken later from **Tequila v0.7.2** (GPL-3.0-or-later), or made after it, on 2026-12-27:

- `shaders/replace/d9978c76c746d809.compute.tuavs`: where the clouds and the fog go (`d676bdd1`, with Stervakim and Ememas07)
- `crates/wool-gpu/src/cardawake.rs`: the counts that measure themselves (`400c8151`)
- `crates/wool-gpu/src/rr.rs`: the sign of the camera's place (`400c8151`)
- `crates/wool-gpu/src/reflex.rs`: 3x and 4x on an RTX 40 held as 2x (`9f85e9c4`); `tickhold.rs` beside it is our own
- `apps/wool/src/save_wait.rs`: that a save's deadline is a count of frames, and where (`bbf5e560`, `buffer_deadline.rs`, after
  larp-more-better v0.9.0, GPL-3.0-or-later); what is done about it is our own
- `crates/wool-hle/src/spatial_fallback.rs`, 5.1 speakers told as such: the report is theirs (recompdev/tequila#103), the
  cause in the title and the code are our own
- `apps/wool/src/weather.rs`, a cheat's flag no longer taken for a stopped clock: the report is theirs (recompdev/tequila#108),
  the proof and the code are our own
- `apps/wool/src/mods.rs`: ordinary mods load once the title is ready (`ca1d6af9`, by Ememas07; `fa51e5ed`); what is loaded
  early, and `load-early.txt`, are our own
- `crates/wool-ultrawide` and `ui_layout` in `crates/wool-hle/src/settings.rs`: the pause map's plane as wide as the screen
  (`65ea720d`, recompdev/tequila#23, by moistman7)
- `crates/wool-core/src/card.rs`, `rtx_family`: moved there from `crates/wool-gpu/src/vendor.rs` for the launcher, with that file's
  origin (VODKA v0.7.7, GPL-3.0-or-later)
- the DualSense speaker as a choice of the player's: after `d598e58d` (recompdev/tequila#44 and #46, by SPIN0ZAi), which turned it
  off for all; here it stays on, and the row is our own

Gone on 2026-12-27, because nothing compiled or read them any more. All but one are in the commit `9541a48` (0.1.4) as they
were, `scratch.rs` only in the commits from `b6514c6` to `2dcfa53`:

- `apps/wool/src/hud_virtual.rs`
- `crates/wool-game/src/early_pipelines/b99f876b74d4a77f.txt`
- `crates/wool-gpu/src/`: `bellcpu.rs`, `blackbox.rs`, `copytimes.rs`, `dof.rs` (after larpcity/larp#446), `hitch.rs`, `mfg.rs`,
  `output_mode.rs`, `resettimes.rs` (after larpcity/larp#4219), `switches.rs`, `uniformblock.rs`, `slfg/abi.rs`,
  `descriptor/read_tests.rs`, `pipeline/blobs/hardware_test.rs`, `pipeline/blobs/tests.rs`, `pipeline/created/retry_tests.rs`,
  `pipeline/created/tests.rs`
- `crates/wool-hle/src/mapmouse.rs`, `crates/wool-hle/src/mousehook.rs`: ported from TrustNo1's Darner (GPL-3.0). What does
  their work now has its own lines below
- `crates/wool-hle/src/modules/gameinput/mouse.rs`
- `crates/wool-hle/src/modules/dstorage/scratch.rs`: adapted from eyyun's larpcity/larp#1544. The newer form is in `dstorage.rs`
- `crates/wool-shader/src/emit/by_hash/uniform_block.rs`, `uniform_block_denied.rs`

Lines below under the name of one of these files are kept for the credits in them.

Kept in `work/parked/wool-gpu/src/`: `mvfg.rs` and `mvfg.hlsl`, our own frame generation for a card of any maker. The engine has
nothing in its place yet.

Short names in the code:

| In the code | Project |
|---|---|
| LMB | larp-more-better (LMB), GPL-3.0-or-later |
| `#1234` or "PR #1234" alone | larpcity/larp (LarpCity), GPL-3.0-or-later |
| "upstream" with a version | larpcity/larp (LarpCity) |
| ka1qux's fork | ka1qux/clancy-larp, GPL-3.0-or-later |
| iceboerg00's AMD fork, the AMD fork | iceboerg00/larp-amd, GPL-3.0 |
| Nerr's fork | Nerr/larp-nerr |
| cuddlyblanket's fork | cuddlyblanket/larp-frontier, GPL-3.0-or-later |
| sov87's weather fix | https://github.com/sov87/larp-weather-fix, GPL-3.0-or-later |
| sov87's RT Ultra | sov87/larp-rt-ultra |
| ChuangHoward902's view-angle mod | MIT (read only, no code taken) |
| KetcappDev's Universal Rain Fix | https://github.com/KetcappDev/Larp-Universal-Rain-Fix, MIT |
| TrustNo1's Darner | https://git.gtahub.st/TrustNo1/Darner, GPL-3.0-or-later |
| rickestrickster's, iPixzl's, SousaTrashBin's fork | the `larp` repositories of these authors |
| VODKA | https://github.com/skuza-oss/vodka, GPL-3.0-or-later |
| Tequila | recompdev/tequila, GPL-3.0-or-later |
| "base" with a version, a commit or a number, "the base project" | VODKA, https://github.com/skuza-oss/vodka, GPL-3.0-or-later |
| "sister" with a version or a number, "the sister fork" | larp-more-better (LMB), GPL-3.0-or-later |
| "engine" with a version, a wave or a commit | Tequila, recompdev/tequila, GPL-3.0-or-later |
| the RDNA fork, VGLALALA's RDNA fork | VGLALALA/vodka-rdna, GPL-3.0 |
| tomk134's fork | tomk134/vodka-fw, GPL-3.0-or-later |
| "TrustNo1's" with a file, a commit or a value, TrustNo1's loader | TrustNo1's Darner (above) |
| the two earlier loaders of the painted overlay | VIctory and Darner |

The lines that name a licence or a copyright keep the names as they are, in the code too.

## `apps/wool/Cargo.toml`

- 11: `name = "tequila"`

## `apps/wool/build.rs`

- 134: `// <profile>/build/larp-<hash>/out`

## `apps/wool/src/first_person_fov.rs`

- 7: `//! See also larpcity/larp#490 for the horizontal 16:9 convention.`

## `apps/wool/src/gi_ultra.rs`

- 2: `//! Nerr/larp-nerr f73e22b and sov87's larp-rt-ultra.`

## `apps/wool/src/hair.rs`

- 18: `//! From larp-more-better v0.8.1 (´apps/larp/src/hair.rs´, GPL-3.0-or-later).`

## `apps/wool/src/hooks.rs`

- 35: `/// unless disabled via ´LARP_OPT_FENCE_WAIT=0´ (´larpcity/larp#4477´).`
- 211: `/// Call before the title runs. Ported from larpcity/larp v1.3.0 (#3179).`
- 255: `/// Safety-net ´WaitOnAddress´ timeout in ´fence_wait_detour´ (LarpCity #5602).`
- 806: `/// Ported from larpcity/larp#709 by deebsy, based on lobomfz/VIctory-xmem#466`
- 819: `// The node check stands on its own (larp-more-better v0.6.3`
- 1481: `/// Places the ´0x20CF700´ clamp (larp-more-better v0.6.3) after the pager's`
- 1773: `// SysDependency worker futex (´LARP_JOB_FUTEX´), from larp-more-better v0.6.3`
- 3273: `/// git.gtahub.st/trustno1/Darner, release v2026.12.04.01), one of ZiZc3's VI-Patch effects.`
- 3406: `/// From SAS CNF LARP LAUNCHER 1.4.2 (SASKOMANDO, GPL-3.0, 3c3ed03; via larpcity/larp #3362):`
- 3922: `/// the crowd and traffic density sliders adjust ambient spawns live (larpcity #2563).`
- 3973: `// larp-more-better v0.6.3 (GPL-3.0-or-later).`
- 4778: `fn sysdep_sites_are_the_ones_larp_more_better_verified() {`

## `apps/wool/src/jobpool.rs`

- 2: `// Adapted from larp-more-better v0.6.3 (apps/larp/src/jobpool.rs and crates/larp-game/src/hooks.rs).`

## `apps/wool/src/main.rs`

- 228: `/// ´TEQUILA-BUILD-ID:<id>;´ for release verification and logged at start.`
- 230: `static BUILD_ID: &str = concat!("TEQUILA-BUILD-ID:", env!("TEQUILA_BUILD_ID"), ";");`
- 234: `name = "tequila",`
- 236: `about = "Tequila — High-performance Windows D3D12 compatibility layer (built on VODKA / larp)"`
- 441: `"tequila build"`
- 515: `// Mods load before the title is mapped and started, as LarpCity's do.`

## `apps/wool/src/mods.rs`

- 3: `//! starts. Ported from LarpCity's ´apps/larp/src/mods.rs´ (the ´mods\´`
- 7: `//! The folder is managed with ´larp-modman´ (´tequila-mods´, the launcher):`
- 291: `/// The job-system hooks (from larp-more-better) that clash with most ASI`
- 292: `/// mods: with them off, a tester's mods worked again (Tequila 0.4.3).`

## `apps/wool/src/poolfix.rs`

- 2: `// Adapted from larp-more-better v0.6.3 (apps/larp/src/poolfix.rs and crates/larp-game/src/hooks.rs).`

## `apps/wool/src/poolfull.rs`

- 2: `// Adapted from larp-more-better v0.6.3 (apps/larp/src/poolfull.rs and crates/larp-game/src/hooks.rs).`

## `apps/wool/src/rain.rs`

- 4: `//! rain fix (GPL-3.0-or-later), based on KetcappDev's Larp Universal Rain Fix`
- 5: `//! (MIT, <https://github.com/KetcappDev/Larp-Universal-Rain-Fix>).`

## `apps/wool/src/run.rs`

- 356: `// USB haptics (ported from larpcity/larp #1525/#1380/#1672): hooks into`
- 398: `// Pool guards (larp-more-better v0.6.3, Wave 6L): more parallel-for batch`
- 415: `// Record-set overflow guard (larp-more-better v0.6.3): only acts on the`
- 422: `// RT Ultra (larp-more-better v0.6.3): always-on Q3 ray-tracing guards plus the opt-in`
- 502: `// larp-more-better v0.6.3 (GPL-3.0-or-later): after all detours, before title threads.`

## `apps/wool/src/subrender.rs`

- 8: `//! phase 11 split, and RT phase 78 boost are adapted from ´larp-more-better´ /`
- 9: `//! ´cuddlyblanket/larp-frontier´ (GPL-3.0-or-later).`
- 732: `// Verify that the sentinel check overlaps Tequila's fallback hook.`
- 2758: `// Adapted from ´larp-more-better´ / ´cuddlyblanket/larp-frontier´`
- 2881: `/// begun at ´SITE_LOCK´ (larp-more-better v0.6.3, ´LARP_SUBRENDER_UNLOCK_WAKE´).`
- 3372: `// Adapted from larp-more-better v0.7.0, GPL-3.0-or-later (PR #245).`
- 4266: `/// where every woken worker first queued on that lock (from larp-more-better`
- 4749: `// Adapted from larp-more-better v0.7.0, GPL-3.0-or-later (PR #245).`
- 4930: `// Keep Tequila's deadline for missing producers, but never let`
- 5349: `/// not read it from the worker. Ported from larp-more-better`
- 5817: `/// larp-more-better (GPL-3.0-or-later) ´rebind_deferred_mirror_state´.`
- 5835: `/// and blend (´0x0765_8A02´) CBVs on ´gctx´. Ported from larp-more-better`
- 6560: `// installing Tequila's unlock hooks, which remain the fallback.`
- 6976: `/// ´auto´ (adapted from larp-more-better v0.6.3's ´recommended_subrender_workers´):`
- 7072: `tracing::warn!("hook: none for this build (recording threads); the title keeps its {BUILT}. Tequila runtime workers={BUILT}");`
- 7078: `tracing::info!("Tequila runtime workers={BUILT}");`
- 7083: `tracing::warn!("recording threads: the title's TLS index is not known; the title keeps its {BUILT}. Tequila runtime workers={BUILT}");`
- 7099: `tracing::warn!("recording threads: the title's arrays not moved: {e}; the title keeps its {BUILT}. Tequila runtime workers={BUILT}");`
- 7118: `"Tequila runtime workers={threads} recording threads: {threads} (index bytes {added:?} for the added ones), {replayed} setters reach each; async compute off (synced with settings)"`
- 7121: `Err(e) => tracing::warn!("recording threads: {e}; the title keeps its {BUILT}. Tequila runtime workers={BUILT}"),`
- 7234: `/// ´LARP_SUBRENDER_UNLOCK_WAKE´ placement, from larp-more-better v0.6.3: the`

## `apps/wool/src/thread_policy.rs`

- 1: `//! SysDependency job-system policy (ported from larp-more-better v0.6.3,`

## `apps/wool/src/title_opt.rs`

- 3: `//! Adapted from larp-more-better v0.6.3 (´apps/larp/src/title_opt.rs´,`
- 5: `//! GPL-3.0-or-later. Tequila Wave 9I port.`
- 12: `//! In Tequila, the **four proven bit-exact levers default ON** (´1´, each with`
- 47: `//! Adapted from larp-more-better v0.6.3 (´apps/larp/src/title_opt/priority_scan.rs´),`
- 448: `//! Adapted from larp-more-better v0.6.3 (´apps/larp/src/title_opt/rt_collector.rs´),`

## `apps/wool/src/tree_keys.rs`

- 2: `//! From larp-more-better v0.8.1 (GPL-3.0-or-later).`

## `apps/wool/src/tree_quality.rs`

- 16: `//! From larp-more-better v0.8.1 (´apps/larp/src/run/tree_quality.rs´, "tree`

## `apps/wool/src/vehfree.rs`

- 2: `// Adapted from larp-more-better v0.6.3 (apps/larp/src/vehfree.rs and crates/larp-game/src/hooks.rs).`

## `apps/wool/src/vehlock.rs`

- 2: `// Adapted from larp-more-better v0.6.3 (apps/larp/src/vehlock.rs).`

## `apps/wool/src/weather.rs`

- 5: `//! (<https://github.com/sov87/larp-weather-fix>, commit 4a675df,`
- 6: `//! GPL-3.0-or-later), whose own patch targets ´larp-dilih´ ´rel/1.2.2´, with`
- 8: `//! larp-more-better v0.7.0 (GPL-3.0-or-later); the`
- 657: `// both names are from larp-more-better v0.8.0.`
- 1751: `/// LarpCity PR #3715).`

## `apps/wool/tests/shader_output.rs`

- 72: `let dir = std::env::temp_dir().join(format!("tequila-promotions-{}", std::process::id()));`
- 97: `assert!(log.contains("tequila-win64.zip"), "{log}");`

## `crates/wool-core/src/large_pages.rs`

- 1: `//! Host large pages adapted from larp-more-better v0.6.3 (GPL-3.0-or-later).`
- 4: `//! Guest support adapted from larp-more-better v0.8.0 (GPL-3.0-or-later).`

## `crates/wool-core/src/phase.rs`

- 2: `//! ported from larp-more-better v0.6.3 (GPL-3.0-or-later).`
- 5: `//! the title's ´frame_run_render_phases´ (the render half: ´apps/larp´`
- 9: `//! half (´LARP_PHASE_AWARE_SPIN´, ´apps/larp´ ´thread_policy.rs´). Tracking`
- 21: `//! **The stream pool's mip-job clamp** ([´mip_clamp_installed´]): ´apps/larp´`
- 23: `//! place, the one spot ´larp_gpu::pager´ (which cannot see ´apps/larp´) can`
- 755: `/// ´apps/larp´ placed (or failed to place) the ´0x20CF700´ clamp detour.`

## `crates/wool-core/src/policy.rs`

- 15: `// crates/larp-core -> workspace root`

## `crates/wool-core/src/ram_hooks.rs`

- 1: `//! One-shot post-warmup memory reclamation hooks (after larp-more-better`
- 4: `//! The binary crate (´apps/larp´, which owns the ´mimalloc´ global allocator)`

## `crates/wool-core/src/thread_policy.rs`

- 1: `//! Frame priority and soft CPU sets, adapted from larp-more-better v0.6.3`
- 434: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`
- 1622: `/// ´LARP_CORES=no-lpe´ (Wave 13B; after larp-more-better v0.7.0,`
- 3305: `// Adapted from larp-more-better v0.7.0 (862f596), GPL-3.0-or-later.`

## `crates/wool-formats/src/bcpack.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`
- 2: `// Adapted from larp-more-better v0.6.3, GPL-3.0-or-later.`

## `crates/wool-formats/src/texture.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`
- 2: `// Adapted from larp-more-better v0.6.3, GPL-3.0-or-later.`
- 521: `// larpcity/larp#4123). Thin layouts have one depth slice per slab.`
- 981: `// Multi-threaded row-band detile for large (>= 8 MiB) mips (´larpcity/larp#3635´).`
- 2127: `// larpcity/larp#3845. Per 16-slice slab, addrlib places one 64 KiB`
- 2189: `// Altroo's compiled addrlib case on larpcity/larp#4123. Coordinates`

## `crates/wool-formats/src/xma.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`
- 2: `// Adapted from larp-more-better v0.6.3, GPL-3.0-or-later.`
- 82: `/// instead of rescanning from ´first_frame_bit´ on every frame (LarpCity ´#3828´).`
- 1085: `// Adapted from larp-more-better v0.6.3, GPL-3.0-or-later.`

## `crates/wool-formats/src/bcpack/avx2.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`
- 2: `// Adapted from larp-more-better v0.6.3, GPL-3.0-or-later.`

## `crates/wool-formats/src/bcpack/bc7_fast.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`
- 2: `// Adapted from larp-more-better v0.6.3, GPL-3.0-or-later.`

## `crates/wool-formats/src/bcpack/bcpack.rs`

- 405: `// state. See @wish131400's single-block streams (larpcity/larp#1855) and`

## `crates/wool-formats/src/bcpack/parity.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`
- 220: `/// https://git.gtahub.st/TrustNo1/Darner, ´docs/bcpack.md´), each with the`

## `crates/wool-formats/src/bcpack/reference.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`
- 2: `// Adapted from larp-more-better v0.6.3, GPL-3.0-or-later.`
- 294: `// state. See @wish131400's single-block streams (larpcity/larp#1855) and`

## `crates/wool-formats/src/bcpack/stream.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`
- 2: `// Adapted from larp-more-better v0.6.3, GPL-3.0-or-later.`
- 398: `// state. See @wish131400's single-block streams (larpcity/larp#1855) and`

## `crates/wool-formats/src/bcpack/tests.rs`

- 6: `// (larpcity/larp#1855), via @SergeAx in skuza-oss/vodka#470, GPL-3.0-or-later.`
- 7: `// https://github.com/SergeAx/vodka/blob/f099b08011fc508d6c58969e36fb8616b28046ce/crates/larp-formats/src/bcpack.rs#L50-L62`

## `crates/wool-formats/src/texture/bands.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`
- 2: `// Adapted from larp-more-better v0.6.3, GPL-3.0-or-later.`

## `crates/wool-game/src/hooks.rs`

- 20: `/// (´larp_gpu´ ´pieces´, ´apps/larp´ ´pieces.rs´): the title functions`
- 409: `/// ´apps/larp´ ´copyback.rs´ replaces whole (each with its first`
- 742: `/// that product negative (´apps/larp´ ´hooks.rs´ ´mip_clamp_installed´).`
- 1155: `/// sound's prepare result (´apps/larp´ ´hooks.rs´ ´speech´).`
- 1170: `/// The title's fence wait and its default comparison helper (´larpcity/larp#4477´).`
- 1184: `/// back to a working spatial endpoint (ported from larpcity/larp v1.3.0, #3179).`
- 1267: `/// Replaced whole (´apps/larp´ ´hooks.rs´`
- 1274: `/// says (from larp-more-better v0.8.1, GPL-3.0-or-later).`
- 1286: `/// From SAS CNF LARP LAUNCHER 1.4.2 (SASKOMANDO, GPL-3.0, 3c3ed03; via larpcity/larp #3362):`
- 1308: `/// The aim and speed vignette's two blocks (´apps/larp´ ´hooks.rs´ ´aim_vignette´).`
- 1312: `/// that spin politely (´apps/larp´ ´hooks.rs´ ´spin_fixes´,`
- 1318: `/// (´LARP_TTAS_SPINFIX´, default ON), from larp-more-better v0.6.3`
- 2075: `// Ported from larpcity/larp v1.3.0 (#3179), same build.`
- 2085: `// SlyWater (vodka #930), from larpcity/larp #211. After taking the lock`
- 2274: `// larp-more-better v0.6.3 (GPL-3.0-or-later), byte-for-byte.`
- 2329: `/// Dynamic weather progression and seasonal schedule fixes (´apps/larp´`
- 2330: `/// ´weather.rs´). Ported from sov87/larp-weather-fix & LarpCity PR #3715`
- 2350: `/// Title functions called by ´apps/larp/src/weather.rs´, by offset in the image.`
- 2372: `/// Title globals read or updated by ´apps/larp/src/weather.rs´, by offset in the image.`
- 2380: `/// weather globals (upstream larp-more-better v0.7.0, GPL-3.0-or-later).`
- 2409: `/// The weather types' records: a u32 count and the table (layout in ´apps/larp´ ´rain.rs´).`
- 2418: `/// The darker vignette when aiming or moving fast (the ´aim_vignette´ option, ´apps/larp´`
- 2426: `/// git.gtahub.st/trustno1/Darner, release v2026.12.04.01), one of ZiZc3's VI-Patch effects`
- 2427: `/// for the PS5 build (github.com/ZiZc3/VI-Patch), by way of VIda, per Darner's notes.`
- 2631: `fn spin_fix_sites_match_larp_more_better_v063() {`

## `crates/wool-game/src/mips.rs`

- 2: `//! functions ´apps/larp´ ´mips.rs´ replaces whole (each with its first`

## `crates/wool-game/src/settings.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`
- 32: `/// a part of the output size (´apps/larp´ ´fsr_render_size´).`
- 184: `/// The darker vignette when aiming or moving fast (´apps/larp´ ´hooks::aim_vignette´).`
- 302: `// Adapted from larp-more-better v0.7.0, GPL-3.0-or-later (TAA jitter guard).`
- 459: `// Adapted from larp-more-better v0.6.3, GPL-3.0-or-later.`
- 643: `// and 3440x1440), ´apps/larp´ starts ´larp-ultrawide´'s any-resolution`
- 1220: `// Restart-only after larp-more-better (GPL-3.0-or-later): a live toggle`

## `crates/wool-game/src/subrender.rs`

- 3: `//! in ´apps/larp´ ´subrender.rs´.`

## `crates/wool-gpu/build.rs`

- 23: `// (LarpCity PR #5691.)`

## `crates/wool-gpu/d3d12ma/seh_guard.c`

- 1: `// AMD compiler guard adapted from iceboerg00/larp-amd fdfe2bd (GPL-3.0)`

## `crates/wool-gpu/d3d12ma/shim.cpp`

- 1: `// AMD D3D12 Memory Allocator 3.3.0 with larp-more-better v0.8.0 empty block retention,`
- 31: `// ´larp_d3d12ma_relocate´, ´crate::mips´ ´compact´), and those heaps empty. (LarpCity PR #5691.)`
- 38: `// or for those that answer nothing, the empty answer. (LarpCity PR #5691.)`
- 50: `// allocation that fails would. Zero otherwise. (LarpCity PR #5691.)`
- 138: `// (LarpCity PR #5691.)`
- 178: `// heap its count in ´Heaps::taken´, given back with the piece. (LarpCity PR #5691.)`
- 360: `// back where it cannot be made. (LarpCity PR #5691.)`
- 493: `// placed here), the bytes taken in that heap, and the heap's size. (LarpCity PR #5691.)`
- 616: `// place, or ´old´ was not placed in a pool's heap. (LarpCity PR #5691.)`
- 647: `// AllocateDenser's lower bound is inclusive. Tequila requires a strictly fuller heap.`

## `crates/wool-gpu/src/allocators.rs`

- 171: `// GPL-3.0-or-later adaptation from larp-more-better v0.6.1, allocators.rs.`
- 173: `// Tequila's three queues, lazy reset, recording claim and retirement pacing.`

## `crates/wool-gpu/src/barriers.rs`

- 133: `/// larp-more-better v0.8.1 (Beer, GPL-3.0-or-later).`
- 268: `#[allow(dead_code)] // Beer RR: used by the surface guide layers, not wired in Tequila`
- 297: `// twin's as much as the generic layout. Adapted from tequila-smooth`
- 688: `/// (raw reflections, larp-more-better v0.8.1 Beer, GPL-3.0-or-later).`
- 696: `/// (raw reflections, larp-more-better v0.8.1 Beer, GPL-3.0-or-later).`
- 1222: `/// its twin, leaving one copies the twin back. Adapted from tequila-smooth`
- 1247: `/// larp-more-better v0.7.0 (´subsume_globals´) via tequila-smooth Wave 13F,`
- 2168: `/// (adapted from larp-more-better v0.6.1, GPL-3.0-or-later).`
- 2678: `/// Adapted under GPL-3.0-or-later from larp-more-better v0.6.1`
- 2679: `/// (´crates/larp-gpu/src/barriers.rs´, ´LARP_S3_FAST_CLEAR´). Its other`
- 2711: `/// GPL-3.0-or-later from larp-more-better v0.6.1`
- 2712: `/// (´crates/larp-gpu/src/barriers.rs´, ´DiscardZeroMode::Auto´,`
- 2733: `// larp-more-better v0.6.3 (GPL-3.0-or-later).`
- 3932: `/// stay as merged. Adapted from larp-more-better v0.7.0`
- 3933: `/// (´PendingBarriers::prepare_flush´) via tequila-smooth Wave 13F,`
- 4342: `// from larp-more-better v0.6.3 (´barriers.rs´ ´elides_deep_read_barrier´,`
- 5588: `// Adapted from larp-more-better v0.6.3 (GPL-3.0-or-later). A build batch`

## `crates/wool-gpu/src/bubbles.rs`

- 3: `//! Ported from larp-more-better v0.6.3 ´crates/larp-gpu/src/host/bubbles.rs´`

## `crates/wool-gpu/src/bufahead.rs`

- 1: `// Adapted from larp-more-better v0.6.3 (GPL-3.0-or-later).`

## `crates/wool-gpu/src/bufobj.rs`

- 69: `/// LarpCity #5707): an object's copy in CPU-mapped card memory`

## `crates/wool-gpu/src/bvh.rs`

- 2: `//! the title's calls into it, hooked at the title's imports (´apps/larp´ places them), and`
- 15: `//! or not at all (´apps/larp´ ´bvh_builder´); without them nothing builds the title's`
- 36: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0 (´bvh.rs´, commit 862f596), GPL-3.0-or-later.`
- 410: `/// The hooks are in place (´apps/larp´ detoured the two memory functions, then wrote the`

## `crates/wool-gpu/src/byteviews.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`
- 20: `//! (´apps/larp´ names it to the loader) and a driver that reports`

## `crates/wool-gpu/src/cache_space.rs`

- 4: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`
- 424: `"tequila-prune-{}-{}",`

## `crates/wool-gpu/src/card_pool.rs`

- 1: `// Adapted from larp-more-better v0.6.3 (GPL-3.0-or-later).`

## `crates/wool-gpu/src/cardmem.rs`

- 137: `/// (LarpCity PR #5691), plus any frame generation headroom.`
- 233: `/// (LarpCity PR #5691.)`
- 423: `/// (´apps/larp´ ´hooks.rs´ ´stream_band´); the title then drops the`
- 455: `/// (LarpCity PR #5691.)`
- 475: `/// (LarpCity PR #5691.)`
- 508: `/// (LarpCity PR #5691.)`
- 523: `/// (LarpCity PR #5691.)`
- 544: `/// Frames in a row past the card's budget per raise (Tequila v0.4.4 Wave C):`
- 750: `// The WDDM spill guard (after larp-more-better v0.6.3, GPL-3.0-or-later).`
- 777: `/// smaller overrun waits as before (Tequila v0.4.4 Wave C).`
- 870: `/// After larp-more-better v0.8.1 (GPL-3.0-or-later).`
- 1066: `/// (LarpCity PR #5691: compaction cadence hook.)`
- 1125: `/// (LarpCity PR #5691.)`
- 1169: `/// (LarpCity PR #5691.)`
- 1315: `/// (LarpCity PR #5691.)`
- 1724: `// Idle heap rollback (Tequila v0.4.4 Wave D).`
- 2600: `// (LarpCity PR #5691: the margin is a thirty-second now.)`
- 2622: `// LarpCity PR #5691: the streaming pressure.`
- 3393: `/// Tequila 0.4.3 invariant: alias pools are shared only under 10 GiB, on`

## `crates/wool-gpu/src/copyback.rs`

- 81: `// Ported in spirit from larp-more-better v0.6.3's tail recording`

## `crates/wool-gpu/src/copyslab.rs`

- 1: `// Adapted from larp-more-better v0.6.3 (GPL-3.0-or-later).`

## `crates/wool-gpu/src/cullfirst.rs`

- 67: `/// made ([´shadow_wait´]). Ported from larp-more-better v0.6.3 ´cullfirst.rs´.`

## `crates/wool-gpu/src/culltrace.rs`

- 3: `//! than the title asked that second, by reason. Tequila WP-B (pop-in): the`

## `crates/wool-gpu/src/descriptor.rs`

- 855: `/// default 2,097,152 (after larp-more-better v0.6.3, GPL-3.0-or-later).`
- 1198: `// on, after larp-more-better v0.6.3). Read once, so every shape in a run`
- 1311: `// ´LARP_PLACED_WORDS_FAST´ (default on; larp-more-better v0.7.0's name`
- 1541: `/// Clock / second chance (after larp-more-better v0.6.3,`

## `crates/wool-gpu/src/directslab.rs`

- 1: `// Adapted from larp-more-better v0.6.3 and VODKA v0.8.0 (GPL-3.0-or-later).`

## `crates/wool-gpu/src/dlss.rs`

- 5: `//! ´amd_fidelityfx_loader_xbox.dll´; ´apps/larp´ puts [´create_context´],`
- 14: `//! only on a Series S; ´apps/larp´ detours its pick, after [´prepare´]`
- 60: `// Adapted from larp-more-better v0.7.0, GPL-3.0-or-later.`
- 386: `// Tequila 94e3ef8: the first samplers can precede the first dispatch.`
- 476: `/// side's lights). Ported from larp-more-better v0.6.3 (GPL-3.0-or-later).`
- 531: `/// (larp-more-better v0.6.3, GPL-3.0-or-later; [´preset_by_card´]).`
- 962: `/// larp-more-better v0.6.3 (GPL-3.0-or-later).`
- 2580: `/// larp-more-better v0.6.3 (GPL-3.0-or-later).`
- 2600: `// Tequila 94e3ef8: RR can first succeed well after dispatch one. Prepare`
- 2719: `/// with every non-finite value replaced (larp-more-better v0.6.3,`
- 2827: `// Adapted from ZerefDragnee1l's LarpCity #1558. The title can leave the`
- 3159: `// Tequila 0.4.3: DLSS reads clean copies of the colour and the motion`
- 3247: `// Tequila 0.4.4: a refused RR request stays refused until the request`
- 3291: `// Tequila has no camera hook: a frame without any camera still goes to Ray`
- 3623: `// The pass Tequila reads the title's view from (´rrhit::RESOLVE´) does not run under Beer:`

## `crates/wool-gpu/src/dlssfg.rs`

- 28: `//!   (through what ´apps/larp´ set with [´set_camera_source´]);`
- 1474: `/// excess, not half (larp-more-better v0.6.3, GPL-3.0-or-later, after AMER`
- 2508: `/// the default now does. Ported from larp-more-better v0.6.3`
- 2553: `// Adapted from VODKA a73b329eb (there from larp-more-better v0.8.0), GPL-3.0-or-later.`
- 2606: `/// not HDR (larp-more-better v0.6.3, GPL-3.0-or-later). Streamline sets the`
- 3235: `// presented. Tequila: no estimate from the requested count after a re-arm`
- 3368: `/// timeout sleeps to). Ported from larp-more-better v0.6.3`

## `crates/wool-gpu/src/draw.rs`

- 277: `/// (Adapted from larp-more-better v0.6.1, GPL-3.0-or-later.)`
- 316: `// adapted from larp-more-better v0.6.3 (draw.rs ´run_uber´, ´record_uber´,`
- 809: `// LMB v0.6.3 (GPL-3.0-or-later). Tequila has per-table write counters`
- 1212: `/// ´HostList::id´ for which ´kept_ptrs´, ´noted_pipelines´, and ´kept_unk´ apply (´larpcity/larp#4234´).`
- 2037: `// (´LARP_DESC_BATCH_32´, as larp-more-better v0.7.0 names it).`
- 5541: `/// larp-more-better v0.6.1 (´draw.rs´, GPL-3.0-or-later).`
- 5548: `/// off). Adapted from larp-more-better v0.6.3 (´draw.rs´ ´fast_heap_pass´,`
- 5965: `/// off). Adapted from larp-more-better v0.6.3 (´draw.rs´`
- 8449: `// (VODKA v0.7.7 also tracks a per-list RTAS write epoch; Tequila's`
- 11700: `// ´LARP_CONST_RAW_SRV_CACHE´ (default on, larp-more-better v0.7.0's`
- 13141: `// ´LARP_W4_STAGE_ELIDE´ (larp-more-better v0.6.3 w4,`
- 15626: `/// larp-more-better v0.6.1 (´draw.rs´, #100, GPL-3.0-or-later).`
- 19140: `/// ´LARP_FAST_HEAP_PASS´ (adapted from larp-more-better v0.6.3,`
- 19280: `/// ´LARP_HEAP_HELD_SNAP´ (adapted from larp-more-better v0.6.3,`

## `crates/wool-gpu/src/drivercache.rs`

- 340: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`

## `crates/wool-gpu/src/ffx.rs`

- 259: `/// Ported from larp-more-better v0.6.3 (GPL-3.0-or-later, ´ffx::attempts´).`

## `crates/wool-gpu/src/fillclose.rs`

- 52: `// Adapted from SnakeD's larpcity/larp #5409 (07309a08, GPL-3.0-or-later).`

## `crates/wool-gpu/src/frame.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later.`
- 18: `//! window is in the background. Both ported from ´larp-more-better v0.6.3´`
- 300: `/// larp-more-better v0.6.3, GPL-3.0-or-later). Shortens the software clock`
- 435: `/// One clock per event kind (Tequila: per-kind absolute deadlines).`

## `crates/wool-gpu/src/framewarp.hlsl`

- 1: `// Adapted from larp-more-better v0.6.3 (GPL-3.0-or-later).`

## `crates/wool-gpu/src/framewarp.rs`

- 8: `//! - Native compute, pose fixes and Ada support adapted from larp-more-better`
- 128: `/// (it is not shipped with Tequila): one message for both, at most the`
- 2230: `// Native compute passes adapted from larp-more-better v0.6.3 (GPL-3.0-or-later).`
- 2670: `/// Tequila normally draws the HUD planes after this pass, so it has no`

## `crates/wool-gpu/src/fsr.rs`

- 400: `/// from larp-more-better v0.6.3, GPL-3.0-or-later, ´fsr.rs´):`

## `crates/wool-gpu/src/fsrfg.rs`

- 263: `/// picture dimensions and format (adapted from larp-more-better v0.6.3,`
- 427: `// larp-more-better v0.6.3, GPL-3.0-or-later): rests in COPY_DEST,`

## `crates/wool-gpu/src/hdr.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later.`
- 283: `// Adapted from larp-more-better v0.7.0, GPL-3.0-or-later (862f596).`

## `crates/wool-gpu/src/heapahead.rs`

- 1: `//! Ahead-of-frame view-heap buffer refreshes, adapted from larp-more-better`
- 2: `//! v0.6.3 (GPL-3.0-or-later). Off by default since Tequila 0.4.3 (it showed`

## `crates/wool-gpu/src/heapfeed.rs`

- 259: `for this build (´apps/larp´ ´heap_events´)",`
- 451: `/// does. Tequila keeps graphics scatter opt-in (´1´/´on´/´true´/´yes´), so`
- 1139: `/// adapted from larp-more-better v0.6.3, GPL-3.0-or-later) into this`
- 1670: `// Shards (larpcity/larp#3859). Each title thread announces through one shard`
- 1679: `/// from larp-more-better v0.6.3, GPL-3.0-or-later): each with its own`
- 1947: `// Tequila v0.2.0 (#669). When the newest write covers this entire`
- 2883: `/// First fill adapted from ka1qux/clancy-larp 25f21397. The caller owns`

## `crates/wool-gpu/src/heaps.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`
- 83: `/// fixed-heap sizing of LarpCity PR #5692 (commit ´15e0c686´), without the`
- 154: `/// of [´FIXED_TILE_HEAP´] apart from the buffers a frame makes (LarpCity`
- 189: `/// (LarpCity PR #5691.)`
- 196: `/// (LarpCity PR #5691.)`
- 208: `/// (LarpCity PR #5691.)`
- 219: `// Isolate the buffer part of iguessrob's LarpCity #4574, following Fr4nzz's`
- 439: `// Adapted from larp-more-better v0.7.0, GPL-3.0-or-later (PR #219).`
- 474: `// Adapted from iPixzl/larp's upload burst handling. Keep VODKA's`
- 487: `/// around every zoom (Tequila 0.3.0 feedback).`
- 3141: `/// move) go to heaps of their own of [´FIXED_TILE_HEAP´] (LarpCity #5692, ´15e0c686´).`

## `crates/wool-gpu/src/host.rs`

- 448: `// Adapted from VGLALALA/vodka-rdna b6572d08, via iceboerg00/larp-amd`
- 628: `/// on; adapted from larp-more-better v0.6.3, GPL-3.0-or-later) and a`
- 703: `/// AMD's, whose SDMA queues hung on them, 0x887A0006, in larp-more-better).`
- 1082: `/// (LarpCity #1162, Kelvaroq 0091/0099). Opt in with a positive MiB`
- 2262: `// Scheduling and hitch counters adapted from recompdev/tequila v0.1.0`
- 2744: `"Tequila requires Direct3D 12 enhanced barriers (0x887A0004).".into(),`
- 2745: `code => format!("Tequila could not initialize Direct3D 12 (0x{code:08X})."),`
- 2787: `assert_eq!(required, Err("Tequila could not initialize Direct3D 12 (0x80004005)."));`
- 2793: `assert_eq!(unsupported.startup_message(), "Tequila could not initialize Direct3D 12 (0x887A0004).");`
- 2795: `assert_eq!(unsupported.startup_message(), "Tequila requires Direct3D 12 enhanced barriers (0x887A0004).");`
- 2831: `[(true, Ok(&42)), (false, Err("Tequila could not initialize Direct3D 12 (0x80004005)."))]`
- 3410: `// Before anything else has a static sampler (larpcity/larp #1858 + #3431).`
- 3413: `// by default on NVIDIA only (adapted from larp-more-better v0.6.3, GPL-3.0-or-later):`
- 4517: `/// from larp-more-better v0.6.3 (GPL-3.0-or-later): the depth-plane pass`
- 6104: `/// (adapted from larp-more-better v0.6.3, GPL-3.0-or-later).`
- 7331: `/// Only GPU work is joined (Xyzstk, larpcity/larp#3392). Each CardRange`
- 7579: `/// Adapted from larp-more-better v0.8.1 (Beer, GPL-3.0-or-later).`
- 7737: `/// adapted from larp-more-better v0.6.3's Loom C60, GPL-3.0-or-later): the`
- 8906: `/// Tequila keeps it opt-in: the Whiskey analysis ranks narrowed queue waits`
- 10042: `/// Ported in spirit from larp-more-better v0.6.3 ´RefreshPrep´ /`
- 10870: `/// Xmarc / @recompdev). Set ´LARP_MMCSS_RELAY=1´ to opt into ´avrt.dll´`
- 11608: `/// larp-more-better v0.6.3 ´LARP_WDDM_BATCH´ (GPL-3.0-or-later).`
- 12984: `// Each arena buffer once: uploads share them (larpcity/larp#5399).`
- 13031: `// Keep the Arc pointer identity used by the batch index (larpcity #4404).`
- 13268: `// Each arena buffer once: uploads share them (larpcity/larp#5399).`
- 16091: `// likewise ahead of the lists (larpcity/larp#5693).`
- 17298: `// (´Batch::prepare_flush´, larp-more-better v0.7.0, GPL-3.0-or-later).`
- 17644: `/// submitted one where given. Adapted from larp-more-better v0.8.1`
- 17679: `#[allow(dead_code)] // Beer RR: used by the surface guide layers, not wired in Tequila`
- 18554: `/// (default on; adapted from larp-more-better v0.6.3, GPL-3.0-or-later):`
- 19908: `// (at submission too in larp-more-better v0.8.0 b72e757,`
- 21071: `/// Adapted from larp-more-better v0.6.3 (GPL-3.0-or-later).`
- 22806: `/// (larpcity/larp#5693).`
- 23185: `/// its caller maps (´crate::poolheap::map´) (larpcity/larp#5693).`
- 23256: `/// copy (´LARP_HEAP_DIRECT=1´, ´crate::heapfeed´; LarpCity #5707). ´None´`
- 26626: `/// once (larpcity/larp#5399).`
- 26649: `/// itself is unchanged (larpcity/larp#5399).`

## `crates/wool-gpu/src/hudless.rs`

- 11: `//! Ported from ´larp-more-better v0.6.3´ (GPL-3.0-or-later), adapted to`

## `crates/wool-gpu/src/indirect.rs`

- 600: `/// Tequila default for [´headroom´] since 0.3.0 (the extended draw distance).`
- 605: `/// ([´RECORD_WORK´]) times 2^N. Tequila WP-B: with an extended draw`
- 895: `/// 1-RPP shadow passes past the original eleven come from tequila-smooth`
- 1065: `/// shadow9owo's iceboerg00/larp-amd#873 (82e580c). Keep sorted by hash.`
- 1067: `/// (tequila-smooth Wave 12E): they are executed in parts instead.`
- 2127: `// Adapted from larpcity/larp via KleynArt's #601. Read the real clamp`

## `crates/wool-gpu/src/keptagain.rs`

- 2: `//! ported from larp-more-better v0.6.3 (GPL-3.0-or-later).`

## `crates/wool-gpu/src/lib.rs`

- 67: `// not wired in Tequila, so parts of the module stay unused.`

## `crates/wool-gpu/src/list.rs`

- 3152: `/// every draw or dispatch (´larpcity/larp#6453´).`

## `crates/wool-gpu/src/memory.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`

## `crates/wool-gpu/src/mip_bias.rs`

- 15: `//!   own bias is not already negative (no stacking on a title bias; Tequila).`
- 29: `//! from their original words (larp-more-better v0.6.3, GPL-3.0-or-later).`
- 82: `/// The mode when ´LARP_MIP_BIAS´ is unset or empty: Tequila's own`
- 157: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later (#4160).`

## `crates/wool-gpu/src/mips.rs`

- 6: `//! so are replaced whole (´apps/larp´ ´mips.rs´) and ask this module for a`
- 485: `/// asks for a burst of finer levels at once (Tequila 0.3.0 feedback): 16 MiB`
- 847: `// Fast empty drain adapted from larp-more-better v0.6.1 (1ba3715,`
- 972: `/// Adapted from larp-more-better v0.6.3 (GPL-3.0-or-later). The local`
- 1236: `// does not stall on D3D12MA::CreateResource (larpcity #3092).`
- 1393: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`
- 1956: `/// Adapted from larpcity/larp#5698, including VODKA's GPU detile ops.`
- 2141: `/// Adapted from LMB (larp-more-better) v0.6.3 ´crates/larp-gpu/src/mips.rs´`
- 2152: `/// Adapted from LMB (larp-more-better) v0.6.3 (GPL-3.0-or-later).`
- 2597: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`
- 3545: `/// Adapted from larp-more-better v0.7.0, GPL-3.0-or-later.`
- 3552: `/// out count). Adapted from larp-more-better v0.7.0, GPL-3.0-or-later.`
- 3568: `/// Adapted from larp-more-better v0.7.0, GPL-3.0-or-later.`
- 3614: `// RAM and commit. Leave Tequila's smaller-card defaults and overrides alone.`
- 3682: `/// Tequila 0.3.0 feedback (ADS FOV-zoom mip thrashing): the default limit`
- 3813: `/// Adapted from LMB (larp-more-better) v0.6.3 (GPL-3.0-or-later).`
- 3895: `/// larpcity #3035): avoids acquiring the global ´MIPS´ mutex on every split`
- 3897: `/// and only walk their heaps under memory pressure (LarpCity PR #5691).`
- 3960: `// Compaction. (LarpCity PR #5691.)`
- 4381: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`
- 5004: `/// submitted (larpcity/larp#5698). G3 (VODKA v0.7.7 ´c4a948a´): never wait`
- 6888: `/// Tequila 0.3.0 feedback: ADS zoom thrashed the 512 MiB cache on 16 GB`

## `crates/wool-gpu/src/nvapi.rs`

- 2: `//! Adapted from larp-more-better v0.6.3 (GPL-3.0-or-later).`
- 120: `// Placement check adapted from larp-more-better v0.8.0 (GPL-3.0-or-later).`

## `crates/wool-gpu/src/nvprofile.rs`

- 10: `//! NVIDIA Profile Inspector. Ported from larp-more-better v0.8.0`
- 11: `//! ´apps/larp/src/nvprofile.rs´ (GPL-3.0-or-later), this also isolates the`
- 857: `assert_eq!(normalize_dxcache_dir("c:/fixture/larp/dxcache").unwrap(), (r"C:\fixture\larp\dxcache".to_owned(), 'C'));`

## `crates/wool-gpu/src/overlay.rs`

- 184: `/// Cached Tequila F10 layout for exact pointer / FOV slider hit-testing.`
- 405: `/// What a click at ´cursor´ lands on in the Tequila settings menu.`
- 731: `/// Hardware alpha-blending pass for translucent Tequila glassmorphism panels:`
- 824: `.inspect_err(|e| tracing::warn!(error = %e, "overlay: no blend pass, drawing Tequila menu solid"))`
- 1023: `/// Last telemetry epoch painted onto the Tequila F10 menu header.`
- 1096: `/// A picture of the Tequila F10 menu painted off the present: neither its`
- 1138: `.name("tequila-menu-paint".to_owned())`
- 2339: `assert_eq!(OverlayPalette::parse("tequila"), OverlayPalette::SUNSET);`

## `crates/wool-gpu/src/ownedslab.rs`

- 65: `//! **Best fit and the sweep** (VODKA v0.8.0 ´ownedslab.rs´, larp-more-better`
- 76: `//! **4 MiB card heaps on every card** (Tequila v0.4.4 Wave C; VODKA v0.7.7`
- 80: `//! 1,500 MB on 16 GB cards against 759 MB in Tequila v0.4.0, whose card heaps`
- 109: `// Adapted from larp-more-better v0.7.0, GPL-3.0-or-later (PR #219):`
- 128: `/// share one (larp-more-better v0.7.0 PR #219, GPL-3.0-or-later).`
- 516: `/// Adapted from VODKA #1644 (larpcity/larp #6276, VictoryX-dev/Revive #110).`
- 988: `/// Adapted from larpcity/larp#5400. Retain the heap on the resource`

## `crates/wool-gpu/src/pacing.rs`

- 1: `//! Adapted from larp-more-better v0.6.3 (GPL-3.0-or-later).`
- 700: `/// Adapted from larp-more-better v0.8.0 (GPL-3.0-or-later).`

## `crates/wool-gpu/src/pager.rs`

- 9: `//! front end replaces the pager's entry points whole (´apps/larp´`
- 104: `// Adapted from ExzoTikStyle's larpcity/larp#6758. This replaces the`
- 686: `/// streaming headroom in dense districts. Adapted from larp-more-better`
- 820: `// larp-more-better v0.6.3, GPL-3.0-or-later).`
- 1152: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`
- 1956: `/// title's pager lock (´larpcity/larp#3746´).`
- 2213: `/// Keep the short burst and yield from RussianSanta12's larpcity/larp#6659.`
- 2607: `// (LarpCity PR #5691.)`
- 3054: `// (LarpCity PR #5691: the elastic budget.)`

## `crates/wool-gpu/src/pagetable.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`
- 2: `// Adapted from larp-more-better v0.6.3, GPL-3.0-or-later`
- 465: `// Adapted from larp-more-better v0.7.0, GPL-3.0-or-later (PR #219).`

## `crates/wool-gpu/src/perf_flags.rs`

- 6: `//! ([´opt_in´]): ´larp-more-better v0.6.3´ (GPL-3.0-or-later,`
- 7: `//! ´crates/larp-gpu/src/perf_flags.rs´) found ´LARP_HEAP_PASS_CLAIM´,`
- 208: `/// ´yes´, with or without frame generation (´larp-more-better v0.6.3´,`
- 393: `/// from ´larp-more-better v0.6.3´ (GPL-3.0-or-later).`

## `crates/wool-gpu/src/pieces.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`
- 16: `//! (´apps/larp´ ´pieces.rs´): a buffer whose memory lies in the arena`
- 244: `// apps/larp::pieces::install checks the complete retail BLAKE3 and`

## `crates/wool-gpu/src/pipeline.rs`

- 95: `/// Adapted from larp-more-better v0.8.1 (Beer, GPL-3.0-or-later).`
- 744: `#[allow(dead_code)] // Beer RR: read by the raw hot swap, not ported to Tequila`
- 1333: `/// ´LARP_QUAD_PREWARM´ (Tequila default ´masked´; ´0´/´off´ restores`
- 2319: `// Tequila default: masked, so the first in-world fade finds its`

## `crates/wool-gpu/src/poolheap.rs`

- 42: `//! (larpcity/larp#5693).`
- 131: `/// ([´map´]) (larpcity/larp#5693).`
- 460: `/// (larpcity/larp#5693). ´None´: it is made with memory of its own.`
- 473: `/// bytes (on 64 KiB) (larpcity/larp#5693).`
- 767: `/// Adapted from ka1qux/clancy-larp adae0edb. Even a whole-page overlap`
- 861: `/// tequila-smooth Wave 13F, GPL-3.0-or-later.`
- 953: `/// Adapted from tequila-smooth Wave 12E, after NEAT v0.2.0 0b50429,`
- 966: `/// tequila-smooth Wave 12E, after NEAT v0.2.0 0b50429, GPL-3.0-or-later.`
- 1004: `// overwritten again (Tequila 0.3.0 feedback, vs LMB v0.6.1).`
- 1036: `/// Console byte span and per-page sub-ranges (´larpcity/larp#1816´).`
- 1088: `// tiled size would only pad it (larp-more-better v0.6.1).`
- 1140: `// Issue #215 / larpcity #1816 (hasmangreg, ivorycrayon): two alias-pool members`
- 1153: `// tiles (larp-more-better v0.6.1): ´!tiled && ...´ here had left any two members`
- 1181: `// tequila-smooth Wave 13F, after NEAT c2e2353, GPL-3.0-or-later.`
- 1229: `// (larpcity/larp#5693).`
- 1392: `// on an out-of-memory refusal (larp-more-better v0.7.0,`
- 1409: `// larpcity #3789 / #4650: the pool's members are the title's render targets and`
- 1414: `// LarpCity does since v1.3.1-rc.2 (´LARP_RESIDENCY_ALIAS_POOL´, default on, ´0´`
- 1478: `/// The whole-page restriction is adapted from larp-more-better v0.6.1`
- 1581: `/// from larp-more-better v0.6.1 (´1ba3715´, GPL-3.0-or-later): Tequila's`
- 1993: `/// (´LARP_ALIAS_OVERLAP_LIMIT´: unset or anything but ´0´ is on; issue #215 / larpcity #1816).`
- 2057: `/// cards ("dirty face", RR<->SR flapping). Adapted from larp-more-better`
- 2058: `/// v0.7.0 Hotfix 1 via tequila-smooth Wave 13F, GPL-3.0-or-later.`
- 2154: `/// texture under the third tier (larpcity/larp#5693).`
- 2162: `/// still reads (Tequila 0.3.0 feedback): two ´R16G16B16A16_FLOAT´ render`
- 2599: `/// Tequila 0.3.0 feedback vs LMB v0.6.1: two members on disjoint bytes`
- 2836: `// Ported from larpcity/larp#5693.`

## `crates/wool-gpu/src/present_queue.rs`

- 7: `//! Ported from ´larp-more-better v0.6.3´ (GPL-3.0-or-later), itself from`
- 49: `/// ´larp-more-better´'s ´crate::pacing::unpaced!´.`
- 247: `/// default (´larp-more-better´ ´heaps::LOW_END´).`
- 685: `/// Whether ´format´ takes typed UAV stores on ´device´ (´larp-more-better´`
- 943: `/// an intermediate, never a UAV back buffer; ´larp-more-better´'s UAV`

## `crates/wool-gpu/src/queue.rs`

- 155: `/// off; ported from ´larp-more-better v0.6.3´, GPL-3.0-or-later): while a`
- 453: `/// Ported from LarpCity PR #5706 (GPL-3.0-or-later), adapted to VODKA's`
- 743: `// figure is the room a GPU-side title fence wait (larp-more-better`

## `crates/wool-gpu/src/queues.rs`

- 100: `tracing::info!("Tequila runtime async_work=disabled");`

## `crates/wool-gpu/src/ramtrim.rs`

- 4: `//! Ported from larp-more-better v0.8.0 ´crates/larp-gpu/src/ramtrim.rs´`

## `crates/wool-gpu/src/raw_shadows.rs`

- 5: `//! (´crates/larp-gpu/src/raw_shadows.rs´, S3 ´3693847´..´c460325´, A4 ´0b50429´).`
- 23: `//! Tequila departure (Wave 12B): the second pipelines are not made beside the host pipelines (NEAT's`
- 26: `//! per compute bind and does nothing else, so a run without Ray Reconstruction (Tequila's True Native`

## `crates/wool-gpu/src/reflex.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later.`
- 1472: `/// recompdev/tequila v0.3.0 (49973e7, GPL-3.0).`

## `crates/wool-gpu/src/renderopt.rs`

- 14: `// Opt-out render options validated on Tequila v0.2.0.`
- 35: `/// thread. Adapted from larp-more-better (GPL-3.0-or-later),`
- 50: `/// Adapted from larp-more-better v0.6.3 (GPL-3.0-or-later),`
- 388: `/// 64-object passes, 12288 objects or 64 MiB waiting (larp-more-better's`
- 389: `/// completion reaper watermarks, the object count tripled for Tequila`
- 483: `// the submitting and recording threads. (larp-more-better, GPL-3.0.)`

## `crates/wool-gpu/src/residency.rs`

- 3: `//! Paging adapted from iPixzl/larp, a0267cf. Bounded paging waits,`
- 5: `//! larp-more-better v0.6.1 (´residency.rs´, GPL-3.0-or-later).`
- 6: `//! Committed texture tiers adapted from larp-more-better v0.6.3 (GPL-3.0-or-later).`

## `crates/wool-gpu/src/rootsize.rs`

- 7: `//! the bind. The front end replaces those setters (´apps/larp´`

## `crates/wool-gpu/src/rr.rs`

- 25: `// Tequila 94e3ef8 lets fades reuse guides for up to 600 frames. These`
- 570: `/// larp-more-better v0.8.1 (GPL-3.0-or-later).`

## `crates/wool-gpu/src/rrdecode.rs`

- 18: `//! Ported from larp-more-better v0.6.3 (GPL-3.0-or-later, ´crates/larp-gpu/src/rrdecode.rs´), its hit`
- 19: `//! distance fill after rickestrickster/larp's (GPL-3.0-or-later).`

## `crates/wool-gpu/src/rrhit.rs`

- 17: `//! Ported from larp-more-better v0.6.3 (GPL-3.0-or-later, ´crates/larp-gpu/src/rrhit.rs´), itself after`
- 18: `//! rickestrickster/larp v1.3.0-rr-release (GPL-3.0-or-later, ´dlssrr.rs´ ´snapshot_hit_distance´).`
- 20: `//! Tequila: the ring is also keyed by the source's format, so the single-channel hit-distance texture`
- 424: `/// Adapted from larp-more-better v0.8.1 (Beer, GPL-3.0-or-later).`

## `crates/wool-gpu/src/rt.rs`

- 410: `// Adapted from larp-more-better v0.7.0, GPL-3.0-or-later (862f596).`
- 731: `// Adapted from larp-more-better v0.6.3 (GPL-3.0-or-later): the decoded inputs,`
- 1514: `/// Adapted from @lysergia25's larpcity/larp #6204 and @dekrom's #4021.`
- 2413: `// Adapted from larp-more-better v0.6.3 (GPL-3.0-or-later). A [´Live´] was`
- 2548: `// Adapted from larp-more-better v0.7.0, GPL-3.0-or-later (862f596).`
- 3229: `// Adapted from larp-more-better v0.7.0, GPL-3.0-or-later (862f596).`
- 3935: `// Adapted from larp-more-better v0.7.0, GPL-3.0-or-later (862f596).`
- 4018: `/// most 32, ´0´ keeps none). Adapted from larp-more-better v0.6.3`
- 4118: `// Adapted from larp-more-better v0.7.0, GPL-3.0-or-later (862f596).`
- 5577: `// Adapted from larp-more-better v0.6.3 (GPL-3.0-or-later). Snapshot the`
- 6697: `/// (adapted from larp-more-better v0.6.3, GPL-3.0-or-later):`
- 6751: `/// Adapted from iceboerg00/larp-amd 5414ec2 via VGLALALA/vodka-rdna 6b35050`
- 6783: `// Tequila v0.2.0 (vaststudios, VODKA #669). Only allocate for an actual size query.`
- 8497: `/// Adapted from larp-more-better v0.6.3 (GPL-3.0-or-later).`
- 8536: `/// larp-more-better v0.6.3 (GPL-3.0-or-later). Order scratch, results`
- 9012: `// Tequila: a build's scratch over an earlier build's results, or its`
- 9848: `/// Adapted from larp-more-better v0.6.3 (GPL-3.0-or-later): with lean`
- 9941: `// (larpcity/larp#6757).`
- 10835: `// The paired geometry's indices (Tequila RT batch copies), one at a time as before.`
- 12026: `// Adapted from larp-more-better v0.6.3 (´crates/larp-gpu/src/rt.rs´: ´Refit´,`
- 12028: `// GPL-3.0-or-later), on Tequila's generation map: a top level the title`
- 12187: `/// not safe, so refits stay opt-in there. Default adapted from larp-more-better v0.6.3`
- 14445: `// Adapted from larp-more-better v0.7.0, GPL-3.0-or-later (862f596).`
- 14584: `/// Wave 6 ports from larp-more-better v0.6.3 (GPL-3.0-or-later): pooled`
- 14784: `// Adapted from larp-more-better v0.7.0, GPL-3.0-or-later (862f596).`
- 14920: `/// ´LARP_RT_TL_REFIT´ (adapted from larp-more-better v0.6.3's`
- 15088: `/// static levels). Tequila's host structures always go through the`

## `crates/wool-gpu/src/safecopy.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`
- 221: `// Adapted from larp-more-better v0.7.0, GPL-3.0-or-later.`
- 529: `/// Tracks a step's first read only for diagnostics. As in larpcity/larp#1260,`

## `crates/wool-gpu/src/sampler.rs`

- 6: `//! larp-more-better v0.6.3 (GPL-3.0-or-later).`
- 9: `//! Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later.`
- 30: `/// ones keep the title's ratio (VODKA v0.9.0 951d0324e, larp-more-better,`
- 67: `// Adapted from larp-more-better v0.7.0, GPL-3.0-or-later (862f596).`
- 121: `/// larp-more-better v0.6.3, GPL-3.0-or-later, extended to cover ordinary`
- 379: `// Tequila 94e3ef8: leave LARP_MIP_BIAS to the shared host policy.`
- 438: `/// Adapted from VODKA v0.9.0 (951d0324e) and larp-more-better, GPL-3.0-or-later.`

## `crates/wool-gpu/src/shader_cache.rs`

- 379: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later.`
- 515: `/// Adapted from larp-more-better v0.8.1 (Beer, GPL-3.0-or-later).`

## `crates/wool-gpu/src/shader_replace.rs`

- 446: `// Tequila 0.4.0 multi-GPU safety (audits/audit-gpu-vram-shaders.md). The Wave 7`
- 695: `// #939 (ly05010419, LarpCity #5603): only bypass the Blackwell workaround`
- 1235: `Using the translation. Extract the full tequila-win64.zip again (shader-replace/ included)."`
- 1258: `/// folder above stands for the same program (else the translation does: Tequila replaces neither`
- 1295: `/// Adapted from NEAT v0.2.0 (clemthohere/NEAT-Xbox-compatibility-layer), GPL-3.0-or-later. Tequila`
- 1314: `// Built into tequila.exe first (0.5.1): a release ZIP without ´raw/´ stays`

## `crates/wool-gpu/src/shadow.rs`

- 60: `/// larp-more-better v0.7.0 (GPL-3.0-or-later). Its ´holding_locked´,`
- 235: `/// Lock-free hint: true whenever ´dirty´ may be non-empty (LarpCity #5646).`
- 313: `/// Lock-free fast-path hints for [´card_dirty´] (LarpCity #5646): avoids`
- 363: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`
- 619: `/// ´active_sent´ hints (LarpCity #5646). Caller must serialize per-card`
- 660: `/// finds it set again at the next one ([´card_sweep_due´], LarpCity #5646).`
- 1063: `// Tequila v0.2.0 (#641). ´cut´ returns disjoint requests in address order,`
- 2936: `// Adapted from ExzoTikStyle's LarpCity #6291, based on ZerefDragnee1l's #3987.`
- 2996: `// card_dirty takes its lock-free O(1) fast path (LarpCity #5646).`
- 5002: `// Adapted from larp-more-better v0.7.0 (commit 862f596,`
- 5003: `// ´crates/larp-gpu/src/shadow.rs´ ´BufferTable´ / ´RADIX´ / ´RADIX_TLS´,`
- 5186: `// Adapted from larp-more-better v0.6.3 (´crates/larp-gpu/src/shadow.rs´,`
- 5371: `/// Answers a thread keeps at a time. 32 (was 16; larp-more-better v0.6.3,`
- 6362: `/// Adapted from larp-more-better v0.8.1 (Beer, GPL-3.0-or-later).`
- 6369: `/// (´crate::rrraw´). Adapted from larp-more-better v0.8.1 (Beer, GPL-3.0-or-later).`
- 7625: `/// Shared hits adapted from Jardiim's ka1qux/clancy-larp b51bd24.`
- 8508: `/// ported from LarpCity PR #5646.`
- 10323: `/// ´LARP_SHADOW_RCU´ (adapted from larp-more-better v0.6.3's ´shadow.rs´`

## `crates/wool-gpu/src/sharpen.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later.`

## `crates/wool-gpu/src/slfg.rs`

- 1: `//! Streamline recovery adapted from larp-more-better v0.8.0 (GPL-3.0-or-later).`
- 19: `/// Native Pause/Map/Settings without live preview, in addition to Tequila’s F10 menu.`
- 78: `// Keep Tequila's recovery after persistent SDK query failures and`

## `crates/wool-gpu/src/slotfree.rs`

- 300: `/// ´desc_view_pool_free´ as it was (´apps/larp´ ´hooks´), as an address;`
- 318: `/// Adapted from lemonteaau's iceboerg00/larp-amd#209 via vodka-rdna`

## `crates/wool-gpu/src/submitahead.rs`

- 8: `//! Ported from LarpCity PR #5706 (´LARP_SUBMIT_AHEAD´, GPL-3.0-or-later) and`
- 70: `//! included, as before. Adapted from larp-more-better v0.6.3's`
- 190: `/// smoothness against latency. Adapted from tequila-smooth Wave 12D, after`

## `crates/wool-gpu/src/t4.rs`

- 6: `//! Ported from larp-more-better v0.6.3 ´crates/larp-gpu/src/t4.rs´`

## `crates/wool-gpu/src/texevents.rs`

- 112: `// textures themselves (after larp-more-better v0.6.3, GPL-3.0-or-later).`
- 575: `/// its own, or not made yet). (LarpCity PR #5691.)`
- 836: `/// (LarpCity PR #5691: heap compaction.)`
- 867: `/// (LarpCity PR #5691: heap compaction.)`
- 874: `/// (LarpCity PR #5691: heap compaction.)`
- 979: `// (LarpCity PR #5691.)`
- 2465: `/// Ported from larp-more-better v0.6.1 (GPL-3.0-or-later, its A1 rotating`
- 2562: `/// (´crate::descriptor::stage::placed_mip_changed´; larp-more-better v0.6.1,`
- 4164: `/// the registry lock (larpcity/larp#5698).`
- 4221: `/// (larpcity/larp#5399).`
- 4246: `/// lock (larpcity/larp#5399).`
- 4339: `/// threads (´LARP_TEXEVENTS_OURS_ASYNC´, default on; after larp-more-better`
- 4384: `// larp-more-better v0.6.3, GPL-3.0-or-later).`
- 4737: `/// none): the detour in ´apps/larp´ ´hooks.rs´ leaves it for the`
- 6634: `/// stream-memory state, from the detours in ´apps/larp´ ´hooks.rs´`
- 8449: `// (larpcity/larp#5399)`
- 8855: `/// A1 (larp-more-better v0.6.1): passes begin past where the last one`

## `crates/wool-gpu/src/texheap.rs`

- 73: `// LarpCity PR #5691: heap compaction.`
- 166: `// Adapted from larp-more-better v0.8.0 (GPL-3.0-or-later). Keep half the`
- 383: `// reclaim and a single retry (larp-more-better v0.7.0 ´texheap.rs´,`
- 477: `/// (LarpCity PR #5691: heap compaction.)`
- 522: `/// (LarpCity PR #5691: heap compaction.)`
- 558: `/// (LarpCity PR #5691: heap compaction.)`
- 595: `/// Past the target, two blocks suffice on those cards. (LarpCity PR #5691.)`
- 606: `/// While an idle rollback runs (´crate::cardmem::idle_rollback´, Tequila`
- 808: `// LarpCity PR #5691: heap compaction.`
- 828: `// LarpCity PR #5691: heap compaction.`
- 853: `/// (LarpCity PR #5691.)`

## `crates/wool-gpu/src/titleviews.rs`

- 8: `//! Adapted from Mae McConigly and vanya890, larpcity/larp#1260 (d1393cc2).`

## `crates/wool-gpu/src/tonemap.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later.`
- 2: `// Adapted from larp-more-better v0.6.3, GPL-3.0-or-later (´crates/larp-gpu/src/tonemap.rs´).`
- 3: `// Adapted from larp-more-better v0.7.0, GPL-3.0-or-later (862f596): live vignette, brightness and peak.`

## `crates/wool-gpu/src/uber_guard.rs`

- 1: `//! Ported from larp-more-better v0.6.3 (uber_guard.rs, GPL-3.0-or-later).`

## `crates/wool-gpu/src/uber_spec.rs`

- 1: `//! Ported from larp-more-better v0.6.3 (uber_spec.rs, GPL-3.0-or-later).`

## `crates/wool-gpu/src/untile_sw4kb.hlsl`

- 1: `// Adapted from larp-more-better v0.6.3 (GPL-3.0-or-later).`

## `crates/wool-gpu/src/untile_sw4kb.rs`

- 2: `//! Adapted from larp-more-better v0.6.3 (GPL-3.0-or-later).`

## `crates/wool-gpu/src/viking_drop.rs`

- 3: `//! 8 distinct title frames, 10x ceiling). Ported from larp-more-better v0.6.3`
- 4: `//! ´crates/larp-gpu/src/viking_drop.rs´ (GPL-3.0-or-later).`

## `crates/wool-gpu/src/w4.rs`

- 3: `//! Ported from larp-more-better v0.6.3 ´crates/larp-gpu/src/w4.rs´`
- 4: `//! (GPL-3.0-or-later; Copyright (C) the larp-more-better contributors).`
- 14: `//! - ´LARP_W4_MEMO_V2´ (default off, ´1´ turns it on): larp-more-better's`
- 15: `//!   second transient table memo. Tequila's own transient table memo`

## `crates/wool-gpu/src/watch.rs`

- 910: `/// (LarpCity #5646: ´asked_any´).`
- 929: `/// guarded (LarpCity #5646: ´writes_into´, zero steady-state allocations on`
- 1007: `/// since then reads. After larp-more-better v0.8.0 (´dirty_4k_spans´).`
- 1746: `/// copy took alone (the fork larp-amd's bound, c6dc4d8c:`
- 2732: `/// next drain (after larp-more-better v0.6.3, GPL-3.0-or-later).`
- 4736: `/// (LarpCity #5646, adapted to the sharded journal + ´AHEAD´ ranges).`

## `crates/wool-gpu/src/wcdemand.rs`

- 20: `//! the lock). Adapted from larp-more-better v0.6.1 (1ba3715, GPL-3.0-or-later).`

## `crates/wool-gpu/src/cardmem/commit.rs`

- 9: `//! Adapted from larp-more-better v0.8.0 (´cardmem/commit.rs´), GPL-3.0-or-later.`

## `crates/wool-gpu/src/cardmem/trim.rs`

- 11: `//! ´LARP_VRAM_TRIM´ says, and at once on entering [´Tier::Over´] (Tequila`
- 14: `//! Adapted from larp-more-better v0.7.0 (´cardmem/trim.rs´, commit 862f596)`
- 15: `//! by way of the Tequila Wave 13F port, GPL-3.0-or-later; there adapted from`
- 18: `//! wired in Tequila, so a pass only relieves empty heaps and spare caches.`

## `crates/wool-gpu/src/cardmem/trim/rules.rs`

- 4: `//! Adapted from larp-more-better v0.7.0 (´cardmem/trim/rules.rs´, commit`

## `crates/wool-gpu/src/descriptor/host.rs`

- 134: `/// larp-more-better v0.7.0 (´slot_null_kind´), GPL-3.0-or-later.`
- 179: `/// Title slots holding buffer views (lock-free atomic bitset, ´larpcity/larp#888´).`
- 202: `/// larp-more-better v0.6.3, GPL-3.0-or-later).`
- 234: `/// slotfree holds the slot (lemonteaau's larp-amd#209 via vodka-rdna`
- 252: `// larp-more-better v0.6.1 (´descriptor/host.rs´, GPL-3.0-or-later).`
- 289: `/// where neither tells. Adapted from larp-more-better v0.7.0,`
- 384: `// larp-more-better v0.6.1 (´descriptor/host.rs´ ´PAGING_SLOTS´,`
- 855: `/// slot since the pass took the changes. Adapted from iceboerg00/larp-amd`
- 856: `/// 9fc9808c (larp-amd-refined d7f9d664, GPL-3.0), scoped to the producer.`
- 913: `/// default on; adapted from larp-more-better v0.6.3's O(ended) sweep,`
- 1188: `// t255 layout adapted from lemonteaau's iceboerg00/larp-amd#209 via`
- 4362: `// from larp-more-better v0.6.1, GPL-3.0-or-later).`
- 4895: `/// copy is made for). Adapted from larp-more-better v0.6.3`
- 5803: `// Per-list weak copy memo from larp-more-better v0.6.3 (GPL-3.0-or-later).`
- 6005: `/// Keep Tequila's upload refusal distinct from a missing mapping. Piece`

## `crates/wool-gpu/src/descriptor/stage.rs`

- 873: `/// larp-more-better v0.6.1, GPL-3.0-or-later). With v2 enabled, texture`
- 919: `/// larp-more-better v0.7.0, GPL-3.0-or-later.`
- 1004: `/// Ported from larp-more-better v0.6.1 (A1) and v0.7.0, GPL-3.0-or-later.`
- 1203: `// Adapted from larp-more-better v0.6.3, GPL-3.0-or-later.`
- 2758: `// ´LARP_W4_PLACED_SRV_CACHE´ (larp-more-better v0.6.3 w4,`
- 3805: `/// B7 (larp-more-better v0.6.1): placed texture changes are in the shared`
- 3868: `/// A1 (larp-more-better v0.6.1/v0.7.0): a change of a placed`

## `crates/wool-gpu/src/descriptor/v2_fast.rs`

- 1: `//! Adapted from larp-more-better v0.6.3 (GPL-3.0-or-later).`

## `crates/wool-gpu/src/dlss/bias_mask.rs`

- 2: `//! Inspired by ZerefDragnee1l's LarpCity #1558. VODKA normally supplies the`

## `crates/wool-gpu/src/dlss/mask_combine.rs`

- 8: `//! Adapted from larp-more-better v0.7.0 (´crates/larp-gpu/src/dlss/mask_combine.rs´,`
- 9: `//! commit 862f596), GPL-3.0-or-later. Tequila runs it only when the title hands a`

## `crates/wool-gpu/src/dlss/nr.rs`

- 17: `//! folders (larpcity/larp#3157, @Git-Uzair, @morphberry, @clshortfuse).`
- 214: `/// Tequila 0.4.3+: openNR keeps running with DLSS FG and the MFG Unlocker by`

## `crates/wool-gpu/src/dlss/sanitize.rs`

- 18: `//! Tequila 0.4.4 (ADS stutter / VRAM, Fluxer 2026-12-18):`

## `crates/wool-gpu/src/dlss/nr/runtime/caller.rs`

- 1: `//! Adapted from @Git-Uzair and @morphberry, larpcity/larp#3157 (31cad6e).`

## `crates/wool-gpu/src/dlss/nr/runtime/digest.rs`

- 3: `//! openNR 310.9.16.0 package (larpcity/larp#3157, 31cad6e).`

## `crates/wool-gpu/src/dlss/nr/runtime/direct.rs`

- 1: `//! D3D12 direct ABI from larpcity/larp#3157 (31cad6e), by @Git-Uzair`

## `crates/wool-gpu/src/draw/water.rs`

- 1: `//! Full-resolution water resolve, adapted from Nerr/larp-nerr f73e22b`

## `crates/wool-gpu/src/frame/mip_limits.rs`

- 38: `// Tequila keeps one clock per event kind, all on the same interval.`

## `crates/wool-gpu/src/framewarp/margin.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later.`

## `crates/wool-gpu/src/framewarp/mfg.rs`

- 1: `// Adapted from larp-more-better v0.6.3 (GPL-3.0-or-later).`

## `crates/wool-gpu/src/framewarp/ngx.rs`

- 1: `// Adapted from larp-more-better v0.6.3 (GPL-3.0-or-later).`
- 2: `//! Optional NGX feature 15 provider. Tequila supplies four camera matrices`

## `crates/wool-gpu/src/framewarp/pose.rs`

- 1: `// Adapted from larp-more-better v0.6.3 (GPL-3.0-or-later).`
- 2: `//! Late input and right-handed reprojection for Tequila's real-frame presenter.`
- 129: `// Tequila's third axis is the camera BACK vector.`

## `crates/wool-gpu/src/heapfeed/direct.rs`

- 1: `//! ´LARP_HEAP_DIRECT´ (automatic; LarpCity #5707, after Nipeno's`

## `crates/wool-gpu/src/heapfeed/fastcopy.rs`

- 1: `// Adapted from larp-more-better v0.6.3 (GPL-3.0-or-later).`

## `crates/wool-gpu/src/heapfeed/keep.rs`

- 1: `// Adapted from larp-more-better v0.6.3 (GPL-3.0-or-later).`

## `crates/wool-gpu/src/host/card_compare_tests.rs`

- 14: `// The two declaration densities from Xyzstk's larpcity/larp#3392.`

## `crates/wool-gpu/src/host/completion_reaper.rs`

- 4: `//! Ported from larp-more-better v0.6.3 ´crates/larp-gpu/src/host/completion_reaper.rs´`

## `crates/wool-gpu/src/host/slow_submit.rs`

- 1: `//! Slow Host::submit timing adapted from larp-more-better v0.6.3`

## `crates/wool-gpu/src/host/submit_batch.rs`

- 4: `//! [´prepend´] is ported from larp-more-better v0.6.3`
- 5: `//! ´crates/larp-gpu/src/host/submit_batch.rs´ (GPL-3.0-or-later).`

## `crates/wool-gpu/src/host/submit_workers.rs`

- 4: `//! Ported from larp-more-better v0.6.3 ´crates/larp-gpu/src/host/submit_workers.rs´`
- 6: `//! out: Tequila's texture events already make their next arena in the`

## `crates/wool-gpu/src/host/vblanks.rs`

- 2: `//! Adapted from larp-more-better v0.6.3 (GPL-3.0-or-later).`

## `crates/wool-gpu/src/list/thin.rs`

- 75: `// Default OFF in Tequila 0.5: a warm-cache A/B on a 5800X3D + RTX 4070`
- 913: `/// off). Off since "Restore Tequila 0.2 smoothness defaults" (7a6c7134); back`
- 1396: `/// Tequila rechecks takeovers every 2 ms. Accumulate only uninterrupted`
- 2730: `/// ´LARP_THIN_LARGEST_FIRST´ (default on, as in Tequila 0.2/0.3; ´0´/´off´/`
- 2755: `// Adapted from Tequila v0.2.0. Only reorder translation work, never the`

## `crates/wool-gpu/src/list/v2_bind.rs`

- 1: `//! Adapted from larp-more-better v0.6.3 (GPL-3.0-or-later).`

## `crates/wool-gpu/src/list/thin/adapt.rs`

- 4: `//! Why: testers' A/Bs of the deferral (larpcity/larp#2837) split by machine.`

## `crates/wool-gpu/src/mips/maintenance.rs`

- 1: `//! Adapted from MrHumanRebel's VODKA #947 (LarpCity #5698, 660b25f9,`
- 235: `/// Tequila (´LARP_MIP_HEAP_INDEX´, default on): rank lookup by binary search over the`
- 259: `// Tequila (´LARP_MIP_HEAP_INDEX´): indexed rank lookup over the sparse heaps.`

## `crates/wool-gpu/src/overlay/advisor.rs`

- 963: `/// for the Tequila F10 header telemetry strip.`

## `crates/wool-gpu/src/overlay/canvas.rs`

- 2: `//! rasterizer for the Tequila F10 In-Game Menu.`
- 7: `//! vector chevrons, and the geometric Tequila emblem) paired with 4×`
- 518: `/// Tequila's signature top Sunset Horizon Beam).`
- 943: `/// Original Tequila geometric sunset emblem (rounded square badge with`
- 1771: `/// Tequila's own display face, private to this process: Unbounded`

## `crates/wool-gpu/src/overlay/perf.rs`

- 353: `/// of a minute poisoned by a load. After larp-more-better (GPL-3.0-or-later).`
- 451: `/// How often the Tequila Glassmorphism HUD is painted anew (2 Hz: crisp`
- 1128: `/// Builds a structured Tequila F9 [´PerfSnapshot´] off-present on the`

## `crates/wool-gpu/src/overlay/wool_perf.rs`

- 1: `//! Tequila F9 Performance HUD.`
- 4: `//! VODKA's F9) that keeps Tequila's identity: the chrome script logo, the`
- 16: `//!   bilinearly downscaled Chrome Tequila logo are cached in a 2-slot`
- 34: `/// Embedded high-DPI Chrome Tequila script logo (´320×156´ premultiplied RGBA,`
- 35: `/// zlib-compressed from ´launcher/src/assets/tequila-logo.png´).`
- 302: `/// Tequila-harmonized high-contrast colour per VRAM pool.`
- 305: `Pool::Streamed => [0x60, 0xa5, 0xfa],          // Tequila Sky`
- 306: `Pool::Textures => [0xff, 0xb3, 0x47],          // Tequila Warm Amber`
- 567: `// Minimal Tequila F9: one translucent panel, a flowing column of sections`
- 608: `/// Computes the natural DPI + resolution-aware scale factor for the Tequila F9`
- 948: `/// The shared Tequila shell: soft shadow, translucent midnight glass, a faint`
- 1042: `/// Renders the Tequila F9 HUD sized cleanly for a live D3D12 output`
- 1194: `// "FPS" in the Tequila accent, with the real rate under it when frame`
- 1630: `// Tequila Glassmorphism Pipeline Compilation Progress HUD (Place::Top)`
- 1692: `/// Renders the minimal Tequila pipeline progress card for ´Place::Top´:`
- 1783: `// 3. Slim bar: the Tequila horizon gradient over a quiet track.`
- 1873: `/// as a small Tequila card: a status dot, a short title and the fix.`

## `crates/wool-gpu/src/overlay/wool_ui.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`
- 2: `//! Brand-new Tequila F10 In-Game Menu: Top-Bar Navigation + Glassmorphism Bento`
- 12: `//! Visual language matches Tequila's launcher (´launcher/src/tequila-ui.css´ and`
- 15: `//! Vice Sunset pink & Tequila amber accents, and full adaptation across all`
- 26: `/// Embedded high-DPI chrome Tequila script logo (´320×156´ premultiplied RGBA,`
- 27: `/// zlib-compressed from ´launcher/src/assets/tequila-logo.png´).`
- 51: `/// Logical design size of the floating Tequila F10 menu shell (before outer`
- 60: `/// Live GPU/system telemetry displayed in the Tequila F10 top bar and ribbon.`
- 557: `/// the exact painted Tequila slider!).`
- 569: `/// Interactive hit target inside the rendered Tequila F10 menu.`
- 579: `/// Computed pixel layout of the Tequila F10 menu in both canvas-local and`
- 808: `/// elements in the Tequila menu.`
- 939: `/// Paints the full Tequila F10 In-Game Menu into a premultiplied RGBA [´Canvas´]`
- 1016: `// Chrome Tequila script logo.`
- 2099: `// Right-aligned Tequila version & theme tag.`
- 2100: `let sig = draw_text!("TEQUILA v{} · {theme_name}", env!("CARGO_PKG_VERSION"));`
- 2152: `// Adapted from larp-more-better v0.7.0, GPL-3.0-or-later (862f596).`
- 2569: `/// Renders a live [´Panel´] using the Tequila Glassmorphism Bento renderer if`
- 2658: `/// Full interactive Tequila F10 menu state machine with zero work when closed.`
- 3620: `// Minimal non-menu panels must NOT be hijacked by the Tequila menu parser.`
- 3973: `"blitted chrome Tequila logo should paint visible bright pixels"`
- 3977: `/// Generates a crisp 1920x1080 PNG preview of the Tequila F10 In-Game Menu`

## `crates/wool-gpu/src/overlay/theme.rs`

- 1: `//! Theme palette and Glassmorphism design tokens for Tequila in-game overlays.`
- 3: `//! Mirrors the Tequila launcher's CSS design tokens (´launcher/src/theme.css´,`
- 4: `//! ´launcher/src/tequila-ui.css´, ´launcher/src/shell.css´), defaulting to the`
- 6: `//! & warm Tequila amber accents, ice-blue glass borders, and the Chrome-Pink-Cobalt`
- 8: `//! ´LARP_OVERLAY_THEME´ preset (´sunset´/´tequila´, ´ember´, ´obsidian´, ´paper´,`
- 29: `/// F10 Tequila settings menu, pipeline progress bar, and advisor alerts).`
- 81: `/// The Tequila launcher's default theme ("sunset").`
- 203: `"sunset" | "tequila" => Some(Self::SUNSET),`
- 294: `// Signature gradients & Tequila accents`
- 345: `// Signature Tequila Sunset: deep midnight navy glass, Vice pink/coral,`
- 346: `// Tequila warm amber, Cobalt-Sky depth, and soft ice-blue glass borders.`

## `crates/wool-gpu/src/pipeline/blobs_pack.rs`

- 2: `// Adapted from larp-more-better v0.6.3, pipeline/blobs_pack.rs.`

## `crates/wool-gpu/src/pipeline/catalog.rs`

- 2: `// Adapted from larp-more-better v0.6.3.`

## `crates/wool-gpu/src/pipeline/compiler_guard.rs`

- 1: `//! Narrow port of iceboerg00/larp-amd fdfe2bd (GPL-3.0) via`

## `crates/wool-gpu/src/pipeline/cs_canon.rs`

- 1: `//! Ported from larp-more-better v0.6.3 (cs_canon.rs, GPL-3.0-or-later).`

## `crates/wool-gpu/src/pipeline/disk.rs`

- 2: `// Adapted from larp-more-better v0.6.3, pipeline/{blobs,created}.rs.`
- 65: `// Tequila and LMB use <first two hex digits>/<remaining digits>`

## `crates/wool-gpu/src/pipeline/dual.rs`

- 1: `﻿//! Ported from larp-more-better v0.6.3 (pipeline/dual.rs, GPL-3.0-or-later).`

## `crates/wool-gpu/src/pipeline/gfx_canon.rs`

- 1: `//! Ported from larp-more-better v0.6.3 (gfx_canon.rs, GPL-3.0-or-later).`
- 64: `// Tequila's translator commonly emits 17-20 words plus promoted`

## `crates/wool-gpu/src/pipeline/host.rs`

- 88: `/// (headlight shadow acne). Adapted from larp-more-better v0.8.1 (Beer).`
- 1141: `/// Pre-cast ´IUnknown´ handles so ´State::bind´ skips COM ´QueryInterface´ per switch (´larpcity/larp#4234´).`
- 1263: `// Adapted from larp-more-better v0.8.1 (Beer, GPL-3.0-or-later).`
- 1471: `// A replaced program (MATERIAL has a Tequila replacement) keeps its`

## `crates/wool-gpu/src/pipeline/make.rs`

- 62: `/// Tequila; after VODKA 0.7.2's [´TIER_PREDICTED´].`
- 198: `// - ´all´: also every never-drawn quad variant (Tequila's default 0.3.0`
- 243: `// Tequila v0.2.0's recovery band applies only to opt-in extra PSOs. Keep`
- 2330: `// Lazy creation is Tequila's selective startup. Keep skipped creations`
- 2536: `/// Reuse the completed key only for identical inputs (mlmarcus, LarpCity #2905).`
- 3742: `/// of the front; else the front one (larpcity/larp#4434: -14% cold CPU).`
- 4398: `/// past ´steady´ exit once the hold ends (´larpcity/larp´).`
- 4522: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`

## `crates/wool-gpu/src/pipeline/manifest.rs`

- 7: `//! Ported from LarpCity (´gamingwithhomie69/larpcity´ ´pipeline/manifest.rs´,`
- 555: `// Tequila v0.4.0 runtime stability, pacing, VRAM & visual clamp switches`

## `crates/wool-gpu/src/pipeline/replaced.rs`

- 6: `//! larp-more-better v0.6.3 (´crates/larp-gpu/src/pipeline/replaced.rs´,`
- 8: `//! declared-UAV bound ([´declared_uavs´]) are Tequila's: replacements outside`
- 266: `/// Ported from larp-more-better v0.6.3: whether no binding of ´container´`

## `crates/wool-gpu/src/pipeline/roots.rs`

- 1: `﻿//! Ported from larp-more-better v0.6.3 (pipeline/roots.rs, GPL-3.0-or-later).`

## `crates/wool-gpu/src/pipeline/samplers.rs`

- 10: `//! skin (larpcity/larp #1858, #3431; gamingwithhomie/larp #1554, #1607).`
- 32: `/// (25 from larpcity/larp #1858 + 2 pixel-shader samplers from #3431).`

## `crates/wool-gpu/src/pipeline/make/hydrate.rs`

- 1: `//! Wave 6H: idle pipeline hydration, ported from larp-more-better v0.6.3`
- 2: `//! ´crates/larp-gpu/src/pipeline/make/hydrate.rs´ (GPL-3.0-or-later).`

## `crates/wool-gpu/src/resource/texture_at_cache.rs`

- 1: `//! Bounded per-thread lookup adapted from Bud-Open (LarpCity #1279,`
- 2: `//! 1b3a83d589b9) via ka1qux/clancy-larp 072268e50d1a. On by default in`
- 3: `//! Tequila since 0.3.0; ´LARP_TEXTURE_AT_CACHE=0´ (or ´off´/´false´) turns it off.`

## `crates/wool-gpu/src/rr/convert.rs`

- 8: `//!   and wherever no snapshot was taken ([´crate::rrdecode´]; larp-more-better v0.6.3, GPL-3.0-or-later)`
- 934: `// Bits 2 and 3 already describe Tequila's depth-aware hit filter.`

## `crates/wool-gpu/src/rr/gbuffer.rs`

- 113: `/// [´FRESH_FRAMES´] are dropped first. Ported from larp-more-better`

## `crates/wool-gpu/src/rr/water.rs`

- 23: `//! the water's is taken along as in larp-more-better v0.8.0 (´rrraw/guides/water.rs´), GPL-3.0-or-later.`

## `crates/wool-gpu/src/rrraw/state.rs`

- 2041: `/// Tequila's switch: ´LARP_RR_RAW_TITLE=beer´ alone asks for a wanted raw boot; an explicit`
- 2050: `/// Tequila's thin lists do not capture the water and glass surfaces of a frame for a deferred`
- 2055: `tracing::info!("LARP_RR_RAW_GUIDES=surfaces is not supported in Tequila; Beer runs with guides=none");`
- 2156: `// (larp-more-better turns ´LARP_RR_RT_BLEND´ off here; Tequila's host never latches`

## `crates/wool-gpu/src/rrraw/guides/surfaces.rs`

- 1345: `// Tequila keeps unscoped barriers by default (VODKA_SCOPED_BARRIERS),`

## `crates/wool-gpu/src/rt/opt.rs`

- 1: `// Adapted from larp-more-better v0.6.3 rt/opt.rs, GPL-3.0-or-later.`
- 37: `// In Tequila the replacement loader treats "0" as a folder name.`

## `crates/wool-gpu/src/rt/prebuild.rs`

- 11: `//! Adapted from VODKA v0.8.0 (´rt/prebuild.rs´) / larp-more-better v0.6.3`
- 32: `// Use Tequila's complete u32 shape key (including procedural AABBs).`

## `crates/wool-gpu/src/rt/scratch.rs`

- 1: `// Adapted from larp-more-better v0.6.3 (GPL-3.0-or-later).`

## `crates/wool-gpu/src/shadow/objdirect.rs`

- 2: `//! verified with no issue across 25+ open-world runs; LarpCity #5707, after Nipeno's`
- 7: `//! ka1qux/clancy-larp b7352bf0, retaining the cut and copy guards here.`

## `crates/wool-gpu/src/shadow/radix.rs`

- 1: `// Adapted from larp-more-better v0.7.0 (commit 862f596, ´crates/larp-gpu/src/shadow/radix.rs´),`

## `crates/wool-gpu/src/shadow/wide_small.rs`

- 1: `// Adapted from larp-more-better v0.6.3 (GPL-3.0-or-later).`

## `crates/wool-gpu/src/shadow/objdirect/watched.rs`

- 16: `//! After larp-more-better v0.8.0 (b72e757, GPL-3.0-or-later), whose uploads`

## `crates/wool-gpu/tests/v072_cache_compat.rs`

- 1: `//! Release guard for v0.7.2 (eeb86ae); in Tequila the two source digests are`
- 2: `//! Tequila's own (its translator carries its rules), pinned at the v0.7.3 sync. Run after building larp with the release DXC.`
- 107: `let src = repo().join("crates/larp-shader/src/emit");`
- 217: `let build = include_str!("../../../apps/larp/build.rs");`
- 305: `// apps/larp builds retired shaders too. Only the packager excludes them.`

## `crates/wool-hle/Cargo.toml`

- 24: `# DualSense audio haptics (´gameinput/haptics.rs´, from larpcity/larp).`

## `crates/wool-hle/src/crashguard.rs`

- 3: `//! Adapted from larp-more-better v0.6.3 (´af6892c´, GPL-3.0-or-later).`

## `crates/wool-hle/src/firstperson.rs`

- 10: `//! The hook: ´apps/larp´ ´hooks.rs´ ´first_person´.`

## `crates/wool-hle/src/joinwake.rs`

- 9: `//! Ported from larp-more-better v0.6.3 (GPL-3.0-or-later): a standalone, byte-verified`
- 16: `//! SysDependency futex (´apps/larp´ ´hooks.rs´, which detours ´Job_PoolWakeWorkers´) and`

## `crates/wool-hle/src/lib.rs`

- 14: `// Adapted from larp-more-better v0.6.3 (GPL-3.0-or-later): guards freed composite child`
- 26: `// Adapted from larp-more-better v0.6.3 (GPL-3.0-or-later): stops the title's 16-bit record-set`
- 29: `// Adapted from larp-more-better v0.8.1 (Beer, GPL-3.0-or-later): ´LARP_RR_RAW_TITLE=beer´ boot`
- 33: `// Adapted from larp-more-better v0.6.3 (GPL-3.0-or-later): always-on Q3 ray-tracing guards (NaN`
- 38: `// Ported from larpcity/larp v1.3.0 (#3179): rescues the title's spatial audio setup when the`
- 43: `// From larp-more-better v0.8.1 (GPL-3.0-or-later): the ripples and foam of small waters in order.`

## `crates/wool-hle/src/rainrange.rs`

- 19: `//! ([´read´]). The hooks: ´apps/larp´ ´hooks.rs´ ´rain_height_range´;`

## `crates/wool-hle/src/recguard.rs`

- 18: `//! Adapted from larp-more-better v0.6.3 (´af6892c´, GPL-3.0-or-later).`

## `crates/wool-hle/src/rrtitle.rs`

- 3: `//! Adapted from larp-more-better v0.8.1 (Beer, GPL-3.0-or-later), ´crates/larp-hle/src/rrtitle.rs´,`
- 39: `tracing::warn!("LARP_RR_RAW_TITLE={other}: unsupported in Tequila (beer only); leaving off");`
- 258: `/// ´route_pick´ as Tequila's ultrawide patch leaves it at any output other than 1920x1080:`

## `crates/wool-hle/src/rtultra.rs`

- 1: `//! Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later.`
- 20: `//! Tequila: ´apps/larp/src/gi_ultra.rs´ already rewrites the three Q3 remap ranges in the`
- 45: `// ´apps/larp/src/gi_ultra.rs´ repairs). Each row's +0x00 is its Screen Probes spacing.`
- 632: `// Tequila exposes the two cumulative evaluation counters through rr::status().`
- 863: `// ´apps/larp/src/gi_ultra.rs´ copies Medium's finite ranges over the Q3 remap rows`

## `crates/wool-hle/src/runtime.rs`

- 15: `/// The ´SizeOfImage´ of the image mapped at ´base´ (from larpcity/larp#1525).`

## `crates/wool-hle/src/settings.rs`

- 435: `// Read once, at the first translation; the aim vignette by ´apps/larp´ through`
- 761: `/// the file leaves the title's default (on). Known from [´load´] on; for ´apps/larp´'s choice of`
- 775: `/// ´apps/larp´'s patch before the title runs.`
- 791: `/// ´apps/larp´'s patch before the title runs, without which they vanish.`
- 803: `/// Set once ´apps/larp´'s tree patch is in: the settings may go above the`
- 1044: `/// Tequila's default draw distance scale (´1.0´ = ´100%´, the title's own distances,`
- 1045: `/// matching VODKA v0.7.7, LMB v0.6.3, and Tequila 0.2). Users and presets can still`
- 1056: `// Visual safety clamps adapted from larp-more-better v0.6.3 (GPL-3.0-or-later).`
- 1248: `/// reflection quality there. Adapted from larp-more-better v0.8.1 (Beer, GPL-3.0-or-later).`
- 1336: `/// Called by ´apps/larp::subrender´ after it expands recording workers past 5`
- 1405: `/// before the title divides its distances by it. Held as larp-more-better v0.8.1`
- 1654: `/// before the title makes its back buffers (´apps/larp´ hooks'`
- 1661: `/// run (´apps/larp´ mods, before the title starts, give the question;`
- 1722: `/// ´apps/larp´ hooks' ´patch_backbuffer_budget´ made that block for a 4K`
- 1734: `/// that output expects (´apps/larp´ hooks' ´backbuffer_budget´), also for a`

## `crates/wool-hle/src/spatial_fallback.rs`

- 14: `//! Adapted from larpcity/larp v1.3.0 (#3179 and #3794).`

## `crates/wool-hle/src/water_order.rs`

- 65: `//! From larp-more-better v0.8.1 (´crates/larp-hle/src/water_order.rs´, GPL-3.0-or-later), where`

## `crates/wool-hle/src/modules/achievements.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later (862f596).`
- 272: `/// Parses LarpCity-compatible ´achievements.txt´ (´<id>\t<percent>´ per line).`
- 908: `fn larpcity_achievements_txt_auto_imports_quietly() {`

## `crates/wool-hle/src/modules/apu.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`
- 2: `// Adapted from larp-more-better v0.6.3, GPL-3.0-or-later`
- 257: `/// Signalled results done and not yet dequeued (LarpCity ´#3858´).`

## `crates/wool-hle/src/modules/audio.rs`

- 132: `// the same allocation. See AntoanBG3, larpcity/larp#2034.`
- 640: `/// Within-packet frame index for O(1) sequential XMA reads (LarpCity ´#3828´).`

## `crates/wool-hle/src/modules/dsp.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`
- 556: `// Adapted from larp-more-better v0.7.0, GPL-3.0-or-later (862f596).`
- 729: `// in the ring for the entire response (LarpCity #5132).`

## `crates/wool-hle/src/modules/dstorage.rs`

- 306: `// Background streaming I/O priority, after larp-more-better (GPL-3.0-or-later)`
- 1526: `// Reuse the lane's allocation across batches (larpcity/larp #1984).`
- 1610: `// 4 priority classes: -1=Low(0), 0=Normal(1), 1=High(2), 2=Realtime(3) (larpcity #4014).`
- 1666: `/// after larp-more-better v0.6.3, GPL-3.0-or-later): once the first world`
- 1969: `/// larp-more-better, GPL-3.0-or-later). A zero after the last removal also`
- 1988: `/// [´destinations::Destinations´] index in O(log N) (after larp-more-better`
- 2191: `/// after larp-more-better, GPL-3.0-or-later): a batch that pushed no read`
- 2240: `/// to the system while this one is written (Tequila ´LARP_DSTORAGE_PREFETCH´, on by default).`
- 2278: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`
- 3116: `// Under Tequila's urgent-first tie-break at clock == 0, put the`
- 3148: `// despite Tequila's urgent-first tie-break when clocks are equal.`
- 4450: `// Synthetic GDK vectors from @wish131400 (larpcity/larp#1855) via @SergeAx`
- 4924: `//! larpcity/larp #1544). Archive reads and decoded store hits use the same`

## `crates/wool-hle/src/modules/gameinput.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`
- 331: `/// dynamic light bar and USB PadHaptics hooks (ported from larpcity/larp`
- 342: `/// PlayStation pads (larpcity/larp#875); ´true´ when a pad was told to.`
- 693: `// Adapted from larp-more-better v0.7.0, GPL-3.0-or-later (gameinput/overlay.rs,`
- 2220: `// fallback; larpcity/larp#1525).`

## `crates/wool-hle/src/modules/placement.rs`

- 85: `//! threads are bound (after larp-more-better, GPL-3.0-or-later).`
- 91: `//! recording (larp-more-better's priority-inversion fix, GPL-3.0-or-later).`
- 312: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`
- 338: `// Wave 13B: after larp-more-better v0.7.0 Mode::NoLpe, GPL-3.0-or-later.`
- 517: `/// the rest still give the console's processors. After larp-more-better v0.7.0`
- 590: `// After larp-more-better (GPL-3.0-or-later) placement_for_topology.`
- 591: `// Outside a split, keep Tequila's protection against oversubscribing`
- 642: `// Decoupled from ´selected.bound´ (larp-more-better B4): spare E-cores`
- 777: `/// After larp-more-better v0.7.0, GPL-3.0-or-later.`
- 1156: `/// trampoline (´title + 0x2215ea0´), else ´None´. Ported from larp-more-better`
- 1202: `/// Ported from larp-more-better (GPL-3.0-or-later) ´SetThreadPriority´.`
- 1443: `/// Opt-in pending timing on this runtime. Adapted from ka1qux/clancy-larp`
- 2276: `// Wave 13B: after larp-more-better v0.7.0, GPL-3.0-or-later.`

## `crates/wool-hle/src/modules/waits.rs`

- 12: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`
- 189: `// Adapted from larp-more-better v0.7.0, GPL-3.0-or-later (PR #219).`
- 340: `// Tequila already accounts for the fast-core / L3-domain restriction.`
- 377: `// Tequila's run_phases detour is build-dependent. Reserve all eight`

## `crates/wool-hle/src/modules/xgameui.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`
- 54: `// Adapted from larp-more-better v0.7.0, GPL-3.0-or-later (862f596).`

## `crates/wool-hle/src/modules/xmem.rs`

- 39: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later (PR #219).`
- 154: `/// low 4 GiB even on a machine with ample RAM (DriifterSelf, LarpCity #736).`

## `crates/wool-hle/src/modules/xuser.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`
- 231: `// Adapted from larp-more-better v0.7.0, GPL-3.0-or-later (862f596).`
- 390: `let dir = std::env::temp_dir().join(format!("tequila-xsapi-{}", std::process::id()));`

## `crates/wool-hle/src/modules/achievements/catalog.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later (862f596).`

## `crates/wool-hle/src/modules/achievements/json.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later (862f596).`

## `crates/wool-hle/src/modules/achievements/sound.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later (862f596).`

## `crates/wool-hle/src/modules/achievements/worker.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later (862f596).`
- 85: `.name("tequila-achievements".into())`
- 282: `let dir = std::env::temp_dir().join(format!("tequila-quiet-{}", std::process::id()));`

## `crates/wool-hle/src/modules/apu/workers.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`
- 2: `// Adapted from larp-more-better v0.6.3, GPL-3.0-or-later`
- 34: `// Use LMB's logical scaling within Tequila's fast-core placement.`

## `crates/wool-hle/src/modules/dstorage/destinations.rs`

- 2: `//! indexed for the streaming pager's question (after larp-more-better v0.6.3,`

## `crates/wool-hle/src/modules/dstorage/inflate_cache.rs`

- 228: `Some(24..) => 256, // Tequila v0.2.0: RAM headroom beside PSO retention on 24-47 GB`
- 456: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`

## `crates/wool-hle/src/modules/dstorage/scratch.rs`

- 2: `//! larpcity/larp #1544). Archive reads and decoded store hits use the same`

## `crates/wool-hle/src/modules/dstorage/shield.rs`

- 6: `//! GPL-3.0-or-later. Tequila: a read counts as aged by its boost.`

## `crates/wool-hle/src/modules/files/opens.rs`

- 4: `//! Ported from larp-more-better v0.6.3 (GPL-3.0-or-later).`

## `crates/wool-hle/src/modules/gameinput/band.rs`

- 1: `// Ported from larp-more-better v0.8.1, GPL-3.0-or-later`

## `crates/wool-hle/src/modules/gameinput/feel.rs`

- 1: `// Ported from larp-more-better v0.8.1, GPL-3.0-or-later`

## `crates/wool-hle/src/modules/gameinput/haptics.rs`

- 1: `// Ported from larp-more-better v0.8.1, GPL-3.0-or-later`

## `crates/wool-hle/src/modules/gameinput/menumouse.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`

## `crates/wool-hle/src/modules/gameinput/mnk.rs`

- 1977: `// As in larpcity/larp #1579, a complete sweep takes 800 ms.`

## `crates/wool-hle/src/modules/gameinput/playstation.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`
- 260: `|| s.eq_ignore_ascii_case("tequila")`
- 1103: `/// session left the pad routed to its internal speaker — larp-more-better #163).`
- 1273: `#[allow(dead_code)] // live F10 setting in LarpCity; VODKA sets it at start`
- 2456: `// ported (VODKA's map hooks differ from LarpCity's`

## `crates/wool-hle/src/modules/gameinput/sdl.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`
- 112: `/// stand aside (larpcity/larp's docs: "Not with SDL3.dll").`

## `crates/wool-hle/src/modules/gameinput/taps.rs`

- 10: `// Ported from larpcity/larp, commit a5be5808 (GPL-3.0-or-later).`
- 302: `// From larpcity/larp#3596 (mihalij).`
- 321: `// From the review of larpcity/larp#3364 (byburak3525): a keyboard tap at`

## `crates/wool-hle/src/modules/gameinput/xbox_led.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`
- 737: `assert_eq!(mode(Some("Tequila"), legacy), OVERRIDE | 0xf330d9);`

## `crates/wool-hle/src/modules/xmem/placeholder_tests/wine_sentinel.rs`

- 2: `// Adapted from jfm1894, larpcity/larp #6330, 5cd31811882b24fa6d38fa0741f84838d44297f3.`
- 4: `// https://github.com/jfm1894/larp/blob/5cd31811882b24fa6d38fa0741f84838d44297f3/crates/larp-hle/src/modules/xmem.rs#L2658-L2740`

## `crates/wool-hle/src/settings/menu.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`
- 152: `// Adapted from larp-more-better v0.7.0, GPL-3.0-or-later (862f596).`

## `crates/wool-loader/src/console_insn.rs`

- 27: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`
- 445: `/// How many reads of an ´Answers´ slot before re-checking Windows (larpcity #4362).`
- 1228: `/// (´larpcity/larp#4648´).`

## `crates/wool-loader/src/detour.rs`

- 278: `/// (From larp-more-better v0.8.1, GPL-3.0-or-later.)`

## `crates/wool-loader/src/tls.rs`

- 3: `//! Adapted from larp-more-better v0.6.3, GPL-3.0-or-later.`
- 110: `/// wrote there. Adapted from larp-more-better v0.8.1 (Beer, GPL-3.0-or-later).`
- 505: `// Fast path: keep Tequila's direct thunk patching when neither optimization is enabled.`
- 1275: `/// Tequila sends PROCESS_ATTACH on title-main and THREAD_ATTACH on workers.`

## `crates/wool-loader/src/console_insn/insertq_thunk.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`
- 2: `// Ported to Tequila in Wave 13B: ´configure´ runs from ´patch_clzero_loops´`

## `crates/wool-modman/Cargo.toml`

- 3: `description = "Tequila's mods folder: list, enable, disable, add, remove and order mods (engine, launcher and tequila-mods)"`
- 15: `name = "tequila-mods"`

## `crates/wool-modman/src/lib.rs`

- 1: `//! Tequila's mods folder: what is in it, and the few file moves that manage it.`
- 2: `//! The engine, the launcher and ´tequila-mods´ all go through this crate, so`
- 6: `//! Inside ´mods\´ beside ´tequila.exe´:`
- 60: `where Tequila never writes; keep tequila.exe and its mods in a \`
- 101: `"{} is a link or junction; Tequila does not write through links",`

## `crates/wool-modman/src/main.rs`

- 1: `//! ´tequila-mods´: manages the ´mods´ folder beside it from the command line.`
- 9: `tequila-mods [--dir <mods folder>] <command>`
- 20: `The default folder is 'mods' beside tequila-mods.exe. Changes apply the next`
- 195: `let root = std::env::temp_dir().join(format!("tequila-mods-cli-{}", std::process::id()));`

## `crates/wool-opus/build.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`

## `crates/wool-opus/src/lib.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`

## `crates/wool-opus/src/silk_fir_avx2.h`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later`

## `crates/wool-pipeline/src/packfile.rs`

- 2: `// Adapted from larp-more-better v0.6.3.`

## `crates/wool-recomp/Cargo.toml`

- 1: `# Adapted from larp-more-better v0.6.3 (crates/larp-recomp), GPL-3.0-or-later.`

## `crates/wool-recomp/src/alloc.rs`

- 1: `// Adapted from larp-more-better v0.6.3 (crates/larp-recomp/src/alloc.rs), GPL-3.0-or-later.`
- 533: `// NOTE: ´FLUSH_CPU_CACHE_CLWB_RVA´ (´0x4e4b670´) is owned by ´apps/larp/src/heap_events.rs´`
- 535: `// is owned by ´apps/larp/src/hooks.rs::video_planes´ (´texevents´). Both are intentionally`

## `crates/wool-recomp/src/core_rt.rs`

- 1: `// Adapted from larp-more-better v0.6.3 (crates/larp-recomp/src/core_rt.rs), GPL-3.0-or-later.`

## `crates/wool-recomp/src/jobs.rs`

- 1: `// Adapted from larp-more-better v0.6.3 (crates/larp-recomp/src/jobs.rs), GPL-3.0-or-later.`

## `crates/wool-recomp/src/lib.rs`

- 1: `// Adapted from larp-more-better v0.6.3 (crates/larp-recomp/src/lib.rs), GPL-3.0-or-later.`
- 8: `//! functions whole with clean-room Rust implementations. In Tequila the loader`

## `crates/wool-recomp/src/lod.rs`

- 1: `// Adapted from larp-more-better v0.6.3 (crates/larp-recomp/src/lod.rs), GPL-3.0-or-later.`

## `crates/wool-recomp/src/lookup.rs`

- 1: `// Adapted from larp-more-better v0.6.3 (crates/larp-recomp/src/lookup.rs), GPL-3.0-or-later.`

## `crates/wool-recomp/src/mem.rs`

- 1: `// Adapted from larp-more-better v0.6.3 (crates/larp-recomp/src/mem.rs), GPL-3.0-or-later.`
- 47: `/// Callbacks into ´larp-gpu::recomp_mem´ passed from ´apps/larp´.`
- 106: `// SAFETY: registered by ´apps/larp´ as ´OnAllocFn´ living for ´'static´.`

## `crates/wool-recomp/src/render.rs`

- 1: `// Adapted from larp-more-better v0.6.3 (crates/larp-recomp/src/render.rs), GPL-3.0-or-later.`

## `crates/wool-recomp/src/ring.rs`

- 1: `// Adapted from larp-more-better v0.6.3 (crates/larp-recomp/src/ring.rs), GPL-3.0-or-later.`

## `crates/wool-recomp/src/spatial.rs`

- 1: `// Adapted from larp-more-better v0.6.3 (crates/larp-recomp/src/spatial.rs), GPL-3.0-or-later.`

## `crates/wool-recomp/src/stream_gc.rs`

- 1: `// Adapted from larp-more-better v0.6.3 (crates/larp-recomp/src/stream_gc.rs), GPL-3.0-or-later.`

## `crates/wool-recomp/src/sync.rs`

- 1: `// Adapted from larp-more-better v0.6.3 (crates/larp-recomp/src/sync.rs), GPL-3.0-or-later.`

## `crates/wool-recomp/src/tables.rs`

- 1: `// Adapted from larp-more-better v0.6.3 (crates/larp-recomp/src/tables.rs), GPL-3.0-or-later.`

## `crates/wool-recomp/src/tupdate.rs`

- 1: `// Adapted from larp-more-better v0.6.3 + v0.7.0 (862f596) (crates/larp-recomp/src/tupdate.rs), GPL-3.0-or-later.`
- 103: `/// ´larp_loader::patch´ here; in Tequila the loader passes it in, since the`
- 348: `/// Stand-in for the loader's ´patch´ (Tequila injects it): writes ´new´`
- 562: `// Tequila's sync.rs has no TARGET_RANGES table: its public detour`

## `crates/wool-shader/src/ir.rs`

- 1039: `/// Adapted from larp-more-better (GPL-3.0-or-later), #67 and #88.`

## `crates/wool-shader/src/lib.rs`

- 64: `/// rebuild that changed no file here keeps them (the fork larp-amd,`
- 244: `// Native 4K FPS Wave 1 compiler passes (ports from larp-more-better v0.6.1, GPL-3.0-or-later)`
- 305: `// larp-more-better v0.6.3 CS_SortRayTiles: LDS scan behind lane loops, limits at loop exits`

## `crates/wool-shader/src/structure.rs`

- 143: `/// to the software walks ("lane conditions too large"). Ported from larp-more-better v0.6.1`

## `crates/wool-shader/src/tile_alloc.rs`

- 28: `//! GPL-3.0-or-later adaptation of larp-more-better v0.6.1 ´tile_alloc.rs´`
- 29: `//! (Wave32 tile-list allocation patch), ported to Tequila's ´gfx10´ decoder.`

## `crates/wool-shader/src/emit/abi.rs`

- 30: `/// off (Tequila's default) nothing changes. From the Tequila 0.2.0 waves`

## `crates/wool-shader/src/emit/bitcode.rs`

- 1443: `/// behind it then (´Lower::scan_through_lds_past_aborting_loops´, larp-more-better v0.7.0,`
- 2667: `/// it (´shader_cache::hash_amd_settings´). Adapted from VODKA v0.8.0 / larp-more-better`
- 3120: `/// conservatively non-finite (Tequila 0.3.0's blue-night / golden-interior NaN blowout:`

## `crates/wool-shader/src/emit/buffer_tests.rs`

- 1: `//! Synthetic Wave64 compute programs adapted from LarpCity #6131. These exercise`
- 386: `/// wave reductions behind it. Adapted from larp-more-better v0.6.3's ´lane_loop_exit_tests´`

## `crates/wool-shader/src/emit/by_hash.rs`

- 38: `// Per-shader pass vectors from larp-more-better v0.6.3 (GPL-3.0-or-later).`
- 44: `// Raw reflection siblings adapted from larp-more-better v0.8.1 (Beer, GPL-3.0-or-later).`
- 127: `// Tequila keeps this on by default (VODKA 0.7.1 ships it opt-in): it is the confirmed`
- 517: `/// ´larp-more-better´ v0.6.1 per-shader tune table entries that genuinely disable hoisting`
- 787: `// Ported from larp-more-better (GPL-3.0-or-later), PR #4426 and issue #90.`
- 809: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later.`
- 868: `/// such a write then overwrites (black sky bars and blotches on RTX 20/30/40, larp-more-better`
- 905: `/// VGLALALA/vodka-rdna 6b35050 and iceboerg00/larp-amd 526e909. This loses`
- 917: `/// (9991e29feaa26e3e) and the four tiled shadow classifiers larp-more-better v0.6.3`
- 1019: `/// Table layout ported from larp-more-better v0.6.3 (GPL-3.0-or-later).`
- 1024: `/// (larp-more-better v0.6.3 opens all ten only on that request).`
- 1030: `/// Unset (or anything else): the nine tiled shadow programs Tequila has always opened, all`
- 1034: `/// (larp-more-better v0.6.3's default).`
- 1036: `/// ´1´, ´on´ or ´true´: all ten (larp-more-better v0.6.3's opt-in).`
- 1084: `/// on NVIDIA). Ported from larp-more-better v0.6.3 (GPL-3.0-or-later), where native Windows`
- 1085: `/// NVIDIA hosts pair them; Tequila pairs them on every host (´whole.rs´).`
- 1089: `/// own by ´LARP_HAIR_SHADOWS´. Ported from larp-more-better v0.6.3 (GPL-3.0-or-later).`
- 1092: `/// CS_ShadowRenderTiledCascadesAlphaCB: the sun's tiled shadow route larp-more-better v0.6.3`
- 1103: `/// larp-more-better v0.6.3's switch of the same name does.`
- 1140: `/// The opaque RT reflection denoisers (larp-more-better v0.6.3, GPL-3.0-or-later, ´RT_OPAQUE´):`
- 1159: `// Ported from larp-more-better v0.6.3 (GPL-3.0-or-later; rickestrickster/larp v1.3.0-rr-release):`
- 1251: `/// (the PCG blur's sample count taken as zero, larp-more-better's ´bypass_rt_spatial_filter´)`
- 1325: `/// (larp-more-better v0.6.3, GPL-3.0-or-later, ´IDLE_RAW_LOADS´, ´lower::with_idle_raw_loads´`
- 1337: `/// lane's own index (larp-more-better v0.6.3, GPL-3.0-or-later, ´SNAPSHOT_LANE_READS´,`
- 1364: `// Tequila's paired and guarded shadow routes take priority over LMB's`
- 1394: `// CS_TemporalResolve2_Water. Adapted from TibixDev, iceboerg00/larp-amd #720`
- 2395: `// Ported from larp-more-better v0.6.3 (GPL-3.0-or-later): the native fix of the four tiled`
- 2551: `/// ´LARP_RR_RT_BLEND´ and the ray-tile sorts' LDS bounds (larp-more-better v0.6.3,`
- 2777: `// Beer raw reflection scope tests, adapted from larp-more-better v0.8.1`

## `crates/wool-shader/src/emit/const_fold.rs`

- 1: `//! Ported from larp-more-better v0.6.3 (const_fold.rs, GPL-3.0-or-later).`

## `crates/wool-shader/src/emit/exchanges.rs`

- 2: `// Exchanges gathered into one group barrier: ported from larp-more-better v0.6.3`
- 3: `// (´crates/larp-shader/src/emit/exchanges.rs´, GPL-3.0-or-later), adapted to this tree's`
- 14: `//! what the first still reads. That is the cross-block free-bank liveness larp-more-better`
- 635: `/// as before (larp-more-better v0.6.3): its dwords added now if the LDS array is not`
- 636: `/// declared yet and they fit, else no LDS scan at all. Adapted from larp-more-better`
- 665: `/// the wave is together again behind it. Adapted from larp-more-better v0.7.0 (862f596),`
- 682: `/// from larp-more-better v0.6.3 (GPL-3.0-or-later).`
- 999: `/// larp-more-better v0.6.3's ´console_wave_uniform´, GPL-3.0-or-later, and narrowed): a lane read`

## `crates/wool-shader/src/emit/hdr_join.rs`

- 1: `// Adapted from larp-more-better v0.6.3, GPL-3.0-or-later (´crates/larp-shader/src/emit/hdr_join.rs´).`
- 10: `//! Tequila (Wave 10E port, B-H4 ´emit/shader.rs´ wiring): a joined program binds ´b13 space50´,`

## `crates/wool-shader/src/emit/lower.rs`

- 37: `/// (´LARP_EXCHANGE_GATHER´, larp-more-better v0.6.3), a child module likewise.`
- 40: `/// ´v_perm_b32´ and ´v_movrels_b32´ lowering (´LARP_PERM_SHORT´, larp-more-better v0.6.3), a`
- 45: `/// larp-more-better v0.8.1 (GPL-3.0-or-later), a child module likewise.`
- 60: `/// Adapted from lemonteaau's iceboerg00/larp-amd#209 via vodka-rdna 1d86ea3.`
- 365: `/// dedicated handle, [´Lower::size_view_handle´]). Ported from larp-more-better v0.6.3`
- 604: `/// (larp-more-better v0.6.3 ´by_hash::DECAL_FINITE_MATH´, GPL-3.0-or-later).`
- 613: `/// bloom, corona, RT, GI, shadow-mask and decal passes audited by larp-more-better v0.6.1`
- 685: `/// one bad texel over the screen (the blue-night and golden-interior blowouts of Tequila`
- 690: `/// results (larp-more-better v0.6.1 ´by_hash::DECAL_FINITE_MATH´): ´1´ guards`
- 1288: `// Adapted from larp-more-better (GPL-3.0-or-later), #67 and #88.`
- 1431: `/// Water transmission, larp-more-better (GPL-3.0-or-later), #24.`
- 2372: `/// done going around. None with an indirect exit. Ported from larp-more-better v0.6.3`
- 2405: `/// ´by_hash::SORT_RAY_TILES´). Ported from larp-more-better v0.6.3 (GPL-3.0-or-later).`
- 2464: `// Adapted from larp-more-better v0.7.0 (862f596), GPL-3.0-or-later: single-wave Wave32`
- 2865: `/// larp-more-better v0.6.3 (GPL-3.0-or-later): the CS_SortRayTiles histogram scan`
- 2887: `/// [´scan_blocks´] go through LDS (larp-more-better v0.6.3).`
- 2898: `/// larp-more-better v0.7.0 ´862f596´, GPL-3.0-or-later), and ´CS_DepthProcessingHBO´ /`
- 2928: `/// ´all´ (or ´on´, ´1´): every compute program, as larp-more-better v0.6.3 has it.`
- 2993: `/// larp-more-better v0.6.3 (GPL-3.0-or-later).`
- 3099: `/// larp-more-better v0.6.3's ´cap_rt_temporal_resolve´ (GPL-3.0-or-later), there on the`
- 3545: `/// [´with_snapshot_lane_reads´]; ported from larp-more-better v0.6.3, GPL-3.0-or-later).`
- 4668: `/// the AMD-only forms below are on then. From larpcity/larp's AMD builds.`
- 4682: `/// VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later.`
- 4740: `/// (´0x887A0006´). From iceboerg00/larp-amd ´5d7f95f´.`
- 4764: `/// stages of a graphics pipeline (´super::shader::USER_ZERO´, LarpCity #2811); compute programs`
- 4929: `/// [´super::by_hash::idle_raw_loads´] names (larp-more-better v0.6.3, GPL-3.0-or-later), so that`
- 4939: `/// (larp-more-better v0.6.3, GPL-3.0-or-later).`
- 5677: `// larp-more-better v0.6.3 (GPL-3.0-or-later): behind a loop each lane leaves on its`
- 5690: `// larp-more-better v0.7.0 (862f596, GPL-3.0-or-later) ´LARP_F1_FAST_SCAN´: in the`
- 6349: `// (´LARP_F1_FAST_SCAN´, larp-more-better v0.7.0: with no LDS scratch, the host's wave`
- 6564: `/// Masked wave64 port from LarpCity #5857 and #5459 via lucasreis1, vodka-rdna #51.`
- 6704: `// larp-more-better v0.6.3 (GPL-3.0-or-later): a compute loop's limit at its own exit`
- 6931: `// LarpCity #6131. When lanes leave a loop independently, the two halves can`
- 8770: `/// to nearest (ported from ´larpcity/larp´ #3251).`
- 10797: `// Submerged volume partition from larp-more-better (GPL-3.0-or-later), #90.`
- 10896: `/// ´FIXED_LDS_STORES´ (adapted from larp-more-better v0.7.0, GPL-3.0-or-later): a checked`
- 13174: `// adapted from larp-more-better (GPL-3.0-or-later), #100.`
- 15218: `// The tune table's ´promo_cap´ (larp-more-better v0.6.3, GPL-3.0-or-later): at most so`
- 16645: `// it soon after (ported from ´larpcity/larp´ #3251; fixes 4x4 SSR squares).`
- 19894: `/// CS_TemporalResolve2_Water (TibixDev, iceboerg00/larp-amd #720). A miss`
- 21261: `/// larp-more-better v0.6.3 (GPL-3.0-or-later). (No ´xor´ of a compare: ´and´ or ´or´.)`
- 21880: `/// The largest exponent field [´Lower::rcp_rounded´] corrects (´larpcity/larp´ #3251).`
- 22322: `// Adapted from larp-more-better's EXECZ fixtures (GPL-3.0-or-later).`
- 23793: `/// the tune table's ´promo_cap´ (ported from larp-more-better v0.6.3, GPL-3.0-or-later).`

## `crates/wool-shader/src/emit/made.rs`

- 35: `//!   the step of a march over the lanes still marching; adapted from larp-more-better v0.7.0,`
- 562: `/// Adapted from larp-more-better v0.7.0, GPL-3.0-or-later.`
- 728: `/// the console's read gives lane 0's old register). Adapted from larp-more-better v0.7.0,`

## `crates/wool-shader/src/emit/mod.rs`

- 154: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later (RDNA#164).`
- 264: `/// Adapted from VODKA v0.8.1 ´crates/larp-shader/src/emit/key.rs´ (skuza-oss/vodka ´fca2777´,`
- 968: `/// larp-more-better v0.8.1 (Beer, GPL-3.0-or-later).`
- 1559: `/// Adapted from LarpCity #6131 and #6509. Never use a known unsafe split form on a`
- 2280: `// By hash (larp-more-better v0.6.3, GPL-3.0-or-later): the programs whose idle lanes keep`
- 2479: `// Wave 4 switches and hooks, ported from larp-more-better v0.6.3 (GPL-3.0-or-later): native`
- 2744: `// larp-more-better v0.6.3 (GPL-3.0-or-later) ´w4_switch!´ and its E3 switches. The W4 ones only`
- 2847: `/// ´LARP_GFX_STATIC_SAMPLER_ROOT´ (default on): larp-more-better's dense title-sampler`
- 2864: `// Adapted from larp-more-better v0.7.0 (862f596), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/partial_wave_tests.rs`

- 1: `// Adapted from lanjak's LarpCity #5459 tests via lucasreis1, vodka-rdna #51.`

## `crates/wool-shader/src/emit/postfx.rs`

- 2: `//! git.gtahub.st/trustno1/Darner, release v2026.12.04.01). Darner ported it from VIda`
- 4: `//! Darner's notes, and the gradient after ZiZc3's VI-Patch "No Dark Edges". The matchers are`
- 117: `/// the "dark edges" VI-Patch takes away on the PS5). In`

## `crates/wool-shader/src/emit/rayquery.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`
- 43: `// Tequila builds triangle-only BLASes. Keep this flag static on both paths.`
- 54: `/// [´ray_flags´], and with ´cull´ (´LARP_RT_OPAQUE´, on by default; ported from larp-more-better`
- 364: `/// carries none of their ALU or registers (adapted from larp-more-better v0.7.0,`

## `crates/wool-shader/src/emit/shader.rs`

- 340: `/// same rows read at an unknown row are always right. Ported from LarpCity #2811`
- 1162: `// ´LARP_W4_TABLE_SPAN´ (NVIDIA wave32, opt-in; larp-more-better v0.6.3,`
- 1193: `// (larp-more-better v0.6.3, GPL-3.0-or-later); its other modes take the fold.`

## `crates/wool-shader/src/emit/sites.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715) and v0.6.3, GPL-3.0-or-later.`
- 10: `//! loads. Tequila currently handles these through its hardware RT replacements.`
- 1223: `// Tequila keeps heap-selected acceleration structures alive only for replacement`

## `crates/wool-shader/src/emit/store_provenance.rs`

- 1: `// Ported from larp-more-better v0.6.3, GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/tile_balance.rs`

- 27: `//! GPL-3.0-or-later adaptation of larp-more-better v0.6.1 ´emit/tile_balance.rs´,`
- 28: `//! ported to Tequila's ´HwStage´ / ´NativeProgram´ / ´gfx10´ types.`

## `crates/wool-shader/src/emit/bitcode/d2.rs`

- 1: `//! Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later.`
- 23: `//! ´LDSRANGE´, D2-3 ´WAVESPLIT´) from the larp-more-better v0.6.1 sibling`
- 24: `//! fork, rewritten for Tequila's IR. Adapted from larp-more-better v0.6.3, GPL-3.0-or-later.`
- 93: `/// Tequila performs descriptor placement during the shared LICM walk, before`
- 307: `// D2-4. Adapted from larp-more-better v0.6.3, GPL-3.0-or-later.`
- 1919: `/// ´FIXED_LDS_STORES´ (adapted from larp-more-better v0.7.0, GPL-3.0-or-later): the range of`
- 2894: `// --- Wave 13D: FIXED_LDS_STORES (larp-more-better v0.7.0, GPL-3.0-or-later) ---`

## `crates/wool-shader/src/emit/bitcode/lds_preload.rs`

- 49: `//! GPL-3.0-or-later adaptation of larp-more-better v0.6.1`
- 50: `//! ´emit/bitcode/lds_preload.rs´, ported to Tequila's ´Module´ / ´Op´ IR.`

## `crates/wool-shader/src/emit/bitcode/load_vec.rs`

- 1: `//! Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later.`
- 2: `//! Raw byte-address loads. Adapted from larp-more-better v0.6.1`
- 10: `//! Adapted from larp-more-better v0.6.3, GPL-3.0-or-later.`
- 522: `// Tequila lowers shifted(off, s) to UMax(off, off+s). Only substitute`

## `crates/wool-shader/src/emit/bitcode/mesh_fold.rs`

- 1: `//! W14 mesh workgroup fold. Adapted from larp-more-better v0.6.1`
- 2: `//! (mesh_fold.rs, GPL-3.0-or-later) for Tequila's DXIL IR.`
- 685: `// Tequila's lane-pair verifier is private to that pass. Check the same`

## `crates/wool-shader/src/emit/bitcode/opt.rs`

- 1: `//! Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later.`
- 2409: `// Tequila's IR has no ´half´ type, so each lane is a zero-high`
- 7444: `/// LarpCity ´#1723´).`
- 8592: `/// unconditional chains (´a: Br(b)´ into ´a´) (´larpcity/larp#3758´).`
- 8999: `// UNREAD_QUERY_STATE_DROP (larp-more-better v0.7.0, GPL-3.0-or-later): a query state`
- 9107: `/// ´FIXED_LDS_STORES´ (adapted from larp-more-better v0.7.0, GPL-3.0-or-later): in`
- 9868: `// ´getDimensions´ index (´amdxc64´ crash, LarpCity #1723).`
- 11072: `// ´LARP_LEGACY_MUL_FAST=0´ (Tequila, from nerofrizzy's 86cb4e1)`
- 14728: `// Wave 4 (larp-more-better v0.6.3, GPL-3.0-or-later): live-range sinking,`
- 18287: `// LeagueRaINi (larp-amd#1026) and VGLALALA (vodka#1162).`

## `crates/wool-shader/src/emit/bitcode/pass.rs`

- 1: `//! Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later.`
- 4: `//! Adapted from larp-more-better v0.6.3, GPL-3.0-or-later`
- 5: `//! (´crates/larp-shader/src/emit/bitcode/pass.rs´).`
- 22: `//! ´PassConfig::resolve´), over Tequila's own switches: Tequila's driver`

## `crates/wool-shader/src/emit/bitcode/reuse.rs`

- 7: `//! larp-more-better v0.6.1 sibling fork, rewritten for Tequila's IR (its`

## `crates/wool-shader/src/emit/bitcode/structural.rs`

- 1: `//! Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later.`
- 2: `//! Adapted from larp-more-better v0.6.1 (GPL-3.0-or-later) for Tequila DXIL.`
- 37: `/// ´FIXED_LDS_STORES´ (adapted from larp-more-better v0.7.0, GPL-3.0-or-later): the`

## `crates/wool-shader/src/emit/bitcode/uniform_analysis.rs`

- 5: `//! Ported from larp-more-better v0.6.3`
- 6: `//! (´crates/larp-shader/src/emit/bitcode/uniform_analysis.rs´),`

## `crates/wool-shader/src/emit/bitcode/uniformity.rs`

- 4: `//! Ported from larp-more-better v0.6.3`
- 5: `//! (´crates/larp-shader/src/emit/bitcode/uniformity.rs´), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/bitcode/verify.rs`

- 1: `//! Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later.`
- 7: `//! Adapted from larp-more-better v0.6.3, GPL-3.0-or-later`
- 8: `//! (´crates/larp-shader/src/emit/bitcode/verify.rs´), to Tequila's IR:`
- 11: `//! ´ExactAdd´/´ExactMul´ forms, and Tequila's own side tables`
- 15: `//! Tequila's passes may leave unreached blocks behind (the writer omits`

## `crates/wool-shader/src/emit/bitcode/opt/amd_branches.rs`

- 1: `//! Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later.`
- 2: `//! Radeon driver branch workarounds. Adapted from iceboerg00/larp-amd 5414ec2`
- 3: `//! and LeagueRaINi's larp-amd #1026, via VGLALALA/vodka-rdna 6b35050 and 1d86ea3.`
- 58: `/// record search (LeagueRaINi, larp-amd#1026, VGLALALA, vodka#1162).`

## `crates/wool-shader/src/emit/bitcode/opt/bitcode_passes.rs`

- 2: `//! larp-more-better v0.6.3 ´opt/bitcode_passes.rs´ (GPL-3.0-or-later) onto`
- 3: `//! Tequila's in-tree versions, which already track several guards per use,`
- 25: `//!   tequila-smooth v0.4.0 ´LARP_W11C_DXIL_OPT´, GPL-3.0-or-later): integer`
- 1702: `// Wave 11C known bits. Ported from tequila-smooth v0.4.0`
- 1704: `// VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later. Only the integer`

## `crates/wool-shader/src/emit/bitcode/opt/bounded_loops.rs`

- 1: `//! Adapted from larp-more-better v0.6.1 (GPL-3.0-or-later) for Tequila DXIL.`
- 3: `//! Tequila has no guard tags. Match lower::count_iteration structurally,`

## `crates/wool-shader/src/emit/bitcode/opt/cbv_remat.rs`

- 1: `//! Adapted from larp-more-better v0.6.1 (GPL-3.0-or-later) for Tequila DXIL.`

## `crates/wool-shader/src/emit/bitcode/opt/finite_legacy_mul.rs`

- 7: `//! same gates Tequila's own ´FMad´ contraction has, plus overflow, ´-0.0´`
- 10: `//! GPL-3.0-or-later adaptation of ´larp-more-better´ v0.6.1`
- 11: `//! (´crates/larp-shader/src/emit/bitcode/opt/finite_legacy_mul.rs´,`
- 13: `//! f16 guards), ported onto Tequila's ´bitcode::Module´ IR.`
- 19: `//! - Tequila records no legacy-product sites, so a guard is recognised by its`
- 25: `//! - Contraction keeps Tequila's ´fast_fp && allow_fmad_contract´ switch and`
- 1256: `/// product: Tequila's switches for ´FMad´ are on, neither instruction is in`
- 1400: `/// (with no legacy sites recorded, a stricter subset of the adds Tequila's`

## `crates/wool-shader/src/emit/bitcode/opt/flm3.rs`

- 10: `//! a ´legacy product + c´ it leaves becomes one ´FMad´ under Tequila's own`
- 14: `//! GPL-3.0-or-later adaptation of ´larp-more-better´ v0.6.1`
- 15: `//! (´crates/larp-shader/src/emit/bitcode/opt/flm3.rs´, itself from`
- 16: `//! Native-Runtime-AMD), ported onto Tequila's ´bitcode::Module´ IR.`
- 19: `//! - Tequila records no guard sites: a guard is recognised by its shape, and`

## `crates/wool-shader/src/emit/bitcode/opt/flm_bounds.rs`

- 3: `//! GPL-3.0-or-later adaptation of ´larp-more-better´ v0.6.1`
- 4: `//! (´crates/larp-shader/src/emit/bitcode/opt/flm_bounds.rs´), ported onto`
- 5: `//! Tequila's ´bitcode::Module´ IR (three-operand ´Op::Bin´, ´Bin::ExactAdd´ /`

## `crates/wool-shader/src/emit/bitcode/opt/gfx_flow.rs`

- 1: `//! Adapted from larp-more-better v0.6.1 (GPL-3.0-or-later) for Tequila DXIL.`

## `crates/wool-shader/src/emit/bitcode/opt/guarded_facts.rs`

- 4: `//! Ported from larp-more-better v0.6.3`
- 5: `//! (´crates/larp-shader/src/emit/bitcode/opt/guarded_facts.rs´),`

## `crates/wool-shader/src/emit/bitcode/opt/half_lanes.rs`

- 19: `//! Tequila's IR has no ´half´ type (16-bit floats are integer bits, widened by`
- 31: `//! GPL-3.0-or-later adaptation of larp-more-better v0.6.1`
- 32: `//! ´emit/bitcode/opt/half_lanes.rs´, ported to Tequila's ´Module´ / ´Op´ IR.`

## `crates/wool-shader/src/emit/bitcode/opt/mesh_fold_v2.rs`

- 1: `//! Folded mesh read motion. Adapted from larp-more-better v0.6.1`

## `crates/wool-shader/src/emit/bitcode/opt/pressure.rs`

- 1: `//! Adapted from larp-more-better v0.6.1 (GPL-3.0-or-later) for Tequila DXIL,`
- 11: `// Tequila stores these launch parameters on Shader, outside Module.`
- 87: `// Wave 4 (larp-more-better v0.6.3, GPL-3.0-or-later): occupancy on an`

## `crates/wool-shader/src/emit/bitcode/opt/trial.rs`

- 1: `﻿//! Rollback-safe trial rewrites. Ported from larp-more-better v0.6.3`
- 2: `//! ´opt/trial.rs´ (GPL-3.0-or-later) for Tequila DXIL.`
- 6: `//! writer would reject ([´Module::ssa_check´]), is undone in full. Tequila's`

## `crates/wool-shader/src/emit/by_hash/cascades_alpha_cb.rs`

- 4: `// Ported from larp-more-better v0.6.3 (GPL-3.0-or-later).`

## `crates/wool-shader/src/emit/by_hash/code.rs`

- 588: `// CS_TemporalResolve2_Water (9a33a94e28209a2f). Nerr/larp-nerr`
- 669: `// LarpCity #5225. Backported by MarkPorohnja in VODKA #902.`
- 2698: `// geektechniquestudios (larpcity/larp #2998), via rinsrevenge (VODKA #404).`
- 2711: `// lookup table read during the preceding texture work. (crates/larp-shader/tests/`
- 2758: `// Ported from larp-more-better v0.6.3 (GPL-3.0-or-later), its native fix of the four tiled`

## `crates/wool-shader/src/emit/by_hash/cube_arrays.rs`

- 1: `// Adapted from VODKA v0.8.0 / larp-more-better v0.7.0, GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/by_hash/hair_shadows.rs`

- 4: `// Ported from larp-more-better v0.6.3 (GPL-3.0-or-later).`

## `crates/wool-shader/src/emit/by_hash/idle_lds_reads.rs`

- 72: `// lanes outside EXEC (frontier 96e6ddc, larp PR #4059; via SousaTrashBin/larp 959b4f0).`

## `crates/wool-shader/src/emit/by_hash/idle_raw_loads.rs`

- 4: `// Ported from larp-more-better v0.6.3 (GPL-3.0-or-later).`

## `crates/wool-shader/src/emit/by_hash/loops_open.rs`

- 4: `// Ported from larp-more-better v0.6.3 (GPL-3.0-or-later).`

## `crates/wool-shader/src/emit/by_hash/profiles.rs`

- 10: `// (tequila-perf 8bac973), each re-measured against the prior entry or the Auto default.`

## `crates/wool-shader/src/emit/by_hash/rounded_point_samples.rs`

- 1: `// Adapted from larp-more-better (GPL-3.0-or-later), PR #4426.`

## `crates/wool-shader/src/emit/by_hash/rt_opaque.rs`

- 4: `// Ported from larp-more-better v0.6.3 (GPL-3.0-or-later).`

## `crates/wool-shader/src/emit/by_hash/rules.rs`

- 5: `// The finite-math rules by program hash ported from larp-more-better v0.6.1 are not lowering`

## `crates/wool-shader/src/emit/by_hash/snapshot_lane_reads.rs`

- 4: `// Ported from larp-more-better v0.6.3 (GPL-3.0-or-later).`

## `crates/wool-shader/src/emit/by_hash/sun_tile_tests.rs`

- 14: `// Tequila: on by default (the confirmed 16x16 sun-tile fix); 0/off/false turn it off.`

## `crates/wool-shader/src/emit/by_hash/tiled_shadow_pairs.rs`

- 4: `// Ported from larp-more-better v0.6.3 (GPL-3.0-or-later).`

## `crates/wool-shader/src/emit/by_hash/tune_table.rs`

- 2: `// Adapted from larp-more-better v0.6.3, GPL-3.0-or-later.`
- 13: `//! shaders. Tequila's existing profile and guarded shadow policies remain separate.`
- 322: `f.u64(u64::from_le_bytes(*b"tune_vec")); // Tequila reserves tag 12 for OptProfile.`
- 335: `// Tequila has no Blackwell cliff pass. Keep the inactive flag in the encoding.`
- 1452: `assert!(overrides_in(Path::new("/nonexistent/larp/overrides"), |_| false).is_empty());`
- 2171: `/// Wave 5 audit (larp-more-better v0.6.3, GPL-3.0-or-later): the static table against the`

## `crates/wool-shader/src/emit/by_hash/whole.rs`

- 63: `// 0x2889 took lane pairs before (larp-more-better #67/#88, list below): two console lanes`
- 271: `// megafist-dragon, VODKA #468, via recompdev/tequila 94e3ef88; paired-lane route`
- 290: `// 96e6ddc, larp PR #4059; via SousaTrashBin/larp 959b4f0).`
- 327: `// larp-more-better (GPL-3.0-or-later), #67 and #88. Preserve whole-wave`

## `crates/wool-shader/src/emit/lower/join_tests.rs`

- 1: `//! Descriptor joins after a per-lane skip (VODKA #455, larp-amd #419).`

## `crates/wool-shader/src/emit/lower/perm.rs`

- 2: `// Ported from larp-more-better v0.6.3 (´crates/larp-shader/src/emit/lower/perm.rs´,`

## `crates/wool-shader/src/emit/shader/nonuniform.rs`

- 1: `//! Adapted from ka1qux/clancy-larp d2050385 (CLANCY_HEAP_NONUNIFORM).`

## `crates/wool-shader/src/emit/sites/derive.rs`

- 1: `// Adapted from larp-more-better v0.6.3, GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/local.rs`

- 1: `// Adapted from larp-more-better v0.6.3, GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table.rs`

- 1: `// Adapted from larp-more-better v0.6.3, GPL-3.0-or-later.`
- 6: `// Completeness (wave 5K, the glasses/elevator stall hunt): ´LARP_SITES_DERIVE=1 tequila`

## `crates/wool-shader/src/emit/sites/table/002e93a6cc2aa355.rs`

- 1: `// Adapted from larp-more-better v0.6.3, GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/02737aba304c298a.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/07c93bfb77fecebb.rs`

- 1: `// Adapted from larp-more-better v0.6.3, GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/0873f80dd84a3c5c.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/08e50a381bf0a55d.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/0e64f14fae060d04.rs`

- 1: `// Adapted from larp-more-better v0.6.3, GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/0f9382de73901605.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/0fa0a1fcb90a8d21.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/1250dc0656b3c091.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/17829ac71aab4e8d.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/221925bf9ed4e06e.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/22f3f0f74693bff9.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/306e8053bb5c7b83.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/32ed072b9f845048.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/3592426e3e9142d8.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/36f04a4ed0ad1d9b.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/381ef16494cc782d.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/3adb6fc86da11a5b.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/3d121c93c7f9a057.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/41d9434155880e8a.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/43ce3255529b200a.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/47c46db387f30d7e.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/4e816e1ef600ddcf.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/51ada146938b49a2.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/534b3645dd344ab2.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/559d9f0184e15fe3.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/5f13c9550dc4ab39.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/645f920002a6a43f.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/693d1d787d4a22eb.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/6d7fe7745ab9c6d8.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/7ec122fc9eedf367.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/813783478ebb80e6.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/881646f629ed5b13.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/8e5d070d8d4793ea.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/96ccb14ef981fd85.rs`

- 1: `// Adapted from larp-more-better v0.6.3, GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/9701445db7a7e2f9.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/9ac4b1d124bf5473.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/9ad3577822ed8af2.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/a1b20bc47e3c9597.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/a41f0b553a07e79d.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/a74a0746279f960d.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/a96bb7e19625fc8d.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/aeb93e0888250bd3.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/afeea48bbb9913ad.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/b0f711280e298008.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/b1e1f8b58b12a8bb.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/b58eb3ca6ee46427.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/be1e7049f0bd75d0.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/be59cd593738e557.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/c2d3fdeffa839418.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/c44697c4f620d86e.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/ca91c1392fd098a4.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/caf96a3229145fa6.rs`

- 1: `// Adapted from larp-more-better v0.6.3, GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/d50c03da6d935d87.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/d5f6125b52723fc9.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/dbdbf36298727135.rs`

- 1: `// Adapted from larp-more-better v0.6.3, GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/e8c962358d862e3f.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/e9c39e7efe3c508d.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/f22a76fcb967ee59.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/f607780aa8e502d0.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/f656e96a62bb116b.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/f76abe011ea678b3.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/fb515ca95d694c18.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/src/emit/sites/table/ffd9788ba9fec033.rs`

- 1: `// Adapted from larp-more-better v0.6.1 (1ba3715), GPL-3.0-or-later.`

## `crates/wool-shader/tests/shadow_atlas.rs`

- 168: `/// the leader's bit from the other lanes' prefix counts (larpcity/larp #3958).`

## `crates/wool-shader/tests/sort_ray_tiles.rs`

- 8: `//! Adapted from larp-more-better v0.7.0 (862f596) ´tests/sort_ray_tiles.rs´,`

## `shaders/replace/002e93a6cc2aa355.compute.hlsl`

- 29: `// (e6ac855a4cddb16d and eb9a057a81d18c42, crates/larp-shader/src/emit/by_hash/code.rs) take the same layout.`
- 4392: `uint4 _17706 = _17685; // larp#3958: reuse pre-branch ballot`
- 4439: `uint4 _17769 = _17750; // larp#3958: reuse pre-branch ballot`

## `shaders/replace/07c93bfb77fecebb.compute.hlsl`

- 27: `// (e6ac855a4cddb16d and eb9a057a81d18c42, crates/larp-shader/src/emit/by_hash/code.rs) take the same layout.`

## `shaders/replace/08e50a381bf0a55d.compute.hlsl`

- 101: `// The layer's copies of its bottom levels' triangle positions (crates/larp-gpu/src/rt.rs, Range):`

## `shaders/replace/0aa7934094794dbf.compute.hlsl`

- 1: `// Adapted from iws322112, LarpCity #183 via lucasreis1, vodka-rdna #51.`

## `shaders/replace/0e64f14fae060d04.compute.hlsl`

- 29: `// (e6ac855a4cddb16d and eb9a057a81d18c42, crates/larp-shader/src/emit/by_hash/code.rs) take the same layout.`
- 5717: `uint4 _19400 = _19379; // larp#3958: reuse pre-branch ballot`
- 5764: `uint4 _19466 = _19447; // larp#3958: reuse pre-branch ballot`

## `shaders/replace/0fa0a1fcb90a8d21.compute.hlsl`

- 101: `// The layer's copies of its bottom levels' triangle positions (crates/larp-gpu/src/rt.rs, Range):`

## `shaders/replace/191ecaed66eea3b1.compute.hlsl`

- 25: `// jstBRA (larpcity/larp #5603, 9e7b1c3c48) and ly05010419 (VODKA #939). The tile list is R32_UINT, so`

## `shaders/replace/2dc364df5d3278b8.compute.hlsl`

- 40: `// in crates/larp-gpu/src/shader_replace.rs). Without that bit a host group is one console group, and its`

## `shaders/replace/34fb51b8a0312e82.compute.hlsl`

- 36: `// half the console's groups in y (´MERGED´, crates/larp-gpu/src/shader_replace.rs); at 2160 rows, 540`

## `shaders/replace/381ef16494cc782d.compute.hlsl`

- 141: `// The layer's copies of its bottom levels' triangle positions (crates/larp-gpu/src/rt.rs, Range):`

## `shaders/replace/41d9434155880e8a.compute.hlsl`

- 163: `// The layer's copies of its bottom levels' triangle positions (crates/larp-gpu/src/rt.rs, Range):`

## `shaders/replace/559d9f0184e15fe3.compute.hlsl`

- 14: `// And two group barriers (single-wave LDS sync, the native fix of larp-more-better v0.6.3,`

## `shaders/replace/6d7fe7745ab9c6d8.compute.hlsl`

- 139: `// The layer's copies of its bottom levels' triangle positions (crates/larp-gpu/src/rt.rs, Range):`

## `shaders/replace/8e5d070d8d4793ea.compute.hlsl`

- 144: `// The layer's copies of its bottom levels' triangle positions (crates/larp-gpu/src/rt.rs, Range):`

## `shaders/replace/922e1d0ee1e19a85.compute.hlsl`

- 64: `//   - dxil.dll validation and D3D12 pipeline creation on the RTX 4080 through ´tequila translate`

## `shaders/replace/926c46bab3b86bd6.compute.hlsl`

- 984: `// Adapted from larp-more-better (GPL-3.0-or-later), #90. Adjacent groups`

## `shaders/replace/96ccb14ef981fd85.compute.hlsl`

- 29: `// (e6ac855a4cddb16d and eb9a057a81d18c42, crates/larp-shader/src/emit/by_hash/code.rs) take the same layout.`
- 7253: `uint4 _22470 = _22449; // larp#3958: reuse pre-branch ballot`
- 7300: `uint4 _22536 = _22517; // larp#3958: reuse pre-branch ballot`

## `shaders/replace/README.md`

- 8: `names another. The mechanism, the folder's lookup and what it checks: ´crates/larp-gpu/src/shader_replace.rs´.`
- 67: `| ´Other(260)´ | the first thread group in x of this part of a dispatch: a 1-D dispatch of more than 65,535 groups runs in parts; add it to ´SV_GroupID.x´. A program in ´PAIRED´ (´crates/larp-gpu/src/shader_replace.rs´) finds its top bit set when each of its groups, counted with this base, does the console's groups 2g and 2g + 1 |`
- 145: `(´crates/larp-gpu/src/shader_replace.rs´), and the host then dispatches that many times fewer: without it`
- 157: `level, a miss). The translation declares it only for a program listed in ´crates/larp-shader/src/emit/sites.rs´`
- 189: `(´crates/larp-gpu/src/rt.rs´). Each bind of such a program keeps what those slots show for its list.`
- 200: `triangles' positions, and per host top level an instance array (´crates/larp-gpu/src/rt.rs´, ´Range´).`
- 252: `host ray queries (an entry in ´crates/larp-shader/src/emit/sites/table.rs´). Such a file reads the user data as`
- 265: `and ´.interface´ files there (´apps/larp/build.rs´, which says when a file is compiled and with which`

## `shaders/replace/b1eb5db361c10621.compute.hlsl`

- 101: `// (e6ac855a4cddb16d and eb9a057a81d18c42, crates/larp-shader/src/emit/by_hash/code.rs) take the same layout.`

## `shaders/replace/b8f3f7979d6bbc50.compute.hlsl`

- 61: `//   tile is not live): they run for every group, as larp-more-better v0.6.3's native fix (GPL-3.0-or-later,`

## `shaders/replace/be6ce5d849d51127.compute.hlsl`

- 64: `//   - dxil.dll validation and D3D12 pipeline creation on the RTX 4080 through ´tequila translate`

## `shaders/replace/c07823591d4c66c0.compute.hlsl`

- 103: `// (e6ac855a4cddb16d and eb9a057a81d18c42, crates/larp-shader/src/emit/by_hash/code.rs) take the same layout.`

## `shaders/replace/dbdbf36298727135.compute.hlsl`

- 52: `// (e6ac855a4cddb16d and eb9a057a81d18c42, crates/larp-shader/src/emit/by_hash/code.rs) take the same layout.`
- 8281: `uint4 _33460 = _33431; // larp#3958: reuse pre-branch ballot`
- 8334: `uint4 _33546 = _33515; // larp#3958: reuse pre-branch ballot`

## `shaders/replace/eae3498e6553afa8.compute.hlsl`

- 18: `// Group liveness (the native fix of larp-more-better v0.6.3, GPL-3.0-or-later, by_hash CODE and`

## `shaders/replace/trace_shadow_rays.hlsli`

- 141: `// Vector loads and cached view shifts by ZerefDragnee1l (larpcity/larp #3765), via recompdev/tequila`
- 143: `// (larpcity/larp #3958) so DXC cannot split the allocation mask across the two branch arms.`

## `shaders/replace/raw/neat_b1eb5db361c10621.hlsli`

- 109: `// (e6ac855a4cddb16d and eb9a057a81d18c42, crates/larp-shader/src/emit/by_hash/code.rs) take the same layout.`

## `shaders/replace/raw/neat_c07823591d4c66c0.hlsli`

- 111: `// (e6ac855a4cddb16d and eb9a057a81d18c42, crates/larp-shader/src/emit/by_hash/code.rs) take the same layout.`

## `shaders/replace/raw/neat_trace_shadow_rays.hlsli`

- 120: `// Vector loads and cached view shifts by ZerefDragnee1l (larpcity/larp #3765), via recompdev/tequila`
- 122: `// (larpcity/larp #3958) so DXC cannot split the allocation mask across the two branch arms.`

## `shaders/replace/raw/raw.hlsli`

- 4: `// which run in place of those while DLSS Ray Reconstruction upscales (crates/larp-gpu/src/raw_shadows.rs).`

## `shaders/replace/raw/sun_trace.hlsli`

- 5: `// (crates/larp-gpu/src/raw_shadows.rs). The game's own programs, translated, remain in shaders/replace: the half rate one`

# Comments reworded on 2026-12-27

Second pass: the names of projects left the comments that are no licence lines. What each such line said, by its number in
`9c15569` (no line moved in this pass).

## `apps/wool/src/gi_ultra.rs`

- 1: `//! Ultra GI reflection ranges, adapted from aqu1nex (VODKA #533),`

## `apps/wool/src/hooks.rs`

- 931: `// The node check stands on its own (LMB v0.6.3`
- 1593: `/// Places the ´0x20CF700´ clamp (LMB v0.6.3) after the pager's`
- 2382: `// An unhooked setter does not take part in the gate (VODKA v0.8.0): on a`
- 5296: `// The patched byte is LMB's ´title+0xAD52E2´.`

## `apps/wool/src/mods.rs`

- 519: `/// The job-system hooks (from LMB) that clash with most ASI`
- 520: `/// mods: with them off, a tester's mods worked again (Tequila 0.4.3).`

## `apps/wool/src/record_room.rs`

- 1: `//! Draw-record pool exhaustion TLS scratch fallback for Series 1.0.2.1, from @sanleesam (VODKA PR #3802).`
- 7: `//! (´skuza-oss/vodka #3166, #3594´).`
- 96: `/// Mirrors ´poolfix.rs´ / VODKA #3802: ´0´ (or ´off´/´false´/´no´) disables; unset or any other value enables.`

## `apps/wool/src/run.rs`

- 435: `// Pool guards (LMB v0.6.3, Wave 6L): more parallel-for batch`
- 454: `// Record-set overflow guard (LMB v0.6.3): only acts on the`
- 461: `// RT Ultra (LMB v0.6.3): always-on Q3 ray-tracing guards plus the opt-in`

## `apps/wool/src/subrender.rs`

- 732: `// Verify that the sentinel check overlaps Tequila's fallback hook.`
- 2881: `/// begun at ´SITE_LOCK´ (LMB v0.6.3, ´WOOL_SUBRENDER_UNLOCK_WAKE´).`
- 4930: `// Keep Tequila's deadline for missing producers, but never let`
- 5771: `/// for a frame (VODKA #5123), seen as flickering windows and glass at night.`
- 6560: `// installing Tequila's unlock hooks, which remain the fallback.`
- 6976: `/// ´auto´ (adapted from LMB v0.6.3's ´recommended_subrender_workers´):`
- 6992: `/// When ´async_compute_enabled´ is unset or ´off´, we match VODKA v0.7.7 and`
- 6993: `/// LMB v0.6.3 by expanding recording workers (6..=8 scaled by frame threads),`
- 7234: `/// ´WOOL_SUBRENDER_UNLOCK_WAKE´ placement, from LMB v0.6.3: the`

## `apps/wool/src/title_opt.rs`

- 12: `//! In Tequila, the **four proven bit-exact levers default ON** (´1´, each with`

## `apps/wool/src/weather.rs`

- 668: `// both names are from LMB v0.8.0.`

## `crates/wool-formats/src/bcpack.rs`

- 3: `//! Streaming AVX2/BMI2 BC7 decoding alongside Sergey Aksenov's fast-bcpack (vodka#470).`

## `crates/wool-formats/src/bcpack/parity.rs`

- 203: `// Fixtures via Sergey Aksenov (@SergeAx), skuza-oss/vodka#470, f408b7d.`

## `crates/wool-formats/src/bcpack/reference.rs`

- 295: `// @SergeAx's fast-bcpack decoder (skuza-oss/vodka#470).`

## `crates/wool-formats/src/bcpack/stream.rs`

- 399: `// @SergeAx's fast-bcpack decoder (skuza-oss/vodka#470).`

## `crates/wool-formats/src/bcpack/tests.rs`

- 7: `// SergeAx/vodka f099b08011fc508d6c58969e36fb8616b28046ce, the formats crate's bcpack.rs, lines 50-62.`

## `crates/wool-formats/src/texture.rs`

- 544: `// Each thick slab repeats the whole chain (oVolkra, VODKA #991,`

## `crates/wool-game/src/hooks.rs`

- 2146: `// SlyWater (vodka #930), from #211. After taking the lock`

## `crates/wool-gpu/d3d12ma/shim.cpp`

- 330: `// LMB v0.8.0: keep both answers in one thread-local slot. A collision`
- 647: `// AllocateDenser's lower bound is inclusive. Tequila requires a strictly fuller heap.`

## `crates/wool-gpu/src/allocators.rs`

- 173: `// Tequila's three queues, lazy reset, recording claim and retirement pacing.`

## `crates/wool-gpu/src/barriers.rs`

- 268: `#[allow(dead_code)] // Beer RR: used by the surface guide layers, not wired in Tequila`
- 530: `/// Opt-in (default off, matching VODKA 0.7.7 and LMB 0.6.3 conservative sync`
- 1188: `/// unset it also follows the wider ´VODKA_SCOPED_BARRIERS´ opt-out`
- 4346: `// Not taken from LMB, each for want of a proof on this host:`
- 4348: `//   (´exact_compute_uav´, ´store_prov_compute_uav_clean´): LMB clears that`
- 4930: `/// another's (LMB's wider ´elides_deep_read_barrier´ would drop those): kept.`

## `crates/wool-gpu/src/cardmem.rs`

- 544: `/// Frames in a row past the card's budget per raise (Tequila v0.4.4 Wave C):`
- 777: `/// smaller overrun waits as before (Tequila v0.4.4 Wave C).`
- 1008: `/// Adapted from hodenbaer's VODKA #1201 (1d8e69f1).`
- 1058: `/// VODKA #1174 and #1199 for #962).`
- 1452: `/// Adapted from Testgithub-cpu's VODKA #1377 and VGLALALA's vodka-rdna`
- 1705: `/// request and placements since the sample. Adapted from Arkenoz's VODKA #1008.`
- 1724: `// Idle heap rollback (Tequila v0.4.4 Wave D).`
- 2316: `// The default (VODKA v0.7.7) leaves 256 MiB more with frame generation on.`
- 2782: `// A 12 GB card (VODKA #4928), and a 16 GB one of a played session:`
- 3393: `/// Tequila 0.4.3 invariant: alias pools are shared only under 10 GiB, on`

## `crates/wool-gpu/src/cardmem/trim.rs`

- 11: `//! ´WOOL_VRAM_TRIM´ says, and at once on entering [´Tier::Over´] (Tequila`
- 17: `//! its hysteresis are kept ([´rules´]); LMB's title-object sources are not`
- 18: `//! wired in Tequila, so a pass only relieves empty heaps and spare caches.`
- 20: `//! LMB v0.7.0 Hotfix 1: releases that find nothing to give back are spaced`
- 63: `/// Least and most spacing of releases that gave nothing back (LMB v0.7.0`

## `crates/wool-gpu/src/copyback/buffers.rs`

- 453: `/// (adapted from CUWF, vodka #1048). Registration publishes the buffer and`

## `crates/wool-gpu/src/cullfirst.rs`

- 67: `/// made ([´shadow_wait´]). Ported from LMB v0.6.3 ´cullfirst.rs´.`

## `crates/wool-gpu/src/culltrace.rs`

- 3: `//! than the title asked that second, by reason. Tequila WP-B (pop-in): the`

## `crates/wool-gpu/src/descriptor.rs`

- 1197: `// Two words a step (VODKA v0.7.7 976bcc1; ´WOOL_DESC_SHAPE_FAST´, default`
- 1198: `// on, after LMB v0.6.3). Read once, so every shape in a run`
- 1311: `// ´WOOL_PLACED_WORDS_FAST´ (default on; LMB v0.7.0's name`
- 2837: `// shader-visible slot queues a drain remake (VODKA v0.7.7).`
- 2891: `// for its record (VODKA v0.7.7 976bcc1).`
- 3324: `// Reference order before the cache-first lookup (VODKA v0.7.7 976bcc1),`
- 4026: `// drain remake is owed for it (VODKA v0.7.7).`

## `crates/wool-gpu/src/descriptor/host.rs`

- 234: `/// slotfree holds the slot (lemonteaau's the AMD fork#209 via vodka-rdna`
- 1189: `// VGLALALA/vodka-rdna 1d86ea3. Keep the original flags and slot tracking:`
- 1302: `// on RT resolves (vodka-rdna 1e96b93). Other drivers keep the probe.`
- 3946: `/// VODKA v0.7.7): identical registry texture SRVs the batch made are`
- 4133: `// Original VODKA lock-free fast path for already-published draw slots:`
- 5334: `/// ´visible´, or (no shadow) straight at ´visible´ (VODKA v0.7.7).`
- 6005: `/// Keep Tequila's upload refusal distinct from a missing mapping. Piece`

## `crates/wool-gpu/src/descriptor/host/stripes.rs`

- 5: `// Adapted from Darner 710852a (descriptor/host.rs), based on ReVIctory`

## `crates/wool-gpu/src/descriptor/lent.rs`

- 5: `//! with thousands of slots free, and its draw was dropped (VODKA #4443, ´n=47`

## `crates/wool-gpu/src/descriptor/stage.rs`

- 323: `/// (VODKA v0.7.7: no reload of [´REGION´] per slot).`
- 1328: `/// [´forgot´]; VODKA v0.7.7 976bcc1).`
- 3805: `/// B7 (LMB v0.6.1): placed texture changes are in the shared`
- 3868: `/// A1 (LMB v0.6.1/v0.7.0): a change of a placed`

## `crates/wool-gpu/src/directslab.rs`

- 29: `//!   per host descriptor that views it ([´pin_view´], VODKA v0.8.0). The`
- 36: `//!   the payload (VODKA v0.8.0 #5522), so a typed view's tail stays inside`
- 62: `/// (VODKA v0.8.0 #5522) must stay inside the slice, even at the cap.`
- 68: `// LMB v0.8.0. Dedicated memory controls direct slabs independently of`
- 668: `// than pin 4 MiB with a single live slice (VODKA v0.8.0).`

## `crates/wool-gpu/src/dlss.rs`

- 518: `// Tequila 94e3ef8: the first samplers can precede the first dispatch.`
- 2836: `// Tequila 94e3ef8: RR can first succeed well after dispatch one. Prepare`
- 2857: `// VODKA v0.8.0 #3238: a fresh RR context can briefly have room for a standby`
- 3078: `// The title's transparency/composition mask (rain, particles, vehicle glass), as LMB v0.7.0 reads it.`
- 3409: `// Tequila 0.4.3: DLSS reads clean copies of the colour and the motion`
- 3436: `// LMB v0.7.0 ´mask_combine´: with a distinct transparency/composition`
- 3451: `// Keep the standalone LMB combiner for SR-only runs. RR folds`
- 3498: `// Tequila 0.4.4: a refused RR request stays refused until the request`
- 3542: `// Tequila has no camera hook: a frame without any camera still goes to Ray`
- 3874: `// The pass Tequila reads the title's view from (´rrhit::RESOLVE´) does not run under Beer:`

## `crates/wool-gpu/src/dlss/bias_mask.rs`

- 2: `//! Inspired by ZerefDragnee1l's #1558. VODKA normally supplies the`

## `crates/wool-gpu/src/dlss/nr.rs`

- 5: `//! Adapted from bangforyourbuck-sudo (VODKA #479, 27e8bae), with the`
- 216: `/// Tequila 0.4.3+: openNR keeps running with DLSS FG and the MFG Unlocker by`
- 218: `/// the VODKA v0.8.0 #3790 guard (´runtime::Evidence::conflict´): RTX 50 always`

## `crates/wool-gpu/src/dlss/nr/timing.rs`

- 2: `//! Sparse local GPU timestamps, adapted from somacoder's VODKA #272.`

## `crates/wool-gpu/src/dlss/sanitize.rs`

- 18: `//! Tequila 0.4.4 (ADS stutter / VRAM, Fluxer 2026-12-18):`

## `crates/wool-gpu/src/dlssfg.rs`

- 1703: `// COORDINATOR (VODKA #3716): switch to crate::host::fail_hr(DXGI_ERROR_DEVICE_REMOVED, ..) once host.rs has it (DRED reason).`
- 1800: `// COORDINATOR (VODKA #3716): switch to crate::host::fail_hr(error.code(), ..) once host.rs has it.`
- 3018: `// as Darner gives it.`
- 3351: `// presented. Tequila: no estimate from the requested count after a re-arm`
- 3352: `// (VODKA 0.7.0 added ´active_count´ for 5 presents); a window the SDK`
- 3434: `// COORDINATOR (VODKA #3716): switch to crate::host::fail_hr(DXGI_ERROR_DEVICE_REMOVED, ..) once host.rs has it (DRED reason).`

## `crates/wool-gpu/src/draw.rs`

- 952: `/// What a shader view slot of a host list's own shows (VODKA ´b28b04a´).`
- 2037: `// (´WOOL_DESC_BATCH_32´, as LMB v0.7.0 names it).`
- 6612: `/// VODKA v0.7.7 ´derive_static_param_masks´): those a write recorded after`
- 7066: `/// VODKA v0.7.7 settles before close.`
- 7103: `/// LMB's direct At reuse, adapted to list-owned upload blocks. They`
- 8449: `// (VODKA v0.7.7 also tracks a per-list RTAS write epoch; Tequila's`
- 11700: `// ´WOOL_CONST_RAW_SRV_CACHE´ (default on, LMB v0.7.0's`

## `crates/wool-gpu/src/draw/water.rs`

- 2: `//! via aqu1nex (VODKA #533). See the paired tile and coordinate rules in`

## `crates/wool-gpu/src/frame.rs`

- 485: `/// One clock per event kind (Tequila: per-kind absolute deadlines).`

## `crates/wool-gpu/src/frame/mip_limits.rs`

- 38: `// Tequila keeps one clock per event kind, all on the same interval.`

## `crates/wool-gpu/src/framewarp.rs`

- 128: `/// (it is not shipped with Tequila): one message for both, at most the`
- 688: `/// (tomk134/vodka-fw Build 21).`
- 828: `/// in ways no fixed stick gain follows (tomk134/vodka-fw Build 21).`
- 938: `/// ´None´ once the reports have stopped (adapted from tomk134/vodka-fw Build 21).`
- 1266: `/// cannot be seen, and its unevenness can (tomk134/vodka-fw Build 21).`
- 1519: `/// Searches standard VODKA and NVIDIA NGX folders for ´nvngx_latewarp.dll´.`
- 2670: `/// Tequila normally draws the HUD planes after this pass, so it has no`

## `crates/wool-gpu/src/framewarp/field.rs`

- 2: `//! Adapted from tomk134/vodka-fw, fw4 (02792df2492a711c77b4903384f251dcb30741f6).`

## `crates/wool-gpu/src/framewarp/ngx.rs`

- 2: `//! Optional NGX feature 15 provider. Tequila supplies four camera matrices`

## `crates/wool-gpu/src/framewarp/pose.rs`

- 2: `//! Late input and right-handed reprojection for Tequila's real-frame presenter.`
- 129: `// Tequila's third axis is the camera BACK vector.`

## `crates/wool-gpu/src/heapfeed.rs`

- 444: `/// scatter setup (VODKA calls it where ´HeapScatter::init´ fails).`
- 451: `/// does. Tequila keeps graphics scatter opt-in (´1´/´on´/´true´/´yes´), so`
- 459: `/// (VODKA ´heapfeed::heap_scatter_enabled´): on when ´WOOL_HEAP_SCATTER´`
- 1947: `// Tequila v0.2.0 (#669). When the newest write covers this entire`

## `crates/wool-gpu/src/heapfeed/direct.rs`

- 103: `/// VGLALALA/vodka-rdna#79, @ddxsuperman). On by default: across 25+`

## `crates/wool-gpu/src/heaps.rs`

- 79: `/// VGLALALA's vodka-rdna 9cd83d07: one sweep interval past the budget.`
- 474: `// Adapted from iPixzl's fork's upload burst handling. Keep VODKA's`
- 487: `/// around every zoom (Tequila 0.3.0 feedback).`
- 1802: `// Adapted from hodenbaer's VODKA #1541. A pool that cannot grow may`
- 2495: `// Small card heaps are what lets them empty (VODKA v0.7.7 ´7132b81´).`

## `crates/wool-gpu/src/host.rs`

- 703: `/// AMD's, whose SDMA queues hung on them, 0x887A0006, in LMB).`
- 1081: `/// Optional card mirrors only. Adapted from dazacode's VODKA #919`
- 3407: `// is made (vodka-rdna 830c64b, 48f5910). The console DXGI shim`
- 9025: `/// Tequila keeps it opt-in: the Whiskey analysis ranks narrowed queue waits`
- 12441: `// The copy batch now stays open across phases (VODKA v0.7.7 G2).`
- 12952: `// before such a mapping can ask to wait for them (VODKA v0.7.7 G2).`
- 17805: `#[allow(dead_code)] // Beer RR: used by the surface guide layers, not wired in Tequila`
- 24635: `/// recorded between, are left out. Kept opt-in to match VODKA 0.7.7 / LMB 0.6.3`

## `crates/wool-gpu/src/host/submit_workers.rs`

- 6: `//! out: Tequila's texture events already make their next arena in the`

## `crates/wool-gpu/src/indirect.rs`

- 600: `/// Tequila default for [´headroom´] since 0.3.0 (the extended draw distance).`
- 605: `/// ([´RECORD_WORK´]) times 2^N. Tequila WP-B: with an extended draw`
- 1856: `// The original eleven, Wave 12E's 46, VODKA #4224's three and the binned reflections' eight.`

## `crates/wool-gpu/src/lib.rs`

- 67: `// not wired in Tequila, so parts of the module stay unused.`

## `crates/wool-gpu/src/list.rs`

- 3853: `/// reset or closed on the host (VODKA v0.7.7 B5), since the start.`

## `crates/wool-gpu/src/list/thin.rs`

- 75: `// Default OFF in Tequila 0.5: a warm-cache A/B on a 5800X3D + RTX 4070`
- 913: `/// off). Off since "Restore Tequila 0.2 smoothness defaults" (7a6c7134); back`
- 1396: `/// Tequila rechecks takeovers every 2 ms. Accumulate only uninterrupted`
- 2730: `/// ´WOOL_THIN_LARGEST_FIRST´ (default on, as in Tequila 0.2/0.3; ´0´/´off´/`
- 2755: `// Adapted from Tequila v0.2.0. Only reorder translation work, never the`
- 2978: `/// Batch-aware submission drain (VODKA Wave 8 + v0.7.3): marks the entire batch`

## `crates/wool-gpu/src/mip_bias.rs`

- 15: `//!   own bias is not already negative (no stacking on a title bias; Tequila).`
- 82: `/// The mode when ´WOOL_MIP_BIAS´ is unset or empty: Tequila's own`

## `crates/wool-gpu/src/mips.rs`

- 485: `/// asks for a burst of finer levels at once (Tequila 0.3.0 feedback): 16 MiB`
- 792: `/// G3 (VODKA v0.7.7 ´c4a948a´): the loaded handles' exchanges by`
- 1956: `/// Adapted from #5698, including VODKA's GPU detile ops.`
- 3614: `// RAM and commit. Leave Tequila's smaller-card defaults and overrides alone.`
- 3682: `/// Tequila 0.3.0 feedback (ADS FOV-zoom mip thrashing): the default limit`
- 3931: `/// cache (the contention described in MrHumanRebel's VODKA #947). A split`
- 4211: `/// Arkenoz's VODKA #1008 moves the scan earlier. Only crossing the actual`
- 5004: `/// submitted (#5698). G3 (VODKA v0.7.7 ´c4a948a´): never wait`
- 5952: `/// G3 (VODKA v0.7.7 ´c4a948a´): a loaded exchange pacing held back`
- 6888: `/// Tequila 0.3.0 feedback: ADS zoom thrashed the 512 MiB cache on 16 GB`

## `crates/wool-gpu/src/mips/maintenance.rs`

- 1: `//! Adapted from MrHumanRebel's VODKA #947 (#5698, 660b25f9,`
- 235: `/// Tequila (´WOOL_MIP_HEAP_INDEX´, default on): rank lookup by binary search over the`
- 259: `// Tequila (´WOOL_MIP_HEAP_INDEX´): indexed rank lookup over the sparse heaps.`

## `crates/wool-gpu/src/overlay/advisor.rs`

- 53: `/// F8 by the pass recorder; F5, F6, F7, F9 and F10 are VODKA's too.`

## `crates/wool-gpu/src/overlay/painted.rs`

- 4: `//! VIctory and Darner (´painted/*´).`

## `crates/wool-gpu/src/overlay/painted/paint.rs`

- 1: `// Ported from the author's own panels for VIctory and Darner (their ´hud.rs´): the palette.`

## `crates/wool-gpu/src/ownedslab.rs`

- 31: `//! ranges under pressure, VODKA v0.7.7 ´41441a0´ A1 removed that gate;`
- 34: `//! (´crate::host::retire´, VODKA ´41441a0´ F1), before it is zeroed.`
- 42: `//! other's heaps (VODKA v0.7.7 ´f6426ea´, -448 MB of "Copies" at peak).`
- 78: `//! 8 MiB heaps VODKA v0.8.0 ´reuse_capacity´ made on cards over 12 GiB at`
- 80: `//! 1,500 MB on 16 GB cards against 759 MB in Tequila v0.4.0, whose card heaps`
- 95: `/// back with their last copy sooner (VODKA v0.7.7 ´f6426ea´).`
- 467: `/// ´WOOL_COPY_SLAB_BINS´ (VODKA v0.7.7 ´f6426ea´).`
- 473: `/// most 2 MiB (VODKA v0.7.7 ´f6426ea´, adapted from likecrank-dotcom #2008).`
- 516: `/// Adapted from VODKA #1644 (#6276, VictoryX-dev/Revive #110).`
- 558: `/// as the older ones do (a tight card over its budget, VODKA v0.7.7`
- 711: `/// ([´shadow_buffer´]), apart (VODKA v0.7.7 ´f6426ea´), under one budget.`
- 716: `/// the same budget (VODKA v0.7.7 ´f6426ea´).`
- 737: `/// (VODKA v0.7.7 ´f6426ea´; off by default there too).`
- 753: `/// allows its growth (VODKA v0.7.7 ´f6426ea´).`
- 765: `/// gate asks ´may_grow´ (VODKA v0.7.7 ´f6426ea´).`
- 771: `/// budget: no empty heap is kept for the next copies (VODKA v0.7.7 ´f6426ea´).`
- 837: `/// Owned-copy slab placement defaults on (VGLALALA, vodka#1634).`
- 851: `/// Unset or not understood: on (VODKA v0.7.7 ´41441a0´ A1: the auto`
- 940: `/// VODKA v0.7.7 ´f6426ea´'s ´flush_slab_zeros´, for the host to call as it`
- 1122: `// VODKA v0.7.7 ´41441a0´ (F1): the lease holds the range and its`
- 1416: `// Unset or not understood: on (VODKA v0.7.7 A1).`

## `crates/wool-gpu/src/pager.rs`

- 846: `/// Large-card VRAM threshold (19.5 GiB, matching LMB ´heaps::LARGE_CARD_VRAM´).`

## `crates/wool-gpu/src/perf_flags.rs`

- 404: `/// Wave 6 (LMB v0.6.3): RT pooled transient UAVs (´WOOL_RT_TRANSIENT_POOL´, default ON).`
- 412: `/// Wave 6 (LMB v0.6.3): chunked incremental RT live tables (´WOOL_RT_LIVE_CHUNKED´, default ON).`
- 420: `/// Wave 6 (LMB v0.6.3): PREFER_FAST_BUILD on dynamic TLAS (´WOOL_RT_FAST_BUILD_TLAS´, default ON).`
- 428: `/// Wave 6 (LMB v0.6.3): PREFER_FAST_TRACE on static BLAS (´WOOL_RT_PREFER_STATIC_TRACE´, default ON).`
- 436: `/// Wave 6 (LMB v0.6.3): lean RT barriers (´WOOL_RT_LEAN_BARRIERS´, default ON).`
- 444: `/// Wave 6 (LMB v0.6.3): sorted RT range overlap tracking (´WOOL_BARRIERS_SORTED_RT´, default ON).`
- 452: `/// Wave 6 (LMB v0.6.3): per-bucket pooled list upload buffers (´WOOL_UPLOAD_POOL´, default ON).`
- 460: `/// Wave 6 (LMB v0.6.3): deduplicate per-list table constant fills (´WOOL_CONSTANTS_ONCE´, default ON).`
- 468: `/// Wave 6 (LMB v0.6.3): 256-slot PlaneRing inside bound view heap (´WOOL_PLANE_MAIN_HEAP´, default ON).`
- 476: `/// Wave 6 (LMB v0.6.3): O(ended) descriptor view sweep (´WOOL_ENDED_VIEW_SWEEP´, default ON).`
- 484: `/// Wave 6 (LMB v0.6.3): unified small_and_heap_send copy batch (´WOOL_OPT_COPY_BATCH´, default ON).`
- 492: `/// Wave 6 (LMB v0.6.3): skip twin_in/twin_out when UAV never asked (´WOOL_TWIN_ASKED_GATE´, default ON).`
- 500: `/// Wave 6 (LMB v0.6.3): 16-shard padded heapfeed IN_FLIGHT (´WOOL_HEAPFEED_SHARD_INFLIGHT´, default ON).`
- 508: `/// Wave 6 (LMB v0.6.3): elide per-write _mm_sfence in heapfeed (´WOOL_HEAPFEED_FAST´, default ON).`
- 516: `/// Wave 6 (LMB v0.6.3): fast promo use_at in draw.rs (´WOOL_PROMO_FAST_USE_AT´, default ON).`
- 524: `/// Wave 6 (LMB v0.6.3): zero-alloc single-read stand in draw.rs (´WOOL_SINGLE_READ_STAND´, default ON).`
- 532: `/// Wave 6 (LMB v0.6.3): fast descriptor shape lookup (´WOOL_DESC_SHAPE_FAST´, default ON).`
- 540: `/// LMB v0.7.0: precomputed bind plan in draw.rs (´WOOL_BIND_PLAN´, default ON).`
- 548: `/// LMB v0.7.0: 32-entry descriptor batch copy (´WOOL_DESC_BATCH_32´, default ON).`
- 556: `/// LMB v0.7.0: per-list constant raw SRV cache (´WOOL_CONST_RAW_SRV_CACHE´, default ON).`
- 564: `/// LMB v0.7.0: fast placed-words path in draw.rs (´WOOL_PLACED_WORDS_FAST´, default ON).`

## `crates/wool-gpu/src/pieces.rs`

- 62: `//!   ([´PENDING´], VODKA v0.7.7 ´d0ac26f´), so a submission's drain never`
- 1059: `// Keep first-fit within geometry buffers. VODKA's experimental`

## `crates/wool-gpu/src/pipeline.rs`

- 744: `#[allow(dead_code)] // Beer RR: read by the raw hot swap, not ported to Tequila`
- 1333: `/// ´WOOL_QUAD_PREWARM´ (Tequila default ´masked´; ´0´/´off´ restores`
- 1334: `/// VODKA's opt-in behaviour): which draws queue their pipeline's quad mask`
- 1345: `/// whole until it is made (VODKA's behaviour, #1640).`
- 2406: `// Tequila default: masked, so the first in-world fade finds its`
- 2413: `// Kill switch: explicit off words restore VODKA's opt-in behaviour.`

## `crates/wool-gpu/src/pipeline/blobs_pack.rs`

- 4: `//! Adapter for LMB's driver-scoped blobs.data and blobs.index.`

## `crates/wool-gpu/src/pipeline/cs_canon.rs`

- 6: `//! samplers and b128+ in ROOT_CBV_SPACE instead of LMB flat tables.`
- 21: `/// LMB's single compute root. This translator keeps its two canonical`
- 25: `/// LMB's single constant bank (S23) needs its translator's bank-0 lowering,`
- 34: `/// Opt-in (off by default, as in LMB v0.6.3): a compute pipeline whose`

## `crates/wool-gpu/src/pipeline/disk.rs`

- 65: `// Tequila and LMB use <first two hex digits>/<remaining digits>`

## `crates/wool-gpu/src/pipeline/gfx_canon.rs`

- 64: `// Tequila's translator commonly emits 17-20 words plus promoted`
- 65: `// views. The fixed LMB prefix would exceed 64 DWORDs on many of these.`

## `crates/wool-gpu/src/pipeline/host.rs`

- 88: `/// (headlight shadow acne). Adapted from LMB v0.8.1 (Beer).`
- 1472: `// A replaced program (MATERIAL has a Tequila replacement) keeps its`

## `crates/wool-gpu/src/pipeline/make.rs`

- 64: `/// Tequila; after VODKA 0.7.2's [´TIER_PREDICTED´].`
- 200: `// - ´all´: also every never-drawn quad variant (Tequila's default 0.3.0`
- 245: `// Tequila v0.2.0's recovery band applies only to opt-in extra PSOs. Keep`
- 1438: `/// budget and is left out past it (Wave 6H, LMB v0.6.3 ´budgeted_wait´):`
- 2332: `// Lazy creation is Tequila's selective startup. Keep skipped creations`
- 2991: `/// never returns from keeps the count above 0 for good. After LMB 0.8.1.`
- 3932: `/// ´WOOL_IN_PLAY_WORKERS´ (Wave 6H, LMB v0.6.3 ´in_play_worker_cap´):`
- 4318: `// VGLALALA #1161, vodka-rdna #27 and v1.3.0 (#41, #47). The breakable-glass`

## `crates/wool-gpu/src/pipeline/manifest.rs`

- 10: `//! (skuza-oss/vodka#1314).`
- 407: `// Native 4K FPS Wave 2 (VODKA v0.7.7 CPU/VRAM/RT/Audio/DStorage/FG ports + feedback fixes)`
- 442: `// Wave 13C (LMB v0.7.0) + Wave A runtime-only switches (none change a pipeline description).`
- 484: `// Native 4K FPS Wave 4 (LMB v0.6.3 store provenance, deep barriers, uber-spec, offlock/v2/slabs/heapahead/ramtrim/nvapi/untile)`
- 525: `// Native 4K FPS Wave 5 (LMB PresentQueue, HUDLess, RRHit, Pacing, SL tag grace, inline copyback)`
- 538: `// Native 4K FPS Wave 6 (LMB v0.6.3 1%/0.1%-low, CPU locks, streaming, RT, bubbles, packfile)`
- 586: `// Tequila v0.4.0 runtime stability, pacing, VRAM & visual clamp switches`
- 836: `// LMB v0.8.0 + VODKA v0.9.0-rc.2 runtime-only switches (none change a pipeline description).`

## `crates/wool-gpu/src/pipeline/replaced.rs`

- 8: `//! declared-UAV bound ([´declared_uavs´]) are Tequila's: replacements outside`
- 266: `/// Ported from LMB v0.6.3: whether no binding of ´container´`

## `crates/wool-gpu/src/pipeline/samplers.rs`

- 15: `//! Only VODKA's own blob names change: the serialized root signatures stay`

## `crates/wool-gpu/src/poolheap.rs`

- 806: `// VODKA already gives each member its own memory on roomy cards.`
- 1004: `// overwritten again (Tequila 0.3.0 feedback, vs LMB v0.6.1).`
- 1088: `// tiled size would only pad it (LMB v0.6.1).`
- 1153: `// tiles (LMB v0.6.1): ´!tiled && ...´ here had left any two members`
- 1317: `// ´WOOL_POOL_PACK´ / ´WOOL_UHD_PACK´ (ported from VODKA v0.7.1):`
- 1742: `/// 256 members; ´WOOL_UHD_PACK´, up to 1024; ported from VODKA v0.7.1),`
- 1830: `/// only those it ´shares´ a page with (ported from VODKA v0.7.1). With`
- 2162: `/// still reads (Tequila 0.3.0 feedback): two ´R16G16B16A16_FLOAT´ render`
- 2599: `/// Tequila 0.3.0 feedback vs LMB v0.6.1: two members on disjoint bytes`

## `crates/wool-gpu/src/present_queue.rs`

- 49: `/// ´LMB´'s ´crate::pacing::unpaced!´.`
- 247: `/// default (´LMB´ ´heaps::LOW_END´).`
- 685: `/// Whether ´format´ takes typed UAV stores on ´device´ (´LMB´`
- 943: `/// an intermediate, never a UAV back buffer; ´LMB´'s UAV`

## `crates/wool-gpu/src/queue.rs`

- 743: `// figure is the room a GPU-side title fence wait (LMB`

## `crates/wool-gpu/src/queues.rs`

- 91: `// Default ON in VODKA (benchmarked +14.2% city 1% lows, faster load); opt out via ´WOOL_ASYNC_COMPUTE=0´/´off´.`

## `crates/wool-gpu/src/raw_shadows.rs`

- 23: `//! Tequila departure (Wave 12B): the second pipelines are not made beside the host pipelines (NEAT's`
- 26: `//! per compute bind and does nothing else, so a run without Ray Reconstruction (Tequila's True Native`

## `crates/wool-gpu/src/refill.rs`

- 1: `//! Bounded upload heap growth, adapted from otormund's vodka #677 (a25f70de7d).`

## `crates/wool-gpu/src/reflex.rs`

- 292: `/// matching VODKA v0.7.7 ´minimum_interval_us = 0´), Reflex does NOT enforce a`

## `crates/wool-gpu/src/renderopt.rs`

- 14: `// Opt-out render options validated on Tequila v0.2.0.`
- 388: `/// 64-object passes, 12288 objects or 64 MiB waiting (LMB's`
- 389: `/// completion reaper watermarks, the object count tripled for Tequila`

## `crates/wool-gpu/src/residency.rs`

- 185: `// LMB v0.8.0. A burst can need many private paging fences, but the`
- 277: `// VODKA owns one device for the lifetime of the process.`
- 303: `// LMB skips relief on large adapters (20 GB class and above). The local`

## `crates/wool-gpu/src/resource.rs`

- 1464: `/// Kept disabled (see ´take_known_zero_at_birth´, LMB v0.8.0 P1-1):`
- 2430: `// Disabled (matching LMB v0.8.0 P1-1): recording-time elision is unsafe`

## `crates/wool-gpu/src/resource/texture_at_cache.rs`

- 3: `//! Tequila since 0.3.0; ´WOOL_TEXTURE_AT_CACHE=0´ (or ´off´/´false´) turns it off.`

## `crates/wool-gpu/src/rr.rs`

- 26: `// Tequila 94e3ef8 lets fades reuse guides for up to 600 frames. These`

## `crates/wool-gpu/src/rr/convert.rs`

- 934: `// Bits 2 and 3 already describe Tequila's depth-aware hit filter.`
- 1138: `/// VODKA #4047: no embedded root signature (Wine's compiler drops it);`

## `crates/wool-gpu/src/rr/water.rs`

- 5: `//! go. Ray Reconstruction then treats the moving water as that ground, and it flickers at night (VODKA's finding).`

## `crates/wool-gpu/src/rrhit.rs`

- 20: `//! Tequila: the ring is also keyed by the source's format, so the single-channel hit-distance texture`

## `crates/wool-gpu/src/rrraw/guides/surfaces.rs`

- 1345: `// Tequila keeps unscoped barriers by default (VODKA_SCOPED_BARRIERS),`

## `crates/wool-gpu/src/rrraw/state.rs`

- 2050: `/// Tequila's switch: ´WOOL_RR_RAW_TITLE=beer´ alone asks for a wanted raw boot; an explicit`
- 2059: `/// Tequila's thin lists do not capture the water and glass surfaces of a frame for a deferred`
- 2225: `// (LMB turns ´WOOL_RR_RT_BLEND´ off here; Tequila's host never latches`

## `crates/wool-gpu/src/rt.rs`

- 3856: `/// for its first build (vodka-rdna 48c2cb4, SousaTrashBin 747eec1).`
- 4765: `// Adapted from VGLALALA/vodka-rdna 9cd83d07 and VODKA #1568.`
- 6751: `/// Adapted from iceboerg00's AMD fork 5414ec2 via VGLALALA/vodka-rdna 6b35050`
- 6752: `/// and VGLALALA's VODKA #1160.`
- 6783: `// Tequila v0.2.0 (vaststudios, VODKA #669). Only allocate for an actual size query.`
- 9012: `// Tequila: a build's scratch over an earlier build's results, or its`
- 11598: `// The periodic report doubles as the stale-table sweep (VODKA v0.7.7`
- 15124: `/// static levels). Tequila's host structures always go through the`

## `crates/wool-gpu/src/rt/opt.rs`

- 37: `// In Tequila the replacement loader treats "0" as a folder name.`

## `crates/wool-gpu/src/rt/prebuild.rs`

- 24: `/// Shapes kept at most (VODKA v0.8.0's bound): a frame's working set of`
- 32: `// Use Tequila's complete u32 shape key (including procedural AABBs).`

## `crates/wool-gpu/src/sampler.rs`

- 413: `// Tequila 94e3ef8: leave WOOL_MIP_BIAS to the shared host policy.`

## `crates/wool-gpu/src/shader_cache.rs`

- 365: `// even when the environment is identical (vodka-rdna 48f5910).`
- 385: `/// The translator's sources as one digest (the ´SOURCES_DIGEST´ of VODKA's`
- 840: `/// ´raw_uav_shift_base´, and ´packed_shifts´ (with VODKA's BLAKE3 entry digest);`

## `crates/wool-gpu/src/shader_replace.rs`

- 437: `// iws322112 via lucasreis1 (vodka-rdna #51) and m0rsec (VODKA #1192,`
- 446: `// Tequila 0.4.0 multi-GPU safety (audits/audit-gpu-vram-shaders.md). The Wave 7`
- 1376: `/// folder above stands for the same program (else the translation does: Tequila replaces neither`

## `crates/wool-gpu/src/shadow.rs`

- 1063: `// Tequila v0.2.0 (#641). ´cut´ returns disjoint requests in address order,`

## `crates/wool-gpu/src/slfg.rs`

- 19: `/// Native Pause/Map/Settings without live preview, in addition to Tequila’s F10 menu.`
- 83: `// Keep Tequila's recovery after persistent SDK query failures and`

## `crates/wool-gpu/src/slotfree.rs`

- 318: `/// Adapted from lemonteaau's iceboerg00's AMD fork#209 via vodka-rdna`

## `crates/wool-gpu/src/stall.rs`

- 68: `/// Submitting lists to the card's driver (from LMB v0.6.3).`

## `crates/wool-gpu/src/streamline.rs`

- 665: `// Adapted from timorjay, VODKA #979.`

## `crates/wool-gpu/src/texevents.rs`

- 2911: `/// its note as written) back out (VODKA v0.7.7 7b81822).`
- 3187: `/// (VODKA v0.7.7 7b81822).`
- 4249: `// level refresh (VODKA v0.7.7 7b81822).`
- 5525: `/// ´WOOL_OBJECT_DEDUP´ (default on, ´0´ turns it off; ported from VODKA`
- 5672: `/// first-seen order is kept within each group (VODKA v0.7.7 7b81822).`
- 5684: `/// (´crate::descriptor::drain_batch´, VODKA v0.7.7 7b81822): identical`
- 8406: `// slot (VODKA v0.7.7 7b81822).`
- 8855: `/// A1 (LMB v0.6.1): passes begin past where the last one`

## `crates/wool-gpu/src/texheap.rs`

- 603: `/// VODKA v0.7.7's two blocks past the budget (´7132b81´): a sample past the`
- 606: `/// While an idle rollback runs (´crate::cardmem::idle_rollback´, Tequila`

## `crates/wool-gpu/src/tonemap.rs`

- 186: `/// The HDR tone mapping's switches as the start gives them (LMB's ´hdr::settings_from´).`

## `crates/wool-gpu/src/vendor.rs`

- 82: `// VODKA v0.9.0-rc.2 (#4149, #4322). RTX 50 and RX 9000 have seen`

## `crates/wool-gpu/src/w4.rs`

- 14: `//! - ´WOOL_W4_MEMO_V2´ (default off, ´1´ turns it on): LMB's`
- 15: `//!   second transient table memo. Tequila's own transient table memo`

## `crates/wool-gpu/src/watch.rs`

- 620: `/// VODKA #1019). Both inputs are ordered by start: ´ask_run´ visits the`
- 1007: `/// since then reads. After LMB v0.8.0 (´dirty_4k_spans´).`
- 1507: `/// elsewhere; ´0´: off). Ported from the Darner fork (´DARNER_GUARD_HOT´,`

## `crates/wool-gpu/tests/v072_cache_compat.rs`

- 1: `//! Release guard for v0.7.2 (eeb86ae); in Tequila the two source digests are`
- 2: `//! Tequila's own (its translator carries its rules), pinned at the v0.7.3 sync. Run after building wool with the release DXC.`
- 3: `//! Set VODKA_SHADER_REPLACE_DIR to check a staged package instead of the build tree.`
- 331: `// From the published vodka-win64.zip (SHA-256`

## `crates/wool-hle/src/modules/achievements/worker.rs`

- 111: `// LMB's known notifiers. Look up loaded modules only, so disabled or`

## `crates/wool-hle/src/modules/apu/workers.rs`

- 34: `// Use LMB's logical scaling within Tequila's fast-core placement.`

## `crates/wool-hle/src/modules/dstorage.rs`

- 245: `/// Adapted from VGLALALA/vodka-rdna#80 (@ddxsuperman) and`
- 2240: `/// to the system while this one is written (Tequila ´WOOL_DSTORAGE_PREFETCH´, on by default).`
- 2709: `// Recovery and regression cases adapted from Elijah-J, vodka PR #2619,`
- 3116: `// Under Tequila's urgent-first tie-break at clock == 0, put the`
- 3148: `// despite Tequila's urgent-first tie-break when clocks are equal.`

## `crates/wool-hle/src/modules/dstorage/inflate_cache.rs`

- 228: `Some(24..) => 256, // Tequila v0.2.0: RAM headroom beside PSO retention on 24-47 GB`

## `crates/wool-hle/src/modules/dstorage/store.rs`

- 167: `// @fantastic-candy (skuza-oss/vodka#2181) for the batched writer.`

## `crates/wool-hle/src/modules/gameinput/mnk.rs`

- 5: `//! Darner's ´mnk.rs´ (v2026.12.04.01): keys and mouse buttons press the`

## `crates/wool-hle/src/modules/gameinput/mouse.rs`

- 840: `// and Darner bindings.ini names (A, X, Y, B, LB, RB, LS, RS, Menu, View, DpadUp, MoveUp, ...),`
- 2025: `/// Raw Input deltas; centre-lock matches Darner/FPS relative-mouse behaviour (#1063).`
- 2521: `/// Converts raw mouse counts into a responsive right-stick vector using Darner's`
- 2545: `// Exponential smoothing (~20 ms tau, matching Darner's mnk.rs)`
- 2562: `// Darner radial deadzone clear (0.24 floor, linear to 1.0) preserving exact angle.`

## `crates/wool-hle/src/modules/gameinput/playstation.rs`

- 1105: `/// session left the pad routed to its internal speaker — LMB #163).`
- 1275: `#[allow(dead_code)] // live setting in upstream; VODKA sets it at start`
- 1292: `/// [´present´] for the runner (VODKA's name for it).`
- 2451: `false, // VODKA: no settings overlay`
- 2457: `// VODKA: the map's touchpad pan and pinch zoom are not`
- 2458: `// ported (VODKA's map hooks differ from upstream's`

## `crates/wool-hle/src/modules/placement.rs`

- 591: `// Outside a split, keep Tequila's protection against oversubscribing`
- 642: `// Decoupled from ´selected.bound´ (LMB B4): spare E-cores`

## `crates/wool-hle/src/modules/waits.rs`

- 340: `// Tequila already accounts for the fast-core / L3-domain restriction.`
- 377: `// Tequila's run_phases detour is build-dependent. Reserve all eight`

## `crates/wool-hle/src/modules/xasync.rs`

- 567: `// Adapted from pLexiiCoGrapher's VODKA #1391. Immediate dispatch or`
- 916: `// Provider overlap reported by pLexiiCoGrapher in VODKA #1391. As in`
- 1485: `// Adapted from pLexiiCoGrapher's VODKA #1391. Cancellation can release the`

## `crates/wool-hle/src/modules/xasync/tests/monitors.rs`

- 1: `//! Queue monitor lifetime regression reported by pLexiiCoGrapher in VODKA #1391.`

## `crates/wool-hle/src/modules/xasync/tests/provider_lifetime.rs`

- 1: `//! Provider overlap reported by pLexiiCoGrapher in VODKA #1391.`

## `crates/wool-hle/src/mousehook.rs`

- 47: `/// Radians per mouse count at ´sensitivity = 1.0´ (Darner's default).`

## `crates/wool-hle/src/mouselook.rs`

- 1: `//! Native 1:1 mouse aiming for retail b99f876b, ported from Darner's`
- 16: `//! globals, as Darner reads them). The weapon wheel gives the mouse back to`
- 19: `//! On the title's menus and map the cursor shows and points (Darner's map`
- 52: `/// Radians per mouse count at a zoom scale of 1 (Darner's default).`
- 1146: `// ---- The map and the menus (Darner's map and fwui hooks) ----`
- 1184: `/// Map drag: Darner's default 2.5, at which the map follows the cursor 1:1.`
- 2242: `/// End to end: the real ´vodka-raw-mouse´ thread notices a later`

## `crates/wool-hle/src/native_actions.rs`

- 4: `//! aiming (´mouselook´), Darner map/menu mouse, ´VehicleAutoCenter´, and full`

## `crates/wool-hle/src/rrtitle.rs`

- 258: `/// ´route_pick´ as Tequila's ultrawide patch leaves it at any output other than 1920x1080:`

## `crates/wool-hle/src/rtultra.rs`

- 20: `//! Tequila: ´apps/wool/src/gi_ultra.rs´ already rewrites the three Q3 remap ranges in the`
- 632: `// Tequila exposes the two cumulative evaluation counters through rr::status().`

## `crates/wool-hle/src/settings/look.rs`

- 1: `//! The settings menu's new look, as Darner's F1 menu draws it: the whole`
- 689: `/// The sizes of the new look's text: kept value, message key, scale (as Darner's).`
- 2097: `// As Darner's tab bar: a narrow strip over the list's width, each tab a light see-through`
- 3273: `/// A picture of the look in ´WOOL_MENU_SHOT´ (a .ppm file), to compare with Darner's.`

## `crates/wool-loader/src/callhook.rs`

- 1: `//! Ported from Darner (darner-loader ´callhook.rs´, v2026.12.04.01).`

## `crates/wool-loader/src/tls.rs`

- 505: `// Fast path: keep Tequila's direct thunk patching when neither optimization is enabled.`
- 1275: `/// Tequila sends PROCESS_ATTACH on title-main and THREAD_ATTACH on workers.`

## `crates/wool-modman/src/lib.rs`

- 1: `//! Tequila's mods folder: what is in it, and the few file moves that manage it.`

## `crates/wool-pipeline/src/packfile.rs`

- 2517: `// CRC-32/ISO-HDLC, matching LMB's zlib checksum (including incremental shard reads).`

## `crates/wool-recomp/src/lib.rs`

- 8: `//! functions whole with clean-room Rust implementations. In Tequila the loader`

## `crates/wool-recomp/src/tupdate.rs`

- 103: `/// ´wool_loader::patch´ here; in Tequila the loader passes it in, since the`
- 348: `/// Stand-in for the loader's ´patch´ (Tequila injects it): writes ´new´`
- 562: `// Tequila's sync.rs has no TARGET_RANGES table: its public detour`

## `crates/wool-shader/src/emit/abi.rs`

- 30: `/// off (Tequila's default) nothing changes. From the Tequila 0.2.0 waves`

## `crates/wool-shader/src/emit/bitcode.rs`

- 1266: `// Cone split adapted from Arkenoz's vodka PR #1141 (1dad346e).`
- 1778: `/// VGLALALA, vodka-rdna #164 (cool_fox), via VODKA v0.7.7 (´WOOL_JOIN_EDGES=1´):`
- 2662: `/// ´WOOL_JOIN_EDGES´ (VODKA v0.7.7, ´RDNA#164´): [´Module::skip_empty_edges´] before the`
- 3020: `// VODKA v0.7.7 (´WOOL_JOIN_EDGES´, vodka-rdna #164).`
- 3120: `/// conservatively non-finite (Tequila 0.3.0's blue-night / golden-interior NaN blowout:`

## `crates/wool-shader/src/emit/bitcode/d2.rs`

- 93: `/// Tequila performs descriptor placement during the shared LICM walk, before`

## `crates/wool-shader/src/emit/bitcode/load_vec.rs`

- 522: `// Tequila lowers shifted(off, s) to UMax(off, off+s). Only substitute`

## `crates/wool-shader/src/emit/bitcode/mesh_fold.rs`

- 685: `// Tequila's lane-pair verifier is private to that pass. Check the same`

## `crates/wool-shader/src/emit/bitcode/opt.rs`

- 2409: `// Tequila's IR has no ´half´ type, so each lane is a zero-high`
- 2424: `// LMB v0.6.3 ´u32_range´ (´WOOL_BITCODE_PASSES´): clamps a whole-function`
- 2811: `// VODKA #3969. Merges and diamond fusion can expose another negation.`
- 4362: `// Coordinator hook: LMB's pre-lowering retry for split waves also needs made::find and structure_wide_tests.`
- 11072: `// ´WOOL_LEGACY_MUL_FAST=0´ (Tequila, from nerofrizzy's 86cb4e1)`
- 12109: `// Wave 4 (LMB v0.6.3): ´WOOL_LICM_CBUF´ also hoists from the`
- 15080: `/// [´DEAD´], ´WOOL_SHADER_SINK_LCA´ (LMB v0.6.3): moves pure values`
- 15197: `/// ´WOOL_E3_DEMAND_SINK´ (LMB v0.6.3 lever 7): moves read-only loads`
- 18285: `// Adapted from hodenbaer's ped_searches fixture in skuza-oss/vodka#1489`
- 18287: `// LeagueRaINi (the AMD fork#1026) and VGLALALA (vodka#1162).`

## `crates/wool-shader/src/emit/bitcode/opt/amd_branches.rs`

- 3: `//! and LeagueRaINi's the AMD fork #1026, via VGLALALA/vodka-rdna 6b35050 and 1d86ea3.`
- 58: `/// record search (LeagueRaINi, the AMD fork#1026, VGLALALA, vodka#1162).`

## `crates/wool-shader/src/emit/bitcode/opt/bitcode_passes.rs`

- 411: `// LMB v0.6.3: a value metadata names is read whatever the lane.`
- 999: `// LMB v0.6.3: drop the replaced casts at once, so no pass between`
- 1235: `// (LMB v0.6.3: a looser outer clamp must keep the inner one).`
- 1519: `/// LMB v0.6.3 lever 10 (´u32_range´): removes ´UMin(x, K)´ where the`

## `crates/wool-shader/src/emit/bitcode/opt/bounded_loops.rs`

- 3: `//! Tequila has no guard tags. Match lower::count_iteration structurally,`

## `crates/wool-shader/src/emit/bitcode/opt/finite_legacy_mul.rs`

- 7: `//! same gates Tequila's own ´FMad´ contraction has, plus overflow, ´-0.0´`
- 19: `//! - Tequila records no legacy-product sites, so a guard is recognised by its`
- 25: `//! - Contraction keeps Tequila's ´fast_fp && allow_fmad_contract´ switch and`
- 1256: `/// product: Tequila's switches for ´FMad´ are on, neither instruction is in`
- 1400: `/// (with no legacy sites recorded, a stricter subset of the adds Tequila's`

## `crates/wool-shader/src/emit/bitcode/opt/flm3.rs`

- 10: `//! a ´legacy product + c´ it leaves becomes one ´FMad´ under Tequila's own`
- 19: `//! - Tequila records no guard sites: a guard is recognised by its shape, and`

## `crates/wool-shader/src/emit/bitcode/opt/half_lanes.rs`

- 19: `//! Tequila's IR has no ´half´ type (16-bit floats are integer bits, widened by`
- 21: `//! as zero-extended ´i32´ words rather than LMB's native ´half´ values. Every`

## `crates/wool-shader/src/emit/bitcode/opt/mesh_fold_v2.rs`

- 443: `/// ´WOOL_MESH_GUARD_MERGE´ (LMB v0.6.3, standalone form): a run of`

## `crates/wool-shader/src/emit/bitcode/opt/pressure.rs`

- 11: `// Tequila stores these launch parameters on Shader, outside Module.`
- 111: `/// half registers allowed (LMB v0.6.3 ´keeps_occupancy´, with Ada's and`

## `crates/wool-shader/src/emit/bitcode/opt/trial.rs`

- 1: `//! Rollback-safe trial rewrites. Ported from LMB v0.6.3`
- 6: `//! writer would reject ([´Module::ssa_check´]), is undone in full. Tequila's`
- 30: `#[allow(dead_code)] // LMB v0.6.3 API; the in-tree callers take prefixes.`

## `crates/wool-shader/src/emit/bitcode/pass.rs`

- 21: `//! [´PassConfig´] is the switch snapshot one ´optimise´ run reads (LMB's`
- 22: `//! ´PassConfig::resolve´), over Tequila's own switches: Tequila's driver`

## `crates/wool-shader/src/emit/bitcode/uniform_analysis.rs`

- 12: `//! Hardened against LMB in two places, both only ever lowering a level:`

## `crates/wool-shader/src/emit/bitcode/uniformity.rs`

- 8: `//! ([´super::uniform_analysis::uniform_analysis_on´]) instead of LMB's`

## `crates/wool-shader/src/emit/bitcode/verify.rs`

- 15: `//! Tequila's passes may leave unreached blocks behind (the writer omits`
- 18: `//! LMB, a phi nobody reads is only type-checked, since DCE drops it.`

## `crates/wool-shader/src/emit/by_hash.rs`

- 127: `// Tequila keeps this on by default (VODKA 0.7.1 ships it opt-in): it is the confirmed`
- 134: `// Private A/B for CS_TemporalResolve2_Water, adapted from PoolBoyVI's VODKA #1285.`
- 517: `/// ´LMB´ v0.6.1 per-shader tune table entries that genuinely disable hoisting`
- 523: `(0x5e197ce95da2d6ad, OptProfile::NoHoist), // LMB: licm/deschoist/sink off`
- 524: `(0x6697dff15287e544, OptProfile::NoHoist), // LMB: licm/deschoist/sink off`
- 774: `/// range keeps exact 64-lane ´WaveWide´. Ported from skuza-oss/vodka PR #1850 (motixo,`
- 840: `// Coordinator: wire VODKA lower.rs array_kind and cube_direction plus shader.rs TextureCubeArray (kind 9).`
- 905: `/// VGLALALA/vodka-rdna 6b35050 and iceboerg00's AMD fork 526e909. This loses`
- 1024: `/// (LMB v0.6.3 opens all ten only on that request).`
- 1030: `/// Unset (or anything else): the nine tiled shadow programs Tequila has always opened, all`
- 1034: `/// (LMB v0.6.3's default).`
- 1036: `/// ´1´, ´on´ or ´true´: all ten (LMB v0.6.3's opt-in).`
- 1092: `/// CS_ShadowRenderTiledCascadesAlphaCB: the sun's tiled shadow route LMB v0.6.3`
- 1103: `/// LMB v0.6.3's switch of the same name does.`
- 1251: `/// (the PCG blur's sample count taken as zero, LMB's ´bypass_rt_spatial_filter´)`
- 1364: `// Tequila's paired and guarded shadow routes take priority over LMB's`

## `crates/wool-shader/src/emit/by_hash/code.rs`

- 589: `// f73e22b, via aqu1nex (VODKA #533). Full resolution dispatches`
- 617: `// PoolBoyVI, VODKA #1285. The nine history candidates are in-bounds`
- 669: `// #5225. Backported by MarkPorohnja in VODKA #902.`
- 2698: `// geektechniquestudios (#2998), via rinsrevenge (VODKA #404).`

## `crates/wool-shader/src/emit/by_hash/cube_arrays.rs`

- 5: `// Not yet consumed by lower.rs: VODKA v0.8.1's ´array_kind´ (lower.rs 394-400 and its`

## `crates/wool-shader/src/emit/by_hash/reflection_tests.rs`

- 1: `//! Ultra GI reflection rules, adapted from MarkPorohnja's VODKA #902 tests.`

## `crates/wool-shader/src/emit/by_hash/rules.rs`

- 5: `// The finite-math rules by program hash ported from LMB v0.6.1 are not lowering`

## `crates/wool-shader/src/emit/by_hash/sun_tile_tests.rs`

- 14: `// Tequila: on by default (the confirmed 16x16 sun-tile fix); 0/off/false turn it off.`

## `crates/wool-shader/src/emit/by_hash/tune_table.rs`

- 13: `//! shaders. Tequila's existing profile and guarded shadow policies remain separate.`
- 322: `f.u64(u64::from_le_bytes(*b"tune_vec")); // Tequila reserves tag 12 for OptProfile.`
- 335: `// Tequila has no Blackwell cliff pass. Keep the inactive flag in the encoding.`

## `crates/wool-shader/src/emit/by_hash/whole.rs`

- 63: `// 0x2889 took lane pairs before (LMB #67/#88, list below): two console lanes`
- 271: `// megafist-dragon, VODKA #468, via recompdev/tequila 94e3ef88; paired-lane route`
- 285: `// VGLALALA/vodka-rdna #39 (c72843e4).`

## `crates/wool-shader/src/emit/const_fold.rs`

- 64: `/// LMB W11 v1 encoding. Include this digest alongside the exact base and`

## `crates/wool-shader/src/emit/exchanges.rs`

- 14: `//! what the first still reads. That is the cross-block free-bank liveness LMB`
- 35: `//! Only with ping-pong banks (opt-in since VODKA v0.8.0 #2835, ´WOOL_PINGPONG_EXCHANGE=1´):`
- 635: `/// as before (LMB v0.6.3): its dwords added now if the LDS array is not`
- 1312: `// (gathering needs the ping-pong banks, opt-in since VODKA v0.8.0 #2835)`

## `crates/wool-shader/src/emit/f16native.rs`

- 13: `//! It needs no device feature beyond SM 6.6. (When VODKA's ´FAST_FP´ path is`

## `crates/wool-shader/src/emit/hdr_join.rs`

- 10: `//! Tequila (Wave 10E port, B-H4 ´emit/shader.rs´ wiring): a joined program binds ´b13 space50´,`

## `crates/wool-shader/src/emit/lower.rs`

- 37: `/// (´WOOL_EXCHANGE_GATHER´, LMB v0.6.3), a child module likewise.`
- 40: `/// ´v_perm_b32´ and ´v_movrels_b32´ lowering (´WOOL_PERM_SHORT´, LMB v0.6.3), a`
- 60: `/// Adapted from lemonteaau's iceboerg00's AMD fork#209 via vodka-rdna 1d86ea3.`
- 550: `/// An opt-in switch (´1´, ´on´, ´true´ or ´yes´): off unless set. VODKA v0.7.7's`
- 562: `/// ´WOOL_LOOP_EXIT=1´ (VODKA v0.7.7, Aintor's vodka-rdna #159 and cool_fox): a loop latch`
- 571: `/// ´WOOL_UNIFORM_FIRST_LANE=1´ (VODKA v0.7.7): a ´v_readfirstlane_b32´ of a value every`
- 685: `/// one bad texel over the screen (the blue-night and golden-interior blowouts of Tequila`
- 690: `/// results (LMB v0.6.1 ´by_hash::DECAL_FINITE_MATH´): ´1´ guards`
- 749: `/// (VODKA v0.7.7.)`
- 769: `/// Aintor (vodka-rdna #159) and cool_fox, via VODKA v0.7.7. A limit exit through the`
- 1794: `/// Single-wave Wave32 LDS broadcasts lowered to ´waveReadLaneAt´ (LMB v0.7.0).`
- 2887: `/// [´scan_blocks´] go through LDS (LMB v0.6.3).`
- 2928: `/// ´all´ (or ´on´, ´1´): every compute program, as LMB v0.6.3 has it.`
- 4732: `/// of VIctory-Belobug-AMD ´72e748ea´ / Darner ´builder_fences´).`
- 6349: `// (´WOOL_F1_FAST_SCAN´, LMB v0.7.0: with no LDS scratch, the host's wave`
- 6564: `/// Masked wave64 port from #5857 and #5459 via lucasreis1, vodka-rdna #51.`
- 8336: `/// Keeps VODKA's 1-op ´FAST_FP´ ´legacyF32ToF16´ fast path when ´fast_fp()´ is on;`
- 8662: `// Native clamp for med3(x, lo_const, hi_const) (ported from longroad 630bdb4 / Darner).`
- 11575: `// Darner builder_fences): the leaf and node writes before an atomic are`
- 18439: `// #2573 (popgirl993, VODKA v0.7.7): a wide pixel wave contains two`
- 21324: `/// ´discard(cond)´ in DXIL block ´block´, once per condition and block (#2512, VODKA`
- 23710: `/// VODKA v0.8.0 PR #2835: with ´WOOL_PINGPONG_EXCHANGE´ unset, the translator leaves the`
- 23741: `/// VODKA v0.7.7's ´only_a_dominated_natural_exit_can_fold´ (´WOOL_LOOP_EXIT´).`

## `crates/wool-shader/src/emit/lower/join_tests.rs`

- 1: `//! Descriptor joins after a per-lane skip (VODKA #455, the AMD fork #419).`

## `crates/wool-shader/src/emit/mod.rs`

- 238: `// VGLALALA, vodka-rdna #76. Keep v0.7.0's default pass mask on the`
- 657: `/// Adapted from VGLALALA/vodka-rdna 91aa79c. Fast math can spread NaN/Inf`
- 1000: `// reads it: every form and retry below starts from this program (as Darner's`
- 1236: `// VGLALALA, vodka-rdna #63 (v1.3.3, retained in v1.4.0). Keep this`
- 2847: `/// ´WOOL_GFX_STATIC_SAMPLER_ROOT´ (default on): LMB's dense title-sampler`

## `crates/wool-shader/src/emit/partial_wave_tests.rs`

- 1: `// Adapted from lanjak's #5459 tests via lucasreis1, vodka-rdna #51.`

## `crates/wool-shader/src/emit/postfx.rs`

- 4: `//! Darner's notes, and the gradient after ZiZc3's patch "No Dark Edges". The matchers are`
- 5: `//! Darner's, shape for shape and constant for constant; its whole-screen overlay strip is not`
- 729: `// (Darner's test asks for its overlay strip here; it is not ported)`

## `crates/wool-shader/src/emit/rayquery.rs`

- 43: `// Tequila builds triangle-only BLASes. Keep this flag static on both paths.`

## `crates/wool-shader/src/emit/sites.rs`

- 10: `//! loads. Tequila currently handles these through its hardware RT replacements.`
- 1223: `// Tequila keeps heap-selected acceleration structures alive only for replacement`

## `crates/wool-shader/src/emit/widen_tests.rs`

- 171: `/// (VODKA #468).`

## `crates/wool-shader/src/ir.rs`

- 1575: `// Port of Darner water mosaic fix (´water_shading:CS_TransmissionVolumetrics_Tiled´):`

## `crates/wool-shader/src/lib.rs`

- 257: `// Native 4K FPS Wave 2 (VODKA v0.7.7 shader fixes + LMB safety/tune profiles)`
- 266: `// Native 4K FPS Wave 3 (LMB v0.6.3 exchanges/perm/guarded_facts/uniformity/by_hash/const_fold)`
- 272: `// Native 4K FPS Wave 4 (LMB v0.6.3 native F16, ULDC, bitcode_passes, sink/hoist/cliff, tune_table, sites, uber_spec, canon)`
- 298: `// Native 4K FPS Wave 5 (LMB v0.6.3 RR RT blend, W4 byte/early/span, E3 load_vec_wide/uniform_viewid)`
- 305: `// LMB v0.6.3 CS_SortRayTiles: LDS scan behind lane loops, limits at loop exits`

## `crates/wool-shader/src/structure.rs`

- 143: `/// to the software walks ("lane conditions too large"). Ported from LMB v0.6.1`

## `crates/wool-shader/tests/shadow_atlas.rs`

- 99: `// vodka-rdna keeps no replacement shader sources (they come from VODKA's release).`
- 136: `return; // vodka-rdna uses the release pack.`
- 173: `return; // vodka-rdna uses the release pack.`

## `crates/wool-shader/tests/shadow_rays.rs`

- 2: `//! classifier (vodka #468), read from their data files as ´emit::by_hash´ reads them`
- 44: `/// vodka #468 lists the shadow rays alone there, and so does this port.`

## `crates/wool-ultrawide/src/lib.rs`

- 9: `//! in the title's folder. "VODKA" in the notes below is the host program.`
- 39: `/// VODKA owns the heap, alias pool and back-buffer sizes.`
- 63: `/// [´start´] uses VODKA's pools where they cover the ini settings. With`
- 64: `/// an explicit ´custom´ size, always use VODKA's pools and apply only`
- 65: `/// the resolution, aspect and UI patches at that size, for VODKA's own`
- 68: `/// block, the render-target heaps and the page pool are left to VODKA`
- 120: `/// VODKA: whether the patches [´start_at´] asked for are in the game, for`
- 133: `/// VODKA's back-buffer budget for a [´start_at´] ´hosted´ run makes room for it.`

## `crates/wool-ultrawide/src/options.rs`

- 158: `/// VODKA sizes the back-buffer block, render-target heaps and page pool at stock-byte-checked sites.`
- 228: `/// VODKA: asked per-monitor DPI aware. vodka.exe is not DPI aware at startup, so Windows answered with the size`

## `crates/wool-ultrawide/src/patches.rs`

- 207: `/// VODKA: whether its own capacities (´apps/wool´ hooks: a 3840 MB write-combined heap committed on demand, a 2 GB`
- 247: `// VODKA (´hosted´): its own capacities patch these heap rows, the page pool's count and the back buffers' block from`
- 288: `// VODKA (´hosted´) sizes this block itself (apps/wool hooks' backbuffer_budget).`
- 1029: `/// VODKA: whether the patcher's writes may still land, for a host that has to size memory from the outcome`
- 1180: `// VODKA (´hosted´) grows the page pool itself.`
- 1207: `// VODKA: built into vodka.exe, whose own image is large enough to look like a candidate; skip it.`

## `shaders/replace/0aa7934094794dbf.compute.hlsl`

- 1: `// Adapted from iws322112, #183 via lucasreis1, vodka-rdna #51.`

## `shaders/replace/191ecaed66eea3b1.compute.hlsl`

- 25: `// jstBRA (#5603, 9e7b1c3c48) and ly05010419 (VODKA #939). The tile list is R32_UINT, so`

## `shaders/replace/raw/neat_trace_shadow_rays.hlsli`

- 120: `// Vector loads and cached view shifts by ZerefDragnee1l (#3765), via recompdev/tequila`

## `shaders/replace/trace_shadow_rays.hlsli`

- 141: `// Vector loads and cached view shifts by ZerefDragnee1l (#3765), via recompdev/tequila`

## `tools/descriptor_locks.rs`

- 9: `// Compare the actual wooL 64-stripe map with Darner-derived 1024/16384 caps.`
- 10: `// Adapted from Darner scripts/rtx3070/descriptor_locks.rs.`
