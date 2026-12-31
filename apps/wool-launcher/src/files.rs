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
use std::time::{SystemTime, UNIX_EPOCH};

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
    pub fn reports(&self) -> PathBuf {
        self.root.join("reports")
    }
    #[cfg(test)]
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
    pub fn cache(&self) -> PathBuf {
        self.root.join("cache")
    }
    pub fn pipelines_list(&self) -> PathBuf {
        self.cache().join(wool_core::config::ENGINE_CACHE).join("pipelines").join("created-pipelines.bin")
    }
}

/// The choices made in the launcher.
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// `en`, `ar`, `es`, `ko`, `zh`, `ja` or `ru`.
    pub lang: String,
    /// `auto`, `series-x`, `series-s` or `ps5-pro`.
    pub console: String,
    /// `auto`, `kbm`, `xbox` or `ps`: only read once, from before the F1
    /// menu's file kept the choice ([`input_choice`]).
    pub input: String,
    /// How many saved versions (`backup-<version>`) are kept.
    pub keep: String,
    /// The paid add-ons the user owns on their console account ([`Settings::owned`]).
    pub ultimate_edition: bool,
    pub vice_city_pack: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            lang: "en".into(),
            console: "auto".into(),
            input: "auto".into(),
            keep: "3".into(),
            ultimate_edition: false,
            vice_city_pack: false,
        }
    }
}

impl Settings {
    /// How many saved versions are kept.
    pub fn keep(&self) -> usize {
        self.keep.parse().ok().filter(|&n| n >= 1).unwrap_or(crate::update::KEEP)
    }

    /// The store ids of the add-ons switched on, for `WOOL_OWNED`; None with none.
    pub fn owned(&self) -> Option<String> {
        let ids: Vec<&str> = [(self.ultimate_edition, "9PN4LLBR8RCH"), (self.vice_city_pack, "9PLVSSH8849X")]
            .into_iter()
            .filter_map(|(on, id)| on.then_some(id))
            .collect();
        (!ids.is_empty()).then(|| ids.join(","))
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
        let switch = match key {
            "ultimate_edition" => Some(&mut self.ultimate_edition),
            "vice_city_pack" => Some(&mut self.vice_city_pack),
            _ => None,
        };
        if let Some(on) = switch {
            if !["0", "1"].contains(&value) {
                return false;
            }
            *on = value == "1";
            return true;
        }
        let (slot, allowed): (&mut String, &[&str]) = match key {
            "lang" => (&mut self.lang, &["en", "ar", "de", "es", "fr", "pl", "pt-BR", "ru", "tr", "zh", "zh-TW", "ja", "ko"]),
            "console" => (&mut self.console, &["auto", "series-x", "series-s", "ps5-pro"]),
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

/// The player's `controls.ini`, where the engine finds it too, and its text; none where it is
/// there and does not read.
fn controls_file(paths: &Paths) -> Option<(PathBuf, String)> {
    let (path, there) = wool_core::controls::locate(None, Some(&paths.root), Some(&paths.bin), None);
    let text = if there { wool_core::controls::decode(&std::fs::read(&path).ok()?) } else { String::new() };
    Some((path, text))
}

/// The Keys page's options and keys, as the engine takes them from `controls.ini`.
pub fn controls(paths: &Paths) -> Vec<(&'static str, String)> {
    let (_, text) = controls_file(paths).unwrap_or_default();
    wool_core::controls::rows(&text)
}

/// Sets one of them in the file, as the game's menu does: a new key in place of the player's
/// own, the ones beside it kept. A running game takes it at once.
pub fn set_control(paths: &Paths, key: &str, value: &str) -> std::io::Result<()> {
    let (path, text) = controls_file(paths).ok_or(std::io::ErrorKind::PermissionDenied)?;
    let now = wool_core::controls::keys_text(&text, key);
    let value = match (wool_core::controls::control(key), now, wool_core::controls::key(value)) {
        (Some(c), Some(now), Some(vk)) => wool_core::controls::with_key(c, &now, vk),
        _ => value.to_owned(),
    };
    let new = wool_core::controls::change(&text, &[(key, Some(&value))]).map_err(std::io::Error::other)?;
    wool_core::controls::save(&path, &new)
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
/// icons; `auto` takes both out, the menu's default). Nothing is fixed
/// from outside: the menu shows the choice and can change it. The player's
/// `controls.ini` is not touched.
pub fn set_input_choice(paths: &Paths, input: &str) -> std::io::Result<()> {
    let path = paths.menu();
    let mut v = menu_values(paths);
    with_input(&mut v, input);
    let text: String = v.iter().map(|(k, x)| format!("{k} = {x}\n")).collect();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&path, text)
}

/// The menu's values for `input`.
fn with_input(v: &mut BTreeMap<String, String>, input: &str) {
    let (controls, prompts) = match input {
        "kbm" => (Some("mnk"), Some("keys")),
        "xbox" => (Some("pad"), Some("xbox")),
        "ps" => (Some("pad"), Some("playstation")),
        _ => (None, None),
    };
    for (key, to) in [("controls", controls), ("prompts", prompts)] {
        match to {
            Some(to) => v.insert(key.to_owned(), to.to_owned()),
            None => v.remove(key),
        };
    }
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

/// A report folder of the game's: `<YYYYMMDD-HHMMSS>-<kind>`, with `-2` and on after it for
/// another in the same second.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Report {
    pub name: String,
    /// `crash`, `hang`, `gpu` or `key` (the player's own, by F9).
    pub kind: &'static str,
    /// Seconds since 1970, of its making.
    pub time: u64,
    /// The cause and what helps, where the game knew them.
    pub cause: Option<String>,
    pub helps: Option<String>,
}

/// The kind of the report folder `name`; none for any other name.
pub fn report_kind(name: &str) -> Option<&'static str> {
    let mut parts = name.split('-');
    let digits = |part: Option<&str>, n: usize| part.is_some_and(|p| p.len() == n && p.bytes().all(|b| b.is_ascii_digit()));
    if !digits(parts.next(), 8) || !digits(parts.next(), 6) {
        return None;
    }
    let kind = parts.next()?;
    let kind = ["crash", "hang", "gpu", "key"].into_iter().find(|k| *k == kind)?;
    let another = parts.next().is_none_or(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    (another && parts.next().is_none()).then_some(kind)
}

/// The newest reports first, at most `max`.
pub fn reports(paths: &Paths, max: usize) -> Vec<Report> {
    let Ok(dir) = std::fs::read_dir(paths.reports()) else { return Vec::new() };
    let mut out: Vec<(SystemTime, Report)> = dir
        .flatten()
        .filter_map(|e| {
            let meta = e.metadata().ok().filter(|m| m.is_dir())?;
            let name = e.file_name().into_string().ok()?;
            let kind = report_kind(&name)?;
            let made = meta.created().or_else(|_| meta.modified()).ok()?;
            let time = made.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
            Some((made, Report { name, kind, time, cause: None, helps: None }))
        })
        .collect();
    out.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.name.cmp(&a.1.name)));
    out.truncate(max);
    out.into_iter()
        .map(|(_, mut r)| {
            let why = std::fs::read(paths.reports().join(&r.name).join("why.txt")).unwrap_or_default();
            (r.cause, r.helps) = known(&String::from_utf8_lossy(&why));
            r
        })
        .collect()
}

/// The known cause and what helps, from a report's `why.txt`.
fn known(why: &str) -> (Option<String>, Option<String>) {
    let line = |start: &str| why.lines().find_map(|l| l.trim().strip_prefix(start)).map(|v| v.trim().to_owned()).filter(|v| !v.is_empty());
    (line("known cause:"), line("what helps:"))
}

/// The newest report of a crash, a hang or a lost card made since `start`.
pub fn report_since(paths: &Paths, start: SystemTime) -> Option<Report> {
    let since = start.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    reports(paths, 10).into_iter().find(|r| r.kind != "key" && r.time >= since)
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

/// What versions up to 0.1.4 kept right in `<root>\cache`: this one's is a
/// folder of its own there (`wool_core::config::ENGINE_CACHE`).
const OLD_CACHE: [&str; 4] = ["shaders", "pipelines", "dstorage", "images"];

/// The old folders that are there, real ones only: a link to somewhere else
/// is the player's own arrangement.
fn old_folders(paths: &Paths) -> Vec<PathBuf> {
    let cache = paths.cache();
    let real = |p: &PathBuf| std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink());
    if !real(&cache) {
        return Vec::new();
    }
    OLD_CACHE.iter().map(|name| cache.join(name)).filter(real).collect()
}

/// The bytes of the files under `dir`, links not followed.
fn bytes_under(dir: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else { return 0 };
    entries
        .flatten()
        .map(|e| match e.metadata() {
            Ok(m) if m.is_dir() => bytes_under(&e.path()),
            Ok(m) if m.is_file() => m.len(),
            _ => 0,
        })
        .sum()
}

/// How large the cache of versions up to 0.1.4 is; 0 with none.
pub fn old_cache(paths: &Paths) -> u64 {
    old_folders(paths).iter().map(|dir| bytes_under(dir)).sum()
}

/// Deletes the cache of versions up to 0.1.4 and nothing else.
pub fn remove_old_cache(paths: &Paths) -> std::io::Result<()> {
    old_folders(paths).iter().try_for_each(std::fs::remove_dir_all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_old_cache_is_counted_and_removed() {
        let root = std::env::temp_dir().join(format!("wool-old-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = Paths::of(&root);
        assert_eq!(old_cache(&paths), 0);
        assert!(remove_old_cache(&paths).is_ok(), "nothing there");
        let put = |at: &str| {
            let path = root.join(at);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, [0u8; 100]).unwrap();
        };
        let kept = [
            r"cache\engine-2\shaders\a", r"cache\launcher-webview\b", r"cache\of-the-players-own.txt",
            r"data\7952987A\saves\c", r"reports\d", r"mods\shaders\e", r"logs\f", r"shaders\g",
        ];
        let old = [r"cache\shaders\1", r"cache\pipelines\blobs\00\2", r"cache\dstorage\3", r"cache\images\4"];
        kept.iter().chain(&old).for_each(|at| put(at));
        assert_eq!(old_cache(&paths), 400);
        remove_old_cache(&paths).unwrap();
        assert_eq!(old_cache(&paths), 0);
        assert!(kept.iter().all(|at| root.join(at).is_file()));
        assert!(old.iter().all(|at| !root.join(at).exists()));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_list_counted_is_the_new_engines() {
        let list = Paths::of(Path::new(r"D:\games\wooL")).pipelines_list();
        assert_eq!(list, Path::new(r"D:\games\wooL\cache\engine-2\pipelines\created-pipelines.bin"));
    }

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

    /// The Keys page shows what the engine reads and changes it: the same file, wherever it is,
    /// by the same rules.
    #[test]
    fn a_control_is_set_in_the_file_the_engine_reads() {
        let root = std::env::temp_dir().join(format!("wool-keys-page-{}", std::process::id()));
        let paths = Paths { root: root.clone(), bin: root.join("bin") };
        std::fs::create_dir_all(&paths.bin).unwrap();
        let shown = |key: &str| controls(&paths).into_iter().find(|(k, _)| *k == key).unwrap_or_else(|| panic!("{key} on the page")).1;
        // No file: the engine's defaults, not an empty page.
        assert_eq!((shown("cover"), shown("quick_throw"), shown("sensitivity"), shown("vehicle_auto_center")), ("Q, Mouse5".into(), "G".into(), "1".into(), "auto".into()));
        assert!(!paths.controls().exists());
        std::fs::write(paths.controls(), "; keys\r\nmove_up = W\r\nkeyboard_driving = 0\r\nview = B\r\n").unwrap();
        set_control(&paths, "cover", "T").unwrap();
        set_control(&paths, "sensitivity", "2.5").unwrap();
        set_control(&paths, "wheel_invert", "1").unwrap();
        set_control(&paths, "enter_vehicle", "G").unwrap();
        for (key, has) in [("cover", "T, Mouse5"), ("sensitivity", "2.5"), ("wheel_invert", "1"), ("enter_vehicle", "G"), ("quick_throw", "none"), ("view", "B"), ("keyboard_driving", "1")] {
            assert_eq!(shown(key), has, "{key}");
        }
        let text = std::fs::read_to_string(paths.controls()).unwrap();
        assert!(text.starts_with("; keys\r\n") && wool_core::controls::engine_text(&text).contains("RB = T, Mouse5\n"), "{text}");
        assert!(set_control(&paths, "cover", "NotAKey").is_err() && set_control(&paths, "nonsense", "1").is_err());
        assert_eq!(std::fs::read_to_string(paths.controls()).unwrap(), text);
        // The mouse the other way round: each button does one thing.
        set_control(&paths, "shoot_key", "MOUSE2").unwrap();
        set_control(&paths, "aim_key", "MOUSE1").unwrap();
        assert_eq!((shown("shoot_key"), shown("aim_key")), ("Mouse2".into(), "Mouse1".into()));
        // The one beside the programs, where 0.1.4 read it too.
        std::fs::rename(paths.controls(), paths.bin.join("controls.ini")).unwrap();
        set_control(&paths, "view", "C").unwrap();
        assert_eq!((shown("view"), paths.controls().exists()), ("C".to_owned(), false));
        // The choice of what is played with leaves the player's keys alone.
        let text = std::fs::read_to_string(paths.bin.join("controls.ini")).unwrap();
        for input in INPUTS {
            set_input_choice(&paths, input).unwrap();
        }
        assert_eq!(std::fs::read_to_string(paths.bin.join("controls.ini")).unwrap(), text);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_runs_report_is_found_with_its_cause() {
        for (name, kind) in [
            ("20261226-153000-crash", Some("crash")), ("20261226-153000-gpu-2", Some("gpu")), ("20261226-153000-key-13", Some("key")),
            ("20261226-153000-hang", Some("hang")), ("20261226-153000-crash-", None), ("20261226-153000-crash-2-3", None),
            ("20261226-1530-crash", None), ("20261226-153000-other", None), ("..", None), ("20261226-153000-crash\\..\\x", None), ("", None),
        ] {
            assert_eq!(report_kind(name), kind, "{name}");
        }
        let root = std::env::temp_dir().join(format!("wool-reports-{}", std::process::id()));
        let paths = Paths { root: root.clone(), bin: root.join("bin") };
        assert!(reports(&paths, 5).is_empty() && report_since(&paths, UNIX_EPOCH).is_none());
        let before = SystemTime::now();
        let make = |name: &str, why: &str| {
            std::fs::create_dir_all(paths.reports().join(name)).unwrap();
            std::fs::write(paths.reports().join(name).join("why.txt"), why).unwrap();
        };
        make("20261226-153000-key", "wooL report: key\n");
        make("not a report", "");
        std::fs::write(paths.reports().join("20261226-153000-hang"), "a file").unwrap();
        assert_eq!(report_since(&paths, before), None, "the player's own needs no word");
        make("20261226-153001-crash", "wooL report: crash\r\n  known cause: an overlay\r\n  what helps: turn it off\r\n");
        let found = report_since(&paths, before).unwrap();
        assert_eq!((found.name.as_str(), found.kind), ("20261226-153001-crash", "crash"));
        assert_eq!((found.cause.as_deref(), found.helps.as_deref()), (Some("an overlay"), Some("turn it off")));
        assert_eq!(report_since(&paths, SystemTime::now() + std::time::Duration::from_secs(60)), None, "an earlier run's");
        assert_eq!((reports(&paths, 5).len(), reports(&paths, 1).len()), (2, 1));
        assert_eq!(known("wooL report: gpu\n  known cause:\n"), (None, None));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn settings_take_only_known_values() {
        let mut s = Settings::default();
        assert!(s.set("console", "series-s"));
        assert!(!s.set("console", "series-z"));
        assert!(!s.set("other", "x"));
        assert_eq!(s.console, "series-s");
        assert!(s.set("console", "ps5-pro"));
        assert_eq!(s.console, "ps5-pro");
        assert!(!s.set("input", "kbm"), "the controls live in the menu's file");
    }

    #[test]
    fn owned_add_ons_are_off_until_switched_on() {
        // A launcher.json from before the switches.
        let mut s: Settings = serde_json::from_str(r#"{"lang":"ar","console":"series-s","keep":"5"}"#).unwrap();
        assert_eq!((s.lang.as_str(), s.owned()), ("ar", None));
        assert!(s.set("ultimate_edition", "1"));
        assert_eq!(s.owned().as_deref(), Some("9PN4LLBR8RCH"));
        assert!(!s.set("vice_city_pack", "yes"));
        assert!(s.set("vice_city_pack", "1"));
        let s2: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(s2.owned().as_deref(), Some("9PN4LLBR8RCH,9PLVSSH8849X"));
        assert!(s.set("ultimate_edition", "0") && s.set("vice_city_pack", "0"));
        assert_eq!(s.owned(), None);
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
        assert_eq!(input_of(&menu_values_in("controls = mnk\n")), "kbm");
        assert_eq!(input_of(&menu_values_in("controls = pad\n")), "auto");
    }
}
