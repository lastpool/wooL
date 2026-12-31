//! What the menu's Controls tab, its save page and the shared file ask of the
//! keyboard and mouse: the player's `controls.ini` (`wool_core::controls`),
//! changed through `crate::modules::gameinput::mnk`, which plays by it and
//! takes every change at once.

use std::path::PathBuf;

use wool_core::controls::{self, Control};
pub(crate) use wool_core::controls::{Profile, clean as clean_binding, decode as decode_text};

use crate::modules::gameinput::mnk;
pub(crate) use crate::modules::gameinput::mnk::{
    always_on, available as active, set_capturing_rebind, set_enabled, set_invert_y, set_keyboard_driving, set_vehicle_auto_center_mode, set_wheel_invert,
    take_rebind_mouse_vk, vehicle_auto_center_mode, wheel_invert,
};
pub(crate) use crate::vehicle::AutoCenterMode;

const COUNT: usize = {
    let (mut i, mut n) = (0, 0);
    while i < controls::CONTROLS.len() {
        n += controls::CONTROLS[i].row as usize;
        i += 1;
    }
    n
};

const ROWS: [Control; COUNT] = {
    let mut rows = [controls::CONTROLS[0]; COUNT];
    let (mut i, mut n) = (0, 0);
    while i < controls::CONTROLS.len() {
        if controls::CONTROLS[i].row {
            rows[n] = controls::CONTROLS[i];
            n += 1;
        }
        i += 1;
    }
    rows
};

/// The controls with a row in the menu, in their order. Their names and helps are the
/// catalogs' (`controls.bind.<key>`).
pub(crate) const CONTROLS: &[Control] = &ROWS;

fn find(key: &str) -> Result<&'static Control, String> {
    controls::control(key).ok_or_else(|| format!("unknown control: {key}"))
}

/// The player's file as it plays now, the defaults where nothing of it does.
fn text() -> String {
    mnk::own_text().unwrap_or_default()
}

/// The sensitivity's factor is against the engine's own (radians a count).
pub(crate) const MIN_SENS: f32 = 0.05;
pub(crate) const MAX_SENS: f32 = 10.0;

pub(crate) fn look_sensitivity() -> f32 {
    mnk::aim_sensitivity() / mnk::DEFAULT_AIM_SENSITIVITY
}

pub(crate) fn set_sensitivity(factor: f32) -> Result<PathBuf, String> {
    mnk::change(&[("sensitivity", Some(&factor.clamp(MIN_SENS, MAX_SENS).to_string()))])
}

pub(crate) fn look_invert_y() -> bool {
    mnk::invert_y()
}

pub(crate) fn keyboard_driving_wanted() -> bool {
    mnk::keyboard_driving_setting()
}

/// Mouse and keyboard play now: switched on, in a run that has them.
pub(crate) fn on() -> bool {
    mnk::enabled()
}

/// The word of a camera mode in `STARTS` and in a shared file.
pub(crate) fn mode_word(mode: AutoCenterMode) -> &'static str {
    match mode {
        AutoCenterMode::Off => "0",
        AutoCenterMode::Auto => "auto",
        AutoCenterMode::On => "1",
    }
}

/// A control's keys as they stand: key names joined by `, `, or `none`.
pub(crate) fn binding_text(key: &str) -> String {
    controls::keys_text(&text(), key).unwrap_or_else(|| "none".to_owned())
}

/// The control gets the key `vk`; its keys now, and the file written.
pub(crate) fn rebind_control(key: &str, vk: u8) -> Result<(String, PathBuf), String> {
    let keys = controls::with_key(find(key)?, &binding_text(key), vk);
    let path = mnk::change(&[(key, Some(&keys))])?;
    Ok((keys, path))
}

/// The player's key of a control taken away; the keys left (`none` with none),
/// and the file written.
pub(crate) fn clear_control(key: &str) -> Result<(String, PathBuf), String> {
    let keys = controls::without_key(find(key)?, &binding_text(key));
    let path = mnk::change(&[(key, Some(&keys))])?;
    Ok((keys, path))
}

/// A control's keys back to its default.
pub(crate) fn reset_control(key: &str) -> Result<PathBuf, String> {
    mnk::change(&[(key, None)])
}

/// Every key and option of the file back to its default; the player's comments stay.
pub(crate) fn reset_defaults() -> Result<PathBuf, String> {
    mnk::rewrite(|text| Ok(controls::reset(text)))
}

/// Keyboard driving with nothing chosen.
pub(crate) fn keyboard_driving_default() -> bool {
    controls::option_default("keyboard_driving") == Some("1")
}

/// Everything the Controls tab has a row for back to its default, in one writing; what has no
/// row stays as the player wrote it.
pub(crate) fn reset_rows() -> Result<PathBuf, String> {
    let options = ["enabled", "sensitivity", "invert_y", "wheel_invert", "keyboard_driving", "vehicle_auto_center"];
    mnk::change(&CONTROLS.iter().map(|c| c.key).chain(options).map(|key| (key, None)).collect::<Vec<_>>())
}

/// The fixed layout the keys are, or the player's own.
pub(crate) fn profile() -> Profile {
    controls::profile(&text())
}

pub(crate) fn set_profile(to: Profile) -> Result<PathBuf, String> {
    mnk::rewrite(|text| Ok(controls::with_profile(text, to)))
}

/// Whether the on-foot buttons follow the layout the title has chosen.
pub(crate) fn follows_layout() -> bool {
    controls::follows_layout(&text())
}

/// What a settings import changes of the controls (each value checked by the
/// caller); every part is optional.
#[derive(Default)]
pub(crate) struct ControlsImport {
    pub(crate) enabled: Option<bool>,
    pub(crate) profile: Option<Profile>,
    pub(crate) sensitivity: Option<f32>,
    pub(crate) invert_y: Option<bool>,
    pub(crate) wheel_invert: Option<bool>,
    pub(crate) vehicle_auto_center: Option<AutoCenterMode>,
    pub(crate) keyboard_driving: Option<bool>,
    /// Whether the buttons follow the title's layout; said with the keys.
    pub(crate) layout: Option<bool>,
    /// Control key and its key text (`clean_binding`'s).
    pub(crate) binds: Vec<(&'static str, String)>,
}

impl ControlsImport {
    /// How many values it sets.
    pub(crate) fn count(&self) -> usize {
        let set = [
            self.enabled.is_some(),
            self.profile.is_some(),
            self.sensitivity.is_some(),
            self.invert_y.is_some(),
            self.wheel_invert.is_some(),
            self.vehicle_auto_center.is_some(),
            self.keyboard_driving.is_some(),
        ];
        set.into_iter().filter(|&b| b).count() + self.binds.len()
    }
}

/// Applies the import, in one writing of the file.
pub(crate) fn import_controls(c: &ControlsImport) -> Result<PathBuf, String> {
    let switch = |on: bool| if on { "1" } else { "0" };
    let sensitivity = c.sensitivity.map(|v| v.to_string());
    let mut changes: Vec<controls::Change> = Vec::new();
    for (key, value) in [
        ("enabled", c.enabled.map(switch)),
        ("sensitivity", sensitivity.as_deref()),
        ("invert_y", c.invert_y.map(switch)),
        ("wheel_invert", c.wheel_invert.map(switch)),
        ("vehicle_auto_center", c.vehicle_auto_center.map(mode_word)),
        ("keyboard_driving", c.keyboard_driving.map(switch)),
        ("auto_pad_layout", c.layout.map(switch)),
    ] {
        changes.extend(value.map(|v| (key, Some(v))));
    }
    changes.extend(c.binds.iter().map(|(key, keys)| (*key, Some(keys.as_str()))));
    mnk::rewrite(|text| match c.profile {
        Some(to) => controls::change(&controls::with_profile(text, to), &changes),
        None => controls::change(text, &changes),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_is_a_control_with_one() {
        assert!(CONTROLS.iter().all(|c| c.row));
        assert_eq!(CONTROLS.len(), controls::CONTROLS.iter().filter(|c| c.row).count());
        for key in ["quick_throw", "switch_shoulder", "dive", "walk", "radio_wheel", "interact", "flight_fire", "left_stick_drag"] {
            assert!(CONTROLS.iter().any(|c| c.key == key), "{key}");
        }
    }

    /// Every default taken for 0.1.4's is the one in its own table
    /// (`values-0.1.4.txt`, `[defaults]`), and every control it had is here.
    #[test]
    fn the_defaults_of_0_1_4_are_its_own() {
        let was: Vec<(&str, &str)> = include_str!("values-0.1.4.txt")
            .lines()
            .skip_while(|l| *l != "[defaults]")
            .skip(1)
            .take_while(|l| !l.starts_with('['))
            .map(|l| l.split_once(" = ").expect("a control and its default"))
            .collect();
        for (key, value) in &was {
            if let Some((_, untouched)) = super::super::share::UNTOUCHED_0_1_4.iter().find(|(k, _)| k == key) {
                assert_eq!(untouched, value, "{key}");
            } else if *key != "record_priority" {
                assert_eq!(find(key).unwrap().was(), Some(*value), "{key}");
                assert!(CONTROLS.iter().any(|c| c.key == *key), "{key} has its row");
            }
        }
        for c in CONTROLS.iter().filter(|c| c.was().is_some()) {
            assert!(was.iter().any(|w| w.0 == c.key), "{} in 0.1.4", c.key);
        }
    }

    #[test]
    fn a_camera_modes_word_reads_back() {
        for mode in [AutoCenterMode::Off, AutoCenterMode::Auto, AutoCenterMode::On] {
            assert_eq!(AutoCenterMode::parse(mode_word(mode)), Some(mode));
        }
    }

    #[test]
    fn a_shared_file_is_read_in_either_encoding() {
        let utf16: Vec<u8> = [0xFF, 0xFE].into_iter().chain("a = 1".encode_utf16().flat_map(u16::to_le_bytes)).collect();
        assert_eq!(decode_text(&utf16), "a = 1");
        assert_eq!(decode_text(b"a = 1"), "a = 1");
    }
}
