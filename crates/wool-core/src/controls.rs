//! `controls.ini`: the keyboard's and mouse's keys and options, the one file
//! the player changes, by hand, in the `F1` menu or on the launcher's Keys
//! page. The engine keeps its own names for the same things (the lines of
//! `bindings.ini`, `wool-hle` `gameinput/mnk.rs`); [`engine_text`] says this
//! file in them.
//!
//! **Which file counts.** `controls.ini` is the file of every version up to
//! 0.1.4, of the papers and of the launcher, and an update never touches it;
//! `bindings.ini` only came with this engine. Two files that both count would
//! have to agree line by line, so only one does:
//!
//! - `controls.ini` alone, or both: `controls.ini`, all of it. `bindings.ini` is
//!   not read, so it can never be against it.
//! - `bindings.ini` alone: its keys are written into a new `controls.ini` once
//!   ([`from_engine`]), and that counts from then on.
//! - None: the defaults. The file is made at the first change.
//!
//! **Two kinds of the file.** Up to 0.1.4 a control without a line, and one
//! whose line says 0.1.4's default, had that default, and some keys were fixed
//! beside them (Enter, Backspace, the mouse's buttons). Such a file is known by
//! having no `version` line and is read as it was meant: what the player changed
//! stays theirs, what they left alone has the default here. The first change
//! writes it anew with `version = 2`, where a line says exactly what it says.
//! The player's comments and other lines stay, and 0.1.4 reads that file too:
//! what it has the other way round with no line is always written ([`spelled`]).
//!
//! **A key given to something else does only that.** Several controls have a
//! key here that they had not in 0.1.4 (the horn, headlights, quick throw,
//! switch shoulder, dive, the aircraft's), and several have a second one. Such a
//! default key goes away where the player gave it to another control.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Mouse wheel turns as keys (unassigned virtual keys).
pub const WHEEL_UP: u8 = 0x0E;
pub const WHEEL_DOWN: u8 = 0x0F;

/// Every key by its names, the one it is written with first.
const NAMES: &[(u8, &[&str])] = &[
    (0x01, &["Mouse1", "LMB", "LeftMouse"]),
    (0x02, &["Mouse2", "RMB", "RightMouse"]),
    (0x04, &["Mouse3", "MMB"]),
    (0x05, &["Mouse4", "XButton1"]),
    (0x06, &["Mouse5", "XButton2"]),
    (WHEEL_UP, &["WheelUp"]),
    (WHEEL_DOWN, &["WheelDown"]),
    (0x08, &["Backspace", "Back"]),
    (0x09, &["Tab"]),
    (0x0D, &["Enter", "Return"]),
    (0x10, &["Shift"]),
    (0xA0, &["LShift", "Left_Shift", "LeftShift"]),
    (0xA1, &["RShift", "Right_Shift", "RightShift"]),
    (0x11, &["Ctrl", "Control"]),
    (0xA2, &["LCtrl", "LControl", "Left_Ctrl", "LeftCtrl"]),
    (0xA3, &["RCtrl", "RControl", "Right_Ctrl", "RightCtrl"]),
    (0x12, &["Alt", "Menu"]),
    (0xA4, &["LAlt", "LMenu", "Left_Alt", "LeftAlt"]),
    (0xA5, &["RAlt", "RMenu", "Right_Alt", "RightAlt"]),
    (0x14, &["CapsLock", "Caps"]),
    (0x1B, &["Esc", "Escape"]),
    (0x20, &["Space", "Spacebar"]),
    (0x21, &["PageUp", "PgUp"]),
    (0x22, &["PageDown", "PgDn"]),
    (0x23, &["End"]),
    (0x24, &["Home"]),
    (0x25, &["Left", "Arrow_Left"]),
    (0x26, &["Up", "Arrow_Up"]),
    (0x27, &["Right", "Arrow_Right"]),
    (0x28, &["Down", "Arrow_Down"]),
    (0x2D, &["Insert", "Ins"]),
    (0x2E, &["Delete", "Del"]),
    (0x60, &["Num0", "Numpad0"]),
    (0x61, &["Num1", "Numpad1"]),
    (0x62, &["Num2", "Numpad2"]),
    (0x63, &["Num3", "Numpad3"]),
    (0x64, &["Num4", "Numpad4"]),
    (0x65, &["Num5", "Numpad5"]),
    (0x66, &["Num6", "Numpad6"]),
    (0x67, &["Num7", "Numpad7"]),
    (0x68, &["Num8", "Numpad8"]),
    (0x69, &["Num9", "Numpad9"]),
    (0x6A, &["NumMultiply", "NumpadMultiply", "Num*"]),
    (0x6B, &["NumAdd", "NumpadAdd", "NumPlus", "Num+"]),
    (0x6D, &["NumSubtract", "NumpadSubtract", "NumMinus", "Num-"]),
    (0x6E, &["NumDecimal", "NumpadDecimal", "Num."]),
    (0x6F, &["NumDivide", "NumpadDivide", "Num/"]),
    (0x70, &["F1"]),
    (0x71, &["F2"]),
    (0x72, &["F3"]),
    (0x73, &["F4"]),
    (0x74, &["F5"]),
    (0x75, &["F6"]),
    (0x76, &["F7"]),
    (0x77, &["F8"]),
    (0x78, &["F9"]),
    (0x79, &["F10"]),
    (0x7A, &["F11"]),
    (0x7B, &["F12"]),
    (0xBA, &["Semicolon"]),
    (0xBB, &["Equals", "Plus", "="]),
    (0xBC, &["Comma"]),
    (0xBD, &["Minus", "-"]),
    (0xBE, &["Period", "Dot", "."]),
    (0xBF, &["Slash", "/"]),
    (0xC0, &["Grave", "Tilde", "`"]),
    (0xDB, &["LBracket", "["]),
    (0xDC, &["Backslash", "\\"]),
    (0xDD, &["RBracket", "]"]),
    (0xDE, &["Quote", "Apostrophe", "'"]),
];

/// The virtual key a name stands for, in any case.
pub fn key(name: &str) -> Option<u8> {
    let name = name.trim();
    if let &[one] = name.as_bytes()
        && one.is_ascii_alphanumeric()
    {
        return Some(one.to_ascii_uppercase());
    }
    if let Some(hex) = name.strip_prefix("0x").or_else(|| name.strip_prefix("0X")) {
        return u8::from_str_radix(hex, 16).ok().filter(|v| (1..0xFF).contains(v));
    }
    NAMES.iter().find(|(_, names)| names.iter().any(|n| n.eq_ignore_ascii_case(name))).map(|(vk, _)| *vk)
}

/// The name a key is written with.
pub fn key_name(vk: u8) -> String {
    if vk.is_ascii_uppercase() || vk.is_ascii_digit() {
        return (vk as char).to_string();
    }
    NAMES.iter().find(|(k, _)| *k == vk).map_or_else(|| format!("0x{vk:02X}"), |(_, names)| names[0].to_owned())
}

/// Both sides of Shift, Ctrl and Alt; any other key is itself.
fn sides(vk: u8) -> [u8; 2] {
    match vk {
        0x10 => [0xA0, 0xA1],
        0x11 => [0xA2, 0xA3],
        0x12 => [0xA4, 0xA5],
        _ => [vk, vk],
    }
}

/// Whether two names stand for one key: Shift is either side's.
fn same_key(a: u8, b: u8) -> bool {
    sides(a).iter().any(|k| sides(b).contains(k))
}

fn is_mouse(vk: u8) -> bool {
    matches!(vk, 1 | 2 | 4 | 5 | 6)
}

/// A control: something a key does.
#[derive(Clone, Copy, Debug)]
pub struct Control {
    /// Its line in the file.
    pub key: &'static str,
    /// Other names of that line (0.1.4 read these as well, and first).
    aliases: &'static [&'static str],
    /// The engine's line it is part of.
    pub line: &'static str,
    /// Its keys with nothing chosen, joined by `, `, or `none`.
    pub default: &'static str,
    /// Its keys in 0.1.4 with nothing chosen; none for one it did not have.
    was: Option<&'static str>,
    /// It has a row in the menu and on the launcher's page.
    pub row: bool,
}

impl Control {
    /// Its keys in 0.1.4 with nothing chosen; none for one it did not have.
    pub fn was(&self) -> Option<&'static str> {
        self.was
    }
}

const fn row(key: &'static str, aliases: &'static [&'static str], line: &'static str, default: &'static str, was: &'static str) -> Control {
    Control { key, aliases, line, default, was: Some(was), row: true }
}

/// One without a row: a further key of another control's, by its own line.
const fn quiet(key: &'static str, line: &'static str, default: &'static str, was: Option<&'static str>) -> Control {
    Control { key, aliases: &[], line, default, was, row: false }
}

/// A control 0.1.4 did not have.
const fn new_row(key: &'static str, line: &'static str, default: &'static str) -> Control {
    Control { key, aliases: &[], line, default, was: None, row: true }
}

/// Every control, in the order of the rows.
pub const CONTROLS: &[Control] = &[
    row("move_up", &["moveup"], "MoveUp", "W", "W"),
    row("move_down", &["movedown"], "MoveDown", "S", "S"),
    row("move_left", &["moveleft"], "MoveLeft", "A", "A"),
    row("move_right", &["moveright"], "MoveRight", "D", "D"),
    row("walk", &[], "Walk", "none", "none"),
    row("sprint", &["a"], "A", "Shift", "Shift"),
    quiet("confirm", "A", "Enter", Some("Enter")),
    row("jump", &["x"], "X", "Space, X", "Space"),
    quiet("melee", "X", "none", Some("none")),
    row("reload", &["b"], "B", "R", "R"),
    quiet("cancel", "B", "Backspace", Some("Backspace")),
    row("enter_vehicle", &["y"], "Y", "F", "F"),
    row("interact", &[], "DpadRight", "E", "E"),
    row("weapon_wheel", &["lb"], "LB", "Tab, Mouse4", "Tab"),
    row("cover", &["rb"], "RB", "Q, Mouse5", "Q"),
    row("crouch", &["ls"], "LS", "Ctrl", "Ctrl"),
    row("look_behind", &["rs"], "RS", "C, Mouse3", "C"),
    row("focus", &[], "Focus", "CapsLock", "CapsLock"),
    row("menu", &["start"], "Menu", "Esc", "Esc"),
    quiet("pause", "Menu", "P", Some("P")),
    quiet("map", "Menu", "M", Some("M")),
    row("view", &["back", "select"], "View", "V", "V"),
    row("dpad_up", &["dpadup"], "DpadUp", "Up", "Up"),
    row("dpad_down", &["dpaddown"], "DpadDown", "Down", "Down"),
    row("dpad_left", &["dpadleft"], "DpadLeft", "Left", "Left"),
    row("dpad_right", &["dpadright"], "DpadRight", "Right", "Right"),
    row("shoot_key", &["rt"], "RT", "Mouse1", "X"),
    row("aim_key", &["lt"], "LT", "Mouse2", "Z"),
    new_row("quick_throw", "QuickThrow", "G"),
    new_row("switch_shoulder", "SwitchShoulder", "X"),
    new_row("dive", "Dive", "Ctrl"),
    row("handbrake", &[], "Handbrake", "Space", "Space"),
    row("horn", &[], "Horn", "N", "none"),
    row("radio_wheel", &[], "Radio", "none", "none"),
    row("headlights", &[], "Headlights", "H", "none"),
    row("right_stick_mouse", &["rightstickmouse"], "RightStickMouse", "Alt", "Alt"),
    row("left_stick_drag", &[], "LeftStickDrag", "none", "none"),
    row("right_stick_drag", &[], "RightStickDrag", "none", "none"),
    row("flight_throttle_up", &["flightthrottleup"], "AircraftThrottleUp", "none", "none"),
    row("flight_throttle_down", &["flightthrottledown"], "AircraftThrottleDown", "none", "none"),
    row("flight_yaw_left", &["flightyawleft"], "AircraftYawLeft", "Q", "none"),
    row("flight_yaw_right", &["flightyawright"], "AircraftYawRight", "E", "none"),
    row("flight_pitch_down", &["flightpitchdown"], "AircraftPitchForward", "Shift", "none"),
    row("flight_pitch_up", &["flightpitchup"], "AircraftPitchBack", "Ctrl", "none"),
    row("flight_roll_left", &["flightrollleft"], "AircraftRollLeft", "none", "none"),
    row("flight_roll_right", &["flightrollright"], "AircraftRollRight", "none", "none"),
    row("flight_fire", &["flightfire"], "AircraftFire", "none", "none"),
    row("flight_gear", &["flightgear"], "AircraftGear", "G", "none"),
    quiet("vehicle_aim", "VehicleAim", "Mouse2", None),
    quiet("sprint_key", "Sprint", "none", None),
    quiet("look_up", "LookUp", "I", None),
    quiet("look_down", "LookDown", "K", None),
    quiet("look_left", "LookLeft", "J", None),
    quiet("look_right", "LookRight", "L", None),
];

/// Keys 0.1.4 had for the D-pad beside every layout; gone where the player gave them to something.
const DIGITS: [(u8, &str); 4] = [(b'1', "DpadUp"), (b'2', "DpadDown"), (b'3', "DpadLeft"), (b'4', "DpadRight")];

/// The controls whose buttons the title's own on-foot layouts move about.
const ON_FOOT: [&str; 14] = [
    "sprint", "confirm", "jump", "melee", "reload", "cancel", "enter_vehicle", "weapon_wheel", "cover", "crouch", "look_behind", "focus",
    "shoot_key", "aim_key",
];

/// Keys that are the stock ones too: the wheel's where its mouse button went to something else, and
/// Focus as it had that button for a while.
const STOCK_TOO: [(&str, &str); 2] = [("weapon_wheel", "Tab"), ("focus", "CapsLock, Mouse4")];

pub fn control(key: &str) -> Option<&'static Control> {
    CONTROLS.iter().find(|c| c.key == key)
}

/// An option of the file: its line, other names of it, the engine's line, its default.
struct Opt {
    key: &'static str,
    aliases: &'static [&'static str],
    line: &'static str,
    default: &'static str,
    /// The value that was 0.1.4's default and is not the one here.
    untouched: Option<&'static str>,
}

const fn opt(key: &'static str, line: &'static str, default: &'static str) -> Opt {
    Opt { key, aliases: &[], line, default, untouched: None }
}

/// The engine's look turns this far (radians) for a count of the mouse at a sensitivity of 1.
pub const LOOK_STEP: f32 = 0.0015;

const OPTIONS: &[Opt] = &[
    opt("enabled", "Enabled", "1"),
    Opt { key: "sensitivity", aliases: &["mouse_sensitivity"], line: "AimSensitivity", default: "1", untouched: None },
    opt("ads_sensitivity", "AdsSensitivity", "1"),
    opt("invert_y", "InvertY", "0"),
    opt("wheel_invert", "WheelInvert", "0"),
    Opt { key: "vehicle_auto_center", aliases: &[], line: "VehicleAutoCenter", default: "auto", untouched: Some("1") },
    Opt { key: "keyboard_driving", aliases: &[], line: "KeyboardDriving", default: "1", untouched: Some("0") },
    opt("walk_scale", "WalkScale", "0.4"),
    opt("lmb_melee", "LmbMelee", "0"),
    opt("stick_drag_range", "StickDragRange", "400"),
    opt("flight_mouse", "FlightMouse", "0"),
    opt("stick_sensitivity", "Sensitivity", "0.135"),
    opt("native_aim", "NativeAim", "1"),
    opt("menu_mouse", "MenuMouse", "1"),
    opt("prompts", "Prompts", "auto"),
    opt("sprint_mode", "SprintMode", "tap"),
    opt("native_actions", "NativeActions", "1"),
    opt("wheel_weapon_switch", "WheelWeaponSwitch", "1"),
];

/// The options 0.1.4 has the other way round with no line. They are written out always, so that
/// going back to it changes neither the wheel nor the camera.
fn always_said(o: &Opt) -> bool {
    o.untouched.is_some()
}

/// The options with a place on the launcher's Keys page.
const SHOWN_OPTIONS: [&str; 8] = [
    "sensitivity", "ads_sensitivity", "walk_scale", "invert_y", "wheel_invert", "vehicle_auto_center", "keyboard_driving", "lmb_melee",
];

/// Whether the engine's on-foot buttons follow the layout the title has chosen.
const LAYOUT: &str = "auto_pad_layout";
const PROFILE: &str = "profile";
const VERSION: &str = "version";
const NOW: u32 = 2;

fn flag(text: &str) -> Option<bool> {
    match text.trim().to_ascii_lowercase().as_str() {
        "1" | "on" | "true" | "yes" => Some(true),
        "0" | "off" | "false" | "no" => Some(false),
        _ => None,
    }
}

/// An option's text as the engine takes it; none where it does not read.
fn option_value(o: &Opt, text: &str) -> Option<String> {
    let number = |least: f32, most: f32| text.trim().parse::<f32>().ok().filter(|v| v.is_finite()).map(|v| v.clamp(least, most));
    match o.key {
        "sensitivity" => number(0.01, 100.0).map(|v| v.to_string()),
        "ads_sensitivity" => number(0.1, 2.0).map(|v| v.to_string()),
        "walk_scale" => number(0.1, 0.95).map(|v| v.to_string()),
        "stick_drag_range" => number(50.0, 5000.0).map(|v| v.to_string()),
        "stick_sensitivity" => number(0.02, 0.5).map(|v| v.to_string()),
        "vehicle_auto_center" => match text.trim().to_ascii_lowercase().as_str() {
            "auto" => Some("auto".to_owned()),
            other => flag(other).map(|on| if on { "1" } else { "0" }.to_owned()),
        },
        "prompts" => ["auto", "keys", "xbox", "playstation"].iter().find(|w| w.eq_ignore_ascii_case(text.trim())).map(|w| (*w).to_owned()),
        "sprint_mode" => ["tap", "holda", "click", "hold"].iter().find(|w| w.eq_ignore_ascii_case(text.trim())).map(|w| (*w).to_owned()),
        _ => flag(text).map(|on| if on { "1" } else { "0" }.to_owned()),
    }
}

/// A file's bytes as text: UTF-16 by its byte order mark, else UTF-8, whatever is not replaced.
pub fn decode(bytes: &[u8]) -> String {
    let utf16 = |rest: &[u8], word: fn([u8; 2]) -> u16| {
        let words = rest.chunks_exact(2).map(|c| word([c[0], c[1]]));
        char::decode_utf16(words).map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER)).collect()
    };
    match bytes {
        [0xFF, 0xFE, rest @ ..] => utf16(rest, u16::from_le_bytes),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, u16::from_be_bytes),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

/// The key and value of a line, if it sets something.
fn setting(line: &str) -> Option<(&str, &str)> {
    let code = line.trim_start_matches('\u{feff}').split([';', '#']).next().unwrap_or("").trim();
    if code.starts_with('[') {
        return None;
    }
    let (key, value) = code.split_once('=')?;
    let (key, value) = (key.trim(), value.trim());
    (!key.is_empty() && !value.is_empty()).then_some((key, value))
}

/// The keys of a text in their order, each once; none where no name of it is a key.
fn keys_of(text: &str) -> Option<Vec<u8>> {
    let text = text.trim();
    if text.eq_ignore_ascii_case("none") || text.eq_ignore_ascii_case("unbound") {
        return Some(Vec::new());
    }
    let mut keys = Vec::new();
    for vk in text.split(',').filter_map(key) {
        if !keys.contains(&vk) {
            keys.push(vk);
        }
    }
    (!keys.is_empty()).then_some(keys)
}

/// Keys as the file has them.
fn text_of(keys: &[u8]) -> String {
    if keys.is_empty() { "none".to_owned() } else { keys.iter().map(|&k| key_name(k)).collect::<Vec<_>>().join(", ") }
}

fn list(text: &str) -> Vec<u8> {
    keys_of(text).unwrap_or_default()
}

/// A key text checked and written the way the file has it: every name of it a key, or `none`.
pub fn clean(text: &str) -> Option<String> {
    let all = text.split(',').all(|n| key(n).is_some());
    let none = matches!(text.trim().to_ascii_lowercase().as_str(), "none" | "unbound");
    (all || none).then(|| text_of(&list(text)))
}

/// The fixed layouts. Changing a single key makes it the player's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    Modern,
    Classic,
    Custom,
}

impl Profile {
    pub const fn word(self) -> &'static str {
        match self {
            Profile::Modern => "modern",
            Profile::Classic => "classic",
            Profile::Custom => "custom",
        }
    }

    pub fn parse(text: &str) -> Option<Profile> {
        match text.trim().to_ascii_lowercase().as_str() {
            "modern" | "default" => Some(Profile::Modern),
            "classic" => Some(Profile::Classic),
            "custom" => Some(Profile::Custom),
            _ => None,
        }
    }
}

/// The Classic PC layout as 0.1.4 had it, on the title's Default pad scheme (there A
/// jumps, L3 runs, B crouches, X is melee and Y interacts).
const CLASSIC: &[(&str, &str)] = &[
    ("move_up", "W"),
    ("move_down", "S"),
    ("move_left", "A"),
    ("move_right", "D"),
    ("walk", "G"),
    ("sprint", "Space"),
    ("jump", "Mouse3, B"),
    ("crouch", "Shift"),
    ("reload", "Ctrl"),
    ("enter_vehicle", "F, E"),
    ("interact", "none"),
    ("weapon_wheel", "Tab"),
    ("cover", "Q"),
    ("look_behind", "C"),
    ("focus", "CapsLock"),
    ("confirm", "Enter"),
    ("cancel", "Backspace"),
    ("view", "V, M"),
    ("menu", "Esc"),
    ("pause", "P"),
    ("map", "none"),
    ("dpad_up", "Up, T"),
    ("dpad_down", "Down"),
    ("dpad_left", "Left"),
    ("dpad_right", "Right"),
    ("aim_key", "Z"),
    ("shoot_key", "X"),
    ("handbrake", "Space"),
    ("right_stick_mouse", "Alt"),
    ("horn", "G"),
    ("radio_wheel", "Q"),
    ("headlights", "H"),
    ("left_stick_drag", "Mouse4"),
    ("right_stick_drag", "Mouse5"),
    ("flight_throttle_up", "NumAdd"),
    ("flight_throttle_down", "NumSubtract"),
    ("flight_yaw_left", "Q, Num7"),
    ("flight_yaw_right", "E, Num9"),
    ("flight_pitch_down", "W, Num8"),
    ("flight_pitch_up", "S, Num5"),
    ("flight_roll_left", "A, Num4"),
    ("flight_roll_right", "D, Num6"),
    ("flight_fire", "Space, Num0"),
    ("flight_gear", "G"),
];

/// Its keys from this one on came after files with `profile = classic` were written.
const CLASSIC_ADDED: &str = "left_stick_drag";

/// The file's lines, by their keys in small letters; of one written twice the last counts.
struct File {
    lines: BTreeMap<String, String>,
    /// A line says what it says ([`NOW`]), not what it meant to 0.1.4.
    exact: bool,
}

impl File {
    fn read(text: &str) -> File {
        let lines: BTreeMap<String, String> = text.lines().filter_map(setting).map(|(k, v)| (k.to_ascii_lowercase(), v.to_owned())).collect();
        let exact = lines.is_empty() || lines.get(VERSION).and_then(|v| v.parse::<u32>().ok()).is_some_and(|v| v >= NOW);
        let mut file = File { lines, exact };
        if !exact && file.named() == Some(Profile::Classic) {
            // A file of the layout from before it gained keys: it has them.
            let added = CLASSIC.iter().skip_while(|(k, _)| *k != CLASSIC_ADDED);
            for (k, v) in added.filter(|(k, _)| file.of(control(k).expect("a control")).is_none()).collect::<Vec<_>>() {
                file.lines.insert((*k).to_owned(), (*v).to_owned());
            }
        }
        file
    }

    /// The classic layout as a file of 0.1.4.
    fn classic() -> File {
        File { lines: CLASSIC.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect(), exact: false }
    }

    fn named(&self) -> Option<Profile> {
        self.lines.get(PROFILE).and_then(|v| Profile::parse(v))
    }

    /// The keys the file's line for `c` names, if it has one that reads.
    fn of(&self, c: &Control) -> Option<Vec<u8>> {
        c.aliases.iter().chain([&c.key]).find_map(|name| self.lines.get(*name).and_then(|v| keys_of(v)))
    }

    /// The keys the player chose for `c`, if any.
    fn given(&self, c: &Control) -> Option<Vec<u8>> {
        self.of(c).filter(|keys| self.exact || c.was.is_none_or(|was| *keys != list(was)))
    }

    /// Every control's keys, in the order of [`CONTROLS`].
    fn keys(&self) -> Vec<Vec<u8>> {
        let given: Vec<Option<Vec<u8>>> = CONTROLS.iter().map(|c| self.given(c)).collect();
        // Whether the player gave `k` to a control other than `at` that has not got it anyway.
        let taken = |k: u8, at: usize| {
            given.iter().zip(CONTROLS).enumerate().any(|(i, (keys, c))| {
                i != at && keys.as_ref().is_some_and(|keys| keys.iter().any(|&g| same_key(g, k))) && !list(c.default).iter().any(|&d| same_key(d, k))
            })
        };
        let mut all: Vec<Vec<u8>> = CONTROLS
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let own = list(c.default);
                let Some(keys) = &given[i] else {
                    // One new here, or without a row, gives way; of the others only the second key does.
                    let whole = !c.row || c.was.is_none_or(|was| was == "none");
                    return own.into_iter().enumerate().filter(|&(n, k)| (n == 0 && !whole) || !taken(k, i)).map(|(_, k)| k).collect();
                };
                if self.exact || c.was.is_none() {
                    return keys.clone();
                }
                if mouse_first(c) {
                    // Its key was beside the mouse's button there, but for another button in its place.
                    let button = if keys.iter().any(|&k| is_mouse(k)) { Vec::new() } else { own };
                    return button.into_iter().chain(keys.iter().copied()).collect();
                }
                let more = own.into_iter().skip(1).filter(|&k| !taken(k, i) && !keys.contains(&k));
                keys.iter().copied().chain(more).collect()
            })
            .collect();
        // Aiming at the wheel has no row: with no line of its own it goes by the button that aims
        // on foot, or by its key where the mouse's button went to something else.
        let at = |key: &str| CONTROLS.iter().position(|c| c.key == key).expect("a control");
        let (aim, wheel) = (at("aim_key"), at("vehicle_aim"));
        if given[wheel].is_none() {
            let button = all[aim].iter().copied().find(|&k| is_mouse(k));
            if let Some(k) = button.or_else(|| all[aim].first().copied().filter(|_| all[wheel].is_empty())) {
                all[wheel] = vec![k];
            }
        }
        all
    }

    fn profile(&self) -> Profile {
        let keys = self.keys();
        if keys.iter().zip(CONTROLS).all(|(k, c)| *k == list(c.default)) {
            Profile::Modern
        } else if keys == File::classic().keys() {
            Profile::Classic
        } else {
            Profile::Custom
        }
    }

    /// Whether the on-foot buttons follow the title's layout: as the file says, else where the
    /// player has the keys they are made for. Other keys mean the buttons they are for, as in 0.1.4.
    fn follows_layout(&self, keys: &[Vec<u8>]) -> bool {
        self.lines.get(LAYOUT).or_else(|| self.lines.get("autopadlayout")).and_then(|v| flag(v)).unwrap_or_else(|| {
            let stock = |k: &Vec<u8>, c: &Control| *k == list(c.default) || STOCK_TOO.iter().any(|(key, keys)| *key == c.key && *k == list(keys));
            keys.iter().zip(CONTROLS).filter(|(_, c)| ON_FOOT.contains(&c.key)).all(|(k, c)| stock(k, c))
        })
    }

    fn option(&self, o: &Opt) -> String {
        [&o.key]
            .into_iter()
            .chain(o.aliases)
            .find_map(|name| self.lines.get(*name))
            .and_then(|v| option_value(o, v))
            .filter(|v| self.exact || o.untouched != Some(v.as_str()))
            .unwrap_or_else(|| o.default.to_owned())
    }
}

/// Shoot and aim: the mouse's button first, a key beside it.
fn mouse_first(c: &Control) -> bool {
    matches!(c.key, "shoot_key" | "aim_key")
}

/// The file in the engine's names: every line it reads, with the file's values and the defaults.
pub fn engine_text(text: &str) -> String {
    let file = File::read(text);
    let keys = file.keys();
    let mut out = String::new();
    for o in OPTIONS {
        let value = file.option(o);
        let value = match o.key {
            "sensitivity" => (value.parse::<f32>().unwrap_or(1.0) * LOOK_STEP).to_string(),
            _ => value,
        };
        out.push_str(&format!("{} = {value}\n", o.line));
    }
    out.push_str(&format!("AutoPadLayout = {}\n", u8::from(file.follows_layout(&keys))));
    let mut done: Vec<&str> = Vec::new();
    for c in CONTROLS {
        if done.contains(&c.line) {
            continue;
        }
        done.push(c.line);
        let mut all: Vec<u8> = Vec::new();
        for k in keys.iter().zip(CONTROLS).filter(|(_, o)| o.line == c.line).flat_map(|(k, _)| k) {
            if !all.contains(k) {
                all.push(*k);
            }
        }
        all.extend(DIGITS.iter().filter(|(k, line)| *line == c.line && !keys.iter().flatten().any(|o| o == k)).map(|(k, _)| *k));
        out.push_str(&format!("{} = {}\n", c.line, text_of(&all)));
    }
    out
}

/// A control's keys as the file stands, joined by `, `, or `none`.
pub fn keys_text(text: &str, key: &str) -> Option<String> {
    let i = CONTROLS.iter().position(|c| c.key == key)?;
    Some(text_of(&File::read(text).keys()[i]))
}

/// An option's value as the file stands.
pub fn option_text(text: &str, key: &str) -> Option<String> {
    let o = OPTIONS.iter().find(|o| o.key == key)?;
    Some(File::read(text).option(o))
}

/// An option's default.
pub fn option_default(key: &str) -> Option<&'static str> {
    OPTIONS.iter().find(|o| o.key == key).map(|o| o.default)
}

/// The option the engine's `line` is, and `value` of it in the file's terms.
pub fn option_of_engine(line: &str, value: &str) -> Option<(&'static str, String)> {
    if line.eq_ignore_ascii_case("AutoPadLayout") {
        return Some((LAYOUT, value.to_owned()));
    }
    let o = OPTIONS.iter().find(|o| o.line.eq_ignore_ascii_case(line))?;
    let value = match o.key {
        "sensitivity" => (value.trim().parse::<f32>().ok()? / LOOK_STEP).to_string(),
        _ => value.to_owned(),
    };
    Some((o.key, value))
}

/// The options and keys of the launcher's page, with their values: the options first.
pub fn rows(text: &str) -> Vec<(&'static str, String)> {
    let file = File::read(text);
    let options = SHOWN_OPTIONS.iter().filter_map(|k| OPTIONS.iter().find(|o| o.key == *k)).map(|o| (o.key, file.option(o)));
    let keys = file.keys().into_iter().zip(CONTROLS).filter(|(_, c)| c.row).map(|(k, c)| (c.key, text_of(&k)));
    options.chain(keys).collect()
}

/// Whether the on-foot buttons follow the title's layout with this file.
pub fn follows_layout(text: &str) -> bool {
    let file = File::read(text);
    file.follows_layout(&file.keys())
}

/// The layout the file has.
pub fn profile(text: &str) -> Profile {
    File::read(text).profile()
}

const HEADER: &str = "; Keyboard and mouse (also in F1 > Controls and on the launcher's Keys page)";

fn line_end(text: &str) -> &'static str {
    if text.contains("\r\n") || text.is_empty() { "\r\n" } else { "\n" }
}

/// `text` with `key`'s line (or any of `aliases`) saying `value`, in its place or at the end;
/// taken out with none, the line kept as a comment where it is the player's own template.
fn put(text: &str, key: &str, aliases: &[&str], value: Option<&str>) -> String {
    let end = line_end(text);
    let mut out: Vec<String> = Vec::new();
    let mut left = value;
    for line in text.trim_start_matches('\u{feff}').lines() {
        let ours = setting(line).is_some_and(|(k, _)| k.eq_ignore_ascii_case(key) || aliases.iter().any(|a| k.eq_ignore_ascii_case(a)));
        if !ours {
            out.push(line.to_owned());
        } else if let Some(value) = left.take() {
            // A remark after the value stays.
            let remark = line.find([';', '#']).map_or("", |at| &line[at..]);
            out.push(format!("{key} = {value}{}{remark}", if remark.is_empty() { "" } else { "  " }));
        }
    }
    if let Some(value) = left {
        out.push(format!("{key} = {value}"));
    }
    let mut joined = out.join(end);
    if !joined.is_empty() {
        joined.push_str(end);
    }
    joined
}

/// The file as one whose lines say exactly what they say. A line of 0.1.4's default becomes a
/// comment: the control has the default here.
fn exact(text: &str) -> String {
    let file = File::read(text);
    if file.exact {
        return if file.lines.contains_key(VERSION) {
            text.to_owned()
        } else {
            let text = if text.trim().is_empty() { format!("{HEADER}\r\n") } else { text.to_owned() };
            put(&text, VERSION, &[], Some("2"))
        };
    }
    let (keys, layout) = (file.keys(), file.follows_layout(&file.keys()));
    let end = line_end(text);
    let mut out: Vec<String> = Vec::new();
    let mut said: Vec<&str> = Vec::new();
    for line in text.trim_start_matches('\u{feff}').lines() {
        let Some((name, _)) = setting(line) else {
            out.push(line.to_owned());
            continue;
        };
        let is = |key: &str, aliases: &[&str]| name.eq_ignore_ascii_case(key) || aliases.iter().any(|a| name.eq_ignore_ascii_case(a));
        let remark = line.find([';', '#']).map_or_else(String::new, |at| format!("  {}", &line[at..]));
        let (key, value) = if let Some(i) = CONTROLS.iter().position(|c| is(c.key, c.aliases)) {
            let c = &CONTROLS[i];
            // What the player left alone goes by the defaults, whatever is given to something else later.
            (c.key, file.given(c).map(|_| text_of(&keys[i])))
        } else if let Some(o) = OPTIONS.iter().find(|o| is(o.key, o.aliases)) {
            let value = file.option(o);
            (o.key, (value != o.default || always_said(o)).then_some(value))
        } else {
            out.push(line.to_owned());
            continue;
        };
        match value {
            _ if said.contains(&key) => {}
            Some(value) => out.push(format!("{key} = {value}{remark}")),
            None => out.push(format!("; {}", line.trim())),
        }
        said.push(key);
    }
    let mut text = out.join(end);
    text.push_str(end);
    // What the file implied without a line of its own (the classic layout's later keys).
    for (i, c) in CONTROLS.iter().enumerate() {
        if !said.contains(&c.key) && file.given(c).is_some() {
            text = put(&text, c.key, c.aliases, Some(&text_of(&keys[i])));
        }
    }
    text = put(&text, VERSION, &[], Some("2"));
    let now = File::read(&text);
    if now.follows_layout(&now.keys()) != layout {
        text = put(&text, LAYOUT, &["AutoPadLayout"], Some(if layout { "1" } else { "0" }));
    }
    text
}

/// The file with a line for each option of [`always_said`].
fn spelled(mut text: String) -> String {
    for o in OPTIONS.iter().filter(|o| always_said(o)) {
        let file = File::read(&text);
        if !file.lines.contains_key(o.key) {
            text = put(&text, o.key, o.aliases, Some(&file.option(o)));
        }
    }
    text
}

/// Something to change: a control's keys or an option's value, or its default.
pub type Change<'a> = (&'a str, Option<&'a str>);

/// The file after `changes`; an error names what is not known or does not read.
pub fn change(text: &str, changes: &[Change]) -> Result<String, String> {
    let mut text = exact(text);
    let before = File::read(&text);
    let mut layout = Some(before.follows_layout(&before.keys()));
    let mut keys_changed = false;
    for &(key, value) in changes {
        let bad = |v: &str| format!("{key} does not take {v}");
        if let Some(c) = control(key) {
            keys_changed = true;
            let value = value.map(|v| clean(v).ok_or_else(|| bad(v))).transpose()?;
            // The default is no line, but where that key went to something else and is asked for again.
            let bare = put(&text, c.key, c.aliases, None);
            let has = keys_text(&bare, key);
            text = match value {
                Some(v) if has.as_deref() != Some(v.as_str()) => put(&text, c.key, c.aliases, Some(&v)),
                _ => bare,
            };
        } else if key == LAYOUT {
            let value = value.map(|v| flag(v).ok_or_else(|| bad(v))).transpose()?;
            text = put(&text, LAYOUT, &["AutoPadLayout"], value.map(|on| if on { "1" } else { "0" }));
            layout = None;
        } else if let Some(o) = OPTIONS.iter().find(|o| o.key == key) {
            let value = value.map(|v| option_value(o, v).ok_or_else(|| bad(v))).transpose()?;
            text = put(&text, o.key, o.aliases, value.as_deref().filter(|v| *v != o.default || always_said(o)));
        } else {
            return Err(format!("unknown control: {key}"));
        }
    }
    if keys_changed {
        // One key changed moves no other: the buttons follow the title's layout, or not, as before.
        let now = File::read(&text);
        if let Some(was) = layout.filter(|&was| now.follows_layout(&now.keys()) != was && now.profile() != Profile::Modern) {
            text = put(&text, LAYOUT, &["AutoPadLayout"], Some(if was { "1" } else { "0" }));
        }
        text = put(&text, PROFILE, &[], Some(File::read(&text).profile().word()));
    }
    Ok(spelled(text))
}

/// The file with one of the fixed layouts: every key replaced, the options kept.
pub fn with_profile(text: &str, to: Profile) -> String {
    let mut text = exact(text);
    if to != Profile::Custom {
        text = put(&text, LAYOUT, &["AutoPadLayout"], None);
        for c in CONTROLS {
            text = put(&text, c.key, c.aliases, None);
        }
    }
    if to == Profile::Classic {
        // Twice: a default key can give way to one of the lines the first time wrote.
        for _ in 0..2 {
            let now = File::read(&text).keys();
            for ((keys, now), c) in File::classic().keys().iter().zip(&now).zip(CONTROLS) {
                if keys != now {
                    text = put(&text, c.key, c.aliases, Some(&text_of(keys)));
                }
            }
        }
    }
    spelled(put(&text, PROFILE, &[], Some(to.word())))
}

/// The file with every key and option at its default. Comments and lines of others stay.
pub fn reset(text: &str) -> String {
    let mut text = with_profile(text, Profile::Modern);
    for o in OPTIONS {
        text = put(&text, o.key, o.aliases, Some(o.default).filter(|_| always_said(o)));
    }
    text
}

/// The engine's own file in this one's terms: `lines` are what it says, in its names. A key two
/// controls share goes to the first of them.
pub fn from_engine(lines: &[(String, String)]) -> String {
    let mut text = exact("");
    let said = |line: &str| lines.iter().rev().find(|(k, _)| k.eq_ignore_ascii_case(line)).map(|(_, v)| v.as_str());
    for o in OPTIONS {
        if let Some((key, value)) = said(o.line).and_then(|v| option_of_engine(o.line, v)) {
            text = change(&text, &[(key, Some(&value))]).unwrap_or(text);
        }
    }
    for c in CONTROLS {
        let sharing: Vec<&Control> = CONTROLS.iter().filter(|o| o.line == c.line).collect();
        if sharing[0].key != c.key {
            continue;
        }
        let Some(keys) = said(c.line).map(|v| keys_of(v).unwrap_or_default()) else { continue };
        // (That engine had no keys of its own for a second pause.)
        let stock = sharing.iter().filter(|o| !matches!(o.key, "pause" | "map")).flat_map(|o| list(o.default));
        if stock.eq(keys.iter().copied()) {
            continue;
        }
        text = put(&text, c.key, c.aliases, Some(&text_of(&keys)));
        for other in &sharing[1..] {
            text = put(&text, other.key, other.aliases, Some("none"));
        }
    }
    if let Some(on) = said("AutoPadLayout").and_then(flag) {
        let now = File::read(&text);
        if now.follows_layout(&now.keys()) != on {
            text = put(&text, LAYOUT, &[], Some(if on { "1" } else { "0" }));
        }
    }
    spelled(put(&text, PROFILE, &[], Some(File::read(&text).profile().word())))
}

/// What of a shared file's control lines the player chose, in this engine's terms. `old`: 0.1.4
/// wrote it. Every line's control is in it, those left alone with their default.
/// And whether the buttons follow the title's layout with them.
pub fn shared_keys(lines: &[(String, String)], old: bool) -> (Vec<(&'static str, String)>, bool) {
    let file = File { lines: lines.iter().cloned().collect(), exact: !old };
    let keys = file.keys();
    let layout = file.follows_layout(&keys);
    (CONTROLS.iter().zip(keys).filter(|(c, _)| file.of(c).is_some()).map(|(c, k)| (c.key, text_of(&k))).collect(), layout)
}

/// The mouse's buttons of shoot or aim, the one it comes with where there is none, and its keys.
fn buttons_and_keys(now: Vec<u8>, own: Vec<u8>) -> (Vec<u8>, Vec<u8>) {
    let (buttons, keys): (Vec<u8>, Vec<u8>) = now.into_iter().partition(|&k| is_mouse(k));
    (if buttons.is_empty() { own } else { buttons }, keys)
}

/// The control's keys (`now`) with the player's new one in place of their own. The ones beside it
/// stay: the second keys, and of shoot and aim the key beside a new mouse button, or the button
/// beside a new key.
pub fn with_key(c: &Control, now: &str, new: u8) -> String {
    let (now, own) = (list(now), list(c.default));
    if mouse_first(c) {
        let (buttons, keys) = buttons_and_keys(now, own);
        return text_of(&if is_mouse(new) { [vec![new], keys].concat() } else { [buttons, vec![new]].concat() });
    }
    let kept = own.into_iter().skip(1).filter(|&k| k != new && now.contains(&k));
    text_of(&[new].into_iter().chain(kept).collect::<Vec<_>>())
}

/// The control's keys (`now`) with the player's own taken away: the second ones stay, and go too
/// when no other is left. Shoot and aim keep their mouse button.
pub fn without_key(c: &Control, now: &str) -> String {
    let (now, own) = (list(now), list(c.default));
    if mouse_first(c) {
        return text_of(&buttons_and_keys(now, own).0);
    }
    let left: Vec<u8> = now.iter().copied().filter(|k| own.iter().skip(1).any(|o| o == k)).collect();
    text_of(if left.len() < now.len() { &left } else { &[] })
}

/// Where the file is, or is made: the one named (`WOOL_CONTROLS_INI`), the play folder's, the
/// one beside the title's settings, the programs' folder's, the working folder's. Whether it is
/// there.
pub fn locate(named: Option<&Path>, root: Option<&Path>, bin: Option<&Path>, cwd: Option<&Path>) -> (PathBuf, bool) {
    let own = |dir: Option<&Path>| dir.map(|d| d.join("controls.ini"));
    let places = [
        named.map(Path::to_path_buf),
        own(root),
        own(root.map(|r| r.join("data").join("7952987A")).as_deref()),
        own(bin),
        own(cwd),
    ];
    if let Some(found) = places.iter().flatten().find(|p| p.is_file()) {
        return (found.clone(), true);
    }
    (places.into_iter().flatten().next().unwrap_or_else(|| PathBuf::from("controls.ini")), false)
}

/// Writes the file whole or not at all.
pub fn save(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    let new = path.with_extension("ini.new");
    std::fs::write(&new, text)?;
    std::fs::rename(&new, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The file 0.1.4 came with, copied into the play folder as it is: only its defaults.
    const SHIPPED: &str = "\u{feff}; Optional custom Mouse & Keyboard configuration\r\n; profile = modern\r\nsensitivity = 1.0\r\ninvert_y = 0\r\n\
        wheel_invert = 0\r\nvehicle_auto_center = 0\r\nkeyboard_driving = 0\r\nmove_up = W\r\nmove_down = S\r\nmove_left = A\r\nmove_right = D\r\n\
        sprint = SHIFT\r\nconfirm = ENTER\r\njump = SPACE\r\n; melee = Mouse4\r\nreload = R\r\ncancel = BACKSPACE\r\nenter_vehicle = F\r\n\
        interact = E\r\nweapon_wheel = TAB\r\ncover = Q\r\ncrouch = CTRL\r\nlook_behind = C\r\nfocus = CAPSLOCK\r\nview = V\r\nmenu = ESC\r\n\
        pause = P\r\nmap = M\r\naim_key = Z\r\nshoot_key = X\r\ndpad_up = UP\r\ndpad_down = DOWN\r\ndpad_left = LEFT\r\ndpad_right = RIGHT\r\n\
        ; walk = G\r\nenabled = 1\r\n";

    fn keys(text: &str, key: &str) -> String {
        keys_text(text, key).unwrap_or_else(|| panic!("no control {key}"))
    }

    /// A line of the engine's text.
    fn engine(text: &str, line: &str) -> String {
        let all = engine_text(text);
        let found = all.lines().find_map(|l| l.split_once(" = ").filter(|(k, _)| *k == line)).unwrap_or_else(|| panic!("no line {line}"));
        found.1.to_owned()
    }

    fn defaults(text: &str) -> bool {
        CONTROLS.iter().all(|c| keys(text, c.key) == c.default)
    }

    #[test]
    fn every_key_reads_back_by_every_name() {
        for vk in 1..=0xFEu8 {
            assert_eq!(key(&key_name(vk)), Some(vk), "{vk:#x}");
        }
        for (vk, names) in NAMES {
            for name in *names {
                assert_eq!(key(&name.to_ascii_lowercase()), Some(*vk), "{name}");
            }
        }
        assert_eq!((key("0x57"), key("w"), key("0xFF"), key("0"), key("F13"), key("")), (Some(b'W'), Some(b'W'), None, Some(b'0'), None, None));
        assert_eq!(clean("num+, NUMPADSUBTRACT, num/").as_deref(), Some("NumAdd, NumSubtract, NumDivide"));
        assert_eq!((clean("unbound").as_deref(), clean("Q, NotAKey"), clean("")), (Some("none"), None, None));
    }

    #[test]
    fn the_table_is_sound() {
        for (i, c) in CONTROLS.iter().enumerate() {
            assert!(CONTROLS[i + 1..].iter().all(|o| o.key != c.key && !o.aliases.contains(&c.key) && !c.aliases.contains(&o.key)), "{}", c.key);
            assert_eq!(clean(c.default).as_deref(), Some(c.default), "{}", c.key);
            assert!(c.was.is_none_or(|was| clean(was).as_deref() == Some(was)), "{}", c.key);
        }
        assert!(ON_FOOT.iter().all(|k| control(k).is_some()));
        for (k, v) in CLASSIC {
            assert!(control(k).is_some(), "{k}");
            assert_eq!(clean(v).as_deref(), Some(*v), "{k}");
        }
        for o in OPTIONS {
            assert_eq!(option_value(o, o.default).as_deref(), Some(o.default), "{}", o.key);
        }
        assert!(SHOWN_OPTIONS.iter().all(|k| OPTIONS.iter().any(|o| o.key == *k)));
    }

    #[test]
    fn no_file_and_the_shipped_one_have_the_defaults_here() {
        for text in ["", "; nothing\r\n", SHIPPED] {
            assert!(defaults(text), "{text}");
            assert_eq!(profile(text), Profile::Modern);
            assert_eq!(engine(text, "AutoPadLayout"), "1");
            assert_eq!(engine(text, "KeyboardDriving"), "1");
            assert_eq!(engine(text, "AimSensitivity"), "0.0015");
            assert_eq!(engine(text, "A"), "Shift, Enter");
            assert_eq!(engine(text, "DpadRight"), "E, Right, 4");
            assert_eq!(engine(text, "RT"), "Mouse1");
        }
        // The camera was off there, by that file, and stays so.
        assert_eq!((engine("", "VehicleAutoCenter"), engine(SHIPPED, "VehicleAutoCenter")), ("auto".to_owned(), "0".to_owned()));
        // What 0.1.4 had of itself and put into every file is not a choice.
        assert_eq!(engine("vehicle_auto_center = 1\n", "VehicleAutoCenter"), "auto");
        assert_eq!(engine("vehicle_auto_center = 1\nversion = 2\n", "VehicleAutoCenter"), "1");
        assert_eq!(engine("keyboard_driving = 0\nversion = 2\n", "KeyboardDriving"), "0");
    }

    /// A player of 0.1.4 keeps what they changed: keys, both sensitivities, the wheel, the axis.
    #[test]
    fn what_the_player_changed_in_0_1_4_stays() {
        let text = SHIPPED
            .replace("sensitivity = 1.0", "sensitivity = 2.5")
            .replace("invert_y = 0", "invert_y = 1")
            .replace("wheel_invert = 0", "wheel_invert = on")
            .replace("sprint = SHIFT", "sprint = L ; run")
            .replace("; walk = G", "walk = G, Num3\r\nwalk_scale = 0.25\r\nads_sensitivity = 0.5\r\nradio_wheel = U\r\nflight_roll_left = Num4");
        assert_eq!((keys(&text, "sprint"), engine(&text, "A")), ("L".to_owned(), "L, Enter".to_owned()));
        assert_eq!((engine(&text, "InvertY"), engine(&text, "WheelInvert")), ("1".to_owned(), "1".to_owned()));
        assert_eq!(engine(&text, "AimSensitivity").parse::<f32>().unwrap(), 2.5 * LOOK_STEP);
        assert_eq!((engine(&text, "AdsSensitivity"), engine(&text, "WalkScale")), ("0.5".to_owned(), "0.25".to_owned()));
        assert_eq!((engine(&text, "Walk"), engine(&text, "Radio"), engine(&text, "AircraftRollLeft")), ("G, Num3".into(), "U".into(), "Num4".into()));
        // Its buttons are the ones they were for, as there; the rest has the defaults here.
        assert_eq!((engine(&text, "AutoPadLayout"), profile(&text)), ("0".to_owned(), Profile::Custom));
        assert_eq!((keys(&text, "jump"), keys(&text, "horn")), ("Space, X".to_owned(), "N".to_owned()));
        // Keys that are no button on foot leave the layout followed.
        assert_eq!(engine("horn = G\nview = B\n", "AutoPadLayout"), "1");
        // The names of the other file were read there too, in any case, and UTF-16.
        assert_eq!((keys("DpadUp = T\nA = Z\n", "dpad_up"), keys("DpadUp = T\nA = Z\n", "sprint")), ("T".to_owned(), "Z".to_owned()));
        let utf16: Vec<u8> = [0xFF, 0xFE].into_iter().chain("sprint = Z".encode_utf16().flat_map(u16::to_le_bytes)).collect();
        assert_eq!(keys(&decode(&utf16), "sprint"), "Z");
    }

    /// The keys that were fixed there stay beside the player's; shoot and aim keep the mouse, but
    /// for a mouse button put in its place.
    #[test]
    fn the_second_keys_and_the_mouse_of_0_1_4_stay() {
        let text = "cover = Z\nlook_behind = none\nshoot_key = P\naim_key = none\ndpad_right = T\nreload = K\n";
        for (key, has) in [
            ("cover", "Z, Mouse5"), ("look_behind", "Mouse3"), ("shoot_key", "Mouse1, P"), ("aim_key", "Mouse2"), ("dpad_right", "T"),
            ("interact", "E"), ("cancel", "Backspace"), ("confirm", "Enter"),
        ] {
            assert_eq!(keys(text, key), has, "{key}");
        }
        assert_eq!(engine(text, "DpadRight"), "E, T, 4");
        assert_eq!((keys("shoot_key = Mouse4\n", "shoot_key"), keys("shoot_key = Mouse4\n", "weapon_wheel")), ("Mouse4".into(), "Tab".into()));
    }

    /// The side button opens the weapon wheel beside its key, as in 0.1.4, until the player gives it
    /// to something else; and Focus has it only where the player's file says so.
    #[test]
    fn the_side_button_opens_the_weapon_wheel() {
        for text in ["", SHIPPED, "version = 2\n", "version = 2\nview = B\n"] {
            assert_eq!((engine(text, "LB"), engine(text, "Focus")), ("Tab, Mouse4".to_owned(), "CapsLock".to_owned()), "{text}");
        }
        // A key of the player's own stands beside it in a file of 0.1.4, as it did there.
        assert_eq!((keys("weapon_wheel = Z\n", "weapon_wheel"), keys("weapon_wheel = Z\nversion = 2\n", "weapon_wheel")), ("Z, Mouse4".into(), "Z".into()));
        // Named for something else, by whichever row and in either kind of file, it does that alone.
        for given in ["horn", "melee", "walk", "left_stick_drag", "focus", "aim_key", "flight_fire"] {
            for text in [format!("{given} = Mouse4\n"), format!("{given} = Mouse4\nversion = 2\n")] {
                assert_eq!((keys(&text, given).as_str(), keys(&text, "weapon_wheel").as_str()), ("Mouse4", "Tab"), "{text}");
            }
        }
        // Focus with it, written by the version that had it so: it stays, whatever else is changed,
        // and the buttons go on following the title's layout.
        for line in ["focus = CapsLock, Mouse4", "focus = Z, Mouse4", "focus = Mouse4"] {
            let file = format!("version = 2\n{line}\nauto_pad_layout = 1\n");
            let has = line.split_once(" = ").unwrap().1;
            for text in [file.clone(), change(&file, &[("view", Some("B"))]).unwrap(), change(&file, &[("reload", Some("T")), ("reload", None)]).unwrap()] {
                assert_eq!((keys(&text, "focus").as_str(), keys(&text, "weapon_wheel").as_str()), (has, "Tab"), "{text}");
                assert_eq!(engine(&text, "AutoPadLayout"), "1");
            }
        }
        assert_eq!(engine("version = 2\nfocus = CapsLock, Mouse4\n", "AutoPadLayout"), "1", "by hand, with no word of the layout");
        assert_eq!(engine("version = 2\nweapon_wheel = Tab\n", "AutoPadLayout"), "1");
        // Taken away in the menu, the wheel keeps the button; its reset gives both back.
        let wheel = control("weapon_wheel").unwrap();
        assert_eq!((without_key(wheel, "Tab, Mouse4"), with_key(wheel, "Tab, Mouse4", key("Z").unwrap())), ("Mouse4".to_owned(), "Z, Mouse4".to_owned()));
        assert!(defaults(&change("version = 2\nfocus = CapsLock, Mouse4\n", &[("focus", None)]).unwrap()));
    }

    /// A key given to another control does that alone: the defaults that came with this engine,
    /// the second keys and those without a row give way.
    #[test]
    fn a_key_given_away_does_only_that() {
        for (given, gone) in [
            ("enter_vehicle = G", &["quick_throw", "flight_gear"][..]),
            ("cover = X", &["switch_shoulder"]),
            ("reload = Ctrl", &["dive", "flight_pitch_up"]),
            ("walk = N", &["horn"]),
            ("view = H", &["headlights"]),
            ("walk = RShift", &["flight_pitch_down"]),
            ("sprint = P", &["pause"]),
            ("cover = I", &["look_up"]),
            ("reload = Enter", &["confirm"]),
        ] {
            for text in [format!("{given}\n"), format!("{given}\nversion = 2\n")] {
                for c in CONTROLS.iter().filter(|c| !given.starts_with(&format!("{} ", c.key))) {
                    let has = keys(&text, c.key);
                    if gone.contains(&c.key) {
                        assert_eq!(has, "none", "{text}: {}", c.key);
                    } else if c.key == "jump" && given == "cover = X" {
                        assert_eq!(has, "Space");
                    } else {
                        assert_eq!(has, c.default, "{text}: {}", c.key);
                    }
                }
            }
        }
        // Shared from the start: no key goes away for it.
        for same in ["crouch = LCtrl", "flight_gear = G, Num5", "sprint = LShift"] {
            assert_eq!((keys(same, "dive"), keys(same, "quick_throw"), keys(same, "flight_pitch_down")), ("Ctrl".into(), "G".into(), "Shift".into()));
        }
        // The D-pad's digits too.
        assert_eq!((engine("walk = 2\n", "DpadDown"), engine("", "DpadDown")), ("Down".to_owned(), "Down, 2".to_owned()));
        // The player may still give it to both, by saying so.
        let both = change("enter_vehicle = G\nversion = 2\n", &[("quick_throw", Some("G"))]).unwrap();
        assert_eq!((keys(&both, "quick_throw"), keys(&both, "enter_vehicle")), ("G".to_owned(), "G".to_owned()));
    }

    /// The first change rewrites an old file: comments stay, each control has what it had, and
    /// 0.1.4 would read the player's keys in it as well.
    #[test]
    fn the_first_change_keeps_everything_else() {
        let old = SHIPPED.replace("cover = Q", "cover = Z  ; near the shift").replace("invert_y = 0", "invert_y = 1");
        let new = change(&old, &[("view", Some("b"))]).unwrap();
        for c in CONTROLS.iter().filter(|c| c.key != "view") {
            assert_eq!(keys(&new, c.key), keys(&old, c.key), "{}", c.key);
        }
        for o in OPTIONS {
            assert_eq!(option_text(&new, o.key), option_text(&old, o.key), "{}", o.key);
        }
        assert_eq!(engine(&new, "AutoPadLayout"), engine(&old, "AutoPadLayout"));
        assert_eq!(keys(&new, "view"), "B");
        for line in ["; Optional custom Mouse & Keyboard configuration\r\n", "cover = Z, Mouse5  ; near the shift\r\n", "; sprint = SHIFT\r\n", "view = B\r\n", "version = 2\r\n", "profile = custom\r\n", "; walk = G\r\n"] {
            assert!(new.contains(line), "{line} in {new}");
        }
        assert!(!new.contains("\nsprint"));
        // Once more changes nothing but what is asked.
        assert_eq!(change(&new, &[("view", Some("B"))]).unwrap(), new);
        let back = change(&new, &[("view", None), ("cover", None), ("invert_y", Some("0"))]).unwrap();
        assert!(defaults(&back) && !back.contains("\nview") && !back.contains("\ninvert_y"));
        assert_eq!(profile(&back), Profile::Modern);
        // One made from nothing.
        let made = change("", &[("walk", Some("Alt"))]).unwrap();
        assert_eq!(made, format!("{HEADER}\r\nversion = 2\r\nwalk = Alt\r\nprofile = custom\r\nvehicle_auto_center = auto\r\nkeyboard_driving = 1\r\n"));
        // (`Alt` was the mouse's right stick, a row of its own, which stays.)
        assert_eq!(keys(&made, "right_stick_mouse"), "Alt");
        for bad in [("no_such", Some("Q")), ("view", Some("NotAKey")), ("invert_y", Some("maybe")), ("sensitivity", Some("fast"))] {
            assert!(change("", &[bad]).is_err(), "{bad:?}");
        }
    }

    /// One key changed moves no other: the stock keys go on following the title's layout.
    #[test]
    fn one_changed_key_leaves_the_layout_as_it_was() {
        let text = change("", &[("cover", Some("T"))]).unwrap();
        assert_eq!(engine(&text, "AutoPadLayout"), "1");
        assert!(text.contains("auto_pad_layout = 1"));
        // A layout of the player's own from 0.1.4 stays literal, whatever else changes.
        let own = change("sprint = Z\n", &[("reload", Some("T")), ("horn", None)]).unwrap();
        assert_eq!(engine(&own, "AutoPadLayout"), "0");
        // All at the defaults again: as with no file.
        let back = change(&own, &[("sprint", None), ("reload", None)]).unwrap();
        assert_eq!(engine(&back, "AutoPadLayout"), "1");
        // Said in the file, it counts.
        assert_eq!(engine("auto_pad_layout = 0\n", "AutoPadLayout"), "0");
        assert_eq!(engine("sprint = Z\nAutoPadLayout = 1\n", "AutoPadLayout"), "1");
    }

    /// The classic layout: a file of 0.1.4 with it, one from before its later keys, and one made
    /// here are the same, and what it gives away is not on two things.
    #[test]
    fn the_classic_layout_is_0_1_4s() {
        let old: String = std::iter::once("profile = classic\n".to_owned()).chain(CLASSIC.iter().map(|(k, v)| format!("{k} = {}\n", v.to_uppercase()))).collect();
        let older: String = old.lines().take_while(|l| !l.starts_with(CLASSIC_ADDED)).map(|l| format!("{l}\n")).collect();
        let made = with_profile("sprint = K\nsensitivity = 3\n; mine\n", Profile::Classic);
        assert!(made.contains("; mine\n") && option_text(&made, "sensitivity").as_deref() == Some("3"));
        for text in [&old, &older, &made] {
            assert_eq!(profile(text), Profile::Classic, "{text}");
            for (key, has) in [
                ("sprint", "Space"), ("crouch", "Shift"), ("reload", "Ctrl"), ("enter_vehicle", "F, E"), ("interact", "none"), ("walk", "G"),
                ("horn", "G"), ("radio_wheel", "Q"), ("quick_throw", "none"), ("dive", "none"), ("focus", "CapsLock"), ("weapon_wheel", "Tab"), ("cover", "Q"),
                ("left_stick_drag", "Mouse4"), ("flight_pitch_down", "W, Num8"), ("flight_fire", "Space, Num0"), ("shoot_key", "Mouse1"),
            ] {
                assert_eq!(keys(text, key), has, "{key}");
            }
            assert_eq!(engine(text, "AutoPadLayout"), "0");
        }
        assert_eq!(profile(&change(&made, &[("walk", Some("T"))]).unwrap()), Profile::Custom);
        assert!(defaults(&with_profile(&made, Profile::Modern)));
        let reset = reset(&made);
        assert!(defaults(&reset) && reset.contains("; mine\n") && option_text(&reset, "sensitivity").as_deref() == Some("1"));
        assert_eq!(engine(&reset, "AutoPadLayout"), "1");
    }

    /// The other file alone: its keys, once, in this one.
    #[test]
    fn the_engines_own_file_is_taken_over() {
        let lines = |changes: &[(&str, &str)]| -> Vec<(String, String)> {
            let mut all: Vec<(String, String)> = engine_text("").lines().filter_map(|l| l.split_once(" = ")).map(|(k, v)| (k.to_owned(), v.to_owned())).collect();
            // As that engine writes its stock file.
            for (k, v) in [("Menu", "Esc"), ("DpadUp", "Up"), ("DpadDown", "Down"), ("DpadLeft", "Left"), ("DpadRight", "E, Right")].iter().chain(changes) {
                all.iter_mut().find(|l| l.0 == *k).unwrap_or_else(|| panic!("{k}")).1 = (*v).to_owned();
            }
            all
        };
        let stock = from_engine(&lines(&[]));
        assert!(defaults(&stock) && profile(&stock) == Profile::Modern, "{stock}");
        assert_eq!(engine_text(&stock), engine_text(""));
        let text = from_engine(&lines(&[("A", "L"), ("DpadRight", "T, Right"), ("QuickThrow", "B"), ("AimSensitivity", "0.003"), ("InvertY", "1"), ("KeyboardDriving", "0"), ("AutoPadLayout", "1"), ("SprintMode", "holda")]));
        assert_eq!((engine(&text, "A"), engine(&text, "DpadRight"), engine(&text, "QuickThrow")), ("L".into(), "T, Right, 4".into(), "B".into()));
        assert_eq!((engine(&text, "AimSensitivity"), engine(&text, "InvertY"), engine(&text, "KeyboardDriving")), ("0.003".into(), "1".into(), "0".into()));
        assert_eq!((engine(&text, "AutoPadLayout"), engine(&text, "SprintMode")), ("1".into(), "holda".into()));
    }

    /// The example the player copies shows the defaults: with every line of it taken in, nothing changes.
    #[test]
    fn the_example_shows_the_defaults() {
        let example = include_str!("../../../docs/controls.example.ini");
        assert_eq!(engine_text(example), engine_text(""));
        let line = |l: &str| l.strip_prefix("; ").filter(|l| l.split_once(" = ").is_some_and(|(k, _)| control(k).is_some() || OPTIONS.iter().any(|o| o.key == k))).map(str::to_owned);
        let taken: Vec<String> = example.lines().map(|l| line(l).unwrap_or_else(|| l.to_owned())).collect();
        assert_eq!(engine_text(&taken.join("\n")), engine_text(""));
        for c in CONTROLS.iter().filter(|c| c.row) {
            assert!(taken.iter().any(|l| *l == format!("{} = {}", c.key, c.default)), "{}", c.key);
        }
    }

    #[test]
    fn a_new_key_keeps_the_ones_beside_it() {
        let new = |key: &str, now: &str, to: &str| with_key(control(key).unwrap(), now, super::key(to).unwrap());
        assert_eq!(new("cover", "Q, Mouse5", "P"), "P, Mouse5");
        assert_eq!(new("cover", "Q, Mouse5", "Mouse5"), "Mouse5");
        assert_eq!(new("sprint", "Shift", "P"), "P");
        // One the player has taken out of the file stays out.
        assert_eq!(new("cover", "Q", "P"), "P");
        // Shoot and aim: the mouse always, a key beside it.
        assert_eq!(new("shoot_key", "Mouse1", "P"), "Mouse1, P");
        assert_eq!(new("shoot_key", "Mouse1, P", "O"), "Mouse1, O");
        assert_eq!(new("aim_key", "none", "P"), "Mouse2, P");
        // Another button takes the place of theirs, and leaves the key.
        assert_eq!((new("shoot_key", "Mouse1", "Mouse4"), new("shoot_key", "Mouse1, P", "Mouse4")), ("Mouse4".into(), "Mouse4, P".into()));
        assert_eq!((new("shoot_key", "Mouse4", "P"), new("shoot_key", "Mouse1, Mouse4", "Mouse5")), ("Mouse4, P".into(), "Mouse5".into()));
        let without = |key: &str, now: &str| without_key(control(key).unwrap(), now);
        assert_eq!(without("cover", "Q, Mouse5"), "Mouse5");
        assert_eq!(without("cover", "Mouse5"), "none");
        assert_eq!(without("view", "V"), "none");
        assert_eq!(without("shoot_key", "Mouse1, P"), "Mouse1");
        assert_eq!(without("shoot_key", "Mouse1"), "Mouse1");
        assert_eq!((without("shoot_key", "Mouse4, P"), without("aim_key", "P")), ("Mouse4".to_owned(), "Mouse2".to_owned()));
    }

    /// Shoot and aim change places, one row after the other: each button does one thing, and at the
    /// wheel the one that aims on foot aims.
    #[test]
    fn a_left_handed_mouse_shoots_and_aims_with_one_button_each() {
        let give = |text: &str, key: &str, to: &str| {
            let new = with_key(control(key).unwrap(), &keys(text, key), super::key(to).unwrap());
            change(text, &[(key, Some(&new))]).unwrap()
        };
        for start in ["", SHIPPED, "version = 2\nshoot_key = Mouse1, P\n"] {
            for order in [[("shoot_key", "Mouse2"), ("aim_key", "Mouse1")], [("aim_key", "Mouse1"), ("shoot_key", "Mouse2")]] {
                let text = order.iter().fold(start.to_owned(), |text, (key, to)| give(&text, key, to));
                let shoot = if start.contains(", P") { "Mouse2, P" } else { "Mouse2" };
                assert_eq!((engine(&text, "RT"), engine(&text, "LT"), engine(&text, "VehicleAim")), (shoot.into(), "Mouse1".into(), "Mouse1".into()), "{text}");
                assert_eq!(engine(&text, "AutoPadLayout"), engine(start, "AutoPadLayout"));
            }
        }
        // On a side button: what had it by default gives it up, and the wheel follows.
        let text = give("", "aim_key", "Mouse4");
        assert_eq!((engine(&text, "LT"), engine(&text, "VehicleAim"), engine(&text, "LB")), ("Mouse4".into(), "Mouse4".into(), "Tab".into()));
        // The player's own line for the wheel counts, and a key aims where no button does.
        assert_eq!(engine("version = 2\naim_key = Mouse4\nvehicle_aim = Num7\n", "VehicleAim"), "Num7");
        assert_eq!(engine("version = 2\naim_key = P\n", "VehicleAim"), "Mouse2");
        assert_eq!(engine("version = 2\naim_key = P\nshoot_key = Mouse2\n", "VehicleAim"), "P");
        // And back: with every key at its default the file has none of it.
        let back = change(&give(&give("", "shoot_key", "Mouse2"), "aim_key", "Mouse1"), &[("shoot_key", None), ("aim_key", None)]).unwrap();
        assert!(defaults(&back) && profile(&back) == Profile::Modern);
    }

    /// 0.1.4 has keyboard driving off and the camera turning back where the file has no line, so
    /// one written here has both, whatever wrote it.
    #[test]
    fn the_two_options_0_1_4_has_the_other_way_are_always_written() {
        let said = |text: &str| ["keyboard_driving", "vehicle_auto_center"].map(|k| File::read(text).lines.get(k).cloned().unwrap_or_default());
        let both = |a: &str, b: &str| [a.to_owned(), b.to_owned()];
        for start in ["", "version = 2\n", "view = B\n"] {
            for text in [
                change(start, &[("walk", Some("Alt"))]).unwrap(),
                change(start, &[("keyboard_driving", None), ("vehicle_auto_center", Some("auto"))]).unwrap(),
                with_profile(start, Profile::Classic),
                with_profile(start, Profile::Modern),
                reset(start),
            ] {
                assert_eq!(said(&text), both("1", "auto"), "{text}");
                assert_eq!((engine(&text, "KeyboardDriving"), engine(&text, "VehicleAutoCenter")), ("1".into(), "auto".into()));
            }
        }
        // In the place its line had, the remark kept; what the player chose stays.
        let text = change("keyboard_driving = 0 ; no\nview = B\nvehicle_auto_center = 0\n", &[("walk", Some("Alt"))]).unwrap();
        assert!(text.starts_with("keyboard_driving = 1  ; no\nview = B\nvehicle_auto_center = 0\n"), "{text}");
        assert_eq!(said(&from_engine(&[("KeyboardDriving".into(), "0".into())])), both("0", "auto"));
    }

    #[test]
    fn the_file_is_found_where_0_1_4_found_it() {
        let dir = std::env::temp_dir().join(format!("wool-controls-{}", std::process::id()));
        let (root, bin, cwd) = (dir.join("wooL"), dir.join("wooL").join("bin"), dir.join("cwd"));
        let title = root.join("data").join("7952987A");
        for d in [&bin, &cwd, &title] {
            std::fs::create_dir_all(d).unwrap();
        }
        let find = |named: Option<&Path>| locate(named, Some(&root), Some(&bin), Some(&cwd));
        assert_eq!(find(None), (root.join("controls.ini"), false));
        for place in [&cwd, &bin, &title, &root] {
            save(&place.join("controls.ini"), "walk = G\n").unwrap();
            assert_eq!(find(None), (place.join("controls.ini"), true));
        }
        let named = dir.join("mine.ini");
        assert_eq!(find(Some(&named)), (root.join("controls.ini"), true), "one that is not there is passed over");
        save(&named, "walk = G\n").unwrap();
        assert_eq!(find(Some(&named)), (named.clone(), true));
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(find(Some(&named)), (named, false));
    }
}
