//! What `wool run` reads of the player's files before the title starts, and
//! which is no option of the menu: keys of the settings file that are the
//! layer's own, and the console chosen in the menu's own file.

use std::path::Path;

use super::file;

/// The settings file's keys that are the layer's own and no option of the
/// menu ([`value`]). The file earlier versions wrote has both.
pub(super) const KEYS: &[&str] = &["pipeline_cache_dir", "keep_graphics_pipelines"];

/// Keys that other versions keep in the settings file and ours in the menu's own
/// file: no option, and no unknown key. `display_mode` is read where the menu's
/// file has none ([`display_mode`]).
pub(super) const MOVED: &[&str] = &["display_mode", "panel_scale", "panel_opacity"];

/// The window's mode a settings file has from such a version, by the menu's
/// word; none without the line, or at its default.
pub fn display_mode(settings: &Path) -> Option<&'static str> {
    match value(settings, "display_mode")?.to_ascii_lowercase().as_str() {
        "windowed" => Some("windowed"),
        "borderless" => Some("borderless"),
        _ => None,
    }
}

/// The value of one of the layer's own keys ([`KEYS`]) in the settings file
/// at `settings`, as written (its last line); none without the file or the key.
pub fn value(settings: &Path, key: &str) -> Option<String> {
    value_in(&std::fs::read_to_string(settings).ok()?, key)
}

fn value_in(text: &str, key: &str) -> Option<String> {
    let file = file::File::parse(text);
    file.entries().filter(|e| e.key == key).last().map(|e| e.value.to_owned())
}

/// The console chosen in the menu for the next start (`console` in
/// `menu_style.ini` beside the settings file), none if not chosen.
pub fn chosen_console(settings: &Path) -> Option<crate::console::Console> {
    chosen_in(&std::fs::read_to_string(settings.with_file_name("menu_style.ini")).ok()?)
}

fn chosen_in(text: &str) -> Option<crate::console::Console> {
    let of = |line: &str| {
        let (key, value) = line.split_once('=')?;
        (key.trim() == "console").then(|| crate::console::Console::of_key(value.trim()))
    };
    text.lines().filter_map(of).last().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::console::Console;

    #[test]
    fn a_layer_key_is_read_as_written_whatever_its_section() {
        let text = "[picture]\nresolution = default\n\n[layer]\npipeline_cache_dir = D:\\wool cache\\pipelines ; mine\n";
        assert_eq!(value_in(text, "pipeline_cache_dir").as_deref(), Some(r"D:\wool cache\pipelines"));
    }

    #[test]
    fn the_last_line_of_a_layer_key_counts_and_a_missing_key_is_none() {
        let text = "pipeline_cache_dir = D:\\a\npipeline_cache_dir = default\n";
        assert_eq!(value_in(text, "pipeline_cache_dir").as_deref(), Some("default"));
        assert_eq!(value_in("[picture]\n", "pipeline_cache_dir"), None);
    }

    #[test]
    fn layer_keys_are_no_menu_options() {
        for key in KEYS {
            assert!(super::super::SETTINGS.iter().all(|s| s.key != *key), "{key} is also an option");
        }
    }

    #[test]
    fn the_menus_console_is_read_and_a_wrong_word_is_none() {
        assert_eq!(chosen_in("text = large\nconsole = ps5-pro\n"), Some(Console::Ps5Pro));
        assert_eq!(chosen_in("console=series-s\nconsole = series-x"), Some(Console::SeriesX));
        for none in ["", "console = auto", "consoles = series-x", "console"] {
            assert_eq!(chosen_in(none), None, "{none}");
        }
    }
}
