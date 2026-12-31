//! The layer's settings for the title (`wool_game::settings`): the
//! settings file beside the saves, the values it gives put into the
//! title's settings blocks at the title's own points, and the menu over
//! the game that changes them (F1, [`input`]).
//!
//! How a value reaches the title: at the entry of every
//! `frame_settings_mgr_apply` ([`applying`]), the block the title is about
//! to make current gets every value of ours, so the boot apply has them
//! before anything reads them. What this run puts in is fixed at the start
//! for an option that takes effect at the next start. An option that takes
//! effect while the title runs is changed the way the title's menu pages
//! change a setting: at the entry of the condition of the settings
//! manager's update ([`asking`]), which the title asks every frame, a copy
//! of the current block with the new value goes to the manager's set. The set keeps it as
//! pending, which the update then commits through the apply, or, for a
//! field of the title's restart list, as restart-pending with a frame
//! reset asked for, which the render thread commits at its next frame
//! boundary before it makes the renderer's resources again
//! (`wool_game::settings::When::Reset`).
//!
//! The same way, once the world draws, the HDR black level is given one
//! step off for a frame and then back, so the title's HDR picture takes its
//! HDR settings at a start where it would not (`hdr_step`).

mod addons;
mod drawings;
mod extra;
mod file;
mod keys;
pub mod layer;
mod leave;
mod look;
mod menu;
mod picture_files;
mod picture_pack;
mod pictures;
mod preset;
mod rate;
mod restart;
mod shapes;
mod share;
mod tex_upgrades;

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicUsize, Ordering};

use wool_game::hooks::SettingsManager;
use wool_game::settings::{
    BLOCK_SIZE, Kind, PATCHED_ONCE, SETTINGS, ScreenEffect, Setting, TITLE_RATE, TITLES_OWN_RATE, Target, When, Why, XESS_FG, XESS_SR, rate_field, size, size_of,
};

#[cfg(test)]
pub(crate) use menu::{first_key, rebind_first_key};
pub(crate) use restart::not_for as restart_not_for;
pub(crate) use menu::{BACK_PADS, BackPads, PAD_BACK, SCRIPT_BACK, input_with_pad_ids};
pub use menu::{
    ask_addons, ask_open, ask_quit, BACK, CONFIRM, DOWN, FIRST_PERSON, LEFT, NEXT_PAGE, PREV_PAGE, RESET, RESET_ALL, RIGHT, TOGGLE, UP, from_pad, input,
    input_with_keys, is_open,
};

/// An option's value: one of its choices, or `None`, the title's own (the
/// layer's, for one of the layer's options and for the frame-rate cap).
type Pick = Option<usize>;

struct Opt {
    def: &'static Setting,
    /// The value the menu shows: the file's, or one that waits for the menu
    /// to be left (`leave`).
    wanted: Pick,
    /// The file's value.
    saved: Pick,
    /// What this run puts into the title: the file's value at the start for
    /// an option that takes effect at the next start, the last one given to
    /// the title for one that takes effect at once.
    running: Pick,
    /// A change of an option that takes effect at once, waiting for the
    /// manager's next update.
    queued: Option<Pick>,
    /// The title's own value as its blocks carry it where ours is not in
    /// them (read at its first apply for every option).
    title: Option<f64>,
    /// The environment's value, when a variable fixes the option: its text
    /// and the number.
    env: Option<(String, f64)>,
}

/// The layer's default of one of its options: the table's
/// (`Target::layer_default`), but for the DLSS preset, which goes by the card.
fn layer_default(target: Target) -> Option<&'static str> {
    match target {
        Target::DlssPreset => Some(wool_gpu::dlss::default_preset()),
        Target::BeerRr => Some(if max_rt_by_default(crate::console::current()) { "on" } else { "off" }),
        other => other.layer_default(),
    }
}

impl Opt {
    /// Changed in the menu, and not in the file and the title yet.
    fn waits(&self) -> bool {
        self.wanted != self.saved
    }

    /// The number this run writes, if any: the environment's, the player's
    /// choice, or the default of the layer's for a field of the title's that
    /// has one. None where the title's own is left, by default or by choice.
    fn written(&self) -> Option<f64> {
        self.env
            .as_ref()
            .map(|e| e.1)
            .or_else(|| self.running.map(|i| self.def.choices[i].value))
            .or_else(|| self.unset())
            .filter(|&v| !(v == TITLE_RATE && matches!(self.def.target, Target::FrameRate { .. })))
    }

    /// Queues what runs already, for a value of ours that moved under it: false, and nothing queued,
    /// where the player gave one.
    fn asks_again(&mut self) -> bool {
        if self.written().is_some() {
            return false;
        }
        self.queued.get_or_insert(self.running);
        true
    }

    /// The value of the layer's default for a field of the title's.
    fn unset(&self) -> Option<f64> {
        // (The draw distance's 100% is the title's own.)
        let ours = self.def.target.in_block() && self.def.target != Target::DrawScale;
        let text = layer_default(self.def.target).filter(|_| ours)?;
        self.def.choices.iter().find(|c| c.text == text).map(|c| c.value)
    }

    /// When a change takes effect in this run. One of the layer's own
    /// options does not go through the title's settings manager.
    fn when(&self, live: bool) -> When {
        match self.def.when {
            _ if matches!(self.def.target, Target::HudPlacement | Target::HudScale)
                && wool_gpu::hud_layout::virtual_hud() =>
            {
                if wool_gpu::hud_layout::live() {
                    When::Reset
                } else {
                    When::Start("the experimental HUD frame reset is unavailable")
                }
            }
            When::Now | When::Reset if !live && self.def.target.in_block() => {
                When::Start("no hook of the condition of the settings manager's update")
            }
            // (The title is patched for DLSS then: another upscaler would show the rays as they are.)
            When::Reset if self.def.target == Target::Upscaler && max_rt_runs() => {
                When::Start("Max Ray Tracing needs DLSS as long as the game runs")
            }
            When::Now if self.patched_trees() && !TREES_FIXED.load(Ordering::Acquire) => When::Start(PATCHED_ONCE),
            When::Reset
                if matches!(self.def.target, Target::Upscaler | Target::UpscalerScale)
                    && !wool_gpu::dlss::live() =>
            {
                When::Start("neither DLSS nor FSR is there, or no hook of the title's frame reset")
            }
            w => w,
        }
    }

    /// The trees at a level the title needs `apps/wool`'s patch for ([`trees_asked`]).
    fn patched_trees(&self) -> bool {
        is_trees(self.def.key) && self.wanted.is_some_and(|i| self.def.choices[i].value >= TREES_ABOVE)
    }

    fn text(&self, pick: Pick) -> String {
        match pick {
            Some(i) => self.def.choices[i].text.to_owned(),
            None if let Some(ours) = layer_default(self.def.target) => format!("default ({ours})"),
            None => match self.title {
                Some(v) => format!("title ({})", self.number(v)),
                None => "title".to_owned(),
            },
        }
    }

    /// Display text for the F1 overlay menu (localised, unlike [`Self::text`]).
    fn display_text(&self, pick: Pick) -> String {
        match pick {
            Some(i) => display_choice(self.def.target, self.def.choices[i].text),
            None if let Some(ours) = layer_default(self.def.target) => {
                let default_word = wool_core::i18n::text("menu.value.default");
                let ours_label = match self.def.target {
                    Target::Upscaler | Target::FrameGenerator => {
                        wool_core::i18n::text("menu.default.dlss_or_fsr").to_owned()
                    }
                    _ => display_choice(self.def.target, ours),
                };
                format!("{default_word} ({ours_label})")
            }
            // The game's own value, as a game's menu shows a level.
            None => self.title_value().unwrap_or_else(|| wool_core::i18n::text("look.default.title_name").to_owned()),
        }
    }

    /// The game's own value as the menu shows it: its choice's text, the top level past the
    /// highest of a list of levels (0, 1, 2…), else the number. `None` while it is not known.
    fn title_value(&self) -> Option<String> {
        let v = self.title?;
        let choices = self.def.choices;
        if let Some(c) = choices.iter().find(|c| (c.value - v).abs() < 1e-4) {
            return Some(display_choice(self.def.target, c.text));
        }
        // A level not offered: the choice the game does the same with, else its own name.
        if let Some(r) = self.def.retired_level(v) {
            return Some(display_choice(self.def.target, if r.why == Why::Same { r.now } else { r.was.text }));
        }
        let levels = !choices.is_empty() && choices.iter().enumerate().all(|(i, c)| (c.value - i as f64).abs() < 1e-4);
        if levels && v > (choices.len() - 1) as f64 {
            return Some(wool_core::i18n::text("menu.value.max").to_owned());
        }
        Some(self.number(v))
    }

    /// A number as its choice's text if one has it, or its level's no longer
    /// offered.
    fn number(&self, v: f64) -> String {
        if let Some(c) = self.def.choices.iter().find(|c| (c.value - v).abs() < 1e-4) {
            return c.text.to_owned();
        }
        if let Some(r) = self.def.retired_level(v) {
            return r.was.text.to_owned();
        }
        if let Target::OutputSize { .. } = self.def.target {
            let (w, h) = size_of(v);
            return format!("{w}x{h}");
        }
        let t = format!("{v:.3}");
        t.trim_end_matches('0').trim_end_matches('.').to_owned()
    }
}

struct State {
    path: PathBuf,
    file: file::File,
    opts: Vec<Opt>,
    menu: menu::Menu,
    /// The title's settings manager as the hooks found it, and whether its
    /// update is hooked (changes at once).
    manager: Option<&'static SettingsManager>,
    live: bool,
    /// The title's first apply was seen.
    applied: bool,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);
/// A change waits for the manager's update: the one thing the update's
/// hook reads while none does.
static QUEUED: AtomicBool = AtomicBool::new(false);
/// The title's settings manager was given changes and has not committed them
/// yet ([`asking`] sees it do so).
static GIVEN: AtomicBool = AtomicBool::new(false);
/// Whether the F1 settings menu overlay is currently open (lock-free read).
static MENU_OPEN: AtomicBool = AtomicBool::new(false);

pub(super) fn menu_open() -> bool {
    MENU_OPEN.load(Ordering::Relaxed)
}

pub(super) fn set_menu_open(open: bool) {
    MENU_OPEN.store(open, Ordering::Relaxed);
}

fn state() -> std::sync::MutexGuard<'static, Option<State>> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

// Whole degrees, with zero reserved for the game's own camera. The camera
// reads this on its hot path, including during an uncommitted F1 preview.
static FIRST_PERSON_FOV: AtomicU8 = AtomicU8::new(0);

/// Horizontal first-person FOV at 16:9, or None to leave the game in control.
pub fn first_person_fov() -> Option<f32> {
    let degrees = FIRST_PERSON_FOV.load(Ordering::Relaxed);
    (degrees != 0).then_some(f32::from(degrees))
}

// The menu writes only the choice. The weather thread owns all game memory changes.
static RAIN_FIX: AtomicU8 = AtomicU8::new(0);
static RAIN_HOOK: AtomicBool = AtomicBool::new(false);

/// None follows the launcher, so its environment value never locks F1.
pub fn rain_fix() -> Option<bool> {
    match RAIN_FIX.load(Ordering::Relaxed) {
        1 => Some(false),
        2 => Some(true),
        _ => None,
    }
}

/// How the player wants the weather: the title's schedule, or the layer's own, more
/// varied one, which changes every few minutes or every few seconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VariedWeather {
    Off,
    Calm,
    Fast,
}

static VARIED_WEATHER: AtomicU8 = AtomicU8::new(0);

/// The player's [`VariedWeather`]. One load: it may be asked each frame, from any thread.
pub fn varied_weather() -> VariedWeather {
    match VARIED_WEATHER.load(Ordering::Relaxed) {
        1 => VariedWeather::Calm,
        2 => VariedWeather::Fast,
        _ => VariedWeather::Off,
    }
}

/// Called once during startup, after the weather update hook is ready.
pub fn set_rain_hook_available() {
    RAIN_HOOK.store(true, Ordering::Relaxed);
}

fn output_size_alias(text: &str) -> &str {
    let t = text.trim();
    if t.eq_ignore_ascii_case("4k") || t.eq_ignore_ascii_case("2160p") {
        "3840x2160"
    } else if t.eq_ignore_ascii_case("1440p") {
        "2560x1440"
    } else if t.eq_ignore_ascii_case("1080p") {
        "1920x1080"
    } else if t.eq_ignore_ascii_case("936p") {
        "1664x936"
    } else if t.eq_ignore_ascii_case("720p") {
        "1280x720"
    } else {
        t
    }
}

/// The choice of `s` whose text is `value` (any case) or whose number it
/// is, or the one in place of a level no longer offered
/// (`wool_game::settings::RETIRED`); `Some(None)` for `default`, `None` if
/// it is none of them.
fn parse(s: &Setting, value: &str) -> Option<Pick> {
    if value.eq_ignore_ascii_case("default") {
        return Some(None);
    }
    let lookup = if matches!(s.target, Target::OutputSize { .. }) {
        output_size_alias(value)
    } else {
        value
    };
    if let Some(i) = s
        .choices
        .iter()
        .position(|c| c.text.eq_ignore_ascii_case(lookup))
    {
        return Some(Some(i));
    }
    if let Some((_, i)) = s.retired(value) {
        return Some(Some(i));
    }
    if let Some((_, now)) = s.gone(value) {
        return Some(now);
    }
    let n = value.parse::<f64>().ok()?;
    s.choices
        .iter()
        .position(|c| (c.value - n).abs() < 1e-4)
        .map(Some)
}

/// What the log says of a file's `value` that is a level no longer offered;
/// the file is left as it is.
fn retired_line(s: &Setting, value: &str) -> Option<String> {
    let (r, _) = s.retired(value)?;
    let why = match r.why {
        Why::Same => "the game does the same with both",
        Why::Better => "the better of the two in the game",
        Why::Spoils => "it spoils the picture",
    };
    Some(format!("settings       {} = {} in the file is taken as {} ({why}); the file is left as it is", s.key, r.was.text, r.now))
}

/// What the log says of a file's `value` that this engine does not have, or that
/// is only kept for a later version; the file is left as it is.
fn kept_line(s: &Setting, value: &str) -> Option<String> {
    if let Some((g, _)) = s.gone(value) {
        let now = g.now.unwrap_or("the default");
        return Some(format!("settings       {} = {} in the file is not there in this version: {now} is used; the file is left as it is", s.key, g.was));
    }
    (s.later() && !value.eq_ignore_ascii_case("default"))
        .then(|| format!("settings       {} = {value} in the file is kept for a later version and not used", s.key))
}

fn parse_scale_env(text: &str, min: f64, max: f64) -> Option<f64> {
    let t = text.trim();
    let v = if let Some(pct) = t.strip_suffix('%') {
        pct.trim().parse::<f64>().ok()? / 100.0
    } else {
        t.parse::<f64>().ok()?
    };
    (v.is_finite() && (min..=max).contains(&v)).then_some(v)
}

/// The environment's value for `s`, if a variable fixes it.
fn env(s: &Setting) -> Option<(String, f64)> {
    let var = s.env?;
    let text = if matches!(s.target, Target::OutputSize { .. }) {
        ["WOOL_NATIVE_OUTPUT", "WOOL_NATIVE_SIZE", var]
            .into_iter()
            .find_map(|name| std::env::var(name).ok())?
    } else {
        std::env::var(var).ok()?
    };
    let value = match s.target {
        // Its text may be another than the variable's (a cap lowered).
        Target::FrameRate { .. } => {
            let cap = rate::from_env(&text);
            if cap.is_none() {
                tracing::warn!("settings: {var}={text} is not a value this option takes, not used");
            }
            return cap;
        }
        // One of the option's own values, by its text (as `settings.ini`
        // takes it), or a part of the output's size.
        Target::UpscalerScale => {
            let t = text.trim();
            s.choices
                .iter()
                .find(|c| c.text.eq_ignore_ascii_case(t))
                .map(|c| c.value)
                .or_else(|| t.parse::<f64>().ok().filter(|v| (0.33..=1.0).contains(v)))
        }
        Target::Field { .. } => text
            .trim()
            .parse::<u32>()
            .ok()
            .filter(|r| (1..=1000).contains(r))
            .map(f64::from),
        // One of the option's own values, by its text, or its number; off
        // (`off` or `0`) also leaves the title's upscaler unhooked
        // (`wool_gpu::dlss::wanted`).
        Target::Upscaler | Target::FrameGenerator => match text.trim() {
            "0" if s.target == Target::Upscaler => Some(0.0),
            "1" => Some(1.0),
            "2" => Some(2.0),
            // Intel's, which no option offers yet.
            t if t.eq_ignore_ascii_case("xess") => Some(if s.target == Target::Upscaler { XESS_SR } else { XESS_FG }),
            t => s.choices.iter().find(|c| c.text.eq_ignore_ascii_case(t)).map(|c| c.value),
        },
        // A strength from 0 to 1, or off.
        Target::Sharpening => match text.trim() {
            t if t.eq_ignore_ascii_case("off") => Some(0.0),
            t => t.parse::<f64>().ok().filter(|v| (0.0..=1.0).contains(v)),
        },
        Target::Exposure => match text.trim() {
            t if t.eq_ignore_ascii_case("off") => Some(0.0),
            t => t.parse::<f64>().ok().filter(|v| (-2.0..=2.0).contains(v)),
        },
        // One of the option's own values, by its text.
        Target::VariedWeather | Target::HudPlacement | Target::HudScale | Target::Reflex | Target::NeuralRenderingScale => s.choices.iter().find(|c| c.text.eq_ignore_ascii_case(text.trim())).map(|c| c.value),
        // The same, or the variable's numbers: 0 none, 1 or 2 one picture
        // to each frame, 3 two, 4 three (and at most: 5 and 6 as 4).
        Target::FrameGeneration => match text.trim() {
            "0" => Some(0.0),
            "1" | "2" => Some(1.0),
            "3" => Some(2.0),
            "4" | "5" | "6" => Some(3.0),
            t => s.choices.iter().find(|c| c.text.eq_ignore_ascii_case(t)).map(|c| c.value),
        },
        // One of the title's sizes, by its text (`2560x1440`) or shorthand (`1440p`).
        Target::OutputSize { .. } => {
            let key = output_size_alias(&text);
            s.choices.iter().find(|c| c.text.eq_ignore_ascii_case(key)).map(|c| c.value)
        }
        // The levels down, 0 to 2 (0 or 1 for a switch), or one of the
        // option's own values.
        // NGX's preset by its letter (A to O, either case) or its number, as
        // `wool_gpu::dlss` reads the variable; the menu offers K and M.
        Target::DlssPreset => {
            let t = text.trim();
            match t.parse::<u32>() {
                Ok(n) if (1..=15).contains(&n) => Some(f64::from(n)),
                Ok(_) => None,
                Err(_) => match t.to_ascii_uppercase().as_bytes() {
                    [c @ b'A'..=b'O'] => Some(f64::from(c - b'A' + 1)),
                    _ => None,
                },
            }
        }
        Target::TextureDetail | Target::FirstPerson => match text.trim() {
            "0" => Some(0.0),
            "1" => Some(1.0),
            "2" if s.target == Target::TextureDetail => Some(2.0),
            t => s.choices.iter().find(|c| c.text.eq_ignore_ascii_case(t)).map(|c| c.value),
        },
        Target::Sharpener => match text.trim().to_ascii_lowercase().as_str() {
            "0" | "rcas" => Some(0.0),
            "1" | "cas" => Some(1.0),
            _ => None,
        },
        // `WOOL_RR_RAW_TITLE` names the mode (`crate::rrtitle`).
        Target::BeerRr => match text.trim().to_ascii_lowercase().as_str() {
            "0" | "off" => Some(0.0),
            "beer" => Some(1.0),
            _ => None,
        },
        // Degrees, as `wool_gpu::framewarp` takes them.
        Target::FrameWarpReach => wool_gpu::framewarp::parse_reach_env(&text).map(f64::from),
        Target::DrawScale => parse_scale_env(&text, 0.20, 1.50),
        Target::CrowdDensity | Target::TrafficDensity => parse_scale_env(&text, 0.0, 1.50),
        Target::HdrPaperWhite => wool_gpu::hdr::parse_paper_white(&text).map(f64::from),
        Target::FirstPersonFov => text.trim().parse::<f64>().ok().filter(|v| (70.0..=120.0).contains(v)),
        Target::NvapiCvv
        | Target::RayReconstruction
        | Target::ScreenEffect(_)
        | Target::Hdr
        | Target::NeuralRendering
        | Target::FrameWarp
        | Target::RainFix
        | Target::PerfAlerts => match text.trim().to_ascii_lowercase().as_str() {
            "0" | "off" | "false" | "no" => Some(0.0),
            "1" | "on" | "true" | "yes" => Some(1.0),
            _ => None,
        },
        Target::Language => {
            let trimmed = text.trim();
            if trimmed.eq_ignore_ascii_case("auto") || trimmed.eq_ignore_ascii_case("system") {
                Some(-1.0)
            } else {
                wool_core::i18n::language_tag(trimmed)
                    .and_then(|tag| s.choices.iter().find(|c| c.text.eq_ignore_ascii_case(tag)))
                    .map(|c| c.value)
            }
        }
    };
    match value {
        Some(v) => Some((text.trim().to_owned(), v)),
        None => {
            tracing::warn!("settings: {var}={text} is not a value this option takes, not used");
            None
        }
    }
}

/// The frame cap the title runs at, for the performance advisor
/// (`frame_rate` as it stands).
fn note_frame_cap(opts: &[Opt]) {
    wool_gpu::overlay::advisor::note_frame_cap(rate::in_force(opts));
}

/// Gives the layer the value of one of its own options that takes effect
/// while the title runs (`None`: its default); nothing for the others.
fn ours(target: Target, value: Option<f64>) {
    use wool_gpu::reflex::{self, Mode};
    match target {
        Target::Reflex => reflex::set(match value {
            Some(0.0) => Mode::Off,
            Some(2.0) => Mode::Boost,
            _ => Mode::On,
        }),
        Target::FrameGeneration => {
            let generated = value.unwrap_or(0.0) as u32;
            wool_gpu::dlssfg::ask(generated);
            // Live while Intel's swap chain presents: pause, resume or another multiplier.
            wool_gpu::xefg::ask(generated);
        }
        Target::Upscaler => wool_gpu::dlss::ask_upscaler(value.map(|v| v as u32)),
        Target::UpscalerScale => wool_gpu::dlss::ask_scale(Some(value.unwrap_or(0.5))),
        Target::Sharpening => wool_gpu::sharpen::ask(value.unwrap_or(wool_gpu::sharpen::DEFAULT)),
        Target::Exposure => wool_gpu::planes::ask_exposure(value.unwrap_or(0.0)),
        Target::HudPlacement => wool_gpu::hud_layout::ask_placement(value.unwrap_or(0.0)),
        Target::HudScale => wool_gpu::hud_layout::ask_scale(value.unwrap_or(1.0)),
        Target::FrameGenerator => wool_gpu::dlssfg::ask_generator(value.map(|v| v as u32)),
        Target::DlssPreset => wool_gpu::dlss::ask_preset(value.map(|v| v as u32)),
        Target::TextureDetail => wool_gpu::cardmem::ask_texture_drop(value.unwrap_or(0.0) as u32),
        Target::Sharpener => wool_gpu::sharpen::ask_mode(value.unwrap_or(0.0) as u32),
        Target::RayReconstruction => wool_gpu::rr::ask(value.map(|v| v != 0.0)),
        // Settled before the replacement shaders open ([`prepare_beer`]).
        Target::BeerRr => {}
        Target::NeuralRendering => wool_gpu::dlss::nr::ask(value.map(|v| v != 0.0)),
        Target::NeuralRenderingScale => wool_gpu::dlss::nr::ask_scale(value),
        Target::FrameWarp => {
            wool_gpu::framewarp::set_mode(wool_gpu::framewarp::Mode::from_u8(value.unwrap_or(0.0) as u8));
        }
        Target::FrameWarpReach => wool_gpu::framewarp::set_reach(value.map(|v| v as f32)),
        Target::FirstPersonFov => FIRST_PERSON_FOV.store(value.unwrap_or(0.0) as u8, Ordering::Relaxed),
        // Read once, at the first translation; the aim vignette by `apps/wool` through
        // [`screen_effect_kept`].
        Target::ScreenEffect(effect) => {
            let kept = value.is_none_or(|v| v >= 0.5);
            match effect {
                ScreenEffect::DepthOfField => wool_gpu::shader_cache::ask_depth_of_field(kept),
                ScreenEffect::Vignette => wool_gpu::shader_cache::ask_vignette(kept),
                ScreenEffect::DarkEdges => wool_gpu::shader_cache::ask_dark_edges(kept),
                ScreenEffect::HeatHaze => wool_gpu::shader_cache::ask_heat_haze(kept),
                ScreenEffect::AimVignette => {}
            }
        }
        Target::Hdr => wool_gpu::hdr::ask_hdr(value.is_some_and(|v| v >= 0.5)),
        Target::HdrPaperWhite => wool_gpu::hdr::ask_paper_white(value.map(|v| v as f32)),
        Target::CrowdDensity => crate::population::set_crowd(value.map(|v| v as f32)),
        Target::TrafficDensity => crate::population::set_traffic(value.map(|v| v as f32)),
        Target::RainFix => RAIN_FIX.store(value.map_or(0, |v| if v == 0.0 { 1 } else { 2 }), Ordering::Relaxed),
        Target::VariedWeather => VARIED_WEATHER.store(value.map_or(0, |v| v as u8), Ordering::Relaxed),
        Target::PerfAlerts => {
            use wool_gpu::overlay::advisor;
            advisor::set_mode(advisor::Mode::from_setting(value));
        }
        Target::NvapiCvv => wool_gpu::nvapi::ask(value.is_some_and(|v| v >= 0.5)),
        Target::FirstPerson => crate::firstperson::set(value == Some(1.0)),
        Target::Language => {
            const LANG_TAGS: [&str; 10] =
                ["en", "de", "fr", "pl", "tr", "zh-CN", "zh-TW", "es", "pt-BR", "ru"];
            let tag = match value {
                Some(v) if v >= 0.0 => LANG_TAGS.get(v as usize).copied(),
                _ => None,
            };
            wool_core::i18n::set_language(tag);
        }
        Target::Field { .. } | Target::OutputSize { .. } | Target::FrameRate { .. } | Target::DrawScale => {}
    }
}

fn display_choice(target: Target, text: &str) -> String {
    if target == Target::Language {
        return wool_core::i18n::language_name(text).unwrap_or(text).to_owned();
    }
    // The upscaler's `off` is the title's own upscaler, not none.
    if target == Target::Upscaler && text == "off" {
        return wool_core::i18n::text("menu.choice.games_own").to_owned();
    }
    if matches!(target, Target::FrameRate { .. }) && text == "title" {
        return format!("{} ({TITLES_OWN_RATE})", wool_core::i18n::text("menu.choice.games_own"));
    }
    let key = match text {
        "off" => Some("menu.choice.off"),
        "on" => Some("menu.choice.on"),
        "low" => Some("menu.choice.low"),
        "medium" => Some("menu.choice.medium"),
        "high" => Some("menu.choice.high"),
        "ultra" => Some("menu.choice.ultra"),
        "native" => Some("menu.choice.native"),
        "ultra quality" => Some("menu.choice.ultra_quality"),
        "quality" => Some("menu.choice.quality"),
        "balanced" => Some("menu.choice.balanced"),
        "performance" => Some("menu.choice.performance"),
        "ultra performance" => Some("menu.choice.ultra_performance"),
        "boost" => Some("menu.choice.boost"),
        "full" => Some("menu.choice.full"),
        "1 level down" => Some("menu.choice.1_level_down"),
        "2 levels down" => Some("menu.choice.2_levels_down"),
        "auto" => Some("menu.choice.auto"),
        "calm" => Some("menu.choice.calm"),
        "fast" => Some("menu.choice.fast"),
        // The sharpenings' names.
        "rcas" | "cas" => return text.to_ascii_uppercase(),
        _ => None,
    };
    key.map_or_else(|| text.to_owned(), |k| wool_core::i18n::text(k).to_owned())
}

/// How one of the layer's own options stands, where it can say: a line
/// for the menu, empty with nothing to say.
fn ours_status(target: Target) -> String {
    match target {
        Target::Reflex => wool_gpu::reflex::status(),
        Target::FrameGeneration | Target::FrameGenerator => wool_gpu::dlssfg::status(),
        Target::Upscaler | Target::UpscalerScale | Target::DlssPreset => wool_gpu::dlss::status(),
        Target::Sharpening | Target::Sharpener => wool_gpu::sharpen::status(),
        Target::Exposure => wool_gpu::planes::exposure_status(),
        Target::TextureDetail => wool_gpu::cardmem::texture_drop_status(),
        Target::NvapiCvv => wool_gpu::nvapi::status(),
        Target::Hdr => wool_gpu::hdr::status(),
        Target::CrowdDensity => crate::population::crowd_status(),
        Target::TrafficDensity => crate::population::traffic_status(),
        Target::BeerRr => wool_gpu::max_rt::status(),
        Target::NeuralRendering | Target::NeuralRenderingScale => wool_gpu::dlss::nr::status(),
        _ => String::new(),
    }
}

pub use extra::{set_by_menu, shader_heap_is, start_default, start_options};

/// The menu's own file beside the settings file (`menu::menu_file`).
fn menu_path(settings: &Path) -> PathBuf {
    settings.with_file_name("menu_style.ini")
}

/// The menu's own file as key and value.
fn menu_values(settings: &Path) -> std::collections::BTreeMap<String, String> {
    let text = std::fs::read_to_string(menu_path(settings)).unwrap_or_default();
    text.lines()
        .filter_map(|l| {
            let (k, v) = l.split_once('=')?;
            Some((k.trim().to_owned(), v.trim().to_owned()))
        })
        .filter(|(k, v)| !k.is_empty() && !v.is_empty())
        .collect()
}

/// A value of the menu's own file beside `settings`.
pub fn menu_value(settings: &Path, key: &str) -> Option<String> {
    menu_values(settings).remove(key)
}

static CONSOLE_FROM_COMMAND_LINE: AtomicBool = AtomicBool::new(false);

/// Whether the command line chose the console (the menu's choice is then
/// not used).
pub fn console_from_command_line(given: bool) {
    CONSOLE_FROM_COMMAND_LINE.store(given, Ordering::Relaxed);
}

fn read_settings(path: &Path) -> std::io::Result<Option<String>> {
    match std::fs::read_to_string(path) {
        Ok(text) if text.contains('\0') => Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "settings.ini contains NUL bytes (expected UTF-8)",
        )),
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Flush a private sibling file, then check that the source has not changed
/// while writing. Never truncate a different writer's pending .ini.new file.
fn save_over(path: &Path, previous: Option<&str>, text: &str) -> std::io::Result<()> {
    use std::io::Write as _;
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let new = path.with_extension(format!("ini.{}.{id}.new", std::process::id()));
    let mut file = std::fs::File::create_new(&new)?;
    let result = (|| {
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        drop(file);
        if read_settings(path)?.as_deref() != previous {
            return Err(std::io::Error::other("settings.ini changed while saving"));
        }
        std::fs::rename(&new, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(new);
    }
    result
}

/// Writes a file's text, through a new file put in its place: the menu's own
/// file, and the settings file where there is none.
fn save(path: &Path, text: &str) -> std::io::Result<()> {
    let previous = read_settings(path)?;
    save_over(path, previous.as_deref(), text)
}

/// The options `changes` with their new values into the settings file, in one
/// write. A launcher's edit, or a file that could not be read at the start, can
/// make the one held here (`file`) stale: the changes go into the text that is
/// there now, and nothing else of it is touched.
fn save_choices(path: &Path, file: &mut file::File, changes: &[(&Setting, &str)]) -> std::io::Result<()> {
    let previous = read_settings(path)?;
    let mut now = match &previous {
        Some(text) => file::File::parse(text),
        None => file::File::parse(&file.text()),
    };
    for (def, value) in changes {
        now.set(def.key, value, def.page);
    }
    save_over(path, previous.as_deref(), &now.text())?;
    *file = now;
    Ok(())
}

/// Offline translation needs the same screen effects as gameplay before
/// the first cache lookup. Do not create settings, initialize the menu,
/// or apply unrelated options when preparing shaders.
pub fn prepare_screen_effects(path: &Path) {
    let text = read_settings(path).unwrap_or_else(|e| {
        tracing::warn!(error = ?e.kind(), "settings: could not read the screen effects for shader preparation, using defaults");
        None
    });
    let file = file::File::parse(text.as_deref().unwrap_or_default());
    for o in options(&file, path, env) {
        if matches!(o.def.target, Target::ScreenEffect(_)) {
            ours(o.def.target, o.written());
        }
    }
}

/// What the PC lacks for Max Ray Tracing (`wool_gpu::max_rt`).
fn max_rt_lacks() -> Option<wool_core::card::Lack> {
    #[cfg(test)]
    if let Some(lack) = MAX_RT_TRIAL.get().0 {
        return lack;
    }
    wool_gpu::max_rt::lacks()
}

/// What the PC lacks for neural rendering (`wool_gpu::dlss::nr`).
fn neural_lacks() -> Option<wool_gpu::dlss::nr::Lack> {
    #[cfg(test)]
    if let Some(lack) = NEURAL_TRIAL.get() {
        return lack;
    }
    wool_gpu::dlss::nr::lacks()
}

/// Whether Max Ray Tracing runs with `console` where the player chose nothing.
fn max_rt_by_default(console: crate::console::Console) -> bool {
    // (The PC is not looked at for a Series S.)
    let series_s = console == crate::console::Console::SeriesS;
    !series_s && wool_core::card::max_ray_tracing_by_default(series_s, max_rt_lacks())
}

/// Whether the title runs with it.
fn max_rt_runs() -> bool {
    #[cfg(test)]
    if MAX_RT_TRIAL.get().1 {
        return true;
    }
    wool_gpu::max_rt::running()
}

#[cfg(test)]
thread_local! {
    /// For a test's thread: what the PC lacks, if it is to say, and whether the title runs with it.
    static MAX_RT_TRIAL: std::cell::Cell<(Option<Option<wool_core::card::Lack>>, bool)> = const { std::cell::Cell::new((None, false)) };
    /// For a test's thread: what the PC lacks for neural rendering, if it is to say.
    static NEURAL_TRIAL: std::cell::Cell<Option<Option<wool_gpu::dlss::nr::Lack>>> = const { std::cell::Cell::new(None) };
}

/// `beer_rr` decides which replacement shaders open, before the rest of the settings file is
/// used: looked at alone, without creating the file. `console`: the one this start plays as. The
/// upscaler chosen is looked at with it, so that a preparation (`wool prepare`) makes what the
/// start after it will ask for.
pub fn prepare_beer(path: &Path, console: crate::console::Console) {
    // An unreadable file is reported by [`load`] and [`prepare_screen_effects`].
    let text = read_settings(path).ok().flatten().unwrap_or_default();
    let on = beer_in(&text).unwrap_or_else(|| max_rt_by_default(console));
    wool_gpu::max_rt::ask(on, dlss_chosen(&text, env));
}

/// Whether the variable or the settings file's text leaves the title's upscaler to DLSS, by
/// choice or by default (which is DLSS wherever Max Ray Tracing can run).
fn dlss_chosen(text: &str, env: impl Fn(&Setting) -> Option<(String, f64)>) -> bool {
    let Some(def) = SETTINGS.iter().find(|s| s.target == Target::Upscaler) else { return true };
    let asked = env(def).map(|(_, value)| value).or_else(|| choice_in(text, Target::Upscaler));
    asked.is_none_or(|v| v as u32 == wool_gpu::dlss::DLSS)
}

/// The player's choice in a settings file's text, the last valid `beer_rr`; `None` at default.
fn beer_in(text: &str) -> Option<bool> {
    choice_in(text, Target::BeerRr).map(|value| value == 1.0)
}

/// The last valid choice for `target` in a settings file's text, by itself and without a word in
/// the log ([`load`] says what is wrong with the file); `None` at default.
fn choice_in(text: &str, target: Target) -> Option<f64> {
    let def = SETTINGS.iter().find(|s| s.target == target && !s.later())?;
    let mut chosen = None;
    for e in file::File::parse(text).entries() {
        if e.key == def.key
            && let Some(pick) = parse(def, e.value)
        {
            chosen = pick.map(|i| def.choices[i].value);
        }
    }
    chosen
}

/// The output size this run asks for (the variable's, else the settings
/// file's); `None` where the title keeps its own saved one. Known from [`load`]
/// on.
pub fn output_size() -> Option<(u32, u32)> {
    let guard = state();
    let o = guard.as_ref()?.opts.iter().find(|o| matches!(o.def.target, Target::OutputSize { .. }))?;
    o.written().map(size_of)
}

/// The output size the variable or the settings file at `path` asks for,
/// before [`load`].
pub fn output_size_in(path: &Path) -> Option<(u32, u32)> {
    let text = read_settings(path).ok().flatten().unwrap_or_default();
    options(&file::File::parse(&text), path, env)
        .iter()
        .find(|o| matches!(o.def.target, Target::OutputSize { .. }))
        .and_then(Opt::written)
        .map(size_of)
}

/// Every option with the value the settings file gives it, which this run
/// starts with, and what `env` fixes; what the file has that no option takes
/// is said in the log. `path` is the file's, for that.
fn options(file: &file::File, path: &Path, env: impl Fn(&Setting) -> Option<(String, f64)>) -> Vec<Opt> {
    let mut opts: Vec<Opt> = SETTINGS
        .iter()
        .map(|def| Opt {
            def,
            wanted: None,
            saved: None,
            running: None,
            queued: None,
            title: None,
            env: env(def),
        })
        .collect();
    for line in file.strays() {
        tracing::warn!(
            "settings: {} line {line}: not a `key = value` line, ignored",
            path.display()
        );
    }
    for e in file.entries() {
        // Read by `wool run` before the title starts, or moved to the menu's own file.
        if layer::KEYS.contains(&e.key) || layer::MOVED.contains(&e.key) {
            continue;
        }
        let Some(o) = opts.iter_mut().find(|o| o.def.key == e.key) else {
            tracing::warn!(
                "settings: {} line {}: unknown key `{}`, ignored",
                path.display(),
                e.line,
                e.key
            );
            continue;
        };
        if let Some(line) = kept_line(o.def, e.value) {
            println!("{line}");
        }
        if o.def.later() {
            continue;
        }
        match parse(o.def, e.value) {
            Some(pick) => {
                o.wanted = pick;
                if let Some(line) = retired_line(o.def, e.value) {
                    println!("{line}");
                }
            }
            None => tracing::warn!(
                "settings: {} line {}: `{}` is not a value of {} ({}), ignored",
                path.display(),
                e.line,
                e.value,
                e.key,
                file::values(o.def)
            ),
        }
    }
    for o in &mut opts {
        o.saved = o.wanted;
        o.running = o.wanted;
    }
    opts
}

/// Reads the settings file at `path`, writing it with its defaults first
/// if there is none, and says in the log what it changes. Call before the
/// title runs.
pub fn load(path: PathBuf) {
    let text = match read_settings(&path) {
        Ok(Some(text)) => text,
        Ok(None) => {
            let text = file::default_text();
            match save(&path, &text) {
                Ok(()) => println!(
                    "settings       {} written with its defaults",
                    path.display()
                ),
                Err(e) => tracing::warn!(
                    "settings: {} not written ({e}), the defaults are used",
                    path.display()
                ),
            }
            text
        }
        Err(e) => {
            tracing::warn!(
                "settings: {} not read ({e}), the defaults are used",
                path.display()
            );
            String::new()
        }
    };
    let file = file::File::parse(&text);
    let opts = options(&file, &path, env);
    // The clocks tick by the cap from the first frame on.
    rate::pace(&opts);
    note_frame_cap(&opts);
    for o in &opts {
        if o.def.target != Target::Language || o.written().is_some() {
            ours(o.def.target, o.written());
        }
    }
    let set: Vec<String> = opts
        .iter()
        .filter(|o| o.wanted.is_some())
        .map(|o| format!("{}={}", o.def.key, o.text(o.wanted)))
        .collect();
    let fixed: Vec<String> = opts
        .iter()
        .filter_map(|o| {
            o.env
                .as_ref()
                .map(|(t, _)| format!("{}={t} ({})", o.def.key, o.def.env.unwrap_or_default()))
        })
        .collect();
    println!(
        "settings       {}: {}{}",
        path.display(),
        if set.is_empty() {
            "every option at default".to_owned()
        } else {
            format!(
                "{} of {} options set: {}",
                set.len(),
                opts.len(),
                set.join(", ")
            )
        },
        if fixed.is_empty() {
            String::new()
        } else {
            format!("; fixed by the environment: {}", fixed.join(", "))
        }
    );
    for o in opts.iter().filter(|o| matches!(o.def.target, Target::OutputSize { .. })) {
        let given = match (&o.env, o.running) {
            (Some((_, v)), _) => format!("{} from {}", o.number(*v), o.def.env.unwrap_or_default()),
            (None, Some(i)) => format!("{} from {}", o.def.choices[i].text, path.display()),
            (None, None) => "the title's own, its saved setting".to_owned(),
        };
        println!("resolution     the title's output size this run: {given}");
    }
    *state() = Some(State {
        path,
        file,
        opts,
        menu: menu::Menu::default(),
        manager: None,
        live: false,
        applied: false,
    });
    wool_gpu::on_alt_enter(alt_enter_switched);
}

/// Alt+Enter switched the window, on the window's thread (`wool_gpu::on_alt_enter`).
fn alt_enter_switched(borderless: bool) {
    if let Some(s) = state().as_mut() {
        extra::alt_enter_switched(s, borderless);
    }
}

/// The title's own `async_compute_enabled` this run asks for (the file's value), `None` where
/// the file leaves the title's default (on). Known from [`load`] on; for `apps/wool`'s choice of
/// recording threads before the title runs.
pub fn title_async_compute() -> Option<bool> {
    let guard = state();
    let s = guard.as_ref()?;
    s.opts
        .iter()
        .find(|o| o.def.key == "async_compute_enabled")
        .and_then(Opt::written)
        .map(|v| v >= 0.5)
}

/// Whether this run keeps one of the title's screen effects (the variable's value, else the
/// file's at the start; kept at default and before the settings are loaded): for
/// `apps/wool`'s patch before the title runs.
pub fn screen_effect_kept(effect: ScreenEffect) -> bool {
    let guard = state();
    let Some(s) = guard.as_ref() else { return true };
    s.opts
        .iter()
        .find(|o| o.def.target == Target::ScreenEffect(effect))
        .and_then(Opt::written)
        .is_none_or(|v| v >= 0.5)
}

/// The least `tree_quality` or `imposter_quality` above every title default
/// (`high`; medium on the Series X and the PS5 Pro, low on the Series S, whose
/// trees change to flat ones as far off at both).
const TREES_ABOVE: f64 = 2.0;

fn is_trees(key: &str) -> bool {
    matches!(key, "tree_quality" | "imposter_quality")
}

/// Whether this run's settings ask for better trees than the title's own: for
/// `apps/wool`'s patch before the title runs, without which they vanish.
pub fn trees_asked() -> bool {
    let guard = state();
    guard.as_ref().is_some_and(|s| trees_above(&s.opts))
}

fn trees_above(opts: &[Opt]) -> bool {
    opts.iter()
        .filter(|o| is_trees(o.def.key))
        .any(|o| o.written().is_some_and(|v| v >= TREES_ABOVE))
}

/// Set once `apps/wool`'s tree patch is in: the settings may go above the
/// title's own quality.
static TREES_FIXED: AtomicBool = AtomicBool::new(false);

/// See [`trees_asked`].
pub fn trees_fixed() {
    TREES_FIXED.store(true, Ordering::Release);
}

/// Whether the title's settings manager is hooked, so the layer's settings
/// floors reach the title (the Beer RR title arm holds one).
pub fn is_hooked() -> bool {
    state().as_ref().is_some_and(|s| s.manager.is_some())
}

/// The title's settings manager is hooked: its apply always, its update's
/// condition if `live` (else every change waits for the next start).
pub fn hooked(manager: &'static SettingsManager, live: bool) {
    if let Some(s) = state().as_mut() {
        s.manager = Some(manager);
        s.live = live;
    }
    #[cfg(feature = "diagnostics")]
    if live {
        let _ = count::TABLE.set(manager);
        wool_gpu::on_report(count::report);
    }
}

/// Diagnostics: what the hooks of the manager's update and of its condition
/// saw since the last report, so a run's log says whether a change made in
/// the menu was given, held by a flag of the manager ([`asking`] gives
/// nothing while either is set), and committed by an update.
#[cfg(feature = "diagnostics")]
mod count {
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

    use wool_game::hooks::SettingsManager;

    /// The manager's offsets, read at every entry without the state's lock.
    pub(super) static TABLE: OnceLock<&'static SettingsManager> = OnceLock::new();
    /// Updates entered, and times the update's condition was asked.
    static CALLS: AtomicU64 = AtomicU64::new(0);
    static ASKED: AtomicU64 = AtomicU64::new(0);
    /// Of them, with the pending flag set and with the restart flag set at
    /// entry, whether or not a change of ours waited.
    static PENDING: AtomicU64 = AtomicU64::new(0);
    static RESTART: AtomicU64 = AtomicU64::new(0);
    /// Of them, with a change of ours waiting, and of those held by a flag.
    static WAITING: AtomicU64 = AtomicU64::new(0);
    static HELD: AtomicU64 = AtomicU64::new(0);
    /// Sets of ours given, and of those the title took as no change.
    static GIVEN: AtomicU64 = AtomicU64::new(0);
    static UNCHANGED: AtomicU64 = AtomicU64::new(0);

    /// At the update's entry.
    ///
    /// # Safety
    /// As [`super::updating`].
    pub(super) unsafe fn entered(manager: usize) {
        CALLS.fetch_add(1, Relaxed);
        let Some(m) = TABLE.get() else { return };
        // SAFETY: the manager's flag bytes (the caller; offsets of the table).
        let (pending, restart) = unsafe {
            (
                ((manager + m.pending_flag_at) as *const u8).read() != 0,
                ((manager + m.restart_flag_at) as *const u8).read() != 0,
            )
        };
        PENDING.fetch_add(u64::from(pending), Relaxed);
        RESTART.fetch_add(u64::from(restart), Relaxed);
    }

    pub(super) fn asked() {
        ASKED.fetch_add(1, Relaxed);
    }

    pub(super) fn waiting() {
        WAITING.fetch_add(1, Relaxed);
    }

    pub(super) fn held() {
        HELD.fetch_add(1, Relaxed);
    }

    pub(super) fn given(changed: bool) {
        GIVEN.fetch_add(1, Relaxed);
        UNCHANGED.fetch_add(u64::from(!changed), Relaxed);
    }

    /// The report's line: when the update ran or a change of ours waits.
    pub(super) fn report() {
        let take = |c: &AtomicU64| c.swap(0, Relaxed);
        let (calls, asked) = (take(&CALLS), take(&ASKED));
        let (pending, restart) = (take(&PENDING), take(&RESTART));
        let (waiting, held) = (take(&WAITING), take(&HELD));
        let (given, unchanged) = (take(&GIVEN), take(&UNCHANGED));
        let queued = super::QUEUED.load(Relaxed);
        if calls == 0 && given == 0 && !queued {
            return;
        }
        tracing::debug!(
            "settings manager's update since the last report: {calls} calls, at entry the pending flag set in \
             {pending} and the restart flag in {restart}; its condition asked {asked} times, {waiting} with a \
             change of ours waiting, {held} of them held by a flag; {given} sets given ({unchanged} taken as no \
             change); a change of ours waiting now: {}",
            if queued { "yes" } else { "no" }
        );
    }
}

/// Reads a field of a settings block.
///
/// # Safety
/// `block` must be a settings block of [`BLOCK_SIZE`] bytes.
unsafe fn read(block: *const u8, at: usize, kind: Kind) -> f64 {
    // SAFETY: inside the block, by the caller and the table.
    unsafe {
        let p = block.add(at);
        match kind {
            Kind::Bool => f64::from(p.read()),
            Kind::U32 => f64::from(p.cast::<u32>().read_unaligned()),
            Kind::I32 => f64::from(p.cast::<i32>().read_unaligned()),
            Kind::F32 => f64::from(p.cast::<f32>().read_unaligned()),
        }
    }
}

/// Writes a field of a settings block.
///
/// # Safety
/// As [`read`], and the block writable.
unsafe fn write(block: *mut u8, at: usize, kind: Kind, v: f64) {
    // SAFETY: inside the block, by the caller and the table.
    unsafe {
        let p = block.add(at);
        match kind {
            Kind::Bool => p.write(u8::from(v != 0.0)),
            Kind::U32 => p.cast::<u32>().write_unaligned(v as u32),
            Kind::I32 => p.cast::<i32>().write_unaligned(v as i32),
            Kind::F32 => p.cast::<f32>().write_unaligned(v as f32),
        }
    }
}

/// The value an option has in a settings block; `None` for one of the
/// layer's own options.
///
/// # Safety
/// As [`read`].
unsafe fn get(block: *const u8, target: Target) -> Option<f64> {
    // SAFETY: the caller's block; the offsets lie inside it (the table).
    unsafe {
        match target {
            Target::Field { at, kind } => Some(read(block, at, kind)),
            Target::FrameRate { at } => Some(read(block, at, Kind::U32)),
            Target::OutputSize { width_at, height_at } => Some(size(
                read(block, width_at, Kind::U32) as u32,
                read(block, height_at, Kind::U32) as u32,
            )),
            _ => None,
        }
    }
}

/// Puts an option's value into a settings block; nothing for one of the
/// layer's own options.
///
/// # Safety
/// As [`write`].
unsafe fn put(block: *mut u8, target: Target, v: f64) {
    // SAFETY: the caller's block; the offsets lie inside it (the table).
    unsafe {
        match target {
            Target::Field { at, kind } => write(block, at, kind, v),
            // The cap itself is the layer's to hold; never 0 in the field.
            Target::FrameRate { at } => match rate::cap_of(v) {
                0 => {}
                cap => write(block, at, Kind::U32, f64::from(rate_field(cap))),
            },
            Target::OutputSize { width_at, height_at } => {
                let (w, h) = size_of(v);
                write(block, width_at, Kind::U32, f64::from(w));
                write(block, height_at, Kind::U32, f64::from(h));
            }
            _ => {}
        }
    }
}

fn is_draw_scale_controlled(key: &str) -> bool {
    matches!(key, "lod_scale" | "grass_lod" | "small_cull_threshold")
}

/// The draw distance's default: the title's own distances.
const DEFAULT_DRAW_SCALE: f64 = 1.0;

fn draw_scale_value(opts: &[Opt]) -> Option<f64> {
    opts.iter()
        .find(|o| o.def.target == Target::DrawScale)
        .and_then(Opt::written)
        .filter(|&s| (s - DEFAULT_DRAW_SCALE).abs() > 1e-4)
}

fn env_flag_on(raw: Option<&str>) -> bool {
    raw.map(str::trim).is_some_and(|v| {
        v == "1"
            || v.eq_ignore_ascii_case("true")
            || v.eq_ignore_ascii_case("on")
            || v.eq_ignore_ascii_case("yes")
    })
}

fn env_flag_off(raw: Option<&str>) -> bool {
    raw.map(str::trim).is_some_and(|v| {
        v == "0"
            || v.eq_ignore_ascii_case("false")
            || v.eq_ignore_ascii_case("off")
            || v.eq_ignore_ascii_case("no")
    })
}

/// Opt-in clamp for `directional_shadow_quality`: default passes through;
/// `WOOL_SUN_SHADOWS_MEDIUM=1` (or legacy `WOOL_SUN_SHADOWS_ABOVE_MEDIUM=0`) holds at Medium.
fn sun_shadows_clamped(hold_medium: Option<&str>, above_medium: Option<&str>) -> bool {
    env_flag_on(hold_medium) || env_flag_off(above_medium)
}

/// Opt-in clamp for `shadow_soft_shadows`: default passes through;
/// `WOOL_SOFT_SHADOWS_LOW=1` (or legacy `WOOL_SOFT_SHADOWS_ABOVE_LOW=0`) holds at Low.
fn soft_shadows_clamped(hold_low: Option<&str>, above_low: Option<&str>) -> bool {
    env_flag_on(hold_low) || env_flag_off(above_low)
}

/// The trees of a run without the patch: medium at most, for above it they vanish between the
/// mesh and the flat picture. The patch goes in at the start where the file asks for more
/// ([`trees_asked`]), so this is for a title it does not fit.
fn trees_held(key: &str, written: Option<f64>, fixed: bool) -> Option<f64> {
    (is_trees(key) && !fixed).then_some(written?).filter(|&w| w >= TREES_ABOVE).map(|_| 1.0)
}

/// Beer RR: an armed boot holds the reflection quality at Ultra. The raw rays do not go by it:
/// they get their full grid from the patched rows of the light quality. In this title the field is
/// the size of the reflections' map, and Ultra does what Medium does (`wool_game::settings::RETIRED`):
/// what does not take rays gets the larger map with every choice. Adapted from LMB v0.8.1 (Beer, GPL-3.0-or-later).
fn raw_reflections_held(key: &str, armed: bool) -> bool {
    armed && key == "reflection_quality"
}

/// The title's own sharpness of textures by hand is left out where our upscalers work
/// (`left_out`, `wool_gpu::dlss::leaves_out_mip_bias`); a value the player gave stays.
fn title_mip_bias_left_out(key: &str, written: Option<f64>, title: Option<f64>, left_out: impl Fn() -> bool) -> bool {
    key == "manual_mip_bias" && written.is_none() && title.is_some_and(|t| t < 0.0) && left_out()
}

/// What goes into the title's block in place of `written`, the player's (or none), where that would
/// not do. Whatever the menus offer takes effect, and a console's own value is left as it is; the
/// exceptions are here and nowhere else:
/// - with our upscalers (`external`): the title's texture bias by hand is left out, its
///   anti-aliasing stays on (its jitter goes with it), and the fog keeps the title's limit, for
///   without it it lies beside the walls indoors. The menu says so at the last two rows;
/// - the cap on finer texture levels in a frame goes by the card's memory ([`tex_upgrades`]),
///   where the player gave none;
/// - Beer RR's reflection level, only where that is armed;
/// - trees, where their patch does not fit ([`trees_held`]);
/// - `WOOL_SUN_SHADOWS_MEDIUM=1` and `WOOL_SOFT_SHADOWS_LOW=1`, which are off.
fn floor(key: &str, written: Option<f64>, title: Option<f64>, external: bool) -> Option<f64> {
    if title_mip_bias_left_out(key, written, title, || wool_gpu::dlss::leaves_out_mip_bias(external)) {
        static SAID: std::sync::Once = std::sync::Once::new();
        SAID.call_once(|| {
            tracing::info!(title, "settings: manual_mip_bias held at 0 under our upscalers (WOOL_TITLE_MIP_BIAS=1 keeps the title's)")
        });
        return Some(0.0);
    }
    if let Some(step) = tex_upgrades::floor(key, written, title) {
        return Some(step);
    }
    if raw_reflections_held(key, crate::rrtitle::armed()) {
        static SAID: std::sync::Once = std::sync::Once::new();
        SAID.call_once(|| tracing::info!("settings: reflection_quality held at Ultra (the larger map, as from Medium up) while Max Ray Tracing runs"));
        return Some(3.0);
    }
    if let Some(v) = trees_held(key, written, TREES_FIXED.load(Ordering::Acquire)) {
        static SAID: std::sync::Once = std::sync::Once::new();
        SAID.call_once(|| println!("settings       {key} held at medium: trees vanish above it without the patch, which is not in this run"));
        return Some(v);
    }
    match (key, written) {
        ("taa", Some(0.0)) if wool_gpu::dlss::requires_jitter(external) => return Some(1.0),
        (FOG_FULL, Some(v)) if external && v > 0.0 => return Some(0.0),
        _ => {}
    }
    asked_shadow_clamp(key, written, title)
}

/// The fog without the title's limit on its resolution.
pub(super) const FOG_FULL: &str = "volumetrics_raymarch_resolution_unclamped";

/// The options of the title's whose value goes by the upscaler ([`floor`]).
pub(super) const BY_UPSCALER: [&str; 3] = ["taa", "manual_mip_bias", FOG_FULL];

/// Whether an upscaler of ours works with the options as they stand (`Opt::running`).
fn upscaler_ours(opts: &[Opt]) -> bool {
    let asked = opts.iter().find(|o| o.def.target == Target::Upscaler).and_then(Opt::written);
    wool_gpu::dlss::external_for(asked.map(|v| v as u32))
}

/// The two clamps of the shadows by their variables, both off unless asked for.
fn asked_shadow_clamp(key: &str, written: Option<f64>, title: Option<f64>) -> Option<f64> {
    static ASKED: OnceLock<(bool, bool)> = OnceLock::new();
    let var = |name: &str| std::env::var(name).ok();
    let &(sun, soft) = ASKED.get_or_init(|| {
        (
            sun_shadows_clamped(var("WOOL_SUN_SHADOWS_MEDIUM").as_deref(), var("WOOL_SUN_SHADOWS_ABOVE_MEDIUM").as_deref()),
            soft_shadows_clamped(var("WOOL_SOFT_SHADOWS_LOW").as_deref(), var("WOOL_SOFT_SHADOWS_ABOVE_LOW").as_deref()),
        )
    });
    clamp_shadow(key, written, title, sun, soft)
}

fn clamp_shadow(key: &str, written: Option<f64>, title: Option<f64>, sun: bool, soft: bool) -> Option<f64> {
    let most = match key {
        "directional_shadow_quality" if sun => 1.0,
        "shadow_soft_shadows" if soft => 0.0,
        _ => return written,
    };
    if written.or(title).is_some_and(|v| v > most) { Some(most) } else { written }
}

/// Forces the title's `async_compute_enabled` settings field (`+0x4f0`) to off
/// whenever `subrender` expands recording workers past 5 and patches
/// `g_rdev_async_compute_enabled_q = 0`. Keeps both switches synchronized so
/// the title cannot re-enable async-compute contexts on top of >5 workers and
/// overflow its 12 context slots (which drops RT BLAS instances).
static FORCE_ASYNC_COMPUTE_OFF: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Called by `apps/wool::subrender` after it expands recording workers past 5
/// and patches the title's internal async-compute switch off.
pub fn force_async_compute_off() {
    FORCE_ASYNC_COMPUTE_OFF.store(true, Ordering::Release);
}

fn effective_block_value_with(
    key: &str,
    explicit: Option<f64>,
    title: Option<f64>,
    force_async_off: bool,
    external: bool,
) -> Option<f64> {
    if key == "async_compute_enabled" && force_async_off {
        return Some(0.0);
    }
    floor(key, explicit, title, external)
}

/// What this run writes for option `key` (none: the title's own stays), with
/// an upscaler of ours at work or not (`external`).
fn effective_block_value(key: &str, explicit: Option<f64>, title: Option<f64>, external: bool) -> Option<f64> {
    effective_block_value_with(key, explicit, title, FORCE_ASYNC_COMPUTE_OFF.load(Ordering::Acquire), external)
}

/// The address of the title's world level of detail scale
/// (`wool_game::hooks::Hooks::lod_scale`; 0: not known), and the scale it is
/// held at, as an `f32`'s bits (0: the title's own, left alone).
static LOD_SCALE_AT: AtomicUsize = AtomicUsize::new(0);
static LOD_SCALE: AtomicU32 = AtomicU32::new(0);
/// The scale we last put there, and the title's own it stands for (`f32` bits; 0: none).
static LOD_SCALE_PUT: AtomicU32 = AtomicU32::new(0);
static LOD_SCALE_OWN: AtomicU32 = AtomicU32::new(0);

/// The title's world level of detail scale is at `at`, a mapped `f32` of its
/// image: [`hold_lod_scale`] may write it.
pub fn lod_scale_at(at: usize) {
    LOD_SCALE_AT.store(at, Ordering::Release);
}

/// `base` by the draw distance `scale`, as [`apply_draw_scale`] has it.
fn scaled_lod(base: f64, scale: f64) -> f64 {
    if base > 0.0 { (base * scale).clamp(0.15, 4.0) } else { base }
}

/// The object detail distance our settings ask for: `lod_scale` where it is
/// written, else the title's by the draw distance. `None`: the title's own.
fn lod_scale_wanted(opts: &[Opt], draw_scale: Option<f64>) -> Option<f64> {
    let o = opts.iter().find(|o| o.def.key == "lod_scale")?;
    o.written().or_else(|| Some(scaled_lod(o.title.filter(|&t| t > 0.0)?, draw_scale?)))
}

/// What stands in the title's scale: `now` there, ours `put` last, the title's own `own` it
/// stands for and `want` asked for (`f32` bits; 0: none). The scale to write, and the title's
/// own from here on: ours over the title's, and the title's own once nothing is asked any more.
fn lod_scale_step(want: u32, now: u32, put: u32, own: u32) -> (Option<u32>, u32) {
    let own = if now != 0 && now != put { now } else { own };
    if want != 0 {
        ((now != want).then_some(want), own)
    } else {
        ((put != 0 && now == put && own != 0 && own != now).then_some(own), own)
    }
}

/// Puts our object detail distance back where the title has put its own over
/// it: its settings block alone does not keep it (`Hooks::lod_scale`), and up to
/// 0.6 test 1 the draw distance moved the grass and nothing else. Every frame,
/// before the title divides its distances by it. Held as LMB v0.8.1
/// does (GPL-3.0-or-later).
fn hold_lod_scale() {
    let want = LOD_SCALE.load(Ordering::Relaxed);
    let put = LOD_SCALE_PUT.load(Ordering::Relaxed);
    let at = LOD_SCALE_AT.load(Ordering::Acquire);
    if (want == 0 && put == 0) || at == 0 {
        return;
    }
    let at = at as *mut u32;
    // SAFETY: the title's own aligned `f32` ([`lod_scale_at`]), which it reads and
    // writes whole.
    let now = unsafe { at.read_volatile() };
    let (write, own) = lod_scale_step(want, now, put, LOD_SCALE_OWN.load(Ordering::Relaxed));
    LOD_SCALE_OWN.store(own, Ordering::Relaxed);
    if let Some(back) = write {
        // SAFETY: as above.
        unsafe { at.write_volatile(back) };
        static SAID: AtomicU32 = AtomicU32::new(0);
        if SAID.fetch_add(1, Ordering::Relaxed) < 8 {
            tracing::info!(
                scale = f32::from_bits(back),
                was = f32::from_bits(now),
                "settings: the object detail distance is put back over what stood there"
            );
        }
    }
    LOD_SCALE_PUT.store(want, Ordering::Relaxed);
}

/// Scales un-overridden draw-distance fields (`lod_scale`, `grass_lod`,
/// and inverse `small_cull_threshold` for `< 1.0`) from their captured base `o.title`,
/// or restores `o.title` when `scale` is `None`.
///
/// # Safety
/// `block` must be a writable settings block of [`BLOCK_SIZE`] bytes.
unsafe fn apply_draw_scale(block: *mut u8, opts: &[Opt], scale: Option<f64>) {
    for o in opts {
        if !is_draw_scale_controlled(o.def.key) || o.written().is_some() {
            continue;
        }
        let Some(base) = o.title else {
            continue;
        };
        let val = match scale {
            None => base,
            Some(s) => match o.def.key {
                "lod_scale" => scaled_lod(base, s),
                "grass_lod" => {
                    if base > 0.0 {
                        (base * s).clamp(0.10, 4.0)
                    } else {
                        base
                    }
                }
                "small_cull_threshold" => {
                    if s < 1.0 {
                        if base > 0.0 {
                            (base / s).min(4.0)
                        } else {
                            ((1.0 - s) * 2.5).clamp(0.0, 4.0)
                        }
                    } else {
                        base
                    }
                }
                _ => base,
            },
        };
        // SAFETY: `o.def.target` is a valid `Target::Field` within `BLOCK_SIZE` bytes of `block`.
        unsafe { put(block, o.def.target, val) };
    }
}

/// At the entry of `frame_settings_mgr_apply(manager, block, flag)`: our
/// values into `block`, which the title is about to make current; the
/// title's own values read from it first where ours are not in it.
///
/// # Safety
/// `block` must be the title's settings block, [`BLOCK_SIZE`] bytes,
/// writable, and not read by another thread meanwhile.
pub unsafe fn applying(block: *mut u8) {
    // Vibration & Haptics Strength, confirmed at all 11 positions in
    // 1.0.2.1. The title copies this u32 at +0x1d708fe. Observe it even
    // when no launcher settings override is active.
    // SAFETY: block is BLOCK_SIZE bytes and contains this field at +0x230.
    let strength = unsafe { block.add(0x230).cast::<u32>().read_unaligned() };
    crate::modules::gameinput::set_feedback_strength(strength);
    let mut guard = state();
    let Some(s) = guard.as_mut() else { return };
    let first = !s.applied;
    s.applied = true;
    // SAFETY: the caller's block, before any value of ours goes in.
    unsafe { preset::applying(block, &s.opts) };
    let draw_scale = draw_scale_value(&s.opts);
    let external = upscaler_ours(&s.opts);
    let mut ours = Vec::new();
    let mut own = Vec::new();
    for o in &mut s.opts {
        // SAFETY: the caller's block.
        let Some(was) = (unsafe { get(block, o.def.target) }) else {
            continue;
        };
        // Never remember the one-frame refresh as the title's default.
        // A genuine change by the title still wins, including during the step.
        let was = if o.def.key == "hdr_black_level" {
            let step = HDR_STEP.load(Ordering::Acquire);
            hdr_title_level(was, step, STEP_FROM.load(Ordering::Relaxed))
        } else {
            was
        };
        if first {
            own.push((o.def.key, o.number(was)));
        }
        // A step of ours found back is not the title's own cap: that one goes back in.
        let back = o.title.filter(|_| tex_upgrades::ours(o.def.key, was, o.title));
        let was = back.unwrap_or(was);
        let explicit = o.written();
        let update_title = first
            || o.title.is_none()
            || (explicit.is_none()
                && !(draw_scale.is_some() && is_draw_scale_controlled(o.def.key))
                && effective_block_value(o.def.key, None, o.title, external).is_none());
        if update_title {
            o.title = Some(was);
        }
        if let Some(v) = effective_block_value(o.def.key, explicit, o.title, external).or(back) {
            // SAFETY: as above, and writable (the caller).
            unsafe { put(block, o.def.target, v) };
            if first {
                ours.push(format!(
                    "{} {} (the title's {})",
                    o.def.key,
                    o.number(v),
                    o.number(was)
                ));
            }
            if matches!(o.def.target, Target::FrameRate { .. }) {
                // SAFETY: the caller's block.
                let given = unsafe { get(block, o.def.target) }.unwrap_or(was);
                if given != was {
                    println!(
                        "frame rate     a cap of {}: the title's own field made {given}, it held {was}{}",
                        rate::said(v),
                        match (&o.env, o.running) {
                            (Some(_), _) => " (WOOL_FRAME_RATE)",
                            (None, Some(_)) => "",
                            (None, None) => " (the layer's default)",
                        }
                    );
                }
            }
        }
    }
    // Frames are paced to the cap from here on, as the title's game clocks
    // take their least step from its field, whatever interval the title
    // asks for (`wool_gpu::frame`).
    rate::pace(&s.opts);
    note_frame_cap(&s.opts);
    let lod_scale = lod_scale_wanted(&s.opts, draw_scale).map_or(0, |v| (v as f32).to_bits());
    LOD_SCALE.store(lod_scale, Ordering::Relaxed);
    if let Some(scale) = draw_scale {
        // SAFETY: `block` is writable (`BLOCK_SIZE` bytes) per caller contract.
        unsafe { apply_draw_scale(block, &s.opts, Some(scale)) };
        if first {
            ours.push(format!("draw_scale {}%", (scale * 100.0).round() as u32));
        }
    }
    // SAFETY: the caller's block, writable.
    unsafe { ui_layout(block, first) };
    if HDR_STEP.load(Ordering::Acquire) == STEP_GIVEN {
        if let Some(at) = black_level_at() {
            // SAFETY: the caller's block, writable; a field of the table.
            let level = unsafe { read(block, at, Kind::U32) as u32 };
            let from = STEP_FROM.load(Ordering::Relaxed);
            if let Some(to) = keep_hdr_step(level, from) {
                // The apply of our step: our own black level, if set, would undo it.
                // SAFETY: the caller's block, writable; a field of the table.
                unsafe { write(block, at, Kind::U32, f64::from(to)) };
                HDR_STEP.store(STEP_BACK, Ordering::Release);
            } else {
                HDR_STEP.store(STEP_DONE, Ordering::Release);
                println!(
                    "settings       HDR refresh left the title's changed black level ({level}) alone"
                );
            }
        } else {
            HDR_STEP.store(STEP_DONE, Ordering::Release);
        }
    }
    if first {
        println!(
            "settings       the title's first settings apply: {}",
            if ours.is_empty() {
                "nothing of ours in it".to_owned()
            } else {
                format!("ours put in: {}", ours.join(", "))
            }
        );
        println!("{}", title_values_line(&own));
    }
}

/// The line of the title's own value of every option at its first apply,
/// `key=value` in the options' order, for a launcher to show as "the
/// game's value". The separator is `", "`; a choice word may hold spaces
/// ("ultra performance") but none holds the separator, so a reader splits
/// on it.
fn title_values_line(pairs: &[(&str, String)]) -> String {
    let list: Vec<String> = pairs.iter().map(|(k, v)| format!("{k}={v}")).collect();
    format!("settings       the title's own values: {}", list.join(", "))
}

/// The output this run's first settings apply made current.
struct RunOutput {
    /// The size the title makes its targets at, once (`(0, 0)` before it).
    size: (u32, u32),
    /// Whether that is the listed size put in place of one the title does
    /// not list ([`settle_output`]): kept so at every apply.
    fell_back: bool,
}

static RUN_OUTPUT: std::sync::Mutex<RunOutput> = std::sync::Mutex::new(RunOutput {
    size: (0, 0),
    fell_back: false,
});

/// The run's output size in `block` (its width and height at `at`): read at
/// the first apply into `run`. A size the title does not list (16:10: asked
/// for, or saved from a run that had `wool-ultrawide`'s any-resolution
/// patches) without such patches in (`patched`, asked then: none asked
/// for, or they declined) would leave the title on one of its own modes
/// while the budget was sized for this one, so the listed size inside it
/// takes its place; the budget follows (`ON_OUTPUT`). That stays so at every
/// later apply, which would otherwise put the environment's size back
/// (`applying`) for the next frame reset to build its targets at.
///
/// # Safety
/// `block` must be a writable settings block of [`BLOCK_SIZE`] bytes.
unsafe fn settle_output(
    block: *mut u8,
    (width_at, height_at): (usize, usize),
    first: bool,
    run: &mut RunOutput,
    patched: impl FnOnce() -> bool,
) {
    // SAFETY: inside the block (the table), by the caller.
    unsafe {
        if first {
            run.size = (
                read(block, width_at, Kind::U32) as u32,
                read(block, height_at, Kind::U32) as u32,
            );
            let (w, h) = run.size;
            if w != 0 && h != 0 && !wool_game::settings::title_lists(w, h) && !patched() {
                let (lw, lh) = listed_within(w, h);
                println!(
                    "ui layout      output {w}x{h} is not one of the title's sizes and no any-resolution patches are in (see the uw: lines): {lw}x{lh}"
                );
                run.size = (lw, lh);
                run.fell_back = true;
            }
        }
        if run.fell_back {
            write(block, width_at, Kind::U32, f64::from(run.size.0));
            write(block, height_at, Kind::U32, f64::from(run.size.1));
        }
    }
}

/// Called once with the run's output size at the first settings apply,
/// before the title makes its back buffers ([`on_output`]).
static ON_OUTPUT: std::sync::OnceLock<Box<dyn Fn(u32, u32) + Send + Sync>> = std::sync::OnceLock::new();

/// `f` is called once with the run's output size, at the title's first
/// settings apply: the size whichever way it was chosen (the environment,
/// or the title's own saved one), for what must be sized from it
/// before the title makes its back buffers (`apps/wool` hooks'
/// `backbuffer_budget`).
pub fn on_output(f: impl Fn(u32, u32) + Send + Sync + 'static) {
    let _ = ON_OUTPUT.set(Box::new(f));
}

/// Whether `wool-ultrawide`'s any-resolution patches are in the title this
/// run (`apps/wool` mods, before the title starts, give the question;
/// [`ui_layout`] asks it once, at the first settings apply): only then does
/// the title take an output size it does not list.
static ANY_SIZE: std::sync::OnceLock<Box<dyn Fn() -> bool + Send + Sync>> =
    std::sync::OnceLock::new();

/// Gives [`ANY_SIZE`]'s question: `patched` answers whether the
/// any-resolution patches are in, and from then on that they stay as they
/// are (`wool_ultrawide::settle`).
pub fn any_size_patches(patched: impl Fn() -> bool + Send + Sync + 'static) {
    let _ = ANY_SIZE.set(Box::new(patched));
}

fn any_size() -> bool {
    ANY_SIZE.get().is_some_and(|patched| patched())
}

/// An output wider than 16:9 and the size of the UI plane its patches lay the
/// interface out at ([`interface_plane`]).
static WIDE_PLANE: OnceLock<((u32, u32), (u32, u32))> = OnceLock::new();

/// `wool-ultrawide` has patched the title's pause map for a UI plane of `plane`
/// at `output`, so [`ui_layout`] has to give it one. Without this the plane
/// stays 3840x2160.
pub fn interface_plane(output: (u32, u32), plane: (u32, u32)) {
    let _ = WIDE_PLANE.set((output, plane));
}

/// The UI plane's size for the run's output: the one asked for only at the very
/// output it was asked for, with the patches in.
fn plane_size(run: (u32, u32), wide: Option<((u32, u32), (u32, u32))>, patched: impl FnOnce() -> bool) -> (u32, u32) {
    match wide {
        Some((output, plane)) if output == run && patched() => plane,
        _ => (3840, 2160),
    }
}

/// The largest of the title's own sizes inside `w` x `h` (the smallest of
/// them when none fits).
fn listed_within(w: u32, h: u32) -> (u32, u32) {
    wool_game::settings::TITLE_SIZES
        .iter()
        .copied()
        .filter(|&(lw, lh)| lw <= w && lh <= h)
        .max_by_key(|&(lw, lh)| u64::from(lw) * u64::from(lh))
        .unwrap_or((1280, 720))
}

/// `WOOL_UI_PLANE_4K` (off unless asked for): the title's UI plane at a 4K
/// output too, as at every other; `1` always, `auto` where something asked for
/// at the start needs it (`wool_gpu::dlssfg::takes_the_interface_along`). The
/// interface is then no part of the picture that neural rendering works on
/// and frame generation moves, and frame warp, which leaves a picture with
/// the interface in it alone, works. The layer lays it over that picture
/// instead of the title, under HDR10 as `wool_gpu` planes' `in_light` says.
///
/// Settled when it is first asked: the title makes its back buffers once, so
/// what the menu switches on later finds the interface where it is then.
pub fn ui_plane_at_4k() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let asked = std::env::var("WOOL_UI_PLANE_4K").ok();
        let on = ui_plane_asked(asked.as_deref(), wool_gpu::dlssfg::takes_the_interface_along);
        if let Some(asked) = asked {
            tracing::info!(on, asked, "ui layout: the title's UI plane at a 4K output");
        }
        on
    })
}

fn ui_plane_asked(value: Option<&str>, needed: impl FnOnce() -> bool) -> bool {
    match value {
        Some(v) if v.trim().eq_ignore_ascii_case("auto") => needed(),
        _ => env_flag_on(value),
    }
}

/// Whether the block the title's back buffers are carved from has room for
/// its UI plane at a 4K output too ([`ui_room_at_4k`]).
static UI_ROOM_4K: AtomicBool = AtomicBool::new(false);

/// `apps/wool` hooks' `patch_backbuffer_budget` made that block for a 4K
/// output with the UI plane. The title stops at one that is not of the size
/// its buffers need, so without this the plane stays off.
pub fn ui_room_at_4k() {
    UI_ROOM_4K.store(true, Ordering::Release);
}

/// Retail b99f876b: the UI plane (the video settings' `uiOverlay` +0x638 and
/// `uiResolution` +0x63C, +0x640). With it on, the title makes a second set
/// of back buffers at that size, draws its interface into it and hands both
/// planes over (`wool_gpu` planes stretches each over the window). With an
/// output other than 4K it is on at 4K, as the back-buffer budget sized for
/// that output expects (`apps/wool` hooks' `backbuffer_budget`), also for a
/// size the title does not list (16:10): `wool-ultrawide` reads this layer's
/// detour of the settings apply as a host with a UI plane of its own, and
/// maps its UI from that size. Wider than 16:9 the plane has the shape of the
/// output ([`interface_plane`]), or what is drawn into it is stretched sideways
/// over the screen, the pause map's marks among it. At 4K it is
/// off, as the stock budget expects (a flag the title saved from a run at
/// another size would otherwise stay on), unless [`ui_plane_at_4k`] has it
/// on. The size is the run's, from its
/// first apply: the title makes its back buffers once.
///
/// # Safety
/// `block` must be the title's settings block, writable.
unsafe fn ui_layout(block: *mut u8, first: bool) {
    let Some((width_at, height_at)) = SETTINGS.iter().find_map(|d| match d.target {
        Target::OutputSize { width_at, height_at } => Some((width_at, height_at)),
        _ => None,
    }) else {
        return;
    };
    let mut guard = RUN_OUTPUT.lock().unwrap_or_else(|e| e.into_inner());
    // SAFETY: inside the block (the table), by the caller.
    unsafe {
        settle_output(block, (width_at, height_at), first, &mut guard, any_size);
        let run = &guard.size;
        if first {
            println!(
                "ui layout      output {}x{}; the title's UI plane as it came: on {}, {}x{}",
                run.0,
                run.1,
                read(block, 0x638, Kind::Bool),
                read(block, 0x63C, Kind::U32),
                read(block, 0x640, Kind::U32)
            );
            if let Some(f) = ON_OUTPUT.get() {
                f(run.0, run.1);
            }
        }
        match *run {
            (0, _) | (_, 0) => {}
            (3840, 2160) if !(ui_plane_at_4k() && UI_ROOM_4K.load(Ordering::Acquire)) => {
                write(block, 0x638, Kind::Bool, 0.0);
            }
            _ => {
                write(block, 0x638, Kind::Bool, 1.0);
                let wide = WIDE_PLANE.get().copied();
                let (w, h) = plane_size(*run, wide, any_size);
                if first && wide.is_some() {
                    tracing::info!("ui layout: the interface's plane is {w}x{h} for a {}x{} output", run.0, run.1);
                }
                write(block, 0x63C, Kind::U32, f64::from(w));
                write(block, 0x640, Kind::U32, f64::from(h));
            }
        }
    }
}

/// At the entry of `frame_settings_mgr_update(manager)`, in a diagnostics
/// build: counted.
///
/// # Safety
/// `manager` must be the title's settings manager.
#[cfg(feature = "diagnostics")]
pub unsafe fn updating(manager: usize) {
    // SAFETY: the caller's.
    unsafe { count::entered(manager) };
}

/// At the entry of `frame_settings_mgr_needs_update(manager)`: a change
/// waiting to take effect in this run goes to the manager's set in a copy
/// of its current block, unless the manager holds a pending or a
/// restart-pending block of its own (then at a later frame).
///
/// The place is the title's: the manager's update is a node of a job
/// graph the title begins every frame, and this function is the node's
/// condition. With the settings file idle and nothing pending it answers
/// no and the update is not entered, which is every frame of the world;
/// the update itself is no place to hand a change over. The condition is
/// asked every frame, after the frame before's run of the graph was waited
/// for and before this one's update can be queued, so the set races with
/// no update, and its answer then has the pending flag the set raised:
/// the update commits the change in the same frame. A change of the
/// restart list needs no update (`wool_game::settings::When::Reset`).
///
/// # Safety
/// `manager` must be the title's settings manager, at the entry of its
/// update's condition.
pub unsafe fn asking(manager: usize) {
    hold_lod_scale();
    #[cfg(feature = "diagnostics")]
    count::asked();
    if HDR_STEP.load(Ordering::Acquire) != STEP_DONE {
        // SAFETY: the caller's.
        unsafe { hdr_step(manager) };
    }
    if tex_upgrades::turns() {
        give_again(tex_upgrades::KEY);
    }
    let queued = QUEUED.load(Ordering::Acquire);
    if !queued && !GIVEN.load(Ordering::Acquire) {
        return;
    }
    #[cfg(feature = "diagnostics")]
    if queued {
        count::waiting();
    }
    let mut guard = state();
    let Some(s) = guard.as_mut() else { return };
    let Some(m) = s.manager else { return };
    // SAFETY: the manager's flag bytes (the caller; offsets of the table).
    let busy = unsafe {
        ((manager + m.pending_flag_at) as *const u8).read() != 0
            || ((manager + m.restart_flag_at) as *const u8).read() != 0
    };
    if busy {
        #[cfg(feature = "diagnostics")]
        if queued {
            count::held();
        }
        return;
    }
    GIVEN.store(false, Ordering::Release);
    if !queued {
        return;
    }
    // Aligned as the title's own blocks; a copy the title only reads.
    let mut copy = vec![0u128; BLOCK_SIZE.div_ceil(16)];
    let block = copy.as_mut_ptr().cast::<u8>();
    // SAFETY: the manager's current block, BLOCK_SIZE bytes; written only
    // on this thread (by the apply).
    unsafe {
        std::ptr::copy_nonoverlapping((manager + m.current_at) as *const u8, block, BLOCK_SIZE)
    };
    // SAFETY: our copy, BLOCK_SIZE bytes.
    let (given, own) = unsafe { take_queued(&mut s.opts, block) };
    note_frame_cap(&s.opts);
    GIVEN.store(!given.is_empty(), Ordering::Release);
    QUEUED.store(false, Ordering::Release);
    drop(guard);
    if given.is_empty() {
        for (target, value) in own {
            ours(target, value);
        }
        return;
    }
    // SAFETY: the caller's manager and our aligned copy of its block.
    let changed = unsafe { give(manager, m, block) };
    // The layer's own of the same leaving of the menu, right after: the frame
    // reset the set asked for begins at the end of a frame not begun yet, and
    // takes them too.
    for (target, value) in own {
        ours(target, value);
    }
    #[cfg(feature = "diagnostics")]
    count::given(changed);
    // Between two caps above 60 the title's field stays the same: no apply
    // comes, and the pacer takes the cap here.
    if !changed
        && let Some(s) = state().as_ref()
    {
        rate::pace(&s.opts);
    }
    println!(
        "settings       given at once to the title's settings manager ({}): {}{}",
        thread(),
        given.join(", "),
        if changed { "" } else { "; it took no change" }
    );
    drop(copy);
}

/// Queues `key` to be given to the title again, a value of ours for it having moved. One the player
/// gave stands, and a change already waiting carries the new value.
fn give_again(key: &str) {
    let mut guard = state();
    let Some(s) = guard.as_mut() else { return };
    let Some(o) = s.opts.iter_mut().find(|o| o.def.key == key) else { return };
    if o.asks_again() {
        QUEUED.store(true, Ordering::Release);
    }
}

/// The changes waiting for the settings manager, all of them: the title's into
/// `block`, and what they are for the log; the layer's own, to be asked for with
/// them ([`ours`]).
///
/// # Safety
/// As [`put`].
#[allow(clippy::type_complexity)]
unsafe fn take_queued(opts: &mut [Opt], block: *mut u8) -> (Vec<String>, Vec<(Target, Option<f64>)>) {
    let (mut given, mut own) = (Vec::new(), Vec::new());
    let mut distance = false;
    let mut taken = vec![false; opts.len()];
    // All as they will run first: some go by the upscaler.
    for (o, taken) in opts.iter_mut().zip(&mut taken) {
        if let Some(pick) = o.queued.take() {
            o.running = pick;
            *taken = true;
        }
    }
    let external = upscaler_ours(opts);
    for (o, _) in opts.iter().zip(taken).filter(|(_, taken)| *taken) {
        let pick = o.running;
        distance |= o.def.target == Target::DrawScale || is_draw_scale_controlled(o.def.key);
        if o.def.target == Target::DrawScale {
            given.push(format!("draw_scale={}", o.text(pick)));
        } else if !o.def.target.in_block() {
            own.push((o.def.target, pick.map(|i| o.def.choices[i].value)));
        } else if let Some(v) = effective_block_value(o.def.key, o.written(), o.title, external).or(o.title) {
            // SAFETY: the caller's block.
            unsafe { put(block, o.def.target, v) };
            given.push(format!("{}={}", o.def.key, o.number(v)));
        }
    }
    // Last: the draw distance goes into the fields its own options leave alone.
    if distance {
        // SAFETY: as above.
        unsafe { apply_draw_scale(block, opts, draw_scale_value(opts)) };
    }
    (given, own)
}

/// Give the manager a settings block. Its set method copies the block
/// into pending storage and returns the change bit.
///
/// # Safety
/// As [`asking`]. `m` must describe this manager and `block` must point to
/// an aligned, readable copy of its current settings with our changes.
unsafe fn give(manager: usize, m: &SettingsManager, block: *const u8) -> bool {
    // SAFETY: the manager and vtable slot match the caller's build.
    unsafe {
        let vtable = *(manager as *const usize);
        let set: extern "system" fn(usize, usize) -> u8 =
            std::mem::transmute(*((vtable + m.set_slot) as *const usize));
        set(manager, block as usize) & 1 != 0
    }
}

/// Where the one-frame step of the title's HDR black level stands
/// ([`hdr_step`]).
static HDR_STEP: AtomicU8 = AtomicU8::new(STEP_WAITING);
/// For the world to draw.
const STEP_WAITING: u8 = 0;
/// Given with the level one step off; [`applying`] keeps the step.
const STEP_GIVEN: u8 = 1;
/// Applied; the level goes back at the next frame.
const STEP_BACK: u8 = 2;
const STEP_DONE: u8 = 3;
/// The black level the step went from.
static STEP_FROM: AtomicU32 = AtomicU32::new(0);

#[derive(Debug, PartialEq, Eq)]
enum PendingHdrStep {
    Applied,
    Restore(u32),
    Changed(u32),
    NotApplied(u32),
}

fn pending_hdr_step(step: u8, level: u32, from: u32) -> PendingHdrStep {
    let to = stepped(from);
    match (step, level) {
        (STEP_GIVEN, level) if level == to => PendingHdrStep::Applied,
        (STEP_GIVEN, level) if level == from => PendingHdrStep::NotApplied(level),
        (STEP_GIVEN, level) => PendingHdrStep::Changed(level),
        (STEP_BACK, level) if level == to => PendingHdrStep::Restore(from),
        (STEP_BACK, level) => PendingHdrStep::Changed(level),
        _ => PendingHdrStep::NotApplied(level),
    }
}

fn keep_hdr_step(level: u32, from: u32) -> Option<u32> {
    let to = stepped(from);
    (level == from || level == to).then_some(to)
}

fn hdr_title_level(was: f64, step: u8, from: u32) -> f64 {
    if matches!(step, STEP_GIVEN | STEP_BACK) && was == f64::from(stepped(from)) {
        f64::from(from)
    } else {
        was
    }
}

fn parse_hdr_refresh(value: &str) -> bool {
    !matches!(value.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no")
}

fn hdr_refresh_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| {
        let enabled = std::env::var("WOOL_HDR_REFRESH").map_or(true, |v| parse_hdr_refresh(&v));
        if !enabled {
            println!("settings       startup HDR refresh disabled by WOOL_HDR_REFRESH");
        }
        enabled
    })
}

#[derive(Debug, PartialEq, Eq)]
enum HdrStartup {
    Unavailable,
    Wait,
    Ready,
}

fn hdr_startup(available: bool, active: bool) -> HdrStartup {
    if !available {
        HdrStartup::Unavailable
    } else if !active {
        HdrStartup::Wait
    } else {
        HdrStartup::Ready
    }
}

/// Startup workaround for intermittent dim HDR. The display query is cached,
/// but the title sometimes misses its first HDR settings apply. Replace this
/// step once the renderer's initialization or listener ordering is understood.
/// Setting unchanged values has no effect. After two seconds of world draws,
/// change black level for one frame, then restore it even if HDR goes inactive.
/// `WOOL_HDR_REFRESH=0` disables the workaround for diagnosis.
///
/// # Safety
/// As [`asking`].
unsafe fn hdr_step(manager: usize) {
    let step = HDR_STEP.load(Ordering::Acquire);
    if step == STEP_DONE {
        return;
    }
    if step == STEP_WAITING {
        // The title's display info includes the HDR opt-in and turns empty once
        // the swap chain refused HDR10, so this does not wait for good.
        // Swap-chain activity can change on resize or Alt+Enter.
        let available = hdr_refresh_enabled() && wool_gpu::hdr::title_display_info().is_some();
        match hdr_startup(available, wool_gpu::hdr::hdr_active()) {
            HdrStartup::Unavailable => {
                HDR_STEP.store(STEP_DONE, Ordering::Release);
                return;
            }
            HdrStartup::Wait => return,
            HdrStartup::Ready if !world_drawn() => return,
            HdrStartup::Ready => {}
        }
    }
    let Some(at) = black_level_at() else {
        HDR_STEP.store(STEP_DONE, Ordering::Release);
        return;
    };
    let Some(m) = state().as_ref().and_then(|s| s.manager) else {
        return;
    };
    // SAFETY: the manager's flag bytes (the caller; offsets of the table).
    let busy = unsafe {
        ((manager + m.pending_flag_at) as *const u8).read() != 0
            || ((manager + m.restart_flag_at) as *const u8).read() != 0
    };
    if busy {
        return;
    }
    let mut copy = vec![0u128; BLOCK_SIZE.div_ceil(16)];
    let block = copy.as_mut_ptr().cast::<u8>();
    // SAFETY: the manager's current block, BLOCK_SIZE bytes, as in `asking`.
    unsafe {
        std::ptr::copy_nonoverlapping((manager + m.current_at) as *const u8, block, BLOCK_SIZE)
    };
    // SAFETY: our copy.
    let level = unsafe { read(block, at, Kind::U32) } as u32;
    let from = STEP_FROM.load(Ordering::Relaxed);
    let to = if step == STEP_WAITING {
        STEP_FROM.store(level, Ordering::Relaxed);
        HDR_STEP.store(STEP_GIVEN, Ordering::Release);
        stepped(level)
    } else {
        match pending_hdr_step(step, level, from) {
            PendingHdrStep::Applied => {
                // The apply hook did not run, but the title now holds our
                // temporary value. Restore it on the next settings pass.
                HDR_STEP.store(STEP_BACK, Ordering::Release);
                println!(
                    "settings       HDR refresh apply was observed; restoring on the next pass"
                );
                return;
            }
            PendingHdrStep::Restore(value) => {
                HDR_STEP.store(STEP_DONE, Ordering::Release);
                value
            }
            PendingHdrStep::Changed(value) => {
                HDR_STEP.store(STEP_DONE, Ordering::Release);
                println!(
                    "settings       HDR refresh kept the title's changed black level ({value})"
                );
                return;
            }
            PendingHdrStep::NotApplied(value) => {
                HDR_STEP.store(STEP_DONE, Ordering::Release);
                println!("settings       HDR refresh was not applied; keeping black level {value}");
                return;
            }
        }
    };
    // SAFETY: our copy.
    unsafe { write(block, at, Kind::U32, f64::from(to)) };
    // SAFETY: the caller's manager and our aligned copy of its block.
    let changed = unsafe { give(manager, m, block) };
    if !changed {
        // Nothing pending, so no apply comes.
        HDR_STEP.store(STEP_DONE, Ordering::Release);
    }
    println!(
        "settings       the title's HDR picture: black level {level} -> {to} {}{}",
        if step == STEP_WAITING {
            "for a frame, so the picture takes its HDR settings"
        } else {
            "(back)"
        },
        if changed { "" } else { " (no change)" }
    );
    drop(copy);
}

/// The black level one step off, within 0 to 100.
fn stepped(level: u32) -> u32 {
    if level < 100 { level + 1 } else { level - 1 }
}

/// Where the title's settings block holds its HDR black level.
fn black_level_at() -> Option<usize> {
    SETTINGS.iter().find(|s| s.key == "hdr_black_level").and_then(|s| match s.target {
        Target::Field { at, .. } => Some(at),
        _ => None,
    })
}

/// Whether the title has drawn its world for two seconds without a break.
fn world_drawn() -> bool {
    wool_gpu::world_drawn_for().is_some_and(|t| t >= std::time::Duration::from_secs(2))
}

/// The calling thread, for the log.
fn thread() -> String {
    // SAFETY: a plain query.
    let id = unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() };
    format!("thread {id}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The interface's plane is wide only at the output it was asked for, with the patches in:
    /// at every other, 16:9 among them, it is the 4K one, and the patches are not even asked for.
    #[test]
    fn the_interfaces_plane_is_wide_only_where_the_patches_are() {
        let (output, plane) = ((3440, 1440), (5160, 2160));
        let wide = Some((output, plane));
        for run in [(3840, 2160), (2560, 1440), (1920, 1080), (2560, 1600)] {
            assert_eq!(plane_size(run, None, || panic!()), (3840, 2160), "{run:?}");
            assert_eq!(plane_size(run, wide, || panic!()), (3840, 2160), "{run:?}");
        }
        assert_eq!(plane_size(output, None, || panic!()), (3840, 2160));
        assert_eq!(plane_size(output, wide, || false), (3840, 2160));
        assert_eq!(plane_size(output, wide, || true), plane);
    }

    /// The weather's row is off until one of its two paces is chosen, and its reader follows at once.
    #[test]
    fn the_varied_weather_follows_its_row() {
        let give = |text: &str| {
            let opts = options_of(text);
            let o = opts.iter().find(|o| o.def.key == "varied_weather").unwrap();
            assert_eq!((o.def.shown(), o.def.when, o.def.target.layer_default()), (true, When::Now, Some("off")));
            ours(o.def.target, o.written());
            varied_weather()
        };
        use VariedWeather::{Calm, Fast, Off};
        for (text, how) in [("", Off), ("calm", Calm), ("default", Off), ("fast", Fast), ("calm", Calm), ("off", Off)] {
            let line = if text.is_empty() { String::new() } else { format!("varied_weather = {text}\n") };
            assert_eq!(give(&line), how, "{text:?}");
        }
    }

    /// The options as `text` gives them, with no variable's word in it, and those
    /// whose values are only kept in the file ([`wool_game::settings::LATER`]) too.
    fn options_of(text: &str) -> Vec<Opt> {
        let file = file::File::parse(text);
        let mut opts = options(&file, Path::new("settings.ini"), |_| None);
        for e in file.entries() {
            if let Some(o) = opts.iter_mut().find(|o| o.def.key == e.key && o.def.later())
                && let Some(pick) = parse(o.def, e.value)
            {
                (o.wanted, o.saved, o.running) = (pick, pick, pick);
            }
        }
        opts
    }

    /// The line of the title's own values: `key=value`, in order, split on
    /// `", "`.
    #[test]
    fn title_values_line_lists_every_pair_in_order() {
        let pairs = [
            ("taa", "high".to_owned()),
            ("resolution", "2560x1440".to_owned()),
            ("upscaler", "ultra performance".to_owned()),
        ];
        assert_eq!(
            title_values_line(&pairs),
            "settings       the title's own values: taa=high, resolution=2560x1440, upscaler=ultra performance"
        );
        assert!(title_values_line(&[]).ends_with("values: "));
    }

    #[test]
    fn output_size_parses_exact_and_shorthand_presets() {
        let res = SETTINGS
            .iter()
            .find(|s| matches!(s.target, Target::OutputSize { .. }))
            .expect("resolution setting exists");
        let parsed_dims = |raw: &str| {
            parse(res, raw)
                .flatten()
                .map(|idx| size_of(res.choices[idx].value))
        };
        assert_eq!(parsed_dims("2560x1440"), Some((2560, 1440)));
        assert_eq!(parsed_dims("1440p"), Some((2560, 1440)));
        assert_eq!(parsed_dims("1080P"), Some((1920, 1080)));
        assert_eq!(parsed_dims("936p"), Some((1664, 936)));
        assert_eq!(parsed_dims("720p"), Some((1280, 720)));
        assert_eq!(parsed_dims("4k"), Some((3840, 2160)));
        assert_eq!(parsed_dims("2160p"), Some((3840, 2160)));
        assert_eq!(parse(res, "default"), Some(None));
        assert_eq!(parse(res, "800x600"), None);
    }

    /// The title's first [`applying`] of a block holding its own `taa`:
    /// with `taa` at default the block keeps the title's value (nothing of
    /// ours goes in); an explicit 0, 1 or 2 is written over it. Either way
    /// the title's value is read first. The only test of this module that
    /// sets [`STATE`].
    #[test]
    fn taa_at_default_leaves_the_titles_value_untouched() {
        let taa = SETTINGS
            .iter()
            .find(|s| s.key == "taa")
            .expect("setting exists");
        let values: Vec<f64> = taa.choices.iter().map(|c| c.value).collect();
        assert_eq!(values, [0.0, 1.0, 2.0]);
        // Non-zero title value (`1` or `2` depending on profile).
        const TITLE: f64 = 2.0;
        // With `taa` at `pick`: the block's `taa` after the apply, and the
        // title's value as read.
        let apply = |pick: Pick| {
            *state() = Some(State {
                path: PathBuf::new(),
                file: file::File::parse(""),
                opts: vec![Opt {
                    def: taa,
                    wanted: pick,
                    saved: pick,
                    running: pick,
                    queued: None,
                    title: None,
                    env: None,
                }],
                menu: menu::Menu::default(),
                manager: None,
                live: false,
                applied: false,
            });
            let mut copy = vec![0u128; BLOCK_SIZE.div_ceil(16)];
            let block = copy.as_mut_ptr().cast::<u8>();
            // SAFETY: our copy, BLOCK_SIZE bytes, on this thread only.
            let after = unsafe {
                put(block, taa.target, TITLE);
                applying(block);
                get(block, taa.target)
            };
            let title = state().take().and_then(|s| s.opts[0].title);
            (after, title)
        };
        assert_eq!(apply(None), (Some(TITLE), Some(TITLE)));
        for (i, c) in taa.choices.iter().enumerate() {
            assert_eq!(apply(Some(i)), (Some(c.value), Some(TITLE)), "taa {}", c.text);
        }
    }

    fn setting(key: &str) -> &'static Setting {
        SETTINGS.iter().find(|s| s.key == key).unwrap_or_else(|| panic!("no setting {key}"))
    }

    /// A file written before a level was taken out of the menu: it is read
    /// without a warning, its option gets the choice in its place, and the
    /// file's text stays.
    #[test]
    fn a_file_with_a_level_no_longer_offered_still_works() {
        let text = "[untested]\nshadow_alpha_shadow_quality = ultra ; mine\ndirectional_shadow_quality = Medium\n\
                    reflection_quality = 3\nmirror_quality = ultra\nwater_quality = high\n";
        let file = file::File::parse(text);
        let opts = options(&file, Path::new("settings.ini"), |_| None);
        let value = |key: &str| opts.iter().find(|o| o.def.key == key).and_then(Opt::written);
        assert_eq!(value("shadow_alpha_shadow_quality"), Some(2.0));
        assert_eq!(value("directional_shadow_quality"), Some(0.0));
        assert_eq!(value("reflection_quality"), Some(1.0));
        assert_eq!(value("mirror_quality"), Some(3.0));
        // Shown in no menu, kept and applied.
        assert_eq!(value("water_quality"), Some(2.0));
        assert_eq!(file.text(), text);
        let line = retired_line(setting("shadow_alpha_shadow_quality"), "ultra").expect("said in the log");
        assert!(line.contains("ultra in the file is taken as high") && line.contains("better"), "{line}");
        assert_eq!(retired_line(setting("shadow_alpha_shadow_quality"), "high"), None);
    }

    /// The game's own value at a level the menu does not offer has a name.
    #[test]
    fn the_games_own_level_is_named_when_it_is_not_offered() {
        let shown = |key: &str, title: f64| {
            let o = Opt { def: setting(key), wanted: None, saved: None, running: None, queued: None, title: Some(title), env: None };
            (o.title_value(), o.number(title))
        };
        let word = |key: &str| Some(wool_core::i18n::text(key).to_owned());
        // The Series S's sun shadow, which is not the same as low.
        assert_eq!(shown("directional_shadow_quality", 1.0), (word("menu.choice.medium"), "medium".to_owned()));
        assert_eq!(shown("reflection_quality", 2.0), (word("menu.choice.medium"), "high".to_owned()));
        assert_eq!(shown("ai_timeslicing", 2.0), (word("menu.choice.high"), "high".to_owned()));
    }

    /// The new options leave the title's own value where nothing was chosen.
    #[test]
    fn the_new_options_write_nothing_by_default() {
        let file = file::File::parse(&file::default_text());
        let opts = options(&file, Path::new("settings.ini"), |_| None);
        for (key, at) in [
            ("ai_timeslicing", 0x694),
            ("volumetrics_raymarch_quality", 0x5E4),
            ("hair_quality", 0x4B0),
            ("ambient_lighting_quality", 0x494),
            ("terrain_quality", 0x5BC),
        ] {
            let o = opts.iter().find(|o| o.def.key == key).expect("setting exists");
            assert_eq!(o.written(), None, "{key}");
            assert_eq!(o.def.target, Target::Field { at, kind: wool_game::settings::Kind::I32 }, "{key}");
        }
    }

    /// `upscaler_mode` read from a variable of its own, so no other test
    /// or the user's environment can race it.
    fn scale_from_env(value: &str) -> Option<(String, f64)> {
        const VAR: &str = "WOOL_TEST_663_UPSCALER_SCALE";
        let def = SETTINGS
            .iter()
            .find(|s| s.target == Target::UpscalerScale)
            .unwrap();
        let s = Setting {
            env: Some(VAR),
            ..*def
        };
        // SAFETY: only this test reads or writes this variable.
        unsafe { std::env::set_var(VAR, value) };
        let got = env(&s);
        // SAFETY: as above.
        unsafe { std::env::remove_var(VAR) };
        got
    }

    #[test]
    fn upscaler_scale_env_takes_the_choice_names() {
        assert_eq!(
            scale_from_env("quality"),
            Some(("quality".to_owned(), 2.0 / 3.0))
        );
        assert_eq!(
            scale_from_env(" Ultra Performance "),
            Some(("Ultra Performance".to_owned(), 1.0 / 3.0))
        );
        assert_eq!(scale_from_env("NATIVE"), Some(("NATIVE".to_owned(), 1.0)));
        // A number still works, in range only.
        assert_eq!(scale_from_env("0.75"), Some(("0.75".to_owned(), 0.75)));
        assert_eq!(scale_from_env("0.2"), None);
        assert_eq!(scale_from_env("junk"), None);
    }

    #[test]
    fn hdr_refresh_waits_for_transient_hdr_off() {
        assert_eq!(hdr_startup(false, false), HdrStartup::Unavailable);
        assert_eq!(hdr_startup(true, false), HdrStartup::Wait);
        assert_eq!(hdr_startup(true, true), HdrStartup::Ready);
    }

    #[test]
    fn hdr_refresh_is_enabled_unless_explicitly_disabled() {
        for value in ["0", " off ", "FaLsE", "NO"] {
            assert!(!parse_hdr_refresh(value), "{value:?}");
        }
        for value in ["", "1", "on", "true", "yes", "invalid"] {
            assert!(parse_hdr_refresh(value), "{value:?}");
        }
    }

    #[test]
    fn hdr_refresh_does_not_replace_the_title_default() {
        for step in [STEP_GIVEN, STEP_BACK] {
            assert_eq!(hdr_title_level(51.0, step, 50), 50.0);
            assert_eq!(hdr_title_level(99.0, step, 100), 100.0);
            assert_eq!(hdr_title_level(55.0, step, 50), 55.0);
        }
        assert_eq!(hdr_title_level(51.0, STEP_DONE, 50), 51.0);
    }

    #[test]
    fn hdr_refresh_preserves_changes_and_recovers_when_apply_is_missing() {
        assert_eq!(keep_hdr_step(50, 50), Some(51));
        assert_eq!(keep_hdr_step(51, 50), Some(51));
        assert_eq!(keep_hdr_step(55, 50), None);
        assert_eq!(keep_hdr_step(100, 100), Some(99));

        assert_eq!(
            pending_hdr_step(STEP_GIVEN, 50, 50),
            PendingHdrStep::NotApplied(50)
        );
        assert_eq!(
            pending_hdr_step(STEP_GIVEN, 51, 50),
            PendingHdrStep::Applied
        );
        assert_eq!(
            pending_hdr_step(STEP_GIVEN, 55, 50),
            PendingHdrStep::Changed(55)
        );
        assert_eq!(
            pending_hdr_step(STEP_BACK, 51, 50),
            PendingHdrStep::Restore(50)
        );
        assert_eq!(
            pending_hdr_step(STEP_BACK, 55, 50),
            PendingHdrStep::Changed(55)
        );
        assert_eq!(
            pending_hdr_step(STEP_BACK, 99, 100),
            PendingHdrStep::Restore(100)
        );
    }

    #[test]
    fn the_ui_plane_at_4k_is_there_if_asked_for_or_where_something_needs_it() {
        for (value, on) in [(None, false), (Some(""), false), (Some("0"), false), (Some("1"), true), (Some("on"), true)] {
            assert_eq!(ui_plane_asked(value, || panic!("not to be asked")), on, "{value:?}");
        }
        for needed in [false, true] {
            assert_eq!(ui_plane_asked(Some(" Auto "), || needed), needed);
        }
    }

    #[test]
    fn the_texture_step_is_given_again_only_where_the_player_gave_none() {
        let def = SETTINGS.iter().find(|d| d.key == tex_upgrades::KEY).unwrap();
        let ten = def.choices.iter().position(|choice| choice.value == 10.0);
        let mut opt = Opt { def, wanted: None, saved: None, running: None, queued: None, title: Some(5.0), env: None };
        assert!(opt.asks_again());
        assert_eq!(opt.queued, Some(None));
        // A choice made in the menu and not handed over yet is kept.
        opt.queued = Some(ten);
        assert!(opt.asks_again());
        assert_eq!(opt.queued, Some(ten));
        // The player's own value stands: nothing is queued.
        let mut opt = Opt { wanted: ten, saved: ten, running: ten, queued: None, ..opt };
        assert!(!opt.asks_again());
        assert_eq!(opt.queued, None);
    }

    #[test]
    fn the_titles_sharpness_by_hand_goes_only_under_our_upscalers_and_never_the_players() {
        let left_out = |written, title, ours| title_mip_bias_left_out("manual_mip_bias", written, title, || ours);
        assert!(left_out(None, Some(-1.5), true)); // Series S
        assert!(!left_out(None, Some(-1.5), false)); // the title's own upscaler
        assert!(!left_out(None, Some(0.0), true)); // Series X
        assert!(!left_out(Some(-1.0), Some(-1.5), true)); // given by the player
        assert!(!left_out(None, None, true));
        assert!(!title_mip_bias_left_out("lod_scale", None, Some(-1.5), || true));
    }

    #[test]
    fn the_output_settles_once_and_a_fallback_holds_at_later_applies() {
        let (width_at, height_at) = SETTINGS
            .iter()
            .find_map(|d| match d.target {
                Target::OutputSize {
                    width_at,
                    height_at,
                } => Some((width_at, height_at)),
                _ => None,
            })
            .unwrap();
        let mut block = vec![0u8; BLOCK_SIZE];
        let b = block.as_mut_ptr();
        let size = |b: *mut u8| unsafe {
            (
                read(b, width_at, Kind::U32) as u32,
                read(b, height_at, Kind::U32) as u32,
            )
        };
        let put = |b: *mut u8, (w, h): (u32, u32)| unsafe {
            write(b, width_at, Kind::U32, f64::from(w));
            write(b, height_at, Kind::U32, f64::from(h));
        };

        // 16:10 asked for, the patches declined: 2560x1440, and still at a
        // later apply that puts the environment's 2560x1600 back.
        let mut run = RunOutput {
            size: (0, 0),
            fell_back: false,
        };
        put(b, (2560, 1600));
        unsafe { settle_output(b, (width_at, height_at), true, &mut run, || false) };
        assert_eq!(
            (run.size, run.fell_back, size(b)),
            ((2560, 1440), true, (2560, 1440))
        );
        put(b, (2560, 1600));
        unsafe {
            settle_output(b, (width_at, height_at), false, &mut run, || {
                panic!("asked once")
            })
        };
        assert_eq!((run.size, size(b)), ((2560, 1440), (2560, 1440)));

        // The patches in: 16:10 stays.
        let mut run = RunOutput {
            size: (0, 0),
            fell_back: false,
        };
        put(b, (2560, 1600));
        unsafe { settle_output(b, (width_at, height_at), true, &mut run, || true) };
        assert_eq!(
            (run.size, run.fell_back, size(b)),
            ((2560, 1600), false, (2560, 1600))
        );

        // A listed size: the patches are not asked about.
        let mut run = RunOutput {
            size: (0, 0),
            fell_back: false,
        };
        put(b, (1920, 1080));
        unsafe {
            settle_output(b, (width_at, height_at), true, &mut run, || {
                panic!("not asked")
            })
        };
        assert_eq!(
            (run.size, run.fell_back, size(b)),
            ((1920, 1080), false, (1920, 1080))
        );
    }

    #[test]
    fn an_unlisted_size_without_the_patches_falls_back_to_the_listed_one_inside() {
        assert_eq!(listed_within(2560, 1600), (2560, 1440));
        assert_eq!(listed_within(3840, 2400), (3840, 2160));
        assert_eq!(listed_within(1920, 1200), (1920, 1080));
        assert_eq!(listed_within(1680, 1050), (1664, 936));
        assert_eq!(listed_within(1280, 800), (1280, 720));
        assert_eq!(listed_within(800, 600), (1280, 720));
    }

    #[test]
    fn bom_is_not_part_of_a_section_or_the_first_key() {
        use wool_game::settings::Page;
        let mut file = file::File::parse("\u{feff}hdr = on\n[picture]\nb = 1\n");
        let first = file.entries().next().unwrap();
        assert_eq!((first.line, first.key, first.value), (1, "hdr", "on"));
        file.set("hdr", "off", Page::Picture);
        assert_eq!(file.text(), "\u{feff}hdr = off\n[picture]\nb = 1\n");
        let mut file = file::File::parse("\u{feff}[picture]\r\na = 1\r\n");
        file.set("b", "2", Page::Picture);
        assert_eq!(file.text(), "\u{feff}[picture]\r\na = 1\r\nb = 2\r\n");
        assert_eq!(file::File::parse("\u{feff}; comment\n").strays().count(), 0);
        assert_eq!(file::File::parse("plain = text\n").text(), "plain = text\n");
    }

    #[test]
    fn menu_preserves_unreadable_settings_and_merges_after_recovery() {
        use std::fs;
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("wool-ini-{}-{unique}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let path = root.join("settings.ini");
        let def = SETTINGS.iter().find(|s| s.target == Target::FirstPersonFov).unwrap();
        let mut parsed = file::File::parse("");
        for bytes in [b"\xff\xfeh\0d\0r\0".as_slice(), b"h\0d\0r\0", b"; \xe9"] {
            fs::write(&path, bytes).unwrap();
            assert!(save_choices(&path, &mut parsed, &[(def, "85")]).is_err());
            assert_eq!(fs::read(&path).unwrap(), bytes);
        }

        let actual = "\u{feff}[picture]\r\n; keep this\r\nhdr = on\r\nfirst_person_fov = 80\r\n";
        fs::write(&path, actual).unwrap();
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            let lock = fs::OpenOptions::new().read(true).share_mode(0).open(&path).unwrap();
            assert!(save_choices(&path, &mut parsed, &[(def, "85")]).is_err());
            drop(lock);
            assert_eq!(fs::read_to_string(&path).unwrap(), actual);
        }
        save_choices(&path, &mut parsed, &[(def, "85")]).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), actual.replace("80", "85"));
        assert!(save_over(&path, Some(actual), "stale").is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), actual.replace("80", "85"));
        assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
        fs::remove_file(&path).unwrap();
        save_over(&path, None, actual).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), actual);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_beer_option_is_read_alone_before_the_settings() {
        for (text, chosen) in [
            ("", None),
            ("[picture]\nray_reconstruction = on\n", None),
            ("[picture]\nbeer_rr = on\n", Some(true)),
            ("[picture]\nbeer_rr = 1\n", Some(true)),
            ("[picture]\nbeer_rr = off\n", Some(false)),
            ("[picture]\nbeer_rr = on\nbeer_rr = off\n", Some(false)),
            // An unknown value is passed over; the last valid choice wins.
            ("[picture]\nbeer_rr = on\nbeer_rr = maybe\n", Some(true)),
            ("[picture]\nbeer_rr = default\n", None),
            ("[picture]\nbeer_rr = off\nbeer_rr = default\n", None),
            ("; beer_rr = on\n", None),
        ] {
            assert_eq!(beer_in(text), chosen, "{text}");
        }
    }

    /// A preparation asks for Max Ray Tracing with DLSS alone, as the start does.
    #[test]
    fn the_upscaler_chosen_is_read_with_the_beer_option() {
        let chosen = |text: &str, var: Option<(&str, f64)>| {
            dlss_chosen(text, |s| {
                var.filter(|_| s.target == Target::Upscaler).map(|(text, v)| (text.to_owned(), v))
            })
        };
        for (text, dlss) in [
            ("", true),
            ("[picture]\nupscaler = default\n", true),
            ("[picture]\nupscaler = dlss\n", true),
            ("[picture]\nupscaler = fsr\nbeer_rr = on\n", false),
            ("[picture]\nupscaler = off\n", false),
            ("[picture]\nupscaler = fsr\nupscaler = dlss\n", true),
        ] {
            assert_eq!(chosen(text, None), dlss, "{text}");
        }
        // The variable wins over the file.
        assert!(!chosen("[picture]\nupscaler = dlss\n", Some(("xess", XESS_SR))));
        assert!(!chosen("", Some(("off", 0.0))));
        assert!(chosen("[picture]\nupscaler = fsr\n", Some(("dlss", 1.0))));
    }

    /// With nothing chosen it is on for the Series X and the PS5 Pro where the PC lacks nothing;
    /// never for the Series S, and what the player chose wins either way.
    #[test]
    fn max_ray_tracing_by_default_goes_by_the_console_and_the_card() {
        use crate::console::Console;
        use wool_core::card::Lack;
        let runs = |text: &str, console| beer_in(text).unwrap_or_else(|| max_rt_by_default(console));
        for (lack, x) in [(None, true), (Some(Lack::Card), false), (Some(Lack::Memory), false), (Some(Lack::File), false)] {
            MAX_RT_TRIAL.set((Some(lack), false));
            for (console, on) in [(Console::SeriesS, false), (Console::SeriesX, x), (Console::Ps5Pro, x)] {
                assert_eq!(runs("", console), on, "{lack:?} {console:?}");
                assert!(!runs("beer_rr = off\n", console), "{console:?}: turned off stays off");
                assert!(runs("beer_rr = on\n", console), "{console:?}: turned on is asked for (and the engine looks at the PC)");
            }
        }
    }

    #[test]
    fn draw_scale_defaults_to_100_percent_and_allows_explicit_overrides() {
        assert_eq!(DEFAULT_DRAW_SCALE, 1.0);
        let read = |text: &str| {
            let opts = options_of(text);
            draw_scale_value(&opts)
        };
        assert_eq!(read(""), None);
        assert_eq!(read("draw_scale = default\n"), None);
        assert_eq!(read("draw_scale = 100%\n"), None);
        assert_eq!(read("draw_scale = 125%\n"), Some(1.25));
        assert_eq!(read("draw_scale = 150%\n"), Some(1.50));
        assert_eq!(read("draw_scale = 80%\n"), Some(0.80));
    }

    /// The title's own values of the three consoles, as their runs' logs have them, for the
    /// options that are held or were: Series S, Series X, PS5 Pro.
    const OWN: &[(&str, [f64; 3])] = &[
        ("rt_directional_shadows", [0.0, 0.0, 2.0]),
        ("rt_local_shadows", [0.0, 0.0, 2.0]),
        ("directional_shadow_quality", [1.0, 2.0, 0.0]),
        ("local_shadow_quality", [0.0, 2.0, 0.0]),
        ("shadow_soft_shadows", [2.0, 2.0, 2.0]),
        ("tree_quality", [0.0, 1.0, 1.0]),
        ("imposter_quality", [0.0, 1.0, 1.0]),
        ("alpha_transmission", [2.0, 2.0, 2.0]),
        ("global_illumination_quality", [1.0, 1.0, 2.0]),
        ("directional_screen_space_shadow_quality", [0.0, 0.0, 0.0]),
        ("vrs_enabled", [0.0, 0.0, 0.0]),
        ("tree_tessellation_enabled", [0.0, 0.0, 0.0]),
        ("volumetrics_raymarch_resolution_unclamped", [0.0, 0.0, 0.0]),
        ("reflection_quality", [0.0, 0.0, 0.0]),
        ("manual_mip_bias", [-1.5, 0.0, 0.0]),
    ];

    /// With nothing chosen each console keeps every value of its own. The one
    /// exception is the Series S's texture bias under an upscaler of ours.
    #[test]
    fn a_consoles_own_value_is_never_changed_unsaid() {
        for (key, own) in OWN {
            setting(key);
            for (console, title) in own.iter().enumerate() {
                for external in [false, true] {
                    let left_out = (*key, console, external) == ("manual_mip_bias", 0, true);
                    assert_eq!(effective_block_value(key, None, Some(*title), external), left_out.then_some(0.0), "{key} {console} {external}");
                }
            }
        }
    }

    /// Whatever the menus offer reaches the title on every console, with our
    /// upscalers and without; but for the two rows dimmed under ours.
    #[test]
    fn every_value_offered_takes_effect() {
        for def in SETTINGS.iter().filter(|s| s.shown() && s.target.in_block()) {
            let own = OWN.iter().find(|(key, _)| *key == def.key).map_or([0.0, 1.0, 3.0], |(_, own)| *own);
            for c in def.choices {
                for title in own {
                    for external in [false, true] {
                        let dimmed = external && ((def.key, c.value) == ("taa", 0.0) || (def.key, c.value) == (FOG_FULL, 1.0));
                        // (Trees above medium wait for the start, which puts their patch in.)
                        let waits = is_trees(def.key) && c.value >= TREES_ABOVE;
                        if dimmed || waits {
                            continue;
                        }
                        let v = effective_block_value(def.key, Some(c.value), Some(title), external);
                        assert_eq!(v, Some(c.value), "{} {} over {title}, {external}", def.key, c.text);
                    }
                }
            }
        }
    }

    #[test]
    fn trees_above_medium_wait_for_the_start_that_patches_them() {
        for (written, fixed, held) in [
            (Some(3.0), false, Some(1.0)),
            (Some(2.0), false, Some(1.0)),
            (Some(1.0), false, None),
            (Some(3.0), true, None),
            (None, false, None),
        ] {
            assert_eq!(trees_held("tree_quality", written, fixed), held, "{written:?} {fixed}");
        }
        assert_eq!(trees_held("water_quality", Some(3.0), false), None);
        let when = |text: &str| {
            let opts = options_of(&format!("[untested]\ntree_quality = {text}\n"));
            opts.iter().find(|o| o.def.key == "tree_quality").unwrap().when(true)
        };
        assert_eq!((when("default"), when("medium")), (When::Now, When::Now));
        assert_eq!((when("high"), when("ultra")), (When::Start(PATCHED_ONCE), When::Start(PATCHED_ONCE)));
    }

    /// A value an older file has and nothing offers now is taken as the nearest, and said.
    #[test]
    fn values_no_longer_offered_are_taken_as_the_nearest() {
        let text = "[picture]\nframe_generation = 6x\n[untested]\nglobal_illumination_quality = ultra\nalpha_transmission = ultra\n\
                    vrs_enabled = on\ntree_tessellation_enabled = on\ndirectional_screen_space_shadow_quality = 2\n";
        let opts = options_of(text);
        let value = |key: &str| opts.iter().find(|o| o.def.key == key).and_then(Opt::written);
        for (key, v) in [
            ("frame_generation", 3.0),
            ("global_illumination_quality", 2.0),
            ("alpha_transmission", 2.0),
            ("vrs_enabled", 0.0),
            ("tree_tessellation_enabled", 0.0),
            ("directional_screen_space_shadow_quality", 0.0),
        ] {
            assert_eq!(value(key), Some(v), "{key}");
        }
        let line = retired_line(setting("global_illumination_quality"), "ultra").expect("said in the log");
        assert!(line.contains("taken as high (it spoils the picture)"), "{line}");
        assert!(kept_line(setting("frame_generation"), "6x").is_some_and(|l| l.contains("4x")));
    }

    /// Every value 0.1.4 could write, by file: the option, then its values.
    fn of_0_1_4(file: &str) -> Vec<(&'static str, Vec<&'static str>)> {
        let text = include_str!("settings/values-0.1.4.txt");
        // By lines: a checkout on Windows may have turned the file's line ends.
        let name = format!("[{file}]");
        assert!(text.lines().any(|l| l == name), "its part");
        text.lines()
            .skip_while(|l| *l != name)
            .skip(1)
            .take_while(|l| !l.starts_with('['))
            .map(|l| l.split_once(" = ").expect("an option and its values"))
            .map(|(key, values)| (key, values.split('|').collect()))
            .collect()
    }

    /// Every value the menu offers for the render size is the one the title gets,
    /// on every console, with every upscaler of ours, at every output of the menu:
    /// none becomes another behind the row. The one that cannot be had whole is
    /// the widest output's native, held to what the title can light. (The pools
    /// enlarged, as they are at every start whose hooks are in.)
    #[test]
    fn every_render_size_the_menu_offers_is_the_one_taken() {
        use wool_gpu::dlss::{DLSS, FSR, size_with};
        let sizes: Vec<(u32, u32)> = setting("resolution").choices.iter().map(|c| wool_game::settings::size_of(c.value)).collect();
        assert!(sizes.contains(&(1920, 1080)) && sizes.contains(&(3840, 2160)) && sizes.contains(&(5120, 1440)), "{sizes:?}");
        let modes = setting("upscaler_mode").choices;
        assert!(modes.iter().any(|c| c.text == "native"));
        let mut held = Vec::new();
        for console in crate::console::Console::ALL {
            for upscaler in [DLSS, FSR] {
                for &output in &sizes {
                    for mode in modes {
                        let (w, h) = size_with(console, upscaler, mode.value, output, true);
                        let near = |got: u32, of: u32| (f64::from(got) - f64::from(of) * mode.value).abs() <= 16.0;
                        if !(near(w, output.0) && near(h, output.1)) {
                            held.push((mode.text, output, (w, h)));
                        }
                    }
                }
            }
        }
        held.dedup();
        assert_eq!(held, [("native", (5120, 1440), (4096, 1152))]);
        use crate::console::Console::{SeriesS, SeriesX};
        assert_eq!(size_with(SeriesS, DLSS, 1.0, (1920, 1080), true), (1920, 1080));
        assert_eq!(size_with(SeriesS, FSR, 1.0, (1920, 1080), true), (1920, 1072));
        // Its pools as the console has them: Quality on Series S.
        assert_eq!(size_with(SeriesS, DLSS, 1.0, (1920, 1080), false), (1280, 720));
        assert_eq!(size_with(SeriesX, DLSS, 1.0, (1920, 1080), false), (1920, 1080));
    }

    /// Each value of a 0.1.4 settings file is taken as it is, as the nearest one,
    /// or kept for a later version, and the log says which; the file keeps its
    /// lines when another option is changed.
    #[test]
    fn no_value_of_a_0_1_4_file_is_lost() {
        let all = of_0_1_4("settings.ini");
        assert!(all.len() > 100, "{}", all.len());
        let mut same = 0;
        for (key, values) in &all {
            let def = setting(key);
            for value in values {
                let text = format!("[picture]\n{key} = {value} ; mine\n");
                let mut file = file::File::parse(&text);
                let opts = options(&file, Path::new("settings.ini"), |_| None);
                let o = opts.iter().find(|o| o.def.key == *key).unwrap();
                let taken = o.wanted.map(|i| def.choices[i].text);
                if def.later() {
                    assert!(taken.is_none() && kept_line(def, value).is_some(), "{key} = {value}");
                } else if let Some((_, now)) = def.gone(value) {
                    assert!(taken == now.map(|i| def.choices[i].text) && kept_line(def, value).is_some(), "{key} = {value}");
                } else if let Some((r, _)) = def.retired(value) {
                    assert!(taken == Some(r.now) && retired_line(def, value).is_some(), "{key} = {value}");
                } else {
                    assert_eq!(taken, Some(*value), "{key}");
                    same += 1;
                }
                file.set("first_person", "on", wool_game::settings::Page::Picture);
                assert!(file.text().contains(&format!("{key} = {value} ; mine\n")) || *key == "first_person", "{key}");
            }
        }
        assert!(same > 400, "{same} taken as they are");
        for (key, value, now) in [
            ("frame_rate", "auto", Some("auto")),
            ("frame_rate", "80", Some("80")),
            ("frame_rate", "title", Some("title")),
            ("frame_generator", "mvfg", None),
            ("upscaler", "dittosr", None),
            ("resolution", "5120x1440", Some("5120x1440")),
        ] {
            let opts = options_of(&format!("{key} = {value}\n"));
            let o = opts.iter().find(|o| o.def.key == key).unwrap();
            assert_eq!(o.wanted.map(|i| o.def.choices[i].text), now, "{key} = {value}");
        }
    }

    /// Each value of its menu's own file is one of the option's now; the three the
    /// engine has no use for stay in the file.
    #[test]
    fn no_value_of_a_0_1_4_menu_file_is_lost() {
        for (key, values) in of_0_1_4("menu_style.ini") {
            match start_options().find(|(k, ..)| *k == key) {
                Some((_, _, now)) => assert!(values.iter().all(|v| now.contains(v)), "{key}: {values:?} {now:?}"),
                None => assert!(["mfg_unlocker", "fg_backend", "record_priority"].contains(&key), "{key}"),
            }
        }
    }

    #[test]
    fn the_shadow_clamps_are_only_by_their_variables() {
        let sun = |written, title, on| clamp_shadow("directional_shadow_quality", written, title, on, false);
        let soft = |written, title, on| clamp_shadow("shadow_soft_shadows", written, title, false, on);
        assert_eq!((sun(None, Some(2.0), false), sun(Some(3.0), Some(2.0), false)), (None, Some(3.0)));
        assert_eq!((soft(None, Some(2.0), false), soft(Some(3.0), Some(2.0), false)), (None, Some(3.0)));
        assert_eq!((sun(None, Some(2.0), true), sun(Some(3.0), Some(1.0), true)), (Some(1.0), Some(1.0)));
        assert_eq!((soft(None, Some(2.0), true), soft(Some(3.0), Some(0.0), true)), (Some(0.0), Some(0.0)));
        assert_eq!(sun(Some(0.0), Some(1.0), true), Some(0.0));
    }

    #[test]
    fn shadow_clamp_env_helpers_default_pass_through_and_honor_opt_ins() {
        assert!(!soft_shadows_clamped(None, None));
        assert!(!soft_shadows_clamped(Some("0"), Some("1")));
        assert!(soft_shadows_clamped(Some("1"), None));
        assert!(soft_shadows_clamped(Some(" true "), None));
        assert!(soft_shadows_clamped(None, Some("0")));
        assert!(soft_shadows_clamped(None, Some(" off ")));

        assert!(!sun_shadows_clamped(None, None));
        assert!(!sun_shadows_clamped(Some("0"), Some("1")));
        assert!(sun_shadows_clamped(Some("1"), None));
        assert!(sun_shadows_clamped(Some("on"), None));
        assert!(sun_shadows_clamped(None, Some("0")));
        assert!(sun_shadows_clamped(None, Some("false")));
    }

    #[test]
    fn better_trees_are_asked_for_by_high_and_above() {
        let asked = |text: &str| {
            let opts = options_of(&format!("[picture]\n{text}"));
            trees_above(&opts)
        };
        assert!(!asked("") && !asked("tree_quality = medium\n") && !asked("imposter_quality = low\n"));
        assert!(asked("tree_quality = high\n") && asked("imposter_quality = ultra\n"));
    }

    #[test]
    fn the_object_distance_is_held_only_where_a_setting_asks_for_it() {
        let wanted = |text: &str, title: Option<f64>| {
            let mut opts = options_of(&format!("[picture]\n{text}"));
            opts.iter_mut().find(|o| o.def.key == "lod_scale").unwrap().title = title;
            lod_scale_wanted(&opts, draw_scale_value(&opts))
        };
        // Nothing asked: the title's own, whatever it is.
        assert_eq!(wanted("", Some(1.0)), None);
        assert_eq!(wanted("draw_scale = 100%\n", Some(1.0)), None);
        // By the draw distance from the title's own value, never without one.
        assert_eq!(wanted("draw_scale = 150%\n", Some(1.0)), Some(1.5));
        assert_eq!(wanted("draw_scale = 50%\n", Some(0.75)), Some(0.375));
        assert_eq!(wanted("draw_scale = 150%\n", None), None);
        assert_eq!(wanted("draw_scale = 150%\n", Some(0.0)), None);
        // Written by itself it goes first.
        assert_eq!(wanted("draw_scale = 150%\nlod_scale = 2\n", Some(1.0)), Some(2.0));

        let [one, more, less] = [1.0f32, 1.5, 0.75].map(f32::to_bits);
        // Ours over the title's, again each time the title has put its own there.
        assert_eq!(lod_scale_step(more, one, 0, 0), (Some(more), one));
        assert_eq!(lod_scale_step(more, more, more, one), (None, one));
        assert_eq!(lod_scale_step(more, one, more, one), (Some(more), one));
        assert_eq!(lod_scale_step(more, 0, more, one), (Some(more), one));
        // Another of ours over ours: the title's own is still the one before.
        assert_eq!(lod_scale_step(less, more, more, one), (Some(less), one));
        // Nothing asked any more: the title's own again, once, and only over ours.
        assert_eq!(lod_scale_step(0, less, less, one), (Some(one), one));
        assert_eq!(lod_scale_step(0, more, less, one), (None, more));
        assert_eq!(lod_scale_step(0, one, 0, one), (None, one));
    }

    #[test]
    fn force_async_compute_off_holds_block_field_off_when_expanded_workers_active() {
        assert_eq!(effective_block_value_with("async_compute_enabled", None, Some(1.0), false, false), None);
        assert_eq!(effective_block_value_with("async_compute_enabled", Some(1.0), Some(1.0), false, false), Some(1.0));
        assert_eq!(effective_block_value_with("async_compute_enabled", None, Some(1.0), true, false), Some(0.0));
        assert_eq!(effective_block_value_with("async_compute_enabled", Some(1.0), Some(1.0), true, false), Some(0.0));
        assert_eq!(effective_block_value_with("async_compute_enabled", Some(0.0), Some(1.0), true, false), Some(0.0));
    }
}
