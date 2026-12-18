//! Sharpening of the upscaled picture, one strength for whichever upscaler
//! answers the title's (the layer's settings, [`ask`]): FSR sharpens with
//! its own RCAS, given the strength in its dispatch (`crate::fsr`); DLSS
//! has no sharpening of its own, so an RCAS pass of ours runs on DLSS's
//! output, in the title's list where the dispatch stands. With the title's
//! own upscaler nothing is sharpened. [`DEFAULT`] (0.2) when the settings
//! name none; `off` turns it off.
//!
//! The title sharpens neither: its FidelityFX dispatch asks for none (the
//! FSR object's sharpness, 0 from its constructor), and its own sharpening
//! pass runs only below upscaler mode 2, so never with TAA2 (6) or
//! FidelityFX (7).
//!
//! # The pass ([`record`])
//!
//! RCAS, the robust contrast-adaptive sharpening of AMD FidelityFX FSR 1
//! (MIT), written here as a compute program of one pixel a thread ([`SHADER`],
//! after commit `69079dbb`), compiled by `D3DCompile` at the first
//! pass (`crate::host::compile`, cs_5_1). Each pixel takes its four
//! neighbours (up, left, right, down): their least and greatest bound a
//! negative lobe, so the sharpened pixel never leaves what they span (no
//! ringing); a pixel unlike all four (noise) is sharpened half as much. The
//! strength scales the lobe: 1 is RCAS's full one, 0.2 a fifth of it.
//!
//! The pass reads one texture and writes another; DLSS wrote the title's
//! output, so the output's first subresource is copied into a texture of
//! ours (made for its size and format, again when they change) and RCAS
//! writes from that back into the output. The output stands in the
//! unordered access layout the title hands it in (`crate::dlss` `output`):
//! it is taken to the copy's layout and back around the copy, and RCAS
//! writes it there. Our texture rests in the common layout, which holds
//! the shader's read, and is taken to the copy's layout and back around
//! the copy; those barriers order the copy after the previous pass's read
//! and before this one's. Root signature, pipeline and the shader-visible
//! heap of the two views are ours; the title's next draw or dispatch sets
//! its own again (`crate::draw::State::after_foreign`, as after NGX).
//!
//! The mode follows the context's FFX_HDR. With it the upscaler's output
//! is linear and scene-referred (the title's tone mapping comes after it),
//! with no top: each tap goes through a reversible tone map that keeps its
//! hue (`c / (1 + max(c))`, into [0, 1)), RCAS works there, and the result
//! comes back through its inverse, held under the brightest tap so a
//! highlight cannot grow. Without it the input is in [0, 1], as FSR takes
//! it, and RCAS works on it as it is.
//!
//! A failure (the compiler, the host's objects, a format the host cannot
//! load or store) is said once and gives the pass up for the run: the
//! picture stays as DLSS made it.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::Interface;

use crate::barriers::{ACCESS_COPY_DEST, ACCESS_COPY_SOURCE, LAYOUT_COMMON, LAYOUT_UNORDERED_ACCESS};
use crate::host::HostList;

/// The strength when the settings name none.
pub const DEFAULT: f64 = 0.2;

/// The strength asked for, 0 (off) to 1, as an `f32`'s bits.
static ASKED: AtomicU32 = AtomicU32::new((DEFAULT as f32).to_bits());

/// Asks for a strength, 0 (off) to 1; taken at the next dispatch.
pub fn ask(strength: f64) {
    ASKED.store(held(strength).to_bits(), Relaxed);
}

/// A strength held to 0 to 1; one not finite is 0.
fn held(strength: f64) -> f32 {
    if strength.is_finite() { strength.clamp(0.0, 1.0) as f32 } else { 0.0 }
}

/// The strength asked for, 0 (off) to 1.
pub fn strength() -> f32 {
    f32::from_bits(ASKED.load(Relaxed))
}

/// A group's side: 8 by 8 pixels, one a thread.
const GROUP: u32 = 8;

/// Views in our heap, used as a ring: a pass writes two (our texture's
/// shader view, the output's unordered access view), which last until its
/// list has run.
const VIEWS: u32 = 64;

/// The first subresource, as a barrier's range.
const FIRST: [u32; 6] = [0; 6];

/// Why the pass was given up for the run.
static GIVEN_UP: OnceLock<String> = OnceLock::new();
/// The frame of the last DLSS evaluation ([`record`]; 0: none yet) and
/// whether it was HDR.
static LAST_DLSS: AtomicU64 = AtomicU64::new(0);
static HDR: AtomicBool = AtomicBool::new(false);
/// Passes recorded since the last report; copies of the output made since
/// the start.
static PASSES: AtomicU64 = AtomicU64::new(0);
static MADE: AtomicU64 = AtomicU64::new(0);

fn give_up(why: String) {
    if GIVEN_UP.set(why.clone()).is_ok() {
        tracing::warn!("sharpening: RCAS given up for the run; DLSS's picture is not sharpened: {why}");
    }
}

/// The shader's constants, in their order.
#[repr(C)]
#[derive(Clone, Copy)]
struct Params {
    width: u32,
    height: u32,
    strength: f32,
    pad: u32,
}

/// The constants' 32-bit values.
const CONSTANTS: u32 = (size_of::<Params>() / 4) as u32;
const _: () = assert!(CONSTANTS == 4);

/// RCAS (module comment). `HDR` 1: through the reversible tone map.
const SHADER: &str = r#"
cbuffer Params : register(b0) {
    uint width;
    uint height;
    float strength;
    uint pad;
};

Texture2D<float4> source : register(t0);
RWTexture2D<float4> target : register(u0);

float max3(float3 c) { return max(c.r, max(c.g, c.b)); }

// Not a number, below 0 or past half's range: held (a value DLSS wrote).
float3 clean(float3 c) {
    return float3(c.r > 0.0 ? min(c.r, 65504.0) : 0.0,
                  c.g > 0.0 ? min(c.g, 65504.0) : 0.0,
                  c.b > 0.0 ? min(c.b, 65504.0) : 0.0);
}

float3 tap(int2 at) {
    int2 p = clamp(at, int2(0, 0), int2(int(width) - 1, int(height) - 1));
    float3 c = clean(source.Load(int3(p, 0)).rgb);
#if HDR
    return c / (1.0 + max3(c));
#else
    return saturate(c);
#endif
}

[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    if (id.x >= width || id.y >= height) {
        return;
    }
    int2 at = int2(id.xy);
    float alpha = source.Load(int3(at, 0)).a;
    //   b
    // d e f
    //   h
    float3 b = tap(at + int2(0, -1));
    float3 d = tap(at + int2(-1, 0));
    float3 e = tap(at);
    float3 f = tap(at + int2(1, 0));
    float3 h = tap(at + int2(0, 1));
    float3 mn4 = min(min(b, d), min(f, h));
    float3 mx4 = max(max(b, d), max(f, h));
    // The lobe that keeps the result within what the neighbours span.
    float3 hit_min = min(mn4, e) / max(4.0 * mx4, 1.0 / 65536.0);
    float3 hit_max = (1.0 - max(mx4, e)) / min(4.0 * mn4 - 4.0, -1.0 / 65536.0);
    float3 lobes = max(-hit_min, hit_max);
    // Noise: a pixel unlike all four takes half the lobe.
    float bl = b.g * 0.5 + (b.r + b.b) * 0.25;
    float dl = d.g * 0.5 + (d.r + d.b) * 0.25;
    float el = e.g * 0.5 + (e.r + e.b) * 0.25;
    float fl = f.g * 0.5 + (f.r + f.b) * 0.25;
    float hl = h.g * 0.5 + (h.r + h.b) * 0.25;
    float spread = max(max(max(bl, dl), max(fl, hl)), el) - min(min(min(bl, dl), min(fl, hl)), el);
    float nz = saturate(abs(0.25 * (bl + dl + fl + hl) - el) / max(spread, 1.0 / 65536.0));
    nz = 1.0 - 0.5 * nz;
    // RCAS's limit, 0.25 - 1/16.
    float lobe = max(-0.1875, min(max3(lobes), 0.0)) * saturate(strength) * nz;
    float3 c = (lobe * (b + d + f + h) + e) / (4.0 * lobe + 1.0);
#if HDR
    // Back to linear (t / (1 - max(t))), no brighter than the brightest tap.
    c = max(c, 0.0);
    float m = max3(c);
    float top = min(max3(max(mx4, e)), 0.999);
    float lin = min(min(m, 0.999) / (1.0 - min(m, 0.999)), top / (1.0 - top));
    c = m > 0.0 ? c * (lin / m) : float3(0.0, 0.0, 0.0);
#else
    c = saturate(c);
#endif
    target[at] = float4(c, alpha);
}
"#;

/// The shader's source for the linear HDR mode (`hdr`) or the SDR one.
fn source(hdr: bool) -> String {
    format!("#define HDR {}\n{SHADER}", u8::from(hdr))
}

/// What the pass records with: the heap of its views, the root signature,
/// a pipeline for each mode (SDR, linear HDR; made at its first pass, None
/// if it could not be), and our texture.
struct Pass {
    views: ID3D12DescriptorHeap,
    cpu: usize,
    gpu: u64,
    step: u32,
    next: AtomicU32,
    root: ID3D12RootSignature,
    pipelines: [OnceLock<Option<ID3D12PipelineState>>; 2],
    copy: Mutex<Option<ID3D12Resource>>,
}

// SAFETY: D3D12 objects are free-threaded.
unsafe impl Send for Pass {}
// SAFETY: as above.
unsafe impl Sync for Pass {}

fn pass(device: &ID3D12Device) -> Option<&'static Pass> {
    static PASS: OnceLock<Option<Pass>> = OnceLock::new();
    PASS.get_or_init(|| Pass::new(device).map_err(|e| give_up(format!("its heap or root signature ({e})"))).ok())
        .as_ref()
}

impl Pass {
    fn new(device: &ID3D12Device) -> windows::core::Result<Pass> {
        let kind = D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
        let range = |kind, at| D3D12_DESCRIPTOR_RANGE {
            RangeType: kind,
            NumDescriptors: 1,
            BaseShaderRegister: 0,
            RegisterSpace: 0,
            OffsetInDescriptorsFromTableStart: at,
        };
        // t0, then u0.
        let ranges = [range(D3D12_DESCRIPTOR_RANGE_TYPE_SRV, 0), range(D3D12_DESCRIPTOR_RANGE_TYPE_UAV, 1)];
        let params = [
            crate::host::root_param_constants(0, CONSTANTS),
            D3D12_ROOT_PARAMETER {
                ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
                Anonymous: D3D12_ROOT_PARAMETER_0 {
                    DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE {
                        NumDescriptorRanges: ranges.len() as u32,
                        pDescriptorRanges: ranges.as_ptr(),
                    },
                },
                ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
            },
        ];
        let desc = D3D12_ROOT_SIGNATURE_DESC {
            NumParameters: params.len() as u32,
            pParameters: params.as_ptr(),
            NumStaticSamplers: 0,
            pStaticSamplers: std::ptr::null(),
            Flags: D3D12_ROOT_SIGNATURE_FLAG_NONE,
        };
        // SAFETY: the description points at the live parameters and ranges;
        // the blob's bytes are used before it is dropped; plain
        // heap creation and queries.
        unsafe {
            let mut blob: Option<windows::Win32::Graphics::Direct3D::ID3DBlob> = None;
            D3D12SerializeRootSignature(&desc, D3D_ROOT_SIGNATURE_VERSION_1, &mut blob, None)?;
            let blob = blob.ok_or_else(windows::core::Error::empty)?;
            let bytes = std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize());
            let root: ID3D12RootSignature = device.CreateRootSignature(0, bytes)?;
            let views: ID3D12DescriptorHeap = device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                Type: kind,
                NumDescriptors: VIEWS,
                Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                NodeMask: 0,
            })?;
            Ok(Pass {
                cpu: views.GetCPUDescriptorHandleForHeapStart().ptr,
                gpu: views.GetGPUDescriptorHandleForHeapStart().ptr,
                step: device.GetDescriptorHandleIncrementSize(kind),
                views,
                next: AtomicU32::new(0),
                root,
                pipelines: [OnceLock::new(), OnceLock::new()],
                copy: Mutex::new(None),
            })
        }
    }

    /// The pipeline of the linear HDR mode (`hdr`) or the SDR one.
    fn pipeline(&self, device: &ID3D12Device, hdr: bool) -> Option<&ID3D12PipelineState> {
        self.pipelines[usize::from(hdr)]
            .get_or_init(|| {
                let made = self.make(device, hdr);
                made.map_err(|e| give_up(format!("its pipeline, HDR {hdr} ({e})"))).ok()
            })
            .as_ref()
    }

    fn make(&self, device: &ID3D12Device, hdr: bool) -> windows::core::Result<ID3D12PipelineState> {
        use windows::core::s;
        let code = crate::host::compile(&source(hdr), s!("main"), s!("cs_5_1"))?;
        // SAFETY: the description points at the live code and root
        // signature through the call.
        unsafe {
            device.CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                pRootSignature: std::mem::transmute_copy(&self.root),
                CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
                ..Default::default()
            })
        }
    }

    /// Our texture for an output of `desc`: the one there is if it has the
    /// output's size and format, else a new one in the common layout.
    fn copy(&self, device: &ID3D12Device, desc: &D3D12_RESOURCE_DESC, hdr: bool) -> Option<ID3D12Resource> {
        let mut copy = self.copy.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(c) = copy.as_ref() {
            // SAFETY: a live resource.
            let d = unsafe { c.GetDesc() };
            if (d.Width, d.Height, d.Format) == (desc.Width, desc.Height, desc.Format) {
                return Some(c.clone());
            }
        }
        if desc.Dimension != D3D12_RESOURCE_DIMENSION_TEXTURE2D || desc.DepthOrArraySize != 1 || desc.SampleDesc.Count != 1 {
            give_up(format!("the output is no plain 2D texture ({desc:?})"));
            return None;
        }
        if !usable(device, desc.Format) {
            give_up(format!("the output's format {} cannot be loaded and stored by shaders on this host", desc.Format.0));
            return None;
        }
        let made_desc = D3D12_RESOURCE_DESC {
            MipLevels: 1,
            Alignment: 0,
            Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
            Flags: D3D12_RESOURCE_FLAG_NONE,
            ..*desc
        };
        let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
        let mut made: Option<ID3D12Resource> = None;
        // SAFETY: plain creation of a texture; the common state is the
        // common layout.
        let result = unsafe {
            device.CreateCommittedResource(
                &heap,
                D3D12_HEAP_FLAG_NONE,
                &made_desc,
                D3D12_RESOURCE_STATE_COMMON,
                None,
                &mut made,
            )
        };
        let made = match (result, made) {
            (Ok(()), Some(t)) => t,
            (result, _) => {
                give_up(format!("a copy of the output ({}x{}, format {}: {result:?})", desc.Width, desc.Height, desc.Format.0));
                return None;
            }
        };
        crate::hostmem::committed(crate::hostmem::Pool::Sharpen, &heap, &made);
        crate::residency::set_resource(device, &made, crate::residency::Priority::Critical);
        MADE.fetch_add(1, Relaxed);
        tracing::info!(
            size = format_args!("{}x{}", desc.Width, desc.Height),
            format = desc.Format.0,
            mode = if hdr { "linear HDR" } else { "SDR" },
            strength = strength(),
            "sharpening: RCAS on DLSS's picture; a copy of the output made for its size and format"
        );
        *copy = Some(made.clone());
        Some(made)
    }
}

/// Whether shaders on the host can load `format` and store to it through a
/// typed unordered access view.
fn usable(device: &ID3D12Device, format: DXGI_FORMAT) -> bool {
    let mut support = D3D12_FEATURE_DATA_FORMAT_SUPPORT { Format: format, ..Default::default() };
    // SAFETY: a plain query into a struct of its size.
    let asked = unsafe {
        device.CheckFeatureSupport(D3D12_FEATURE_FORMAT_SUPPORT, (&raw mut support).cast(), size_of_val(&support) as u32)
    };
    asked.is_ok()
        && support.Support1.0 & D3D12_FORMAT_SUPPORT1_SHADER_LOAD.0 != 0
        && support.Support1.0 & D3D12_FORMAT_SUPPORT1_TYPED_UNORDERED_ACCESS_VIEW.0 != 0
        && support.Support2.0 & D3D12_FORMAT_SUPPORT2_UAV_TYPED_STORE.0 != 0
}

/// A DLSS evaluation was recorded into `list` (`crate::dlss` `dispatch`),
/// writing `output` (the host texture of the title's output) in linear HDR
/// (`hdr`, the context's FFX_HDR) or not: where a strength is asked, the
/// pass is recorded behind it (module comment), and the title's state is
/// set again by its next draw or dispatch.
pub(crate) fn record(list: &HostList, state: &mut crate::draw::State, output: *mut c_void, hdr: bool) {
    LAST_DLSS.store(crate::frame::current().max(1), Relaxed);
    HDR.store(hdr, Relaxed);
    let strength = strength();
    if strength <= 0.0 || GIVEN_UP.get().is_some() {
        return;
    }
    // SAFETY: the host texture of the title's output, alive while the
    // title's resource is, through this call.
    let Some(output) = (unsafe { ID3D12Resource::from_raw_borrowed(&output) }) else { return };
    let Some(host) = crate::host::host() else { return };
    let Some(pass) = pass(&host.device) else { return };
    let Some(pipeline) = pass.pipeline(&host.device, hdr) else { return };
    // SAFETY: a live resource.
    let desc = unsafe { output.GetDesc() };
    let Some(copy) = pass.copy(&host.device, &desc, hdr) else { return };
    let (width, height) = (desc.Width as u32, desc.Height);
    let constants = Params { width, height, strength, pad: 0 };
    let slot = pass.next.fetch_add(1, Relaxed) % (VIEWS / 2) * 2;
    let cpu = |at: u32| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: pass.cpu + ((slot + at) * pass.step) as usize };
    let read = D3D12_SHADER_RESOURCE_VIEW_DESC {
        Format: desc.Format,
        ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
        Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
        Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
            Texture2D: D3D12_TEX2D_SRV { MostDetailedMip: 0, MipLevels: 1, ..Default::default() },
        },
    };
    let write = D3D12_UNORDERED_ACCESS_VIEW_DESC {
        Format: desc.Format,
        ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D,
        Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_UAV { MipSlice: 0, PlaneSlice: 0 } },
    };
    let location = |texture: &ID3D12Resource| D3D12_TEXTURE_COPY_LOCATION {
        // SAFETY: a borrowed pointer the location never releases.
        pResource: unsafe { std::mem::transmute_copy(texture) },
        Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
    };
    let [output_there, output_back] = crate::barriers::around(output, FIRST, LAYOUT_UNORDERED_ACCESS, ACCESS_COPY_SOURCE);
    let [copy_there, copy_back] = crate::barriers::around(&copy, FIRST, LAYOUT_COMMON, ACCESS_COPY_DEST);
    crate::cardzones::own(list, "layer: RCAS sharpening of DLSS's picture");
    #[cfg(feature = "diagnostics")]
    list.note_op(|| "RCAS sharpening (ours): DLSS's output copied, sharpened back into it".to_owned());
    let l = &list.list;
    // SAFETY: an open list; slots of our heap; the output, live, and our
    // texture, which the list keeps; our heap, root signature and pipeline,
    // live as long as the process; constants of the root signature's count.
    unsafe {
        host.device.CreateShaderResourceView(&copy, Some(&read), cpu(0));
        crate::shows::wrote(cpu(0), Some(&copy), "as RCAS's view of its copy of the upscaled picture");
        host.device.CreateUnorderedAccessView(output, None::<&ID3D12Resource>, Some(&write), cpu(1));
        crate::shows::wrote(cpu(1), Some(output), "as RCAS's view of the upscaled picture");
        crate::barriers::record_textures(l, &[output_there, copy_there]);
        l.CopyTextureRegion(&location(&copy), 0, 0, 0, &location(output), None);
        crate::barriers::record_textures(l, &[output_back, copy_back]);
        l.SetDescriptorHeaps(&[Some(pass.views.clone())]);
        l.SetComputeRootSignature(&pass.root);
        l.SetPipelineState(pipeline);
        l.SetComputeRoot32BitConstants(0, CONSTANTS, (&raw const constants).cast(), 0);
        l.SetComputeRootDescriptorTable(1, D3D12_GPU_DESCRIPTOR_HANDLE { ptr: pass.gpu + u64::from(slot * pass.step) });
        l.Dispatch(width.div_ceil(GROUP), height.div_ceil(GROUP), 1);
    }
    list.keep(&copy);
    state.after_foreign(list);
    PASSES.fetch_add(1, Relaxed);
}

/// For the settings menu: which sharpener runs, or why none.
pub fn status() -> String {
    if strength() <= 0.0 {
        return wool_core::i18n::text("status.sharpen_off").to_owned();
    }
    if let Some(why) = GIVEN_UP.get() {
        return wool_core::i18n::format("status.sharpen_dlss_failed", &[why]);
    }
    match crate::dlss::upscaler() {
        crate::dlss::DLSS if LAST_DLSS.load(Relaxed) != 0 => {
            let mode = if HDR.load(Relaxed) {
                wool_core::i18n::text("status.sharpen_mode_hdr")
            } else {
                "SDR"
            };
            wool_core::i18n::format("status.sharpen_dlss_mode", &[&mode])
        }
        crate::dlss::DLSS => wool_core::i18n::text("status.sharpen_dlss").to_owned(),
        crate::dlss::FSR => wool_core::i18n::text("status.sharpen_fsr").to_owned(),
        _ => wool_core::i18n::text("status.sharpen_title_unsupported").to_owned(),
    }
}

/// The report's line (diagnostics builds), once DLSS has evaluated.
#[cfg(feature = "diagnostics")]
pub(crate) fn report(frames: f64) {
    if LAST_DLSS.load(Relaxed) == 0 {
        return;
    }
    tracing::debug!(
        "  sharpening (RCAS on DLSS's picture) per frame: {:.2} passes; strength {:.2}; since the start {} copies of the \
         output made{}",
        PASSES.swap(0, Relaxed) as f64 / frames,
        strength(),
        MADE.load(Relaxed),
        GIVEN_UP.get().map_or(String::new(), |why| format!("; given up: {why}")),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// RCAS on one pixel as [`SHADER`] works it, for the tests: `taps` are
    /// b, d, e, f, h (up, left, centre, right, down), linear.
    fn rcas(taps: [[f32; 3]; 5], strength: f32, hdr: bool) -> [f32; 3] {
        let max3 = |c: [f32; 3]| c[0].max(c[1]).max(c[2]);
        let map = |c: [f32; 3]| {
            let c = c.map(|v| if v > 0.0 { v.min(65504.0) } else { 0.0 });
            if hdr { c.map(|v| v / (1.0 + max3(c))) } else { c.map(|v| v.clamp(0.0, 1.0)) }
        };
        let [b, d, e, f, h] = taps.map(map);
        let per = |g: fn(f32, f32) -> f32| std::array::from_fn::<f32, 3, _>(|i| g(g(b[i], d[i]), g(f[i], h[i])));
        let (mn4, mx4) = (per(f32::min), per(f32::max));
        let lobes: [f32; 3] = std::array::from_fn(|i| {
            let hit_min = mn4[i].min(e[i]) / (4.0 * mx4[i]).max(1.0 / 65536.0);
            let hit_max = (1.0 - mx4[i].max(e[i])) / (4.0 * mn4[i] - 4.0).min(-1.0 / 65536.0);
            (-hit_min).max(hit_max)
        });
        let luma = |c: [f32; 3]| c[1] * 0.5 + (c[0] + c[2]) * 0.25;
        let [bl, dl, el, fl, hl] = [b, d, e, f, h].map(luma);
        let spread = bl.max(dl).max(fl).max(hl).max(el) - bl.min(dl).min(fl).min(hl).min(el);
        let nz = 1.0 - 0.5 * ((0.25 * (bl + dl + fl + hl) - el).abs() / spread.max(1.0 / 65536.0)).clamp(0.0, 1.0);
        let lobe = (-0.1875f32).max(max3(lobes).min(0.0)) * strength.clamp(0.0, 1.0) * nz;
        let c: [f32; 3] = std::array::from_fn(|i| (lobe * (b[i] + d[i] + f[i] + h[i]) + e[i]) / (4.0 * lobe + 1.0));
        if hdr {
            let c = c.map(|v| v.max(0.0));
            let m = max3(c);
            let top = max3(std::array::from_fn(|i| mx4[i].max(e[i]))).min(0.999);
            let lin = (m.min(0.999) / (1.0 - m.min(0.999))).min(top / (1.0 - top));
            if m > 0.0 { c.map(|v| v * lin / m) } else { [0.0; 3] }
        } else {
            c.map(|v| v.clamp(0.0, 1.0))
        }
    }

    #[test]
    fn both_shaders_compile() {
        use windows::core::s;
        for hdr in [false, true] {
            let code = crate::host::compile(&source(hdr), s!("main"), s!("cs_5_1"))
                .unwrap_or_else(|e| panic!("RCAS, HDR {hdr}: {e}"));
            assert!(code.len() > 64, "RCAS, HDR {hdr}: {} bytes", code.len());
        }
    }

    #[test]
    fn the_default_is_a_fifth_and_strengths_are_held() {
        assert_eq!(DEFAULT, 0.2);
        assert_eq!(f32::from_bits((DEFAULT as f32).to_bits()), 0.2);
        assert_eq!(held(0.35), 0.35);
        assert_eq!(held(2.0), 1.0);
        assert_eq!(held(-1.0), 0.0);
        assert_eq!(held(f64::NAN), 0.0);
    }

    #[test]
    fn a_flat_picture_is_left_as_it_is() {
        for hdr in [false, true] {
            let grey = [0.4, 0.4, 0.4];
            let out = rcas([grey; 5], 1.0, hdr);
            for v in out {
                assert!((v - 0.4).abs() < 1e-5, "HDR {hdr}: {out:?}");
            }
        }
    }

    #[test]
    fn an_edge_gets_sharper_the_more_it_is_asked_and_stays_in_range() {
        // A dark pixel beside bright ones: sharpening darkens it, more at 1
        // than at 0.2, never below 0 (RCAS's lobe limit).
        let (dark, bright) = ([0.3; 3], [0.6; 3]);
        for hdr in [false, true] {
            let taps = [bright, dark, dark, bright, dark];
            let soft = rcas(taps, 0.2, hdr)[0];
            let full = rcas(taps, 1.0, hdr)[0];
            assert!(soft < 0.3 + 1e-6 && full < soft, "HDR {hdr}: 0.2 {soft}, 1 {full}");
            assert!(full >= 0.0, "HDR {hdr}: {full}");
            // Off leaves it as it is.
            assert!((rcas(taps, 0.0, hdr)[0] - 0.3).abs() < 1e-5, "HDR {hdr}");
        }
    }

    #[test]
    fn a_highlight_never_grows_in_hdr() {
        // A bright specular pixel among dimmer ones stays at most as bright
        // as the brightest tap, and its hue holds.
        let taps = [[1.0, 0.8, 0.6], [2.0, 1.6, 1.2], [40.0, 32.0, 24.0], [0.5, 0.4, 0.3], [3.0, 2.4, 1.8]];
        let out = rcas(taps, 1.0, true);
        assert!(out[0] <= 40.0 + 1e-3, "{out:?}");
        assert!((out[1] / out[0] - 0.8).abs() < 1e-3 && (out[2] / out[0] - 0.6).abs() < 1e-3, "{out:?}");
        // Not a number or below 0 in DLSS's picture: no NaN out.
        let bad = rcas([[f32::NAN; 3], [-1.0; 3], [1.0; 3], [f32::INFINITY; 3], [0.5; 3]], 1.0, true);
        assert!(bad.iter().all(|v| v.is_finite() && *v >= 0.0), "{bad:?}");
    }
}
