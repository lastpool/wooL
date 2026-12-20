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
//! Left out, as they stay in F1 only or are elsewhere in the launcher: the
//! console, the controls and the language (Settings), the mouse lines of
//! `controls.ini` (Controls), the performance preset (an action that keeps
//! a backup), the shader heap, and the Experimental tab.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::{Value, json};
use wool_game::settings::{Page, SETTINGS, Setting, Target};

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
    Start { key: "mfg_unlocker", values: OFF_ON, first: Some("WOOL_MFG_UNLOCKER") },
    Start { key: "fg_backend", values: &[("ngx", "look.fg_backend.wool"), ("streamline", "Streamline")], first: Some("WOOL_FG_BACKEND") },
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
    Start { key: "record_priority", values: ON_OFF, first: Some("WOOL_RECORD_PRIORITY") },
];

/// The page's sections and their groups, as the F1 menu's tabs and
/// sections (its `LAYOUT`): `+key` is a start option, else a setting.
const LAYOUT: &[(&str, &[(&str, &[&str])])] = &[
    ("look.tab.general", &[("look.section.gameplay", &["damage_models_enabled"])]),
    (
        "look.tab.display",
        &[
            ("look.section.output", &["+display_mode", "resolution", "+stretch", "frame_rate"]),
            ("look.section.image", &["gamma", "exposure", "motion_blur", "motion_blur_limit", "motion_blur_scale"]),
        ],
    ),
    (
        "look.tab.upscaling",
        &[
            ("look.section.upscaler", &["upscaler", "scaling_mode", "upscaler_mode", "dlss_preset", "upscaler_sharpening"]),
            ("look.section.detail", &["taa"]),
        ],
    ),
    (
        "look.tab.frames",
        &[
            ("look.section.generation", &["frame_generation", "frame_generator", "+fg_backend"]),
            ("look.section.latency", &["reflex"]),
            ("look.section.compat", &["+mfg_unlocker"]),
            ("look.section.advanced", &["+record_priority"]),
        ],
    ),
    (
        "look.tab.hud",
        &[
            ("look.section.radar", &["hud_placement", "hud_scale"]),
            ("look.section.panels", &["+perf_overlay", "+panel_corner", "+panel_scale", "+panel_opacity", "+panel_color"]),
            ("look.section.panel_small", &["+panel_small_detail"]),
        ],
    ),
    ("look.tab.controls", &[("look.section.camera", &["first_person"]), ("look.section.pad", &["+prompts", "+ds_triggers"])]),
    ("look.tab.memory", &[("look.section.memory", &["+stream_budget", "+card_budget", "texture_detail", "nvapi_cvv"])]),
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

/// The card's own memory (bytes): the largest of the system's adapters
/// that is not a software one, as DXGI says.
fn card_memory() -> Option<u64> {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIFactory1};
    static FOUND: std::sync::OnceLock<Option<u64>> = std::sync::OnceLock::new();
    *FOUND.get_or_init(|| {
        // SAFETY: a factory of our own, asked for its adapters' descriptions.
        unsafe {
            let factory: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
            let mut best = 0u64;
            for i in 0.. {
                let Ok(adapter) = factory.EnumAdapters1(i) else { break };
                let Ok(desc) = adapter.GetDesc1() else { continue };
                if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0 {
                    best = best.max(desc.DedicatedVideoMemory as u64);
                }
            }
            (best > 0).then_some(best)
        }
    })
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

fn peak_in(text: &str) -> Option<u32> {
    const AT: &str = "the card's own in use ";
    text.lines()
        .filter_map(|l| l.split_once(AT).and_then(|(_, rest)| rest.split(' ').next()?.parse::<u32>().ok()))
        .max()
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

/// The game's locales take the launcher's language where they have it
/// (Arabic, Japanese and Korean show in English).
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
    wool_core::i18n::lookup(key).unwrap_or(key).to_owned()
}

/// A setting's value shown, as the menu names it.
fn choice_name(target: Target, text: &str) -> String {
    if target == Target::Upscaler && text == "off" {
        return t("menu.choice.games_own");
    }
    let key = match text {
        "off" | "on" | "low" | "medium" | "high" | "ultra" | "native" | "quality" | "balanced" | "performance" | "boost" | "full" | "auto" => {
            format!("menu.choice.{text}")
        }
        "ultra quality" => "menu.choice.ultra_quality".into(),
        "ultra performance" => "menu.choice.ultra_performance".into(),
        "1 level down" => "menu.choice.1_level_down".into(),
        "2 levels down" => "menu.choice.2_levels_down".into(),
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

/// An option's place among its values: for a setting, 0 is `default` and
/// `n` its choice `n - 1`; for a start option, its value's index.
fn setting_index(s: &Setting, value: Option<&str>) -> usize {
    let Some(v) = value.filter(|v| !v.eq_ignore_ascii_case("default")) else { return 0 };
    if let Some(i) = s.choices.iter().position(|c| c.text.eq_ignore_ascii_case(v)) {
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
    let set = settings_values(&std::fs::read_to_string(paths.game_settings()).unwrap_or_default());
    let menu = menu_values(&std::fs::read_to_string(paths.menu()).unwrap_or_default());
    let pick = |k: &str| setting(k).map(|s| setting_index(s, set.get(k).map(String::as_str)));
    // Rows the menu dims, by what the others are set to.
    let upscaler_on = pick("upscaler").is_none_or(|i| i != 1);
    let dlss = matches!(pick("upscaler"), Some(0 | 2));
    let ultrawide = set.get("resolution").is_some_and(|r| matches!(r.as_str(), "3440x1440" | "5120x1440"));
    let unused = |key: &str| -> Option<String> {
        match key {
            "dlss_preset" if !dlss => Some(t("look.unused.dlss_preset")),
            "hud_placement" | "hud_scale" if !ultrawide => Some(t("look.unused.radar")),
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
                                    "fixed": fixed_by(o.first).map(|v| wool_core::i18n::format("look.start.fixed_by", &[&v])),
                                    "unused": Value::Null,
                                }))
                            }
                            None => {
                                let s = setting(k)?;
                                let default = match s.target.layer_default() {
                                    Some(d) => format!("{} \u{b7} {}", t("look.default.layer_name"), d),
                                    None => t("look.default.title_name"),
                                };
                                let names: Vec<String> = std::iter::once(default).chain(s.choices.iter().map(|c| choice_name(s.target, c.text))).collect();
                                let label = wool_core::i18n::lookup(&format!("setting.{k}.label")).unwrap_or(s.label);
                                let about = wool_core::i18n::lookup(&format!("setting.{k}.about")).unwrap_or(s.about);
                                Some(json!({
                                    "key": k, "file": "settings.ini", "toggle": Value::Null,
                                    "values": std::iter::once("default").chain(s.choices.iter().map(|c| c.text)).collect::<Vec<_>>(),
                                    "label": label, "about": about,
                                    "choices": names, "cur": setting_index(s, set.get(*k).map(String::as_str)), "def": 0,
                                    "swatches": Value::Null,
                                    "fixed": fixed_by(s.env).map(|v| wool_core::i18n::format("menu.note.fixed_by_env", &[&v])),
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
        assert_eq!(peak_in("nothing"), None);
    }

    #[test]
    fn every_option_on_the_page_exists() {
        for key in LAYOUT.iter().flat_map(|(_, g)| g.iter()).flat_map(|(_, k)| k.iter()) {
            match key.strip_prefix('+') {
                Some(k) => assert!(start(k).is_some(), "{k}"),
                None => assert!(setting(key).is_some(), "{key}"),
            }
        }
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
        let s = setting("upscaler").unwrap();
        assert_eq!((setting_index(s, Some("default")), setting_index(s, Some("dlss")), setting_index(s, None)), (0, 2, 0));
    }
}
