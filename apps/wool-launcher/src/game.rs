//! The Game Settings page: the options of the F1 menu that make sense
//! before the game starts, read and written where the menu keeps them, so
//! the game takes them at its next start.
//!
//! The game's own options and wooL's layer options come from
//! `wool_game::settings::SETTINGS` (their labels, explanations and values),
//! kept in `settings.ini` under the section of their page as the menu
//! writes them: their value's text, or `default`. wooL's start options are
//! kept in the menu's own file (`menu_style.ini`, `key = value` lines);
//! [`STARTS`] mirrors the menu's table of them (`wool_hle`'s
//! `settings/extra.rs`), and a test holds the two together. Their labels
//! and explanations are the menu's locale keys (`look.start.<key>.*`).
//!
//! The engine reads both files itself at its start.
//!
//! Left out, as they stay in F1 only or are elsewhere in the launcher: the
//! console, the controls and the language (Settings), the mouse lines of
//! `controls.ini` (Controls), the performance preset (an action that keeps
//! a backup), the shader heap, and most of the Experimental tab.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{Value, json};
use wool_core::card::{Lack, NeuralLack, max_ray_tracing_by_default, max_ray_tracing_lacks, neural_rendering_lacks};
use wool_game::settings::{Page, SETTINGS, ScreenEffect, Setting, TITLES_OWN_RATE, Target};

use crate::files::Paths;

/// A start option kept in the menu's file: its key, its values as kept
/// with the message key of each one's name (or the name itself), and what
/// fixes it from outside (a variable, or an option of `wool run`'s command
/// line). The first value is the default, unless [`default_of`] says.
pub struct Start {
    pub key: &'static str,
    pub values: &'static [(&'static str, &'static str)],
    pub first: Option<&'static str>,
}

const OFF_ON: &[(&str, &str)] = &[("0", "menu.choice.off"), ("1", "menu.choice.on")];
const ON_OFF: &[(&str, &str)] = &[("1", "menu.choice.on"), ("0", "menu.choice.off")];

/// The menu's start options this page offers, as the menu has them.
pub const STARTS: &[Start] = &[
    Start {
        key: "prompts",
        values: &[("auto", "menu.choice.auto"), ("xbox", "Xbox"), ("playstation", "PlayStation"), ("keys", "look.prompts.keys")],
        first: Some("WOOL_PROMPTS"),
    },
    Start {
        key: "ds_triggers",
        values: &[("auto", "menu.choice.auto"), ("1", "menu.choice.on"), ("0", "menu.choice.off")],
        first: Some("WOOL_DS_TRIGGERS"),
    },
    Start { key: "ds_speaker", values: ON_OFF, first: Some("WOOL_DS_SPEAKER") },
    Start {
        key: "perf_overlay",
        values: &[("0", "menu.choice.off"), ("fps", "look.perf.fps"), ("mini", "look.perf.small"), ("1", "look.perf.medium")],
        first: Some("WOOL_PERF_OVERLAY"),
    },
    Start {
        key: "panel_scale",
        values: &[("50", "50%"), ("60", "60%"), ("70", "70%"), ("80", "80%"), ("90", "90%"), ("100", "100%"), ("110", "110%"), ("120", "120%"), ("130", "130%"), ("140", "140%"), ("150", "150%")],
        first: Some("WOOL_PANEL_SCALE"),
    },
    Start {
        key: "panel_corner",
        values: &[
            ("top-left", "look.corner.top_left"),
            ("top-right", "look.corner.top_right"),
            ("bottom-left", "look.corner.bottom_left"),
            ("bottom-right", "look.corner.bottom_right"),
        ],
        first: Some("WOOL_PANEL_CORNER"),
    },
    Start {
        key: "panel_opacity",
        values: &[("0", "0%"), ("25", "25%"), ("50", "50%"), ("75", "75%"), ("100", "100%")],
        first: Some("WOOL_PANEL_OPACITY"),
    },
    Start {
        key: "panel_color",
        values: &[
            ("black", "look.color.black"),
            ("plum", "look.color.plum"),
            ("graphite", "look.color.graphite"),
            ("navy", "look.color.navy"),
            ("petrol", "look.color.petrol"),
            ("forest", "look.color.forest"),
            ("wine", "look.color.wine"),
            ("violet", "look.color.violet"),
            ("brown", "look.color.brown"),
            ("midnight", "look.color.midnight"),
        ],
        first: Some("WOOL_PANEL_COLOR"),
    },
    Start { key: "panel_small_detail", values: ON_OFF, first: Some("WOOL_PANEL_SMALL_DETAIL") },
    Start { key: "display_mode", values: &[("borderless", "look.display.borderless"), ("windowed", "look.display.windowed")], first: Some("WOOL_DISPLAY_MODE") },
    Start { key: "stretch", values: OFF_ON, first: Some("WOOL_STRETCH") },
    Start { key: "game_language", values: &[("", "look.start.game_language.system"), ("en-US", "English"), ("de-DE", "Deutsch"), ("es-ES", "Español (España)"), ("es-MX", "Español (México)"), ("fr-FR", "Français"), ("it-IT", "Italiano"), ("pl-PL", "Polski"), ("pt-BR", "Português (Brasil)"), ("ru-RU", "Русский"), ("ko-KR", "한국어"), ("zh-SG", "简体中文"), ("zh-TW", "繁體中文")], first: Some("WOOL_GAME_LANGUAGE") },
    Start { key: "skip_intro", values: OFF_ON, first: Some("WOOL_SKIP_INTRO") },
    Start { key: "no_tearing", values: OFF_ON, first: Some("WOOL_NO_TEARING") },
    Start { key: "cache_size", values: &[("", "menu.choice.auto"), ("10", "10 GB"), ("25", "25 GB"), ("50", "50 GB"), ("100", "100 GB")], first: Some("WOOL_DSTORAGE_CACHE_GB") },
    Start {
        key: "stream_budget",
        values: &[
            ("", "menu.value.default"),
            ("1500", "1500 MB"),
            ("2000", "2000 MB"),
            ("2500", "2500 MB"),
            ("3000", "3000 MB"),
            ("4000", "4000 MB"),
            ("5000", "5000 MB"),
            ("6000", "6000 MB"),
        ],
        first: Some("--stream-budget"),
    },
    Start {
        key: "card_budget",
        values: &[("", "menu.value.default"), ("4096", "4096 MB"), ("6144", "6144 MB"), ("8192", "8192 MB"), ("10240", "10240 MB"), ("12288", "12288 MB")],
        first: Some("--card-budget"),
    },
];

/// The page's sections and their groups, as the F1 menu's tabs and
/// sections (its `LAYOUT`): `+key` is a start option, else a setting.
const LAYOUT: &[(&str, &[(&str, &[&str])])] = &[
    (
        "look.tab.general",
        &[
            ("look.section.settings", &["+game_language", "+skip_intro"]),
            ("look.section.gameplay", &["ai_timeslicing", "damage_models_enabled"]),
            ("look.section.world", &["draw_scale", "crowd_density", "traffic_density", "varied_weather"]),
        ],
    ),
    (
        "look.tab.display",
        &[
            ("look.section.output", &["+display_mode", "resolution", "+stretch", "+no_tearing", "frame_rate"]),
            ("look.section.image", &["gamma", "exposure", "motion_blur", "motion_blur_limit", "motion_blur_scale"]),
            ("look.section.effects", &["aim_vignette"]),
            ("look.section.hdr", &["hdr", "hdr_peak_brightness", "hdr_black_level", "hdr_brightness", "hdr_paper_white"]),
        ],
    ),
    (
        "look.tab.upscaling",
        &[
            ("look.section.upscaler", &["upscaler", "scaling_mode", "upscaler_mode", "dlss_preset", "upscaler_sharpening", "upscaler_sharpener"]),
            ("look.section.neural", &["neural_rendering", "neural_rendering_scale"]),
            ("look.section.ray_tracing", &["beer_rr"]),
            ("look.section.detail", &["taa"]),
        ],
    ),
    (
        "look.tab.shadows",
        &[
            ("look.section.ray_tracing", &["rt_local_shadows", "rt_directional_shadows"]),
            ("look.section.shadow_maps", &["local_shadow_quality", "directional_shadow_quality"]),
        ],
    ),
    (
        "look.tab.frames",
        &[
            ("look.section.generation", &["frame_generation", "frame_generator"]),
            ("look.section.latency", &["reflex"]),
        ],
    ),
    (
        "look.tab.hud",
        &[
            ("look.section.panels", &["+perf_overlay", "+panel_corner", "+panel_scale", "+panel_opacity", "+panel_color", "perf_alerts"]),
            ("look.section.panel_small", &["+panel_small_detail"]),
        ],
    ),
    ("look.tab.controls", &[("look.section.camera", &["first_person", "first_person_fov"]), ("look.section.pad", &["+prompts", "+ds_triggers", "+ds_speaker"])]),
    ("look.tab.memory", &[("look.section.memory", &["+stream_budget", "+card_budget", "+cache_size", "texture_detail", "nvapi_cvv"])]),
    (
        "look.tab.experimental",
        &[
            ("look.tab.quality", &["hair_quality", "ambient_lighting_quality", "terrain_quality"]),
            ("look.tab.fog", &["volumetrics_raymarch_quality"]),
        ],
    ),
];

/// The panel colours' swatches, as the panels draw them.
const SWATCHES: &[(&str, &str)] = &[
    ("black", "#0c0c0e"),
    ("plum", "#63316a"),
    ("graphite", "#2c2e32"),
    ("navy", "#142048"),
    ("petrol", "#0b3b45"),
    ("forest", "#153c23"),
    ("wine", "#561223"),
    ("violet", "#3d206b"),
    ("brown", "#472f1b"),
    ("midnight", "#0e1127"),
];

/// Card memory the game used, from our own runs' logs (`logs\*.log` of a
/// play folder, 217 runs that reached the world, on one 16 GB card): each
/// run's peak of "the card's own in use", grouped by the console profile,
/// the render scale (the upscaler's mode; 2/3 for the game's own upscaler),
/// texture detail (levels down) and the output's height, as the lowest and
/// the highest peak (MB) and the runs. A choice no run had is shown from the
/// nearest group, marked as such. Peaks depend on where a run went and for
/// how long, so the range is wide.
const VRAM_RUNS: &[(&str, f32, u32, u32, u32, u32, u32)] = &[
    ("series-s", 0.667, 0, 1440, 6996, 10752, 20),
    ("series-s", 0.5, 0, 1440, 9649, 9649, 1),
    ("series-x", 0.5, 0, 1440, 6896, 13928, 126),
    ("series-x", 0.5, 0, 2160, 8148, 14621, 45),
    ("series-x", 0.667, 0, 1440, 7590, 13433, 18),
    ("series-x", 0.667, 0, 2160, 11622, 15786, 2),
];

/// The card's own memory (bytes).
pub fn card_memory() -> Option<u64> {
    card().map(|c| c.memory)
}

/// NVIDIA's driver, as its users know it (`616.92`), where it is one that
/// draws the sun's shadows slowly on this card.
pub fn slow_driver() -> Option<String> {
    let card = card()?;
    slow_driver_of(card.vendor, &card.name, card.driver?)
}

/// NVIDIA's drivers 616.00 to 620.99 on a GeForce RTX 50: the sun's shadow
/// program is a slower one there (`wool-gpu` `shader_replace.rs`,
/// `needs_shadow_od`). `driver` is the version Windows gives, four numbers
/// of 16 bits; its last five digits are NVIDIA's own.
fn slow_driver_of(vendor: u32, name: &str, driver: u64) -> Option<String> {
    let rtx_50 = name.to_ascii_uppercase().split_once("RTX ").is_some_and(|(_, model)| {
        let digits: String = model.chars().take_while(char::is_ascii_digit).collect();
        digits.len() == 4 && digits.starts_with("50") && !digits.ends_with("00")
    });
    let (build, revision) = (driver >> 16 & 0xffff, driver & 0xffff);
    let own = build % 10 * 10_000 + revision;
    (vendor == 0x10de && rtx_50 && revision < 10_000 && (61_600..62_100).contains(&own))
        .then(|| format!("{}.{:02}", own / 100, own % 100))
}

/// The card played on.
struct Card {
    memory: u64,
    vendor: u32,
    name: String,
    /// Its driver's version, as Windows gives it.
    driver: Option<u64>,
    /// The DLSS preset a game on it starts with where none was chosen.
    dlss_preset: &'static str,
}

/// The largest of the system's adapters that is not a software one, as DXGI
/// says.
fn card() -> Option<&'static Card> {
    use windows::Win32::Graphics::Dxgi::{
        CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIDevice, IDXGIFactory1,
    };
    use windows::core::Interface;
    static FOUND: OnceLock<Option<Card>> = OnceLock::new();
    FOUND
        .get_or_init(|| {
            // SAFETY: a factory of our own, asked for its adapters' descriptions.
            unsafe {
                let factory: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
                let mut best: Option<Card> = None;
                for i in 0.. {
                    let Ok(adapter) = factory.EnumAdapters1(i) else { break };
                    let Ok(desc) = adapter.GetDesc1() else { continue };
                    let memory = desc.DedicatedVideoMemory as u64;
                    if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0
                        || memory <= best.as_ref().map_or(0, |b| b.memory)
                    {
                        continue;
                    }
                    let len = desc.Description.iter().position(|&c| c == 0).unwrap_or(desc.Description.len());
                    let name = String::from_utf16_lossy(&desc.Description[..len]);
                    best = Some(Card {
                        memory,
                        vendor: desc.VendorId,
                        dlss_preset: wool_core::card::default_dlss_preset(desc.VendorId, desc.DeviceId, &name),
                        name,
                        driver: adapter.CheckInterfaceSupport(&IDXGIDevice::IID).ok().map(|v| v as u64),
                    });
                }
                best
            }
        })
        .as_ref()
}

/// What this PC lacks for Max Ray Tracing, as the engine looks at it: the card, its memory and
/// the file of NVIDIA's Ray Reconstruction in `bin\dlss`.
fn max_rt_lacks(paths: &Paths) -> Option<Lack> {
    let file = paths.bin.join("dlss").join(wool_core::card::RECONSTRUCTION_FILE).is_file();
    card().map_or(Some(Lack::Card), |c| max_ray_tracing_lacks(c.vendor, &c.name, c.memory, file))
}

/// What this PC lacks for neural rendering, by the engine's own rule: an RTX 50, and NVIDIA's file
/// in `bin\dlss`.
fn neural_lacks(paths: &Paths) -> Option<NeuralLack> {
    let file = paths.bin.join("dlss").join(wool_core::card::NEURAL_FILE).is_file();
    card().map_or(Some(NeuralLack::Card), |c| neural_rendering_lacks(c.vendor, &c.name, file))
}

/// Why the row `key` of neural rendering does nothing: what the PC lacks first, then no upscaler
/// of the engine's, then for its size that it is not turned on (`asked`).
fn neural_unused(key: &str, lacks: Option<NeuralLack>, upscaler_on: bool, asked: bool) -> Option<&'static str> {
    match lacks {
        Some(lack) => Some(lack.key()),
        None if key == NEURAL_SIZE && !asked => Some("look.neural.off"),
        None => (!upscaler_on).then_some("look.neural.no_upscaler"),
    }
}

/// The options the shaders made ahead depend on, as the files have them for the next start.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShaderChoices {
    /// Whether Max Ray Tracing runs, as far as the files and this PC tell ([`max_rt_runs`]): it
    /// has a few more programs.
    max_rt: bool,
    /// The screen effects the shaders are translated with or without, by the places of their values.
    effects: Vec<usize>,
}

pub fn shader_choices(paths: &Paths, console: &str) -> ShaderChoices {
    let set = settings_values(&std::fs::read_to_string(paths.game_settings()).unwrap_or_default());
    choices_of(&set, console, max_rt_lacks(paths))
}

fn choices_of(set: &BTreeMap<String, String>, console: &str, lacks: Option<Lack>) -> ShaderChoices {
    let effects = SETTINGS
        .iter()
        // (That one is a patch of the title's code.)
        .filter(|s| matches!(s.target, Target::ScreenEffect(e) if e != ScreenEffect::AimVignette))
        .map(|s| setting_index(s, set.get(s.key).map(String::as_str)))
        .collect();
    ShaderChoices { max_rt: max_rt_runs(set, console, lacks), effects }
}

/// The console chosen in the launcher, as the title sees it.
fn chosen_console(paths: &Paths) -> &'static str {
    match crate::detect::console(&crate::files::Settings::load(paths).console) {
        "series-s" => "series-s",
        "ps5-pro" => "ps5-pro",
        _ => "series-x",
    }
}

/// With nothing chosen it goes by the console and the PC, as in the engine.
fn max_rt_by_default(console: &str, lacks: Option<Lack>) -> bool {
    max_ray_tracing_by_default(console == "series-s", lacks)
}

/// Whether Max Ray Tracing runs with the settings `set` on a PC that lacks `lacks` for it: asked
/// for, by the player or by default, with DLSS as the upscaler. The engine's own rule, for the
/// preparation as for the start (`prepare_beer`).
fn max_rt_runs(set: &BTreeMap<String, String>, console: &str, lacks: Option<Lack>) -> bool {
    let asked = || {
        setting(MAX_RT).is_some_and(|s| match setting_index(s, set.get(MAX_RT).map(String::as_str)) {
            0 => max_rt_by_default(console, lacks),
            i => s.choices[i - 1].text == "on",
        })
    };
    lacks.is_none() && dlss_chosen(set) && asked()
}

/// Whether the upscaler is DLSS, by choice or by default.
fn dlss_chosen(set: &BTreeMap<String, String>) -> bool {
    setting("upscaler").is_none_or(|s| match setting_index(s, set.get("upscaler").map(String::as_str)) {
        0 => true,
        i => s.choices[i - 1].text == "dlss",
    })
}

/// Its key.
const MAX_RT: &str = "beer_rr";
/// The keys of neural rendering and of the size it works at.
const NEURAL: &str = "neural_rendering";
const NEURAL_SIZE: &str = "neural_rendering_scale";

/// Whether option `key` cannot be set to its value at `index` on this PC; its row says why.
pub fn refused(paths: &Paths, key: &str, index: usize) -> bool {
    let on = || setting(key).and_then(|s| s.choices.get(index.checked_sub(1)?)).is_some_and(|c| c.text == "on");
    match key {
        MAX_RT => on() && max_rt_lacks(paths).is_some(),
        NEURAL => on() && neural_lacks(paths).is_some(),
        _ => false,
    }
}

/// The newest run's peak of the card's own memory in use (MB), from its log.
fn last_peak(paths: &Paths) -> Option<u32> {
    let log = std::fs::read_dir(paths.root.join("logs"))
        .ok()?
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("wool-series"))
        .max_by_key(|e| e.metadata().and_then(|m| m.modified()).ok())?;
    peak_in(&std::fs::read_to_string(log.path()).ok()?)
}

/// The log's peak: this engine's `peak_card_mb=`, or the line of versions up
/// to 0.1.4.
fn peak_in(text: &str) -> Option<u32> {
    let after = |line: &str, at: &str| line.split_once(at).and_then(|(_, rest)| rest.split(' ').next()?.parse::<u32>().ok());
    text.lines().filter_map(|l| after(l, "peak_card_mb=").or_else(|| after(l, "the card's own in use "))).max()
}

fn start(key: &str) -> Option<&'static Start> {
    STARTS.iter().find(|s| s.key == key)
}

fn setting(key: &str) -> Option<&'static Setting> {
    SETTINGS.iter().find(|s| s.key == key)
}

/// The value a start option has when the file has none: the first, but for
/// those whose values are in their natural order with the default among them.
fn default_of(o: &Start) -> usize {
    let default = match o.key {
        "panel_scale" => "100",
        "panel_opacity" => "50",
        _ => return 0,
    };
    o.values.iter().position(|(v, _)| *v == default).unwrap_or(0)
}

/// The section in `settings.ini` of a page's options.
fn section(page: Page) -> &'static str {
    match page {
        Page::Picture => "picture",
        Page::Untested => "untested",
    }
}

/// The page's Arabic: its own, as the game's menu has none.
const ARABIC: &str = include_str!("options-ar.json");

/// Whether the page is shown in Arabic ([`table`] says).
static IN_ARABIC: AtomicBool = AtomicBool::new(false);

fn arabic(key: &str) -> Option<&'static str> {
    static TEXTS: OnceLock<BTreeMap<String, String>> = OnceLock::new();
    TEXTS.get_or_init(|| serde_json::from_str(ARABIC).unwrap_or_default()).get(key).map(String::as_str)
}

/// A text of the page by its key, in its language.
fn text(key: &str) -> Option<&'static str> {
    IN_ARABIC.load(Ordering::Relaxed).then(|| arabic(key)).flatten().or_else(|| wool_core::i18n::lookup(key))
}

/// [`text`] with `value` in its place.
fn text_with(key: &str, value: &str) -> String {
    t(key).replace("{0}", value)
}

/// The game's locales take the launcher's language where they have it
/// (Japanese and Korean show in English, Arabic in the page's own texts).
fn game_language(lang: &str) -> Option<&'static str> {
    Some(match lang {
        "de" => "de",
        "es" => "es",
        "fr" => "fr",
        "pl" => "pl",
        "pt-BR" => "pt-BR",
        "ru" => "ru",
        "tr" => "tr",
        "zh" => "zh-CN",
        "zh-TW" => "zh-TW",
        _ => "en",
    })
}

fn t(key: &str) -> String {
    text(key).unwrap_or(key).to_owned()
}

/// A control's name in the page's language, for those the page has no words of its own for.
pub fn control_name(lang: &str, key: &str) -> Option<&'static str> {
    wool_core::i18n::set_language(game_language(lang));
    IN_ARABIC.store(lang == "ar", Ordering::Relaxed);
    text(&format!("controls.bind.{key}.label"))
}

/// The layer's default shown.
fn default_name(target: Target, text: &str) -> String {
    match target {
        Target::Upscaler | Target::FrameGenerator => t("menu.default.dlss_or_fsr"),
        _ => choice_name(target, text),
    }
}

/// A setting's value shown, as the menu names it.
fn choice_name(target: Target, text: &str) -> String {
    if target == Target::Upscaler && text == "off" {
        return t("menu.choice.games_own");
    }
    if matches!(target, Target::FrameRate { .. }) && text == "title" {
        return format!("{} ({TITLES_OWN_RATE})", t("menu.choice.games_own"));
    }
    let key = match text {
        "off" | "on" | "low" | "medium" | "high" | "ultra" | "native" | "quality" | "balanced" | "performance" | "boost" | "full" | "auto" | "calm" | "fast" => {
            format!("menu.choice.{text}")
        }
        "ultra quality" => "menu.choice.ultra_quality".into(),
        "ultra performance" => "menu.choice.ultra_performance".into(),
        "1 level down" => "menu.choice.1_level_down".into(),
        "2 levels down" => "menu.choice.2_levels_down".into(),
        "rcas" | "cas" => return text.to_ascii_uppercase(),
        _ => {
            // A size, `2560x1440`, as 2560 × 1440.
            return match text.split_once('x') {
                Some((w, h)) if w.parse::<u32>().is_ok() && h.parse::<u32>().is_ok() => format!("{w} \u{d7} {h}"),
                _ => text.to_owned(),
            };
        }
    };
    t(&key)
}

/// A `key = value` line's key and value, without an inline comment.
fn entry(line: &str) -> Option<(&str, &str)> {
    let l = line.trim();
    if l.is_empty() || l.starts_with([';', '#', '[']) {
        return None;
    }
    let (k, v) = l.split_once('=')?;
    Some((k.trim(), v.split([';', '#']).next().unwrap_or("").trim()))
}

/// The settings file's values (its last line of a key wins, as the game reads it).
fn settings_values(text: &str) -> BTreeMap<String, String> {
    text.trim_start_matches('\u{feff}').lines().filter_map(entry).map(|(k, v)| (k.to_owned(), v.to_owned())).collect()
}

/// The menu's file's values.
fn menu_values(text: &str) -> BTreeMap<String, String> {
    text.trim_start_matches('\u{feff}')
        .lines()
        .filter_map(|l| {
            let (k, v) = l.split_once('=')?;
            Some((k.trim().to_owned(), v.trim().to_owned()))
        })
        .filter(|(k, v)| !k.is_empty() && !v.is_empty())
        .collect()
}

/// `text` with `key = value` in place of the key's last line (its inline
/// comment kept); a key it does not have goes at the end of its section, a
/// section it does not have at the end, as the menu writes it.
fn with_setting(text: &str, key: &str, value: &str, section_name: &str) -> String {
    let mut lines: Vec<String> = text.trim_start_matches('\u{feff}').lines().map(str::to_owned).collect();
    let line = format!("{key} = {value}");
    if let Some(i) = lines.iter().rposition(|l| entry(l).is_some_and(|(k, _)| k == key)) {
        let comment = lines[i].split_once('=').and_then(|(_, v)| v.find([';', '#']).map(|at| v[at..].trim_end().to_owned()));
        lines[i] = match comment {
            Some(c) => format!("{line} {c}"),
            None => line,
        };
    } else {
        let header = format!("[{section_name}]");
        match lines.iter().position(|l| l.trim() == header) {
            Some(start) => {
                let end = lines[start + 1..].iter().position(|l| l.trim().starts_with('[')).map_or(lines.len(), |n| start + 1 + n);
                let after = (start + 1..end).rev().find(|&i| entry(&lines[i]).is_some()).unwrap_or(start);
                lines.insert(after + 1, line);
            }
            None => {
                lines.push(String::new());
                lines.push(header);
                lines.push(line);
            }
        }
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

/// Whether the environment (or `wool run`'s command line, which the
/// launcher never gives these) fixes an option: the variable's name.
fn fixed_by(first: Option<&'static str>) -> Option<&'static str> {
    let var = first?;
    (!var.starts_with("--") && std::env::var_os(var).is_some_and(|v| !v.is_empty())).then_some(var)
}

/// The layer's default of an option as the game's menu shows it: the DLSS
/// preset's goes by the card.
fn layer_default(target: Target) -> Option<&'static str> {
    match target {
        Target::DlssPreset => Some(card().map_or("K", |c| c.dlss_preset)),
        other => other.layer_default(),
    }
}

/// An option's place among its values: for a setting, 0 is `default` and
/// `n` its choice `n - 1`; for a start option, its value's index.
fn setting_index(s: &Setting, value: Option<&str>) -> usize {
    let Some(v) = value.filter(|v| !v.eq_ignore_ascii_case("default")) else { return 0 };
    if let Some(i) = s.choices.iter().position(|c| c.text.eq_ignore_ascii_case(v)) {
        return i + 1;
    }
    if let Some((_, i)) = s.gone(v) {
        return i.map_or(0, |i| i + 1);
    }
    if let Some((_, i)) = s.retired(v) {
        return i + 1;
    }
    v.parse::<f64>().ok().and_then(|n| s.choices.iter().position(|c| (c.value - n).abs() < 1e-4)).map_or(0, |i| i + 1)
}

fn start_index(o: &Start, value: Option<&str>) -> usize {
    value.and_then(|v| o.values.iter().position(|(x, _)| *x == v)).unwrap_or_else(|| default_of(o))
}

/// The page's options, sections and groups for the language `lang`, with
/// the values the files hold now.
pub fn table(paths: &Paths, lang: &str) -> Value {
    wool_core::i18n::set_language(game_language(lang));
    IN_ARABIC.store(lang == "ar", Ordering::Relaxed);
    let set = settings_values(&std::fs::read_to_string(paths.game_settings()).unwrap_or_default());
    let menu = menu_values(&std::fs::read_to_string(paths.menu()).unwrap_or_default());
    let pick = |k: &str| setting(k).map(|s| setting_index(s, set.get(k).map(String::as_str)));
    // Rows the menu dims, by what the others are set to.
    let upscaler_on = pick("upscaler").is_none_or(|i| i != 1);
    let dlss = dlss_chosen(&set);
    let hdr = setting("hdr").zip(pick("hdr")).is_some_and(|(s, i)| i > 0 && s.choices[i - 1].text == "on");
    let lacks = max_rt_lacks(paths);
    let neural_lacks = neural_lacks(paths);
    let neural = setting(NEURAL).zip(pick(NEURAL)).is_some_and(|(s, i)| i > 0 && s.choices[i - 1].text == "on");
    let console = chosen_console(paths);
    let max_rt = max_rt_runs(&set, console, lacks);
    let unused = |key: &str| -> Option<String> {
        match key {
            MAX_RT => lacks.map(|l| t(l.key())).or_else(|| (!dlss).then(|| t("look.max_rt.not_dlss"))),
            NEURAL | NEURAL_SIZE => neural_unused(key, neural_lacks, upscaler_on, neural).map(t),
            "dlss_preset" if max_rt => Some(t("look.unused.max_rt_model")),
            _ if key.starts_with("hdr_") && !hdr => Some(t("look.unused.hdr")),
            "dlss_preset" if !dlss => Some(t("look.unused.dlss_preset")),
            "upscaler_sharpener" if !dlss => Some(t("look.unused.dlss_preset")),
            "upscaler_sharpener" if setting("upscaler_sharpening").zip(pick("upscaler_sharpening")).is_some_and(|(s, i)| i > 0 && s.choices[i - 1].value == 0.0) => {
                Some(t("look.unused.sharpening_off"))
            }
            "taa" if upscaler_on => Some(t("look.unused.taa")),
            _ => None,
        }
    };
    let sections: Vec<Value> = LAYOUT
        .iter()
        .map(|(tab, groups)| {
            let groups: Vec<Value> = groups
                .iter()
                .map(|(name, keys)| {
                    let opts: Vec<Value> = keys
                        .iter()
                        .filter_map(|k| match k.strip_prefix('+') {
                            Some(key) => {
                                let o = start(key)?;
                                let names: Vec<String> = o.values.iter().map(|(_, n)| t(n)).collect();
                                let swatches: Vec<&str> = o.values.iter().filter_map(|(v, _)| SWATCHES.iter().find(|s| s.0 == *v).map(|s| s.1)).collect();
                                // An off and on pair shows as a toggle: the place of "on".
                                let toggle = (o.values.len() == 2 && o.values.iter().all(|(v, _)| matches!(*v, "0" | "1")))
                                    .then(|| o.values.iter().position(|(v, _)| *v == "1"));
                                Some(json!({
                                    "key": key, "file": "menu_style.ini", "toggle": toggle,
                                    "values": o.values.iter().map(|(v, _)| *v).collect::<Vec<_>>(),
                                    "label": t(&format!("look.start.{key}.label")), "about": t(&format!("look.start.{key}.about")),
                                    "choices": names, "cur": start_index(o, menu.get(key).map(String::as_str)), "def": default_of(o),
                                    "swatches": if swatches.len() == o.values.len() { json!(swatches) } else { Value::Null },
                                    "fixed": fixed_by(o.first).map(|v| text_with("look.start.fixed_by", v)),
                                    "unused": Value::Null,
                                }))
                            }
                            None => {
                                let s = setting(k)?;
                                let own = if *k == MAX_RT { Some(if max_rt_by_default(console, lacks) { "on" } else { "off" }) } else { layer_default(s.target) };
                                let default = match own {
                                    Some(d) => format!("{} \u{b7} {}", t("look.default.layer_name"), default_name(s.target, d)),
                                    None => t("look.default.title_name"),
                                };
                                let names: Vec<String> = std::iter::once(default).chain(s.choices.iter().map(|c| choice_name(s.target, c.text))).collect();
                                let label = text(&format!("setting.{k}.label")).unwrap_or(s.label);
                                let about = text(&format!("setting.{k}.about")).unwrap_or(s.about);
                                // A file can ask for it where it cannot run: the engine refuses, and
                                // the row does not show it as on. ("Off" clears the file.)
                                let cur = match *k {
                                    NEURAL if neural_lacks.is_some() => 0,
                                    _ => setting_index(s, set.get(*k).map(String::as_str)),
                                };
                                Some(json!({
                                    "key": k, "file": "settings.ini", "toggle": Value::Null,
                                    "values": std::iter::once("default").chain(s.choices.iter().map(|c| c.text)).collect::<Vec<_>>(),
                                    "label": label, "about": about,
                                    "choices": names, "cur": cur, "def": 0,
                                    "swatches": Value::Null,
                                    "fixed": fixed_by(s.env).map(|v| text_with("menu.note.fixed_by_env", v)),
                                    "unused": unused(k),
                                }))
                            }
                        })
                        .collect();
                    json!({ "name": t(name), "opts": opts })
                })
                .collect();
            json!({ "id": tab.trim_start_matches("look.tab."), "name": t(tab), "groups": groups })
        })
        .collect();
    let runs: Vec<Value> = VRAM_RUNS
        .iter()
        .map(|&(profile, scale, levels, height, lo, hi, n)| json!({ "profile": profile, "scale": scale, "levels": levels, "height": height, "lo": lo, "hi": hi, "runs": n }))
        .collect();
    json!({
        "sections": sections,
        "vram": card_memory().map(|total| json!({ "total": total / (1 << 20), "runs": runs, "last": last_peak(paths) })),
    })
}

/// Option `key` set to its value at `index` (as [`table`] numbers them) and
/// written where the menu keeps it.
pub fn set(paths: &Paths, key: &str, index: usize) -> std::io::Result<()> {
    if let Some(o) = start(key) {
        let Some((value, _)) = o.values.get(index) else { return Err(std::io::ErrorKind::InvalidInput.into()) };
        let path = paths.menu();
        let mut v = menu_values(&std::fs::read_to_string(&path).unwrap_or_default());
        if index == default_of(o) || value.is_empty() {
            v.remove(key);
        } else {
            v.insert(key.to_owned(), (*value).to_owned());
        }
        let text: String = v.iter().map(|(k, x)| format!("{k} = {x}\n")).collect();
        return write(&path, &text);
    }
    let s = setting(key).filter(|s| offered(s.key)).ok_or(std::io::ErrorKind::InvalidInput)?;
    let value = match index {
        0 => "default",
        n => s.choices.get(n - 1).ok_or(std::io::ErrorKind::InvalidInput)?.text,
    };
    let path = paths.game_settings();
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    write(&path, &with_setting(&text, key, value, section(s.page)))
}

/// Whether the page offers setting `key`.
fn offered(key: &str) -> bool {
    LAYOUT.iter().flat_map(|(_, groups)| groups.iter()).flat_map(|(_, keys)| keys.iter()).any(|k| *k == key)
}

fn write(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether the next start runs with Max Ray Tracing, by the launcher's own console.
    fn max_rt(paths: &Paths) -> bool {
        shader_choices(paths, chosen_console(paths)).max_rt
    }

    /// The start options here are the menu's own: the same keys, values
    /// and what fixes them, read from its table's source.
    #[test]
    fn the_start_options_are_the_menus() {
        let src = include_str!("../../../crates/wool-hle/src/settings/extra.rs");
        let table = &src[src.find("pub(super) const STARTS").expect("the menu's table")..];
        let table = &table[..table.find("\n];").expect("its end")];
        let one_line: String = table.split_whitespace().collect::<Vec<_>>().join(" ");
        for o in STARTS {
            let at = one_line.find(&format!("key: \"{}\"", o.key)).unwrap_or_else(|| panic!("{} is in the menu", o.key));
            let entry = &one_line[at..one_line[at..].find("Start {").map_or(one_line.len(), |n| at + n)];
            for (value, name) in o.values {
                assert!(
                    entry.contains(&format!("(\"{value}\", \"{name}\")")) || (o.values == OFF_ON && entry.contains("values: OFF_ON")) || (o.values == ON_OFF && entry.contains("values: ON_OFF")),
                    "{}: the menu offers {value} ({name})",
                    o.key
                );
            }
            match o.first {
                Some(f) => assert!(entry.contains(&format!("first: Some(\"{f}\")")), "{} is fixed by {f}", o.key),
                None => assert!(entry.contains("first: None"), "{}", o.key),
            }
            let values = &entry[entry.find("values:").unwrap_or(0)..entry.find("first: Some(").or_else(|| entry.find("first: None")).unwrap_or(entry.len())];
            let count = values.matches("(\"").count();
            if !entry.contains("values: OFF_ON") && !entry.contains("values: ON_OFF") {
                assert_eq!(count, o.values.len(), "{} has as many values as the menu's", o.key);
            }
        }
    }

    #[test]
    fn a_runs_peak_is_read_from_its_log() {
        let log = "x\n  card memory, the system's count: the card's own in use 3654 MB of a budget of 15277 MB\nINFO card memory, the system's count: the card's own in use 8176 MB of a budget of 15277 MB, the PC's\n";
        assert_eq!(peak_in(log), Some(8176));
        assert_eq!(peak_in("x card_mb=1761 peak_card_mb=1807 budget_mb=15277\ny peak_card_mb=9100 budget_mb=1\n"), Some(9100));
        assert_eq!(peak_in("nothing"), None);
    }

    /// Every control the Keys page shows has a name in each language: the page's own, or this.
    #[test]
    fn every_control_has_a_name() {
        let pages = [
            include_str!("../ui/index.html"),
            #[cfg(feature = "release-ui")]
            include_str!("../ui/release/index.html"),
        ];
        for c in wool_core::controls::CONTROLS.iter().filter(|c| c.row) {
            let key = format!("controls.bind.{}.label", c.key);
            assert!(wool_core::i18n::lookup(&key).is_some(), "{key}");
            let own = pages.iter().all(|p| p[p.find("\nar:{").expect("Arabic")..].contains(&format!("{}:'", c.key)));
            assert!(own || arabic(&key).is_some(), "{key} in Arabic");
        }
    }

    /// While the game ends to start again, both pages say that it closes and not that it saves:
    /// the question before it said that progress is lost.
    #[test]
    fn the_restart_does_not_promise_a_save() {
        let said = |page: &'static str| page.split("rsEnding:'").skip(1).map(|t| t.split('\'').next().unwrap()).collect::<Vec<_>>();
        let page = said(include_str!("../ui/index.html"));
        assert_eq!(page.len(), 13);
        #[cfg(feature = "release-ui")]
        assert_eq!(page, said(include_str!("../ui/release/index.html")));
        assert_eq!(page[..2], ["The game is closing.", "اللعبة تتسكّر الحين."]);
        for word in ["sav", "guard", "저장", "保存", "сохран", "speicher", "sauv", "zapis", "salv", "kayd", "儲存"] {
            assert!(!page.iter().any(|t| t.contains(word)), "{word}");
        }
    }

    #[test]
    fn every_option_on_the_page_exists() {
        for key in LAYOUT.iter().flat_map(|(_, g)| g.iter()).flat_map(|(_, k)| k.iter()) {
            match key.strip_prefix('+') {
                Some(k) => assert!(start(k).is_some(), "{k}"),
                None => {
                    assert!(setting(key).is_some_and(Setting::shown), "{key}");
                }
            }
        }
    }

    /// The shadow options: `default`, then the levels, kept under
    /// `[untested]` as the menu keeps them.
    #[test]
    fn the_shadow_options_are_set_before_the_start() {
        let (_, groups) = LAYOUT.iter().find(|(tab, _)| *tab == "look.tab.shadows").expect("the section");
        let keys: Vec<&str> = groups.iter().flat_map(|(_, k)| k.iter().copied()).collect();
        assert_eq!(keys, ["rt_local_shadows", "rt_directional_shadows", "local_shadow_quality", "directional_shadow_quality"]);
        for key in &keys[..2] {
            let s = setting(key).unwrap();
            assert_eq!([None, Some("default"), Some("low"), Some("high"), Some("ultra")].map(|v| setting_index(s, v)), [0, 0, 1, 2, 2]);
            assert!(matches!(s.when, wool_game::settings::When::Start(_)), "{key}");
        }
        let dir = std::env::temp_dir().join(format!("wool-shadow-options-{}", std::process::id()));
        let paths = Paths { root: dir.clone(), bin: dir.join("bin") };
        set(&paths, "rt_local_shadows", 1).unwrap();
        set(&paths, "directional_shadow_quality", 3).unwrap();
        let text = std::fs::read_to_string(paths.game_settings()).unwrap();
        let shown = table(&paths, "en");
        set(&paths, "rt_local_shadows", 0).unwrap();
        let back = settings_values(&std::fs::read_to_string(paths.game_settings()).unwrap());
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(text, "\n[untested]\nrt_local_shadows = low\ndirectional_shadow_quality = ultra\n");
        assert_eq!(back["rt_local_shadows"], "default");
        let section = shown["sections"].as_array().unwrap().iter().find(|s| s["id"] == "shadows").unwrap();
        assert_eq!(section["groups"][0]["opts"][0]["cur"], 1);
        assert_eq!(section["groups"][1]["opts"][1]["cur"], 3);
    }

    /// The HDR levels do nothing without HDR, and the page says so.
    #[test]
    fn the_hdr_levels_are_dimmed_without_hdr() {
        let dir = std::env::temp_dir().join(format!("wool-hdr-options-{}", std::process::id()));
        let paths = Paths { root: dir.clone(), bin: dir.join("bin") };
        let dimmed = || {
            let shown = table(&paths, "en");
            let sections = shown["sections"].as_array().unwrap().clone();
            let opts = sections.iter().flat_map(|s| s["groups"].as_array().unwrap().clone()).flat_map(|g| g["opts"].as_array().unwrap().clone());
            let levels: Vec<bool> = opts.filter(|o| o["key"].as_str().unwrap().starts_with("hdr_")).map(|o| o["unused"].is_string()).collect();
            levels
        };
        let without = dimmed();
        set(&paths, "hdr", 1 + setting("hdr").unwrap().choices.iter().position(|c| c.text == "on").unwrap()).unwrap();
        let with = dimmed();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!((without, with), (vec![true; 4], vec![false; 4]));
        assert!(arabic("look.unused.hdr").is_some());
    }

    /// The row is there on every PC; it is dimmed with its reason where it cannot run, and not
    /// turned on there. The reasons and the row are in Arabic too.
    #[test]
    fn max_ray_tracing_is_offered_where_it_works() {
        let dir = std::env::temp_dir().join(format!("wool-max-rt-{}", std::process::id()));
        let paths = Paths { root: dir.clone(), bin: dir.join("bin") };
        let row = |paths: &Paths, key: &str| {
            let shown = table(paths, "en");
            let sections = shown["sections"].as_array().unwrap().clone();
            sections.iter().flat_map(|s| s["groups"].as_array().unwrap().clone()).flat_map(|g| g["opts"].as_array().unwrap().clone())
                .find(|o| o["key"] == key).unwrap()
        };
        // (off, on: 1 and 2, after the default.)
        let o = row(&paths, MAX_RT);
        assert_eq!((o["cur"].as_u64(), o["values"][2].as_str()), (Some(0), Some("on")));
        assert!(o["unused"].is_string() && refused(&paths, MAX_RT, 2), "the file is not there");
        assert!(!refused(&paths, MAX_RT, 1) && !refused(&paths, MAX_RT, 0) && !refused(&paths, "hdr", 2));
        set(&paths, MAX_RT, 2).unwrap();
        assert!(!max_rt(&paths), "asked for in the file, and it cannot run");
        std::fs::create_dir_all(paths.bin.join("dlss")).unwrap();
        std::fs::write(paths.bin.join("dlss").join(wool_core::card::RECONSTRUCTION_FILE), b"x").unwrap();
        // What is left goes by the card of the PC the test runs on.
        let card_does = card().is_some_and(|c| max_ray_tracing_lacks(c.vendor, &c.name, c.memory, true).is_none());
        assert_eq!((max_rt(&paths), refused(&paths, MAX_RT, 2), row(&paths, MAX_RT)["unused"].is_null()), (card_does, !card_does, card_does));
        assert_eq!(row(&paths, "dlss_preset")["unused"].is_null(), !card_does, "the model is its own");
        // Nothing chosen: by the console, where the card does.
        set(&paths, MAX_RT, 0).unwrap();
        for (console, on) in [("auto", false), ("series-s", false), ("series-x", card_does), ("ps5-pro", card_does)] {
            std::fs::write(dir.join("launcher.json"), format!("{{\"console\": \"{console}\"}}")).unwrap();
            assert_eq!(max_rt(&paths), on, "{console}");
            let word = t(if on { "menu.choice.on" } else { "menu.choice.off" });
            assert!(row(&paths, MAX_RT)["choices"][0].as_str().unwrap().ends_with(&word), "{console}");
        }
        set(&paths, MAX_RT, 1).unwrap();
        assert!(!max_rt(&paths), "turned off stays off");
        set(&paths, MAX_RT, 2).unwrap();
        // Another upscaler: the row says what it needs, and nothing is prepared for it.
        let upscaler = |text: &str| 1 + setting("upscaler").unwrap().choices.iter().position(|c| c.text == text).unwrap();
        assert_eq!(max_rt(&paths), card_does);
        for (index, runs) in [(upscaler("fsr"), false), (upscaler("dlss"), card_does), (upscaler("off"), false), (0, card_does), (upscaler("fsr"), false)] {
            set(&paths, "upscaler", index).unwrap();
            assert_eq!((max_rt(&paths), row(&paths, "dlss_preset")["unused"] == t("look.unused.max_rt_model")), (runs, runs), "upscaler {index}");
        }
        assert!(row(&paths, MAX_RT)["unused"].is_string());
        set(&paths, MAX_RT, 1).unwrap();
        assert!(!max_rt(&paths));
        std::fs::remove_dir_all(&dir).unwrap();
        for key in ["look.unused.dlss_preset", "look.unused.sharpening_off", Lack::Card.key(), Lack::Memory.key(), Lack::File.key(), "look.max_rt.not_dlss", "look.unused.max_rt_model"] {
            assert!(arabic(key).is_some(), "{key}");
        }
    }

    /// What the shaders are made again for: the options they are translated with, and no other.
    #[test]
    fn the_shaders_go_by_the_options_they_are_made_with() {
        let dir = std::env::temp_dir().join(format!("wool-shader-choices-{}", std::process::id()));
        let paths = Paths { root: dir.clone(), bin: dir.join("bin") };
        std::fs::create_dir_all(paths.game_settings().parent().unwrap()).unwrap();
        let now = || shader_choices(&paths, "series-s");
        let first = now();
        // (Not all of them have a row on the page: the game's menu writes them too.)
        let put = |key: &str, value: &str| {
            let text = std::fs::read_to_string(paths.game_settings()).unwrap_or_default();
            write(&paths.game_settings(), &with_setting(&text, key, value, "picture")).unwrap();
        };
        for (key, value) in [("resolution", "1920x1080"), ("hdr", "on"), ("aim_vignette", "off"), ("upscaler_mode", "balanced")] {
            put(key, value);
            assert_eq!(now(), first, "{key}");
        }
        for key in ["depth_of_field", "vignette", "heat_haze"] {
            put(key, "off");
            assert_ne!(now(), first, "{key}");
            put(key, "default");
            assert_eq!(now(), first, "{key} put back");
        }
        // The upscaler, where Max Ray Tracing goes with it: turned on, or by itself on Series X.
        // On a PC that lacks something for it, turned off and on Series S it changes nothing.
        for (beer, console, lacks, counts) in [
            ("on", "series-s", None, true), ("default", "series-x", None, true), ("default", "ps5-pro", None, true),
            ("default", "series-s", None, false), ("off", "series-x", None, false),
            ("on", "series-x", Some(Lack::Card), false), ("default", "series-x", Some(Lack::File), false),
        ] {
            put(MAX_RT, beer);
            let with = |upscaler: &str| {
                put("upscaler", upscaler);
                choices_of(&settings_values(&std::fs::read_to_string(paths.game_settings()).unwrap()), console, lacks)
            };
            let dlss = with("default");
            assert_eq!(dlss.max_rt, counts, "{beer} {console} {lacks:?}");
            assert_eq!(with("dlss"), dlss, "the default is DLSS");
            for other in ["fsr", "off"] {
                assert_eq!(with(other) != dlss, counts, "{beer} {console} {lacks:?}: {other}");
                assert!(!with(other).max_rt);
            }
            assert_eq!(with("dlss"), dlss, "and back");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_setting_is_written_in_its_line_and_section() {
        let text = "; comment\n[picture]\nupscaler = dlss ; why\nframe_rate = default\n[untested]\nbvh_quality = high\n";
        assert_eq!(
            with_setting(text, "upscaler", "fsr", "picture"),
            "; comment\n[picture]\nupscaler = fsr ; why\nframe_rate = default\n[untested]\nbvh_quality = high\n"
        );
        assert_eq!(
            with_setting(text, "gamma", "12", "picture"),
            "; comment\n[picture]\nupscaler = dlss ; why\nframe_rate = default\ngamma = 12\n[untested]\nbvh_quality = high\n"
        );
        assert_eq!(with_setting("", "damage_models_enabled", "off", "untested"), "\n[untested]\ndamage_models_enabled = off\n");
        // A level no longer offered shows as the one in its place.
        let s = setting("shadow_alpha_shadow_quality").unwrap();
        assert_eq!(["low", "high", "ultra", "3"].map(|v| setting_index(s, Some(v))), [1, 3, 3, 3]);
        let s = setting("upscaler").unwrap();
        assert_eq!((setting_index(s, Some("default")), setting_index(s, Some("dlss")), setting_index(s, None)), (0, 2, 0));
        // The frame-rate cap: `auto`, the rates, then the title's own.
        let s = setting("frame_rate").unwrap();
        assert_eq!(["default", "auto", "20", "60", "120", "title"].map(|v| setting_index(s, Some(v))), [0, 1, 2, 5, 8, 9]);
        assert_eq!(layer_default(s.target), Some("60"));
        // The DLSS preset's goes by this PC's card.
        assert_eq!(layer_default(Target::DlssPreset), Some(card().map_or("K", |c| c.dlss_preset)));
        assert!(!s.choices.iter().any(|c| c.value == 0.0), "no choice without a cap");
    }

    /// What the player chose here is read by the engine from the file that has it.
    #[test]
    fn the_window_mode_is_kept_in_the_menus_file() {
        let dir = std::env::temp_dir().join(format!("wool-window-mode-{}", std::process::id()));
        let paths = Paths { root: dir.clone(), bin: dir.join("bin") };
        set(&paths, "display_mode", 1).unwrap();
        assert_eq!(std::fs::read_to_string(paths.menu()).unwrap(), "display_mode = windowed\n");
        set(&paths, "display_mode", 0).unwrap();
        assert_eq!(std::fs::read_to_string(paths.menu()).unwrap(), "");
        assert!(!paths.game_settings().exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn every_row_has_its_texts() {
        let dir = std::env::temp_dir().join(format!("wool-page-rows-{}", std::process::id()));
        let paths = Paths { root: dir.clone(), bin: dir.join("bin") };
        set(&paths, "hair_quality", 4).unwrap();
        assert!(set(&paths, "hair_quality", 9).is_err());
        let shown = table(&paths, "en");
        std::fs::remove_dir_all(&dir).unwrap();
        let opts: Vec<&Value> = shown["sections"].as_array().unwrap().iter()
            .flat_map(|s| s["groups"].as_array().unwrap()).flat_map(|g| g["opts"].as_array().unwrap()).collect();
        let of = |key: &str| *opts.iter().find(|o| o["key"] == key).unwrap();
        assert_eq!(of("hair_quality")["cur"], 4);
        // Every row has its texts, none its key's name.
        assert!(opts.iter().all(|o| !o["label"].as_str().unwrap().contains('.') || o["label"].as_str().unwrap().contains(' ')));
    }

    /// Every text the page can show has its Arabic: tabs, groups, names, helps and
    /// the names of values that are words.
    #[test]
    fn the_whole_page_is_in_arabic() {
        let has = |key: &str| assert!(arabic(key).is_some_and(|t| !t.is_empty()), "{key}");
        for (tab, groups) in LAYOUT {
            has(tab);
            for (name, keys) in *groups {
                has(name);
                for key in *keys {
                    match key.strip_prefix('+') {
                        Some(k) => {
                            has(&format!("look.start.{k}.label"));
                            has(&format!("look.start.{k}.about"));
                            for (_, name) in start(k).unwrap().values.iter().filter(|(_, n)| wool_core::i18n::lookup(n).is_some()) {
                                has(name);
                            }
                        }
                        None => {
                            has(&format!("setting.{key}.label"));
                            has(&format!("setting.{key}.about"));
                        }
                    }
                }
            }
        }
        // No Arabic for a key nothing has.
        let texts: BTreeMap<String, String> = serde_json::from_str(ARABIC).unwrap();
        for (key, text) in &texts {
            let english = wool_core::i18n::lookup(key).unwrap_or_else(|| panic!("{key} is no text"));
            assert_eq!(english.contains("{0}"), text.contains("{0}"), "{key}");
        }
    }

    /// Neural rendering, right above ray tracing: it can be turned on only where it runs, the row
    /// says what the PC lacks, and a file that asks for it all the same is not shown as on.
    #[test]
    fn neural_rendering_is_offered_where_it_works() {
        let (_, groups) = LAYOUT.iter().find(|(tab, _)| *tab == "look.tab.upscaling").unwrap();
        let names: Vec<&str> = groups.iter().map(|(name, _)| *name).collect();
        assert_eq!(names[..3], ["look.section.upscaler", "look.section.neural", "look.section.ray_tracing"]);
        assert_eq!(groups[1].1, [NEURAL, NEURAL_SIZE]);
        // What stands in the way, the PC first.
        for lack in [NeuralLack::Card, NeuralLack::File] {
            for key in [NEURAL, NEURAL_SIZE] {
                assert_eq!(neural_unused(key, Some(lack), true, true), Some(lack.key()));
            }
        }
        assert_eq!([true, false].map(|on| neural_unused(NEURAL, None, on, false)), [None, Some("look.neural.no_upscaler")]);
        assert_eq!([true, false].map(|asked| neural_unused(NEURAL_SIZE, None, true, asked)), [None, Some("look.neural.off")]);
        // On the PC the test runs on, without NVIDIA's file and with it.
        let dir = std::env::temp_dir().join(format!("wool-neural-{}", std::process::id()));
        let paths = Paths { root: dir.clone(), bin: dir.join("bin") };
        let row = |key: &str| {
            let shown = table(&paths, "en");
            let sections = shown["sections"].as_array().unwrap().clone();
            sections.iter().flat_map(|s| s["groups"].as_array().unwrap().clone()).flat_map(|g| g["opts"].as_array().unwrap().clone())
                .find(|o| o["key"] == key).unwrap()
        };
        // (Default, off, on.)
        assert_eq!((row(NEURAL)["cur"].as_u64(), row(NEURAL)["values"][2].as_str()), (Some(0), Some("on")));
        std::fs::create_dir_all(paths.bin.join("dlss")).unwrap();
        for file in [false, true] {
            if file {
                std::fs::write(paths.bin.join("dlss").join(wool_core::card::NEURAL_FILE), b"x").unwrap();
            }
            let runs = file && card().is_some_and(|c| neural_rendering_lacks(c.vendor, &c.name, true).is_none());
            assert_eq!((neural_lacks(&paths).is_none(), refused(&paths, NEURAL, 2)), (runs, !runs));
            assert!(!refused(&paths, NEURAL, 0) && !refused(&paths, NEURAL, 1) && !refused(&paths, NEURAL_SIZE, 2));
            // By hand in the file.
            set(&paths, NEURAL, 2).unwrap();
            let o = row(NEURAL);
            assert_eq!((o["cur"].as_u64(), o["unused"].is_null()), (Some(if runs { 2 } else { 0 }), runs));
            assert_eq!(row(NEURAL_SIZE)["unused"].is_null(), runs);
            set(&paths, NEURAL, 1).unwrap();
            assert_eq!(settings_values(&std::fs::read_to_string(paths.game_settings()).unwrap())[NEURAL], "off");
        }
        std::fs::remove_dir_all(&dir).unwrap();
        for key in [NeuralLack::Card.key(), NeuralLack::File.key(), "look.neural.no_upscaler", "look.neural.off"] {
            assert!(arabic(key).is_some(), "{key}");
        }
    }

    /// The weather's three choices have their Arabic, go into the file as the F1 menu reads them,
    /// and one that menu wrote is the one shown here.
    #[test]
    fn the_weathers_choice_is_the_same_here_and_in_the_menu() {
        let dir = std::env::temp_dir().join(format!("wool-weather-{}", std::process::id()));
        let paths = Paths { root: dir.clone(), bin: dir.join("bin") };
        let row = || {
            let shown = table(&paths, "en");
            let general = shown["sections"].as_array().unwrap().iter().find(|s| s["id"] == "general").unwrap().clone();
            general["groups"].as_array().unwrap().iter().flat_map(|g| g["opts"].as_array().unwrap()).find(|o| o["key"] == "varied_weather").unwrap().clone()
        };
        assert_eq!(row()["values"], json!(["default", "off", "calm", "fast"]));
        let names = ["off", "calm", "fast"].map(|c| arabic(&format!("menu.choice.{c}")));
        assert_eq!(names, [Some("مطفي"), Some("هادي"), Some("سريع")]);
        for (index, value) in ["default", "off", "calm", "fast"].into_iter().enumerate() {
            set(&paths, "varied_weather", index).unwrap();
            let text = std::fs::read_to_string(paths.game_settings()).unwrap();
            assert!(text.contains(&format!("[picture]\nvaried_weather = {value}\n")), "{text}");
        }
        for (value, index) in [("calm", 2), ("off", 1), ("fast", 3), ("default", 0)] {
            std::fs::write(paths.game_settings(), format!("[picture]\nupscaler = dlss\nvaried_weather = {value}\n")).unwrap();
            assert_eq!(row()["cur"], index, "{value}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The page's levels and rates are the engine's own table: each choice by its
    /// text and in its order, and one written here is read there as that choice.
    #[test]
    fn the_pages_choices_are_the_engines() {
        let dir = std::env::temp_dir().join(format!("wool-page-table-{}", std::process::id()));
        let paths = Paths { root: dir.clone(), bin: dir.join("bin") };
        let shown = table(&paths, "en");
        let opts: Vec<Value> = shown["sections"].as_array().unwrap().iter()
            .flat_map(|s| s["groups"].as_array().unwrap()).flat_map(|g| g["opts"].as_array().unwrap()).cloned().collect();
        for s in SETTINGS.iter().filter(|s| offered(s.key)) {
            assert!(s.shown(), "{}", s.key);
            let o = opts.iter().find(|o| o["key"] == s.key).unwrap();
            let there: Vec<&str> = std::iter::once("default").chain(s.choices.iter().map(|c| c.text)).collect();
            assert_eq!(o["values"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect::<Vec<_>>(), there, "{}", s.key);
            assert_eq!(o["choices"].as_array().unwrap().len(), there.len());
            for i in 0..there.len() {
                set(&paths, s.key, i).unwrap();
                let file = settings_values(&std::fs::read_to_string(paths.game_settings()).unwrap());
                assert_eq!((file[s.key].as_str(), setting_index(s, Some(&file[s.key]))), (there[i], i), "{}", s.key);
            }
        }
        std::fs::remove_dir_all(&dir).unwrap();
        // Every option the engine's menu shows outside its Experimental page is here too.
        let page = |key: &str| offered(key) || ["language", "gamma"].contains(&key);
        for s in SETTINGS.iter().filter(|s| s.shown() && s.page == Page::Picture) {
            assert!(page(s.key), "{} is in the menu and not here", s.key);
        }
    }

    #[test]
    fn only_an_rtx_50_on_the_slow_drivers_is_told() {
        // 32.0.16.1692 is NVIDIA's 616.92, 32.0.16.2140 its 621.40.
        let driver = |build: u64, revision: u64| 32 << 48 | build << 16 | revision;
        let told = |name: &str, d: u64| slow_driver_of(0x10de, name, d);
        assert_eq!(told("NVIDIA GeForce RTX 5070 Ti", driver(16, 1692)).as_deref(), Some("616.92"));
        assert_eq!(told("NVIDIA GeForce RTX 5090 Laptop GPU", driver(16, 2099)).as_deref(), Some("620.99"));
        assert_eq!(told("NVIDIA GeForce RTX 5070 Ti", driver(16, 2140)), None);
        assert_eq!(told("NVIDIA GeForce RTX 5070 Ti", driver(16, 1599)), None);
        assert_eq!(told("NVIDIA GeForce RTX 4080 SUPER", driver(16, 1692)), None);
        assert_eq!(told("NVIDIA RTX 5000 Ada Generation", driver(16, 1692)), None);
        assert_eq!(slow_driver_of(0x1002, "RTX 5070", driver(16, 1692)), None);
    }
}
