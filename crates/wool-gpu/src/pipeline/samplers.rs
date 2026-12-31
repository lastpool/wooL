//! Static samplers given to NVIDIA's Windows driver in one order in every run.
//!
//! The driver gives each distinct static sampler a place in a table of the
//! device's when a root signature with it is made, first come first served,
//! and a compiled pipeline holds its samplers' places. So does its cached
//! blob (`super::blobs`), and the driver takes the blob in a later run
//! whatever the places are then: the pipeline samples through other samplers,
//! with no error. The pipeline workers' order differs from run to run, so a
//! first start was right and the next ones showed blocky shadows and dark
//! skin (#1858, #3431; gamingwithhomie/wool #1554, #1607).
//!
//! So the title's 27 static samplers ([`TITLE`]) are made right after the
//! device, in the table's order, and kept ([`prime`]). The places are part of
//! a blob's name ([`places`]): blobs written before this are not read.
//! Only the base project's own blob names change: the serialized root signatures stay
//! byte for byte the same, so the driver's own shader cache still serves
//! what it holds, and pipelines without static samplers, AMD, Intel and Wine
//! are as before.
//!
//! Five of the 27 are anisotropic, with 2 to 8 samples: 150 of the title's
//! pixel programs read surfaces through them, the ground among them. They get 16
//! ([`texels`]), as the samplers the title binds do (`crate::sampler`). Those with
//! 16 have places of their own behind the 27 ([`WIDE`]), so no place moves, and
//! only the pipelines of those programs have other names and are made once more:
//! 704 of the 94,296 in a full list. `WOOL_STATIC_ANISO=0` leaves them as the title
//! has them, and every pipeline the name it had.

use std::sync::{Mutex, OnceLock};

use wool_shader::emit::StaticSampler;
use windows::Win32::Graphics::Direct3D::ID3DBlob;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory2, DXGI_CREATE_FACTORY_FLAGS, IDXGIAdapter1, IDXGIFactory4};

/// Filter, the three address modes, LOD bias (bits), anisotropy, comparison,
/// border, least and greatest LOD (bits).
type Words = [u32; 10];

/// Every static sampler of the title's shaders and of `shaders/replace`
/// (25 from #1858 + 2 pixel-shader samplers from #3431).
/// An entry's index is its place, which blobs are named by: none ever moves, and
/// a new one comes at the end of [`WIDE`].
const TITLE: [Words; 27] = [
    [0x15, 0x3, 0x3, 0x3, 0x0, 0x1, 0x1, 0x0, 0x0, 0x41400000],
    [0x15, 0x1, 0x1, 0x1, 0x0, 0x1, 0x1, 0x0, 0x0, 0x41400000],
    [0x0, 0x3, 0x3, 0x3, 0x0, 0x1, 0x1, 0x0, 0x0, 0x41400000],
    [0x14, 0x3, 0x3, 0x3, 0x0, 0x1, 0x1, 0x0, 0x0, 0x41400000],
    [0x95, 0x4, 0x4, 0x3, 0x0, 0x1, 0x4, 0x2, 0x0, 0x41400000],
    [0x15, 0x4, 0x4, 0x3, 0x0, 0x1, 0x1, 0x2, 0x0, 0x41400000],
    [0x15, 0x4, 0x4, 0x4, 0x0, 0x1, 0x1, 0x0, 0x0, 0x41400000],
    [0x0, 0x1, 0x1, 0x1, 0x0, 0x1, 0x1, 0x0, 0x0, 0x41400000],
    [0x95, 0x3, 0x3, 0x3, 0x0, 0x1, 0x4, 0x0, 0x0, 0x41400000],
    [0x14, 0x1, 0x1, 0x1, 0x0, 0x1, 0x1, 0x0, 0x0, 0x41400000],
    [0x55, 0x1, 0x1, 0x1, 0x0, 0x4, 0x1, 0x0, 0x0, 0x41400000],
    [0x0, 0x4, 0x4, 0x4, 0x0, 0x1, 0x1, 0x0, 0x0, 0x41400000],
    [0x15, 0x3, 0x1, 0x1, 0x0, 0x1, 0x1, 0x0, 0x0, 0x41400000],
    [0x14, 0x1, 0x1, 0x4, 0x0, 0x1, 0x1, 0x0, 0x0, 0x41400000],
    [0x55, 0x4, 0x4, 0x4, 0x0, 0x4, 0x1, 0x0, 0x0, 0x41400000],
    [0x14, 0x4, 0x4, 0x4, 0x0, 0x1, 0x1, 0x0, 0x0, 0x41400000],
    [0x55, 0x3, 0x3, 0x3, 0x0, 0x4, 0x1, 0x0, 0x0, 0x41400000],
    [0x55, 0x3, 0x3, 0x3, 0x0, 0x8, 0x1, 0x0, 0x0, 0x41400000],
    [0x55, 0x1, 0x1, 0x1, 0xbfc00000, 0x2, 0x1, 0x0, 0x0, 0x41400000],
    [0x15, 0x4, 0x4, 0x4, 0x0, 0x1, 0x1, 0x2, 0x0, 0x41400000],
    [0x15, 0x1, 0x1, 0x1, 0xbf000000, 0x1, 0x1, 0x0, 0x0, 0x41400000],
    [0x15, 0x3, 0x4, 0x1, 0x0, 0x1, 0x1, 0x0, 0x0, 0x41400000],
    [0x15, 0x4, 0x4, 0x1, 0x0, 0x1, 0x1, 0x0, 0x0, 0x41400000],
    [0x0, 0x4, 0x4, 0x1, 0x0, 0x1, 0x1, 0x0, 0x0, 0x41400000],
    [0x15, 0x3, 0x3, 0x1, 0x0, 0x1, 0x1, 0x0, 0x0, 0x41400000],
    // #3431: remaining two pixel-shader static samplers (linear mirror, point clamp/clamp/wrap)
    [0x15, 0x2, 0x2, 0x2, 0x0, 0x1, 0x1, 0x0, 0x0, 0x41400000],
    [0x0, 0x3, 0x3, 0x1, 0x0, 0x1, 0x1, 0x0, 0x0, 0x41400000],
];

/// The anisotropic ones of [`TITLE`] with 16 samples ([`texels`]), made behind it where they are
/// wanted. New ones come at the end here, and none can go to [`TITLE`] any more: it would move these.
const WIDE: [Words; 4] = [
    [0x55, 0x1, 0x1, 0x1, 0x0, 0x10, 0x1, 0x0, 0x0, 0x41400000],
    [0x55, 0x4, 0x4, 0x4, 0x0, 0x10, 0x1, 0x0, 0x0, 0x41400000],
    [0x55, 0x3, 0x3, 0x3, 0x0, 0x10, 0x1, 0x0, 0x0, 0x41400000],
    [0x55, 0x1, 0x1, 0x1, 0xbfc00000, 0x10, 0x1, 0x0, 0x0, 0x41400000],
];

/// The samplers with a place of their own in every run with the switch as it is.
fn lasting(finer: bool) -> impl Iterator<Item = &'static Words> {
    TITLE.iter().chain(WIDE.iter().filter(move |_| finer))
}

/// `WOOL_STATIC_ANISO`, on: whether the anisotropic samplers of the title's pixel programs read
/// slanted surfaces with 16 samples too. It names other blobs, so it is one of the switches in the
/// identity of the warm manifest (`super::manifest`), and `WOOL_ANISO_16`, which is none, does not
/// reach here.
fn programs_finer() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = programs_finer_from(std::env::var("WOOL_STATIC_ANISO").ok().as_deref());
        tracing::info!(on, "static samplers: the anisotropic ones of pixel programs read with 16 texels (WOOL_STATIC_ANISO)");
        on
    })
}

fn programs_finer_from(value: Option<&str>) -> bool {
    !value.is_some_and(|v| ["0", "off", "false", "no"].iter().any(|off| v.trim().eq_ignore_ascii_case(off)))
}

/// How many samples a sampler with these words takes at most in a pixel program: 16 for one of the
/// title's anisotropic ones where `finer`, else its own.
fn texels(w: &Words, finer: bool) -> u32 {
    let mut wide = *w;
    wide[5] = 16;
    if finer && w[5] > 1 && WIDE.contains(&wide) { 16 } else { w[5] }
}

/// The static samplers of a root signature, those a pixel program alone sees with their [`texels`]:
/// for a layout made of the translations themselves, not of what [`given`] gave out.
pub(crate) fn given_descs(samplers: &[D3D12_STATIC_SAMPLER_DESC]) -> std::borrow::Cow<'_, [D3D12_STATIC_SAMPLER_DESC]> {
    given_descs_as(samplers, programs_finer())
}

fn given_descs_as(samplers: &[D3D12_STATIC_SAMPLER_DESC], finer: bool) -> std::borrow::Cow<'_, [D3D12_STATIC_SAMPLER_DESC]> {
    let of = |s: &D3D12_STATIC_SAMPLER_DESC| {
        let pixel = s.ShaderVisibility == D3D12_SHADER_VISIBILITY_PIXEL;
        texels(&desc_words(s), finer && pixel)
    };
    if samplers.iter().all(|s| of(s) == s.MaxAnisotropy) {
        return samplers.into();
    }
    samplers.iter().map(|s| D3D12_STATIC_SAMPLER_DESC { MaxAnisotropy: of(s), ..*s }).collect::<Vec<_>>().into()
}

/// Part of the name of every blob with static samplers ([`places`]). Bumped
/// when a release must pass over earlier blobs with static samplers on native
/// Windows NVIDIA without touching serialized root signatures or the driver's
/// own shader cache.
const GENERATION: u32 = 1;

/// The samplers made, by place, and their root signatures: kept, so that the
/// driver keeps the places.
struct Made {
    samplers: Vec<Words>,
    _roots: Vec<ID3D12RootSignature>,
}

// SAFETY: D3D12 objects are free-threaded; these are only held.
unsafe impl Send for Made {}

/// Set by [`prime`] where the order matters (NVIDIA, native Windows).
static MADE: OnceLock<Mutex<Made>> = OnceLock::new();

/// Makes the title's samplers in their order. Called right after the device
/// is made, before anything else has a static sampler.
pub(crate) fn prime(device: &ID3D12Device) {
    if crate::host::on_wine() || !nvidia(device) {
        return;
    }
    let finer = programs_finer();
    let samplers: Vec<Words> = lasting(finer).copied().collect();
    let mut roots = Vec::with_capacity(samplers.len());
    for w in &samplers {
        match root_with(device, w) {
            Ok(root) => roots.push(root),
            Err(e) => {
                tracing::warn!(error = %e, sampler = ?w, "static samplers: one was refused, pipelines with any are not kept");
                let _ = MADE.set(Mutex::new(Made { samplers: Vec::new(), _roots: roots }));
                return;
            }
        }
    }
    tracing::info!(samplers = roots.len(), "static samplers: made first, in a fixed order (NVIDIA)");
    let _ = MADE.set(Mutex::new(Made { samplers, _roots: roots }));
}

/// `WOOL_STATIC_SAMPLER_BIAS=<levels>`: the title's own static anisotropic samplers of the
/// programs that fill the G-buffer (terrain, some objects) take this level bias and 16x, as
/// the samplers it binds do (`crate::sampler`). Unset: as the title has them.
fn world_bias() -> Option<f32> {
    static BIAS: OnceLock<Option<f32>> = OnceLock::new();
    *BIAS.get_or_init(|| {
        let bias = std::env::var("WOOL_STATIC_SAMPLER_BIAS").ok()?.trim().parse::<f32>().ok().filter(|b| b.is_finite())?;
        tracing::info!(bias, "static samplers: the anisotropic ones of the world take a level bias (WOOL_STATIC_SAMPLER_BIAS)");
        Some(bias.clamp(-8.0, 8.0))
    })
}

/// The static samplers of a program as its root signature gets them; `pixel`: a pixel program,
/// `world`: one that fills the G-buffer.
pub(crate) fn given(samplers: &[StaticSampler], pixel: bool, world: bool) -> std::borrow::Cow<'_, [StaticSampler]> {
    match world_bias().filter(|_| world && samplers.iter().any(plain_anisotropic)) {
        Some(bias) => samplers.iter().cloned().map(|s| sharper(s, bias)).collect::<Vec<_>>().into(),
        None => given_as(samplers, pixel && programs_finer()),
    }
}

fn given_as(samplers: &[StaticSampler], finer: bool) -> std::borrow::Cow<'_, [StaticSampler]> {
    if samplers.iter().all(|s| texels(&words(s), finer) == s.max_anisotropy) {
        return samplers.into();
    }
    samplers.iter().map(|s| StaticSampler { max_anisotropy: texels(&words(s), finer), ..*s }).collect::<Vec<_>>().into()
}

fn plain_anisotropic(s: &StaticSampler) -> bool {
    s.filter == 0x55 && s.mip_lod_bias == 0.0
}

fn sharper(mut s: StaticSampler, bias: f32) -> StaticSampler {
    if plain_anisotropic(&s) {
        s.mip_lod_bias = bias;
        s.max_anisotropy = 16;
    }
    s
}

/// What the name of a blob takes besides its root signature: the places of
/// its samplers. Empty without samplers and where the order does not matter.
/// For a sampler not in [`TITLE`] or [`WIDE`] the place is this run's own, and so
/// is the name: a later run never reads the blob. Call before the root signature is
/// made.
pub(crate) fn places(device: &ID3D12Device, samplers: &[StaticSampler]) -> Vec<u8> {
    let Some(made) = MADE.get().filter(|_| !samplers.is_empty()) else {
        return Vec::new();
    };
    let mut made = made.lock().unwrap_or_else(|e| e.into_inner());
    let Made { samplers: list, _roots: roots } = &mut *made;
    places_in(
        list,
        samplers,
        || {
            RUN_OWN.set(true);
            run()
        },
        |w| match root_with(device, w) {
            Ok(root) => roots.push(root),
            Err(e) => tracing::warn!(error = %e, "static samplers: refused"),
        },
    )
}

thread_local! {
    /// A name [`places`] made on this thread since [`take_run_own`] holds
    /// this run's own number.
    static RUN_OWN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether a name [`places`] made on this thread since the last call holds
/// this run's own number: its blob is never read in a later run, which must
/// not pass the pipeline over for it (`super::manifest`).
pub(crate) fn take_run_own() -> bool {
    RUN_OWN.replace(false)
}

/// What [`places`] puts in this run's names, for the identity of the
/// pipelines' warm manifest (`super::manifest`): nothing where the order does
/// not matter, the places of [`TITLE`] when [`prime`] made it whole, with
/// [`WIDE`]'s or without, or this run's own places when it refused one.
pub(crate) fn identity() -> &'static [u8] {
    let Some(made) = MADE.get() else {
        return b"unordered";
    };
    let made = made.lock().unwrap_or_else(|e| e.into_inner());
    if made.samplers.starts_with(&[&TITLE[..], &WIDE].concat()) {
        b"title places, and with 16 samples"
    } else if made.samplers.starts_with(&TITLE) {
        b"title places"
    } else {
        b"this run's places"
    }
}

fn places_in(
    made: &mut Vec<Words>,
    samplers: &[StaticSampler],
    run: impl Fn() -> u128,
    mut unlisted: impl FnMut(&Words),
) -> Vec<u8> {
    let mut places = Vec::with_capacity(samplers.len());
    for s in samplers {
        let w = words(s);
        let place = made.iter().position(|m| *m == w).unwrap_or_else(|| {
            tracing::warn!(sampler = ?w, "static samplers: one not in the list, its pipelines are compiled at every start");
            unlisted(&w);
            made.push(w);
            made.len() - 1
        });
        places.push((place as u32, (lasting(true).nth(place) != Some(&w)).then(&run)));
    }
    encode(&places)
}

fn encode(places: &[(u32, Option<u128>)]) -> Vec<u8> {
    if places.is_empty() {
        return Vec::new();
    }
    let mut name = b"sampler places".to_vec();
    name.extend(GENERATION.to_le_bytes());
    for &(place, run) in places {
        name.extend(place.to_le_bytes());
        if let Some(run) = run {
            name.extend(run.to_le_bytes());
        }
    }
    name
}

fn run() -> u128 {
    static RUN: OnceLock<u128> = OnceLock::new();
    *RUN.get_or_init(|| std::time::UNIX_EPOCH.elapsed().map_or(0, |t| t.as_nanos()) ^ u128::from(std::process::id()) << 96)
}

fn nvidia(device: &ID3D12Device) -> bool {
    // SAFETY: plain calls on live objects.
    unsafe {
        CreateDXGIFactory2::<IDXGIFactory4>(DXGI_CREATE_FACTORY_FLAGS(0))
            .and_then(|f| f.EnumAdapterByLuid::<IDXGIAdapter1>(device.GetAdapterLuid()))
            .and_then(|a| a.GetDesc1())
            .is_ok_and(|d| d.VendorId == 0x10de)
    }
}

fn words(s: &StaticSampler) -> Words {
    let [u, v, w] = s.address;
    [
        s.filter,
        u,
        v,
        w,
        s.mip_lod_bias.to_bits(),
        s.max_anisotropy,
        s.comparison,
        s.border,
        s.min_lod.to_bits(),
        s.max_lod.to_bits(),
    ]
}

fn desc_words(s: &D3D12_STATIC_SAMPLER_DESC) -> Words {
    [
        s.Filter.0 as u32,
        s.AddressU.0 as u32,
        s.AddressV.0 as u32,
        s.AddressW.0 as u32,
        s.MipLODBias.to_bits(),
        s.MaxAnisotropy,
        s.ComparisonFunc.0 as u32,
        s.BorderColor.0 as u32,
        s.MinLOD.to_bits(),
        s.MaxLOD.to_bits(),
    ]
}

fn root_with(device: &ID3D12Device, w: &Words) -> windows::core::Result<ID3D12RootSignature> {
    let sampler = D3D12_STATIC_SAMPLER_DESC {
        Filter: D3D12_FILTER(w[0] as i32),
        AddressU: D3D12_TEXTURE_ADDRESS_MODE(w[1] as i32),
        AddressV: D3D12_TEXTURE_ADDRESS_MODE(w[2] as i32),
        AddressW: D3D12_TEXTURE_ADDRESS_MODE(w[3] as i32),
        MipLODBias: f32::from_bits(w[4]),
        MaxAnisotropy: w[5],
        ComparisonFunc: D3D12_COMPARISON_FUNC(w[6] as i32),
        BorderColor: D3D12_STATIC_BORDER_COLOR(w[7] as i32),
        MinLOD: f32::from_bits(w[8]),
        MaxLOD: f32::from_bits(w[9]),
        ShaderRegister: 0,
        RegisterSpace: 0,
        ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
    };
    let desc = D3D12_ROOT_SIGNATURE_DESC { NumStaticSamplers: 1, pStaticSamplers: &sampler, ..Default::default() };
    // SAFETY: the description points at `sampler`, which lives through the
    // call; the blob is read before it is released.
    unsafe {
        let mut blob: Option<ID3DBlob> = None;
        D3D12SerializeRootSignature(&desc, D3D_ROOT_SIGNATURE_VERSION_1, &mut blob, None)?;
        let blob = blob.ok_or_else(windows::core::Error::empty)?;
        let bytes = std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize());
        device.CreateRootSignature(0, bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sampler(w: &Words) -> StaticSampler {
        StaticSampler {
            filter: w[0],
            address: [w[1], w[2], w[3]],
            mip_lod_bias: f32::from_bits(w[4]),
            max_anisotropy: w[5],
            comparison: w[6],
            border: w[7],
            min_lod: f32::from_bits(w[8]),
            max_lod: f32::from_bits(w[9]),
        }
    }

    #[test]
    fn the_titles_samplers_are_distinct() {
        let distinct: std::collections::HashSet<_> = lasting(true).collect();
        assert_eq!(distinct.len(), TITLE.len() + WIDE.len());
        assert_eq!(lasting(false).collect::<Vec<_>>(), TITLE.iter().collect::<Vec<_>>());
    }

    #[test]
    fn the_programs_samplers_are_finer_unless_that_is_turned_off() {
        for on in [None, Some(""), Some("1"), Some("on")] {
            assert!(programs_finer_from(on), "{on:?}");
        }
        for off in ["0", " OFF ", "false", "no"] {
            assert!(!programs_finer_from(Some(off)), "{off}");
        }
    }

    /// Each of the title's anisotropic ones has its finer one, and no other changes.
    #[test]
    fn only_the_titles_anisotropic_ones_are_read_with_16_samples() {
        let mut found = std::collections::HashSet::new();
        for w in &TITLE {
            let mut want = *w;
            if w[0] == 0x55 {
                want[5] = 16;
                assert!(found.insert(want) || w[5] == 8, "{w:?}");
                assert!(WIDE.contains(&want), "{w:?}");
            }
            let own = sampler(w);
            assert_eq!(words(&given_as(&[own], true)[0]), want);
            assert_eq!(words(&given_as(&[own], false)[0]), *w);
            let desc = |visibility| D3D12_STATIC_SAMPLER_DESC {
                Filter: D3D12_FILTER(w[0] as i32),
                AddressU: D3D12_TEXTURE_ADDRESS_MODE(w[1] as i32),
                AddressV: D3D12_TEXTURE_ADDRESS_MODE(w[2] as i32),
                AddressW: D3D12_TEXTURE_ADDRESS_MODE(w[3] as i32),
                MipLODBias: f32::from_bits(w[4]),
                MaxAnisotropy: w[5],
                ComparisonFunc: D3D12_COMPARISON_FUNC(w[6] as i32),
                BorderColor: D3D12_STATIC_BORDER_COLOR(w[7] as i32),
                MinLOD: f32::from_bits(w[8]),
                MaxLOD: f32::from_bits(w[9]),
                ShaderRegister: 3,
                RegisterSpace: 7,
                ShaderVisibility: visibility,
            };
            // A layout's own descriptions say the same, for a pixel program alone, and stay the rest.
            for (visibility, finer, want) in [
                (D3D12_SHADER_VISIBILITY_PIXEL, true, want),
                (D3D12_SHADER_VISIBILITY_PIXEL, false, *w),
                (D3D12_SHADER_VISIBILITY_VERTEX, true, *w),
                (D3D12_SHADER_VISIBILITY_ALL, true, *w),
            ] {
                let given = given_descs_as(&[desc(visibility)], finer)[0];
                assert_eq!(desc_words(&given), want);
                assert_eq!((given.ShaderRegister, given.RegisterSpace, given.ShaderVisibility), (3, 7, visibility));
            }
        }
        assert_eq!(found.len(), WIDE.len());
        // One that is not the title's stays as it is: it has no place that lasts.
        let mut other = TITLE[10];
        other[4] = 0.25f32.to_bits();
        assert_eq!(words(&given_as(&[sampler(&other)], true)[0]), other);
    }

    /// The finer ones have places that last, behind the title's, which stay where they were.
    #[test]
    fn a_finer_sampler_has_a_place_that_lasts() {
        let mut made: Vec<Words> = lasting(true).copied().collect();
        let run = || -> u128 { panic!("a place of this run's own") };
        for (at, w) in lasting(true).enumerate() {
            let name = places_in(&mut made, &[sampler(w)], run, |_| panic!("made anew"));
            assert_eq!(name[name.len() - 4..], (at as u32).to_le_bytes());
        }
        let title = places_in(&mut TITLE.to_vec(), &[sampler(&TITLE[10])], run, |_| panic!("made anew"));
        assert_eq!(title, places_in(&mut made, &[sampler(&TITLE[10])], run, |_| panic!("made anew")));
    }

    #[test]
    fn only_the_plain_anisotropic_ones_are_made_sharper() {
        for w in &TITLE {
            let (before, after) = (sampler(w), words(&sharper(sampler(w), -0.5)));
            if w[0] == 0x55 && w[4] == 0 {
                let mut want = *w;
                (want[4], want[5]) = ((-0.5f32).to_bits(), 16);
                assert_eq!(after, want);
            } else {
                assert_eq!(after, words(&before));
            }
        }
        assert_eq!(TITLE.iter().filter(|w| plain_anisotropic(&sampler(w))).count(), 4);
    }

    #[test]
    fn places_lookup_encodes_title_and_unlisted_with_generation() {
        use std::cell::Cell;
        let root = b"a serialized root signature".as_slice();
        let named = |places: &[u8]| super::super::blobs::name("compute", &[root, places].concat(), &[b"code"], "");
        let tag = |places: &[u32]| {
            let mut bytes = b"sampler places".to_vec();
            bytes.extend(GENERATION.to_le_bytes());
            places.iter().for_each(|p| bytes.extend(p.to_le_bytes()));
            bytes
        };
        let run_id = 0x0123_4567_89ab_cdef_0011_2233_4455_6677u128;
        let runs = Cell::new(0);
        let run = || {
            runs.set(runs.get() + 1);
            run_id
        };
        let made_now = Cell::new(0);
        let mut made = TITLE.to_vec();

        for (i, w) in TITLE.iter().enumerate() {
            let now = places_in(&mut made, &[sampler(w)], run, |_| made_now.set(made_now.get() + 1));
            assert_eq!(now, tag(&[i as u32]));
        }
        let two = places_in(&mut made, &[sampler(&TITLE[3]), sampler(&TITLE[5])], run, |_| unreachable!());
        assert_eq!(two, tag(&[3, 5]));
        assert_eq!((runs.get(), made_now.get(), made.len()), (0, 0, TITLE.len()));

        let mut other = TITLE[0];
        other[4] = 0.25f32.to_bits();
        let first = places_in(&mut made, &[sampler(&TITLE[2]), sampler(&other)], run, |w| {
            assert_eq!(*w, other);
            made_now.set(made_now.get() + 1);
        });
        let mut own = tag(&[2, TITLE.len() as u32]);
        own.extend(run_id.to_le_bytes());
        assert_eq!(first, own);
        assert_eq!((runs.get(), made_now.get(), made.len(), made[TITLE.len()]), (1, 1, TITLE.len() + 1, other));
        assert!(places_in(&mut made, &[], run, |_| unreachable!()).is_empty());
        assert_eq!(named(&[]), super::super::blobs::name("compute", root, &[b"code"], ""));
    }
}
