//! The settings menu's new look, as Darner's F1 menu draws it: the whole
//! picture in wooL's menu background (a gradient and palms), the tabs along the top, the rows of the tab
//! on the left and what the row picked does on the right. The rows, their
//! values and what changing them does are the menu's (`super::menu`); this
//! file says which tab and section a row is in and how it all looks.
//!
//! Painted on the processor with GDI (Bahnschrift and Verdana) into a
//! picture the size of the output only when something changes, and blended
//! over the game by each pixel's alpha (`wool_gpu::overlay`): all of it
//! solid, the game not seen behind it. The layout
//! is that of a 1920 x 1080 reference, scaled and kept in a 16:9 area in
//! the middle.

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::Arc;

use wool_game::settings::{Page, When};

use crate::modules::gameinput::mouse;

use super::State;
use super::menu::{self, BACK, CONFIRM, DOWN, LEFT, NEXT_PAGE, PREV_PAGE, RESET, RESET_ALL, RIGHT, UP};

/// Where the cursor is in the new look.
#[derive(Default)]
pub(super) struct Place {
    tab: usize,
    /// Per tab: the row picked (an index into the tab's rows).
    row: Vec<usize>,
    /// Asking whether to reset the tab's options to their defaults.
    ask_reset: bool,
    /// The reset asked is of every tab's options (the general tab's row), not the tab's.
    pub(super) reset_everything: bool,
    /// Asking whether to quit the game.
    pub(super) ask_quit: bool,
    /// The menu opened only to ask that (the pause menu's Exit Game row):
    /// no closes it again.
    pub(super) quit_only: bool,
    /// Choosing a value of the row from its list (Enter opened it): the
    /// value the cursor is on.
    pub(super) choosing: Option<usize>,
    /// The last input came from a pad: its buttons are shown at the foot.
    pub(super) pad: bool,
}

/// A row of a tab: an option (an index into the state's) or one of the
/// layer's own.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Item {
    Opt(usize),
    Console,
    /// The size of the new look's text.
    Text,
    /// NVIDIA's shader heap.
    Heap,
    /// One of `super::extra::STARTS`.
    Start(usize),
    /// Writes every F1 setting to a shareable `.ini` (`super::share`).
    Export,
    /// Reads such a file, chosen in a dialog, and applies it.
    Import,
    /// Starts the game again (two presses).
    Restart,
    /// Ends the game, asked first.
    Quit,
    /// Sets every tab's options to their defaults, asked first.
    ResetAll,
    /// Keyboard driving (takes effect after a restart).
    KeyboardDriving,
    /// Mouse and keyboard on or off, at once.
    Mnk,
    /// The controls profile (`mouse::Profile`).
    Profile,
    /// The key of `mouse::CONTROLS[i]`.
    Bind(usize),
    /// Every control back to a layout, on a second press: Standard PC
    /// (false) or Standard FPS (true).
    Preset(bool),
}

struct Section {
    title: &'static str,
    items: Vec<Item>,
}

struct Tab {
    name: &'static str,
    sections: Vec<Section>,
}

/// The tested options' places: tab, then its sections and their keys. A
/// key that is not an option is passed over; `*` marks the layer's own rows
/// (`*binds`: a row for every key) and `+` its start options.
const LAYOUT: &[(&str, &[(&str, &[&str])])] = &[
    (
        "look.tab.general",
        &[
            // (Two sections: the list shows all of them, quit too, without scrolling.)
            ("look.section.settings", &["language", "*text", "*export", "*import", "*reset_all"]),
            // An option of the title's that is not graphics.
            ("look.section.gameplay", &["damage_models_enabled"]),
            ("look.section.game", &["*restart", "*quit"]),
        ],
    ),
    (
        "look.tab.display",
        &[
            // (The console is the launcher's: it always passes `--console`.)
            ("look.section.output", &["+display_mode", "resolution", "+stretch", "frame_rate"]),
            ("look.section.image", &["gamma", "exposure", "motion_blur", "motion_blur_limit", "motion_blur_scale"]),
        ],
    ),
    (
        "look.tab.controls",
        &[
            ("look.section.mouse", &["*mnk", "+sensitivity", "+invert_y", "+wheel_invert"]),
            ("look.section.camera", &["first_person", "+vehicle_auto_center"]),
            ("look.section.vehicle", &["*keyboard_driving"]),
            ("look.section.pad", &["+controls", "+prompts", "+ds_triggers"]),
            ("look.section.keys", &["*profile", "*binds", "*preset_pc", "*preset_fps"]),
        ],
    ),
    (
        "look.tab.hud",
        &[
            // The radar's rows act only on a native ultrawide output (`unused`).
            ("look.section.radar", &["hud_placement", "hud_scale"]),
            // (The advisor writes to the log only: no row.)
            ("look.section.panels", &["+perf_overlay", "+panel_corner", "+panel_scale", "+panel_opacity", "+panel_color"]),
            ("look.section.panel_small", &["+panel_small_detail"]),
        ],
    ),
    (
        "look.tab.upscaling",
        &[
            ("look.section.upscaler", &["upscaler", "scaling_mode", "upscaler_mode", "dlss_preset", "upscaler_sharpening"]),
            ("look.section.detail", &["taa", "+graphics_preset"]),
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
        "look.tab.memory",
        &[("look.section.memory", &["+stream_budget", "+card_budget", "texture_detail", "*heap", "nvapi_cvv"])],
    ),
];

/// Options kept and applied from the settings file as ever, but shown in no
/// tab: no reader of theirs was found in the title (`desired_fps`,
/// `graphics_quality_preset`, `texture_quality`, `sharpen_intensity`); the
/// layer turns the title's async compute off and runs its own copy queues
/// (`async_compute_enabled`, `transfer_queues_enabled`); and the sync
/// interval counts only with a frame-rate cap of 0, which the cap does not
/// offer.
const HIDDEN: &[&str] = &[
    "sync_interval",
    "desired_fps",
    "graphics_quality_preset",
    "texture_quality",
    "sharpen_intensity",
    "async_compute_enabled",
    "transfer_queues_enabled",
];

/// The tab of the options not yet tested, and its sections by their keys.
const UNTESTED_TAB: &str = "look.tab.experimental";
const UNTESTED_SECTIONS: [&str; 4] = ["look.tab.quality", "look.tab.shadows", "look.tab.textures", "look.tab.water"];

fn untested_tab(key: &str) -> usize {
    if key.contains("shadow") || key.starts_with("rt_") {
        1
    } else if key.starts_with("water") || key.starts_with("volumetrics") {
        3
    } else if key.starts_with("tex_")
        || key.contains("lod")
        || key.contains("texture")
        || key.contains("mip")
        || key.contains("cull")
        || key.contains("decoration")
        || key.starts_with("max_tex")
        || key == "vehicle_hd_count"
    {
        2
    } else {
        0
    }
}

/// The tabs with the options there are, every option in one of them.
fn tabs(s: &State) -> Vec<Tab> {
    let find = |key: &str| s.opts.iter().position(|o| o.def.key == key);
    // A hidden option counts as placed: it goes in no tab.
    let mut placed: Vec<bool> = s.opts.iter().map(|o| HIDDEN.contains(&o.def.key)).collect();
    let mut tabs: Vec<Tab> = LAYOUT
        .iter()
        .map(|(name, sections)| Tab {
            name,
            sections: sections
                .iter()
                .map(|(title, keys)| Section {
                    title,
                    items: {
                        let mut items = Vec::new();
                        for &k in keys.iter() {
                            match k {
                                "*binds" => items.extend((0..mouse::CONTROLS.len()).map(Item::Bind)),
                                "*mnk" => items.push(Item::Mnk),
                                "*profile" => items.push(Item::Profile),
                                "*preset_pc" => items.push(Item::Preset(false)),
                                "*preset_fps" => items.push(Item::Preset(true)),
                                "*text" => items.push(Item::Text),
                                "*heap" => items.push(Item::Heap),
                                "*restart" => items.push(Item::Restart),
                                "*quit" => items.push(Item::Quit),
                                "*reset_all" => items.push(Item::ResetAll),
                                "*export" => items.push(Item::Export),
                                "*import" => items.push(Item::Import),
                                "*keyboard_driving" => items.push(Item::KeyboardDriving),
                                "*console" => items.push(Item::Console),
                                _ => {
                                    if let Some(key) = k.strip_prefix('+') {
                                        items.extend(super::extra::start(key).map(Item::Start));
                                    } else if let Some(o) = find(k).filter(|&o| !HIDDEN.contains(&s.opts[o].def.key)) {
                                        placed[o] = true;
                                        items.push(Item::Opt(o));
                                    }
                                }
                            }
                        }
                        items
                    },
                })
                .collect(),
        })
        .collect();
    // Tested options this layout does not name: under "Other" in the display tab.
    let other: Vec<Item> = (0..s.opts.len())
        .filter(|&o| !placed[o] && s.opts[o].def.page == Page::Picture)
        .map(Item::Opt)
        .collect();
    if let Some(display) = tabs.iter_mut().find(|t| t.name == "look.tab.display") {
        display.sections.push(Section { title: "look.section.other", items: other });
    }
    // The options not yet tested: one tab, a section for each kind.
    let mut untested: Vec<Vec<Item>> = vec![Vec::new(); UNTESTED_SECTIONS.len()];
    for (o, opt) in s.opts.iter().enumerate() {
        if opt.def.page == Page::Untested && !placed[o] {
            untested[untested_tab(opt.def.key)].push(Item::Opt(o));
        }
    }
    let sections = UNTESTED_SECTIONS.iter().zip(untested).map(|(title, items)| Section { title, items }).collect();
    tabs.push(Tab { name: UNTESTED_TAB, sections });
    for t in &mut tabs {
        t.sections.retain(|s| !s.items.is_empty());
    }
    tabs.retain(|t| !t.sections.is_empty());
    tabs
}

fn rows(tab: &Tab) -> Vec<Item> {
    tab.sections.iter().flat_map(|s| s.items.iter().copied()).collect()
}

fn t(key: &str) -> &str {
    wool_core::i18n::text(key)
}

/// The new look's share of a press: `act`, the actions pressed or repeating.
/// How many values a row has and the index of the one it has, in the order
/// the help lists them; none for a row whose value is not chosen here.
fn values_of(s: &State, item: &Item) -> Option<(usize, usize)> {
    match *item {
        Item::Opt(o) if s.opts[o].env.is_none() => Some((s.opts[o].def.choices.len() + 1, menu::index(s.opts[o].wanted))),
        Item::Text => Some((TEXTS.len(), TEXTS.iter().position(|t| t.0 == text_size(s).0).unwrap_or(0))),
        Item::Heap => {
            let now = super::extra::asked().or(super::extra::heap().flatten());
            Some((super::extra::HEAPS.len(), super::extra::HEAPS.iter().position(|&mb| Some(mb) == now).unwrap_or(0)))
        }
        Item::Start(i) if !super::extra::fixed(i) => Some((super::extra::STARTS[i].values.len(), super::extra::current(s, i))),
        Item::Console if !menu::console_fixed() => Some((2, usize::from(menu::series_s(s)))),
        Item::KeyboardDriving => Some((2, usize::from(mouse::keyboard_driving_wanted()))),
        Item::Mnk if !mnk_fixed() => Some((2, usize::from(mouse::live_enabled()))),
        Item::Profile => Some((mouse::Profile::ALL.len(), profile_index())),
        _ => None,
    }
}

/// The row given its value `to`, an index as [`values_of`] counts.
fn set_to(s: &mut State, item: Item, to: usize) {
    match item {
        Item::Opt(o) => {
            if menu::index(s.opts[o].wanted) != to {
                menu::change(s, o, menu::pick(to));
            }
        }
        Item::Text => menu::set_value(s, "text", (to != 0).then_some(TEXTS[to].0)),
        Item::Heap => {
            let mb = super::extra::HEAPS[to];
            let now = super::extra::asked().or(super::extra::heap().flatten());
            if Some(mb) != now && !super::extra::set_heap(mb) {
                s.menu.note = Some(t("look.heap.refused").to_owned());
            }
        }
        Item::Start(i) => {
            if super::extra::current(s, i) != to {
                super::extra::set(s, i, to);
            }
        }
        Item::Console => {
            if (to == 1) != menu::series_s(s) {
                menu::switch_console(s);
            }
        }
        Item::KeyboardDriving => menu::set_keyboard_driving(s, to != 0),
        Item::Mnk => {
            if (to != 0) != mouse::live_enabled() {
                menu::set_mnk(s, to != 0);
            }
        }
        Item::Profile => {
            if to != profile_index() {
                menu::set_profile(s, mouse::Profile::ALL[to]);
            }
        }
        Item::Restart | Item::Quit | Item::ResetAll | Item::Export | Item::Import | Item::Bind(_) | Item::Preset(_) => {}
    }
}

/// The new look's share of a press: `act`, the actions pressed or repeating.
pub(super) fn act_on(s: &mut State, act: u32) {
    let tabs = tabs(s);
    let n = tabs.len();
    s.menu.look.row.resize(n, 0);
    s.menu.look.tab = s.menu.look.tab.min(n - 1);
    let tab = s.menu.look.tab;
    let list = rows(&tabs[tab]);
    let at = s.menu.look.row[tab].min(list.len().saturating_sub(1));
    let armed = s.menu.note.as_deref() == Some(t("look.restart.again"));
    let preset_armed = s.menu.note.as_deref() == Some(t("look.preset.again"));
    s.menu.note = None;
    // Quit the game? Yes or no, nothing else.
    if s.menu.look.ask_quit {
        if act & CONFIRM != 0 {
            let from_pause_menu = s.menu.look.quit_only;
            s.menu.look.ask_quit = false;
            menu::close(s);
            println!("settings       menu: quitting the game");
            // The title's own way out (its saves and settings written as at any quit).
            let why = if from_pause_menu { "quit from the pause menu" } else { "quit from the menu" };
            crate::modules::lifecycle::end_title(why, Box::new(|| {}));
        } else if act & BACK != 0 {
            s.menu.look.ask_quit = false;
            if s.menu.look.quit_only {
                // Opened from the pause menu's Exit Game row: back to it.
                menu::close(s);
            }
        }
        return;
    }
    // Reset the tab (or every tab)? Yes or no, nothing else.
    if s.menu.look.ask_reset {
        if act & CONFIRM != 0 {
            let items: Vec<Item> = if s.menu.look.reset_everything { tabs.iter().flat_map(rows).collect() } else { list };
            for item in items {
                if let Item::Opt(o) = item
                    && s.opts[o].env.is_none()
                {
                    menu::change(s, o, None);
                }
            }
            s.menu.look.ask_reset = false;
            s.menu.look.reset_everything = false;
        } else if act & BACK != 0 {
            s.menu.look.ask_reset = false;
            s.menu.look.reset_everything = false;
        }
        return;
    }
    // Choosing from the row's list: up and down move, Enter takes, back leaves.
    if let Some(k) = s.menu.look.choosing {
        let Some((n, _)) = list.get(at).and_then(|i| values_of(s, i)) else {
            s.menu.look.choosing = None;
            return;
        };
        if act & UP != 0 {
            s.menu.look.choosing = Some((k + n - 1) % n);
        } else if act & DOWN != 0 {
            s.menu.look.choosing = Some((k + 1) % n);
        } else if act & CONFIRM != 0 {
            s.menu.look.choosing = None;
            set_to(s, list[at], k);
        } else if act & BACK != 0 {
            s.menu.look.choosing = None;
        }
        return;
    }
    if act & UP != 0 {
        s.menu.look.row[tab] = (at + list.len() - 1) % list.len();
    } else if act & DOWN != 0 {
        s.menu.look.row[tab] = (at + 1) % list.len();
    } else if act & PREV_PAGE != 0 {
        s.menu.look.tab = (tab + n - 1) % n;
    } else if act & NEXT_PAGE != 0 {
        s.menu.look.tab = (tab + 1) % n;
    } else if act & RESET_ALL != 0 {
        s.menu.look.ask_reset = true;
        s.menu.look.reset_everything = false;
    } else if act & CONFIRM != 0
        && let Some((n, now)) = list.get(at).and_then(|i| values_of(s, i))
        && n > 2
    {
        s.menu.look.choosing = Some(now);
    } else if act & (LEFT | RIGHT | CONFIRM | RESET) != 0 {
        let back = act & LEFT != 0;
        match list.get(at) {
            Some(Item::Export) => {
                if act & CONFIRM != 0 {
                    s.menu.note = Some(super::share::export(s));
                }
            }
            Some(Item::Import) => {
                if act & CONFIRM != 0 {
                    s.menu.note = Some(super::share::start_import(s));
                }
            }
            Some(Item::Restart) => {
                if act & CONFIRM != 0 {
                    if !armed {
                        s.menu.note = Some(t("look.restart.again").to_owned());
                    } else if !super::extra::restart() {
                        s.menu.note = Some(t("look.restart.failed").to_owned());
                    }
                }
            }
            Some(Item::Quit) => {
                if act & CONFIRM != 0 {
                    s.menu.look.ask_quit = true;
                }
            }
            Some(Item::ResetAll) => {
                if act & CONFIRM != 0 {
                    s.menu.look.ask_reset = true;
                    s.menu.look.reset_everything = true;
                }
            }
            Some(Item::Mnk) if mnk_fixed() => {
                s.menu.note = Some(wool_core::i18n::format("look.start.fixed_by", &[&"WOOL_CONTROLS=pad"]));
            }
            Some(Item::Mnk) => {
                let to = act & RESET != 0 || !mouse::live_enabled();
                if to != mouse::live_enabled() {
                    menu::set_mnk(s, to);
                }
            }
            Some(Item::Profile) => {
                let n = mouse::Profile::ALL.len();
                let now = profile_index();
                let to = if act & RESET != 0 { 0 } else if back { (now + n - 1) % n } else { (now + 1) % n };
                if to != now {
                    menu::set_profile(s, mouse::Profile::ALL[to]);
                }
            }
            Some(&Item::Bind(i)) => {
                if act & RESET != 0 {
                    menu::reset_binding(s, i);
                } else if act & CONFIRM != 0 {
                    menu::start_rebind(s, i);
                }
            }
            Some(&Item::Preset(fps)) => {
                if act & CONFIRM != 0 {
                    if preset_armed {
                        menu::apply_preset(s, fps);
                    } else {
                        s.menu.note = Some(t("look.preset.again").to_owned());
                    }
                }
            }
            Some(Item::Text) => {
                let now = TEXTS.iter().position(|t| t.0 == text_size(s).0).unwrap_or(0);
                let n = TEXTS.len();
                let to = if act & RESET != 0 { 0 } else if back { (now + n - 1) % n } else { (now + 1) % n };
                menu::set_value(s, "text", (to != 0).then_some(TEXTS[to].0));
            }
            Some(Item::Heap) => {
                if act & RESET == 0 {
                    let now = super::extra::asked().or(super::extra::heap().flatten());
                    let to = match now {
                        Some(1024) if !back => 2048,
                        Some(2048) if back => 1024,
                        Some(mb @ (1024 | 2048)) => mb,
                        _ => if back { 2048 } else { 1024 },
                    };
                    if Some(to) != now && !super::extra::set_heap(to) {
                        s.menu.note = Some(t("look.heap.refused").to_owned());
                    }
                }
            }
            Some(&Item::Start(i)) if super::extra::STARTS[i].key == "graphics_preset" => {
                if act & CONFIRM != 0 {
                    super::extra::toggle_performance_preset(s);
                } else if act & RIGHT != 0 {
                    super::extra::apply_performance_preset(s);
                } else if act & (RESET | LEFT) != 0 {
                    super::extra::restore_performance_preset(s);
                }
            }
            Some(&Item::Start(i)) if super::extra::fixed(i) => {
                s.menu.note = Some(t("look.start.fixed").to_owned());
            }
            Some(&Item::Start(i)) => {
                let n = super::extra::STARTS[i].values.len();
                let now = super::extra::current(s, i);
                let to = if act & RESET != 0 {
                    super::extra::default_index(i)
                } else if back {
                    (now + n - 1) % n
                } else {
                    (now + 1) % n
                };
                super::extra::set(s, i, to);
            }
            Some(Item::Console) if menu::console_fixed() => {
                s.menu.note = Some(t("look.console.cli").to_owned());
            }
            Some(Item::Console) => {
                if act & RESET == 0 || menu::series_s(s) {
                    menu::switch_console(s);
                }
            }
            Some(Item::KeyboardDriving) => {
                let now = usize::from(mouse::keyboard_driving_wanted());
                let to = if act & RESET != 0 { 0 } else { 1 - now };
                if to != now {
                    menu::set_keyboard_driving(s, to != 0);
                }
            }
            Some(&Item::Opt(o)) => match s.opts[o].def.env.filter(|_| s.opts[o].env.is_some()) {
                Some(var) => s.menu.note = Some(wool_core::i18n::format("menu.note.fixed_by_env", &[&var])),
                None if act & RESET != 0 => menu::change(s, o, None),
                None => {
                    let count = s.opts[o].def.choices.len() + 1;
                    let now = menu::index(s.opts[o].wanted);
                    let next = if back { (now + count - 1) % count } else { (now + 1) % count };
                    menu::change(s, o, menu::pick(next));
                }
            },
            None => {}
        }
    } else if act & BACK != 0 {
        menu::close(s);
    }
}

/// A row's control at the right of the list.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Control {
    /// Off or on, as a switch.
    Switch(bool),
    /// One of a list: the value and both arrows.
    Choice,
}

/// A line of the list as it is laid out.
#[derive(Clone)]
enum Line {
    Heading(String),
    Row { label: String, value: String, values: Vec<String>, control: Control, dim: bool, pending: bool },
}

/// What the picture shows, read from the state under its lock, so that the
/// painting (at the present) needs nothing of it.
#[derive(Clone)]
struct View {
    chinese: bool,
    title: String,
    tabs: Vec<String>,
    tab: usize,
    lines: Vec<Line>,
    picked: usize,
    help_title: String,
    help_text: String,
    options: Vec<(String, bool)>,
    /// The option the cursor is on while a value is chosen from the list.
    pub(super) choosing: Option<usize>,
    notes: Vec<String>,
    foot_note: Option<String>,
    pad: bool,
    ask_reset: bool,
    /// The text's own scale (letters and button prompts, not the layout).
    text: f32,
    words: Words,
    /// On the Memory tab: the PC and the card's memory, under the list.
    system: Option<System>,
}

/// The Memory tab's System section as shown: the PC's parts, then the card's
/// memory in use and how busy the card is.
#[derive(Clone)]
struct System {
    title: String,
    rows: Vec<(String, String)>,
    used_label: String,
    used: String,
    /// Shares of the card's own memory: ours, and the other programs' (`None` where the system does not say).
    ours: f32,
    others: Option<f32>,
    wool: String,
    others_word: String,
    load: String,
}

/// The System section's figures now ([`wool_gpu::sysinfo`]); `None` before the card is open.
fn system(chinese: bool) -> Option<System> {
    let parts = wool_gpu::sysinfo::parts()?;
    let now = wool_gpu::sysinfo::usage();
    let gb = |b: u64| b as f64 / f64::from(1u32 << 30);
    // A size as sold: 15.7 GB of a card is its 16 GB.
    let size = |b: u64| format!("{} GB", (gb(b) - 0.05).ceil().max(1.0) as u64);
    let or_dash = |v: &str| if v.is_empty() { "\u{2014}".to_owned() } else { v.to_owned() };
    let ours = now.as_ref().map_or(0, |u| u.ours);
    let all = now.as_ref().and_then(|u| u.all).filter(|&a| a >= ours);
    let card = parts.card.max(1) as f32;
    let load = match now.as_ref().and_then(|u| u.busy) {
        Some(b) => format!("{}  {b:.0}%", t("look.system.load")),
        None => format!("{}  \u{2014}", t("look.system.load")),
    };
    Some(System {
        title: upper(t("look.section.system"), chinese),
        rows: vec![
            (t("look.system.cpu").to_owned(), or_dash(&parts.cpu)),
            (t("look.system.ram").to_owned(), if parts.ram > 0 { size(parts.ram) } else { or_dash("") }),
            (t("look.system.gpu").to_owned(), or_dash(&parts.gpu)),
            (t("look.system.vram").to_owned(), size(parts.card)),
            (t("look.system.driver").to_owned(), or_dash(&parts.driver)),
        ],
        used_label: t("look.system.used").to_owned(),
        used: format!("{:.1} / {}", gb(all.unwrap_or(ours)), size(parts.card)),
        ours: ours as f32 / card,
        others: all.map(|a| (a - ours) as f32 / card),
        wool: "wooL".to_owned(),
        others_word: t("look.system.others").to_owned(),
        load,
    })
}

/// Whether the menu shows the System section, whose figures change by the second.
pub(super) fn shows_system(s: &State) -> bool {
    let tabs = tabs(s);
    tabs.get(s.menu.look.tab.min(tabs.len().saturating_sub(1))).is_some_and(|t| t.name == "look.tab.memory")
}

/// The look's own words in the language shown.
#[derive(Clone)]
struct Words {
    buttons: [(String, char); 5],
    reset_title: String,
    reset_text: String,
    yes: String,
    no: String,
}

fn upper(text: &str, chinese: bool) -> String {
    if chinese { text.to_owned() } else { text.to_uppercase() }
}

/// The sizes of the new look's text: kept value, message key, scale (as Darner's).
const TEXTS: [(&str, &str, f32); 4] =
    [("small", "look.text.small", 1.0), ("medium", "look.text.medium", 1.12), ("large", "look.text.large", 1.25), ("xlarge", "look.text.xlarge", 1.4)];

fn text_size(s: &State) -> (&'static str, &'static str, f32) {
    let kept = menu::value(s, "text");
    TEXTS.iter().copied().find(|t| Some(t.0) == kept.as_deref()).unwrap_or(TEXTS[0])
}

/// The text size kept in the menu's file, by its name (`small` when none).
pub(super) fn text_name(s: &State) -> &'static str {
    text_size(s).0
}

/// The names of the text sizes, the default first.
pub(super) fn text_names() -> Vec<&'static str> {
    TEXTS.iter().map(|t| t.0).collect()
}

fn heap_name(mb: Option<u32>) -> String {
    match mb {
        Some(mb) => format!("{mb} MiB"),
        None => format!("512 MiB ({})", t("look.heap.driver_default")),
    }
}

/// The names of `mouse::Profile::ALL`, in its order.
const PROFILE_NAMES: [&str; 3] = ["look.profile.modern", "look.profile.classic", "look.profile.custom"];

fn profile_index() -> usize {
    mouse::Profile::ALL.iter().position(|&p| p == mouse::profile()).unwrap_or(0)
}

/// Whether `WOOL_CONTROLS=pad` keeps mouse and keyboard off.
fn mnk_fixed() -> bool {
    mouse::controls_mode() == mouse::ControlsMode::Pad
}

/// The key of `mouse::CONTROLS[i]` as shown.
fn binding(i: usize) -> String {
    let shown = mouse::format_binding(mouse::CONTROLS[i].key);
    if shown == "(unbound)" { t("look.bind.none").to_owned() } else { shown }
}

/// The console choice as shown: the launcher's names (Light is the
/// smaller memory, High the larger).
fn console_name(series_s: bool) -> &'static str {
    wool_core::i18n::text(if series_s { "look.console.light" } else { "look.console.high" })
}

fn view(s: &State) -> View {
    let chinese = wool_core::i18n::language().starts_with("zh");
    let tabs = tabs(s);
    let tab = s.menu.look.tab.min(tabs.len() - 1);
    let list = rows(&tabs[tab]);
    let at = s.menu.look.row.get(tab).copied().unwrap_or(0).min(list.len().saturating_sub(1));
    let console_words = [console_name(false).to_owned(), console_name(true).to_owned()];
    let mut lines = Vec::new();
    let mut picked = 0;
    let mut n = 0;
    let mut pending_any = false;
    for section in &tabs[tab].sections {
        lines.push(Line::Heading(upper(t(section.title), chinese)));
        for item in &section.items {
            if n == at {
                picked = lines.len();
            }
            n += 1;
            lines.push(match *item {
                Item::Mnk => {
                    let on = mouse::live_enabled();
                    Line::Row {
                        label: t("look.mnk.label").to_owned(),
                        value: t(if on { "menu.choice.on" } else { "menu.choice.off" }).to_owned(),
                        values: vec![t("menu.choice.off").to_owned(), t("menu.choice.on").to_owned()],
                        control: Control::Switch(on),
                        dim: mnk_fixed(),
                        pending: false,
                    }
                }
                Item::Profile => Line::Row {
                    label: t("look.profile.label").to_owned(),
                    value: t(PROFILE_NAMES[profile_index()]).to_owned(),
                    values: PROFILE_NAMES.iter().map(|k| t(k).to_owned()).collect(),
                    control: Control::Choice,
                    dim: false,
                    pending: false,
                },
                Item::Bind(i) => {
                    let value = if menu::rebinding(s) == Some(i) { t("look.bind.listening").to_owned() } else { binding(i) };
                    Line::Row {
                        label: menu::bind_label(i).to_owned(),
                        values: vec![value.clone()],
                        value,
                        control: Control::Choice,
                        dim: false,
                        pending: false,
                    }
                }
                Item::Preset(fps) => Line::Row {
                    label: t(if fps { "look.preset.fps.label" } else { "look.preset.pc.label" }).to_owned(),
                    value: t("look.preset.value").to_owned(),
                    values: vec![t("look.preset.value").to_owned()],
                    control: Control::Choice,
                    dim: false,
                    pending: false,
                },
                Item::Export => Line::Row {
                    label: t("look.share.export.label").to_owned(),
                    value: t("look.share.export.value").to_owned(),
                    values: vec![t("look.share.export.value").to_owned()],
                    control: Control::Choice,
                    dim: false,
                    pending: false,
                },
                Item::Import => Line::Row {
                    label: t("look.share.import.label").to_owned(),
                    value: t("look.share.import.value").to_owned(),
                    values: vec![t("look.share.import.value").to_owned()],
                    control: Control::Choice,
                    dim: false,
                    pending: false,
                },
                Item::Quit => Line::Row {
                    label: t("look.quit.label").to_owned(),
                    value: t("look.quit.value").to_owned(),
                    values: vec![t("look.quit.value").to_owned()],
                    control: Control::Choice,
                    dim: false,
                    pending: false,
                },
                Item::ResetAll => Line::Row {
                    label: t("look.reset_all.label").to_owned(),
                    value: t("look.reset_all.value").to_owned(),
                    values: vec![t("look.reset_all.value").to_owned()],
                    control: Control::Choice,
                    dim: false,
                    pending: false,
                },
                Item::Restart => Line::Row {
                    label: t("look.restart.label").to_owned(),
                    value: t("look.restart.value").to_owned(),
                    values: vec![t("look.restart.value").to_owned()],
                    control: Control::Choice,
                    dim: false,
                    pending: false,
                },
                Item::KeyboardDriving => {
                    let on = mouse::keyboard_driving_wanted();
                    let pending = on != crate::vehicle::keyboard_driving();
                    pending_any |= pending;
                    Line::Row {
                        label: t("controls.keyboard_driving.label").to_owned(),
                        value: t(if on { "menu.choice.on" } else { "menu.choice.off" }).to_owned(),
                        values: vec![t("menu.choice.off").to_owned(), t("menu.choice.on").to_owned()],
                        control: Control::Switch(on),
                        dim: false,
                        pending,
                    }
                }
                Item::Text => Line::Row {
                    label: t("look.text.label").to_owned(),
                    value: t(text_size(s).1).to_owned(),
                    values: TEXTS.iter().map(|x| t(x.1).to_owned()).collect(),
                    control: Control::Choice,
                    dim: false,
                    pending: false,
                },
                Item::Heap => {
                    let read = super::extra::heap();
                    let pending = super::extra::asked().is_some_and(|a| Some(Some(a)) != read);
                    pending_any |= pending;
                    let shown = super::extra::asked().map(Some).or(read);
                    Line::Row {
                        label: t("look.heap.label").to_owned(),
                        value: shown.map_or_else(|| t("look.heap.unknown").to_owned(), heap_name),
                        values: super::extra::HEAPS.iter().map(|&mb| heap_name(Some(mb))).collect(),
                        control: Control::Choice,
                        dim: read.is_none(),
                        pending,
                    }
                }
                Item::Start(i) => {
                    let o = &super::extra::STARTS[i];
                    let at = super::extra::current(s, i);
                    let fixed = super::extra::fixed(i);
                    let values: Vec<String> = o.values.iter().map(|v| super::extra::name(v.1).to_owned()).collect();
                    let off_on = o.values.len() == 2 && o.values.iter().all(|v| v.1.starts_with("menu.choice.o"));
                    Line::Row {
                        label: t(&format!("look.start.{}.label", o.key)).to_owned(),
                        value: values[at].clone(),
                        control: if off_on { Control::Switch(o.values[at].0 == "1") } else { Control::Choice },
                        values,
                        dim: fixed,
                        pending: false,
                    }
                }
                Item::Console => {
                    let chosen = menu::series_s(s);
                    let running = crate::console::current() == crate::console::Console::SeriesS;
                    let pending = !menu::console_fixed() && chosen != running;
                    pending_any |= pending;
                    Line::Row {
                        label: t("look.console.label").to_owned(),
                        value: console_words[usize::from(chosen)].clone(),
                        values: console_words.to_vec(),
                        control: Control::Choice,
                        dim: menu::console_fixed(),
                        pending,
                    }
                }
                Item::Opt(o) => {
                    let opt = &s.opts[o];
                    let label = menu::setting_label(opt.def).to_owned();
                    match &opt.env {
                        Some((text, _)) => Line::Row {
                            label,
                            value: text.clone(),
                            values: vec![text.clone()],
                            control: Control::Choice,
                            dim: true,
                            pending: false,
                        },
                        None => {
                            let values: Vec<String> = std::iter::once(opt.display_text(None))
                                .chain((0..opt.def.choices.len()).map(|i| opt.display_text(Some(i))))
                                .collect();
                            let texts: Vec<&str> = opt.def.choices.iter().map(|c| c.text).collect();
                            let control = match opt.wanted {
                                Some(i) if texts == ["off", "on"] => Control::Switch(i == 1),
                                _ => Control::Choice,
                            };
                            let pending = opt.wanted != opt.running && matches!(opt.when(s.live), When::Start(_));
                            pending_any |= pending;
                            let values: Vec<String> = values.into_iter().enumerate().map(|(j, v)| with_size(s, opt, j.checked_sub(1), v)).collect();
                            let value = with_size(s, opt, opt.wanted, opt.display_text(opt.wanted));
                            Line::Row { label, value, values, control, dim: unused(s, opt), pending }
                        }
                    }
                }
            });
        }
    }
    let (help_title, help_text, options, notes) = match list.get(at) {
        Some(Item::Mnk) => {
            let on = mouse::live_enabled();
            let notes = if mnk_fixed() {
                vec![wool_core::i18n::format("look.start.fixed_by", &[&"WOOL_CONTROLS=pad"])]
            } else {
                Vec::new()
            };
            (
                t("look.mnk.label").to_owned(),
                t("look.mnk.about").to_owned(),
                vec![(t("menu.choice.off").to_owned(), !on), (t("menu.choice.on").to_owned(), on)],
                notes,
            )
        }
        Some(Item::Profile) => (
            t("look.profile.label").to_owned(),
            t("look.profile.about").to_owned(),
            PROFILE_NAMES.iter().enumerate().map(|(j, k)| (t(k).to_owned(), j == profile_index())).collect(),
            Vec::new(),
        ),
        Some(&Item::Bind(i)) => {
            let meta = mouse::CONTROLS[i];
            let default = if meta.default_text == "none" { t("look.bind.none").to_owned() } else { meta.default_text.to_owned() };
            (
                menu::bind_label(i).to_owned(),
                menu::bind_about(i).to_owned(),
                Vec::new(),
                vec![
                    format!("\t{}", wool_core::i18n::format("look.bind.default", &[&default])),
                    format!("\t{}", t("look.bind.how")),
                ],
            )
        }
        Some(&Item::Preset(fps)) => (
            t(if fps { "look.preset.fps.label" } else { "look.preset.pc.label" }).to_owned(),
            t(if fps { "look.preset.fps.about" } else { "look.preset.pc.about" }).to_owned(),
            Vec::new(),
            vec![format!("\t{}", t("look.preset.twice"))],
        ),
        Some(Item::Export) => (
            t("look.share.export.label").to_owned(),
            wool_core::i18n::format("look.share.export.about", &[&super::share::FILE_NAME]),
            Vec::new(),
            vec![t("look.share.effect").to_owned()],
        ),
        Some(Item::Import) => (
            t("look.share.import.label").to_owned(),
            t("look.share.import.about").to_owned(),
            Vec::new(),
            vec![t("look.share.effect").to_owned()],
        ),
        Some(Item::Quit) => (t("look.quit.label").to_owned(), t("look.quit.about").to_owned(), Vec::new(), Vec::new()),
        Some(Item::ResetAll) => (t("look.reset_all.label").to_owned(), t("look.reset_all.about").to_owned(), Vec::new(), Vec::new()),
        Some(Item::Restart) => (
            t("look.restart.label").to_owned(),
            t("look.restart.about").to_owned(),
            Vec::new(),
            Vec::new(),
        ),
        Some(Item::KeyboardDriving) => (
            t("controls.keyboard_driving.label").to_owned(),
            t("controls.about.keyboard_driving").to_owned(),
            vec![
                (t("menu.choice.off").to_owned(), !mouse::keyboard_driving_wanted()),
                (t("menu.choice.on").to_owned(), mouse::keyboard_driving_wanted()),
            ],
            Vec::new(),
        ),
        Some(Item::Text) => (
            t("look.text.label").to_owned(),
            t("look.text.about").to_owned(),
            TEXTS.iter().map(|x| (t(x.1).to_owned(), x.0 == text_size(s).0)).collect(),
            Vec::new(),
        ),
        Some(Item::Heap) => {
            let read = super::extra::heap();
            let mut notes = vec![t("look.heap.admin").to_owned()];
            if read.is_none() {
                notes.push(t("look.heap.unknown").to_owned());
            }
            if let Some(a) = super::extra::asked() {
                notes.push(format!("\t{}", wool_core::i18n::format("look.heap.asked", &[&heap_name(Some(a))])));
            }
            (
                t("look.heap.label").to_owned(),
                t("look.heap.about").to_owned(),
                super::extra::HEAPS.iter().map(|&mb| (heap_name(Some(mb)), read == Some(Some(mb)))).collect(),
                notes,
            )
        }
        Some(&Item::Start(i)) => {
            let o = &super::extra::STARTS[i];
            let at = super::extra::current(s, i);
            // What takes effect at once needs no word of the next start.
            let now = matches!(o.key, "display_mode" | "graphics_preset" | "sensitivity" | "invert_y" | "wheel_invert" | "perf_overlay")
                || o.key.starts_with("panel_")
                || (o.key == "vehicle_auto_center" && crate::vehicle::auto_center_hook_active());
            let mut notes = if now {
                Vec::new()
            } else {
                vec![t("look.console.next").to_owned()]
            };
            if super::extra::fixed(i) {
                notes.push(wool_core::i18n::format("look.start.fixed_by", &[&o.first.unwrap_or("")]));
            }
            (
                t(&format!("look.start.{}.label", o.key)).to_owned(),
                t(&format!("look.start.{}.about", o.key)).to_owned(),
                o.values.iter().enumerate().map(|(j, v)| (super::extra::name(v.1).to_owned(), j == at)).collect(),
                notes,
            )
        }
        Some(Item::Console) => {
            let chosen = menu::series_s(s);
            let running = crate::console::current() == crate::console::Console::SeriesS;
            let mut notes = vec![t("look.console.next").to_owned()];
            if menu::console_fixed() {
                notes.push(t("look.console.cli").to_owned());
            }
            notes.push(format!("\t{}", wool_core::i18n::format("menu.status.this_run", &[&console_name(running)])));
            (
                t("look.console.label").to_owned(),
                t("look.console.about").to_owned(),
                vec![(console_words[0].clone(), !chosen), (console_words[1].clone(), chosen)],
                notes,
            )
        }
        Some(&Item::Opt(o)) => {
            let opt = &s.opts[o];
            // The default named for whose it is: the game's or the layer's.
            let layer = opt.def.target.layer_default().is_some();
            let whose = t(if layer { "look.default.layer_name" } else { "look.default.title_name" });
            // "Default (wooL): DLSS ...", the value known after a colon.
            let detail = if layer {
                let shown = opt.display_text(None);
                let short = wool_core::i18n::text("menu.value.default");
                shown
                    .strip_prefix(short)
                    .map(str::trim)
                    .and_then(|d| d.strip_prefix('('))
                    .and_then(|d| d.strip_suffix(')'))
                    .map(str::to_owned)
            } else {
                opt.title_value()
            };
            let default_text = match detail {
                Some(d) if !d.is_empty() => format!("{whose}: {d}"),
                _ => whose.to_owned(),
            };
            let mut options = vec![(with_size(s, opt, None, default_text), opt.wanted.is_none())];
            options.extend((0..opt.def.choices.len()).map(|i| (with_size(s, opt, Some(i), opt.display_text(Some(i))), opt.wanted == Some(i))));
            let mut notes = Vec::new();
            // Why a dimmed row does nothing now.
            let why = match opt.def.key {
                "taa" => Some("look.unused.taa"),
                "dlss_preset" => Some("look.unused.dlss_preset"),
                "hud_placement" | "hud_scale" => Some("look.unused.radar"),
                "reflex" => Some("look.unused.reflex"),
                _ => None,
            };
            if let Some(key) = why.filter(|_| unused(s, opt)) {
                notes.push(t(key).to_owned());
            }
            if matches!(opt.def.key, "scaling_mode" | "upscaler_mode") {
                let (w, h) = output_size(s);
                notes.push(wool_core::i18n::format("look.res.output", &[&format!("{w} × {h}")]));
                if unused(s, opt) {
                    notes.push(t(if opt.def.key == "scaling_mode" { "look.res.unused_upscaler" } else { "look.res.needs_upscaler" }).to_owned());
                }
            }
            match (&opt.env, opt.def.env) {
                (Some((text, _)), Some(var)) => notes.push(wool_core::i18n::format("menu.effect.env", &[&var, text])),
                _ => {
                    let when = opt.when(s.live);
                    let soon = matches!(when, When::Now | When::Reset);
                    let running = if opt.wanted != opt.running && !soon {
                        wool_core::i18n::format("menu.status.this_run", &[&opt.display_text(opt.running)])
                    } else {
                        super::ours_status(opt.def.target)
                    };
                    // A line after a tab: plain help under the pink note, in white.
                    notes.push(format!("{}\t{running}", super::file::when_localized(when)));
                }
            }
            if s.manager.is_none() && opt.def.target.in_block() {
                notes.push(t("menu.status.no_hooks").to_owned());
            }
            (menu::setting_label(opt.def).to_owned(), menu::setting_about(opt.def).to_owned(), options, notes)
        }
        None => (String::new(), String::new(), Vec::new(), Vec::new()),
    };
    let foot_note = match &s.menu.note {
        Some(note) => Some(note.clone()),
        None if pending_any => Some(t("look.pending_restart").to_owned()),
        None => None,
    };
    // The card's words: quitting, resetting every tab, or resetting this one.
    let asked = if s.menu.look.ask_quit {
        ("look.quit.title", "look.quit.text")
    } else if s.menu.look.reset_everything {
        ("look.reset_all.title", "look.reset_all.text")
    } else {
        ("look.reset.title", "look.reset.text")
    };
    View {
        chinese,
        title: t("look.title").to_owned(),
        tabs: tabs.iter().map(|t_| upper(t(t_.name), chinese)).collect(),
        tab,
        lines,
        picked,
        help_title: upper(&help_title, chinese),
        help_text,
        options,
        choosing: s.menu.look.choosing,
        notes,
        foot_note,
        pad: s.menu.look.pad,
        // The quit question is drawn as the reset one, with its own words.
        ask_reset: s.menu.look.ask_reset || s.menu.look.ask_quit,
        text: text_size(s).2,
        system: if tabs[tab].name == "look.tab.memory" { system(chinese) } else { None },
        words: Words {
            buttons: [
                (upper(t("look.foot.reset_tab"), chinese), 'Y'),
                (upper(t("look.foot.reset_default"), chinese), 'X'),
                (upper(t("look.foot.switch_tab"), chinese), 'T'),
                (upper(t("look.foot.select"), chinese), 'A'),
                (upper(t("look.foot.back"), chinese), 'B'),
            ],
            reset_title: upper(t(asked.0), chinese),
            reset_text: t(asked.1).to_owned(),
            yes: upper(t("look.reset.yes"), chinese),
            no: upper(t("look.reset.no"), chinese),
        },
    }
}

fn opt_of<'a>(s: &'a State, key: &str) -> Option<&'a super::Opt> {
    s.opts.iter().find(|o| o.def.key == key)
}

/// The value an option has in the file (the environment's first), if any.
fn value_of(opt: &super::Opt) -> Option<f64> {
    match &opt.env {
        Some((_, v)) => Some(*v),
        None => opt.wanted.map(|i| opt.def.choices[i].value),
    }
}

/// The output size chosen (at the next start), else the console's default.
fn output_size(s: &State) -> (u32, u32) {
    match opt_of(s, "resolution").and_then(value_of) {
        Some(v) => wool_game::settings::size_of(v),
        None if crate::console::current() == crate::console::Console::SeriesS => (1920, 1080),
        None => (3840, 2160),
    }
}

/// Whether DLSS or FSR upscales (the default is the layer's DLSS or FSR).
fn upscaler_on(s: &State) -> bool {
    opt_of(s, "upscaler").and_then(value_of).is_none_or(|v| v != 0.0)
}

/// Whether the option does nothing as the others stand.
fn unused(s: &State, opt: &super::Opt) -> bool {
    match opt.def.key {
        // Under DLSS or FSR the title runs its FidelityFX path, not its TAA.
        "scaling_mode" | "taa" => upscaler_on(s),
        "upscaler_mode" => !upscaler_on(s),
        // DLSS's model, with another upscaler chosen.
        "dlss_preset" => opt_of(s, "upscaler").and_then(value_of).is_some_and(|v| v != 1.0),
        // The radar's rows act on a native ultrawide output only.
        "hud_placement" | "hud_scale" => wool_core::NATIVE_OUTPUT.get().is_none(),
        "reflex" => wool_gpu::reflex::unavailable(),
        _ => false,
    }
}

/// The render size of a value of the render scale or of the upscaler's mode,
/// after its name: "2/3 · 1280 × 720".
fn with_size(s: &State, opt: &super::Opt, pick: Option<usize>, text: String) -> String {
    let (w, h) = output_size(s);
    let size = match opt.def.key {
        "scaling_mode" => {
            let i = match pick {
                Some(i) => Some(i),
                None => opt.title.map(|v| v as usize),
            };
            i.and_then(|i| opt.def.choices.get(i)).and_then(|c| {
                let (a, b) = c.text.split_once('/')?;
                let (a, b): (f64, f64) = (a.parse().ok()?, b.parse().ok()?);
                Some(((w as f64 * a / b).round() as u32, (h as f64 * a / b).round() as u32))
            })
        }
        "upscaler_mode" => {
            let r = match &opt.env {
                Some((_, v)) => *v,
                None => pick.map_or(0.5, |i| opt.def.choices[i].value),
            };
            let side = |x: u32| (((x as f64 * r) / 16.0).round() as u32 * 16).max(16);
            Some((side(w), side(h)))
        }
        _ => None,
    };
    match size {
        Some((a, b)) => format!("{text} · {a} × {b}"),
        None => text,
    }
}

/// Shows the menu as it stands in the new look, from the next present on.
/// False if it cannot be (the caller closes the menu).
pub(super) fn show(s: &State) -> bool {
    if s.opts.is_empty() {
        return false;
    }
    let v = view(s);
    // A first painting here, small, tells whether GDI paints at all.
    if paint(&v, 320, 180).is_none() {
        return false;
    }
    wool_gpu::overlay::show_painted(Arc::new(move |w, h| paint(&v, w, h)));
    true
}

// ---------------------------------------------------------------- painting

type Rgb = (u8, u8, u8);

/// The menu picture's gradient, each of red, green and blue as
/// `a + b x + c y + d x y + e x² + f y²` over the output (x, y from 0 to 1).
const GROUND: [[f32; 6]; 3] = [
    [113.300, 49.181, -70.201, 12.021, -2.889, 11.401],
    [63.387, 24.891, -34.550, 8.709, -4.762, 3.220],
    [118.881, 31.838, -47.784, 17.595, -5.532, 2.673],
];
/// The palms' colour where they cover the gradient whole.
const PALM: [f32; 3] = [39.0, 13.0, 52.0];
/// How much the palms cover each pixel (0 to 255), a byte a pixel, rows of
/// [`PALMS_W`], of the 1920 x 1080 layout from [`PALMS_AT`] to its bottom
/// right corner.
static PALMS: &[u8] = include_bytes!("menu-palms.bin");
const PALMS_W: usize = 980;
const PALMS_AT: (f32, f32) = (940.0, 539.0);

fn back(x: f32, y: f32) -> [f32; 3] {
    GROUND.map(|[a, b, c, d, e, f]| a + b * x + c * y + d * x * y + e * x * x + f * y * y)
}

/// The palms' cover at (x, y) of [`PALMS`], between its pixels' centres.
fn palms(x: f32, y: f32) -> f32 {
    let rows = PALMS.len() / PALMS_W;
    if x <= -1.0 || y <= -1.0 || x >= PALMS_W as f32 || y >= rows as f32 {
        return 0.0;
    }
    let at = |i: i32, j: i32| -> f32 {
        if i < 0 || j < 0 || i as usize >= PALMS_W || j as usize >= rows {
            0.0
        } else {
            f32::from(PALMS[j as usize * PALMS_W + i as usize])
        }
    };
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let (tx, ty) = (x - i as f32, y - j as f32);
    let top = at(i, j) + (at(i + 1, j) - at(i, j)) * tx;
    let bottom = at(i, j + 1) + (at(i + 1, j + 1) - at(i, j + 1)) * tx;
    (top + (bottom - top) * ty) / 255.0
}

/// The picture behind the quit and reset questions: wooL's quit picture
/// (its colours toned down to the menu's), [`CARD_W`] x [`CARD_H`] RGB, each byte less the one of the pixel to its left
/// (a row's first less 0), deflated.
static CARD: &[u8] = include_bytes!("menu-card.bin");
const CARD_W: usize = 1920;
const CARD_H: usize = 1080;

/// [`CARD`]'s pixels, unpacked once; `None` if they do not unpack.
fn card() -> Option<&'static [u8]> {
    static PIXELS: std::sync::OnceLock<Option<Vec<u8>>> = std::sync::OnceLock::new();
    PIXELS
        .get_or_init(|| {
            let mut px = vec![0u8; CARD_W * CARD_H * 3];
            let (out, rc) = zlib_rs::decompress_slice(&mut px, CARD, zlib_rs::InflateConfig::default());
            if rc != zlib_rs::ReturnCode::Ok || out.len() != px.len() {
                tracing::warn!("menu: the quit picture did not unpack ({rc:?})");
                return None;
            }
            for row in px.chunks_exact_mut(CARD_W * 3) {
                for i in 3..row.len() {
                    row[i] = row[i].wrapping_add(row[i - 3]);
                }
            }
            Some(px)
        })
        .as_deref()
}

/// Covers the whole output `px` (`w` x `h`, BGRA) with [`card`], scaled to
/// fill it and centred, between its pixels' centres. False if it is not there.
fn paint_card(px: &mut [u8], w: u32, h: u32) -> bool {
    let Some(card) = card() else {
        return false;
    };
    let scale = (CARD_W as f32 / w as f32).min(CARD_H as f32 / h as f32);
    let (ox, oy) = ((CARD_W as f32 - w as f32 * scale) / 2.0, (CARD_H as f32 - h as f32 * scale) / 2.0);
    let at = |i: usize, j: usize, c: usize| f32::from(card[(j * CARD_W + i) * 3 + c]);
    for y in 0..h as usize {
        let sy = ((y as f32 + 0.5) * scale + oy - 0.5).clamp(0.0, (CARD_H - 1) as f32);
        let (j, ty) = (sy.floor() as usize, sy.fract());
        let j1 = (j + 1).min(CARD_H - 1);
        for x in 0..w as usize {
            let sx = ((x as f32 + 0.5) * scale + ox - 0.5).clamp(0.0, (CARD_W - 1) as f32);
            let (i, tx) = (sx.floor() as usize, sx.fract());
            let i1 = (i + 1).min(CARD_W - 1);
            let [r, g, b] = [0, 1, 2].map(|c| {
                let top = at(i, j, c) + (at(i1, j, c) - at(i, j, c)) * tx;
                let bottom = at(i, j1, c) + (at(i1, j1, c) - at(i, j1, c)) * tx;
                (top + (bottom - top) * ty).round() as u8
            });
            let o = (y * w as usize + x) * 4;
            px[o..o + 4].copy_from_slice(&[b, g, r, 255]);
        }
    }
    true
}
const WHITE: Rgb = (0xFF, 0xFF, 0xFF);
const IVORY: Rgb = (0xFB, 0xF3, 0xED);
const LILAC: Rgb = (0xD5, 0xA2, 0xD4);
const INK: Rgb = (0x24, 0x00, 0x38);
const PINK: Rgb = (0xFD, 0x74, 0xAF);
const DIM: Rgb = (0xB8, 0x9C, 0xC0);

const TITLE_FACE: &str = "Bahnschrift SemiBold Condensed";
const HEAD_FACE: &str = "Bahnschrift SemiBold Condensed";
const BODY_FACE: &str = "Verdana";
const CHINESE_FACE: &str = "Microsoft YaHei UI";

#[repr(C)]
struct BitmapInfoHeader {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bit_count: u16,
    compression: u32,
    size_image: u32,
    x_pels_per_meter: i32,
    y_pels_per_meter: i32,
    clr_used: u32,
    clr_important: u32,
}

#[repr(C)]
struct BitmapInfo {
    header: BitmapInfoHeader,
    colors: [u32; 1],
}

#[repr(C)]
struct GdiSize {
    cx: i32,
    cy: i32,
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateCompatibleDC(hdc: *mut c_void) -> *mut c_void;
    fn DeleteDC(hdc: *mut c_void) -> i32;
    fn CreateDIBSection(
        hdc: *mut c_void,
        info: *const BitmapInfo,
        usage: u32,
        bits: *mut *mut c_void,
        section: *mut c_void,
        offset: u32,
    ) -> *mut c_void;
    fn SelectObject(hdc: *mut c_void, object: *mut c_void) -> *mut c_void;
    fn DeleteObject(object: *mut c_void) -> i32;
    #[allow(clippy::too_many_arguments)]
    fn CreateFontW(
        height: i32,
        width: i32,
        escapement: i32,
        orientation: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strikeout: u32,
        charset: u32,
        out_precision: u32,
        clip_precision: u32,
        quality: u32,
        pitch_and_family: u32,
        face: *const u16,
    ) -> *mut c_void;
    fn SetBkMode(hdc: *mut c_void, mode: i32) -> i32;
    fn SetTextColor(hdc: *mut c_void, color: u32) -> u32;
    fn TextOutW(hdc: *mut c_void, x: i32, y: i32, text: *const u16, count: i32) -> i32;
    fn GetTextExtentPoint32W(hdc: *mut c_void, text: *const u16, count: i32, size: *mut GdiSize) -> i32;
    fn GdiFlush() -> i32;
}

const TRANSPARENT: i32 = 1;
const ANTIALIASED_QUALITY: u32 = 4;
const DEFAULT_CHARSET: u32 = 1;

type Font = (&'static str, u32, i32);

/// A DIB section to paint on: shapes into its pixels, text with GDI as it
/// comes (GDI leaves the alpha byte of the pixels it touched at 0, which
/// [`Canvas::finish`] makes solid).
struct Canvas {
    dc: *mut c_void,
    bitmap: *mut c_void,
    old: *mut c_void,
    bits: *mut u8,
    w: i32,
    h: i32,
    fonts: HashMap<Font, *mut c_void>,
    chinese: bool,
}

impl Canvas {
    fn new(w: u32, h: u32, chinese: bool) -> Option<Canvas> {
        let info = BitmapInfo {
            header: BitmapInfoHeader {
                size: size_of::<BitmapInfoHeader>() as u32,
                width: w as i32,
                height: -(h as i32),
                planes: 1,
                bit_count: 32,
                compression: 0,
                size_image: 0,
                x_pels_per_meter: 0,
                y_pels_per_meter: 0,
                clr_used: 0,
                clr_important: 0,
            },
            colors: [0],
        };
        // SAFETY: a DC and a DIB section of our own, released in `drop`.
        unsafe {
            let dc = CreateCompatibleDC(std::ptr::null_mut());
            if dc.is_null() {
                return None;
            }
            let mut bits: *mut c_void = std::ptr::null_mut();
            let bitmap = CreateDIBSection(dc, &info, 0, &mut bits, std::ptr::null_mut(), 0);
            if bitmap.is_null() || bits.is_null() {
                DeleteDC(dc);
                return None;
            }
            let old = SelectObject(dc, bitmap);
            SetBkMode(dc, TRANSPARENT);
            Some(Canvas { dc, bitmap, old, bits: bits.cast(), w: w as i32, h: h as i32, fonts: HashMap::new(), chinese })
        }
    }

    fn px(&mut self) -> &mut [u8] {
        // SAFETY: the DIB section's pixels, 4 bytes each, ours while the canvas lives; GDI's
        // drawing so far is finished first.
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, (self.w * self.h * 4) as usize)
        }
    }

    fn font(&mut self, (face, px, weight): Font) -> *mut c_void {
        let face = if self.chinese { CHINESE_FACE } else { face };
        *self.fonts.entry((face, px, weight)).or_insert_with(|| {
            let name: Vec<u16> = face.encode_utf16().chain([0]).collect();
            // SAFETY: a font of our own, deleted in `drop`.
            unsafe { CreateFontW(-(px as i32), 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, 0, 0, ANTIALIASED_QUALITY, 0, name.as_ptr()) }
        })
    }

    fn width(&mut self, text: &str, font: Font) -> f32 {
        let f = self.font(font);
        let wide: Vec<u16> = text.encode_utf16().collect();
        let mut size = GdiSize { cx: 0, cy: 0 };
        // SAFETY: our DC and font; the text and size are ours.
        unsafe {
            SelectObject(self.dc, f);
            GetTextExtentPoint32W(self.dc, wide.as_ptr(), wide.len() as i32, &mut size);
        }
        size.cx as f32
    }

    /// Text at `x` with its middle at `mid`.
    fn text(&mut self, x: f32, mid: f32, text: &str, font: Font, (r, g, b): Rgb) {
        let f = self.font(font);
        let wide: Vec<u16> = text.encode_utf16().collect();
        let top = mid - font.1 as f32 * if font.0 == BODY_FACE { 0.70 } else { 0.62 };
        // SAFETY: our DC and font; the text is ours.
        unsafe {
            SelectObject(self.dc, f);
            SetTextColor(self.dc, u32::from(r) | u32::from(g) << 8 | u32::from(b) << 16);
            TextOutW(self.dc, x.round() as i32, top.round() as i32, wide.as_ptr(), wide.len() as i32);
        }
    }

    fn text_right(&mut self, right: f32, mid: f32, text: &str, font: Font, rgb: Rgb) {
        let w = self.width(text, font);
        self.text(right - w, mid, text, font, rgb);
    }

    /// `text` cut with "…" to fit `room`.
    fn fitted(&mut self, text: &str, font: Font, room: f32) -> String {
        if self.width(text, font) <= room {
            return text.to_owned();
        }
        let chars: Vec<char> = text.chars().collect();
        for n in (0..chars.len()).rev() {
            let cut = chars[..n].iter().collect::<String>().trim_end().to_owned() + "…";
            if self.width(&cut, font) <= room {
                return cut;
            }
        }
        String::new()
    }

    /// `text` broken into lines no wider than `room`.
    fn wrap(&mut self, text: &str, font: Font, room: f32) -> Vec<String> {
        let mut lines = Vec::new();
        let mut line = String::new();
        let cjk = text.chars().any(|c| wool_core::i18n::char_width(c) > 1);
        let pieces: Vec<String> =
            if cjk { text.chars().map(String::from).collect() } else { text.split_whitespace().map(|w| format!("{w} ")).collect() };
        for p in pieces {
            let next = format!("{line}{p}");
            if !line.is_empty() && self.width(next.trim_end(), font) > room {
                lines.push(line.trim_end().to_owned());
                line = p;
            } else {
                line = next;
            }
        }
        if !line.trim().is_empty() {
            lines.push(line.trim_end().to_owned());
        }
        lines
    }

    /// `rgb` over pixel `(x, y)` by `a`; `solid`: the pixel becomes as solid as that much of it.
    fn put(px: &mut [u8], w: i32, h: i32, x: i32, y: i32, (r, g, b): Rgb, a: f32, solid: bool) {
        if x < 0 || y < 0 || x >= w || y >= h || a <= 0.0 {
            return;
        }
        let a = a.min(1.0);
        let i = (y * w + x) as usize * 4;
        let p = &mut px[i..i + 4];
        p[0] = mix(p[0], b, a);
        p[1] = mix(p[1], g, a);
        p[2] = mix(p[2], r, a);
        if solid {
            let old = if p[3] == 0 { 255.0 } else { f32::from(p[3]) };
            p[3] = (old + (255.0 - old) * a).round().clamp(1.0, 255.0) as u8;
        }
    }

    fn rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, rgb: Rgb, a: f32, solid: bool) {
        let (w, h) = (self.w, self.h);
        let px = self.px();
        for y in (y0.floor() as i32).max(0)..(y1.ceil() as i32).min(h) {
            let cy = (y1.min(y as f32 + 1.0) - y0.max(y as f32)).clamp(0.0, 1.0);
            for x in (x0.floor() as i32).max(0)..(x1.ceil() as i32).min(w) {
                let cx = (x1.min(x as f32 + 1.0) - x0.max(x as f32)).clamp(0.0, 1.0);
                Self::put(px, w, h, x, y, rgb, a * cx * cy, solid);
            }
        }
    }

    fn gradient(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, left: Rgb, right: Rgb) {
        let (w, h) = (self.w, self.h);
        let px = self.px();
        let span = (x1 - x0).max(1.0);
        for x in (x0.floor() as i32).max(0)..(x1.ceil() as i32).min(w) {
            let t = ((x as f32 + 0.5 - x0) / span).clamp(0.0, 1.0);
            let cx = (x1.min(x as f32 + 1.0) - x0.max(x as f32)).clamp(0.0, 1.0);
            let c = mix_rgb(left, right, t);
            for y in (y0.floor() as i32).max(0)..(y1.ceil() as i32).min(h) {
                let cy = (y1.min(y as f32 + 1.0) - y0.max(y as f32)).clamp(0.0, 1.0);
                Self::put(px, w, h, x, y, c, cx * cy, true);
            }
        }
    }

    fn outline(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, t: f32, rgb: Rgb, a: f32) {
        self.rect(x0, y0, x1, y0 + t, rgb, a, true);
        self.rect(x0, y1 - t, x1, y1, rgb, a, true);
        self.rect(x0, y0 + t, x0 + t, y1 - t, rgb, a, true);
        self.rect(x1 - t, y0 + t, x1, y1 - t, rgb, a, true);
    }

    /// A shape by its signed distance (negative inside) over its box, smoothed at the edge.
    fn shape(&mut self, (x0, y0, x1, y1): (f32, f32, f32, f32), rgb: Rgb, a: f32, solid: bool, d: impl Fn(f32, f32) -> f32) {
        let (w, h) = (self.w, self.h);
        let px = self.px();
        for y in (y0.floor() as i32 - 1).max(0)..(y1.ceil() as i32 + 1).min(h) {
            for x in (x0.floor() as i32 - 1).max(0)..(x1.ceil() as i32 + 1).min(w) {
                let cover = (0.5 - d(x as f32 + 0.5, y as f32 + 0.5)).clamp(0.0, 1.0);
                if cover > 0.0 {
                    Self::put(px, w, h, x, y, rgb, a * cover, solid);
                }
            }
        }
    }

    fn capsule(&mut self, x: f32, y: f32, w: f32, h: f32, rgb: Rgb) {
        let r = h / 2.0;
        let (ax, bx, cy) = (x + r, x + w - r, y + r);
        self.shape((x, y, x + w, y + h), rgb, 1.0, true, |px, py| {
            let qx = px.clamp(ax, bx);
            ((px - qx).powi(2) + (py - cy).powi(2)).sqrt() - r
        });
    }

    /// A bar over its box with corners of radius `r`: pink going to lilac up to `x = a`, light
    /// stripes `period` apart from there to `x = b`, the dark track (with `track`) from `a` on.
    fn meter(&mut self, (x0, y0, x1, y1): (f32, f32, f32, f32), r: f32, a: f32, b: f32, period: f32, track: bool) {
        let (w, h) = (self.w, self.h);
        let (cx, cy, hx, hy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0, (x1 - x0) / 2.0, (y1 - y0) / 2.0);
        let r = r.min(hx).min(hy);
        let span = (a - x0).max(1.0);
        let px = self.px();
        for y in (y0.floor() as i32).max(0)..(y1.ceil() as i32).min(h) {
            for x in (x0.floor() as i32).max(0)..(x1.ceil() as i32).min(w) {
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                let (qx, qy) = ((fx - cx).abs() - (hx - r), (fy - cy).abs() - (hy - r));
                let d = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - r;
                let cover = (0.5 - d).clamp(0.0, 1.0);
                if cover <= 0.0 {
                    continue;
                }
                if fx < a {
                    Self::put(px, w, h, x, y, mix_rgb(PINK, LILAC, ((fx - x0) / span).clamp(0.0, 1.0)), cover, true);
                    continue;
                }
                if track {
                    Self::put(px, w, h, x, y, INK, 0.43 * cover, true);
                }
                if fx < b {
                    // "/" stripes, their edges smoothed over a pixel.
                    let m = (fx + fy).rem_euclid(period);
                    let on = (m + 0.5).min(period * 0.42 - m + 0.5).clamp(0.0, 1.0);
                    Self::put(px, w, h, x, y, WHITE, 0.47 * cover * on, true);
                }
            }
        }
    }

    fn disc(&mut self, cx: f32, cy: f32, r: f32, rgb: Rgb) {
        self.shape((cx - r, cy - r, cx + r, cy + r), rgb, 1.0, true, |px, py| ((px - cx).powi(2) + (py - cy).powi(2)).sqrt() - r);
    }

    fn ring(&mut self, cx: f32, cy: f32, r: f32, t: f32, rgb: Rgb) {
        self.shape((cx - r - t, cy - r - t, cx + r + t, cy + r + t), rgb, 1.0, true, |px, py| {
            (((px - cx).powi(2) + (py - cy).powi(2)).sqrt() - r).abs() - t / 2.0
        });
    }

    fn line(&mut self, (ax, ay): (f32, f32), (bx, by): (f32, f32), t: f32, rgb: Rgb) {
        let (dx, dy) = (bx - ax, by - ay);
        let len2 = (dx * dx + dy * dy).max(1e-6);
        let r = t / 2.0;
        let b = (ax.min(bx) - r, ay.min(by) - r, ax.max(bx) + r, ay.max(by) + r);
        self.shape(b, rgb, 1.0, true, |px, py| {
            let s = (((px - ax) * dx + (py - ay) * dy) / len2).clamp(0.0, 1.0);
            ((px - ax - s * dx).powi(2) + (py - ay - s * dy).powi(2)).sqrt() - r
        });
    }

    /// A chevron pointing left or right, its middle at `(x, y)`, `h` high.
    fn chevron(&mut self, x: f32, y: f32, h: f32, right: bool, rgb: Rgb) {
        let w = h * 0.45 * if right { 1.0 } else { -1.0 };
        let t = (h * 0.13).max(1.4);
        self.line((x - w / 2.0, y - h / 2.0), (x + w / 2.0, y), t, rgb);
        self.line((x + w / 2.0, y), (x - w / 2.0, y + h / 2.0), t, rgb);
    }

    /// The picture as RGBA: GDI's letters (alpha left at 0) made solid.
    fn finish(mut self) -> Vec<[u8; 4]> {
        self.px().chunks_exact(4).map(|p| [p[2], p[1], p[0], if p[3] == 0 { 255 } else { p[3] }]).collect()
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: objects created by `new` and `font`, deselected before deletion.
        unsafe {
            SelectObject(self.dc, self.old);
            for &f in self.fonts.values() {
                DeleteObject(f);
            }
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

fn mix(a: u8, b: u8, t: f32) -> u8 {
    (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round().clamp(0.0, 255.0) as u8
}

fn mix_rgb(a: Rgb, b: Rgb, t: f32) -> Rgb {
    (mix(a.0, b.0, t), mix(a.1, b.1, t), mix(a.2, b.2, t))
}

/// The reference's measures scaled into the picture: `k` reference pixels to one, and the
/// 16:9 area's corner.
#[derive(Clone, Copy)]
struct Geo {
    k: f32,
    ox: f32,
    oy: f32,
    /// The text's own scale ([`TEXTS`]).
    text: f32,
}

impl Geo {
    fn x(&self, v: f32) -> f32 {
        self.ox + v * self.k
    }
    fn y(&self, v: f32) -> f32 {
        self.oy + v * self.k
    }
    fn s(&self, v: f32) -> f32 {
        v * self.k
    }
    fn px(&self, v: f32) -> u32 {
        (v * self.k * self.text).round().max(8.0) as u32
    }
}

/// A row's control at the right of the list, its middle at `mid`.
#[allow(clippy::too_many_arguments)]
fn draw_control(
    c: &mut Canvas,
    geo: Geo,
    control: Control,
    value: &str,
    values: &[String],
    mid: f32,
    arrow_right: f32,
    picked: bool,
    dim: bool,
    font: Font,
    label_end: f32,
    yes_no: (&str, &str),
) {
    let ink = if picked { INK } else if dim { DIM } else { WHITE };
    let chevron_h = geo.s(17.0);
    match control {
        Control::Switch(on) => {
            // The word, then the switch at the right.
            let (x, wd, ht) = (geo.x(875.0), geo.s(61.0), geo.s(28.0));
            let track = if on { PINK } else if picked { (0xB9, 0xA6, 0xBE) } else { (0x8F, 0x7B, 0x96) };
            c.capsule(x, mid - ht / 2.0, wd, ht, track);
            let r = ht / 2.0 - geo.s(3.0);
            let cx = if on { x + wd - ht / 2.0 } else { x + ht / 2.0 };
            c.disc(cx, mid, r, IVORY);
            c.text_right(geo.x(855.0), mid, if on { yes_no.0 } else { yes_no.1 }, font, ink);
        }
        Control::Choice => {
            // The value, then both arrows at the right.
            let left = geo.x(arrow_right - 36.0);
            let right = geo.x(arrow_right);
            let end = geo.x(855.0);
            let room = (end - label_end - geo.s(40.0)).max(geo.s(200.0));
            let shown = c.fitted(value, font, room);
            c.text_right(end, mid, &shown, font, ink);
            if values.len() > 1 {
                c.chevron(left, mid, chevron_h, false, ink);
                c.chevron(right, mid, chevron_h, true, ink);
            }
        }
    }
}

/// A button's word and its key at the foot, ending at `right`. Where it begins.
#[allow(clippy::too_many_arguments)]
fn foot_button(c: &mut Canvas, geo: Geo, right: f32, mid: f32, word: &str, key: char, pad: bool, px: u32) -> f32 {
    let r = geo.s(17.0) * geo.text;
    let gap = geo.s(14.0) * geo.text;
    let key_font = (HEAD_FACE, geo.px(19.0), 400);
    let boxed = |c: &mut Canvas, k: &str| {
        let kw = c.width(k, key_font);
        let key_w = kw + geo.s(22.0);
        c.outline(right - key_w, mid - r, right, mid + r, geo.s(2.0).max(1.0), WHITE, 1.0);
        c.text(right - key_w + geo.s(11.0), mid, k, key_font, WHITE);
        key_w
    };
    let key_w = if key == 'T' {
        boxed(c, if pad { "LB / RB" } else { "Q / E" })
    } else if pad {
        let cx = right - r;
        c.ring(cx, mid, r - geo.s(1.0), geo.s(2.2), WHITE);
        let k = key.to_string();
        let kf = (HEAD_FACE, geo.px(22.0), 400);
        let kw = c.width(&k, kf);
        c.text(cx - kw / 2.0, mid, &k, kf, WHITE);
        2.0 * r
    } else {
        boxed(
            c,
            match key {
                'A' => "ENTER",
                'X' => "SPACE",
                'Y' => "F",
                _ => "ESC",
            },
        )
    };
    let font = (HEAD_FACE, px, 400);
    let ww = c.width(word, font);
    let x = right - key_w - gap - ww;
    c.text(x, mid, word, font, WHITE);
    x
}

/// The picture of `v` for an output `w` x `h`.
fn paint(v: &View, w: u32, h: u32) -> Option<(u32, u32, Vec<[u8; 4]>)> {
    if w < 64 || h < 36 {
        return None;
    }
    let mut c = Canvas::new(w, h, v.chinese)?;
    let k = (w as f32 / 1920.0).min(h as f32 / 1080.0);
    let geo = Geo { k, ox: (w as f32 - 1920.0 * k) / 2.0, oy: (h as f32 - 1080.0 * k) / 2.0, text: v.text };
    // The background, solid: the gradient of wooL's menu picture over the
    // whole output, and its palms at the bottom right corner, at the layout's
    // scale.
    {
        let (fw, fh) = ((w.max(2) - 1) as f32, (h.max(2) - 1) as f32);
        let (bx, by) = (w as f32 - 1920.0 * k, h as f32 - 1080.0 * k);
        let px = c.px();
        for y in 0..h as usize {
            let fy = y as f32 / fh;
            let my = (y as f32 + 0.5 - by) / k - PALMS_AT.1 - 0.5;
            for x in 0..w as usize {
                let mut col = back(x as f32 / fw, fy);
                if my > -1.0 {
                    let cover = palms((x as f32 + 0.5 - bx) / k - PALMS_AT.0 - 0.5, my);
                    if cover > 0.0 {
                        col = col.map(|c| c * (1.0 - cover));
                        for (c, p) in col.iter_mut().zip(PALM) {
                            *c += p * cover;
                        }
                    }
                }
                let [r, g, b] = col.map(|c| c.round().clamp(0.0, 255.0) as u8);
                let i = (y * w as usize + x) * 4;
                px[i..i + 4].copy_from_slice(&[b, g, r, 255]);
            }
        }
    }
    let line_t = geo.s(1.5).max(1.0);
    let tab_font = (TITLE_FACE, geo.px(27.0), 400);
    let heading_font = (HEAD_FACE, geo.px(35.0), 400);
    let label_font = (BODY_FACE, geo.px(24.0), 400);
    let help_font = (BODY_FACE, geo.px(25.0), 400);
    let help_strong = (BODY_FACE, geo.px(25.0), 600);

    // The title and the tabs.
    c.text(geo.x(33.0), geo.y(45.0), &v.title, (TITLE_FACE, geo.px(37.0), 400), WHITE);
    // As Darner's tab bar: a narrow strip over the list's width, each tab a light see-through
    // block as wide as its name, slanted at both sides, the tab shown white with dark letters.
    // What does not fit is hidden, faded out where it begins; the strip slides so the tab shown
    // is in sight. The keys that turn the tabs at both ends.
    let (ty0, ty1) = (geo.y(77.0), geo.y(112.0));
    let tmid = (ty0 + ty1) / 2.0;
    let (key_l, key_r) = if v.pad { ("LB", "RB") } else { ("Q", "E") };
    let (room0, room1) = (geo.x(76.0), geo.x(1500.0));
    let (pad_x, gap, slant, fade) = (geo.s(15.0), geo.s(6.0), geo.s(6.0), geo.s(56.0));
    let widths: Vec<f32> = v.tabs.iter().map(|n| c.width(n, tab_font) + 2.0 * pad_x).collect();
    let mut starts = Vec::with_capacity(widths.len());
    let mut x = 0.0;
    for wd in &widths {
        starts.push(x);
        x += wd + gap;
    }
    let row_len = x - gap;
    let room = room1 - room0;
    let shown_end = starts[v.tab] + widths[v.tab] + if v.tab + 1 < widths.len() { fade } else { 0.0 };
    let shift = (shown_end - room).max(0.0).min((row_len - room).max(0.0));
    // The strip's ground before the tabs: what hidden parts and the fade go back to.
    let (sx0, sx1) = (0u32, ((room1 + slant * 2.0 + geo.s(400.0)) as u32).min(w));
    let (sy0, sy1) = ((ty0.floor() as u32).saturating_sub(1), (ty1.ceil() as u32 + 1).min(h));
    let ground: Vec<[u8; 4]> = {
        let bits = c.px();
        (sy0..sy1)
            .flat_map(|y| (sx0..sx1).map(move |x| (x, y)))
            .map(|(x, y)| {
                let i = ((y * w + x) * 4) as usize;
                [bits[i], bits[i + 1], bits[i + 2], bits[i + 3]]
            })
            .collect()
    };
    for (i, name) in v.tabs.iter().enumerate() {
        let x0 = room0 + starts[i] - shift;
        let x1 = x0 + widths[i];
        if x1 <= room0 - slant || x0 >= room1 + slant {
            continue;
        }
        let active = i == v.tab;
        let (hh, s) = (ty1 - ty0, slant);
        // Both sides lean as "/": the bottom further left than the top.
        c.shape((x0 - s, ty0, x1 + s, ty1), WHITE, if active { 1.0 } else { 0.16 }, !active, |px, py| {
            let off = s * ((py - ty0) / hh - 0.5);
            (x0 - off - px).max(px - (x1 - off)).max(ty0 - py).max(py - ty1)
        });
        let tw = c.width(name, tab_font);
        c.text(x0 + (widths[i] - tw) / 2.0, tmid, name, tab_font, if active { INK } else { WHITE });
    }
    // Past the ends: the ground again; just inside an end with more hidden past it, a fade to it.
    let (hidden_l, hidden_r) = (shift > 0.5, row_len - shift > room + 0.5);
    {
        let out = c.px();
        for y in sy0..sy1 {
            for x in sx0..sx1 {
                let fx = x as f32 + 0.5;
                let back = if fx < room0 || fx > room1 {
                    1.0
                } else if hidden_r && fx > room1 - fade {
                    (fx - (room1 - fade)) / fade
                } else if hidden_l && fx < room0 + fade {
                    ((room0 + fade) - fx) / fade
                } else {
                    0.0
                };
                if back > 0.0 {
                    let g = ground[((y - sy0) * (sx1 - sx0) + (x - sx0)) as usize];
                    let (i, k) = (((y * w + x) * 4) as usize, back.min(1.0));
                    for b in 0..3 {
                        out[i + b] = (f32::from(out[i + b]) * (1.0 - k) + f32::from(g[b]) * k).round() as u8;
                    }
                    // GDI's letters leave the alpha at 0: the ground's is kept.
                    out[i + 3] = g[3].max(out[i + 3]);
                }
            }
        }
    }
    let right_key = (room0 + row_len.min(room) + geo.s(35.0)).min(room1 + geo.s(35.0));
    for (kname, kx) in [(key_l, geo.x(48.0)), (key_r, right_key)] {
        let kf = (HEAD_FACE, geo.px(19.0), 700);
        let kw = c.width(kname, kf);
        let (bw, bh) = ((kw + geo.s(12.0)).max(geo.s(30.0)), geo.s(22.0));
        c.rect(kx - bw / 2.0, tmid - bh / 2.0, kx + bw / 2.0, tmid + bh / 2.0, WHITE, 1.0, true);
        c.text(kx - kw / 2.0, tmid, kname, kf, INK);
    }

    // The list: rows always 68 high (the list scrolls), a heading 68 high with 30 before it.
    let (top, bottom): (f32, f32) = (171.0, 850.0);
    let mut ys: Vec<(f32, f32)> = Vec::with_capacity(v.lines.len());
    let mut y = top;
    for (i, l) in v.lines.iter().enumerate() {
        if matches!(l, Line::Heading(_)) && i > 0 {
            y += 30.0;
        }
        ys.push((y, y + 68.0));
        y += 68.0;
    }
    let content_end = y;
    let mut scroll: f32 = 0.0;
    if let Some(&(_, end)) = ys.get(v.picked) {
        let at = v.picked;
        let first = if at > 0 && matches!(v.lines[at - 1], Line::Heading(_)) { at - 1 } else { at };
        if end > bottom {
            scroll = end - bottom;
        }
        if ys[first].0 - scroll < top {
            scroll = ys[first].0 - top;
        }
    }
    scroll = scroll.clamp(0.0, (content_end - bottom).max(0.0));
    let (lx0, lx1): (f32, f32) = (33.0, 970.0);
    let arrow_right = 925.0;
    let yes_no = (t("menu.choice.on"), t("menu.choice.off"));
    let mut counter = (0, 0);
    for (i, (l, &(y0, y1))) in v.lines.iter().zip(&ys).enumerate() {
        if matches!(l, Line::Row { .. }) {
            counter.1 += 1;
            if i == v.picked {
                counter.0 = counter.1;
            }
        }
        let (y0, y1) = (y0 - scroll, y1 - scroll);
        if y0 < top - 0.5 || y1 > bottom + 0.5 {
            continue;
        }
        // A heading is not left at the foot without its first row.
        if matches!(l, Line::Heading(_)) && ys.get(i + 1).is_some_and(|&(_, next)| next - scroll > bottom + 0.5) {
            continue;
        }
        let mid = geo.y((y0 + y1) / 2.0);
        match l {
            Line::Heading(title) => c.text(geo.x(lx0), geo.y(y0 + 35.0), title, heading_font, WHITE),
            Line::Row { label, value, values, control, dim, pending } => {
                let picked = i == v.picked;
                let ink = if picked { INK } else if *dim { DIM } else { WHITE };
                if picked {
                    c.gradient(geo.x(lx0), geo.y(y0 + 2.0), geo.x(lx1), geo.y(y1 - 2.0), IVORY, LILAC);
                } else {
                    c.rect(geo.x(lx0), geo.y(y1) - line_t, geo.x(950.0), geo.y(y1), WHITE, 0.18, false);
                }
                if *pending {
                    c.disc(geo.x(lx0 + 7.0), mid, geo.s(3.5), PINK);
                }
                let label = c.fitted(label, label_font, geo.s(520.0));
                c.text(geo.x(lx0 + 16.0), mid, &label, label_font, ink);
                let label_end = geo.x(lx0 + 16.0) + c.width(&label, label_font);
                draw_control(&mut c, geo, *control, value, values, mid, arrow_right, picked, *dim, label_font, label_end, yes_no);
            }
        }
    }
    // Where the row picked is in the list, under it at the left: "17 / 24".
    if counter.0 > 0 {
        let (cf, cy) = ((BODY_FACE, geo.px(23.0), 400), geo.y(879.0));
        let here = counter.0.to_string();
        let rest = format!("  /  {}", counter.1);
        c.text(geo.x(lx0), cy, &here, cf, WHITE);
        let hw = c.width(&here, cf);
        c.text(geo.x(lx0) + hw, cy, &rest, cf, DIM);
    }
    // More above or below: a thin light bar at the list's right, as long as the part shown.
    let total = content_end - top;
    if total > bottom - top + 0.5 {
        let (bx0, bx1) = (geo.x(978.0), geo.x(985.0));
        let shown = (bottom - top) / total;
        let t0 = top + (bottom - top) * (scroll / total);
        let t1 = (t0 + (bottom - top) * shown).min(bottom);
        c.rect(bx0, geo.y(t0), bx1, geo.y(t1), WHITE, 0.3, true);
    }

    // The Memory tab's System section, where the list ends: the PC's parts as plain lines, then
    // the card's memory in use as one bar (ours, then the other programs' striped) and how
    // busy the card is. Left out where it would not fit above the row counter.
    if let Some(sys) = &v.system {
        let y0 = content_end - scroll + 30.0;
        if y0 >= top && y0 + 316.0 <= 866.0 {
            let (sx0, sx1) = (lx0 + 16.0, 934.0);
            let small = (BODY_FACE, geo.px(20.0), 400);
            let tiny = (BODY_FACE, geo.px(17.0), 400);
            c.text(geo.x(lx0), geo.y(y0 + 35.0), &sys.title, heading_font, WHITE);
            let mut ry = y0 + 62.0;
            let lines = sys.rows.iter().map(|(l, v)| (l, v, true)).chain([(&sys.used_label, &sys.used, false)]);
            for (label, value, rule) in lines {
                let mid = geo.y(ry + 17.0);
                c.text(geo.x(sx0), mid, label, small, DIM);
                let room = geo.s(sx1 - sx0 - 24.0) - c.width(label, small);
                let value = c.fitted(value, small, room);
                c.text_right(geo.x(sx1), mid, &value, small, WHITE);
                if rule {
                    c.rect(geo.x(lx0), geo.y(ry + 34.0) - line_t, geo.x(950.0), geo.y(ry + 34.0), WHITE, 0.18, false);
                }
                ry += 34.0;
            }
            let (bx0, bx1, by0, by1) = (geo.x(sx0), geo.x(sx1), geo.y(ry + 4.0), geo.y(ry + 18.0));
            let a = bx0 + (bx1 - bx0) * sys.ours.clamp(0.0, 1.0);
            let b = (a + (bx1 - bx0) * sys.others.unwrap_or(0.0).clamp(0.0, 1.0)).min(bx1);
            let period = geo.s(9.0);
            c.meter((bx0, by0, bx1, by1), (by1 - by0) / 2.0, a, b, period, true);
            // The legend under it: a pink square, a striped one, and the card's load at the right.
            let (mid, sq) = (geo.y(ry + 40.0), geo.s(20.0));
            let mut x = bx0;
            // (Its pink reaches out past it so that the square stays pink.)
            c.meter((x, mid - sq / 2.0, x + sq, mid + sq / 2.0), geo.s(5.0), x + sq * 6.0, x + sq * 6.0, period, false);
            x += sq + geo.s(12.0);
            c.text(x, mid, &sys.wool, tiny, WHITE);
            x += c.width(&sys.wool, tiny) + geo.s(40.0);
            if sys.others.is_some() {
                c.meter((x, mid - sq / 2.0, x + sq, mid + sq / 2.0), geo.s(5.0), x, x + sq, period * 0.8, true);
                x += sq + geo.s(12.0);
                c.text(x, mid, &sys.others_word, tiny, DIM);
            }
            c.text_right(bx1, mid, &sys.load, tiny, DIM);
        }
    }

    // The help on the right: the title level with the first heading, a pink line under it,
    // then the text 39 a line.
    let (hx0, hx1): (f32, f32) = (1182.0, 1869.0);
    let mut hy = top;
    c.text(geo.x(hx0), geo.y(hy + 35.0), &v.help_title, heading_font, WHITE);
    c.rect(geo.x(hx0), geo.y(hy + 63.0), geo.x(hx1), geo.y(hy + 63.0) + line_t, PINK, 0.9, true);
    hy += 109.0;
    let step = 39.0;
    for l in c.wrap(&v.help_text, help_font, geo.s(hx1 - hx0)) {
        c.text(geo.x(hx0), geo.y(hy), &l, help_font, WHITE);
        hy += step;
    }
    // The values are listed only while one is being chosen from them (Enter): the
    // list is the picker, with the cursor on it.
    if v.choosing.is_some() && v.options.len() > 1 {
        hy += 18.0;
        for (n, (o, current)) in v.options.iter().enumerate() {
            if hy > 960.0 {
                break;
            }
            if v.choosing == Some(n) {
                c.rect(geo.x(hx0), geo.y(hy - 19.0), geo.x(hx1), geo.y(hy + 19.0), WHITE, 0.25, true);
                c.rect(geo.x(hx0), geo.y(hy - 19.0), geo.x(hx0 + 6.0), geo.y(hy + 19.0), PINK, 0.9, true);
            }
            c.text(geo.x(hx0 + 26.0), geo.y(hy), o, if *current { help_strong } else { help_font }, if *current { IVORY } else { WHITE });
            hy += 38.0;
        }
    }
    if !v.notes.is_empty() {
        hy += 18.0;
        for note in &v.notes {
            // A line after a tab: plain help under the pink warning, in white.
            let (warn, plain) = note.split_once('\t').unwrap_or((note.as_str(), ""));
            for (part, ink, f) in [(warn, PINK, (BODY_FACE, geo.px(23.0), 400)), (plain, WHITE, help_font)] {
                for l in c.wrap(part, f, geo.s(hx1 - hx0)) {
                    if hy > 990.0 {
                        break;
                    }
                    c.text(geo.x(hx0), geo.y(hy), &l, f, ink);
                    hy += step;
                }
            }
        }
    }

    // The foot: what the menu says, and the buttons.
    let foot_mid = geo.y(1036.0);
    let foot_px = geo.px(30.0);
    let mut right = geo.x(1884.0);
    for (word, key) in v.words.buttons.iter().rev() {
        right = foot_button(&mut c, geo, right, foot_mid, word, *key, v.pad, foot_px);
        right -= geo.s(36.0);
    }
    if let Some(note) = &v.foot_note {
        let f = (BODY_FACE, geo.px(24.0), 400);
        let beside = right - geo.x(33.0);
        let (mid, room) = if c.width(note, f) <= beside { (foot_mid, beside) } else { (geo.y(990.0), geo.s(1851.0)) };
        let note = c.fitted(note, f, room);
        c.text(geo.x(33.0), mid, &note, f, PINK);
    }

    // Reset the tab? Over all of it.
    if v.ask_reset {
        if !paint_card(c.px(), w, h) {
            c.rect(0.0, 0.0, w as f32, h as f32, (0x72, 0x3A, 0x60), 1.0, true);
        }
        let big = (HEAD_FACE, geo.px(80.0), 400);
        let mut yy = 448.0;
        for l in c.wrap(&v.words.reset_title, big, geo.s(900.0)) {
            c.text(geo.x(480.0), geo.y(yy), &l, big, WHITE);
            yy += 86.0;
        }
        let ly = yy - 86.0 + 53.0;
        c.gradient(geo.x(480.0), geo.y(ly), geo.x(1130.0), geo.y(ly) + geo.s(2.0).max(1.0), PINK, mix_rgb(PINK, (0x72, 0x3A, 0x60), 0.8));
        let mut ty = ly + 45.0;
        for l in c.wrap(&v.words.reset_text, help_font, geo.s(620.0)) {
            c.text(geo.x(480.0), geo.y(ty), &l, help_font, WHITE);
            ty += 39.0;
        }
        let mut right = geo.x(1884.0);
        right = foot_button(&mut c, geo, right, foot_mid, &v.words.no, 'B', v.pad, foot_px);
        right -= geo.s(36.0);
        foot_button(&mut c, geo, right, foot_mid, &v.words.yes, 'A', v.pad, foot_px);
    }
    Some((w, h, c.finish()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn untested_tabs() {
        assert_eq!(untested_tab("shadow_soft_shadows"), 1);
        assert_eq!(untested_tab("rt_local_shadows"), 1);
        assert_eq!(untested_tab("water_quality"), 3);
        assert_eq!(untested_tab("tex_lod_scale_hd"), 2);
        assert_eq!(untested_tab("lighting_quality"), 0);
    }

    #[test]
    fn untested_texture_limits_sit_with_the_textures() {
        assert_eq!(untested_tab("max_tex_upgrades_per_frame"), 2);
        assert_eq!(untested_tab("vehicle_hd_count"), 2);
    }

    /// Every key of the layout is an option or a start option, none is hidden,
    /// every hidden key is an option, and every tab, section and note has its
    /// words.
    #[test]
    fn the_layout_names_what_there_is() {
        use wool_game::settings::SETTINGS;
        for key in HIDDEN {
            assert!(SETTINGS.iter().any(|s| s.key == *key), "hidden {key} is no option");
        }
        for (tab, sections) in LAYOUT {
            assert!(wool_core::i18n::lookup(tab).is_some(), "{tab}");
            for (title, keys) in sections.iter() {
                assert!(wool_core::i18n::lookup(title).is_some(), "{title}");
                for key in keys.iter() {
                    assert!(!HIDDEN.contains(key), "{key} is hidden and laid out");
                    if let Some(start) = key.strip_prefix('+') {
                        assert!(super::super::extra::start(start).is_some(), "{key}");
                    } else if !key.starts_with('*') {
                        assert!(SETTINGS.iter().any(|s| s.key == *key), "{key}");
                    }
                }
            }
        }
        for key in ["look.unused.taa", "look.unused.dlss_preset", "look.unused.radar", "look.unused.reflex", "menu.choice.games_own"] {
            assert!(wool_core::i18n::lookup(key).is_some(), "{key}");
        }
    }

    #[test]
    fn controls_tab_includes_keyboard_driving_toggle() {
        let controls = LAYOUT
            .iter()
            .find(|(tab, _)| *tab == "look.tab.controls")
            .expect("controls tab");
        assert!(
            controls
                .1
                .iter()
                .any(|(_, items)| items.contains(&"*keyboard_driving"))
        );
    }

    fn sample(ask_reset: bool) -> View {
        let row = |label: &str, control| Line::Row {
            label: label.into(),
            value: "b".into(),
            values: vec!["a".into(), "b".into()],
            control,
            dim: false,
            pending: true,
        };
        View {
            chinese: false,
            title: "WOOL SETTINGS".into(),
            tabs: (0..7).map(|i| format!("TAB NUMBER {i}")).collect(),
            tab: 5,
            lines: vec![Line::Heading("H".into()), row("one", Control::Choice), row("two", Control::Switch(true))],
            picked: 1,
            help_title: "T".into(),
            help_text: "some help text that wraps".into(),
            options: vec![("a".into(), true), ("b".into(), false)],
            choosing: None,
            notes: vec!["note\tplain".into()],
            foot_note: Some("pending".into()),
            pad: false,
            ask_reset,
            text: 1.0,
            system: None,
            words: Words {
                buttons: [('Y', "RESET ALL"), ('X', "RESET"), ('T', "TAB"), ('A', "SELECT"), ('B', "BACK")].map(|(k, w)| (w.to_owned(), k)),
                reset_title: "RESET?".into(),
                reset_text: "text".into(),
                yes: "YES".into(),
                no: "NO".into(),
            },
        }
    }

    #[test]
    fn paints() {
        for ask in [false, true] {
            let (w, h, px) = paint(&sample(ask), 1280, 720).expect("painted");
            assert_eq!(px.len(), (w * h) as usize);
            assert!(px.iter().any(|p| p[3] == 255));
        }
        // Nothing of the game shows through.
        let (_, _, px) = paint(&sample(false), 1280, 720).unwrap();
        assert!(px.iter().all(|p| p[3] == 255));
    }

    /// The look with the display tab's rows as a player sees them, in
    /// `WOOL_MENU_REAL` (a .ppm file).
    #[test]
    #[ignore = "writes a picture; run with WOOL_MENU_REAL"]
    fn real_look_picture() {
        let Some(path) = std::env::var_os("WOOL_MENU_REAL") else { return };
        let choice = |label: &str, value: &str, values: &[&str], pending: bool| Line::Row {
            label: label.into(),
            value: value.into(),
            values: values.iter().map(|v| (*v).to_owned()).collect(),
            control: Control::Choice,
            dim: false,
            pending,
        };
        let switch = |label: &str, on: bool| Line::Row {
            label: label.into(),
            value: if on { "On" } else { "Off" }.into(),
            values: vec!["Off".into(), "On".into()],
            control: Control::Switch(on),
            dim: false,
            pending: false,
        };
        let mut v = sample(false);
        v.pad = true;
        v.title = "WOOL SETTINGS".into();
        v.tabs = ["DISPLAY", "CONTROLS", "HUD AND STATS", "MEMORY", "UPSCALING", "FRAMES", "QUALITY", "SHADOWS", "TEXTURES", "WATER AND VOLUMETRICS"]
            .map(str::to_owned)
            .to_vec();
        v.tab = 0;
        v.lines = vec![
            Line::Heading("OUTPUT".into()),
            choice("Console", "High · 16 GB", &["High · 16 GB", "Light · 10 GB"], true),
            choice("Window mode", "Full screen", &["Window", "Full screen"], false),
            choice("Resolution", "3840 x 2160", &["title", "1920 x 1080", "2560 x 1440", "3840 x 2160"], true),
            choice("Frame-rate cap", "30", &["default", "30", "40", "60", "off"], false),
            choice("Sync interval", "Default (Game)", &["Default (Game)", "1", "2"], false),
            Line::Heading("PICTURE".into()),
            choice("Gamma", "Default (Game)", &["Default (Game)", "10", "15", "20"], false),
            choice("Exposure (EV)", "+0.5 EV", &["-2.0", "-1.0", "0.0", "+0.5", "+1.0", "+2.0"], false),
            Line::Heading("LANGUAGE".into()),
            choice("Language", "auto", &["auto", "English", "Deutsch"], false),
            switch("Stretch to the window", false),
        ];
        v.picked = 8;
        v.help_title = "EXPOSURE (EV)".into();
        v.help_text = "Live brightness offset in EV for the finished picture (-2.0 to +2.0 EV). Works immediately without restarting.".into();
        v.options = Vec::new();
        v.notes = vec!["Takes effect at once.".into()];
        v.foot_note = Some("Some changes apply when the game restarts.".into());
        v.text = 1.12;
        v.words.buttons = [('Y', "RESET ALL"), ('X', "RESET TO DEFAULT"), ('T', "SWITCH TAB"), ('A', "SELECT"), ('B', "BACK")]
            .map(|(k, w)| (w.to_owned(), k));
        // 16:9 at three sizes and an ultrawide one, beside the file named.
        for (w0, h0) in [(1920, 1080), (2560, 1440), (3840, 2160), (3440, 1440)] {
            let (w, h, px) = paint(&v, w0, h0).unwrap();
            let mut ppm = format!("P6
{w} {h}
255
").into_bytes();
            for p in px {
                ppm.extend_from_slice(&p[..3]);
            }
            let name = std::path::Path::new(&path).with_extension(format!("{w}x{h}.ppm"));
            std::fs::write(name, ppm).unwrap();
        }
    }

    /// A picture of the look in `WOOL_MENU_SHOT` (a .ppm file), to compare with Darner's.
    #[test]
    #[ignore = "writes a picture; run with WOOL_MENU_SHOT"]
    fn look_picture() {
        let Some(path) = std::env::var_os("WOOL_MENU_SHOT") else { return };
        let (w, h, px) = paint(&sample(false), 1920, 1080).unwrap();
        let mut ppm = format!("P6\n{w} {h}\n255\n").into_bytes();
        for p in px {
            ppm.extend_from_slice(&p[..3]);
        }
        std::fs::write(path, ppm).unwrap();
    }
}
