//! The settings menu's new look, as TrustNo1's F1 menu draws it: the whole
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

use wool_core::card::Lack;
use wool_game::settings::{Page, When};

use crate::console::Console;

use super::{State, keys as mouse, max_rt_lacks, max_rt_runs, neural_lacks};
use super::leave::Page as Leaving;
use super::menu::{self, BACK, CONFIRM, DOWN, LEFT, NEXT_PAGE, PREV_PAGE, RESET, RESET_ALL, RIGHT, UP};

/// Where the cursor is in the new look.
#[derive(Default)]
pub(super) struct Place {
    tab: usize,
    /// Per tab: the row picked (an index into the tab's rows).
    row: Vec<usize>,
    /// Asking whether to reset the tab's options to their defaults.
    pub(super) ask_reset: bool,
    /// The reset asked is of every tab's options (the general tab's row), not the tab's.
    pub(super) reset_everything: bool,
    /// Asking whether to quit the game, which is all the menu opened for (the
    /// pause menu's Exit Game row): no closes it again.
    pub(super) ask_quit: bool,
    /// The add-ons' page is shown (`super::addons`), not the settings: the
    /// card its cursor is on.
    pub(super) addons: Option<usize>,
    /// The pictures on its cards, once they are read; let go when it closes.
    pub(super) pictures: Option<Arc<super::pictures::Pictures>>,
    /// How many times it was opened: pictures read for an earlier time are not taken.
    pub(super) visit: u32,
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
    /// Sets every tab's options to their defaults, asked first.
    ResetAll,
    /// Keyboard driving.
    KeyboardDriving,
    /// Mouse and keyboard on or off, at once.
    Mnk,
    /// The fixed key layouts, and the player's own.
    Profile,
    /// The key of `mouse::CONTROLS[i]`.
    Bind(usize),
    /// Every control back to its default, on a second press.
    Preset,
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
            ("look.section.settings", &["language", "+game_language", "+skip_intro", "*text", "*export", "*import", "*reset_all"]),
            // Options of the title's that are not graphics.
            ("look.section.gameplay", &["ai_timeslicing", "damage_models_enabled"]),
            ("look.section.world", &["draw_scale", "crowd_density", "traffic_density", "varied_weather"]),
        ],
    ),
    (
        "look.tab.display",
        &[
            // (The console is the launcher's: it always passes `--console`.)
            ("look.section.output", &["+display_mode", "resolution", "+stretch", "+no_tearing", "frame_rate"]),
            ("look.section.image", &["gamma", "exposure", "motion_blur", "motion_blur_limit", "motion_blur_scale"]),
            ("look.section.effects", &["aim_vignette"]),
            ("look.section.hdr", &["hdr", "hdr_peak_brightness", "hdr_black_level", "hdr_brightness", "hdr_paper_white"]),
        ],
    ),
    (
        "look.tab.controls",
        &[
            // (No row for 0.1.4's shooters' layout: the stock keys follow whichever
            // layout the title has, theirs too.)
            ("look.section.mouse", &["*mnk", "+sensitivity", "+invert_y", "+wheel_invert"]),
            ("look.section.camera", &["first_person", "first_person_fov", "+vehicle_auto_center"]),
            ("look.section.vehicle", &["*keyboard_driving"]),
            ("look.section.pad", &["+controls", "+prompts", "+ds_triggers", "+ds_speaker"]),
            ("look.section.keys", &["*profile", "*binds", "*preset_pc"]),
        ],
    ),
    (
        "look.tab.hud",
        &[
            ("look.section.panels", &["+perf_overlay", "+panel_corner", "+panel_scale", "+panel_opacity", "+panel_color", "perf_alerts"]),
            ("look.section.panel_small", &["+panel_small_detail"]),
        ],
    ),
    (
        "look.tab.upscaling",
        &[
            ("look.section.upscaler", &["upscaler", "scaling_mode", "upscaler_mode", "dlss_preset", "upscaler_sharpening", "upscaler_sharpener"]),
            ("look.section.neural", &["neural_rendering", "neural_rendering_scale"]),
            ("look.section.ray_tracing", &["beer_rr"]),
            ("look.section.detail", &["taa", "+graphics_preset"]),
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
        "look.tab.memory",
        &[("look.section.memory", &["+stream_budget", "+card_budget", "+cache_size", "texture_detail", "*heap", "nvapi_cvv"])],
    ),
];

/// The tab of the options not yet tested, and its sections by their keys.
const UNTESTED_TAB: &str = "look.tab.experimental";
const UNTESTED_SECTIONS: [&str; 5] = ["look.tab.quality", "look.tab.shadows", "look.tab.textures", "look.tab.fog", "look.tab.water"];

fn untested_tab(key: &str) -> usize {
    if key.contains("shadow") || key.starts_with("rt_") {
        1
    } else if key.starts_with("volumetrics") {
        3
    } else if key.starts_with("water") {
        4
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
    let mut placed: Vec<bool> = s.opts.iter().map(|o| !o.def.shown()).collect();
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
                                "*preset_pc" => items.push(Item::Preset),
                                "*text" => items.push(Item::Text),
                                "*heap" => items.push(Item::Heap),
                                "*reset_all" => items.push(Item::ResetAll),
                                "*export" => items.push(Item::Export),
                                "*import" => items.push(Item::Import),
                                "*keyboard_driving" => items.push(Item::KeyboardDriving),
                                "*mnk" => items.push(Item::Mnk),
                                "*profile" => items.push(Item::Profile),
                                "*console" => items.push(Item::Console),
                                _ => {
                                    if let Some(key) = k.strip_prefix('+') {
                                        items.extend(super::extra::start(key).map(Item::Start));
                                    } else if let Some(o) = find(k).filter(|&o| s.opts[o].def.shown()) {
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

/// What a row is, and with it which button changes it. (The reset is a button of its own.)
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    /// One of several values: left and right.
    Values,
    /// Off or on: confirm turns it over.
    Switch,
    /// Something to be done: confirm.
    Action,
}

fn kind(s: &State, item: &Item) -> Kind {
    match *item {
        Item::Bind(_) | Item::Preset | Item::Export | Item::Import | Item::ResetAll => Kind::Action,
        Item::KeyboardDriving | Item::Mnk => Kind::Switch,
        // It applies the preset, or gives back what was before it.
        Item::Start(i) if super::extra::STARTS[i].key == "graphics_preset" => Kind::Action,
        Item::Start(i) if super::extra::is_switch(i) => Kind::Switch,
        // (Its default is no third state: it stands for off or for on.)
        Item::Opt(o) if s.opts[o].is_off_on() => Kind::Switch,
        Item::Opt(_) | Item::Start(_) | Item::Console | Item::Text | Item::Heap | Item::Profile => Kind::Values,
    }
}

/// Whether a press on the row changes nothing and only says why.
fn locked(s: &State, item: &Item) -> bool {
    of_the_keyboard(item) && !mouse::active()
        || match *item {
            Item::Mnk => mouse::always_on(),
            Item::Start(i) => super::extra::fixed(i),
            Item::Console => menu::console_fixed(),
            Item::Opt(o) => s.opts[o].env.is_some() || (s.opts[o].stands(s.opts[o].wanted) != Some(true) && pc_lacks(&s.opts[o]).is_some()),
            _ => false,
        }
}

/// Whether the reset button gives the row a default.
fn has_default(item: &Item) -> bool {
    match *item {
        Item::Preset | Item::Export | Item::Import | Item::ResetAll | Item::Heap => false,
        Item::Start(i) => super::extra::STARTS[i].key != "graphics_preset",
        _ => true,
    }
}

/// The buttons at the foot: what each does on the row picked.
fn foot(s: &State, item: Option<&Item>) -> Vec<(&'static str, char)> {
    // Every key is the new one now.
    if menu::rebinding(s).is_some() {
        return Vec::new();
    }
    let item = item.filter(|item| !locked(s, item));
    let mut buttons = vec![("look.foot.reset_tab", 'Y')];
    if item.is_some_and(has_default) {
        buttons.push(("look.foot.reset_default", 'X'));
    }
    buttons.push(("look.foot.switch_tab", 'T'));
    buttons.extend(item.map(|item| match kind(s, item) {
        Kind::Values => ("look.foot.change", ARROWS),
        Kind::Switch => ("look.foot.change", 'A'),
        Kind::Action => ("look.foot.select", 'A'),
    }));
    buttons.push(("look.foot.back", 'B'));
    buttons
}

/// Left and right, among the letters of [`foot_button`].
const ARROWS: char = '<';

/// The new look's share of a press: `act`, the actions pressed or repeating.
pub(super) fn act_on(s: &mut State, act: u32) {
    if s.menu.look.addons.is_some() {
        super::addons::act_on(s, act);
        return;
    }
    let tabs = tabs(s);
    let n = tabs.len();
    s.menu.look.row.resize(n, 0);
    s.menu.look.tab = s.menu.look.tab.min(n - 1);
    let tab = s.menu.look.tab;
    let list = rows(&tabs[tab]);
    let at = s.menu.look.row[tab].min(list.len().saturating_sub(1));
    let preset_armed = s.menu.note.as_deref() == Some(t("look.preset.again"));
    s.menu.note = None;
    // Quit the game? Yes or no, nothing else.
    if s.menu.look.ask_quit {
        if act & CONFIRM != 0 {
            menu::close(s);
            println!("settings       menu: quitting the game");
            // The title's own way out (its saves and settings written as at any quit).
            crate::modules::lifecycle::end_title("quit from the pause menu", Box::new(|| {}));
        } else if act & BACK != 0 {
            // Back to the pause menu it opened from.
            menu::close(s);
        }
        return;
    }
    // Reset the tab (or every tab)? Yes or no, nothing else.
    if s.menu.look.ask_reset {
        if act & CONFIRM != 0 {
            let items: Vec<Item> = if s.menu.look.reset_everything { tabs.iter().flat_map(rows).collect() } else { list };
            let everything = s.menu.look.reset_everything;
            // The keys of a tab that has them, with the mouse options kept beside them.
            if !everything && mouse::active() && items.iter().any(|i| matches!(i, Item::Bind(_))) {
                menu::reset_control_rows(s);
            }
            for item in items {
                match item {
                    Item::Opt(o) if s.opts[o].env.is_none() => menu::change(s, o, None),
                    // Every tab's settings: the title's alone, as its words say.
                    _ if everything => {}
                    Item::Start(i) => super::extra::reset(s, i),
                    Item::Text => menu::set_value(s, "text", None),
                    Item::Console if !menu::console_fixed() && menu::console(s) != Console::ALL[0] => menu::set_console(s, Console::ALL[0]),
                    _ => {}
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
    } else if act & (LEFT | RIGHT | CONFIRM | RESET) != 0 {
        let Some(item) = list.get(at) else { return };
        if of_the_keyboard(item) && !mouse::active() {
            s.menu.note = Some(t("look.unused.controls").to_owned());
            return;
        }
        // The buttons that are not this row's do nothing to it.
        let kind = kind(s, item);
        let act = act & (RESET | if kind == Kind::Values { LEFT | RIGHT } else { CONFIRM });
        if act == 0 {
            return;
        }
        let back = act & LEFT != 0;
        match Some(item) {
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
            Some(Item::ResetAll) => {
                if act & CONFIRM != 0 {
                    s.menu.look.ask_reset = true;
                    s.menu.look.reset_everything = true;
                }
            }
            Some(&Item::Bind(i)) => {
                if act & RESET != 0 {
                    menu::reset_binding(s, i);
                } else if act & CONFIRM != 0 {
                    menu::start_rebind(s, i);
                }
            }
            Some(Item::Preset) => {
                if act & CONFIRM != 0 {
                    if preset_armed {
                        menu::reset_controls(s);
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
                    // Around at both ends, as every row's values go.
                    let to = match now {
                        Some(1024) => 2048,
                        Some(2048) => 1024,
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
                } else {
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
                let n = Console::ALL.len();
                let now = console_index(menu::console(s));
                let to = if act & RESET != 0 { 0 } else if back { (now + n - 1) % n } else { (now + 1) % n };
                if to != now {
                    menu::set_console(s, Console::ALL[to]);
                }
            }
            Some(Item::KeyboardDriving) => {
                let now = usize::from(mouse::keyboard_driving_wanted());
                let to = if act & RESET != 0 { usize::from(mouse::keyboard_driving_default()) } else { 1 - now };
                if to != now {
                    menu::set_keyboard_driving(s, to != 0);
                }
            }
            Some(Item::Mnk) if mouse::always_on() => s.menu.note = Some(t("look.mnk.alone").to_owned()),
            Some(Item::Mnk) => {
                let to = act & RESET != 0 || !mouse::on();
                if to != mouse::on() {
                    menu::set_mnk(s, to);
                }
            }
            Some(Item::Profile) => {
                // Custom is what changing a key makes it, not a choice.
                let to = match mouse::profile() {
                    _ if act & RESET != 0 => mouse::Profile::Modern,
                    mouse::Profile::Modern => mouse::Profile::Classic,
                    mouse::Profile::Classic => mouse::Profile::Modern,
                    mouse::Profile::Custom => if back { mouse::Profile::Classic } else { mouse::Profile::Modern },
                };
                if to != mouse::profile() {
                    menu::set_profile(s, to);
                }
            }
            Some(&Item::Opt(o)) => match s.opts[o].def.env.filter(|_| s.opts[o].env.is_some()) {
                Some(var) => s.menu.note = Some(wool_core::i18n::format("menu.note.fixed_by_env", &[&var])),
                None if act & RESET != 0 => menu::change(s, o, None),
                None => {
                    let to = if kind == Kind::Switch {
                        s.opts[o].turned_over()
                    } else {
                        let count = s.opts[o].def.choices.len() + 1;
                        let now = menu::index(s.opts[o].wanted);
                        menu::pick(if back { (now + count - 1) % count } else { (now + 1) % count })
                    };
                    // It cannot be turned on where the PC lacks something for it.
                    let turned_on = to.is_some_and(|i| s.opts[o].def.choices[i].value == 1.0);
                    match turned_on.then(|| pc_lacks(&s.opts[o])).flatten() {
                        Some(lack) => s.menu.note = Some(t(lack).to_owned()),
                        None => menu::change(s, o, to),
                    }
                }
            },
            None => {}
        }
    } else if act & BACK != 0 {
        menu::leave(s);
    }
}

/// A row's control at the right of the list.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Control {
    /// Off or on, as a switch.
    Switch(bool),
    /// A switch at the title's own value, which it has not said yet.
    Unsaid,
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
    notes: Vec<String>,
    foot_note: Option<String>,
    pad: bool,
    /// A question or what is being done, over all of it.
    card: Option<Card>,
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
    if s.menu.look.addons.is_some() {
        return false;
    }
    let tabs = tabs(s);
    tabs.get(s.menu.look.tab.min(tabs.len().saturating_sub(1))).is_some_and(|t| t.name == "look.tab.memory")
}

/// The look's own words in the language shown.
#[derive(Clone)]
struct Words {
    /// The buttons at the foot and what they do on the row picked.
    buttons: Vec<(String, char)>,
    /// Those of a page whose answers a cursor goes between.
    answers: [(String, char); 2],
}

/// A page over the whole picture: a question, or what is being done.
#[derive(Clone)]
struct Card {
    title: String,
    /// Its paragraphs, a line each; an empty one leaves a line free.
    text: String,
    /// Yes and no; none where nothing is asked.
    answers: Option<(String, String)>,
    /// Both answers under the text with the cursor on one of them (yes?), where a press must not
    /// be taken for a yes.
    cursor: Option<bool>,
}

/// So many of the options that wait have a line of their own, and so many are named.
const LISTED: usize = 4;
const NAMED: usize = 8;

/// The words of the question whether to start the game again: the options that wait, by name.
fn restart_text(names: &[String], chinese: bool) -> String {
    let named = if names.len() <= LISTED {
        names.join("\n")
    } else {
        let some = names[..names.len().min(NAMED)].join(if chinese { "\u{3001}" } else { ", " });
        match names.len().saturating_sub(NAMED) {
            0 => some,
            more => wool_core::i18n::format("look.restart.more", &[&some, &more.to_string()]),
        }
    };
    format!("{}\n\n{named}\n\n{}", t("look.restart.text"), t("look.restart.progress"))
}

pub(super) fn upper(text: &str, chinese: bool) -> String {
    if chinese { text.to_owned() } else { text.to_uppercase() }
}

/// The sizes of the new look's text: kept value, message key, scale (as TrustNo1's).
const TEXTS: [(&str, &str, f32); 4] =
    [("small", "look.text.small", 1.0), ("medium", "look.text.medium", 1.12), ("large", "look.text.large", 1.25), ("xlarge", "look.text.xlarge", 1.4)];

fn text_size(s: &State) -> (&'static str, &'static str, f32) {
    let kept = menu::value(s, "text");
    TEXTS.iter().copied().find(|t| Some(t.0) == kept.as_deref()).unwrap_or(TEXTS[0])
}

/// The scale of the text size chosen.
pub(super) fn text_scale(s: &State) -> f32 {
    text_size(s).2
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

/// A row of the keyboard and mouse: it does nothing where a controller plays alone.
fn of_the_keyboard(item: &Item) -> bool {
    match item {
        Item::Bind(_) | Item::Preset | Item::KeyboardDriving | Item::Mnk | Item::Profile => true,
        Item::Start(i) => super::extra::of_the_keyboard(*i),
        _ => false,
    }
}

/// The key of `mouse::CONTROLS[i]` as shown.
fn binding(i: usize) -> String {
    let shown = mouse::binding_text(mouse::CONTROLS[i].key);
    if shown == "none" { t("look.bind.none").to_owned() } else { shown }
}

/// The console choice as shown: the launcher's names (Light is the
/// smaller memory, High the larger).
fn console_name(console: Console) -> &'static str {
    wool_core::i18n::text(match console {
        Console::SeriesX => "look.console.high",
        Console::SeriesS => "look.console.light",
        Console::Ps5Pro => "look.console.pro",
    })
}

/// A console's place in the menu's list.
fn console_index(console: Console) -> usize {
    Console::ALL.iter().position(|&c| c == console).unwrap_or(0)
}

fn view(s: &State) -> View {
    let chinese = wool_core::i18n::language().starts_with("zh");
    let tabs = tabs(s);
    let tab = s.menu.look.tab.min(tabs.len() - 1);
    let list = rows(&tabs[tab]);
    let at = s.menu.look.row.get(tab).copied().unwrap_or(0).min(list.len().saturating_sub(1));
    let console_words = Console::ALL.map(|c| console_name(c).to_owned());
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
                Item::Bind(i) => {
                    let value = if menu::rebinding(s) == Some(i) { t("look.bind.listening").to_owned() } else { binding(i) };
                    Line::Row {
                        label: menu::bind_label(i).to_owned(),
                        values: vec![value.clone()],
                        value,
                        control: Control::Choice,
                        dim: !mouse::active(),
                        pending: false,
                    }
                }
                Item::Preset => Line::Row {
                    label: t("look.preset.pc.label").to_owned(),
                    value: t("look.preset.value").to_owned(),
                    values: vec![t("look.preset.value").to_owned()],
                    control: Control::Choice,
                    dim: !mouse::active(),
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
                Item::ResetAll => Line::Row {
                    label: t("look.reset_all.label").to_owned(),
                    value: t("look.reset_all.value").to_owned(),
                    values: vec![t("look.reset_all.value").to_owned()],
                    control: Control::Choice,
                    dim: false,
                    pending: false,
                },
                Item::KeyboardDriving => {
                    let on = mouse::keyboard_driving_wanted();
                    Line::Row {
                        label: t("controls.keyboard_driving.label").to_owned(),
                        value: t(if on { "menu.choice.on" } else { "menu.choice.off" }).to_owned(),
                        values: vec![t("menu.choice.off").to_owned(), t("menu.choice.on").to_owned()],
                        control: Control::Switch(on),
                        dim: !mouse::active(),
                        pending: false,
                    }
                }
                Item::Mnk => {
                    let on = mouse::on();
                    Line::Row {
                        label: t("look.mnk.label").to_owned(),
                        value: t(if on { "menu.choice.on" } else { "menu.choice.off" }).to_owned(),
                        values: vec![t("menu.choice.off").to_owned(), t("menu.choice.on").to_owned()],
                        control: Control::Switch(on),
                        dim: locked(s, item),
                        pending: false,
                    }
                }
                Item::Profile => {
                    let name = |p: mouse::Profile| t(&format!("look.profile.{}", p.word())).to_owned();
                    let now = mouse::profile();
                    let mut values = vec![name(mouse::Profile::Modern), name(mouse::Profile::Classic)];
                    if now == mouse::Profile::Custom {
                        values.push(name(now));
                    }
                    Line::Row {
                        label: t("look.profile.label").to_owned(),
                        value: name(now),
                        values,
                        control: Control::Choice,
                        dim: !mouse::active(),
                        pending: false,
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
                    let pending = super::extra::heap_waits().is_some();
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
                    let values: Vec<String> = o.values.iter().map(|v| super::extra::name(v.1).to_owned()).collect();
                    let pending = super::extra::waits(s, i).is_some();
                    pending_any |= pending;
                    let kind = kind(s, item);
                    Line::Row {
                        label: t(&format!("look.start.{}.label", o.key)).to_owned(),
                        value: values[at].clone(),
                        control: if kind == Kind::Switch { Control::Switch(o.values[at].0 == "1") } else { Control::Choice },
                        // (Something to be done has no arrows: its name says what.)
                        values: if kind == Kind::Action { vec![values[at].clone()] } else { values },
                        dim: locked(s, item),
                        pending,
                    }
                }
                Item::Console => {
                    let chosen = menu::console(s);
                    let running = crate::console::current();
                    let pending = !menu::console_fixed() && chosen != running;
                    pending_any |= pending;
                    Line::Row {
                        label: t("look.console.label").to_owned(),
                        value: console_words[console_index(chosen)].clone(),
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
                            let switch = kind(s, item) == Kind::Switch;
                            let control = match opt.stands(opt.wanted) {
                                _ if !switch => Control::Choice,
                                Some(on) => Control::Switch(on),
                                None => Control::Unsaid,
                            };
                            let restart = opt.waits_for_a_start(s.live);
                            pending_any |= restart;
                            let pending = restart || opt.waits();
                            let shown = |pick: super::Pick| with_size(s, opt, pick, opt.display_text(pick));
                            let value = shown(opt.wanted);
                            let values = if switch { vec![value.clone()] } else { (0..=opt.def.choices.len()).map(|j| shown(menu::pick(j))).collect() };
                            Line::Row { label, value, values, control, dim: unused(s, opt), pending }
                        }
                    }
                }
            });
        }
    }
    let (help_title, help_text, mut notes) = match list.get(at) {
        Some(&Item::Bind(i)) => {
            let meta = mouse::CONTROLS[i];
            let default = if meta.default == "none" { t("look.bind.none") } else { meta.default }.to_owned();
            (
                menu::bind_label(i).to_owned(),
                menu::bind_about(i).to_owned(),
                vec![
                    format!("\t{}", wool_core::i18n::format("look.bind.default", &[&default])),
                    format!("\t{}", t("look.bind.how")),
                ],
            )
        }
        Some(Item::Preset) => (
            t("look.preset.pc.label").to_owned(),
            t("look.preset.pc.about").to_owned(),
            vec![format!("\t{}", t("look.preset.twice"))],
        ),
        Some(Item::Export) => (
            t("look.share.export.label").to_owned(),
            wool_core::i18n::format("look.share.export.about", &[&super::share::FILE_NAME]),
            vec![t("look.share.effect").to_owned()],
        ),
        Some(Item::Import) => (
            t("look.share.import.label").to_owned(),
            t("look.share.import.about").to_owned(),
            vec![t("look.share.effect").to_owned()],
        ),
        Some(Item::ResetAll) => (t("look.reset_all.label").to_owned(), t("look.reset_all.about").to_owned(), Vec::new()),
        Some(Item::KeyboardDriving) => (
            t("controls.keyboard_driving.label").to_owned(),
            t("controls.about.keyboard_driving").to_owned(),
            Vec::new(),
        ),
        Some(Item::Mnk) => (t("look.mnk.label").to_owned(), t("look.mnk.about").to_owned(), Vec::new()),
        Some(Item::Profile) => (t("look.profile.label").to_owned(), t("look.profile.about").to_owned(), Vec::new()),
        Some(Item::Text) => (
            t("look.text.label").to_owned(),
            t("look.text.about").to_owned(),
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
                notes,
            )
        }
        Some(&Item::Start(i)) => {
            let o = &super::extra::STARTS[i];
            // What takes effect at once needs no word of the next start.
            let now = matches!(o.key, "display_mode" | "graphics_preset" | "sensitivity" | "invert_y" | "wheel_invert" | "perf_overlay")
                || o.key.starts_with("panel_")
                || (o.key == "vehicle_auto_center" && crate::vehicle::auto_center_hook_active());
            let mut notes = if now {
                Vec::new()
            } else {
                vec![t("look.console.next").to_owned()]
            };
            // What it is until then, so that a change seen here is not taken for one in play.
            if let Some(was) = super::extra::waits(s, i) {
                notes.push(wool_core::i18n::format("menu.status.this_run", &[&super::extra::name(o.values[was].1)]));
            }
            if super::extra::fixed(i) {
                notes.push(wool_core::i18n::format("look.start.fixed_by", &[&o.first.unwrap_or("")]));
            }
            (
                t(&format!("look.start.{}.label", o.key)).to_owned(),
                t(&format!("look.start.{}.about", o.key)).to_owned(),
                notes,
            )
        }
        Some(Item::Console) => {
            let running = crate::console::current();
            let mut notes = vec![t("look.console.next").to_owned()];
            if menu::console_fixed() {
                notes.push(t("look.console.cli").to_owned());
            }
            notes.push(format!("\t{}", wool_core::i18n::format("menu.status.this_run", &[&console_name(running)])));
            (
                t("look.console.label").to_owned(),
                t("look.console.about").to_owned(),
                notes,
            )
        }
        Some(&Item::Opt(o)) => {
            let opt = &s.opts[o];
            let mut notes = Vec::new();
            // Why a dimmed row does nothing now.
            let why = match opt.def.key {
                "taa" => Some("look.unused.taa"),
                super::FOG_FULL => Some("look.unused.fog"),
                "dlss_preset" if max_rt_runs() => Some("look.unused.max_rt_model"),
                "dlss_preset" => Some("look.unused.dlss_preset"),
                "upscaler_sharpener" if other_than_dlss(s) => Some("look.unused.dlss_preset"),
                "upscaler_sharpener" => Some("look.unused.sharpening_off"),
                "beer_rr" => Some(max_rt_lacks().map_or("look.max_rt.not_dlss", Lack::key)),
                "neural_rendering" | "neural_rendering_scale" if neural_lacks().is_some() => neural_lacks().map(|lack| lack.key()),
                "neural_rendering_scale" if !neural_asked(s) => Some("look.neural.off"),
                "neural_rendering" | "neural_rendering_scale" => Some("look.neural.no_upscaler"),
                "reflection_quality" => Some("look.unused.max_rt_level"),
                "reflex" => Some("look.unused.reflex"),
                key if is_hdr_level(key) => Some("look.unused.hdr"),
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
                    // (Not what the row says already.)
                    let running = if notes.contains(&running) { String::new() } else { running };
                    // A line after a tab: plain help under the pink note, in white.
                    notes.push(format!("{}\t{running}", super::file::when_localized(when)));
                }
            }
            if s.manager.is_none() && opt.def.target.in_block() {
                notes.push(t("menu.status.no_hooks").to_owned());
            }
            (menu::setting_label(opt.def).to_owned(), menu::setting_about(opt.def).to_owned(), notes)
        }
        None => (String::new(), String::new(), Vec::new()),
    };
    // Why these do nothing in this run.
    if list.get(at).is_some_and(of_the_keyboard) && !mouse::active() {
        notes.insert(0, t("look.unused.controls").to_owned());
    } else if list.get(at) == Some(&Item::Mnk) && mouse::always_on() {
        notes.insert(0, t("look.mnk.alone").to_owned());
    }
    let foot_note = match &s.menu.note {
        Some(note) => Some(note.clone()),
        None if pending_any => Some(t("look.pending_restart").to_owned()),
        None => None,
    };
    // The card's words, and whether it asks.
    let place = &s.menu.look;
    let card = match &s.menu.leaving {
        Some(Leaving::Applying(a)) => Some(("look.applying.title", if a.slow { "look.applying.slow" } else { "look.applying.text" }, false)),
        Some(Leaving::Ask) => Some(("look.save.title", "look.save.text", true)),
        Some(Leaving::Restart { .. }) => Some(("look.restart.title", "look.restart.text", true)),
        Some(Leaving::Restarting(_)) => Some(("look.restarting.title", "look.restarting.text", false)),
        None if place.ask_quit => Some(("look.quit.title", "look.quit.text", true)),
        None if place.ask_reset && place.reset_everything => Some(("look.reset_all.title", "look.reset_all.text", true)),
        None if place.ask_reset => Some(("look.reset.title", "look.reset.text", true)),
        None => None,
    }
    .map(|(title, text, asks)| Card {
        title: upper(t(title), chinese),
        text: match &s.menu.leaving {
            Some(Leaving::Restart { .. }) => {
                let names: Vec<String> = super::restart::waiting(s).into_iter().map(|w| w.label).collect();
                restart_text(&names, chinese)
            }
            _ => t(text).to_owned(),
        },
        answers: asks.then(|| (upper(t("look.reset.yes"), chinese), upper(t("look.reset.no"), chinese))),
        cursor: if let Some(Leaving::Restart { yes }) = s.menu.leaving { Some(yes) } else { None },
    });
    View {
        chinese,
        title: t("look.title").to_owned(),
        tabs: tabs.iter().map(|t_| upper(t(t_.name), chinese)).collect(),
        tab,
        lines,
        picked,
        help_title: upper(&help_title, chinese),
        help_text,
        notes,
        foot_note,
        pad: s.menu.look.pad,
        card,
        text: text_size(s).2,
        system: if tabs[tab].name == "look.tab.memory" { system(chinese) } else { None },
        words: Words {
            buttons: foot(s, list.get(at)).into_iter().map(|(word, key)| (upper(t(word), chinese), key)).collect(),
            answers: [("look.foot.select", 'A'), ("look.foot.back", 'B')].map(|(word, key)| (upper(t(word), chinese), key)),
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

/// The levels of an HDR picture, nothing without one.
fn is_hdr_level(key: &str) -> bool {
    key.starts_with("hdr_")
}

/// Whether an upscaler other than DLSS is chosen.
fn other_than_dlss(s: &State) -> bool {
    opt_of(s, "upscaler").and_then(value_of).is_some_and(|v| v != 1.0)
}

/// What the PC lacks for an option that not every one can turn on: the message key of the reason.
fn pc_lacks(opt: &super::Opt) -> Option<&'static str> {
    match opt.def.target {
        wool_game::settings::Target::BeerRr => max_rt_lacks().map(Lack::key),
        wool_game::settings::Target::NeuralRendering => neural_lacks().map(|lack| lack.key()),
        _ => None,
    }
}

/// Whether neural rendering is turned on (off is its default).
fn neural_asked(s: &State) -> bool {
    opt_of(s, "neural_rendering").and_then(value_of) == Some(1.0)
}

/// Whether the option does nothing as the others stand.
fn unused(s: &State, opt: &super::Opt) -> bool {
    match opt.def.key {
        // Under DLSS or FSR the title runs its FidelityFX path, not its TAA.
        "scaling_mode" | "taa" | super::FOG_FULL => upscaler_on(s),
        "upscaler_mode" => !upscaler_on(s),
        // DLSS's model, with another upscaler chosen.
        "dlss_preset" => max_rt_runs() || other_than_dlss(s),
        // The kind of a sharpening that is DLSS's alone, and that is not turned off.
        "upscaler_sharpener" => other_than_dlss(s) || opt_of(s, "upscaler_sharpening").and_then(value_of) == Some(0.0),
        "beer_rr" => max_rt_lacks().is_some() || other_than_dlss(s),
        // It works on the picture of an upscaler of the layer's.
        "neural_rendering" => neural_lacks().is_some() || !upscaler_on(s),
        "neural_rendering_scale" => neural_lacks().is_some() || !upscaler_on(s) || !neural_asked(s),
        // Held while Max Ray Tracing runs (`raw_reflections_held`).
        "reflection_quality" => max_rt_runs(),
        "reflex" => wool_gpu::reflex::unavailable(),
        key if is_hdr_level(key) => !wool_gpu::hdr::hdr_active(),
        _ => false,
    }
}

/// The most frames generated to one of the title's in this run, by the generator chosen; `None`
/// where there is none (its status says why) or where Intel's, which it does not speak for, is
/// asked for. Asked anew each time: it can rise while the title runs.
fn most_generated(s: &State) -> Option<u32> {
    #[cfg(test)]
    if let Some(most) = tests::MOST_TRIAL.get() {
        return Some(most);
    }
    let intel = wool_gpu::xefg::presents() || opt_of(s, "frame_generator").and_then(value_of) == Some(super::XESS_FG);
    if intel { None } else { wool_gpu::dlssfg::offered().ok().map(|(_, most)| most) }
}

/// The render size of a value of the render scale or of the upscaler's mode,
/// after its name: "2/3 · 1280 × 720"; the frame rate of `auto`; the rate that
/// comes of one of frame generation's past the most of this run.
fn with_size(s: &State, opt: &super::Opt, pick: Option<usize>, text: String) -> String {
    // The cap `auto` comes to on the display the window is on.
    if opt.def.key == "frame_rate" && pick.is_some_and(|i| opt.def.choices[i].value == wool_game::settings::AUTO_RATE) {
        return format!("{text} · {}", super::rate::auto());
    }
    if opt.def.target == wool_game::settings::Target::FrameGeneration {
        let asked = pick.map_or(0.0, |i| opt.def.choices[i].value);
        return match most_generated(s) {
            Some(most) if asked > f64::from(most) => wool_core::i18n::format("look.fg.this_run", &[&text, &(most + 1)]),
            _ => text,
        };
    }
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
            // The engine's own count of it: its tiles, and the most the title can light.
            let upscaler = opt_of(s, "upscaler").and_then(value_of).map(|v| v as u32);
            Some(wool_gpu::dlss::size_for(crate::console::current(), upscaler, r, (w, h)))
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
    if s.menu.look.addons.is_some() {
        return super::addons::show(s);
    }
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

pub(super) type Rgb = (u8, u8, u8);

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

/// The middle of a question's first title line, in the layout.
const CARD_TOP: f32 = 448.0;
/// The answers under the text begin this far past its last line's place, and at the lowest here.
const ANSWERS_AFTER: f32 = 12.0;
const ANSWERS_LOWEST: f32 = 925.0;

/// Where a question with its answers under the text begins: higher up by what it is too long.
fn card_top(title_lines: usize, rows: usize) -> f32 {
    let below = (title_lines.max(1) - 1) as f32 * 86.0 + 53.0 + 45.0 + rows as f32 * 39.0 + ANSWERS_AFTER;
    CARD_TOP.min(ANSWERS_LOWEST - below)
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
pub(super) const WHITE: Rgb = (0xFF, 0xFF, 0xFF);
pub(super) const IVORY: Rgb = (0xFB, 0xF3, 0xED);
pub(super) const LILAC: Rgb = (0xD5, 0xA2, 0xD4);
pub(super) const INK: Rgb = (0x24, 0x00, 0x38);
pub(super) const PINK: Rgb = (0xFD, 0x74, 0xAF);
pub(super) const DIM: Rgb = (0xB8, 0x9C, 0xC0);

pub(super) const TITLE_FACE: &str = "Bahnschrift SemiBold Condensed";
pub(super) const HEAD_FACE: &str = "Bahnschrift SemiBold Condensed";
pub(super) const BODY_FACE: &str = "Verdana";
/// Running text on the add-ons' page (`super::addons`), its letters a little apart.
pub(super) const TEXT_FACE: &str = "Segoe UI";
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
    fn SetTextCharacterExtra(hdc: *mut c_void, extra: i32) -> i32;
    fn TextOutW(hdc: *mut c_void, x: i32, y: i32, text: *const u16, count: i32) -> i32;
    fn GetTextExtentPoint32W(hdc: *mut c_void, text: *const u16, count: i32, size: *mut GdiSize) -> i32;
    fn GdiFlush() -> i32;
}

const TRANSPARENT: i32 = 1;
const ANTIALIASED_QUALITY: u32 = 4;
const DEFAULT_CHARSET: u32 = 1;

pub(super) type Font = (&'static str, u32, i32);

/// A DIB section to paint on: shapes into its pixels, text with GDI as it
/// comes (GDI leaves the alpha byte of the pixels it touched at 0, which
/// [`Canvas::finish`] makes solid).
pub(super) struct Canvas {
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
    pub(super) fn new(w: u32, h: u32, chinese: bool) -> Option<Canvas> {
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

    pub(super) fn width(&mut self, text: &str, font: Font) -> f32 {
        let f = self.font(font);
        let wide: Vec<u16> = text.encode_utf16().collect();
        let mut size = GdiSize { cx: 0, cy: 0 };
        // SAFETY: our DC and font; the text and size are ours.
        unsafe {
            SelectObject(self.dc, f);
            SetTextCharacterExtra(self.dc, apart(font));
            GetTextExtentPoint32W(self.dc, wide.as_ptr(), wide.len() as i32, &mut size);
        }
        size.cx as f32
    }

    /// Text at `x` with its middle at `mid`.
    pub(super) fn text(&mut self, x: f32, mid: f32, text: &str, font: Font, (r, g, b): Rgb) {
        let f = self.font(font);
        let wide: Vec<u16> = text.encode_utf16().collect();
        let above = match font.0 {
            BODY_FACE => 0.70,
            TEXT_FACE => 0.73,
            _ => 0.62,
        };
        let top = mid - font.1 as f32 * above;
        // SAFETY: our DC and font; the text is ours.
        unsafe {
            SelectObject(self.dc, f);
            SetTextCharacterExtra(self.dc, apart(font));
            SetTextColor(self.dc, u32::from(r) | u32::from(g) << 8 | u32::from(b) << 16);
            TextOutW(self.dc, x.round() as i32, top.round() as i32, wide.as_ptr(), wide.len() as i32);
        }
    }

    pub(super) fn text_right(&mut self, right: f32, mid: f32, text: &str, font: Font, rgb: Rgb) {
        let w = self.width(text, font);
        self.text(right - w, mid, text, font, rgb);
    }

    /// `text` cut with "…" to fit `room`.
    pub(super) fn fitted(&mut self, text: &str, font: Font, room: f32) -> String {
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
    pub(super) fn wrap(&mut self, text: &str, font: Font, room: f32) -> Vec<String> {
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

    pub(super) fn rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, rgb: Rgb, a: f32, solid: bool) {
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

    pub(super) fn gradient(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, left: Rgb, right: Rgb) {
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

    pub(super) fn outline(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, t: f32, rgb: Rgb, a: f32) {
        self.rect(x0, y0, x1, y0 + t, rgb, a, true);
        self.rect(x0, y1 - t, x1, y1, rgb, a, true);
        self.rect(x0, y0 + t, x0 + t, y1 - t, rgb, a, true);
        self.rect(x1 - t, y0 + t, x1, y1 - t, rgb, a, true);
    }

    /// The whole canvas in `rgb`, with `tint` over it as strong as `across` has it at each place
    /// from the left and `down` from the top, together.
    pub(super) fn backdrop(&mut self, rgb: Rgb, tint: Rgb, across: impl Fn(f32) -> f32, down: impl Fn(f32) -> f32) {
        let columns: Vec<f32> = (0..self.w).map(|x| across(x as f32 + 0.5)).collect();
        let rows: Vec<f32> = (0..self.h).map(|y| down(y as f32 + 0.5)).collect();
        let long = self.w as usize * 4;
        let (from, to) = ([rgb.2, rgb.1, rgb.0].map(f32::from), [tint.2, tint.1, tint.0].map(f32::from));
        share_out(self.px(), long, hands(columns.len() * rows.len()), |y, row| {
            for (p, across) in row.as_chunks_mut::<4>().0.iter_mut().zip(&columns) {
                let a = (rows[y] * across).clamp(0.0, 1.0);
                let [b, g, r] = [0, 1, 2].map(|k| (from[k] + (to[k] - from[k]) * a + 0.5) as u8);
                *p = [b, g, r, 255];
            }
        });
    }

    /// `picture` over the box, filling it: scaled as one and cut at its longer side, about its
    /// middle. Each pixel is blended from those around its place, or from all it covers where the
    /// picture is made smaller, and is as solid as `across` has it at its place from the canvas's
    /// left and `down` from its top, together. A large one is shared out among threads.
    pub(super) fn picture(
        &mut self,
        (x0, y0, x1, y1): (f32, f32, f32, f32),
        picture: &super::pictures::Picture,
        across: impl Fn(f32) -> f32,
        down: impl Fn(f32) -> f32,
    ) {
        let (left, top) = (x0.round() as i32, y0.round() as i32);
        let (wide, high) = ((x1.round() as i32 - left).max(0), (y1.round() as i32 - top).max(0));
        let (pw, ph) = (picture.width, picture.height);
        if wide == 0 || high == 0 || pw == 0 || ph == 0 || picture.pixels.len() < pw * ph {
            return;
        }
        let step = (pw as f32 / wide as f32).min(ph as f32 / high as f32);
        // Made larger: a cubic (Catmull-Rom), which keeps edges sharper than a straight blend.
        let reach = if step < 1.0 { 2.0 } else { step };
        let share = |d: f32| {
            if step >= 1.0 {
                (1.0 - d / reach).max(1e-4)
            } else if d < 1.0 {
                1.0 + d * d * (1.5 * d - 2.5)
            } else {
                2.0 + d * (d * (2.5 - 0.5 * d) - 4.0)
            }
        };
        // The first of `to` places from `at` on that are on the canvas, `size` long, and to be
        // seen at all; and for each from there to the last such: how solid it is, the first of the
        // `from` it takes, and their shares.
        let places = |at: i32, to: i32, size: i32, from: usize, solid: &dyn Fn(f32) -> f32| {
            let start = (from as f32 - to as f32 * step) / 2.0;
            let mut seen: Vec<(f32, usize, Vec<f32>)> = Vec::new();
            let mut first_seen = 0;
            for i in (-at).max(0)..to.min(size - at) {
                let cover = solid((at + i) as f32 + 0.5).clamp(0.0, 1.0);
                if seen.is_empty() {
                    if cover <= 0.0 {
                        continue;
                    }
                    first_seen = (at + i) as usize;
                }
                let mid = start + (i as f32 + 0.5) * step - 0.5;
                let last = ((mid + reach).floor().max(0.0) as usize).min(from - 1);
                let first = ((mid - reach).ceil().max(0.0) as usize).min(last);
                let mut parts: Vec<f32> = (first..=last).map(|j| share((j as f32 - mid).abs())).collect();
                let sum: f32 = parts.iter().sum();
                parts.iter_mut().for_each(|p| *p /= sum);
                seen.push((cover, first, parts));
            }
            while seen.last().is_some_and(|s| s.0 <= 0.0) {
                seen.pop();
            }
            (first_seen, seen)
        };
        let (left, columns) = places(left, wide, self.w, pw, &across);
        let (top, rows) = places(top, high, self.h, ph, &down);
        let (Some(first), Some(last)) = (rows.first(), rows.last()) else { return };
        if columns.is_empty() {
            return;
        }
        let (from, to) = (first.1, last.1 + last.2.len());
        let (across, w) = (columns.len() * 3, self.w as usize * 4);
        let hands = hands(columns.len() * rows.len());
        // The rows it takes, each made as wide as is seen; then these blended downwards.
        let mut narrow = vec![0.0f32; (to - from) * across];
        share_out(&mut narrow, across, hands, |y, out| {
            let row = &picture.pixels[(from + y) * pw..][..pw];
            for (o, (_, first, parts)) in out.as_chunks_mut::<3>().0.iter_mut().zip(&columns) {
                for (p, c) in parts.iter().zip(&row[*first..]) {
                    for k in 0..3 {
                        o[k] += p * f32::from(c[k]);
                    }
                }
            }
        });
        let px = &mut self.px()[top * w..][..rows.len() * w];
        share_out(px, w, hands, |y, out| {
            let (solid, first, parts) = &rows[y];
            let mut sum = vec![0.0f32; across];
            for (n, p) in parts.iter().enumerate() {
                for (s, v) in sum.iter_mut().zip(&narrow[(first - from + n) * across..][..across]) {
                    *s += p * v;
                }
            }
            let out = out[left * 4..].as_chunks_mut::<4>().0;
            for ((o, s), (cover, ..)) in out.iter_mut().zip(sum.as_chunks::<3>().0).zip(&columns) {
                let a = solid * cover;
                let over = |old: u8, new: f32| (f32::from(old) + (new.clamp(0.0, 255.0) - f32::from(old)) * a + 0.5) as u8;
                *o = [over(o[0], s[2]), over(o[1], s[1]), over(o[2], s[0]), 255];
            }
        });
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

    pub(super) fn capsule(&mut self, x: f32, y: f32, w: f32, h: f32, rgb: Rgb) {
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

    pub(super) fn line(&mut self, (ax, ay): (f32, f32), (bx, by): (f32, f32), t: f32, rgb: Rgb) {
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
    pub(super) fn finish(mut self) -> Vec<[u8; 4]> {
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

/// How many threads to paint `area` pixels with.
fn hands(area: usize) -> usize {
    if area < 0x4_0000 { 1 } else { std::thread::available_parallelism().map_or(1, |n| n.get()).min(8) }
}

/// The pixels between a font's letters beyond its own.
fn apart(font: Font) -> i32 {
    if font.0 == TEXT_FACE { (font.1 as f32 * 0.019).round() as i32 } else { 0 }
}

/// `work` on each row of `data`, `long` items a row, with the row's number: the rows shared out
/// among `hands` threads in runs, this one alone if there is one.
fn share_out<T: Send>(data: &mut [T], long: usize, hands: usize, work: impl Fn(usize, &mut [T]) + Sync) {
    let rows = data.len() / long.max(1);
    let run = rows.div_ceil(hands.max(1)).max(1);
    let (work, do_run) = (&work, |first: usize, part: &mut [T], work: &(dyn Fn(usize, &mut [T]) + Sync)| {
        for (y, row) in part.chunks_exact_mut(long).enumerate() {
            work(first + y, row);
        }
    });
    if hands <= 1 {
        return do_run(0, data, work);
    }
    std::thread::scope(|scope| {
        for (n, part) in data.chunks_mut(run * long).enumerate() {
            scope.spawn(move || do_run(n * run, part, work));
        }
    });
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
pub(super) struct Geo {
    k: f32,
    ox: f32,
    oy: f32,
    /// The text's own scale ([`TEXTS`]).
    pub(super) text: f32,
}

impl Geo {
    pub(super) fn of(w: u32, h: u32, text: f32) -> Geo {
        let k = (w as f32 / 1920.0).min(h as f32 / 1080.0);
        Geo { k, ox: (w as f32 - 1920.0 * k) / 2.0, oy: (h as f32 - 1080.0 * k) / 2.0, text }
    }
    pub(super) fn x(&self, v: f32) -> f32 {
        self.ox + v * self.k
    }
    pub(super) fn y(&self, v: f32) -> f32 {
        self.oy + v * self.k
    }
    pub(super) fn s(&self, v: f32) -> f32 {
        v * self.k
    }
    pub(super) fn px(&self, v: f32) -> u32 {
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
) {
    let ink = if picked { INK } else if dim { DIM } else { WHITE };
    let chevron_h = geo.s(17.0);
    let end = geo.x(855.0);
    let shown = c.fitted(value, font, (end - label_end - geo.s(40.0)).max(geo.s(200.0)));
    c.text_right(end, mid, &shown, font, ink);
    match control {
        Control::Switch(_) | Control::Unsaid => {
            // The word, which says it where it is the default, then the switch at the right.
            let on = control == Control::Switch(true);
            let (x, wd, ht) = (geo.x(875.0), geo.s(61.0), geo.s(28.0));
            let track = if on { PINK } else if picked { (0xB9, 0xA6, 0xBE) } else { (0x8F, 0x7B, 0x96) };
            c.capsule(x, mid - ht / 2.0, wd, ht, track);
            let r = ht / 2.0 - geo.s(3.0);
            let cx = if control == Control::Unsaid { x + wd / 2.0 } else if on { x + wd - ht / 2.0 } else { x + ht / 2.0 };
            c.disc(cx, mid, r, IVORY);
        }
        Control::Choice => {
            // The value, then both arrows at the right.
            let left = geo.x(arrow_right - 36.0);
            let right = geo.x(arrow_right);
            if values.len() > 1 {
                c.chevron(left, mid, chevron_h, false, ink);
                c.chevron(right, mid, chevron_h, true, ink);
            }
        }
    }
}

/// A button's word and its key at the foot, ending at `right`. Where it begins.
#[allow(clippy::too_many_arguments)]
pub(super) fn foot_button(c: &mut Canvas, geo: Geo, right: f32, mid: f32, word: &str, key: char, pad: bool, px: u32) -> f32 {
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
    } else if key == ARROWS {
        let (key_w, high) = (geo.s(56.0) * geo.text, geo.s(15.0) * geo.text);
        c.outline(right - key_w, mid - r, right, mid + r, geo.s(2.0).max(1.0), WHITE, 1.0);
        c.chevron(right - key_w * 0.7, mid, high, false, WHITE);
        c.chevron(right - key_w * 0.3, mid, high, true, WHITE);
        key_w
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

/// The background, solid: the gradient of wooL's menu picture over the
/// whole output, and its palms at the bottom right corner, at the layout's
/// scale.
pub(super) fn ground(c: &mut Canvas, w: u32, h: u32) {
    let k = (w as f32 / 1920.0).min(h as f32 / 1080.0);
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

/// The picture of `v` for an output `w` x `h`.
fn paint(v: &View, w: u32, h: u32) -> Option<(u32, u32, Vec<[u8; 4]>)> {
    if w < 64 || h < 36 {
        return None;
    }
    let mut c = Canvas::new(w, h, v.chinese)?;
    let geo = Geo::of(w, h, v.text);
    ground(&mut c, w, h);
    let line_t = geo.s(1.5).max(1.0);
    let tab_font = (TITLE_FACE, geo.px(27.0), 400);
    let heading_font = (HEAD_FACE, geo.px(35.0), 400);
    let label_font = (BODY_FACE, geo.px(24.0), 400);
    let help_font = (BODY_FACE, geo.px(25.0), 400);

    // The title and the tabs.
    c.text(geo.x(33.0), geo.y(45.0), &v.title, (TITLE_FACE, geo.px(37.0), 400), WHITE);
    // As TrustNo1's tab bar: a narrow strip over the list's width, each tab a light see-through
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
                draw_control(&mut c, geo, *control, value, values, mid, arrow_right, picked, *dim, label_font, label_end);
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

    // A question, over all of it.
    if let Some(card) = &v.card {
        if !paint_card(c.px(), w, h) {
            c.rect(0.0, 0.0, w as f32, h as f32, (0x72, 0x3A, 0x60), 1.0, true);
        }
        let big = (HEAD_FACE, geo.px(80.0), 400);
        let title = c.wrap(&card.title, big, geo.s(900.0));
        let mut yy = CARD_TOP;
        if card.cursor.is_some() {
            let rows = card.text.split('\n').map(|p| if p.is_empty() { 1 } else { c.wrap(p, help_font, geo.s(620.0)).len() }).sum();
            yy = card_top(title.len(), rows);
        }
        for l in title {
            c.text(geo.x(480.0), geo.y(yy), &l, big, WHITE);
            yy += 86.0;
        }
        let ly = yy - 86.0 + 53.0;
        c.gradient(geo.x(480.0), geo.y(ly), geo.x(1130.0), geo.y(ly) + geo.s(2.0).max(1.0), PINK, mix_rgb(PINK, (0x72, 0x3A, 0x60), 0.8));
        let mut ty = ly + 45.0;
        for paragraph in card.text.split('\n') {
            if paragraph.is_empty() {
                ty += 39.0;
                continue;
            }
            for l in c.wrap(paragraph, help_font, geo.s(620.0)) {
                c.text(geo.x(480.0), geo.y(ty), &l, help_font, WHITE);
                ty += 39.0;
            }
        }
        if let (Some((yes, no)), Some(on_yes)) = (&card.answers, card.cursor) {
            // As the tabs: the one the cursor is on white with dark letters.
            let f = (HEAD_FACE, geo.px(34.0), 400);
            let (y0, high, slant) = (geo.y(ty + ANSWERS_AFTER), geo.s(56.0), geo.s(9.0));
            let mut x0 = geo.x(480.0) + slant;
            for (word, picked) in [(yes, on_yes), (no, !on_yes)] {
                let tw = c.width(word, f);
                let x1 = x0 + (tw + geo.s(56.0)).max(geo.s(170.0));
                c.shape((x0 - slant, y0, x1 + slant, y0 + high), WHITE, if picked { 1.0 } else { 0.16 }, !picked, |px, py| {
                    let off = slant * ((py - y0) / high - 0.5);
                    (x0 - off - px).max(px - (x1 - off)).max(y0 - py).max(py - (y0 + high))
                });
                c.text((x0 + x1 - tw) / 2.0, y0 + high / 2.0, word, f, if picked { INK } else { WHITE });
                x0 = x1 + geo.s(16.0);
            }
            let mut right = geo.x(1884.0);
            for (word, key) in v.words.answers.iter().rev() {
                right = foot_button(&mut c, geo, right, foot_mid, word, *key, v.pad, foot_px) - geo.s(36.0);
            }
        } else if let Some((yes, no)) = &card.answers {
            let mut right = geo.x(1884.0);
            right = foot_button(&mut c, geo, right, foot_mid, no, 'B', v.pad, foot_px);
            right -= geo.s(36.0);
            foot_button(&mut c, geo, right, foot_mid, yes, 'A', v.pad, foot_px);
        }
    }
    Some((w, h, c.finish()))
}

#[cfg(test)]
mod tests {
    use super::super::{MAX_RT_TRIAL, NEURAL_TRIAL};
    use super::*;

    thread_local! {
        /// For a test's thread: the most frames generated to one of the title's.
        pub(super) static MOST_TRIAL: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) };
    }

    #[test]
    fn untested_tabs() {
        assert_eq!(untested_tab("shadow_soft_shadows"), 1);
        assert_eq!(untested_tab("rt_local_shadows"), 1);
        assert_eq!(untested_tab("volumetrics_raymarch_quality"), 3);
        assert_eq!(untested_tab("water_simulation_quality"), 4);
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
        use wool_game::settings::{HIDDEN, LATER, SETTINGS};
        for key in HIDDEN.iter().chain(LATER) {
            assert!(SETTINGS.iter().any(|s| s.key == *key), "hidden {key} is no option");
        }
        for (tab, sections) in LAYOUT {
            assert!(wool_core::i18n::lookup(tab).is_some(), "{tab}");
            for (title, keys) in sections.iter() {
                assert!(wool_core::i18n::lookup(title).is_some(), "{title}");
                for key in keys.iter() {
                    assert!(!HIDDEN.contains(key) && !LATER.contains(key), "{key} is hidden and laid out");
                    if let Some(start) = key.strip_prefix('+') {
                        assert!(super::super::extra::start(start).is_some(), "{key}");
                    } else if !key.starts_with('*') {
                        assert!(SETTINGS.iter().any(|s| s.key == *key), "{key}");
                    }
                }
            }
        }
        for key in [
            "look.unused.taa",
            "look.unused.dlss_preset",
            "look.unused.sharpening_off",
            "look.unused.max_rt_model",
            "look.unused.max_rt_level",
            "look.max_rt.not_dlss",
            "look.unused.radar",
            "look.unused.controls",
            "look.unused.reflex",
            "menu.choice.games_own",
            "look.save.title",
            "look.save.text",
            "look.applying.title",
            "look.applying.text",
            "look.applying.slow",
            "look.restart.title",
            "look.restart.text",
            "look.restart.more",
            "look.restart.progress",
            "look.restart.no_launcher",
            "look.restarting.title",
            "look.restarting.text",
        ] {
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

    fn sample(ask: bool) -> View {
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
            notes: vec!["note\tplain".into()],
            foot_note: Some("pending".into()),
            pad: false,
            card: ask.then(|| Card {
                title: "RESET?".into(),
                text: "text\n\nmore".into(),
                answers: Some(("YES".into(), "NO".into())),
                cursor: None,
            }),
            text: 1.0,
            system: None,
            words: Words {
                buttons: [('Y', "RESET ALL"), ('X', "RESET"), ('T', "TAB"), (ARROWS, "CHANGE"), ('A', "SELECT"), ('B', "BACK")].map(|(k, w)| (w.to_owned(), k)).to_vec(),
                answers: [("SELECT".to_owned(), 'A'), ("BACK".to_owned(), 'B')],
            },
        }
    }

    /// Right goes to a row's next value and from the last to the first, left back; confirm does
    /// nothing to it.
    #[test]
    fn the_arrows_step_through_the_values_and_around() {
        let mut m = super::super::leave::tests::Scratch::new("steps");
        let o = m.at("exposure");
        let tabs = tabs(&m.s);
        let (tab, row) = tabs
            .iter()
            .enumerate()
            .find_map(|(i, t)| rows(t).iter().position(|r| *r == Item::Opt(o)).map(|r| (i, r)))
            .expect("its row");
        m.s.menu.look.tab = tab;
        m.s.menu.look.row = vec![0; tabs.len()];
        m.s.menu.look.row[tab] = row;
        let n = m.s.opts[o].def.choices.len();
        assert!(n > 2);
        for next in (0..n).map(Some).chain([None, Some(0)]) {
            m.press(RIGHT);
            assert_eq!(m.s.opts[o].wanted, next);
            m.press(CONFIRM);
            assert_eq!(m.s.opts[o].wanted, next, "confirm is not for a value");
        }
        m.press(LEFT);
        m.press(LEFT);
        assert_eq!(m.s.opts[o].wanted, Some(n - 1));
        m.press(RIGHT);
        assert_eq!(m.s.opts[o].wanted, None);
        assert_eq!(m.s.menu.look.row[tab], row);
        m.press(LEFT);
        m.press(RESET);
        assert_eq!(m.s.opts[o].wanted, None);
    }

    /// Confirm turns a switch over, from what its default stands for too; the arrows leave it, and
    /// the reset gives the default back.
    #[test]
    fn confirm_turns_a_switch_over_and_the_arrows_leave_it() {
        let mut m = super::super::leave::tests::Scratch::new("switches");
        // (On by default, off by default, and the title's own, which it may not have said yet.)
        for (key, title, first) in [("aim_vignette", None, 0), ("hdr", None, 1), ("motion_blur", Some(1.0), 0), ("motion_blur", Some(0.0), 1), ("motion_blur", None, 1)] {
            let o = at_row(&mut m, key);
            m.s.opts[o].title = title;
            for arrow in [LEFT, RIGHT] {
                m.press(arrow);
                assert_eq!(m.s.opts[o].wanted, None, "{key}");
            }
            // At its default it is drawn as a switch too, with the word that is there for it.
            let drawn = |m: &super::super::leave::tests::Scratch| {
                let v = view(&m.s);
                let Line::Row { control, value, .. } = &v.lines[v.picked] else { panic!("a row") };
                (*control, value.clone())
            };
            let default = m.s.opts[o].stands(None);
            assert_eq!(default.map(usize::from), if (key, title) == ("motion_blur", None) { None } else { Some(1 - first) });
            assert_eq!(drawn(&m), (default.map_or(Control::Unsaid, Control::Switch), m.s.opts[o].display_text(None)), "{key}");
            for next in [first, 1 - first, first] {
                m.press(CONFIRM);
                // Back again it is the default it was.
                let wanted = if default == Some(next == 1) { None } else { Some(next) };
                assert_eq!((m.s.opts[o].wanted, drawn(&m).0), (wanted, Control::Switch(next == 1)), "{key} {title:?}");
                m.press(LEFT);
                m.press(RIGHT);
                assert_eq!(m.s.opts[o].wanted, wanted, "{key} {title:?}");
            }
            m.press(RESET);
            assert_eq!(m.s.opts[o].wanted, None, "{key}");
        }
    }

    /// The word of a switch at its default is seen: it is not painted like the same one chosen.
    #[test]
    fn a_switch_at_its_default_says_so() {
        let mut m = super::super::leave::tests::Scratch::new("switch-words");
        let o = at_row(&mut m, "hdr");
        let chosen = |m: &mut super::super::leave::tests::Scratch, pick| {
            m.s.opts[o].wanted = pick;
            m.s.opts[o].saved = pick;
            m.s.opts[o].running = pick;
            let mut v = view(&m.s);
            v.notes.clear();
            paint(&v, 1280, 720).expect("painted").2
        };
        let (default, off, on) = (chosen(&mut m, None), chosen(&mut m, Some(0)), chosen(&mut m, Some(1)));
        assert!(default != off && off != on);
    }

    /// Every row of every tab: it is drawn as what it is, the foot names the buttons that do
    /// something to it, and the others change nothing.
    #[test]
    fn every_row_answers_to_the_buttons_at_its_foot() {
        MAX_RT_TRIAL.set((Some(None), false));
        let mut m = super::super::leave::tests::Scratch::new("every-row");
        let all = tabs(&m.s);
        for (tab, list) in all.iter().map(rows).enumerate() {
            m.s.menu.look.tab = tab;
            for (at, item) in list.iter().enumerate() {
                m.s.menu.look.row = vec![0; all.len()];
                m.s.menu.look.row[tab] = at;
                let v = view(&m.s);
                let Line::Row { control, values, .. } = &v.lines[v.picked] else { panic!("a row: {item:?}") };
                let keys: Vec<char> = v.words.buttons.iter().map(|b| b.1).collect();
                let kind = kind(&m.s, item);
                if locked(&m.s, item) {
                    assert_eq!(keys, ['Y', 'T', 'B'], "{item:?}");
                    continue;
                }
                assert_eq!(keys.contains(&ARROWS), kind == Kind::Values, "{item:?}");
                assert_eq!(keys.contains(&'A'), kind != Kind::Values, "{item:?}");
                assert_eq!(keys.contains(&'X'), has_default(item), "{item:?}");
                match kind {
                    Kind::Values => assert!(*control == Control::Choice && values.len() > 1, "{item:?}"),
                    Kind::Action => assert!(*control == Control::Choice && values.len() == 1, "{item:?}"),
                    Kind::Switch => assert!(*control != Control::Choice, "{item:?}"),
                }
                let label = |m: &super::super::leave::tests::Scratch| {
                    let v = view(&m.s);
                    let Line::Row { value, control, .. } = &v.lines[v.picked] else { panic!("a row") };
                    (value.clone(), *control)
                };
                let before = label(&m);
                // (The panels on the screen are every test's: another may change them meanwhile.)
                if matches!(*item, Item::Start(i) if super::super::extra::STARTS[i].key == "perf_overlay") {
                    continue;
                }
                for press in if kind == Kind::Values { &[CONFIRM][..] } else { &[LEFT, RIGHT] } {
                    m.press(*press);
                    assert!(label(&m) == before && m.s.menu.note.is_none() && menu::rebinding(&m.s).is_none(), "{item:?}");
                    assert!(!m.s.menu.look.ask_reset && m.s.menu.leaving.is_none(), "{item:?}");
                }
            }
        }
    }

    /// The sizes beside the render sizes are those the engine renders, native too.
    #[test]
    fn the_row_shows_the_size_that_is_rendered() {
        let mut m = super::super::leave::tests::Scratch::new("render-size");
        let (mode, output, upscaler) = (m.at("upscaler_mode"), m.at("resolution"), m.at("upscaler"));
        let pick = |m: &super::super::leave::tests::Scratch, o: usize, text: &str| m.s.opts[o].def.choices.iter().position(|c| c.text == text);
        let native = pick(&m, mode, "native").expect("native");
        for (which, size, shown) in [
            ("dlss", "1920x1080", "1920 × 1080"),
            ("fsr", "1920x1080", "1920 × 1072"),
            ("dlss", "5120x1440", "4096 × 1152"),
            ("fsr", "5120x1440", "4096 × 1152"),
            ("dlss", "3840x2160", "3840 × 2160"),
        ] {
            m.s.opts[upscaler].wanted = Some(pick(&m, upscaler, which).expect("the upscaler"));
            m.s.opts[output].wanted = Some(pick(&m, output, size).expect("the output"));
            let opt = &m.s.opts[mode];
            assert_eq!(with_size(&m.s, opt, Some(native), "native".into()), format!("native · {shown}"), "{which} at {size}");
        }
    }

    /// A rate past what the run can make says which comes of it, before it is picked and as
    /// the row's value; the most is asked for each time, for it can rise in play.
    #[test]
    fn a_rate_past_the_most_of_the_run_says_what_comes_of_it() {
        let mut m = super::super::leave::tests::Scratch::new("most-generated");
        let o = at_row(&mut m, "frame_generation");
        let row = |m: &super::super::leave::tests::Scratch| {
            let v = view(&m.s);
            let Line::Row { value, values, .. } = &v.lines[v.picked] else { panic!("a row") };
            (value.clone(), values.clone())
        };
        let choices = m.s.opts[o].def.choices;
        let texts = |m: &super::super::leave::tests::Scratch| (0..choices.len()).map(|i| m.s.opts[o].display_text(Some(i))).collect::<Vec<_>>();
        for most in 1..=3 {
            MOST_TRIAL.set(Some(most));
            let (_, values) = row(&m);
            for (i, text) in texts(&m).into_iter().enumerate() {
                let said = if choices[i].value > f64::from(most) {
                    wool_core::i18n::format("look.fg.this_run", &[&text, &(most + 1)])
                } else {
                    text
                };
                assert_eq!(values.iter().filter(|v| **v == said).count(), 1, "{most}: {said} in {values:?}");
            }
        }
        MOST_TRIAL.set(Some(1));
        choose(&mut m, "frame_generation", "4x");
        let four = m.s.opts[o].display_text(m.s.opts[o].wanted);
        assert_eq!(row(&m).0, wool_core::i18n::format("look.fg.this_run", &[&four, &2]));
        MOST_TRIAL.set(Some(3));
        assert_eq!(row(&m).0, four);
    }

    /// Runs this test's rest in a process of its own, whose `controls.ini` is a
    /// scratch one of `text`: the file is opened once a process. Its path in there.
    fn in_a_child(test: &str, text: Option<&str>, env: &[(&str, &str)]) -> Option<std::path::PathBuf> {
        if let Some(path) = std::env::var_os("WOOL_TEST_CONTROLS_CHILD") {
            return Some(path.into());
        }
        let path = std::env::temp_dir().join(format!("wool-controls-{test}-{}.ini", std::process::id()));
        let _ = std::fs::remove_file(&path);
        if let Some(text) = text {
            std::fs::write(&path, text).unwrap();
        }
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", &format!("settings::look::tests::{test}")])
            .env_remove("WOOL_MNK")
            .env_remove("WOOL_CONTROLS")
            .env_remove("WOOL_MNK_BINDINGS")
            .env("WOOL_TEST_CONTROLS_CHILD", &path)
            .env("WOOL_CONTROLS_INI", &path)
            .envs(env.iter().copied())
            .status()
            .unwrap();
        let _ = std::fs::remove_file(&path);
        assert!(status.success(), "{test}, in its own process");
        None
    }

    /// The Controls tab open, and the place in it of the row `is`.
    fn controls_tab(m: &mut super::super::leave::tests::Scratch) -> Vec<Item> {
        let tabs = tabs(&m.s);
        let tab = tabs.iter().position(|t| rows(t).iter().any(|r| matches!(r, Item::Bind(_)))).expect("the Controls tab");
        m.s.menu.look.tab = tab;
        m.s.menu.look.row = vec![0; tabs.len()];
        rows(&tabs[tab])
    }

    /// With a controller alone the 50 rows of the keyboard and mouse are dimmed,
    /// say why, and do nothing. The camera at the wheel is a controller's too.
    #[test]
    fn the_keyboards_rows_are_dimmed_with_a_controller_alone() {
        let Some(file) = in_a_child("the_keyboards_rows_are_dimmed_with_a_controller_alone", None, &[("WOOL_CONTROLS", "pad")]) else { return };
        // The choice came from the menu's own file, so its row is not fixed.
        super::super::extra::set_by_menu("WOOL_CONTROLS");
        let mut m = super::super::leave::tests::Scratch::new("pad-alone");
        let list = controls_tab(&mut m);
        let tab = m.s.menu.look.tab;
        let dimmed: Vec<bool> = view(&m.s).lines.iter().filter_map(|l| if let Line::Row { dim, .. } = l { Some(*dim) } else { None }).collect();
        assert_eq!(dimmed.len(), list.len());
        // Every key, and beside them the switch, the layout, the reset, keyboard driving and three options.
        assert_eq!(dimmed.iter().filter(|d| **d).count(), mouse::CONTROLS.len() + 7);
        assert_eq!(mouse::CONTROLS.len(), 43);
        let why = t("look.unused.controls");
        for (i, item) in list.iter().enumerate() {
            m.s.menu.look.row[tab] = i;
            m.s.menu.note = None;
            assert_eq!(dimmed[i], of_the_keyboard(item), "{item:?}");
            assert_eq!(view(&m.s).notes.iter().any(|n| n == why), dimmed[i], "{item:?}");
            if dimmed[i] {
                m.press(CONFIRM);
                assert_eq!(m.s.menu.note.as_deref(), Some(why), "{item:?}");
                assert!(menu::rebinding(&m.s).is_none());
            }
        }
        assert!(!file.exists(), "no file is made for a controller alone");
        let camera = Item::Start(super::super::extra::start("vehicle_auto_center").unwrap());
        m.s.menu.look.row[tab] = list.iter().position(|i| *i == camera).unwrap();
        for (press, now) in [(LEFT, "0"), (RIGHT, "auto"), (RIGHT, "1"), (RESET, "auto")] {
            m.press(press);
            assert_eq!(mouse::mode_word(mouse::vehicle_auto_center_mode()), now);
            assert_eq!(m.s.menu.note, None);
        }
        // Its tab's reset takes it too, and touches no key.
        m.press(LEFT);
        m.press(RESET_ALL);
        m.press(CONFIRM);
        assert_eq!(mouse::mode_word(mouse::vehicle_auto_center_mode()), "auto");
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(wool_core::controls::CONTROLS.iter().all(|c| wool_core::controls::keys_text(&text, c.key).as_deref() == Some(c.default)), "{text}");
    }

    /// Keyboard and mouse chosen to play alone: their switch is on whatever the file says, and says why.
    #[test]
    fn the_switch_is_fixed_where_they_play_alone() {
        let Some(_) = in_a_child("the_switch_is_fixed_where_they_play_alone", Some("enabled = 0\n"), &[("WOOL_CONTROLS", "mnk")]) else { return };
        let mut m = super::super::leave::tests::Scratch::new("mnk-alone");
        let list = controls_tab(&mut m);
        let tab = m.s.menu.look.tab;
        m.s.menu.look.row[tab] = list.iter().position(|i| *i == Item::Mnk).unwrap();
        let v = view(&m.s);
        assert!(matches!(&v.lines[v.picked], Line::Row { dim: true, control: Control::Switch(true), .. }));
        assert_eq!(v.notes.first().map(String::as_str), Some(t("look.mnk.alone")));
        m.press(CONFIRM);
        assert!(mouse::on() && m.s.menu.note.as_deref() == Some(t("look.mnk.alone")));
    }

    /// The Controls tab over a file of the player's own from 0.1.4: a new key and one taken
    /// away through the menu's own way, a row's reset, and the tab's, which leaves
    /// what has no row in the tab and the player's comments.
    #[test]
    fn the_controls_tab_changes_and_resets_its_own_rows_alone() {
        const MINE: &str = "# my keys\nsprint_mode = hold\nnative_actions = 0\nvehicle_aim = Num7\nlook_up = P\nprompts = xbox\n\
                            confirm = Num5\nsprint = Z # run\nhorn = J\nview = none\ninvert_y = 1\nwheel_invert = 1\nsensitivity = 2\n\
                            vehicle_auto_center = 0\n";
        let Some(file) = in_a_child("the_controls_tab_changes_and_resets_its_own_rows_alone", Some(MINE), &[]) else { return };
        let mut m = super::super::leave::tests::Scratch::new("controls-reset");
        let list = controls_tab(&mut m);
        let tab = m.s.menu.look.tab;
        let line = |key: &str| {
            let text = std::fs::read_to_string(&file).unwrap();
            let of = |l: &str| l.split(['#', ';']).next().unwrap().split_once('=').map(|(k, v)| (k.trim().to_owned(), v.trim().to_owned()));
            text.lines().filter_map(of).find(|(k, _)| k == key).map(|(_, v)| v)
        };
        let row = |is: &dyn Fn(&Item) -> bool| list.iter().position(is).unwrap();
        let bind = |key: &str| row(&|r: &Item| matches!(r, Item::Bind(i) if mouse::CONTROLS[*i].key == key));
        let give = |m: &mut super::super::leave::tests::Scratch, key: &str, vk: u8| {
            m.s.menu.look.row[tab] = bind(key);
            m.press(CONFIRM);
            assert!(menu::rebinding(&m.s).is_some(), "{key} listens");
            menu::poll(&mut m.s, 0, true, &[vk]);
            menu::poll(&mut m.s, 0, false, &[]);
            menu::poll(&mut m.s, 0, false, &[]);
        };
        assert_eq!((mouse::profile(), mouse::look_invert_y(), mouse::wheel_invert()), (mouse::Profile::Custom, true, true));
        assert!((mouse::look_sensitivity() - 2.0).abs() < 0.001);
        give(&mut m, "shoot_key", b'O');
        assert_eq!(line("shoot_key").as_deref(), Some("Mouse1, O"));
        give(&mut m, "shoot_key", 0x2E);
        assert_eq!(line("shoot_key"), None, "its default is no line");
        // The mouse the other way round: a button given is the only one the row has.
        give(&mut m, "shoot_key", 2);
        give(&mut m, "aim_key", 1);
        assert_eq!((line("shoot_key").as_deref(), line("aim_key").as_deref()), (Some("Mouse2"), Some("Mouse1")));
        give(&mut m, "sprint", b'L');
        assert_eq!((line("sprint").as_deref(), line("confirm").as_deref()), (Some("L"), Some("Num5")));
        // Quick throw's key given to something else is that alone, and may be asked for again.
        give(&mut m, "enter_vehicle", b'G');
        assert_eq!((mouse::binding_text("quick_throw"), mouse::binding_text("enter_vehicle")), ("none".into(), "G".into()));
        give(&mut m, "quick_throw", b'T');
        assert_eq!(line("quick_throw").as_deref(), Some("T"));
        // The layouts: from the player's own to a fixed one, and the switch at once.
        m.s.menu.look.row[tab] = row(&|r| *r == Item::Mnk);
        m.press(CONFIRM);
        assert!(!mouse::on() && mouse::active() && line("enabled").as_deref() == Some("0"));
        m.press(CONFIRM);
        assert!(mouse::on() && line("enabled").is_none());
        // The row's own reset gives what the tab's gives.
        m.s.menu.look.row[tab] = row(&|r| *r == Item::KeyboardDriving);
        assert!(mouse::keyboard_driving_wanted());
        m.press(CONFIRM);
        assert!(!mouse::keyboard_driving_wanted());
        m.press(RESET);
        assert!(mouse::keyboard_driving_wanted());
        assert!(mouse::set_keyboard_driving(false).is_ok());
        m.press(RESET_ALL);
        m.press(CONFIRM);
        for c in mouse::CONTROLS {
            assert_eq!(mouse::binding_text(c.key), c.default, "{}", c.key);
        }
        assert!(mouse::keyboard_driving_wanted() && !mouse::look_invert_y() && !mouse::wheel_invert());
        assert_eq!(mouse::mode_word(mouse::vehicle_auto_center_mode()), "auto");
        assert!((mouse::look_sensitivity() - 1.0).abs() < 0.001);
        for (key, mine) in [("sprint_mode", "hold"), ("native_actions", "0"), ("vehicle_aim", "Num7"), ("look_up", "P"), ("prompts", "xbox"), ("confirm", "Num5")] {
            assert_eq!(line(key).as_deref(), Some(mine), "{key}");
        }
        // The layout's row: classic, and back. Every key is the layout's then, the options stay.
        m.s.menu.look.row[tab] = row(&|r| *r == Item::Profile);
        m.press(LEFT);
        assert_eq!((mouse::profile(), line("walk").as_deref()), (mouse::Profile::Classic, Some("G")));
        m.press(RIGHT);
        assert_eq!((mouse::profile(), line("walk"), line("confirm")), (mouse::Profile::Modern, None, None));
        assert_eq!(line("sprint_mode").as_deref(), Some("hold"));
        // All of it, on a second press: the comments stay.
        give(&mut m, "cover", b'T');
        m.s.menu.look.row[tab] = row(&|r| *r == Item::Preset);
        m.press(CONFIRM);
        m.press(CONFIRM);
        assert_eq!((line("cover"), line("sprint_mode")), (None, None));
        assert!(std::fs::read_to_string(&file).unwrap().starts_with("# my keys\n"));
    }

    /// A menu with the cursor on the row of option `key`.
    fn at_row(m: &mut super::super::leave::tests::Scratch, key: &str) -> usize {
        let o = m.at(key);
        let tabs = tabs(&m.s);
        let (tab, row) = tabs.iter().enumerate().find_map(|(t, x)| rows(x).iter().position(|r| *r == Item::Opt(o)).map(|r| (t, r))).expect(key);
        m.s.menu.look.tab = tab;
        m.s.menu.look.row = vec![0; tabs.len()];
        m.s.menu.look.row[tab] = row;
        o
    }

    /// The row picked: whether it is dimmed and waits, and the lines beside it.
    fn picked(m: &super::super::leave::tests::Scratch) -> (bool, bool, Vec<String>) {
        let v = view(&m.s);
        let Line::Row { dim, pending, .. } = &v.lines[v.picked] else { panic!("a row") };
        (*dim, *pending, v.notes)
    }

    fn choose(m: &mut super::super::leave::tests::Scratch, key: &str, text: &str) {
        let o = m.at(key);
        let to = m.s.opts[o].def.choices.iter().position(|c| c.text == text).expect(text);
        menu::change(&mut m.s, o, Some(to));
    }

    /// Max Ray Tracing where it can run: it is taken at the next start and says so.
    #[test]
    fn max_ray_tracing_waits_for_the_next_start() {
        MAX_RT_TRIAL.set((Some(None), false));
        let mut m = super::super::leave::tests::Scratch::new("max-rt");
        let o = at_row(&mut m, "beer_rr");
        assert_eq!((picked(&m).0, picked(&m).1), (false, false));
        // This run was started with it turned off.
        let opt = &mut m.s.opts[o];
        (opt.wanted, opt.saved, opt.running) = (Some(0), Some(0), Some(0));
        m.press(CONFIRM);
        assert_eq!(m.s.opts[o].wanted.map(|i| m.s.opts[o].def.choices[i].text), Some("on"));
        let (dim, pending, notes) = picked(&m);
        let off = wool_core::i18n::format("menu.status.this_run", &[&m.s.opts[o].display_text(Some(0))]);
        assert!(!dim && pending && notes.iter().any(|n| n.contains(&off)), "{notes:?}");
        assert_eq!(view(&m.s).foot_note.as_deref(), Some(t("look.pending_restart")));
        // Another upscaler chosen beside it: the row says what it needs.
        choose(&mut m, "upscaler", "fsr");
        let (dim, _, notes) = picked(&m);
        assert!(dim && notes.iter().any(|n| n == t("look.max_rt.not_dlss")));
        choose(&mut m, "upscaler", "dlss");
        m.press(RESET);
        // (Its default is on or off by the console: it waits where that is not what runs.)
        let on = m.s.opts[o].stands(None) == Some(true);
        assert_eq!((m.s.opts[o].wanted, picked(&m).0, picked(&m).1), (None, false, on));
    }

    /// Where the PC lacks something the row is dimmed, says what, and does not turn on; what a
    /// file has can be turned off.
    #[test]
    fn max_ray_tracing_is_not_turned_on_where_it_cannot_run() {
        for lack in [Lack::Card, Lack::Memory, Lack::File] {
            MAX_RT_TRIAL.set((Some(Some(lack)), false));
            let mut m = super::super::leave::tests::Scratch::new("max-rt-lacks");
            let o = at_row(&mut m, "beer_rr");
            let (dim, _, notes) = picked(&m);
            assert!(dim && notes.iter().any(|n| n == t(lack.key())), "{lack:?}: {notes:?}");
            for key in [LEFT, RIGHT, RIGHT, CONFIRM] {
                m.press(key);
                assert_ne!(m.s.opts[o].wanted, Some(1), "{lack:?}");
            }
            assert_eq!(m.s.menu.note.as_deref(), Some(t(lack.key())));
            choose(&mut m, "beer_rr", "on");
            m.press(CONFIRM);
            assert_eq!(m.s.opts[o].stands(m.s.opts[o].wanted), Some(false));
            assert!(!picked(&m).1, "off as in this run");
        }
    }

    /// While the title runs with it nothing in the menu takes DLSS away: another upscaler waits
    /// for the next start, by its row, by the resets and by a file alike.
    #[test]
    fn nothing_takes_dlss_away_while_max_ray_tracing_runs() {
        MAX_RT_TRIAL.set((Some(None), true));
        let mut m = super::super::leave::tests::Scratch::new("max-rt-runs");
        choose(&mut m, "beer_rr", "on");
        let o = at_row(&mut m, "upscaler");
        assert!(matches!(m.s.opts[o].when(true), When::Start(why) if why.contains("Max Ray Tracing")));
        choose(&mut m, "upscaler", "fsr");
        let opt = &m.s.opts[o];
        assert!(opt.running.is_none() && opt.queued.is_none() && !opt.waits(), "the run keeps DLSS, the file has the change");
        let (_, pending, notes) = picked(&m);
        assert!(pending && notes.iter().any(|n| n.contains(t("setting.start_reason.max_rt"))), "{notes:?}");
        // The menu closes without asking for a reset of the renderer.
        assert!(!super::super::leave::waiting(&m.s));
        // Its size is still changed in play.
        let mode = m.at("upscaler_mode");
        assert_eq!(m.s.opts[mode].when(true), When::Reset);
        for (key, why) in [("dlss_preset", "look.unused.max_rt_model"), ("reflection_quality", "look.unused.max_rt_level")] {
            at_row(&mut m, key);
            let (dim, _, notes) = picked(&m);
            assert!(dim && notes.iter().any(|n| n == t(why)), "{key}");
        }
        // Turned off, it runs until the next start.
        let own = at_row(&mut m, "beer_rr");
        m.s.opts[own].running = Some(1);
        m.press(CONFIRM);
        assert_eq!((m.s.opts[own].wanted, m.s.opts[own].running, picked(&m).1), (Some(0), Some(1), true));
    }

    /// Neural rendering: off by default, in a section that says it is a trial, right above ray
    /// tracing. Where the PC lacks something the row is
    /// dimmed, says what, and does not turn on; what a file has can be turned off.
    #[test]
    fn neural_rendering_is_not_turned_on_where_it_cannot_run() {
        use wool_gpu::dlss::nr::Lack as Neural;
        let (_, sections) = LAYOUT.iter().find(|(tab, _)| *tab == "look.tab.upscaling").unwrap();
        let titles: Vec<&str> = sections.iter().map(|(title, _)| *title).collect();
        assert_eq!(titles[..3], ["look.section.upscaler", "look.section.neural", "look.section.ray_tracing"]);
        for lack in [Neural::Card, Neural::File] {
            NEURAL_TRIAL.set(Some(Some(lack)));
            let mut m = super::super::leave::tests::Scratch::new("neural-lacks");
            let o = at_row(&mut m, "neural_rendering");
            assert_eq!((m.s.opts[o].written(), m.s.opts[o].stands(None)), (None, Some(false)));
            let (dim, _, notes) = picked(&m);
            assert!(dim && notes.iter().any(|n| n == t(lack.key())), "{lack:?}: {notes:?}");
            m.press(CONFIRM);
            assert_ne!(m.s.opts[o].stands(m.s.opts[o].wanted), Some(true), "{lack:?}");
            assert_eq!(m.s.menu.note.as_deref(), Some(t(lack.key())));
            choose(&mut m, "neural_rendering", "on");
            m.press(CONFIRM);
            assert_eq!(m.s.opts[o].stands(m.s.opts[o].wanted), Some(false));
        }
        // Where it can: it turns on, its size with it, and it says that it needs an upscaler.
        NEURAL_TRIAL.set(Some(None));
        let mut m = super::super::leave::tests::Scratch::new("neural");
        at_row(&mut m, "neural_rendering_scale");
        let (dim, _, notes) = picked(&m);
        assert!(dim && notes.iter().any(|n| n == t("look.neural.off")), "{notes:?}");
        let o = at_row(&mut m, "neural_rendering");
        assert!(!picked(&m).0);
        m.press(CONFIRM);
        assert_eq!(m.s.opts[o].stands(m.s.opts[o].wanted), Some(true));
        at_row(&mut m, "neural_rendering_scale");
        assert!(!picked(&m).0);
        choose(&mut m, "upscaler", "off");
        let (dim, _, notes) = picked(&m);
        assert!(dim && notes.iter().filter(|n| n.contains(t("look.neural.no_upscaler"))).count() == 1, "{notes:?}");
        choose(&mut m, "neural_rendering", "off");
    }

    /// The kind of sharpening is DLSS's: with another upscaler, or none of it, the row is dimmed
    /// and says why. Left alone it is RCAS, at the strength of before.
    #[test]
    fn the_kind_of_sharpening_is_dlsss_alone() {
        let mut m = super::super::leave::tests::Scratch::new("sharpening-kind");
        let o = at_row(&mut m, "upscaler_sharpener");
        assert_eq!((m.s.opts[o].written(), m.s.opts[o].display_text(Some(1)).as_str()), (None, "CAS"));
        assert!(m.s.opts[o].display_text(None).contains("RCAS"));
        assert_eq!(wool_gpu::sharpen::DEFAULT, 0.2);
        assert!(!picked(&m).0);
        for (key, off, on, why) in [
            ("upscaler", "fsr", "dlss", "look.unused.dlss_preset"),
            ("upscaler_sharpening", "off", "0.4", "look.unused.sharpening_off"),
        ] {
            choose(&mut m, key, off);
            let (dim, _, notes) = picked(&m);
            assert!(dim && notes.iter().any(|n| n == t(why)), "{key}: {notes:?}");
            choose(&mut m, key, on);
            assert!(!picked(&m).0, "{key}");
        }
    }

    /// The reset of the tab with the text size takes it too.
    #[test]
    fn a_tabs_reset_takes_the_text_size_too() {
        let mut m = super::super::leave::tests::Scratch::new("tab-reset-own");
        let tabs = tabs(&m.s);
        m.s.menu.look.tab = tabs.iter().position(|t| rows(t).contains(&Item::Text)).expect("its row");
        m.s.menu.look.row = vec![0; tabs.len()];
        menu::set_value(&mut m.s, "text", Some("large"));
        assert_eq!(text_name(&m.s), "large");
        m.press(RESET_ALL);
        m.press(CONFIRM);
        assert_eq!(text_name(&m.s), "small");
    }

    /// A start option changed in play says that it waits, and what this run has;
    /// put back, it waits for nothing.
    #[test]
    fn a_start_option_changed_in_play_says_it_waits() {
        let mut m = super::super::leave::tests::Scratch::new("start-waits");
        let i = super::super::extra::start("no_tearing").unwrap();
        let tabs = tabs(&m.s);
        let (tab, row) = tabs.iter().enumerate().find_map(|(t, x)| rows(x).iter().position(|r| *r == Item::Start(i)).map(|r| (t, r))).unwrap();
        m.s.menu.look.tab = tab;
        m.s.menu.look.row = vec![0; tabs.len()];
        m.s.menu.look.row[tab] = row;
        let said = |m: &super::super::leave::tests::Scratch| {
            let v = view(&m.s);
            let Line::Row { pending, .. } = &v.lines[v.picked] else { panic!("a row") };
            let off = wool_core::i18n::format("menu.status.this_run", &[&t("menu.choice.off")]);
            (*pending, v.notes.contains(&off), v.foot_note.is_some())
        };
        assert_eq!(said(&m), (false, false, false));
        m.press(CONFIRM);
        assert_eq!(said(&m), (true, true, true));
        m.press(CONFIRM);
        assert_eq!(said(&m), (false, false, false));
        // What is taken at once never waits.
        let shown = super::super::extra::start("perf_overlay").unwrap();
        super::super::extra::set(&mut m.s, shown, 1);
        assert_eq!(super::super::extra::waits(&m.s, shown), None);
        super::super::extra::set(&mut m.s, shown, 0);
    }

    /// Reset of a tab takes back all of its rows the menu sets, the ones for the
    /// next start too, and none of another tab's; every tab's leaves those.
    #[test]
    fn a_tabs_reset_takes_its_start_options_too() {
        let mut m = super::super::leave::tests::Scratch::new("tab-reset");
        let start = |key: &str| super::super::extra::start(key).unwrap();
        let (here, there) = (start("no_tearing"), start("skip_intro"));
        let tabs = tabs(&m.s);
        let of = |i: usize| tabs.iter().position(|t| rows(t).contains(&Item::Start(i))).unwrap();
        assert_ne!(of(here), of(there), "in tabs of their own");
        m.s.menu.look.tab = of(here);
        m.s.menu.look.row = vec![0; tabs.len()];
        let kept = |m: &super::super::leave::tests::Scratch| [here, there].map(|i| super::super::extra::current(&m.s, i));
        for i in [here, there] {
            super::super::extra::set(&mut m.s, i, 1);
        }
        assert_eq!(kept(&m), [1, 1]);
        // Every tab's: the title's settings alone.
        m.s.menu.look.ask_reset = true;
        m.s.menu.look.reset_everything = true;
        m.press(CONFIRM);
        assert_eq!(kept(&m), [1, 1]);
        m.press(RESET_ALL);
        assert!(m.s.menu.look.ask_reset);
        m.press(CONFIRM);
        assert_eq!(kept(&m), [0, 1]);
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

    /// The question whether to start again names what waits: a few in lines, more in one, and
    /// the rest by their number.
    #[test]
    fn the_options_that_wait_are_named() {
        let names = |n: usize| (1..=n).map(|i| format!("Option {i}")).collect::<Vec<_>>();
        for (n, middle) in [
            (1, "Option 1".to_owned()),
            (4, "Option 1\nOption 2\nOption 3\nOption 4".to_owned()),
            (5, names(5).join(", ")),
            (8, names(8).join(", ")),
            (11, wool_core::i18n::format("look.restart.more", &[&names(8).join(", "), &"3"])),
        ] {
            let text = restart_text(&names(n), false);
            assert_eq!(text, format!("{}\n\n{middle}\n\n{}", t("look.restart.text"), t("look.restart.progress")), "{n}");
        }
    }

    /// However long it is, its answers are under its text and over the foot.
    #[test]
    fn a_long_question_begins_higher_up() {
        assert_eq!(card_top(1, 9), CARD_TOP);
        for (title, rows) in [(1, 10), (2, 9), (2, 11), (2, 14)] {
            let top = card_top(title, rows);
            let answers = top + (title - 1) as f32 * 86.0 + 98.0 + rows as f32 * 39.0 + ANSWERS_AFTER;
            assert!(top < CARD_TOP && top > 100.0 && (answers - ANSWERS_LOWEST).abs() < 0.01, "{title} {rows}: {top}");
        }
    }

    /// The cursor of that question is on no when it comes, and is seen to move.
    #[test]
    fn the_cursor_stands_on_no() {
        super::super::restart::tests::launcher(true);
        let mut m = super::super::leave::tests::Scratch::new("cursor");
        m.change("resolution", Some(1));
        m.press(BACK);
        let v = view(&m.s);
        let card = v.card.as_ref().expect("the page");
        assert_eq!(card.cursor, Some(false));
        assert!(card.text.contains(menu::setting_label(m.s.opts[m.at("resolution")].def)));
        let no = paint(&v, 1280, 720).expect("painted");
        m.press(LEFT);
        let v = view(&m.s);
        assert_eq!(v.card.as_ref().and_then(|c| c.cursor), Some(true));
        assert!(paint(&v, 1280, 720).expect("painted") != no);
        m.press(CONFIRM);
        let card = view(&m.s).card.expect("the page");
        assert!(card.answers.is_none() && card.cursor.is_none());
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
        v.notes = vec!["Takes effect at once.".into()];
        v.foot_note = Some("Some changes apply when the game restarts.".into());
        v.text = 1.12;
        v.words.buttons = [('Y', "RESET ALL"), ('X', "RESET TO DEFAULT"), ('T', "SWITCH TAB"), (ARROWS, "CHANGE"), ('B', "BACK")]
            .map(|(k, w)| (w.to_owned(), k))
            .to_vec();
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

    /// A picture of the look in `WOOL_MENU_SHOT` (a .ppm file), to compare with TrustNo1's.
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

    /// The menu and the pages shown as it is left, from the menu's own state, as .ppm files in
    /// the folder `WOOL_MENU_PAGES`: the first tab, a row that waits, the question and the page
    /// of the changes being applied, the question in every language.
    #[test]
    #[ignore = "writes pictures; run alone with WOOL_MENU_PAGES"]
    fn pages_pictures() {
        let Some(dir) = std::env::var_os("WOOL_MENU_PAGES").map(std::path::PathBuf::from) else { return };
        let write = |s: &State, name: &str| {
            let (w, h, px) = paint(&view(s), 1920, 1080).expect("painted");
            let mut ppm = format!("P6\n{w} {h}\n255\n").into_bytes();
            for p in px {
                ppm.extend_from_slice(&p[..3]);
            }
            std::fs::write(dir.join(format!("{name}.ppm")), ppm).unwrap();
        };
        wool_core::i18n::set_language(Some("en"));
        let mut m = super::super::leave::tests::Scratch::new("pages");
        m.press(RIGHT);
        m.press(LEFT);
        m.s.menu.look.pad = true;
        write(&m.s, "menu-general");
        // Every tab, at its first row and at its last.
        for i in 0..tabs(&m.s).len() {
            let last = rows(&tabs(&m.s)[i]).len().saturating_sub(1);
            m.s.menu.look.tab = i;
            for (at, end) in [(0, "top"), (last, "end")] {
                m.s.menu.look.row = vec![0; tabs(&m.s).len()];
                m.s.menu.look.row[i] = at;
                write(&m.s, &format!("tab-{:02}-{end}", i + 1));
            }
        }
        m.s.menu.look.tab = 0;
        let go = |m: &mut super::super::leave::tests::Scratch, key: &str| {
            let o = m.at(key);
            let tabs = tabs(&m.s);
            m.s.menu.look.row = vec![0; tabs.len()];
            for (i, t) in tabs.iter().enumerate() {
                if let Some(r) = rows(t).iter().position(|r| *r == Item::Opt(o)) {
                    m.s.menu.look.tab = i;
                    m.s.menu.look.row[i] = r;
                }
            }
        };
        go(&mut m, "dlss_preset");
        write(&m.s, "menu-at-once");
        go(&mut m, "upscaler_mode");
        m.press(RIGHT);
        write(&m.s, "menu-waits");
        go(&mut m, "resolution");
        m.press(RIGHT);
        write(&m.s, "menu-next-start");
        // Max Ray Tracing: turned on and waiting, in every language, and on a card without it.
        MAX_RT_TRIAL.set((Some(None), false));
        go(&mut m, "beer_rr");
        choose(&mut m, "beer_rr", "off");
        for lang in ["en", "de", "es", "fr", "pl", "pt-BR", "ru", "tr", "zh-CN", "zh-TW"] {
            wool_core::i18n::set_language(Some(lang));
            write(&m.s, &format!("max-rt-{lang}"));
        }
        wool_core::i18n::set_language(Some("en"));
        MAX_RT_TRIAL.set((Some(Some(Lack::Memory)), false));
        write(&m.s, "max-rt-lacks");
        MAX_RT_TRIAL.set((Some(None), true));
        choose(&mut m, "upscaler", "fsr");
        go(&mut m, "upscaler");
        write(&m.s, "max-rt-upscaler");
        choose(&mut m, "upscaler", "dlss");
        MAX_RT_TRIAL.set((Some(None), false));
        m.press(BACK);
        for lang in ["en", "de", "es", "fr", "pl", "pt-BR", "ru", "tr", "zh-CN", "zh-TW"] {
            wool_core::i18n::set_language(Some(lang));
            write(&m.s, &format!("save-{lang}"));
        }
        wool_core::i18n::set_language(Some("en"));
        m.s.menu.look.pad = false;
        write(&m.s, "save-en-keyboard");
        m.press(CONFIRM);
        write(&m.s, "applying");
        // Start the game again? In every language, with one option, a few and many; then the
        // page while it ends.
        super::super::restart::tests::launcher(true);
        let mut m = super::super::leave::tests::Scratch::new("pages-restart");
        m.s.menu.look.pad = true;
        m.change("resolution", Some(3));
        m.press(BACK);
        write(&m.s, "restart-one");
        m.press(BACK);
        m.press(super::super::menu::TOGGLE);
        m.change("beer_rr", Some(0));
        m.change("hdr", Some(1));
        let skip = super::super::extra::start("skip_intro").expect("an option");
        super::super::extra::set(&mut m.s, skip, 1);
        m.press(BACK);
        for lang in ["en", "de", "es", "fr", "pl", "pt-BR", "ru", "tr", "zh-CN", "zh-TW"] {
            wool_core::i18n::set_language(Some(lang));
            write(&m.s, &format!("restart-{lang}"));
        }
        menu::set_value(&mut m.s, "text", Some("xlarge"));
        for lang in ["fr", "ru"] {
            wool_core::i18n::set_language(Some(lang));
            write(&m.s, &format!("restart-{lang}-large"));
        }
        menu::set_value(&mut m.s, "text", None);
        wool_core::i18n::set_language(Some("en"));
        m.press(LEFT);
        m.s.menu.look.pad = false;
        write(&m.s, "restart-on-yes");
        m.press(BACK);
        m.press(super::super::menu::TOGGLE);
        for (i, o) in super::super::extra::STARTS.iter().enumerate() {
            if super::super::share::start_needs_restart(o.key) && o.key != "graphics_preset" && o.store == super::super::extra::Store::Menu {
                super::super::extra::set(&mut m.s, i, 1);
            }
        }
        m.press(BACK);
        for lang in ["en", "de", "ru"] {
            wool_core::i18n::set_language(Some(lang));
            write(&m.s, &format!("restart-many-{lang}"));
        }
        wool_core::i18n::set_language(Some("en"));
        m.press(LEFT);
        m.press(CONFIRM);
        write(&m.s, "restarting");
    }
}
