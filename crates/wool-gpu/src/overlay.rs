//! Pictures the layer draws over the frame it presents: the settings menu
//! (`wool_hle::settings`) in the middle, the performance panel ([`perf`]) in a
//! corner, the pipelines' progress (`crate::pipeline`) in the middle of the
//! top, and under it a card for a moment (an alert of the performance
//! [`advisor`]'s, a saved photo), each shown and hidden on its own.
//! Drawn on the host side, at the output size, after the title's frame is
//! copied into the swap chain's buffer.
//!
//! Each is a picture its owner paints on the processor ([`Painter`]) once per
//! change, kept in a buffer of its own, and each present while it shows blends
//! that buffer over the back buffer, on either path a picture reaches the swap
//! chain by (`Host::present`, and frame generation's own presents). With none
//! shown, the present reads one flag and nothing else is done; nothing runs
//! on the recording threads. The settings menu is painted on a thread of its
//! own ([`menu_paint_off_present`]), its last picture showing meanwhile; the
//! others come painted.

pub mod advisor;
mod pagefile;
mod painted;
pub mod panels;
pub mod perf;

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

/// A place a picture is drawn at, each with one of its own: the middle of the
/// output (the menu's, [`show_painted`]), a corner ([`show_painted_in_corner`],
/// the one `panels` says), the middle of its top ([`show_painted_at_top`]) and,
/// under that, a card's ([`show_card`]), not drawn while the menu shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    Middle = 0,
    Corner = 1,
    Top = 2,
    Card = 3,
}

const PLACES: [Place; 4] = [Place::Middle, Place::Corner, Place::Top, Place::Card];

/// Paints a picture for an output `width` x `height`: its size and its
/// pixels (RGBA in display values, rows top to bottom; the alpha is how
/// solid each pixel is over the frame), or none if it does not fit.
pub type Painter = std::sync::Arc<dyn Fn(u32, u32) -> Option<(u32, u32, Vec<[u8; 4]>)> + Send + Sync>;

/// A place's picture: whether it shows, and its painter with its number (one
/// more at each show, over all places).
struct Slot {
    shown: AtomicBool,
    painter: Mutex<Option<(u64, Painter)>>,
}

static SLOTS: [Slot; 4] = [const { Slot { shown: AtomicBool::new(false), painter: Mutex::new(None) } }; 4];
/// Whether any picture shows: the one thing the present reads while none does.
static SHOWN: AtomicBool = AtomicBool::new(false);
/// Held while a place's flag and [`SHOWN`] change together, so that one
/// place hiding does not clear [`SHOWN`] while the other is being shown.
static CHANGING: Mutex<()> = Mutex::new(());
static NUMBER: AtomicU64 = AtomicU64::new(0);

/// Shows `painter`'s picture at `place`, and gives its number.
fn put(place: Place, painter: Painter) -> u64 {
    let slot = &SLOTS[place as usize];
    let number = NUMBER.fetch_add(1, Ordering::Relaxed) + 1;
    *slot.painter.lock().unwrap_or_else(|e| e.into_inner()) = Some((number, painter));
    let _changing = CHANGING.lock().unwrap_or_else(|e| e.into_inner());
    slot.shown.store(true, Ordering::Release);
    SHOWN.store(true, Ordering::Release);
    number
}

fn take_away(place: Place) {
    let _changing = CHANGING.lock().unwrap_or_else(|e| e.into_inner());
    SLOTS[place as usize].shown.store(false, Ordering::Release);
    SHOWN.store(SLOTS.iter().any(|s| s.shown.load(Ordering::Acquire)), Ordering::Release);
}

/// Shows in the middle, from the next present on, the picture `painter`
/// paints for the output (called again on each show and output change).
pub fn show_painted(painter: Painter) {
    put(Place::Middle, painter);
}

/// Shows nothing in the middle from the next present on.
pub fn hide() {
    HIDES.fetch_add(1, Ordering::Release);
    take_away(Place::Middle);
}

/// One more at each [`hide`]: a menu opened after it must not show a
/// picture of the one before.
static HIDES: AtomicU64 = AtomicU64::new(0);

/// Whether the settings menu is painted on a thread of its own, its last
/// picture showing meanwhile (`WOOL_MENU_PAINT_OFF_PRESENT`, default on): the
/// present does not wait for the painting of a changed row.
fn menu_paint_off_present() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| crate::optimization("WOOL_MENU_PAINT_OFF_PRESENT"))
}

/// Shows in the corner, from the next present on, the picture `painter` paints.
pub(crate) fn show_painted_in_corner(painter: Painter) {
    put(Place::Corner, painter);
}

/// Shows nothing in the corner from the next present on.
pub(crate) fn hide_corner() {
    take_away(Place::Corner);
}

/// Shows at the top, from the next present on, the picture `painter` paints.
pub(crate) fn show_painted_at_top(painter: Painter) {
    put(Place::Top, painter);
}

/// The shaders' progress, shown at the top from the next present on ([`painted::show_progress`]).
pub(crate) use painted::progress::Progress;
pub(crate) fn show_progress(p: &Progress) {
    painted::show_progress(p);
}

/// Shows nothing at the top from the next present on.
pub(crate) fn hide_top() {
    take_away(Place::Top);
}

/// A card under the top's picture, until it is dropped: it takes away only its
/// own, not one shown after it.
pub struct Shown(u64);

impl Drop for Shown {
    fn drop(&mut self) {
        let slot = &SLOTS[Place::Card as usize];
        let ours = |s: &Slot| s.painter.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|p| p.0 == self.0);
        if ours(slot) {
            take_away(Place::Card);
        }
    }
}

/// Shows a small card in the panels' look under the top's picture, from the
/// next present on: `title`, and `line` under it (none if empty). `bad`: about
/// something that goes wrong. In place of one shown there.
pub(crate) fn show_card(title: &str, line: &str, bad: bool) -> Shown {
    Shown(put(Place::Card, painted::card(title, line, bad)))
}

/// [`show_card`] for a piece of news (a photo saved, an achievement): none
/// while the menu or another card shows.
pub fn try_show_news(title: &str, line: &str) -> Option<Shown> {
    let taken = |place: Place| SLOTS[place as usize].shown.load(Ordering::Acquire);
    (!taken(Place::Middle) && !taken(Place::Card)).then(|| show_card(title, line, false))
}

/// Whether the settings menu shows (its picture in the middle).
pub(crate) fn menu_shown() -> bool {
    SLOTS[Place::Middle as usize].shown.load(Ordering::Acquire)
}

/// Whether anything is to be drawn.
pub(crate) fn shown() -> bool {
    SHOWN.load(Ordering::Acquire)
}

/// A painted picture's pixels without their alpha, for a back buffer that
/// cannot be blended over: `width` x `height` pixels, RGB, rows top to bottom.
pub(crate) struct Picture {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) pixels: Vec<[u8; 3]>,
}

/// How a back buffer's texel is laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Texel {
    Rgba8,
    Bgra8,
    Rgb10a2,
    /// Four half floats; the colours are made linear.
    Rgba16f,
}

impl Texel {
    pub(crate) fn bytes(self) -> usize {
        if self == Texel::Rgba16f { 8 } else { 4 }
    }
}

/// An f32 in [0, 1] as an IEEE half (normal values and zero only).
fn half(v: f32) -> u16 {
    if v <= 0.0 {
        return 0;
    }
    let bits = v.to_bits();
    let exp = ((bits >> 23) & 0xFF) as i32 - 127 + 15;
    if exp <= 0 {
        return 0;
    }
    ((exp as u16) << 10) | ((bits >> 13) & 0x3FF) as u16
}

/// Writes `picture` into `to`, rows `pitch` bytes apart, as `texel`s.
/// The colours are display values: stored as they are in the eight- and
/// ten-bit formats (which the title's frame fills with display values),
/// made linear for the float one. HDR10 uploads use the paper white bits
/// captured with the output, including when a worker draws the panel later.
///
/// # Safety
/// `to` must be writable for `pitch * picture.height` bytes, and `pitch`
/// at least `picture.width * texel.bytes()`.
pub(crate) unsafe fn encode_with_white(picture: &Picture, texel: Texel, to: *mut u8, pitch: usize, pq_white: Option<u32>) {
    let pq = pq_white.map(f32::from_bits);
    let mut pq_cache: std::collections::HashMap<[u8; 3], u32> = std::collections::HashMap::new();
    let linear = |v: u8| {
        let c = f32::from(v) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    for y in 0..picture.height as usize {
        let row = &picture.pixels[y * picture.width as usize..(y + 1) * picture.width as usize];
        // SAFETY: inside the caller's rows.
        let out = unsafe { to.add(y * pitch) };
        for (x, &[r, g, b]) in row.iter().enumerate() {
            // SAFETY: as above; `x` is below the width.
            unsafe {
                match texel {
                    Texel::Rgba8 => out
                        .add(4 * x)
                        .cast::<[u8; 4]>()
                        .write_unaligned([r, g, b, 255]),
                    Texel::Bgra8 => out
                        .add(4 * x)
                        .cast::<[u8; 4]>()
                        .write_unaligned([b, g, r, 255]),
                    Texel::Rgb10a2 => {
                        let ten = |v: u8| u32::from(v) * 1023 / 255;
                        let v = match pq {
                            Some(white) => *pq_cache
                                .entry([r, g, b])
                                .or_insert_with(|| crate::hdr::pq_word([r, g, b], white)),
                            None => ten(r) | ten(g) << 10 | ten(b) << 20 | 3 << 30,
                        };
                        out.add(4 * x).cast::<u32>().write_unaligned(v);
                    }
                    Texel::Rgba16f => {
                        let v = [half(linear(r)), half(linear(g)), half(linear(b)), half(1.0)];
                        out.add(8 * x).cast::<[u16; 4]>().write_unaligned(v);
                    }
                }
            }
        }
    }
}

/// The painter at `place`, unless it is the one numbered `drawn`.
fn changed(place: Place, drawn: u64) -> Option<(u64, Painter)> {
    let painter = SLOTS[place as usize].painter.lock().unwrap_or_else(|e| e.into_inner());
    let (number, painter) = painter.as_ref()?;
    (*number != drawn).then(|| (*number, painter.clone()))
}

pub(crate) use copy::{record, record_cover, unsubmitted};

/// A picture blended over the back buffer by each pixel's alpha: one
/// scissor-clipped triangle whose pixel shader reads the picture's
/// straight-alpha RGBA pixels from a buffer, for SDR UNORM, linear and scRGB
/// RGBA16F, and HDR10 BT.2020 PQ R10G10B10A2 back buffers.
mod blend {
    use std::sync::{Mutex, OnceLock};

    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Direct3D12::*;
    use windows::Win32::Graphics::Dxgi::Common::*;
    use windows::core::s;

    use crate::host::{Host, transition};

    const SOURCE: &str = r#"
#define RS "RootConstants(num32BitConstants=8, b0), SRV(t0)"
cbuffer Set : register(b0) {
    uint left;
    uint top;
    uint pitch;
    uint linear_light;
    uint wide;
    uint high;
    uint pq;
    float paper_white;
};
ByteAddressBuffer picture : register(t0);
static const float PQ_M1 = 0.1593017578125;
static const float PQ_M2 = 78.84375;
static const float PQ_C1 = 0.8359375;
static const float PQ_C2 = 18.8515625;
static const float PQ_C3 = 18.6875;
static const float3x3 BT709_TO_BT2020 = {
    0.6274039, 0.3292830, 0.0433131,
    0.0690973, 0.9195404, 0.0113623,
    0.0163914, 0.0880133, 0.8955953,
};
[RootSignature(RS)]
float4 corner(uint i : SV_VertexID) : SV_Position {
    return float4(float(i & 1) * 4.0 - 1.0, float(i >> 1) * 4.0 - 1.0, 0.0, 1.0);
}
[RootSignature(RS)]
float4 shade(float4 at : SV_Position) : SV_Target {
    uint2 p = uint2(clamp(int2(at.xy) - int2(left, top), int2(0, 0), int2(wide, high) - 1));
    uint word = picture.Load(p.y * pitch + p.x * 4);
    float4 c = float4(word & 255, (word >> 8) & 255, (word >> 16) & 255, word >> 24) / 255.0;
    if (pq == 2) {
        return float4(1.0, 1.0, 1.0, c.a);
    }
    if (linear_light != 0) {
        float3 lo = c.rgb / 12.92;
        float3 hi = pow((c.rgb + 0.055) / 1.055, 2.4);
        c.rgb = lerp(hi, lo, step(c.rgb, 0.04045));
        if (linear_light == 2) {
            c.rgb *= paper_white / 80.0;
        }
    }
    if (pq != 0) {
        c.rgb = mul(BT709_TO_BT2020, pow(c.rgb, 2.2)) * (paper_white / 10000.0);
        float3 q = pow(saturate(c.rgb), PQ_M1);
        c.rgb = pow((PQ_C1 + PQ_C2 * q) / (1.0 + PQ_C3 * q), PQ_M2);
    }
    return c;
}
"#;

    struct Pass {
        root: ID3D12RootSignature,
        vs: Vec<u8>,
        ps: Vec<u8>,
        made: Mutex<Vec<(i32, Option<ID3D12PipelineState>)>>,
    }
    // SAFETY: D3D12 objects are free-threaded.
    unsafe impl Send for Pass {}
    // SAFETY: as above.
    unsafe impl Sync for Pass {}

    fn pass(host: &Host) -> Option<&'static Pass> {
        static PASS: OnceLock<Option<Pass>> = OnceLock::new();
        PASS.get_or_init(|| {
            let made = || -> windows::core::Result<Pass> {
                let vs = crate::host::compile(SOURCE, s!("corner"), s!("vs_5_1"))?;
                let ps = crate::host::compile(SOURCE, s!("shade"), s!("ps_5_1"))?;
                let root: ID3D12RootSignature = unsafe { host.device.CreateRootSignature(0, &ps[..])? };
                Ok(Pass {
                    root,
                    vs,
                    ps,
                    made: Mutex::default(),
                })
            };
            made()
                .inspect_err(|e| tracing::warn!(error = %e, "overlay: no blend pass, the panels are drawn solid"))
                .ok()
        })
        .as_ref()
    }

    fn pipeline(host: &Host, pass: &Pass, format: DXGI_FORMAT) -> Option<ID3D12PipelineState> {
        let mut made = pass.made.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, p)) = made.iter().find(|m| m.0 == format.0) {
            return p.clone();
        }
        let code = |bytes: &[u8]| D3D12_SHADER_BYTECODE {
            pShaderBytecode: bytes.as_ptr().cast(),
            BytecodeLength: bytes.len(),
        };
        let mut blend = D3D12_BLEND_DESC::default();
        blend.RenderTarget[0] = D3D12_RENDER_TARGET_BLEND_DESC {
            BlendEnable: true.into(),
            SrcBlend: D3D12_BLEND_SRC_ALPHA,
            DestBlend: D3D12_BLEND_INV_SRC_ALPHA,
            BlendOp: D3D12_BLEND_OP_ADD,
            SrcBlendAlpha: D3D12_BLEND_ZERO,
            DestBlendAlpha: D3D12_BLEND_ONE,
            BlendOpAlpha: D3D12_BLEND_OP_ADD,
            RenderTargetWriteMask: 0x7,
            ..Default::default()
        };
        let mut formats = [DXGI_FORMAT(0); 8];
        formats[0] = format;
        let p = unsafe {
            let desc = D3D12_GRAPHICS_PIPELINE_STATE_DESC {
                pRootSignature: std::mem::transmute_copy(&pass.root),
                VS: code(&pass.vs[..]),
                PS: code(&pass.ps[..]),
                BlendState: blend,
                SampleMask: u32::MAX,
                RasterizerState: D3D12_RASTERIZER_DESC {
                    FillMode: D3D12_FILL_MODE_SOLID,
                    CullMode: D3D12_CULL_MODE_NONE,
                    DepthClipEnable: true.into(),
                    ..Default::default()
                },
                PrimitiveTopologyType: D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE,
                NumRenderTargets: 1,
                RTVFormats: formats,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                ..Default::default()
            };
            host.device.CreateGraphicsPipelineState::<ID3D12PipelineState>(&desc)
        }
        .inspect_err(|e| tracing::warn!(error = %e, format = format.0, "overlay: no blend pipeline for format"))
        .ok();
        made.push((format.0, p.clone()));
        p
    }

    /// `linear_light` and `pq` of the shader. Into a target of one channel
    /// (pq 2) goes how much the panel hides of what is under it, no colour.
    pub(super) fn hdr_blend_modes(format: DXGI_FORMAT, hdr_active: bool) -> (u32, u32) {
        if format == DXGI_FORMAT_R8_UNORM {
            return (0, 2);
        }
        let linear = if format == DXGI_FORMAT_R16G16B16A16_FLOAT {
            if hdr_active { 2 } else { 1 }
        } else {
            0
        };
        let pq = u32::from(format == DXGI_FORMAT_R10G10B10A2_UNORM && hdr_active);
        (linear, pq)
    }

    fn takes(format: DXGI_FORMAT) -> bool {
        [
            DXGI_FORMAT_R8G8B8A8_UNORM,
            DXGI_FORMAT_B8G8R8A8_UNORM,
            DXGI_FORMAT_R10G10B10A2_UNORM,
            DXGI_FORMAT_R16G16B16A16_FLOAT,
            DXGI_FORMAT_R8_UNORM,
        ]
        .contains(&format)
    }

    pub(super) fn ready(host: &Host, format: DXGI_FORMAT) -> bool {
        takes(format) && pass(host).is_some_and(|p| pipeline(host, p, format).is_some())
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw(
        host: &Host,
        list: &ID3D12GraphicsCommandList,
        back: &ID3D12Resource,
        format: DXGI_FORMAT,
        (width, height): (u32, u32),
        picture: &ID3D12Resource,
        pitch: u32,
        at: (u32, u32),
        size: (u32, u32),
    ) -> bool {
        if !takes(format) || at.0 >= width || at.1 >= height {
            return false;
        }
        let Some(pass) = pass(host) else { return false };
        let Some(pipeline) = pipeline(host, pass, format) else { return false };
        let rtv = host.rtv(0, Some(back), None);
        let (linear, pq) = hdr_blend_modes(format, crate::hdr::hdr_active());
        let words = [
            at.0,
            at.1,
            pitch,
            linear,
            size.0.max(1),
            size.1.max(1),
            pq,
            crate::hdr::paper_white().to_bits(),
        ];
        let rect = RECT {
            left: at.0 as i32,
            top: at.1 as i32,
            right: (at.0 + size.0).min(width) as i32,
            bottom: (at.1 + size.1).min(height) as i32,
        };
        unsafe {
            list.ResourceBarrier(&[transition(
                back,
                D3D12_RESOURCE_STATE_COPY_DEST,
                D3D12_RESOURCE_STATE_RENDER_TARGET,
            )]);
            list.SetGraphicsRootSignature(&pass.root);
            list.SetPipelineState(&pipeline);
            list.SetGraphicsRoot32BitConstants(0, words.len() as u32, words.as_ptr().cast(), 0);
            list.SetGraphicsRootShaderResourceView(1, picture.GetGPUVirtualAddress());
            list.OMSetRenderTargets(1, Some(&rtv), false, None);
            list.RSSetViewports(&[D3D12_VIEWPORT {
                TopLeftX: 0.0,
                TopLeftY: 0.0,
                Width: width as f32,
                Height: height as f32,
                MinDepth: 0.0,
                MaxDepth: 1.0,
            }]);
            list.RSSetScissorRects(&[rect]);
            list.IASetPrimitiveTopology(
                windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY(4),
            );
            list.DrawInstanced(3, 1, 0, 0);
            list.ResourceBarrier(&[transition(
                back,
                D3D12_RESOURCE_STATE_RENDER_TARGET,
                D3D12_RESOURCE_STATE_COPY_DEST,
            )]);
        }
        true
    }
}

/// The copy of the painted pictures into the back buffer (D3D12).
mod copy {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::{Sender, channel};
    use std::sync::{Arc, Mutex, OnceLock};

    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Direct3D12::*;
    use windows::Win32::Graphics::Dxgi::Common::*;

    use super::{HIDES, PLACES, Painter, Picture, Place, SLOTS, Texel, blend, changed, encode_with_white, menu_paint_off_present};
    use crate::host::transition;

    /// What a picture is painted for.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    struct Output {
        width: u32,
        height: u32,
        format: DXGI_FORMAT,
        /// The paper white a solid picture is encoded with on an HDR10 output
        /// (the blend applies its own as it draws).
        pq_white: Option<u32>,
    }

    /// A place's picture as painted, for one output. A changed one is painted
    /// into a new buffer; the one before lives on with the lists that read it.
    struct Drawn<P = Prepared> {
        output: Output,
        /// The number of the painter last asked, whether or not its picture came.
        asked: u64,
        panel: Option<P>,
        /// [`HIDES`] as the menu's picture was painted: one of a menu closed since is not shown.
        hides: u64,
    }

    impl<P> Drawn<P> {
        fn new(output: Output) -> Self {
            Self { output, asked: 0, panel: None, hides: 0 }
        }

        /// Another output, or a menu opened anew: nothing painted before is shown.
        fn settle(&mut self, output: Output, hides: u64) {
            if self.output != output || self.hides != hides {
                *self = Self { hides, ..Self::new(output) };
            }
        }

        /// Takes a picture painted on the thread, if it is for what shows now.
        /// With none shown yet, one that could not be painted is asked again.
        fn take(&mut self, done: Done<P>) {
            if (done.output, done.hides) != (self.output, self.hides) {
                return;
            }
            match done.panel {
                Some(panel) => self.panel = Some(panel),
                None if self.panel.is_none() => self.asked = 0,
                None => {}
            }
        }
    }

    /// A menu's picture asked of the painting thread, and one it made.
    struct Asked {
        paint: Painter,
        output: Output,
        hides: u64,
        busy: Busy,
    }

    struct Done<P = Prepared> {
        output: Output,
        hides: u64,
        panel: Option<P>,
    }

    static DONE: Mutex<Option<Done>> = Mutex::new(None);
    /// The one painting under way: let go of however it ends.
    static BUSY: AtomicBool = AtomicBool::new(false);
    struct Busy;

    impl Drop for Busy {
        fn drop(&mut self) {
            BUSY.store(false, Ordering::Release);
        }
    }

    /// The settings menu's painting thread, started when first asked for; `None`
    /// without a thread. One for every picture: fonts are kept per thread.
    fn painter() -> Option<&'static Sender<Asked>> {
        static PAINTER: OnceLock<Option<Sender<Asked>>> = OnceLock::new();
        PAINTER
            .get_or_init(|| {
                let (painter, asked) = channel();
                match std::thread::Builder::new()
                    .name("wool-menu-paint".to_owned())
                    .spawn(move || asked.into_iter().for_each(paint_menu))
                {
                    Ok(_) => Some(painter),
                    Err(error) => {
                        tracing::warn!(%error, "settings menu: falling back to painting on present");
                        None
                    }
                }
            })
            .as_ref()
    }

    fn paint_menu(Asked { paint, output, hides, busy: _busy }: Asked) {
        let _zone = wool_tracy::zone!("settings menu: paint");
        let panel = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            prepare(crate::host::host()?, &paint, output)
        }))
        .unwrap_or_else(|_| {
            tracing::warn!("settings menu: painting panicked");
            None
        });
        *DONE.lock().unwrap_or_else(|e| e.into_inner()) = Some(Done { output, hides, panel });
    }

    /// VRAM copies recorded into the last list, undone if the list is never submitted.
    static RECORDED_UPLOADS: Mutex<Vec<Arc<AtomicBool>>> = Mutex::new(Vec::new());

    /// A picture as the last present drew it: the pixels it was blended from
    /// with their row pitch (none: a solid one), and where it went: x, y,
    /// width and height.
    #[derive(Clone)]
    struct Laid {
        pixels: Option<(ID3D12Resource, u32)>,
        at: [u32; 4],
    }

    /// The panels of the last present that drew any.
    static LAID: Mutex<Vec<Laid>> = Mutex::new(Vec::new());

    pub(crate) fn unsubmitted() {
        for flag in RECORDED_UPLOADS.lock().unwrap_or_else(|e| e.into_inner()).drain(..) {
            flag.store(false, Ordering::Release);
        }
        // (Their pixels may never have reached the card's memory.)
        LAID.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }

    /// Records into `list` how much the panels hide of each pixel under
    /// them, over what `cover` holds: a texture of one channel and of the
    /// picture's size, in the copy-destination state. They are taken as the
    /// last present drew them, since frame generation is told of the
    /// interface before this one draws them. Returns the buffers read, which
    /// the caller keeps until the list has run.
    pub(crate) fn record_cover(
        host: &crate::host::Host,
        list: &ID3D12GraphicsCommandList,
        cover: &ID3D12Resource,
        [width, height]: [u32; 2],
    ) -> Vec<ID3D12Resource> {
        let mut read = Vec::new();
        if !super::shown() {
            return read;
        }
        let laid = LAID.lock().unwrap_or_else(|e| e.into_inner()).clone();
        for Laid { pixels, at: [x, y, w, h] } in laid {
            if let Some((pixels, pitch)) = pixels {
                if blend::draw(host, list, cover, DXGI_FORMAT_R8_UNORM, (width, height), &pixels, pitch, (x, y), (w, h)) {
                    read.push(pixels);
                }
            } else if let Some(whole) = rect_within([x, y, w, h], [width, height]) {
                let view = host.rtv(0, Some(cover), None);
                // SAFETY: the caller's open list and texture, and a view of that one.
                unsafe {
                    list.ResourceBarrier(&[transition(
                        cover,
                        D3D12_RESOURCE_STATE_COPY_DEST,
                        D3D12_RESOURCE_STATE_RENDER_TARGET,
                    )]);
                    list.ClearRenderTargetView(view, &[1.0; 4], Some(&[whole]));
                    list.ResourceBarrier(&[transition(
                        cover,
                        D3D12_RESOURCE_STATE_RENDER_TARGET,
                        D3D12_RESOURCE_STATE_COPY_DEST,
                    )]);
                }
            }
        }
        read
    }

    /// The part of a picture of `size` that x, y, width and height lie in.
    fn rect_within([x, y, w, h]: [u32; 4], size: [u32; 2]) -> Option<RECT> {
        let (right, bottom) = (x.saturating_add(w).min(size[0]), y.saturating_add(h).min(size[1]));
        (x < right && y < bottom)
            .then_some(RECT { left: x as i32, top: y as i32, right: right as i32, bottom: bottom as i32 })
    }

    #[derive(Clone)]
    struct Prepared {
        buffer: ID3D12Resource,
        /// A copy in the card's memory for a picture that is blended, so that
        /// each frame's draw does not read the PC's memory over the bus.
        vram: Option<(ID3D12Resource, u64, Arc<AtomicBool>)>,
        footprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT,
        blend: bool,
    }

    static DRAWN: [Mutex<Option<Drawn>>; 4] = [const { Mutex::new(None) }; 4];

    fn texel(format: DXGI_FORMAT) -> Option<Texel> {
        Some(match format {
            DXGI_FORMAT_R8G8B8A8_UNORM => Texel::Rgba8,
            DXGI_FORMAT_B8G8R8A8_UNORM => Texel::Bgra8,
            DXGI_FORMAT_R10G10B10A2_UNORM => Texel::Rgb10a2,
            DXGI_FORMAT_R16G16B16A16_FLOAT => Texel::Rgba16f,
            _ => return None,
        })
    }

    fn alloc_vram_buffer(device: &ID3D12Device, size: u64) -> Option<ID3D12Resource> {
        let heap = D3D12_HEAP_PROPERTIES {
            Type: D3D12_HEAP_TYPE_DEFAULT,
            ..Default::default()
        };
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            Alignment: 0,
            Width: size,
            Height: 1,
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: DXGI_FORMAT_UNKNOWN,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
            Flags: D3D12_RESOURCE_FLAG_NONE,
        };
        let mut res: Option<ID3D12Resource> = None;
        // SAFETY: standard committed DEFAULT-heap buffer in COMMON state.
        unsafe {
            device
                .CreateCommittedResource(
                    &heap,
                    D3D12_HEAP_FLAG_NONE,
                    &desc,
                    D3D12_RESOURCE_STATE_COMMON,
                    None,
                    &mut res,
                )
                .ok()?;
        }
        res.inspect(|buffer| crate::hostmem::committed(crate::hostmem::Pool::Diagnostics, &heap, buffer))
    }

    /// Has `paint` paint its picture for `output` into a buffer; `None` if it
    /// gives none or there is no memory.
    fn prepare(host: &crate::host::Host, paint: &Painter, output: Output) -> Option<Prepared> {
        let (width, height, rgba) = paint(output.width, output.height)?;
        if width == 0 || height == 0 || rgba.len() != (width * height) as usize {
            return None;
        }
        if !blend::ready(host, output.format) {
            let picture = Picture { width, height, pixels: rgba.iter().map(|&[r, g, b, _]| [r, g, b]).collect() };
            return prepare_solid(host, &picture, output);
        }
        let pitch = u64::from(width) * 4;
        let bytes = pitch * u64::from(height);
        let (buffer, data) = host.upload_buffer(crate::hostmem::Pool::Upload, bytes)?;
        // SAFETY: the new mapped buffer holds `rgba.len() * 4` bytes; nothing reads it yet.
        unsafe { std::ptr::copy_nonoverlapping(rgba.as_ptr().cast::<u8>(), data, rgba.len() * 4) };
        let vram = alloc_vram_buffer(&host.device, bytes).map(|r| (r, bytes, Arc::new(AtomicBool::new(false))));
        let footprint = placed(DXGI_FORMAT_R8G8B8A8_UNORM, width, height, pitch);
        Some(Prepared { buffer, vram, footprint, blend: true })
    }

    /// The picture as a texture of the back buffer's format, copied over it.
    fn prepare_solid(host: &crate::host::Host, picture: &Picture, output: Output) -> Option<Prepared> {
        let texel = texel(output.format)?;
        let pitch = (u64::from(picture.width) * texel.bytes() as u64)
            .next_multiple_of(u64::from(D3D12_TEXTURE_DATA_PITCH_ALIGNMENT));
        let (buffer, data) = host.upload_buffer(crate::hostmem::Pool::Upload, pitch * u64::from(picture.height))?;
        // SAFETY: the new mapped buffer holds pitch bytes for each row.
        unsafe { encode_with_white(picture, texel, data, pitch as usize, output.pq_white) };
        let footprint = placed(output.format, picture.width, picture.height, pitch);
        Some(Prepared { buffer, vram: None, footprint, blend: false })
    }

    fn placed(format: DXGI_FORMAT, width: u32, height: u32, pitch: u64) -> D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
        D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
            Offset: 0,
            Footprint: D3D12_SUBRESOURCE_FOOTPRINT { Format: format, Width: width, Height: height, Depth: 1, RowPitch: pitch as u32 },
        }
    }

    /// Records into `list` the pictures shown over `back` (in the
    /// copy-destination state, and left so; `width` x `height` of `format`).
    /// Returns the buffers read, which the caller keeps until the list has run;
    /// `None` if nothing was recorded.
    pub(crate) fn record(
        host: &crate::host::Host,
        list: &ID3D12GraphicsCommandList,
        back: &ID3D12Resource,
        format: DXGI_FORMAT,
        width: u32,
        height: u32,
    ) -> Option<Vec<ID3D12Resource>> {
        texel(format)?;
        RECORDED_UPLOADS.lock().unwrap_or_else(|e| e.into_inner()).clear();
        LAID.lock().unwrap_or_else(|e| e.into_inner()).clear();
        let shown = |place: Place| SLOTS[place as usize].shown.load(Ordering::Acquire);
        let solid_white = format == DXGI_FORMAT_R10G10B10A2_UNORM && crate::hdr::hdr_active() && !blend::ready(host, format);
        let output = Output { width, height, format, pq_white: solid_white.then(|| crate::hdr::paper_white().to_bits()) };
        let menu = shown(Place::Middle);
        let mut buffers = Vec::new();
        // The bottom of the top's picture, for the card under it; and the corner's panel, which
        // the card does not cover.
        let mut top = 0;
        let mut corner = None;
        for place in PLACES {
            if !shown(place) || (menu && place == Place::Card) {
                continue;
            }
            let Some((kept, at)) = record_one(host, list, back, output, place, (top, corner)) else { continue };
            if place == Place::Top {
                top = at[1] + at[3];
            }
            if place == Place::Corner {
                corner = Some(at);
            }
            buffers.extend(kept);
        }
        (!buffers.is_empty()).then_some(buffers)
    }

    /// [`record`] for the picture at `place`.
    fn record_one(
        host: &crate::host::Host,
        list: &ID3D12GraphicsCommandList,
        back: &ID3D12Resource,
        output: Output,
        place: Place,
        others: Others,
    ) -> Option<(Vec<ID3D12Resource>, [u32; 4])> {
        let mut drawn = DRAWN[place as usize].lock().unwrap_or_else(|e| e.into_inner());
        let d = drawn.get_or_insert_with(|| Drawn::new(output));
        let hides = if place == Place::Middle { HIDES.load(Ordering::Acquire) } else { 0 };
        d.settle(output, hides);
        let apart = if place == Place::Middle && menu_paint_off_present() { painter() } else { None };
        if apart.is_some()
            && let Some(done) = DONE.lock().unwrap_or_else(|e| e.into_inner()).take()
        {
            d.take(done);
        }
        // (While one is painted a changed one waits: the newest is painted next.)
        if (apart.is_none() || !BUSY.load(Ordering::Acquire))
            && let Some((number, paint)) = changed(place, d.asked)
        {
            match apart {
                Some(painter) => {
                    BUSY.store(true, Ordering::Release);
                    d.asked = number;
                    let _ = painter.send(Asked { paint, output, hides, busy: Busy });
                }
                None => {
                    // One that gives no picture yet is asked again at the next present.
                    if let Some(panel) = prepare(host, &paint, output) {
                        d.panel = Some(panel);
                        d.asked = number;
                    }
                }
            }
        }
        record_prepared(host, list, back, output, place, others, d.panel.as_ref()?)
    }

    /// What a card keeps clear of: the bottom of the picture at the top (0: none), and where the
    /// corner's is (x, y, width and height).
    type Others = (u32, Option<[u32; 4]>);

    /// Where a card `w` x `h` goes that would be at (`x`, `y`): under the corner's panel where the
    /// two would meet and there is room for it. Their shadows may.
    fn clear_of_corner((x, y): (u32, u32), (w, h): (u32, u32), height: u32, corner: Option<[u32; 4]>) -> (u32, u32) {
        let Some([cx, cy, cw, ch]) = corner else { return (x, y) };
        let shadows = 2 * super::painted::card_shadow_room(height);
        let meet = |a: u32, aw: u32, b: u32, bw: u32| a + shadows < b + bw && b + shadows < a + aw;
        // (A shadow's room above the card is cut short, `painted::card`: it is not counted there.)
        let across = meet(x, w, cx, cw);
        let down = y < cy + ch && cy + shadows / 2 < y + h;
        let under = cy + ch - (shadows / 2).min(ch);
        if across && down && under + h <= height { (x, under) } else { (x, y) }
    }

    /// Where a picture `w` x `h` goes beside the `others`.
    fn at(place: Place, (width, height): (u32, u32), (w, h): (u32, u32), (top, corner): Others) -> Option<(u32, u32)> {
        if w > width || h > height {
            return None;
        }
        // (The pictures have room for their shadow around them: a panel at the
        // top is itself 44 pixels down at 1080.)
        let edge = (16 * height).div_ceil(1080);
        let (x, y) = match place {
            Place::Middle => ((width - w) / 2, (height - h) / 2),
            Place::Corner => super::panels::place((w, h), (width, height), (14 * height).div_ceil(941)),
            Place::Top => ((width - w) / 2, edge),
            Place::Card => clear_of_corner(((width - w) / 2, if top == 0 { edge } else { top }), (w, h), height, corner),
        };
        (y + h <= height).then_some((x, y))
    }

    /// Records the blend (or, without its pass, the copy) of `panel` at
    /// `place`; the buffers read, and where it went: x, y, width and height.
    fn record_prepared(
        host: &crate::host::Host,
        list: &ID3D12GraphicsCommandList,
        back: &ID3D12Resource,
        output: Output,
        place: Place,
        others: Others,
        panel: &Prepared,
    ) -> Option<(Vec<ID3D12Resource>, [u32; 4])> {
        let Output { width, height, format, .. } = output;
        let Prepared { buffer, vram, footprint, blend: is_blend } = panel;
        let f = footprint.Footprint;
        let (x, y) = at(place, (width, height), (f.Width, f.Height), others)?;
        if *is_blend {
            let mut kept = Vec::with_capacity(2);
            let src = if let Some((vram_res, bytes, uploaded)) = vram {
                if !uploaded.swap(true, Ordering::AcqRel) {
                    RECORDED_UPLOADS.lock().unwrap_or_else(|e| e.into_inner()).push(uploaded.clone());
                    // Copied into the card's memory once. COMMON promotes to
                    // COPY_DEST at the copy, and is left readable by the draw.
                    // SAFETY: an open list and two live buffers of `bytes` bytes.
                    unsafe {
                        list.CopyBufferRegion(vram_res, 0, buffer, 0, *bytes);
                        list.ResourceBarrier(&[transition(
                            vram_res,
                            D3D12_RESOURCE_STATE_COPY_DEST,
                            D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,
                        )]);
                    }
                    kept.push(buffer.clone());
                }
                kept.push(vram_res.clone());
                vram_res
            } else {
                kept.push(buffer.clone());
                buffer
            };
            let at = [x, y, f.Width, f.Height];
            let drawn = blend::draw(host, list, back, format, (width, height), src, f.RowPitch, (x, y), (f.Width, f.Height));
            if drawn {
                let pixels = Some((src.clone(), f.RowPitch));
                LAID.lock().unwrap_or_else(|e| e.into_inner()).push(Laid { pixels, at });
            }
            return drawn.then_some((kept, at));
        }
        let from = D3D12_TEXTURE_COPY_LOCATION {
            // SAFETY: a borrowed pointer the location never releases.
            pResource: unsafe { std::mem::transmute_copy(buffer) },
            Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: *footprint },
        };
        let to = D3D12_TEXTURE_COPY_LOCATION {
            // SAFETY: as above.
            pResource: unsafe { std::mem::transmute_copy(back) },
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
        };
        // SAFETY: an open list; the back buffer is a copy destination and
        // holds the footprint at (x, y); the caller keeps the buffer until
        // the list has run.
        unsafe { list.CopyTextureRegion(&to, x, y, 0, &from, None) };
        let at = [x, y, f.Width, f.Height];
        LAID.lock().unwrap_or_else(|e| e.into_inner()).push(Laid { pixels: None, at });
        Some((vec![buffer.clone()], at))
    }

    #[test]
    fn a_card_goes_under_the_top_picture_and_none_leaves_the_output() {
        let out = (1920, 1080);
        assert_eq!(at(Place::Middle, out, (1920, 1080), (0, None)), Some((0, 0)));
        assert_eq!(at(Place::Top, out, (400, 100), (0, None)), Some((760, 16)));
        assert_eq!(at(Place::Card, out, (400, 100), (0, None)), Some((760, 16)));
        assert_eq!(at(Place::Card, out, (400, 100), (160, None)), Some((760, 160)));
        assert_eq!(at(Place::Card, out, (400, 1000), (160, None)), None);
        assert_eq!(at(Place::Middle, out, (1921, 1080), (0, None)), None);
    }

    /// Beside a panel in a corner it stays where it is; one that reaches it goes under it.
    #[test]
    fn a_card_does_not_cover_the_corners_panel() {
        let out = (2560, 1440);
        let room = super::painted::card_shadow_room(1440);
        let card = |w: u32, corner| at(Place::Card, out, (w, 160), (0, Some(corner)));
        assert_eq!(card(700, [22, 22, 720, 110]), Some((930, 22)));
        // Their shadows alone may meet.
        assert_eq!(card(700, [22, 22, 908 + room, 110]), Some((930, 22)));
        let wide = [22, 22, 1100, 110];
        assert_eq!(card(700, wide), Some((930, 22 + 110 - room)));
        // On the right, and at the bottom, where it is far away.
        assert_eq!(card(700, [1500, 22, 1038, 600]), Some((930, 22 + 600 - room)));
        assert_eq!(card(700, [22, 1300, 1100, 110]), Some((930, 22)));
        // A panel as high as the output: it is drawn over it rather than not at all.
        assert_eq!(card(700, [22, 22, 1100, 1400]), Some((930, 22)));
    }

    /// The menu's picture from its thread: kept while the next is painted, and
    /// never one of a menu closed since or of another output.
    #[test]
    fn a_menus_picture_stays_until_the_next_and_goes_with_its_menu() {
        let output = |width| Output { width, height: 1080, format: DXGI_FORMAT_R8G8B8A8_UNORM, pq_white: None };
        let done = |width, hides, panel| Done { output: output(width), hides, panel };
        let mut d: Drawn<u32> = Drawn::new(output(1920));
        d.settle(output(1920), 0);
        d.take(done(1920, 0, Some(1)));
        assert_eq!(d.panel, Some(1));
        // The next one could not be painted: the last stays.
        d.asked = 7;
        d.take(done(1920, 0, None));
        assert_eq!((d.panel, d.asked), (Some(1), 7));
        // Closed and opened again: nothing of the last, even if it comes late.
        d.settle(output(1920), 1);
        assert_eq!((d.panel, d.asked), (None, 0));
        d.take(done(1920, 0, Some(2)));
        assert_eq!(d.panel, None);
        d.take(done(1920, 1, Some(3)));
        assert_eq!(d.panel, Some(3));
        // Another output, and its first picture could not be painted: asked again.
        d.settle(output(2560), 1);
        d.asked = 9;
        d.take(done(2560, 1, None));
        assert_eq!((d.panel, d.asked), (None, 0));
        d.take(done(1920, 1, Some(4)));
        assert_eq!((d.panel, d.asked), (None, 0));
    }

    #[test]
    fn overlay_buffers_and_visible_heaps_use_distinct_memory_accounts() {
        use crate::hostmem::{accounting_tags, descriptor_heap, query_heap};
        use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0;
        use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory2, DXGI_CREATE_FACTORY_FLAGS, IDXGIAdapter, IDXGIFactory4};

        // SAFETY: standalone software device, no game or physical adapter.
        unsafe {
            let factory: IDXGIFactory4 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0)).unwrap();
            let Ok(adapter) = factory.EnumWarpAdapter::<IDXGIAdapter>() else { return };
            let mut device: Option<ID3D12Device> = None;
            D3D12CreateDevice(&adapter, D3D_FEATURE_LEVEL_11_0, &mut device).unwrap();
            let device = device.unwrap();
            let buffer = alloc_vram_buffer(&device, 65537).unwrap();
            assert_eq!(accounting_tags(&buffer), [true, false]);
            for visible in [false, true] {
                let heap: ID3D12DescriptorHeap = device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                    Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
                    NumDescriptors: 16,
                    Flags: if visible { D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE } else { D3D12_DESCRIPTOR_HEAP_FLAG_NONE },
                    NodeMask: 0,
                }).unwrap();
                descriptor_heap(&device, &heap);
                assert_eq!(accounting_tags(&heap), [false, visible]);
            }
            let mut query = None;
            device.CreateQueryHeap(
                &D3D12_QUERY_HEAP_DESC { Type: D3D12_QUERY_HEAP_TYPE_TIMESTAMP, Count: 2, NodeMask: 0 },
                &mut query,
            ).unwrap();
            let query = query.unwrap();
            query_heap(&query, 2);
            assert_eq!(accounting_tags(&query), [false, true]);
        }
    }

    #[test]
    fn blend_shader_selects_exact_sdr_scrgb_and_hdr10_pq_modes() {
        assert_eq!(blend::hdr_blend_modes(DXGI_FORMAT_R8G8B8A8_UNORM, false), (0, 0));
        assert_eq!(blend::hdr_blend_modes(DXGI_FORMAT_B8G8R8A8_UNORM, false), (0, 0));
        assert_eq!(blend::hdr_blend_modes(DXGI_FORMAT_R10G10B10A2_UNORM, false), (0, 0));
        assert_eq!(blend::hdr_blend_modes(DXGI_FORMAT_R10G10B10A2_UNORM, true), (0, 1));
        assert_eq!(blend::hdr_blend_modes(DXGI_FORMAT_R16G16B16A16_FLOAT, false), (1, 0));
        assert_eq!(blend::hdr_blend_modes(DXGI_FORMAT_R16G16B16A16_FLOAT, true), (2, 0));
        for hdr in [false, true] {
            assert_eq!(blend::hdr_blend_modes(DXGI_FORMAT_R8_UNORM, hdr), (0, 2), "a cover is no colour");
        }
    }

    #[test]
    fn a_solid_panel_covers_no_more_than_the_picture() {
        let rect = |at, size| rect_within(at, size).map(|r| [r.left, r.top, r.right, r.bottom]);
        assert_eq!(rect([20, 20, 300, 200], [1920, 1080]), Some([20, 20, 320, 220]));
        assert_eq!(rect([1800, 1000, 300, 200], [1920, 1080]), Some([1800, 1000, 1920, 1080]), "made smaller since");
        assert_eq!(rect([1920, 0, 10, 10], [1920, 1080]), None, "outside");
        assert_eq!(rect([5, 5, 0, 10], [1920, 1080]), None, "empty");
        assert_eq!(rect([u32::MAX, 0, 2, 2], [u32::MAX, 1]), None, "no overflow");
    }
}
