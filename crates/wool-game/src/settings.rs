// Adapted in part from VODKA v0.8.0 / LMB v0.7.0, GPL-3.0-or-later.
//! The title's graphics settings the layer offers the player (the
//! settings file and the menu over the game, `wool_hle::settings`):
//! where each lies in the title's settings block, its type, the values
//! offered, and when a change reaches the picture.
//!
//! The block (0x6F8 bytes) is the one `frame_settings_mgr_apply` takes
//! and makes current: a profile part at +0x10 and the system part at
//! +0x450, whose graphics part is at +0x460, its advanced graphics part
//! at +0x4E0, its video part at +0x628 and its AI part at +0x678.
//! Offsets here are of the block, as read in the title's code.

/// The size of a settings block.
pub const BLOCK_SIZE: usize = 0x6F8;

/// How a field is stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// One byte, 0 or 1.
    Bool,
    U32,
    I32,
    F32,
}

/// What an option sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// A field of the title's settings block, at this offset.
    Field { at: usize, kind: Kind },
    /// The render size while an upscaler of ours answers the title's, as
    /// a part of the output size (`apps/wool` `fsr_render_size`).
    UpscalerScale,
    /// The driver's low latency mode (`wool_gpu::reflex`): 0 off, 1 on,
    /// 2 on with boost.
    Reflex,
    /// Experimental NVIDIA Reflex 2 Frame Warp: 0 off (default), 1 on.
    FrameWarp,
    /// The most Frame Warp turns a frame, in degrees
    /// (`wool_gpu::framewarp::set_reach`).
    FrameWarpReach,
    /// What answers the title's upscaler (`wool_gpu::dlss`): 0 the
    /// title's own, 1 DLSS, 2 FSR, [`XESS_SR`].
    Upscaler,
    /// The upscaled picture's sharpening (`wool_gpu::sharpen`): 0 off
    /// to 1.
    Sharpening,
    /// Which sharpening filter runs on DLSS output (`wool_gpu::sharpen`):
    /// 0 AMD RCAS (default), 1 AMD CAS.
    Sharpener,
    /// DLSS Ray Reconstruction: 0 off, 1 on.
    RayReconstruction,
    /// Max Ray Tracing (`wool_gpu::max_rt`): Ray Reconstruction takes the
    /// title's reflection rays raw (`wool_gpu::rrraw`): 0 off, 1 on.
    BeerRr,
    /// DLSS 5 neural rendering on the finished picture
    /// (`wool_gpu::dlss::nr`, experimental): 0 off, 1 on.
    NeuralRendering,
    /// The size its model works at, each side as a part of the picture's
    /// (`wool_gpu::dlss::nr::ask_scale`): 1, 0.75, 0.5 or 0.25.
    NeuralRenderingScale,
    /// Live exposure brightness offset in EV (`wool_gpu::planes`): -2.0 to +2.0.
    Exposure,
    HudPlacement,
    HudScale,
    /// The pictures frame generation makes to each of the title's frames
    /// (`wool_gpu::dlssfg`): 0 none, 1 to 3.
    FrameGeneration,
    /// What generates them (`wool_gpu::dlssfg`): 1 DLSS, 2 FSR, [`XESS_FG`].
    FrameGenerator,
    /// NVIDIA's DLSS model, by NGX's preset number (`wool_gpu::dlss`
    /// `ask_preset`): 11 K, 12 L, 13 M.
    DlssPreset,
    /// The levels below the title's choice every streamed texture is asked
    /// for (`wool_gpu::cardmem` `ask_texture_drop`): 0 to 2.
    TextureDetail,
    /// Opt-in NVAPI CPU-Visible VRAM (CVV) for NVIDIA GPUs with Resizable BAR /
    /// expanded BAR1 (> 256 MiB) when D3D12 `GPU_UPLOAD` is unavailable: 0 off, 1 on.
    NvapiCvv,
    /// The title's first-person view (`wool_hle::firstperson`): 0 off,
    /// 1 on.
    FirstPerson,
    /// Horizontal field of view of the first-person camera in whole degrees at
    /// 16:9. Default leaves the camera alone.
    FirstPersonFov,
    /// One of the title's screen effects ([`ScreenEffect`]): 0 left out, 1
    /// kept (the title's own look).
    ScreenEffect(ScreenEffect),
    /// HDR10 output (`wool_gpu::hdr::ask_hdr`): 0 off (SDR), 1 on (HDR10).
    Hdr,
    /// Nits the title's interface planes and the layer's pictures are shown at
    /// on an HDR10 output (`wool_gpu::hdr::ask_paper_white`).
    HdrPaperWhite,
    /// Draw distance: `lod_scale`, `grass_lod` and, below 100%, the inverse of
    /// `small_cull_threshold`, where those options are at default.
    DrawScale,
    /// People in the street, a factor on their number (`wool_hle::population`).
    CrowdDensity,
    /// Cars in the street, a factor on their number (`wool_hle::population`).
    TrafficDensity,
    /// Whether rain missing in free play is brought back: 0 off, 1 on; default
    /// follows `WOOL_RAIN_FIX`.
    RainFix,
    /// Whether the layer picks the weather itself, rain and fog and storms more
    /// often, in place of the title's schedule (`wool_hle::settings::varied_weather`):
    /// 0 off, 1 calm, 2 fast.
    VariedWeather,
    /// When the performance advisor shows a card
    /// (`wool_gpu::overlay::advisor::Mode`): 0 never, 1 for a problem.
    PerfAlerts,
    /// Display language for the layer's menu, overlay and advisor
    /// (`wool_core::i18n`): index into `LANGUAGE_TAGS`, or `None` for auto.
    Language,
    /// A size, two u32 fields of the title's settings block: the width at
    /// `width_at`, the height at `height_at`. Its choices' values are
    /// [`size`]'s.
    OutputSize { width_at: usize, height_at: usize },
    /// The frame-rate cap, a u32 field of the title's settings block at `at`:
    /// frames a second, or [`AUTO_RATE`]. The layer paces the title's frames
    /// to it; what the field is given is [`rate_field`]'s.
    FrameRate { at: usize },
}

impl Target {
    /// The text of what the layer does with one of its own options left
    /// at default; `None` for a field of the title's, whose default is the
    /// title's value. The frame-rate cap is the one field with a default of
    /// the layer's: the text of the choice taken (this is the one place that
    /// says it; `None` here would leave the title's own).
    pub const fn layer_default(self) -> Option<&'static str> {
        match self {
            Target::Field { .. } | Target::OutputSize { .. } | Target::FirstPersonFov => None,
            Target::FrameRate { .. } => Some("60"),
            Target::Upscaler => Some("DLSS where the card has it, else FSR"),
            Target::UpscalerScale => Some("performance"),
            Target::Sharpening => Some("0.2"),
            Target::Exposure => Some("0.0 EV"),
            Target::HudPlacement => Some("centered"),
            Target::HudScale => Some("100%"),
            Target::Reflex => Some("on"),
            Target::FrameGeneration => Some("off"),
            Target::FrameGenerator => Some("DLSS where the card has it, else FSR"),
            // (M on GeForce RTX 40 and 50 cards: `wool_core::card`, which the menu and the launcher ask.)
            Target::DlssPreset => Some("K"),
            Target::TextureDetail => Some("full"),
            Target::NvapiCvv => Some("off"),
            Target::Language => Some("auto"),
            Target::FirstPerson => Some("off"),
            Target::ScreenEffect(_) => Some("on"),
            Target::Hdr => Some("off"),
            Target::HdrPaperWhite => Some("150"),
            Target::DrawScale | Target::CrowdDensity | Target::TrafficDensity => Some("100%"),
            Target::PerfAlerts => Some("on"),
            Target::Sharpener => Some("rcas"),
            Target::RayReconstruction | Target::BeerRr | Target::NeuralRendering | Target::FrameWarp | Target::VariedWeather => Some("off"),
            Target::NeuralRenderingScale => Some("100%"),
            Target::FrameWarpReach => Some("1.9"),
            Target::RainFix => Some("launcher"),
        }
    }

    /// Whether it sets fields of the title's settings block (else it is one
    /// of the layer's own options).
    pub const fn in_block(self) -> bool {
        matches!(
            self,
            Target::Field { .. } | Target::OutputSize { .. } | Target::FrameRate { .. } | Target::DrawScale
        )
    }
}

/// XeSS's number among the upscalers and among the generators, the engine's
/// (`wool_gpu::dlss::XESS`). No option offers it yet; a variable may ask for it.
pub const XESS_SR: f64 = 3.0;
pub const XESS_FG: f64 = 3.0;

/// One of the title's screen effects the layer can leave out ([`Target::ScreenEffect`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenEffect {
    /// Depth of field: the circle of confusion made 0 (`wool_gpu::shader_cache`).
    DepthOfField,
    /// The vignette of the final composite (`wool_gpu::shader_cache`).
    Vignette,
    /// The darker vignette when aiming or moving fast (`apps/wool` `hooks::aim_vignette`).
    AimVignette,
    /// The screen gradient behind the dark screen edges, in the composite and the
    /// local-exposure grid (`wool_gpu::shader_cache`).
    DarkEdges,
    /// Heat-haze shimmer distortion in `PS_EarlyComposite_HeatHaze_*` and
    /// `CS_*ApplyDiffusionInScattering_HeatHaze` (`wool_gpu::shader_cache`).
    HeatHaze,
}

/// A size as one number, a [`Choice`]'s value for [`Target::OutputSize`]:
/// width x 65536 + height. Both sides are below 65536, so the number is
/// below 2^32 and an f64 holds it exactly; [`size_of`] gives the two back.
pub const fn size(width: u32, height: u32) -> f64 {
    (width as u64 * 65536 + height as u64) as f64
}

/// The width and the height of a number made by [`size`].
pub fn size_of(v: f64) -> (u32, u32) {
    let n = v as u64;
    ((n >> 16) as u32, (n & 0xFFFF) as u32)
}

/// The output sizes in the title's own fixed mode list (all 16:9). Any
/// other size of the Resolution option needs `wool-ultrawide`'s
/// any-resolution patches to be shown at that size.
pub const TITLE_SIZES: [(u32, u32); 5] = [
    (3840, 2160),
    (2560, 1440),
    (1920, 1080),
    (1664, 936),
    (1280, 720),
];

/// Whether the title lists `(width, height)` itself ([`TITLE_SIZES`]).
pub fn title_lists(width: u32, height: u32) -> bool {
    TITLE_SIZES.contains(&(width, height))
}

/// The largest the title's UI plane (its second set of back buffers) gets
/// for a `width` x `height` output, for the back-buffer budget: 3840x2160
/// for the sizes it lists; for any other, the size `wool-ultrawide` lays
/// the UI out at with default HUD scale, including the pause map adjustment
/// at native scale. On Series S the patches set the plane's target to this
/// size while `wool_hle` keeps `uiResolution` at 3840x2160.
pub fn ui_plane(width: u32, height: u32) -> (u32, u32) {
    if width == 0 || height == 0 || title_lists(width, height) {
        return (3840, 2160);
    }
    let (w, h) = (f64::from(width), f64::from(height));
    let mut k = (2160.0 / h)
        .max(3840.0 / w)
        .max(1.0)
        .min(16384.0 / w.max(h));
    if (k - 1.0).abs() <= 1e-3 {
        if u64::from(width) * 9 == u64::from(height) * 16 {
            return (width, height);
        }
        k = 1.01;
    }
    ((w * k).round() as u32, (h * k).round() as u32)
}

/// The size a `WOOL_RESOLUTION`-style text names, if it is one of the
/// Resolution option's choices (case ignored, e.g. `2560x1600`).
pub fn output_choice(text: &str) -> Option<(u32, u32)> {
    let def = SETTINGS
        .iter()
        .find(|s| matches!(s.target, Target::OutputSize { .. }))?;
    def.choices
        .iter()
        .find(|c| c.text.eq_ignore_ascii_case(text.trim()))
        .map(|c| size_of(c.value))
}

/// The size a text like `3440x1440` names, offered or not.
pub fn size_named(text: &str) -> Option<(u32, u32)> {
    let (w, h) = text.trim().split_once(['x', 'X'])?;
    let side = |s: &str| s.parse::<u32>().ok().filter(|&n| n != 0);
    Some((side(w)?, side(h)?))
}

/// The frame-rate cap's value for `auto`: the rate of the display the
/// title's window is on (a [`Choice`]'s value; never written to the title).
pub const AUTO_RATE: f64 = -1.0;
/// The frame-rate cap's value for `title`: the title's own cap left as it is.
pub const TITLE_RATE: f64 = -2.0;
/// The title's own cap, the same in its presets for every console: for the
/// name of that choice where the title is not there to be asked.
pub const TITLES_OWN_RATE: u32 = 30;

/// The value the title's frame-rate field is given for a cap of `fps` frames
/// a second (not 0). The title makes the least step of its game clocks from
/// it and counts a shorter frame as a whole step, so up to 60 it is the cap
/// itself, as the title's own; above, where a frame a hair short of the cap's
/// would run the game fast, it is 1000, the title's highest: a least step of
/// 1 ms, with the layer's pacing alone holding the cap. Never 0: the title
/// then makes the step from its `sync_interval`, 1/30 s in its presets.
pub const fn rate_field(fps: u32) -> u32 {
    if fps > 60 { 1000 } else { fps }
}

/// When a changed value reaches the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    /// While it runs: the title does not list the field among those
    /// whose change needs a restart (`frame_settings_needs_restart_cmp`),
    /// and the change goes the way the title's own changes go (its
    /// settings manager's set, then its commit at the manager's update).
    Now,
    /// While it runs, by the title's frame reset: the title lists the
    /// field among those whose change it keeps apart
    /// (`frame_settings_needs_restart_cmp`). Its settings manager's set
    /// puts such a change into its restart-pending block and asks for a
    /// frame reset; at the next frame boundary the render thread commits
    /// the block, gives the alias pool back, runs the 48 callbacks that
    /// make the targets, pools and passes again from the current
    /// settings, and builds the pool anew (the frame reset).
    /// The change goes to the same set as one that takes
    /// effect at once.
    Reset,
    /// At the next start, for the reason given: the field's only reader
    /// runs once.
    Start(&'static str),
}

/// The page of the menu and the section of the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    /// Fields whose effect was read in the title's code, and the layer's
    /// own option.
    Picture,
    /// Fields the title reads whose effect on this host is not known.
    Untested,
}

/// One value offered: its text in the file and the menu, and the number
/// stored (as the field's kind; for one of the layer's own options, as its
/// [`Target`] says).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Choice {
    pub text: &'static str,
    pub value: f64,
}

/// One option of the file and the menu.
#[derive(Debug, Clone, Copy)]
pub struct Setting {
    /// The file's key (ours, not the title's).
    pub key: &'static str,
    pub page: Page,
    pub label: &'static str,
    /// What it does, in one line.
    pub about: &'static str,
    pub target: Target,
    pub choices: &'static [Choice],
    pub when: When,
    /// An environment variable that sets the same thing and wins over
    /// the file.
    pub env: Option<&'static str>,
}

const fn c(text: &'static str, value: f64) -> Choice {
    Choice { text, value }
}

const OFF: Choice = c("off", 0.0);
const ON: Choice = c("on", 1.0);
const SWITCH: &[Choice] = &[OFF, ON];
/// The title's quality levels (its enum table 0x146D70D18 also has
/// Custom 4 and Special 5, which are not offered).
const QUALITY: &[Choice] = &[LOW, MEDIUM, HIGH, ULTRA];
const LOW: Choice = c("low", 0.0);
const MEDIUM: Choice = c("medium", 1.0);
const HIGH: Choice = c("high", 2.0);
const ULTRA: Choice = c("ultra", 3.0);

/// Why a value of the title's water waits: it copies them when it makes its
/// water, at the start and at a frame reset, and a change of them alone asks
/// for no reset (they are not on its restart list).
pub const WATER_ONCE: &str = "the title makes its water with this value at the start";

/// Why the ray-traced shadows of the sun and of local lights wait: the title
/// reads both where it sets its shadows up, at the start and at a frame
/// reset, and a change of them asks for no reset.
pub const SHADOWS_ONCE: &str = "the title sets these shadows up with this value at the start";
/// Why the indirect light and the reflections wait: changed during play the
/// title has crashed, and its lights have moved.
pub const UNSAFE_IN_PLAY: &str = "a change during play can crash the title or move its lights";
/// Why trees above medium wait for the start (`apps/wool`'s `tree_quality`).
pub const PATCHED_ONCE: &str = "the title's code is patched for it once, before it runs";

/// A level the title has that is no longer offered: a settings file that
/// names it still gives the option a value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Retired {
    pub key: &'static str,
    /// The level as the file wrote it, and its number in the title.
    pub was: Choice,
    /// The text of the choice taken in its place.
    pub now: &'static str,
    pub why: Why,
}

/// Why a level is no longer offered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// The title's code does the same with both.
    Same,
    /// The other is the better one of the two.
    Better,
    /// It spoils the picture.
    Spoils,
}

const fn same(key: &'static str, was: Choice, now: &'static str) -> Retired {
    Retired { key, was, now, why: Why::Same }
}

const fn better(key: &'static str, was: Choice, now: &'static str) -> Retired {
    Retired { key, was, now, why: Why::Better }
}

const fn spoils(key: &'static str, was: Choice, now: &'static str) -> Retired {
    Retired { key, was, now, why: Why::Spoils }
}

/// The levels not offered: those the title's readers treat as another one,
/// and those worse than the level below them.
pub const RETIRED: &[Retired] = &[
    // The sun's shadow map: 1536, 1280, 2048 and 4096 a side from low to ultra.
    better("directional_shadow_quality", MEDIUM, "low"),
    // The size's shift: none at high, one at medium and ultra, two at low.
    better("shadow_alpha_shadow_quality", ULTRA, "high"),
    // Above low, one size: 256 a side against 128.
    same("reflection_quality", HIGH, "medium"),
    same("reflection_quality", ULTRA, "medium"),
    // At half the render size below high, at all of it from high on.
    same("subsurface_scatter_quality", LOW, "medium"),
    same("subsurface_scatter_quality", ULTRA, "high"),
    // Compared with low alone.
    same("lighting_quality", HIGH, "medium"),
    same("lighting_quality", ULTRA, "medium"),
    same("shadow_grass_shadows", HIGH, "medium"),
    same("shadow_grass_shadows", ULTRA, "medium"),
    same("rt_directional_shadows", MEDIUM, "high"),
    same("rt_directional_shadows", ULTRA, "high"),
    same("rt_local_shadows", MEDIUM, "high"),
    same("rt_local_shadows", ULTRA, "high"),
    same("water_lighting_quality", MEDIUM, "high"),
    same("water_lighting_quality", ULTRA, "high"),
    // The same two factors for low and medium.
    same("imposter_quality", LOW, "medium"),
    // White fog outdoors; coloured noise on faces. High is the consoles' own highest.
    spoils("global_illumination_quality", ULTRA, "high"),
    spoils("alpha_transmission", ULTRA, "high"),
    // Off on every console. Above it: shadows cut at edges, 2x2 squares, trees that flicker.
    spoils("directional_screen_space_shadow_quality", c("1", 1.0), "0"),
    spoils("directional_screen_space_shadow_quality", c("2", 2.0), "0"),
    spoils("directional_screen_space_shadow_quality", c("3", 3.0), "0"),
    spoils("vrs_enabled", ON, "off"),
    spoils("tree_tessellation_enabled", ON, "off"),
];

/// A value earlier versions offered that this engine does not have: a file that
/// names it is left as it is, and the option takes the nearest one meanwhile.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gone {
    pub key: &'static str,
    pub was: &'static str,
    /// The text of the choice taken in its place; `None`: the default.
    pub now: Option<&'static str>,
}

const fn gone(key: &'static str, was: &'static str, now: Option<&'static str>) -> Gone {
    Gone { key, was, now }
}

/// The values not offered now ([`Gone`]).
pub const GONE: &[Gone] = &[
    gone("upscaler", "dittosr", None),
    gone("frame_generator", "mvfg", None),
    gone("frame_generator", "ditto", None),
    gone("frame_generation", "5x", Some("4x")),
    gone("frame_generation", "6x", Some("4x")),
];

/// Options of this engine that no version of ours offers yet: a file's value is
/// kept as it stands and not applied, and no menu shows them. Their variables
/// work, for trying them.
pub const LATER: &[&str] = &[
    // (Runs with `beer_rr` alone: without the raw reflections it frays the edges of car windows.)
    "ray_reconstruction",
    "frame_warp",
    "frame_warp_reach",
    "depth_of_field",
    "vignette",
    "dark_edges",
    "heat_haze",
    "rain_fix",
    // The ultrawide patches lay the whole interface out by the picture's own shape, so
    // the radar's place and size of 0.1.4, for a 16:9 one, have nothing to hold on to.
    "hud_placement",
    "hud_scale",
];

/// Options the settings file still takes and applies that no menu shows (F1
/// and the launcher): no reader of theirs was found in the title
/// (`desired_fps`, `graphics_quality_preset`, `texture_quality`,
/// `sharpen_intensity`, `volumetrics_quality`, `water_quality`; every preset
/// of the title's has the last two at "custom", their parts being options of
/// their own); the layer turns the title's async compute off and runs its own
/// copy queues (`async_compute_enabled`, `transfer_queues_enabled`); and the
/// sync interval counts only with a frame-rate cap of 0, which the cap does
/// not offer; and the last three have one value left, every console's own
/// ([`RETIRED`]).
pub const HIDDEN: &[&str] = &[
    "sync_interval",
    "desired_fps",
    "graphics_quality_preset",
    "texture_quality",
    "sharpen_intensity",
    "volumetrics_quality",
    "water_quality",
    "async_compute_enabled",
    "transfer_queues_enabled",
    "directional_screen_space_shadow_quality",
    "vrs_enabled",
    "tree_tessellation_enabled",
];

impl Setting {
    /// Whether the menus (F1 and the launcher) show it.
    pub fn shown(&self) -> bool {
        !HIDDEN.contains(&self.key) && !self.later()
    }

    /// Whether a file's value is only kept ([`LATER`]).
    pub fn later(&self) -> bool {
        LATER.contains(&self.key)
    }

    /// The value not offered now that `value` names ([`GONE`]), and the choice
    /// taken in its place (`None`: the default).
    pub fn gone(&self, value: &str) -> Option<(&'static Gone, Option<usize>)> {
        let g = GONE.iter().find(|g| g.key == self.key && g.was.eq_ignore_ascii_case(value))?;
        Some((g, g.now.and_then(|now| self.choices.iter().position(|c| c.text == now))))
    }

    /// The level of this option no longer offered that `value` names, by its
    /// text or its number, and the choice taken in its place.
    pub fn retired(&self, value: &str) -> Option<(&'static Retired, usize)> {
        let number = value.parse::<f64>().ok();
        let r = RETIRED.iter().find(|r| {
            r.key == self.key && (r.was.text.eq_ignore_ascii_case(value) || number == Some(r.was.value))
        })?;
        Some((r, self.choices.iter().position(|c| c.text == r.now)?))
    }

    /// The level no longer offered with the title's number `v`.
    pub fn retired_level(&self, v: f64) -> Option<&'static Retired> {
        RETIRED.iter().find(|r| r.key == self.key && r.was.value == v)
    }
}

// Keep the file's text and the number identical.
macro_rules! numbers {
    ($($angle:literal),+ $(,)?) => {
        &[$(c(stringify!($angle), $angle as f64)),+]
    };
}

const DRAW_SCALE: &[Choice] = &[
    c("20%", 0.20),
    c("30%", 0.30),
    c("40%", 0.40),
    c("50%", 0.50),
    c("60%", 0.60),
    c("70%", 0.70),
    c("80%", 0.80),
    c("90%", 0.90),
    c("100%", 1.0),
    c("125%", 1.25),
    c("150%", 1.50),
];
const DENSITY_SCALE: &[Choice] = &[
    c("0%", 0.0),
    c("10%", 0.10),
    c("25%", 0.25),
    c("40%", 0.40),
    c("50%", 0.50),
    c("65%", 0.65),
    c("75%", 0.75),
    c("85%", 0.85),
    c("100%", 1.0),
    c("125%", 1.25),
    c("150%", 1.50),
];
/// Nits for the title's HDR peak brightness.
const HDR_PEAKS: &[Choice] = numbers![
    400, 500, 600, 700, 800, 900, 1000, 1100, 1200, 1300, 1400, 1500, 1600, 1700, 1800, 1900, 2000,
    2500, 3000, 4000,
];
/// The title's 0 to 100 HDR sliders, in steps of 5.
const HDR_LEVELS: &[Choice] = numbers![
    0, 5, 10, 15, 20, 25, 30, 35, 40, 45, 50, 55, 60, 65, 70, 75, 80, 85, 90, 95, 100,
];
/// Nits for the interface's white on an HDR10 output (BT.2408 puts it at 203).
const HDR_PAPER_WHITES: &[Choice] = numbers![80, 100, 120, 150, 180, 203, 250, 300, 400, 500];

const fn field(at: usize, kind: Kind) -> Target {
    Target::Field { at, kind }
}

const fn untested(
    key: &'static str,
    label: &'static str,
    about: &'static str,
    at: usize,
    kind: Kind,
    choices: &'static [Choice],
    when: When,
) -> Setting {
    Setting { key, page: Page::Untested, label, about, target: field(at, kind), choices, when, env: None }
}

/// Every option, in the order of the file and the menu. Left out of the
/// title's graphics, advanced graphics and video parts: what the layer's
/// presentation decides on this host (adapter and output, the other
/// resolutions, refresh rate, the window, triple buffering) and, of the HDR
/// fields, whether HDR is on (the layer's `hdr` decides), the defaults the
/// title's own menu starts from, and the filmic switch (no effect on the
/// picture was measured).
pub const SETTINGS: &[Setting] = &[
    Setting {
        key: "language",
        page: Page::Picture,
        label: "Language",
        about: "Display language for the menu, performance overlay and advisor. Takes effect immediately.",
        target: Target::Language,
        choices: &[
            c("en", 0.0),
            c("de", 1.0),
            c("fr", 2.0),
            c("pl", 3.0),
            c("tr", 4.0),
            c("zh-CN", 5.0),
            c("zh-TW", 6.0),
            c("es", 7.0),
            c("pt-BR", 8.0),
            c("ru", 9.0),
        ],
        when: When::Now,
        env: Some("WOOL_LANGUAGE"),
    },
    Setting {
        key: "resolution",
        page: Page::Picture,
        label: "Resolution",
        about: "Output size the title renders at: its window, its back buffers and the targets sized from the output (the render size is a part of it).",
        // video.resolutionFullscreen: frame_settings_fill_device_cfg copies
        // it into the device config and takes the mode of that size from
        // the title's own fixed list ([`TITLE_SIZES`]; one not in it
        // becomes a listed one there, while the frame resets take the
        // setting as it is). rdev_init makes the window and the back
        // buffers at the config's size, once; nothing makes the back
        // buffers again for a changed size.
        target: Target::OutputSize { width_at: 0x654, height_at: 0x658 },
        // For the sizes it does not list, `apps/wool` starts `wool-ultrawide`'s
        // any-resolution patches, which put the size in the list and give the
        // camera, the interface and the render pools its aspect.
        choices: &[
            c("3840x2160", size(3840, 2160)),
            c("3840x2400", size(3840, 2400)),
            c("5120x1440", size(5120, 1440)),
            c("3440x1440", size(3440, 1440)),
            c("2560x1600", size(2560, 1600)),
            c("2560x1440", size(2560, 1440)),
            c("1920x1200", size(1920, 1200)),
            c("1920x1080", size(1920, 1080)),
            c("1680x1050", size(1680, 1050)),
            c("1664x936", size(1664, 936)),
            c("1280x800", size(1280, 800)),
            c("1280x720", size(1280, 720)),
        ],
        when: When::Start("the title makes its window and back buffers at this size once, at start"),
        env: Some("WOOL_RESOLUTION"),
    },
    Setting {
        key: "hdr",
        page: Page::Picture,
        label: "HDR",
        about: "An HDR10 picture for a screen that has it. Turn HDR on in Windows first. If the screen refuses it, the game stays in SDR.",
        target: Target::Hdr,
        choices: &[c("off", 0.0), c("on", 1.0)],
        when: When::Start("the title queries HDR capability once at startup"),
        env: Some("WOOL_HDR"),
    },
    Setting {
        key: "hdr_peak_brightness",
        page: Page::Picture,
        label: "HDR: brightest light",
        about: "The brightest the picture gets, in nits. Set it to what your screen can do. The game's own is 1000.",
        // graphics.hdrPeakBrightness (the title's default,
        // hdrPeakBrightnessGameDefaultNits, is 1000): the brightest pixel
        // went to about 450, 1050 and 1950 nits at 400, 1000 and 2000,
        // the 99th percentile to 240, 370 and 480, while the median
        // stayed near 50.
        target: field(0x484, Kind::U32),
        choices: HDR_PEAKS,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "hdr_black_level",
        page: Page::Picture,
        label: "HDR: black level",
        about: "How dark the shadows get. Lower is darker. The game's own is 50.",
        // graphics.hdrBlackLevels: the darkest pixel went to about 0.21,
        // 0.34 and 1.1 nits at 0, 50 and 100, the 0.1th percentile to
        // 0.59, 0.75 and 1.37; the brighter pixels stayed.
        target: field(0x488, Kind::U32),
        choices: HDR_LEVELS,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "hdr_brightness",
        page: Page::Picture,
        label: "HDR: picture brightness",
        about: "Brightness of the whole picture in HDR. The game's own is 50.",
        // graphics.hdrIntensity: the median went to about 9, 55 and 91
        // nits at 0, 50 and 100; the brightest pixel stayed under the
        // peak brightness (about 1020 nits at 100 with a 1000 peak).
        target: field(0x474, Kind::U32),
        choices: HDR_LEVELS,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "hdr_paper_white",
        page: Page::Picture,
        label: "HDR: menus and HUD",
        about: "Brightness of the map, the menus and the panels in HDR, in nits.",
        target: Target::HdrPaperWhite,
        choices: HDR_PAPER_WHITES,
        when: When::Now,
        env: Some("WOOL_HDR_PAPER_WHITE"),
    },
    Setting {
        key: "frame_rate",
        page: Page::Picture,
        label: "Frame-rate cap",
        about: "The most frames a second. Auto: the refresh rate of the display the game is on, at most 120. Above 60 some movement may run fast.",
        // video.frameRateLimit: frame_settings_apply_display_q makes the
        // target interval and the game timer's least step from it at
        // every apply.
        target: Target::FrameRate { at: 0x660 },
        choices: &[
            c("auto", AUTO_RATE),
            c("20", 20.0),
            c("30", 30.0),
            c("40", 40.0),
            c("60", 60.0),
            c("80", 80.0),
            c("90", 90.0),
            c("120", 120.0),
            c("title", TITLE_RATE),
        ],
        when: When::Now,
        env: Some("WOOL_FRAME_RATE"),
    },
    Setting {
        key: "upscaler",
        page: Page::Picture,
        label: "Upscaler",
        about: "What upscales the picture: NVIDIA DLSS or AMD FSR (FSR 4 on the AMD cards that have it, else FSR 3.1), in place of the title's own, which renders at two thirds of the output size (off, shown as Game's own).",
        target: Target::Upscaler,
        choices: &[c("off", 0.0), c("dlss", 1.0), c("fsr", 2.0)],
        when: When::Reset,
        env: Some("WOOL_UPSCALER"),
    },
    Setting {
        key: "upscaler_mode",
        page: Page::Picture,
        label: "Upscaler mode",
        about: "Render size while DLSS or FSR upscales, each side as a part of the output's: native 1 (anti-aliasing alone), ultra quality 0.77, quality 0.667, balanced 0.58, performance 0.5, ultra performance 0.333, to the nearest multiple of 16 pixels.",
        target: Target::UpscalerScale,
        choices: &[
            c("native", 1.0),
            c("ultra quality", 0.77),
            c("quality", 2.0 / 3.0),
            c("balanced", 0.58),
            c("performance", 0.5),
            c("ultra performance", 1.0 / 3.0),
        ],
        when: When::Reset,
        env: Some("WOOL_UPSCALER_SCALE"),
    },
    Setting {
        key: "dlss_preset",
        page: Page::Picture,
        label: "DLSS preset",
        about: "NVIDIA's DLSS model: K, or the newer L and M, which NVIDIA made for Ultra performance (L) and Performance (M); L takes more of the card's time. The default is M on GeForce RTX 40 and 50 cards, K on others. Used only while DLSS upscales.",
        target: Target::DlssPreset,
        // The presets NVIDIA's notes give the bundled DLSS (310.9) for super
        // resolution: K (310.2), L and M (310.5).
        choices: &[c("K", 11.0), c("L", 12.0), c("M", 13.0)],
        when: When::Now,
        env: Some("WOOL_DLSS_PRESET"),
    },
    Setting {
        key: "upscaler_sharpening",
        page: Page::Picture,
        label: "Upscaler sharpening",
        about: "Sharpening of the upscaled picture: FSR's own under FSR, the kind chosen below under DLSS, none with the title's own upscaler; 0.2 by default. The title's own sharpening never runs with an upscaler.",
        target: Target::Sharpening,
        choices: &[
            c("off", 0.0),
            c("0.1", 0.1),
            c("0.2", 0.2),
            c("0.3", 0.3),
            c("0.4", 0.4),
            c("0.5", 0.5),
            c("0.6", 0.6),
            c("0.7", 0.7),
            c("0.8", 0.8),
            c("0.9", 0.9),
            c("1", 1.0),
        ],
        when: When::Now,
        env: Some("WOOL_SHARPENING"),
    },
    Setting {
        key: "upscaler_sharpener",
        page: Page::Picture,
        label: "Sharpening kind",
        about: "How DLSS's picture is sharpened. RCAS, the default, is the cleaner one; CAS brings out small detail more and can make noise more visible. The strength is the row above.",
        target: Target::Sharpener,
        choices: &[c("rcas", 0.0), c("cas", 1.0)],
        when: When::Now,
        env: Some("WOOL_SHARPENER"),
    },
    Setting {
        key: "ray_reconstruction",
        page: Page::Picture,
        label: "Ray Reconstruction",
        about: "Use DLSS to denoise ray-traced reflections and shadows. Requires nvngx_dlssd.dll. The title's spatial filters are configured at startup.",
        target: Target::RayReconstruction,
        choices: &[c("off", 0.0), c("on", 1.0)],
        when: When::Now,
        env: Some("WOOL_RR"),
    },
    Setting {
        key: "beer_rr",
        page: Page::Picture,
        label: "Max Ray Tracing",
        about: "Reflections from every ray, cleaned by NVIDIA's Ray Reconstruction: sharper on wet roads, water, glass and cars. Takes more of the card's time. Needs DLSS and an NVIDIA RTX card with 11 GB of memory or more.",
        target: Target::BeerRr,
        choices: SWITCH,
        when: When::Start("the title's code is patched for it once, before it runs"),
        env: Some("WOOL_RR_RAW_TITLE"),
    },
    Setting {
        key: "neural_rendering",
        page: Page::Picture,
        label: "Neural rendering",
        about: "NVIDIA's DLSS 5: the card redraws light and detail in the finished picture. A trial: it can look wrong, and it takes much of the card's time and memory. Needs a GeForce RTX 50, DLSS or FSR, and NVIDIA's file nvngx_dlssnr.dll in bin\\dlss, which does not come with wooL.",
        target: Target::NeuralRendering,
        choices: SWITCH,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "neural_rendering_scale",
        page: Page::Picture,
        label: "Neural rendering size",
        about: "The size it works at, as a part of the picture's. Smaller is lighter and less fine. The picture's own size stays.",
        target: Target::NeuralRenderingScale,
        choices: &[c("100%", 1.0), c("75%", 0.75), c("50%", 0.5), c("25%", 0.25)],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "hud_placement",
        page: Page::Picture,
        label: "Radar placement",
        about: "Where the radar sits on an ultrawide picture: centred with the rest of the HUD, or at the screen's edge. Only at 3440x1440 or 5120x1440.",
        target: Target::HudPlacement,
        choices: &[c("centered", 0.0), c("screen edges", 1.0)],
        when: When::Now,
        env: Some("WOOL_HUD_PLACEMENT"),
    },
    Setting {
        key: "hud_scale",
        page: Page::Picture,
        label: "Radar size",
        about: "The radar's size, anchored at the bottom left. Only at 3440x1440 or 5120x1440.",
        target: Target::HudScale,
        choices: &[c("50%", 0.5), c("75%", 0.75), c("100%", 1.0), c("125%", 1.25), c("150%", 1.5)],
        when: When::Now,
        env: Some("WOOL_HUD_SCALE"),
    },
    Setting {
        key: "exposure",
        page: Page::Picture,
        label: "Exposure (EV)",
        about: "Live brightness offset in EV for the finished picture (-2.0 to +2.0 EV). Works immediately without restarting.",
        target: Target::Exposure,
        choices: &[
            c("-2.0", -2.0),
            c("-1.5", -1.5),
            c("-1.0", -1.0),
            c("-0.75", -0.75),
            c("-0.5", -0.5),
            c("-0.25", -0.25),
            c("0.0", 0.0),
            c("+0.25", 0.25),
            c("+0.5", 0.5),
            c("+0.75", 0.75),
            c("+1.0", 1.0),
            c("+1.5", 1.5),
            c("+2.0", 2.0),
        ],
        when: When::Now,
        env: Some("WOOL_EXPOSURE"),
    },
    Setting {
        key: "frame_generation",
        page: Page::Picture,
        label: "Frame generation",
        about: "Pictures generated between the title's frames. DLSS makes 2x to 4x on GeForce RTX 40 and 50, FSR 2x on any card. Needs DLSS or FSR upscaling.",
        target: Target::FrameGeneration,
        choices: &[c("off", 0.0), c("2x", 1.0), c("3x", 2.0), c("4x", 3.0)],
        when: When::Now,
        env: Some("WOOL_FRAME_GENERATION"),
    },
    Setting {
        key: "frame_generator",
        page: Page::Picture,
        label: "Frame generator",
        about: "What generates the pictures between the title's frames: NVIDIA DLSS frame generation (GeForce RTX 40 and 50) or AMD FSR's (any card). Each works with each upscaler.",
        target: Target::FrameGenerator,
        choices: &[c("dlss", 1.0), c("fsr", 2.0)],
        when: When::Now,
        env: Some("WOOL_FRAME_GENERATOR"),
    },
    Setting {
        key: "reflex",
        page: Page::Picture,
        label: "NVIDIA Reflex",
        about: "The driver starts each frame's game tick as late as the card can take the frame, so what the pad does shows sooner. Boost also holds the card at its highest clock. NVIDIA cards.",
        target: Target::Reflex,
        choices: &[c("off", 0.0), c("on", 1.0), c("boost", 2.0)],
        when: When::Now,
        env: Some("WOOL_REFLEX"),
    },
    Setting {
        key: "frame_warp",
        page: Page::Picture,
        label: "Reflex 2 Frame Warp",
        about: "Experimental. Warps the 3D view to your aim. RTX, nvngx_latewarp.dll and an upscaler. Alone or with DLSS FG, not FSR/XeSS FG. Off by default.",
        target: Target::FrameWarp,
        choices: &[c("off", 0.0), c("on", 1.0)],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "frame_warp_reach",
        page: Page::Picture,
        label: "Frame Warp reach",
        about: "Degrees Frame Warp may turn a frame (less in 3rd person, vehicles, low FPS). Above 1.9 leaves NGX's cleanest kernel: more edge smear.",
        target: Target::FrameWarpReach,
        choices: &[c("1.0", 1.0), c("1.5", 1.5), c("1.9", 1.9), c("2.5", 2.5), c("3.0", 3.0), c("4.0", 4.0)],
        when: When::Now,
        env: Some("WOOL_FRAME_WARP_MAX_DEG"),
    },
    Setting {
        key: "texture_detail",
        page: Page::Picture,
        label: "Texture detail",
        about: "Streamed textures one or two levels coarser than the title asks for, at every distance: each level down takes about three quarters off the nearest textures' memory on the card. For a card whose memory fills (the VRAM row of the panel, F2).",
        target: Target::TextureDetail,
        choices: &[c("full", 0.0), c("1 level down", 1.0), c("2 levels down", 2.0)],
        when: When::Now,
        env: Some("WOOL_TEXTURE_DETAIL"),
    },
    Setting {
        key: "nvapi_cvv",
        page: Page::Picture,
        label: "NVAPI CPU-Visible VRAM (CVV)",
        about: "Opt-in NVIDIA NVAPI CPU-visible VRAM for NVIDIA GPUs with Resizable BAR / expanded BAR1 (> 256 MiB) when D3D12 GPU_UPLOAD is unavailable (e.g. RTX 20 Turing or Windows 10 / pre-24H2 RTX 30/40/50). Off by default; takes effect on next start.",
        target: Target::NvapiCvv,
        choices: &[c("off", 0.0), c("on", 1.0)],
        when: When::Start("host GPU upload buffers are chosen once at device startup"),
        env: Some("WOOL_CVV"),
    },
    Setting {
        key: "first_person",
        page: Page::Picture,
        label: "First-person view",
        about: "The view from the character's eyes, on foot and driving (the title has it, no control of its reaches it). F1, F3 or a short click of the right stick switch it too. Game build 1.0.2.1 only.",
        target: Target::FirstPerson,
        choices: SWITCH,
        when: When::Now,
        env: Some("WOOL_FIRST_PERSON"),
    },
    Setting {
        key: "first_person_fov",
        page: Page::Picture,
        label: "First-person view width",
        about: "How wide you see in first person, in degrees across a 16:9 picture. Zooming still works.",
        target: Target::FirstPersonFov,
        choices: numbers![
            70, 71, 72, 73, 74, 75, 76, 77, 78, 79,
            80, 81, 82, 83, 84, 85, 86, 87, 88, 89,
            90, 91, 92, 93, 94, 95, 96, 97, 98, 99,
            100, 101, 102, 103, 104, 105, 106, 107, 108, 109,
            110, 111, 112, 113, 114, 115, 116, 117, 118, 119, 120,
        ],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "draw_scale",
        page: Page::Picture,
        label: "Draw distance",
        about: "How far away objects and grass keep their detail. Lower helps the processor, higher takes more of it and of the card's memory.",
        target: Target::DrawScale,
        choices: DRAW_SCALE,
        when: When::Now,
        env: Some("WOOL_DRAW_SCALE"),
    },
    Setting {
        key: "crowd_density",
        page: Page::Picture,
        label: "People in the street",
        about: "How many people walk around. Lower helps the processor.",
        target: Target::CrowdDensity,
        choices: DENSITY_SCALE,
        when: When::Now,
        env: Some("WOOL_CROWD_DENSITY"),
    },
    Setting {
        key: "traffic_density",
        page: Page::Picture,
        label: "Cars in the street",
        about: "How many cars drive and park around. Lower helps the processor.",
        target: Target::TrafficDensity,
        choices: DENSITY_SCALE,
        when: When::Now,
        env: Some("WOOL_TRAFFIC_DENSITY"),
    },
    Setting {
        key: "varied_weather",
        page: Page::Picture,
        label: "Varied weather",
        about: "Rain, fog and storms come more often, in place of the title's own weather schedule. Calm changes the weather every 5 to 15 minutes, fast lets each weather stand for 10 to 20 seconds. Missions keep the weather the game gives them.",
        target: Target::VariedWeather,
        choices: &[OFF, c("calm", 1.0), c("fast", 2.0)],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "rain_fix",
        page: Page::Picture,
        label: "Rain Fix override (F10)",
        about: "Default follows the launcher. On or Off overrides it immediately. Missions and cutscenes keep their own rain.",
        target: Target::RainFix,
        choices: SWITCH,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "perf_alerts",
        page: Page::Picture,
        label: "Alerts while playing",
        about: "A small card when memory or shaders hold the game back. F11 hides it for the session.",
        target: Target::PerfAlerts,
        choices: SWITCH,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "depth_of_field",
        page: Page::Picture,
        label: "Depth of field",
        about: "Experimental. Off: no depth-of-field blur, everything stays in focus.",
        target: Target::ScreenEffect(ScreenEffect::DepthOfField),
        choices: SWITCH,
        when: When::Start("the title's shaders are translated with it once, at start"),
        env: Some("WOOL_DEPTH_OF_FIELD"),
    },
    Setting {
        key: "vignette",
        page: Page::Picture,
        label: "Vignette",
        about: "Experimental. Off: the corners of the picture are not darkened (the final pass runs a little slower).",
        target: Target::ScreenEffect(ScreenEffect::Vignette),
        choices: SWITCH,
        when: When::Start("the title's shaders are translated with it once, at start"),
        env: Some("WOOL_VIGNETTE"),
    },
    Setting {
        key: "aim_vignette",
        page: Page::Picture,
        label: "Dark edges when aiming",
        about: "The extra dark edge of the picture when you aim or go fast.",
        target: Target::ScreenEffect(ScreenEffect::AimVignette),
        choices: SWITCH,
        when: When::Start("the title's code is patched for it once, before it runs"),
        env: Some("WOOL_AIM_VIGNETTE"),
    },
    Setting {
        key: "dark_edges",
        page: Page::Picture,
        label: "Dark screen edges",
        about: "Experimental, partial: if square blocks show, turn it back on. Off: the top, bottom and sides are not darkened.",
        target: Target::ScreenEffect(ScreenEffect::DarkEdges),
        choices: SWITCH,
        when: When::Start("the title's shaders are translated with it once, at start"),
        env: Some("WOOL_DARK_EDGES"),
    },
    Setting {
        key: "heat_haze",
        page: Page::Picture,
        label: "Heat haze",
        about: "Experimental. Off: skips heat shimmer distortion while keeping sky and atmosphere intact.",
        target: Target::ScreenEffect(ScreenEffect::HeatHaze),
        choices: SWITCH,
        when: When::Start("the title's shaders are translated with it once, at start"),
        env: Some("WOOL_HEAT_HAZE"),
    },
    Setting {
        key: "scaling_mode",
        page: Page::Picture,
        label: "Render scale (title's)",
        about: "The title's own render size as a part of the output size; while DLSS or FSR upscales its size is used instead.",
        // advancedGraphics.scalingMode: frame_render_ratio_by_mode_q.
        target: field(0x594, Kind::I32),
        choices: &[
            c("1/1", 0.0),
            c("1/2", 1.0),
            c("2/3", 2.0),
            c("3/4", 3.0),
            c("4/5", 4.0),
            c("5/6", 5.0),
            c("7/8", 6.0),
            c("9/10", 7.0),
            c("11/12", 8.0),
            c("14/15", 9.0),
            c("29/30", 10.0),
        ],
        when: When::Reset,
        env: None,
    },
    Setting {
        key: "taa",
        page: Page::Picture,
        label: "Temporal anti-aliasing",
        about: "The title's temporal anti-aliasing: 0 turns it off, above 0 on. Under DLSS and FSR the title already runs its FidelityFX path instead of its own TAA2 pass, so leave it at default (the title's own value).",
        // graphics.taa: frame_settings_apply_sharpen_taa_fsr (> 0, == 1).
        target: field(0x4CC, Kind::I32),
        choices: &[c("0", 0.0), c("1", 1.0), c("2", 2.0)],
        when: When::Reset,
        env: None,
    },
    Setting {
        key: "motion_blur",
        page: Page::Picture,
        label: "Motion blur",
        about: "The title's motion blur.",
        // advancedGraphics.motionBlur: frame_settings_apply_motion_blur.
        target: field(0x56C, Kind::Bool),
        choices: SWITCH,
        when: When::Reset,
        env: None,
    },
    Setting {
        key: "motion_blur_limit",
        page: Page::Picture,
        label: "Motion blur limit",
        about: "Longest blur, the limit of the motion blur's length (the title's default is 16).",
        // advancedGraphics.motionBlurLimit: read every frame by
        // frame_settings_apply_motion_blur.
        target: field(0x570, Kind::F32),
        choices: &[c("4", 4.0), c("8", 8.0), c("12", 12.0), c("16", 16.0), c("24", 24.0), c("32", 32.0)],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "motion_blur_scale",
        page: Page::Picture,
        label: "Motion blur scale",
        about: "Strength of the motion blur, a factor on its length (the title's default is 1).",
        target: field(0x574, Kind::F32),
        choices: &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0)],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "gamma",
        page: Page::Picture,
        label: "Gamma",
        about: "The picture's gamma, 2.4 at the title's default of 15 (gamma x 0.0533 + 1.6).",
        // graphics.gamma: frame_render_settings_init_q at the renderer's
        // start, and frame_settings_listener_gamma_q, a listener of the
        // settings manager's, at every apply that changes it.
        target: field(0x490, Kind::U32),
        choices: &[
            c("0", 0.0), c("1", 1.0), c("2", 2.0), c("3", 3.0), c("4", 4.0), c("5", 5.0), c("6", 6.0), c("7", 7.0),
            c("8", 8.0), c("9", 9.0), c("10", 10.0), c("11", 11.0), c("12", 12.0), c("13", 13.0), c("14", 14.0),
            c("15", 15.0), c("16", 16.0), c("17", 17.0), c("18", 18.0), c("19", 19.0), c("20", 20.0), c("21", 21.0),
            c("22", 22.0), c("23", 23.0), c("24", 24.0), c("25", 25.0), c("26", 26.0), c("27", 27.0), c("28", 28.0),
            c("29", 29.0), c("30", 30.0),
        ],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "sync_interval",
        page: Page::Picture,
        label: "Sync interval",
        about: "Display refreshes a frame; it sets the frame rate only while the frame-rate cap is 0.",
        // video.vSync: frame_settings_target_fps.
        target: field(0x664, Kind::U32),
        choices: &[c("1", 1.0), c("2", 2.0), c("3", 3.0), c("4", 4.0)],
        when: When::Reset,
        env: None,
    },
    // ai.timeslicing: the title's listener of its settings makes the limits of
    // its update schedule from it at every apply (0x402A750), and the restart
    // list does not have it. Ultra has high's limits.
    untested("ai_timeslicing", "Crowd AI updates", "Medium and low ease the processor in crowds when the frame rate is under 60 (no effect with the Series S console): people and traffic are updated less often, and may react a little later. High, the game's own on Series X and PS5 Pro, does so only under 30.", 0x694, Kind::I32, &[LOW, MEDIUM, HIGH], When::Now),
    untested("desired_fps", "Desired frame rate", "A frame rate the title keeps beside the cap; no reader of it was found.", 0x49c, Kind::U32, &[c("30", 30.0), c("40", 40.0), c("60", 60.0)], When::Now),
    untested("ambient_lighting_quality", "Ambient light quality", "How finely the soft light in the shade is worked out. Higher takes more of the card's time.", 0x494, Kind::I32, QUALITY, When::Reset),
    untested("directional_shadow_quality", "Sun shadow quality", "The sun's shadow map: 1536, 2048 or 4096 a side. Default: 1536 (PS5 Pro), 2048 (Series X), 1280 (S).", 0x4a0, Kind::I32, &[LOW, HIGH, ULTRA], When::Reset),
    untested("global_illumination_quality", "Global illumination quality", "Quality of the global illumination. Takes effect when the game starts.", 0x4a8, Kind::I32, &[LOW, MEDIUM, HIGH], When::Start(UNSAFE_IN_PLAY)),
    untested("graphics_quality_preset", "Graphics quality preset", "The title's graphics preset number; no reader of it was found.", 0x4ac, Kind::F32, &[c("0", 0.0), c("1", 1.0), c("2", 2.0), c("3", 3.0)], When::Now),
    untested("hair_quality", "Hair quality", "How much hair detail is drawn at once. Higher takes more of the card's time and memory.", 0x4b0, Kind::I32, QUALITY, When::Reset),
    untested("lighting_quality", "Lighting quality", "Quality of the lighting.", 0x4b4, Kind::I32, &[LOW, MEDIUM], When::Now),
    untested("local_shadow_quality", "Local shadow quality", "Lamps' shadow maps, 384 to 1024 a side. Higher costs the card more. Default: low (PS5 Pro, S), high (Series X).", 0x4b8, Kind::I32, QUALITY, When::Reset),
    untested("mirror_quality", "Mirror quality", "Quality of mirror reflections.", 0x4bc, Kind::I32, QUALITY, When::Reset),
    untested("particle_quality", "Particle quality", "Quality of particles.", 0x4c0, Kind::I32, QUALITY, When::Now),
    untested("reflection_quality", "Reflection quality", "The size of the reflections' map: 128 or 256 a side. Takes effect when the game starts.", 0x4c4, Kind::I32, &[LOW, MEDIUM], When::Start(UNSAFE_IN_PLAY)),
    untested("subsurface_scatter_quality", "Subsurface scattering", "Light inside skin and the like: at half the render size (medium) or all of it (high).", 0x4c8, Kind::I32, &[MEDIUM, HIGH], When::Reset),
    untested("tessellation", "Tessellation", "Tessellation level.", 0x4d0, Kind::I32, QUALITY, When::Now),
    untested("texture_quality", "Texture quality", "Texture quality; no reader of it was found.", 0x4d4, Kind::I32, QUALITY, When::Now),
    untested("volumetrics_quality", "Volumetrics quality", "Quality of volumetric effects (fog, light shafts).", 0x4d8, Kind::I32, QUALITY, When::Now),
    untested("water_quality", "Water quality", "Quality of water.", 0x4dc, Kind::I32, QUALITY, When::Now),
    untested("async_compute_enabled", "Asynchronous compute", "Lets the title run work on its asynchronous compute queue.", 0x4f0, Kind::Bool, SWITCH, When::Now),
    untested("alpha_transmission", "Light through thin surfaces", "Quality of light through thin surfaces (leaves, cloth).", 0x4f4, Kind::I32, &[LOW, MEDIUM, HIGH], When::Now),
    untested("bvh_quality", "Ray-tracing structure quality", "Quality of the ray-tracing structures.", 0x4f8, Kind::I32, QUALITY, When::Now),
    untested("damage_models_enabled", "Damage models", "Damage models of vehicles and objects.", 0x4fc, Kind::Bool, SWITCH, When::Now),
    untested("decal_quality", "Decal quality", "Quality of decals.", 0x500, Kind::I32, QUALITY, When::Now),
    untested("decoration_resolution_shift", "Decoration texture shift", "Resolution of decoration textures, as a power-of-two shift down.", 0x504, Kind::I32, &[c("0", 0.0), c("1", 1.0), c("2", 2.0), c("3", 3.0)], When::Reset),
    untested("deepsurface_quality", "Deep surface quality", "Quality of deep surfaces (snow, mud, sand that deforms).", 0x508, Kind::I32, QUALITY, When::Reset),
    untested("directional_screen_space_shadow_quality", "Sun screen-space shadows", "Quality of the sun's screen-space shadows.", 0x50c, Kind::F32, &[c("0", 0.0)], When::Now),
    untested("fur_display_quality", "Fur display quality", "Quality of fur.", 0x514, Kind::I32, QUALITY, When::Now),
    untested("grass_lod", "Grass detail distance", "Distance scale of grass detail.", 0x518, Kind::F32, &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("4", 4.0)], When::Now),
    untested("hair_gpu_memory_budget", "Hair memory budget", "Memory budget of hair on the card.", 0x51c, Kind::I32, QUALITY, When::Now),
    untested("hair_simulation_quality", "Hair simulation quality", "Quality of the hair simulation.", 0x520, Kind::I32, QUALITY, When::Now),
    untested("lod_scale", "Object detail distance", "Distance scale of object detail.", 0x524, Kind::F32, &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("4", 4.0)], When::Now),
    untested("tex_lod_scale_global", "Texture distance, all", "Texture detail distance scale, all textures.", 0x528, Kind::F32, &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("4", 4.0)], When::Now),
    untested("tex_lod_scale_mat_high", "Texture distance, high mat.", "Texture detail distance scale, high-detail materials.", 0x52c, Kind::F32, &[c("0.0625", 0.0625), c("0.125", 0.125), c("0.1875", 0.1875), c("0.25", 0.25), c("0.375", 0.375), c("0.5", 0.5), c("1", 1.0)], When::Now),
    untested("tex_lod_scale_mat_med", "Texture distance, medium mat.", "Texture detail distance scale, medium-detail materials.", 0x530, Kind::F32, &[c("0.125", 0.125), c("0.25", 0.25), c("0.375", 0.375), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("2", 2.0)], When::Now),
    untested("tex_lod_scale_mat_low", "Texture distance, low mat.", "Texture detail distance scale, low-detail materials.", 0x534, Kind::F32, &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("4", 4.0)], When::Now),
    untested("tex_lod_scale_buildings", "Texture distance, buildings", "Texture detail distance scale, buildings.", 0x538, Kind::F32, &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("4", 4.0)], When::Now),
    untested("tex_lod_scale_objects", "Texture distance, objects", "Texture detail distance scale, objects.", 0x53c, Kind::F32, &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("4", 4.0)], When::Now),
    untested("tex_lod_scale_hd", "Texture distance, HD models", "Texture detail distance scale, high-detail models.", 0x540, Kind::F32, &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("4", 4.0)], When::Now),
    untested("tex_lod_scale_orphan_hd", "Texture distance, lone HD", "Texture detail distance scale, high-detail models without a parent.", 0x544, Kind::F32, &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("4", 4.0)], When::Now),
    untested("tex_lod_scale_lod", "Texture distance, distant", "Texture detail distance scale, distant models.", 0x548, Kind::F32, &[c("0.5", 0.5), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("3", 3.0), c("4", 4.0), c("8", 8.0)], When::Now),
    untested("tex_lod_scale_slod1", "Texture distance, far 1", "Texture detail distance scale, far models, level 1.", 0x54c, Kind::F32, &[c("1", 1.0), c("2", 2.0), c("3", 3.0), c("4", 4.0), c("6", 6.0), c("8", 8.0), c("16", 16.0)], When::Now),
    untested("tex_lod_scale_slod2", "Texture distance, far 2", "Texture detail distance scale, far models, level 2.", 0x550, Kind::F32, &[c("2", 2.0), c("4", 4.0), c("6", 6.0), c("8", 8.0), c("12", 12.0), c("16", 16.0), c("32", 32.0)], When::Now),
    untested("tex_lod_scale_slod3", "Texture distance, far 3", "Texture detail distance scale, far models, level 3.", 0x554, Kind::F32, &[c("4", 4.0), c("8", 8.0), c("12", 12.0), c("16", 16.0), c("24", 24.0), c("32", 32.0), c("64", 64.0)], When::Now),
    untested("tex_lod_scale_slod4", "Texture distance, far 4", "Texture detail distance scale, far models, level 4.", 0x558, Kind::F32, &[c("8", 8.0), c("16", 16.0), c("24", 24.0), c("32", 32.0), c("48", 48.0), c("64", 64.0), c("128", 128.0)], When::Now),
    untested("small_cull_threshold", "Small object cull size", "Size under which small objects are not drawn.", 0x55c, Kind::F32, &[c("0", 0.0), c("0.5", 0.5), c("1", 1.0), c("2", 2.0), c("4", 4.0)], When::Now),
    untested("max_tex_upgrades_per_frame", "Texture upgrades a frame", "Texture detail upgrades the streamer makes a frame at most.", 0x560, Kind::I32, &[c("1", 1.0), c("2", 2.0), c("5", 5.0), c("10", 10.0), c("20", 20.0), c("40", 40.0)], When::Now),
    untested("texture_streaming_quality", "Texture streaming quality", "Quality of texture streaming.", 0x564, Kind::I32, QUALITY, When::Now),
    untested("lens_flares_screen_res_div_exponent", "Lens flare resolution shift", "Resolution of lens flares, as a power-of-two division of the screen.", 0x568, Kind::I32, &[c("0", 0.0), c("1", 1.0), c("2", 2.0), c("3", 3.0), c("4", 4.0)], When::Now),
    untested("ped_max_texture_quality", "People texture limit", "Highest texture quality of people.", 0x57c, Kind::I32, QUALITY, When::Now),
    untested("ped_prop_max_texture_quality", "People props texture limit", "Highest texture quality of people's props.", 0x580, Kind::I32, QUALITY, When::Now),
    untested("pom_quality", "Parallax occlusion quality", "Quality of parallax occlusion mapping.", 0x584, Kind::I32, QUALITY, When::Now),
    untested("rt_directional_shadows", "Ray-traced sun shadows", "The sun's shadows by ray tracing: low off, high on. Default: on with PS5 Pro, off with Series X/S. Takes effect when the game starts.", 0x588, Kind::I32, &[LOW, HIGH], When::Start(SHADOWS_ONCE)),
    untested("rt_local_shadows", "Ray-traced local shadows", "Lamps' shadows by ray tracing: low off, high on. Default: on with PS5 Pro, off with Series X/S. Takes effect when the game starts.", 0x58c, Kind::I32, &[LOW, HIGH], When::Start(SHADOWS_ONCE)),
    untested("rt_lod_light_shadows", "Ray-traced distant lights", "Ray-traced shadows of distant lights.", 0x590, Kind::Bool, SWITCH, When::Now),
    untested("rt_dynamic_shadows", "Ray-traced moving shadows", "Ray-traced shadows of moving objects.", 0x591, Kind::Bool, SWITCH, When::Now),
    untested("shadow_alpha_shadow_quality", "See-through shadow quality", "Quality of shadows of see-through surfaces.", 0x59c, Kind::I32, &[LOW, MEDIUM, HIGH], When::Now),
    untested("shadow_alpha_tinted_shadows", "Tinted see-through shadows", "Tinted shadows of see-through surfaces.", 0x5a0, Kind::Bool, SWITCH, When::Now),
    untested("shadow_grass_shadows", "Grass shadows", "Quality of grass shadows.", 0x5a4, Kind::I32, &[LOW, MEDIUM], When::Now),
    untested("shadow_long_shadows", "Long shadows", "Long shadows.", 0x5a8, Kind::Bool, SWITCH, When::Now),
    untested("shadow_particle_shadows", "Particle shadows", "Shadows of particles.", 0x5a9, Kind::Bool, SWITCH, When::Now),
    untested("shadow_soft_shadows", "Soft shadows", "Soft shadows.", 0x5ac, Kind::I32, QUALITY, When::Reset),
    untested("sharpen_intensity", "Sharpening strength (adv.)", "A second sharpening strength, of the advanced part; no reader of it was found.", 0x5b4, Kind::F32, &[c("0", 0.0), c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.25", 1.25), c("1.5", 1.5), c("2", 2.0)], When::Now),
    untested("ssro_sample_count", "Screen-space samples", "Samples of the screen-space reflection and occlusion.", 0x5b8, Kind::I32, &[c("1", 1.0), c("2", 2.0), c("4", 4.0), c("8", 8.0)], When::Now),
    // Ultra takes high's row of the title's table.
    untested("terrain_quality", "Ground quality", "How finely the ground's surface is drawn. Higher takes more of the card's time.", 0x5bc, Kind::I32, &[LOW, MEDIUM, HIGH], When::Reset),
    untested("transfer_queues_enabled", "Transfer queues", "Lets the title use its transfer queues.", 0x5c4, Kind::Bool, SWITCH, When::Now),
    untested("tree_quality", "Tree quality", "Quality of trees. High and ultra take effect when the game starts.", 0x5c8, Kind::I32, QUALITY, When::Now),
    untested("tree_tessellation_enabled", "Tree tessellation", "Tessellation of trees.", 0x5cc, Kind::Bool, &[OFF], When::Now),
    untested("imposter_quality", "Imposter quality", "Quality of imposters (flat stand-ins for distant objects). High and ultra take effect when the game starts.", 0x5d0, Kind::I32, &[MEDIUM, HIGH, ULTRA], When::Now),
    untested("vehicle_lod_bias", "Vehicle detail bias", "Detail bias of vehicles.", 0x5d4, Kind::F32, &[c("-1", -1.0), c("-0.5", -0.5), c("0", 0.0), c("0.5", 0.5), c("1", 1.0)], When::Now),
    untested("vehicle_max_texture_quality", "Vehicle texture limit", "Highest texture quality of vehicles.", 0x5d8, Kind::I32, QUALITY, When::Now),
    untested("vehicle_hd_count", "High-detail vehicles", "Vehicles in high detail at once.", 0x5dc, Kind::I32, &[c("0", 0.0), c("1", 1.0), c("2", 2.0), c("3", 3.0), c("4", 4.0), c("6", 6.0), c("8", 8.0)], When::Now),
    untested("volumetrics_raymarch_quality", "Fog: detail", "How fine the steps through fog and light shafts are. Higher takes more of the card's time.", 0x5e4, Kind::I32, QUALITY, When::Reset),
    untested("volumetrics_lighting_quality", "Fog: light", "Quality of the light in fog and light shafts. Higher takes more of the card's time.", 0x5e0, Kind::I32, QUALITY, When::Reset),
    untested("volumetrics_raymarch_resolution_unclamped", "Fog: full resolution", "Fog and light shafts without the title's limit on their resolution, with the game's own upscaler only. Takes more of the card's time.", 0x5e8, Kind::Bool, SWITCH, When::Reset),
    // The title copies the water's values to a block of its own when it makes
    // its water (0x5B83070); of that copy the simulation, wave and
    // tessellation levels are read on. No reader of the copy's light and
    // reflection size was found, nor of the reflections' switch.
    untested("water_simulation_quality", "Water: movement", "The grid the water's movement is worked out on: 128, 256, 512 or 1024 a side. Higher takes more of the card's time.", 0x604, Kind::I32, QUALITY, When::Reset),
    untested("water_surface_wave_sim_quality", "Water: waves", "The size of the waves' maps: 256, 512, 1024 or 2048 a side. Higher takes more of the card's time and memory.", 0x608, Kind::I32, QUALITY, When::Start(WATER_ONCE)),
    untested("water_tessellation_quality", "Water: surface detail", "How finely the water's surface is divided, for the shape of its waves. Higher takes more of the card's time.", 0x60c, Kind::I32, QUALITY, When::Start(WATER_ONCE)),
    untested("water_lighting_quality", "Water: light", "Quality of the light on water. No use of it was found in the game's code: it may change nothing.", 0x5ec, Kind::I32, &[LOW, HIGH], When::Reset),
    untested("water_reflection_res_x", "Water: reflection width", "Width of the water's reflection. No use of it was found in the game's code: it may change nothing.", 0x5f0, Kind::I32, &[c("256", 256.0), c("512", 512.0), c("1024", 1024.0), c("2048", 2048.0)], When::Now),
    untested("water_reflection_res_y", "Water: reflection height", "Height of the water's reflection. No use of it was found in the game's code: it may change nothing.", 0x5f4, Kind::I32, &[c("128", 128.0), c("256", 256.0), c("512", 512.0), c("1024", 1024.0)], When::Now),
    untested("water_reflection_ssr", "Water: screen reflections", "Reflections on water of what is on the screen. No use of it was found in the game's code: it may change nothing.", 0x5f8, Kind::Bool, SWITCH, When::Now),
    untested("weapon_max_texture_quality", "Weapon texture limit", "Highest texture quality of weapons.", 0x610, Kind::I32, QUALITY, When::Now),
    untested("world_height_shadow_quality", "Height-map shadow quality", "Quality of the world height-map shadows.", 0x614, Kind::F32, &[c("0", 0.0), c("1", 1.0), c("2", 2.0), c("3", 3.0)], When::Now),
    untested("map_msaa", "Map multisampling", "Multisampling of the map.", 0x618, Kind::Bool, SWITCH, When::Now),
    untested("vrs_enabled", "Variable-rate shading", "Variable-rate shading.", 0x619, Kind::Bool, &[OFF], When::Now),
    untested("timecycle_quality", "Time-of-day quality", "Quality of the time-of-day effects.", 0x61c, Kind::I32, QUALITY, When::Now),
    untested("manual_mip_bias", "Texture level bias", "Texture level bias added by hand (below 0 sharper, above 0 blurrier). With DLSS or FSR the default is 0 on every console: the Series S's own -1.5 is made for the game's own upscaler.", 0x620, Kind::F32, &[c("-2", -2.0), c("-1", -1.0), c("-0.5", -0.5), c("0", 0.0), c("0.5", 0.5), c("1", 1.0)], When::Now),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn setting(key: &str) -> &'static Setting {
        SETTINGS.iter().find(|s| s.key == key).unwrap_or_else(|| panic!("no setting {key}"))
    }

    fn texts(key: &str) -> Vec<&'static str> {
        setting(key).choices.iter().map(|c| c.text).collect()
    }

    #[test]
    fn keys_and_fields_are_each_there_once() {
        for (i, a) in SETTINGS.iter().enumerate() {
            for b in &SETTINGS[i + 1..] {
                assert_ne!(a.key, b.key);
                if let (Target::Field { at: x, .. }, Target::Field { at: y, .. }) = (a.target, b.target) {
                    assert_ne!(x, y, "{} and {}", a.key, b.key);
                }
            }
            if let Target::Field { at, .. } = a.target {
                assert!(at + 4 <= BLOCK_SIZE, "{}", a.key);
            }
        }
        for key in HIDDEN.iter().chain(LATER) {
            setting(key);
        }
        assert!(HIDDEN.iter().all(|key| !LATER.contains(key)));
    }

    /// A value earlier versions wrote and this engine does not have: not
    /// offered, and what takes its place is, or it is the default.
    #[test]
    fn a_value_gone_has_another_in_its_place() {
        for g in GONE {
            let s = setting(g.key);
            assert!(!s.choices.iter().any(|c| c.text == g.was), "{} {}", g.key, g.was);
            let (found, at) = s.gone(&g.was.to_uppercase()).expect("found by its text");
            assert_eq!((found, at.map(|i| s.choices[i].text)), (g, g.now));
        }
        assert_eq!(setting("upscaler").gone("dlss"), None);
    }

    #[test]
    fn the_sizes_offered_are_the_titles_and_those_the_patches_cover() {
        let def = setting("resolution");
        for (w, h) in TITLE_SIZES {
            assert!(def.choices.iter().any(|c| c.value == size(w, h)) && title_lists(w, h), "{w}x{h}");
        }
        for c in def.choices {
            let (w, h) = size_of(c.value);
            assert_eq!(c.text, format!("{w}x{h}"));
            assert_eq!(output_choice(&c.text.to_uppercase()), Some((w, h)));
            if !title_lists(w, h) {
                assert!(w * 10 == h * 16 || h == 1440, "{w}x{h}");
            }
        }
        for (output, plane) in [
            ((2560, 1600), (3840, 2400)),
            ((1920, 1200), (3840, 2400)),
            ((3840, 2400), (3878, 2424)),
            ((5120, 2160), (5171, 2182)),
            ((1920, 1080), (3840, 2160)),
            ((3440, 1440), (5160, 2160)),
        ] {
            assert_eq!(ui_plane(output.0, output.1), plane, "{output:?}");
        }
        assert_eq!(output_choice("3441x1440"), None);
        assert_eq!(size_named(" 3440X1440 "), Some((3440, 1440)));
        for bad in ["", "3440", "x1440", "3440x", "0x0", "ax1", "1x2x3"] {
            assert_eq!(size_named(bad), None, "{bad}");
        }
    }

    /// What waits for a later version is in the table (its key and values are
    /// known) and in no menu; each variable sets one option alone.
    #[test]
    fn what_comes_later_is_known_and_not_shown() {
        for (n, s) in SETTINGS.iter().enumerate() {
            assert_eq!(s.shown(), !HIDDEN.contains(&s.key) && !LATER.contains(&s.key));
            if let Some(env) = s.env {
                assert!(SETTINGS[n + 1..].iter().all(|o| o.env != Some(env)), "{env}");
            }
        }
        for key in ["beer_rr", "ray_reconstruction"] {
            assert_eq!(setting(key).target.layer_default(), Some("off"), "{key}");
        }
        // One option turns both on.
        assert!(setting("ray_reconstruction").later() && setting("beer_rr").shown());
        assert!(matches!(setting("beer_rr").when, When::Start(_)));
    }

    #[test]
    fn the_hdr_and_screen_effect_options_take_what_the_title_does() {
        for (key, at, first, last) in [
            ("hdr_peak_brightness", Some(0x484), 400.0, 4000.0),
            ("hdr_black_level", Some(0x488), 0.0, 100.0),
            ("hdr_brightness", Some(0x474), 0.0, 100.0),
            ("hdr_paper_white", None, 80.0, 500.0),
        ] {
            let s = setting(key);
            assert_eq!(s.when, When::Now, "{key}");
            assert_eq!(s.target, at.map_or(Target::HdrPaperWhite, |at| field(at, Kind::U32)), "{key}");
            assert_eq!((s.choices[0].value, s.choices[s.choices.len() - 1].value), (first, last), "{key}");
            assert!(s.choices.windows(2).all(|w| w[0].value < w[1].value), "{key}");
        }
        for key in ["depth_of_field", "vignette", "aim_vignette", "dark_edges", "heat_haze"] {
            let s = setting(key);
            assert!(matches!(s.target, Target::ScreenEffect(_)) && matches!(s.when, When::Start(_)), "{key}");
            assert_eq!((s.choices, s.target.layer_default()), (SWITCH, Some("on")), "{key}");
        }
    }

    /// A level not offered any more: not among the choices, and what takes
    /// its place is.
    #[test]
    fn a_retired_level_has_a_choice_in_its_place() {
        for (i, r) in RETIRED.iter().enumerate() {
            let s = setting(r.key);
            assert!(!s.choices.iter().any(|c| c.text == r.was.text || c.value == r.was.value), "{} {}", r.key, r.was.text);
            let (found, at) = s.retired(r.was.text).expect("found by its text");
            assert_eq!((found, s.choices[at].text), (r, r.now));
            assert_eq!(s.retired(&r.was.value.to_string()).map(|x| x.0), Some(r));
            assert_eq!(s.retired_level(r.was.value), Some(r));
            assert!(!RETIRED[i + 1..].iter().any(|x| (x.key, x.was.text) == (r.key, r.was.text)));
        }
        assert_eq!(setting("reflection_quality").retired("low"), None);
        assert_eq!(setting("mirror_quality").retired("ultra"), None);
    }

    /// Every level of the title's four is offered or has another in its
    /// place, but for the two options new with three.
    #[test]
    fn no_level_a_file_could_name_is_lost() {
        for s in SETTINGS.iter().filter(|s| s.choices.iter().all(|c| QUALITY.contains(c))) {
            let new = ["ai_timeslicing", "terrain_quality"].contains(&s.key);
            for q in QUALITY {
                let kept = s.choices.contains(q) || s.retired(q.text).is_some();
                assert!(kept || (new && *q == ULTRA), "{} {}", s.key, q.text);
            }
        }
    }

    #[test]
    fn the_corrected_levels() {
        assert_eq!(texts("shadow_alpha_shadow_quality"), ["low", "medium", "high"]);
        assert_eq!(texts("directional_shadow_quality"), ["low", "high", "ultra"]);
        assert_eq!(texts("reflection_quality"), ["low", "medium"]);
        assert_eq!(texts("subsurface_scatter_quality"), ["medium", "high"]);
        assert_eq!(texts("ai_timeslicing"), ["low", "medium", "high"]);
    }
}
