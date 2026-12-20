//! The play folder's files: where things are, the launcher's own choices,
//! the game folder, `controls.ini`, the F1 menu's file, the logs and the
//! shader list.
//!
//! The launcher sits at `<root>`, where the player finds it, with `wool.exe`
//! and the rest of the program in `<root>\bin`; everything else is under
//! `<root>`, as the old start scripts had it. A launcher in `<root>\bin`
//! (where versions before 0.1.1 kept it) finds the same folders.

use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

/// The title's executable in the game folder.
pub const GAME_EXE: &str = "game_scarlett_master.exe";

/// The title's folder under `<root>\data` (its id), where `wool` keeps the
/// title's settings and the F1 menu's own file.
const TITLE_DATA: &str = "7952987A";

#[derive(Clone)]
pub struct Paths {
    pub root: PathBuf,
    pub bin: PathBuf,
}

impl Paths {
    pub fn find() -> Paths {
        let exe = std::env::current_exe().unwrap_or_default();
        Paths::of(exe.parent().unwrap_or(Path::new("")))
    }
    /// The folders for a launcher in `dir`: `<root>` itself, or `<root>\bin`.
    fn of(dir: &Path) -> Paths {
        let in_bin = dir.file_name().is_some_and(|n| n.eq_ignore_ascii_case("bin"));
        match dir.parent() {
            Some(root) if in_bin => Paths { root: root.to_path_buf(), bin: dir.to_path_buf() },
            _ => Paths { root: dir.to_path_buf(), bin: dir.join("bin") },
        }
    }
    pub fn wool_exe(&self) -> PathBuf {
        self.bin.join("wool.exe")
    }
    pub fn logs(&self) -> PathBuf {
        self.root.join("logs")
    }
    pub fn controls(&self) -> PathBuf {
        self.root.join("controls.ini")
    }
    /// The F1 menu's own file: `key = value` lines, read by `wool run`.
    pub(crate) fn menu(&self) -> PathBuf {
        self.root.join("data").join(TITLE_DATA).join("menu_style.ini")
    }
    /// The game's settings file, as the F1 menu writes it.
    pub(crate) fn game_settings(&self) -> PathBuf {
        self.root.join("data").join(TITLE_DATA).join("settings.ini")
    }
    fn settings(&self) -> PathBuf {
        self.root.join("launcher.json")
    }
    fn game_dir_file(&self) -> PathBuf {
        self.root.join("game-dir.txt")
    }
    pub fn pipelines_list(&self) -> PathBuf {
        self.root.join("cache").join("pipelines").join("created-pipelines.bin")
    }
}

/// The choices made in the launcher.
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// `en`, `ar`, `es`, `ko`, `zh`, `ja` or `ru`.
    pub lang: String,
    /// `auto`, `series-x` or `series-s`.
    pub console: String,
    /// `auto`, `kbm`, `xbox` or `ps`: only read once, from before the F1
    /// menu's file kept the choice ([`input_choice`]).
    pub input: String,
    /// How many saved versions (`backup-<version>`) are kept.
    pub keep: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { lang: "en".into(), console: "auto".into(), input: "auto".into(), keep: "3".into() }
    }
}

impl Settings {
    /// How many saved versions are kept.
    pub fn keep(&self) -> usize {
        self.keep.parse().ok().filter(|&n| n >= 1).unwrap_or(crate::update::KEEP)
    }

    pub fn load(paths: &Paths) -> Settings {
        std::fs::read_to_string(paths.settings())
            .ok()
            .and_then(|t| serde_json::from_str(t.trim_start_matches('\u{feff}')).ok())
            .unwrap_or_default()
    }
    pub fn save(&self, paths: &Paths) {
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(paths.settings(), text + "\r\n");
        }
    }
    /// Takes a choice from the page; false for a key or value it does not know.
    pub fn set(&mut self, key: &str, value: &str) -> bool {
        let (slot, allowed): (&mut String, &[&str]) = match key {
            "lang" => (&mut self.lang, &["en", "ar", "de", "es", "fr", "pl", "pt-BR", "ru", "tr", "zh", "zh-TW", "ja", "ko"]),
            "console" => (&mut self.console, &["auto", "series-x", "series-s"]),
            "keep" => (&mut self.keep, &["1", "2", "3", "5", "10"]),
            _ => return false,
        };
        if !allowed.contains(&value) {
            return false;
        }
        *slot = value.to_owned();
        true
    }
}

/// The game folder from `game-dir.txt`, as the start scripts wrote it.
pub fn game_dir(paths: &Paths) -> Option<PathBuf> {
    let text = std::fs::read_to_string(paths.game_dir_file()).ok()?;
    let line = text.trim_start_matches('\u{feff}').lines().next()?.trim().trim_matches('"').trim_end_matches('\\');
    (!line.is_empty()).then(|| PathBuf::from(line))
}

pub fn has_game(dir: &Path) -> bool {
    dir.join(GAME_EXE).is_file()
}

pub fn save_game_dir(paths: &Paths, dir: &Path) -> std::io::Result<()> {
    let text = dir.to_string_lossy();
    std::fs::write(paths.game_dir_file(), format!("{}\r\n", text.trim_end_matches('\\')))
}

/// `controls.ini`'s settings in file order: each line that is not a comment
/// and has a `=`.
pub fn controls(paths: &Paths) -> Vec<(String, String)> {
    let text = std::fs::read_to_string(paths.controls()).unwrap_or_default();
    text.lines().filter_map(setting).map(|(k, v)| (k.to_owned(), v.to_owned())).collect()
}

fn setting(line: &str) -> Option<(&str, &str)> {
    let line = line.trim_start_matches('\u{feff}').trim();
    if line.starts_with(';') || line.starts_with('#') || line.starts_with('[') {
        return None;
    }
    let (key, value) = line.split_once('=')?;
    let key = key.trim();
    (!key.is_empty()).then(|| (key, value.trim()))
}

/// Sets one of `controls.ini`'s settings in place, comments and line ends
/// kept; added at the end when the file does not have it.
pub fn set_control(paths: &Paths, key: &str, value: &str) -> std::io::Result<()> {
    let path = paths.controls();
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    std::fs::write(&path, with_control(&text, key, value))
}

fn with_control(text: &str, key: &str, value: &str) -> String {
    let mut out = String::with_capacity(text.len() + 32);
    let mut done = false;
    for line in text.split_inclusive('\n') {
        if !done && setting(line).is_some_and(|(k, _)| k.eq_ignore_ascii_case(key)) {
            let end = if line.ends_with("\r\n") { "\r\n" } else if line.ends_with('\n') { "\n" } else { "" };
            out.push_str(&format!("{key} = {value}{end}"));
            done = true;
        } else {
            out.push_str(line);
        }
    }
    if !done {
        if !out.is_empty() && !out.ends_with('\n') {
            out.push_str("\r\n");
        }
        out.push_str(&format!("{key} = {value}\r\n"));
    }
    out
}

/// The F1 menu's file as key and value, read as `wool` reads it.
fn menu_values(paths: &Paths) -> BTreeMap<String, String> {
    let text = std::fs::read_to_string(paths.menu()).unwrap_or_default();
    menu_values_in(&text)
}

fn menu_values_in(text: &str) -> BTreeMap<String, String> {
    text.trim_start_matches('\u{feff}')
        .lines()
        .filter_map(|l| {
            let (k, v) = l.split_once('=')?;
            Some((k.trim().to_owned(), v.trim().to_owned()))
        })
        .filter(|(k, v)| !k.is_empty() && !v.is_empty())
        .collect()
}

/// The choices of controls the page offers.
pub const INPUTS: [&str; 4] = ["auto", "kbm", "xbox", "ps"];

/// The controls chosen, as the F1 menu keeps them: `auto`, `kbm`, `xbox`
/// or `ps`, from its Button icons (`prompts`), else its Input mode (`controls`).
pub fn input_choice(paths: &Paths) -> &'static str {
    input_of(&menu_values(paths))
}

fn input_of(v: &BTreeMap<String, String>) -> &'static str {
    match (v.get("prompts").map(String::as_str), v.get("controls").map(String::as_str)) {
        (Some("keys"), _) | (None, Some("mnk")) => "kbm",
        (Some("playstation"), _) => "ps",
        (Some("xbox"), _) => "xbox",
        _ => "auto",
    }
}

/// Sets the controls in the F1 menu's file (its Input mode and Button
/// icons; `auto` takes both out, the menu's default) and keyboard driving
/// in `controls.ini`, the way the start scripts had them. Nothing is fixed
/// from outside: the menu shows the choice and can change it.
pub fn set_input_choice(paths: &Paths, input: &str) -> std::io::Result<()> {
    let path = paths.menu();
    let mut v = menu_values(paths);
    let driving = with_input(&mut v, input);
    let text: String = v.iter().map(|(k, x)| format!("{k} = {x}\n")).collect();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&path, text)?;
    match driving {
        Some(on) => set_control(paths, "keyboard_driving", on),
        None => Ok(()),
    }
}

/// The menu's values for `input`; keyboard driving to set, if any.
fn with_input(v: &mut BTreeMap<String, String>, input: &str) -> Option<&'static str> {
    let (controls, prompts, driving) = match input {
        "kbm" => (Some("mnk"), Some("keys"), Some("1")),
        "xbox" => (Some("pad"), Some("xbox"), Some("0")),
        "ps" => (Some("pad"), Some("playstation"), Some("0")),
        _ => (None, None, None),
    };
    for (key, to) in [("controls", controls), ("prompts", prompts)] {
        match to {
            Some(to) => v.insert(key.to_owned(), to.to_owned()),
            None => v.remove(key),
        };
    }
    driving
}

#[derive(Serialize)]
pub struct LogFile {
    pub name: String,
    pub bytes: u64,
    /// Seconds since 1970, of its last write.
    pub time: u64,
}

/// The newest logs first, at most `max`.
pub fn logs(paths: &Paths, max: usize) -> Vec<LogFile> {
    let Ok(dir) = std::fs::read_dir(paths.logs()) else { return Vec::new() };
    let mut out: Vec<LogFile> = dir
        .flatten()
        .filter_map(|e| {
            let meta = e.metadata().ok()?;
            let name = e.file_name().to_string_lossy().into_owned();
            (meta.is_file() && name.to_ascii_lowercase().ends_with(".log")).then(|| LogFile {
                name,
                bytes: meta.len(),
                time: meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs()),
            })
        })
        .collect();
    out.sort_by_key(|f| std::cmp::Reverse(f.time));
    out.truncate(max);
    out
}

/// How many pipelines the shader list of earlier runs holds: an 8-byte tag,
/// then each record behind its 32-bit length.
pub fn listed_pipelines(paths: &Paths) -> Option<u64> {
    let mut file = std::fs::File::open(paths.pipelines_list()).ok()?;
    let size = file.metadata().ok()?.len();
    let mut at = 8u64;
    let mut count = 0u64;
    let mut len = [0u8; 4];
    while at + 4 <= size {
        file.seek(SeekFrom::Start(at)).ok()?;
        file.read_exact(&mut len).ok()?;
        at += 4 + u32::from_le_bytes(len) as u64;
        if at > size {
            break;
        }
        count += 1;
    }
    Some(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_launcher_finds_the_folders_at_the_root_or_in_bin() {
        let root = Path::new(r"D:\games\wooL");
        for dir in [root.to_path_buf(), root.join("bin"), root.join("BIN")] {
            let paths = Paths::of(&dir);
            assert_eq!(paths.root, root);
            assert_eq!(paths.bin.parent(), Some(root));
            assert!(paths.wool_exe().parent().unwrap().file_name().unwrap().eq_ignore_ascii_case("bin"));
        }
    }

    #[test]
    fn a_control_is_set_in_place_with_comments_kept() {
        let text = "; keys\r\nmove_up = W\r\n; jump = X\r\njump = SPACE\r\n";
        assert_eq!(with_control(text, "jump", "J"), "; keys\r\nmove_up = W\r\n; jump = X\r\njump = J\r\n");
        assert_eq!(with_control(text, "walk", "G"), format!("{text}walk = G\r\n"));
        assert_eq!(with_control("a = 1", "b", "2"), "a = 1\r\nb = 2\r\n");
    }

    #[test]
    fn settings_take_only_known_values() {
        let mut s = Settings::default();
        assert!(s.set("console", "series-s"));
        assert!(!s.set("console", "series-z"));
        assert!(!s.set("other", "x"));
        assert_eq!(s.console, "series-s");
        assert!(!s.set("input", "kbm"), "the controls live in the menu's file");
    }

    #[test]
    fn controls_go_to_the_menus_file_and_come_back() {
        let mut v = menu_values_in("\u{feff}text = large\nprompts = auto\n");
        for input in INPUTS {
            with_input(&mut v, input);
            assert_eq!(input_of(&v), input);
            assert_eq!(v.get("text").map(String::as_str), Some("large"));
        }
        with_input(&mut v, "auto");
        assert!(!v.contains_key("controls") && !v.contains_key("prompts"));
        assert_eq!(with_input(&mut v, "kbm"), Some("1"));
        assert_eq!(input_of(&menu_values_in("controls = mnk\n")), "kbm");
        assert_eq!(input_of(&menu_values_in("controls = pad\n")), "auto");
    }
}
