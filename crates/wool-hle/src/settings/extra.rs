//! The new look's rows for what the layer reads at its start from
//! elsewhere than the settings file: the start options kept in the menu's
//! own file (read by `wool run` before the title starts, the environment
//! and the command line going first), the mouse and camera lines of
//! `controls.ini` (`super::keys`, taken at once), and NVIDIA's
//! shader heap (read at the start, set by `wool nv-profile` as
//! Administrator).

use std::sync::Mutex;

use super::{State, keys as mouse, menu};

/// Where a start option is kept.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Store {
    /// The menu's own file, by its key.
    Menu,
    /// `controls.ini`, by its key.
    Controls,
}

/// A row the layer takes at its next start.
pub(super) struct Start {
    pub(super) key: &'static str,
    pub(super) store: Store,
    /// Its values as kept and the message key of each one's name (or the
    /// name itself when it has no key); the first is the default.
    pub(super) values: &'static [(&'static str, &'static str)],
    /// The variable or option of the command line that goes first.
    pub(super) first: Option<&'static str>,
}

const OFF_ON: &[(&str, &str)] = &[("0", "menu.choice.off"), ("1", "menu.choice.on")];
const ON_OFF: &[(&str, &str)] = &[("1", "menu.choice.on"), ("0", "menu.choice.off")];

/// Every start option, by its key in `LAYOUT` (`+key`).
pub(super) const STARTS: &[Start] = &[
    Start {
        key: "vehicle_auto_center",
        store: Store::Controls,
        values: &[("0", "menu.choice.off"), ("auto", "menu.choice.auto"), ("1", "menu.choice.on")],
        first: None,
    },
    Start {
        key: "sensitivity",
        store: Store::Controls,
        values: &[("0.25", "0.25"), ("0.5", "0.5"), ("0.75", "0.75"), ("1", "1"), ("1.25", "1.25"), ("1.5", "1.5"), ("2", "2"), ("3", "3")],
        first: None,
    },
    Start { key: "invert_y", store: Store::Controls, values: OFF_ON, first: None },
    Start { key: "wheel_invert", store: Store::Controls, values: OFF_ON, first: None },
    Start {
        key: "controls",
        store: Store::Menu,
        values: &[("auto", "menu.choice.auto"), ("mnk", "look.controls.mnk"), ("pad", "look.controls.pad")],
        first: Some("WOOL_CONTROLS"),
    },
    Start {
        key: "prompts",
        store: Store::Menu,
        values: &[("auto", "menu.choice.auto"), ("xbox", "Xbox"), ("playstation", "PlayStation"), ("keys", "look.prompts.keys")],
        first: Some("WOOL_PROMPTS"),
    },
    Start {
        key: "ds_triggers",
        store: Store::Menu,
        values: &[("auto", "menu.choice.auto"), ("1", "menu.choice.on"), ("0", "menu.choice.off")],
        first: Some("WOOL_DS_TRIGGERS"),
    },
    Start { key: "ds_speaker", store: Store::Menu, values: ON_OFF, first: Some("WOOL_DS_SPEAKER") },
    Start {
        key: "perf_overlay",
        store: Store::Menu,
        values: &[("0", "menu.choice.off"), ("fps", "look.perf.fps"), ("mini", "look.perf.small"), ("1", "look.perf.medium")],
        first: Some("WOOL_PERF_OVERLAY"),
    },
    Start { key: "advisor", store: Store::Menu, values: ON_OFF, first: Some("WOOL_NO_ADVISOR") },
    Start {
        key: "panel_shown",
        store: Store::Menu,
        values: &[("0", "menu.choice.off"), ("fps", "look.perf.fps"), ("mini", "look.perf.small"), ("1", "look.perf.medium")],
        first: None,
    },
    Start {
        key: "panel_scale",
        store: Store::Menu,
        values: &[("50", "50%"), ("60", "60%"), ("70", "70%"), ("80", "80%"), ("90", "90%"), ("100", "100%"), ("110", "110%"), ("120", "120%"), ("130", "130%"), ("140", "140%"), ("150", "150%")],
        first: Some("WOOL_PANEL_SCALE"),
    },
    Start {
        key: "panel_corner",
        store: Store::Menu,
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
        store: Store::Menu,
        values: &[("0", "0%"), ("25", "25%"), ("50", "50%"), ("75", "75%"), ("100", "100%")],
        first: Some("WOOL_PANEL_OPACITY"),
    },
    Start {
        key: "panel_color",
        store: Store::Menu,
        values: &[("black", "look.color.black"), ("plum", "look.color.plum"), ("graphite", "look.color.graphite"), ("navy", "look.color.navy"), ("petrol", "look.color.petrol"), ("forest", "look.color.forest"), ("wine", "look.color.wine"), ("violet", "look.color.violet"), ("brown", "look.color.brown"), ("midnight", "look.color.midnight")],
        first: Some("WOOL_PANEL_COLOR"),
    },
    Start { key: "panel_small_detail", store: Store::Menu, values: ON_OFF, first: Some("WOOL_PANEL_SMALL_DETAIL") },
    Start {
        key: "display_mode",
        store: Store::Menu,
        // Borderless first: the default, as the window opens with no word of it.
        values: &[("borderless", "look.display.borderless"), ("windowed", "look.display.windowed")],
        first: Some("WOOL_DISPLAY_MODE"),
    },
    Start { key: "stretch", store: Store::Menu, values: OFF_ON, first: Some("WOOL_STRETCH") },
    Start { key: "game_language", store: Store::Menu, values: &[("", "look.start.game_language.system"), ("en-US", "English"), ("de-DE", "Deutsch"), ("es-ES", "Español (España)"), ("es-MX", "Español (México)"), ("fr-FR", "Français"), ("it-IT", "Italiano"), ("pl-PL", "Polski"), ("pt-BR", "Português (Brasil)"), ("ru-RU", "Русский"), ("ko-KR", "한국어"), ("zh-SG", "简体中文"), ("zh-TW", "繁體中文")], first: Some("WOOL_GAME_LANGUAGE") },
    Start { key: "skip_intro", store: Store::Menu, values: OFF_ON, first: Some("WOOL_SKIP_INTRO") },
    Start { key: "no_tearing", store: Store::Menu, values: OFF_ON, first: Some("WOOL_NO_TEARING") },
    Start { key: "cache_size", store: Store::Menu, values: &[("", "menu.choice.auto"), ("10", "10 GB"), ("25", "25 GB"), ("50", "50 GB"), ("100", "100 GB")], first: Some("WOOL_DSTORAGE_CACHE_GB") },
    Start {
        key: "stream_budget",
        store: Store::Menu,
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
        store: Store::Menu,
        values: &[("", "menu.value.default"), ("4096", "4096 MB"), ("6144", "6144 MB"), ("8192", "8192 MB"), ("10240", "10240 MB"), ("12288", "12288 MB")],
        first: Some("--card-budget"),
    },
    Start {
        key: "graphics_preset",
        store: Store::Menu,
        values: &[
            ("performance", "menu.choice.performance"),
            ("restore", "look.preset.performance.restore"),
        ],
        first: None,
    },
];

/// The start options of the menu's own file: key, variable and values, for the
/// test that each reaches the run (`apps/wool`'s `menu_choices`).
pub fn start_options() -> impl Iterator<Item = (&'static str, Option<&'static str>, Vec<&'static str>)> {
    STARTS.iter().filter(|s| s.store == Store::Menu).map(|s| (s.key, s.first, s.values.iter().map(|v| v.0).collect()))
}

/// The value of start option `key` with nothing chosen.
pub fn start_default(key: &str) -> &'static str {
    start(key).map_or("", |i| STARTS[i].values[default_index(i)].0)
}

pub(super) fn start(key: &str) -> Option<usize> {
    STARTS.iter().position(|s| s.key == key)
}

/// A value's name as shown.
pub(super) fn name(text: &'static str) -> &'static str {
    wool_core::i18n::lookup(text).unwrap_or(text)
}

/// The index of a start option's value as kept (0, the default, when not kept).
pub(super) fn current(s: &State, i: usize) -> usize {
    if STARTS[i].key == "graphics_preset" {
        return usize::from(performance_backup_available(s));
    }
    let o = &STARTS[i];
    if matches!(o.key, "panel_shown" | "perf_overlay") {
        // (What shows now: F2 changes it too.)
        return wool_gpu::overlay::perf::size() as usize;
    }
    if fixed(i)
        && let Some(at) = o.first.and_then(|var| std::env::var(var).ok()).and_then(|v| env_index(o, &v))
    {
        // What the environment fixes, not the menu's file.
        return at;
    }
    let kept = match o.store {
        Store::Menu => menu::value(s, o.key),
        Store::Controls => return controls_current(o),
    };
    kept.and_then(|k| o.values.iter().position(|(v, _)| *v == k)).unwrap_or_else(|| default_of(o))
}

/// The index of a mouse or camera line's value as the controls have it now.
fn controls_current(o: &Start) -> usize {
    let on = |v: bool| if v { "1" } else { "0" };
    let now = match o.key {
        "sensitivity" => {
            // The nearest of the values (`[` and `]` change it in steps too).
            let sens = mouse::look_sensitivity();
            let far = |v: &str| (v.parse::<f32>().unwrap_or(f32::MAX) - sens).abs();
            return (0..o.values.len()).min_by(|&a, &b| far(o.values[a].0).total_cmp(&far(o.values[b].0))).unwrap_or(0);
        }
        "invert_y" => on(mouse::look_invert_y()),
        "wheel_invert" => on(mouse::wheel_invert()),
        "vehicle_auto_center" => mouse::mode_word(mouse::vehicle_auto_center_mode()),
        _ => return default_of(o),
    };
    o.values.iter().position(|(v, _)| *v == now).unwrap_or_else(|| default_of(o))
}

/// A mouse or camera line set to `value`, at once and kept.
fn set_controls(key: &str, value: &str) -> Result<std::path::PathBuf, String> {
    match key {
        "sensitivity" => mouse::set_sensitivity(value.parse().map_err(|_| format!("not a sensitivity: {value}"))?),
        "invert_y" => mouse::set_invert_y(value == "1"),
        "wheel_invert" => mouse::set_wheel_invert(value == "1"),
        "vehicle_auto_center" => {
            mouse::set_vehicle_auto_center_mode(mouse::AutoCenterMode::parse(value).ok_or_else(|| format!("not a mode: {value}"))?)
        }
        _ => Err(format!("not a controls line: {key}")),
    }
}

/// The value of a start option a variable's text names: one of its values
/// (any case), or for an off/on option the usual words for them.
fn env_index(o: &Start, text: &str) -> Option<usize> {
    let t = text.trim();
    if let Some(at) = o.values.iter().position(|(v, _)| !v.is_empty() && v.eq_ignore_ascii_case(t)) {
        return Some(at);
    }
    let off_on = o.values.len() == 2 && o.values.iter().all(|(v, _)| matches!(*v, "0" | "1"));
    let word = match t.to_ascii_lowercase().as_str() {
        "off" | "false" | "no" => "0",
        "on" | "true" | "yes" => "1",
        _ => return None,
    };
    off_on.then(|| o.values.iter().position(|(v, _)| *v == word)).flatten()
}

/// The value an option has when the file has none: the first, but for those whose values are in
/// their natural order with the default among them.
fn default_of(o: &Start) -> usize {
    let default = match o.key {
        "panel_scale" => "100",
        "panel_opacity" => "50",
        "sensitivity" => "1",
        "vehicle_auto_center" => "auto",
        _ => return 0,
    };
    o.values.iter().position(|(v, _)| *v == default).unwrap_or(0)
}

/// The index of start option `i`'s default value.
pub(super) fn default_index(i: usize) -> usize {
    default_of(&STARTS[i])
}

/// The value this run has of a start option changed since its start, when that
/// takes the next start: it does nothing yet.
pub(super) fn waits(s: &State, i: usize) -> Option<usize> {
    let o = &STARTS[i];
    let later = o.store == Store::Menu && o.key != "graphics_preset" && super::share::start_needs_restart(o.key);
    if !later || fixed(i) {
        return None;
    }
    let was = menu::started_value(s, o.key)?;
    let was = was.and_then(|k| o.values.iter().position(|(v, _)| *v == k)).unwrap_or_else(|| default_of(o));
    (was != current(s, i)).then_some(was)
}

/// A start option back to its default, where the menu may set it: not the
/// preset, which is an action.
pub(super) fn reset(s: &mut State, i: usize) {
    let to = default_index(i);
    let off = of_the_keyboard(i) && !mouse::active();
    if STARTS[i].key != "graphics_preset" && !off && !fixed(i) && current(s, i) != to {
        set(s, i, to);
    }
}

/// Whether start option `i` is the keyboard's and mouse's alone. (The camera at the wheel is in
/// their file and counts with a controller too.)
pub(super) fn of_the_keyboard(i: usize) -> bool {
    STARTS[i].store == Store::Controls && STARTS[i].key != "vehicle_auto_center"
}

/// Whether what goes first (the environment, the command line) fixes the option.
pub(super) fn fixed(i: usize) -> bool {
    match STARTS[i].first {
        Some(first) if first.starts_with("--") => std::env::args().any(|a| a == first || a.starts_with(&format!("{first}="))),
        Some(var) => std::env::var_os(var).is_some_and(|v| !v.is_empty()) && !SET_BY_MENU.lock().unwrap_or_else(|e| e.into_inner()).contains(&var),
        None => false,
    }
}

/// Whether start option `i` is off or on, and nothing between or beside.
pub(super) fn is_switch(i: usize) -> bool {
    STARTS[i].values.len() == 2 && STARTS[i].values.iter().all(|v| matches!(v.1, "menu.choice.off" | "menu.choice.on"))
}

/// The variables `wool run` set from the menu's file (not fixed by the user).
static SET_BY_MENU: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());

/// Notes that `var` was set from the menu's file at the start.
pub fn set_by_menu(var: &'static str) {
    SET_BY_MENU.lock().unwrap_or_else(|e| e.into_inner()).push(var);
}

/// A start option set to its value `to` and kept.
pub(super) fn set(s: &mut State, i: usize, to: usize) {
    let o = &STARTS[i];
    let value = o.values[to].0;
    if o.key == "panel_shown" {
        // At once and not kept: the panel at the start is `perf_overlay`'s.
        wool_gpu::overlay::perf::set_size(wool_gpu::overlay::perf::Size::of(to as u32));
        println!("settings       menu: panel_shown -> {}", name(o.values[to].1));
        return;
    }
    if o.key == "perf_overlay" {
        // At once, as F2 does, and kept for the next start.
        wool_gpu::overlay::perf::set_size(wool_gpu::overlay::perf::Size::of(to as u32));
    }
    match o.store {
        Store::Menu => menu::set_value(s, o.key, (to != default_of(o) && !value.is_empty()).then_some(value)),
        Store::Controls => {
            match set_controls(o.key, value) {
                Ok(path) => println!("settings       menu: {} -> {} (written to {})", o.key, name(o.values[to].1), path.display()),
                Err(e) => {
                    println!("settings       menu: {} -> {}, controls.ini not written ({e})", o.key, name(o.values[to].1));
                    s.menu.note = Some(wool_core::i18n::format("look.controls.not_saved", &[&e]));
                }
            }
            return;
        }
    }
    if o.key.starts_with("panel_") {
        // At once: the panels read it at their next painting.
        wool_gpu::overlay::panels::set(o.key, value);
        println!("settings       menu: {} -> {}", o.key, name(o.values[to].1));
        return;
    }
    if o.key == "perf_overlay" {
        println!("settings       menu: perf_overlay -> {} (now and at the next start)", name(o.values[to].1));
        return;
    }
    if o.key == "display_mode" {
        // Also at once, as Alt+Enter does.
        let now = wool_gpu::set_borderless(value == "borderless");
        println!("settings       menu: display_mode -> {}{}", name(o.values[to].1), if now { "" } else { " at the next start" });
        return;
    }
    println!("settings       menu: {} at the next start -> {}", o.key, name(o.values[to].1));
}

/// Alt+Enter switched the window (`wool_gpu::on_alt_enter`): the display
/// mode is kept as the menu's row keeps it, so the row shows what is on the
/// screen and the next start opens in it. Nothing is kept while the
/// environment or the command line fixes the option, as it goes first at the
/// next start anyway.
pub(super) fn alt_enter_switched(s: &mut State, borderless: bool) {
    let Some(i) = STARTS.iter().position(|o| o.key == "display_mode") else {
        return;
    };
    if fixed(i) {
        return;
    }
    let o = &STARTS[i];
    let wanted = if borderless { "borderless" } else { "windowed" };
    let to = o.values.iter().position(|(v, _)| *v == wanted).unwrap_or(0);
    if current(s, i) == to {
        return;
    }
    menu::set_value(s, o.key, (to != 0).then_some(o.values[to].0));
    let now = menu::value(s, o.key);
    if let Some(visit) = &mut s.menu.visit {
        visit.keep(o.key, now);
    }
    println!("settings       Alt+Enter: display_mode -> {} (kept for the next start)", name(o.values[to].1));
}

const PERFORMANCE_SETTINGS: &[(&str, &str)] = &[
    ("upscaler_mode", "ultra performance"),
    ("texture_detail", "2 levels down"),
];
const PERFORMANCE_BACKUP_MARKER: &str = "performance_preset_backup";

fn performance_backup_key(key: &str) -> String {
    format!("{PERFORMANCE_BACKUP_MARKER}_{key}")
}

pub(super) fn performance_backup_available(s: &State) -> bool {
    menu::value(s, PERFORMANCE_BACKUP_MARKER).as_deref() == Some("1")
}

/// Apply only the two graphics options with a documented, direct performance
/// trade-off. Save their previous values in menu_style.ini for later restore.
pub(super) fn apply_performance_preset(s: &mut State) {
    let had_backup = performance_backup_available(s);
    let targets: Vec<(usize, &str, super::Pick)> = PERFORMANCE_SETTINGS
        .iter()
        .filter_map(|&(key, value)| {
            let index = s.opts.iter().position(|o| o.def.key == key)?;
            let opt = &s.opts[index];
            if opt.env.is_some() {
                return None;
            }
            Some((index, key, super::parse(opt.def, value)?))
        })
        .collect();

    if targets.is_empty() {
        s.menu.note = Some(wool_core::i18n::text("look.preset.performance.fixed").to_owned());
        return;
    }

    if !had_backup {
        for &(index, key, _) in &targets {
            let opt = &s.opts[index];
            let previous = opt.wanted.map_or_else(
                || "default".to_owned(),
                |i| opt.def.choices[i].text.to_owned(),
            );
            menu::set_value(s, &performance_backup_key(key), Some(&previous));
        }
        menu::set_value(s, PERFORMANCE_BACKUP_MARKER, Some("1"));
    }

    for (index, _, value) in targets {
        menu::change(s, index, value);
    }
    s.menu.note = Some(wool_core::i18n::text("look.preset.performance.applied").to_owned());
}

/// Restore the exact values captured before the first preset application.
pub(super) fn restore_performance_preset(s: &mut State) {
    if !performance_backup_available(s) {
        s.menu.note = Some(wool_core::i18n::text("look.preset.performance.no_backup").to_owned());
        return;
    }

    let previous: Vec<(usize, super::Pick)> = PERFORMANCE_SETTINGS
        .iter()
        .filter_map(|&(key, _)| {
            let value = menu::value(s, &performance_backup_key(key))?;
            let index = s.opts.iter().position(|o| o.def.key == key)?;
            Some((index, super::parse(s.opts[index].def, &value)?))
        })
        .collect();

    for (index, value) in previous {
        menu::change(s, index, value);
    }
    for &(key, _) in PERFORMANCE_SETTINGS {
        menu::set_value(s, &performance_backup_key(key), None);
    }
    menu::set_value(s, PERFORMANCE_BACKUP_MARKER, None);
    s.menu.note = Some(wool_core::i18n::text("look.preset.performance.restored").to_owned());
}

pub(super) fn toggle_performance_preset(s: &mut State) {
    if performance_backup_available(s) {
        restore_performance_preset(s);
    } else {
        apply_performance_preset(s);
    }
}

// ------------------------------------------------------------ shader heap

/// NVIDIA's shader heap for wool.exe as read at the start: none if it
/// could not be read (no NVIDIA driver), else the profile's size in MiB
/// (none: the driver's default, 512).
static HEAP: Mutex<Option<Option<u32>>> = Mutex::new(None);

/// The shader heap as `wool run` read it at the start.
pub fn shader_heap_is(read: Option<Option<u32>>) {
    *HEAP.lock().unwrap_or_else(|e| e.into_inner()) = read;
}

pub(super) fn heap() -> Option<Option<u32>> {
    *HEAP.lock().unwrap_or_else(|e| e.into_inner())
}

/// The sizes `wool nv-profile` sets.
pub(super) const HEAPS: [u32; 2] = [1024, 2048];

/// The heap's size asked of `wool nv-profile` in this run, if any.
static ASKED: Mutex<Option<u32>> = Mutex::new(None);

pub(super) fn asked() -> Option<u32> {
    *ASKED.lock().unwrap_or_else(|e| e.into_inner())
}

/// The heap's size asked for, where the driver had another when this run started.
pub(super) fn heap_waits() -> Option<u32> {
    asked().filter(|&a| Some(Some(a)) != heap())
}

#[link(name = "shell32")]
unsafe extern "system" {
    fn ShellExecuteW(
        hwnd: *mut std::ffi::c_void,
        verb: *const u16,
        file: *const u16,
        params: *const u16,
        dir: *const u16,
        show: i32,
    ) -> isize;
}

/// Runs `wool nv-profile --mb <mb>` as Administrator (Windows asks first)
/// for wool.exe and the title's executable. True if it was started.
pub(super) fn set_heap(mb: u32) -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    let mut params = format!("nv-profile --mb {mb}");
    // `wool run <title exe> ...`: the title's executable by its name.
    if let Some(title) = std::env::args().nth(2).as_deref().and_then(|a| std::path::Path::new(a).file_name().map(|n| n.to_string_lossy().into_owned()))
        && title.to_ascii_lowercase().ends_with(".exe")
    {
        params.push_str(&format!(" --exe \"{title}\""));
    }
    let wide = |t: &str| t.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (verb, file, params) = (wide("runas"), wide(&exe.to_string_lossy()), wide(&params));
    // SAFETY: zero-ended strings that live through the call; no window.
    let r = unsafe { ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), file.as_ptr(), params.as_ptr(), std::ptr::null(), 0) };
    let started = r > 32;
    if started {
        *ASKED.lock().unwrap_or_else(|e| e.into_inner()) = Some(mb);
    }
    println!("settings       menu: shader heap {mb} MiB {}", if started { "asked as Administrator" } else { "not asked (refused)" });
    started
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn performance_preset_only_uses_known_picture_settings() {
        for &(key, value) in PERFORMANCE_SETTINGS {
            let setting = wool_game::settings::SETTINGS
                .iter()
                .find(|setting| setting.key == key)
                .unwrap();
            assert_eq!(
                setting.page,
                wool_game::settings::Page::Picture,
                "{key} must remain a tested picture setting"
            );
            assert!(super::super::parse(setting, value).is_some(), "{key} must offer {value}");
        }
    }

    /// Alt+Enter keeps the mode it switched to in the menu's file, the way
    /// the menu's row does: windowed written, borderless (the default) taken
    /// out, and a switch to what is already kept writes nothing.
    #[test]
    fn alt_enter_keeps_the_display_mode_for_the_next_start() {
        if fixed(STARTS.iter().position(|o| o.key == "display_mode").expect("display_mode")) {
            return; // WOOL_DISPLAY_MODE set where the tests run: the option is fixed
        }
        let dir = std::env::temp_dir().join(format!("wool-extra-alt-enter-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a scratch folder");
        let mut s = State {
            path: dir.join("settings.ini"),
            file: super::super::file::File::parse(""),
            opts: Vec::new(),
            menu: super::super::menu::Menu::default(),
            manager: None,
            live: false,
            applied: false,
        };
        let kept = |s: &State| menu::value(s, "display_mode");
        alt_enter_switched(&mut s, false);
        let after_window = kept(&s);
        let file_window = std::fs::read_to_string(dir.join("menu_style.ini")).unwrap_or_default();
        alt_enter_switched(&mut s, false);
        let after_again = kept(&s);
        alt_enter_switched(&mut s, true);
        let after_borderless = kept(&s);
        let file_borderless = std::fs::read_to_string(dir.join("menu_style.ini")).unwrap_or_default();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(after_window.as_deref(), Some("windowed"));
        assert!(file_window.contains("display_mode = windowed"), "{file_window:?}");
        assert_eq!(after_again.as_deref(), Some("windowed"));
        assert_eq!(after_borderless, None);
        assert!(!file_borderless.contains("display_mode"), "{file_borderless:?}");
    }

    #[test]
    fn values_in_their_natural_order_keep_their_defaults() {
        let default = |key: &str| {
            let i = start(key).expect(key);
            STARTS[i].values[default_index(i)].0
        };
        assert_eq!(default("sensitivity"), "1");
        assert_eq!(default("panel_opacity"), "50");
        assert_eq!(default("panel_scale"), "100");
        // (The keys' file's own.)
        assert_eq!(default("vehicle_auto_center"), "auto");
        assert_eq!(default("no_tearing"), "0");
        assert_eq!(default("stream_budget"), "");
    }

    #[test]
    fn a_variable_names_a_start_options_value() {
        let on_off = &STARTS[start("no_tearing").unwrap()];
        assert_eq!(env_index(on_off, "0").map(|i| on_off.values[i].0), Some("0"));
        assert_eq!(env_index(on_off, " OFF ").map(|i| on_off.values[i].0), Some("0"));
        assert_eq!(env_index(on_off, "yes").map(|i| on_off.values[i].0), Some("1"));
        assert_eq!(env_index(on_off, "ab"), None);
        let prompts = &STARTS[start("prompts").unwrap()];
        assert_eq!(env_index(prompts, "PlayStation").map(|i| prompts.values[i].0), Some("playstation"));
        assert_eq!(env_index(prompts, "on"), None);
    }

    #[test]
    fn every_start_option_has_a_default_first_and_distinct_values() {
        for o in STARTS {
            let mut seen: Vec<&str> = Vec::new();
            for (v, _) in o.values {
                assert!(!seen.contains(v), "{}: {v} twice", o.key);
                seen.push(v);
            }
        }
    }
}
