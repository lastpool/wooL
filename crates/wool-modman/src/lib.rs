//! The mods folder: what is in it, and the few file moves that manage it.
//! The engine, the launcher and `wool-mods` all go through this crate, so
//! they agree on what is enabled and in what order. It loads nothing: that is
//! the engine's `mods.rs`.
//!
//! Adding (files or a ZIP) and putting back a removed mod go in two steps: a
//! [`Plan`] says what would change, and carrying it out does exactly that or
//! changes nothing ([`plan`]).
//!
//! Inside `mods\` beside `wool.exe`:
//!
//! - `*.dll`, `*.asi`: enabled mods. A `.ini` of the same name holds a mod's
//!   settings and goes where the mod goes.
//! - `rpf\`: rebuilt archives, each at its place in the game's folder.
//! - `disabled\`: disabled mods, never loaded, and in `disabled\rpf\` the
//!   disabled archives.
//! - `removed\`: removed mods, laid out the same way, kept so that a removal
//!   can be undone. What would take an earlier one's place goes to
//!   `removed\2\`, `removed\3\` and so on.
//! - `load-order.txt`: optional, one file name per line, first loads first.
//!   Mods it does not list load after the listed ones, by name.
//! - `load-early.txt`: optional, the files that load before all others.
//! - `all-off.txt`: while it exists, no mod is loaded and no archive used. (Not
//!   named `DISABLED`: Windows ignores case, so that would be the `disabled\`
//!   folder.)
//!
//! Only these files are ever moved, and nothing is deleted except the marker
//! and temporary files. Every change is refused for a `mods\` folder inside
//! the game folder, and one that fails halfway is undone.
//!
//! A mod is known by its id: a `.dll`'s or `.asi`'s file name, `rpf\` and its
//! place for an archive. An id is only ever compared with what is in the
//! folders, never made into a path.

mod last_start;
mod moves;
mod plan;
mod zip;

use std::collections::HashSet;
use std::ffi::OsStr;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

pub use last_start::{LAST_START_FILE, Outcome, read_last_start, write_last_start};
pub use plan::{Item, Plan, Refused, What, is_wrong_place, plan_add, plan_put_back};
pub use zip::ZipFault;

use moves::Moves;

/// Rebuilt archives, in the mods folder and in the two folders below.
pub const ARCHIVES_DIR: &str = "rpf";
pub const DISABLED_DIR: &str = "disabled";
pub const REMOVED_DIR: &str = "removed";
pub const ORDER_FILE: &str = "load-order.txt";
pub const OFF_MARKER: &str = "all-off.txt";
/// The files to load at the very start all the same.
pub const EARLY_FILE: &str = "load-early.txt";
/// Plugin hosts that load the `.asi` files beside them themselves.
pub const ASI_HOSTS: &[&str] = &["vicehook.dll"];
/// `WOOL_NO_MODS=1` turns mods off for one run, whatever the folder says.
pub const NO_MODS_ENV: &str = "WOOL_NO_MODS";

const OFF_TEXT: &str = "All mods are off while this file exists.\r\n\
Delete it, or run mods-all-on.cmd, to turn them back on.\r\n";
const ORDER_HEADER: &str = "# Load order: one mod file name per line, the first loads first.";

/// The game's executable: a folder holding it is the game folder.
pub const GAME_EXE: &str = "game_scarlett_master.exe";

/// The game folder that `dir` is or is inside of, if any.
pub fn game_folder_of(dir: &Path) -> Option<PathBuf> {
    let dir = std::path::absolute(dir).ok()?;
    dir.ancestors()
        .find(|folder| folder.join(GAME_EXE).is_file())
        .map(Path::to_owned)
}

/// Refuses a change to a mods folder inside the game folder: by its path, or
/// once links and junctions are followed, for `mods\` and for the `disabled\`
/// and `removed\` folders that files move into, and those of the archives in
/// them. Checked when an operation starts: a link made while it runs is not
/// seen.
fn check_writable(dir: &Path) -> io::Result<()> {
    for folder in [
        dir.to_owned(),
        dir.join(DISABLED_DIR),
        dir.join(REMOVED_DIR),
    ] {
        check_folder(&folder)?;
        check_folder(&folder.join(ARCHIVES_DIR))?;
    }
    Ok(())
}

/// Refuses a folder that is the game folder or leads into it.
fn check_folder(folder: &Path) -> io::Result<()> {
    let real = resolved(folder)?;
    match game_folder_of(folder).or_else(|| game_folder_of(&real)) {
        Some(game) => Err(fail(
            ErrorKind::PermissionDenied,
            format!(
                "{} is inside the game folder ({}), links and junctions followed, \
                 where wooL never writes; keep wool.exe and its mods in a \
                 folder of their own",
                folder.display(),
                game.display()
            ),
        )),
        None => Ok(()),
    }
}

/// Refuses a place for a file that is a link, or in a folder that leads into
/// the game folder.
fn check_target(path: &Path) -> io::Result<()> {
    check_not_link(path)?;
    path.parent().map_or(Ok(()), check_folder)
}

/// Where `path` really is: the longest part of it that exists, with links and
/// junctions followed, then the rest of it as written.
fn resolved(path: &Path) -> io::Result<PathBuf> {
    let path = std::path::absolute(path)?;
    let mut rest = Vec::new();
    let mut existing = path.as_path();
    loop {
        match fs::canonicalize(existing) {
            Ok(real) => return Ok(rest.iter().rev().fold(real, |real, part| real.join(part))),
            Err(error) if error.kind() == ErrorKind::NotFound => {
                match (existing.parent(), existing.file_name()) {
                    (Some(parent), Some(name)) => {
                        rest.push(name.to_owned());
                        existing = parent;
                    }
                    _ => return Ok(path.clone()),
                }
            }
            Err(error) => return Err(error),
        }
    }
}

/// Refuses to write a file through a link or junction, which could lead
/// anywhere, the game folder included.
fn check_not_link(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => Err(fail(
            ErrorKind::PermissionDenied,
            format!(
                "{} is a link or junction; wooL does not write through links",
                path.display()
            ),
        )),
        _ => Ok(()),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModKind {
    Dll,
    Asi,
    /// A rebuilt archive.
    Rpf,
    /// A mod's settings: part of a [`Plan`], never a mod of its own.
    Ini,
}

impl ModKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ModKind::Dll => "dll",
            ModKind::Asi => "asi",
            ModKind::Rpf => "rpf",
            ModKind::Ini => "ini",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModEntry {
    /// The file name, which is also how every operation refers to the mod.
    pub name: String,
    pub path: PathBuf,
    pub kind: ModKind,
    pub size: u64,
    pub enabled: bool,
    /// Load-order position, from 1, among the enabled mods.
    pub position: Option<usize>,
}

pub fn env_off() -> bool {
    std::env::var(NO_MODS_ENV).is_ok_and(|v| v.trim() == "1")
}

/// The kind of native mod `path` names, by its extension.
pub fn mod_kind(path: &Path) -> Option<ModKind> {
    file_kind(path).filter(|kind| matches!(kind, ModKind::Dll | ModKind::Asi))
}

/// The kind of file a mod is made of that `path` names, by its extension.
fn file_kind(path: &Path) -> Option<ModKind> {
    let ext = path.extension()?;
    [ModKind::Dll, ModKind::Asi, ModKind::Rpf, ModKind::Ini]
        .into_iter()
        .find(|kind| ext.eq_ignore_ascii_case(kind.as_str()))
}

/// The mod files directly in `folder`, in no particular order; none when the
/// folder does not exist.
pub fn mod_files(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    Ok(entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && mod_kind(path).is_some())
        .collect())
}

/// The archives below `folder`, each by its place: its path from there. Links
/// to folders are not followed.
fn archives_in(folder: &Path) -> io::Result<Vec<(String, PathBuf)>> {
    let mut found = Vec::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(next) = folders.pop() {
        let entries = match fs::read_dir(&next) {
            Ok(entries) => entries,
            Err(error) if error.kind() == ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                folders.push(path);
            } else if file_kind(&path) == Some(ModKind::Rpf)
                && path.is_file()
                && let Ok(place) = path.strip_prefix(folder)
            {
                found.push((place.to_string_lossy().into_owned(), path));
            }
        }
    }
    found.sort_by_key(|(place, _)| place.to_lowercase());
    Ok(found)
}

/// The names listed in the text of a `load-order.txt`: blank lines and lines
/// starting with `#` are skipped, and of a repeated name (in any case) the
/// first counts.
pub fn parse_order(text: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    text.trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter(|line| seen.insert(line.to_ascii_lowercase()))
        .map(str::to_owned)
        .collect()
}

fn order_text(dir: &Path) -> io::Result<String> {
    match fs::read(dir.join(ORDER_FILE)) {
        Ok(bytes) => Ok(String::from_utf8_lossy(&bytes).into_owned()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(String::new()),
        Err(error) => Err(error),
    }
}

/// The load order of `dir`; empty when there is no readable `load-order.txt`.
pub fn read_order(dir: &Path) -> Vec<String> {
    order_text(dir)
        .map(|text| parse_order(&text))
        .unwrap_or_default()
}

/// Sorts `files` into load order: those listed in `order` first, as listed,
/// then the rest by path. Listed names with no file are ignored.
pub fn apply_order(order: &[String], files: &mut [PathBuf]) {
    files.sort();
    if order.is_empty() {
        return;
    }
    // Stable, so unlisted files stay sorted by path.
    files.sort_by_key(|path| {
        let name = file_name(path);
        order
            .iter()
            .position(|listed| same_name(listed, &name))
            .unwrap_or(usize::MAX)
    });
}

/// The mods of `dir`: the enabled ones in load order, then the disabled ones.
pub fn list(dir: &Path) -> io::Result<Vec<ModEntry>> {
    let mut enabled = mod_files(dir)?;
    apply_order(&read_order(dir), &mut enabled);
    let mut disabled = mod_files(&dir.join(DISABLED_DIR))?;
    disabled.sort();
    let entry = |path: PathBuf, position: Option<usize>| {
        mod_kind(&path).map(|kind| ModEntry {
            name: file_name(&path),
            kind,
            size: fs::metadata(&path).map_or(0, |m| m.len()),
            enabled: position.is_some(),
            position,
            path,
        })
    };
    Ok(enabled
        .into_iter()
        .enumerate()
        .filter_map(|(index, path)| entry(path, Some(index + 1)))
        .chain(disabled.into_iter().filter_map(|path| entry(path, None)))
        .collect())
}

/// When a mod loads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Turn {
    /// Before the game is there, ahead of all others ([`needs_early`]).
    Early,
    /// In the load order.
    Ordered,
    /// The plugin host of this file name loads it, once it has loaded itself.
    LeftTo(String),
    /// An archive: it loads nothing, the game reads it in place of its own.
    None,
}

/// A mod in the folder, on or off.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub id: String,
    /// The file name.
    pub name: String,
    pub kind: ModKind,
    /// An archive's place in the game's folder.
    pub place: Option<String>,
    pub path: PathBuf,
    pub size: u64,
    pub enabled: bool,
    pub turn: Turn,
}

/// Whether the mod file `name` has to be loaded before the title is mapped and the device made. By
/// its name: a stand-in for a DLL of Windows (`of_windows`) or one of the libraries that act on how
/// the device or the upscalers are made. Or because `listed` (the folder's [`EARLY_FILE`]) says so.
pub fn needs_early(name: &str, of_windows: impl Fn(&str) -> bool, listed: &[String]) -> bool {
    let name = name.to_ascii_lowercase();
    ["xinput", "nvngx"]
        .iter()
        .any(|start| name.starts_with(start))
        || ["mfgunlocker.dll", "reshade64.dll"].contains(&name.as_str())
        || listed
            .iter()
            .any(|l| l == "*" || l.eq_ignore_ascii_case(&name))
        || of_windows(&name)
}

/// Whether Windows has a DLL of this name.
pub fn is_windows_dll(name: &str) -> bool {
    std::env::var_os("SystemRoot")
        .is_some_and(|dir| Path::new(&dir).join("System32").join(name).is_file())
}

/// The names in the [`EARLY_FILE`] of `dir`.
pub fn read_early(dir: &Path) -> Vec<String> {
    parse_order(&fs::read_to_string(dir.join(EARLY_FILE)).unwrap_or_default())
}

/// Every mod of `dir` in the order they load in, those that are off in the
/// places they would have; then the archives. Of a mod that is there twice, on
/// and off, the one that is on.
pub fn installed(dir: &Path, of_windows: impl Fn(&str) -> bool) -> io::Result<Vec<Installed>> {
    let off_dir = dir.join(DISABLED_DIR);
    let mut mods: Vec<Installed> = Vec::new();
    for (folder, enabled) in [(dir, true), (off_dir.as_path(), false)] {
        for path in mod_files(folder)? {
            let name = file_name(&path);
            let Some(kind) = mod_kind(&path) else {
                continue;
            };
            if !mods.iter().any(|m| same_name(&m.name, &name)) {
                let size = size_of(&path);
                let id = name.clone();
                let turn = Turn::Ordered;
                mods.push(Installed {
                    id,
                    name,
                    kind,
                    place: None,
                    path,
                    size,
                    enabled,
                    turn,
                });
            }
        }
    }
    let (order, early) = (read_order(dir), read_early(dir));
    let listed = |name: &str| {
        order
            .iter()
            .position(|l| same_name(l, name))
            .unwrap_or(usize::MAX)
    };
    mods.sort_by_cached_key(|m| (listed(&m.name), m.name.clone()));
    let is_host = |name: &str| ASI_HOSTS.iter().any(|host| same_name(host, name));
    let host = mods
        .iter()
        .find(|m| m.enabled && is_host(&m.name))
        .map(|m| m.name.clone());
    for m in &mut mods {
        m.turn = match &host {
            Some(host) if m.kind == ModKind::Asi => Turn::LeftTo(host.clone()),
            _ if needs_early(&m.name, &of_windows, &early) => Turn::Early,
            _ => Turn::Ordered,
        };
    }
    mods.sort_by_key(|m| match m.turn {
        Turn::Early => 0,
        Turn::Ordered | Turn::None => 1,
        Turn::LeftTo(_) => 2,
    });

    let mut archives: Vec<Installed> = Vec::new();
    for (folder, enabled) in [(dir, true), (off_dir.as_path(), false)] {
        for (place, path) in archives_in(&folder.join(ARCHIVES_DIR))? {
            let id = archive_id(&place);
            if !archives.iter().any(|a| same_name(&a.id, &id)) {
                let (name, size) = (file_name(&path), size_of(&path));
                let (kind, turn) = (ModKind::Rpf, Turn::None);
                let place = Some(place);
                archives.push(Installed {
                    id,
                    name,
                    kind,
                    place,
                    path,
                    size,
                    enabled,
                    turn,
                });
            }
        }
    }
    archives.sort_by_cached_key(|a| a.id.to_lowercase());
    mods.append(&mut archives);
    Ok(mods)
}

/// A mod that was removed and can be put back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Removed {
    /// Its path below `removed\`.
    pub id: String,
    pub name: String,
    pub kind: ModKind,
    pub place: Option<String>,
    pub path: PathBuf,
    pub size: u64,
    /// When the file was last changed, in seconds since 1970 (moving it did not).
    pub changed: u64,
}

/// The removed mods, by name.
pub fn removed(dir: &Path) -> io::Result<Vec<Removed>> {
    let top = dir.join(REMOVED_DIR);
    let mut found = Vec::new();
    for slot in slots(&top)? {
        let mods = mod_files(&slot)?.into_iter().map(|path| (None, path));
        let archives = archives_in(&slot.join(ARCHIVES_DIR))?;
        for (place, path) in mods.chain(archives.into_iter().map(|(p, path)| (Some(p), path))) {
            let (Ok(id), Some(kind)) = (path.strip_prefix(&top), file_kind(&path)) else {
                continue;
            };
            let changed = fs::metadata(&path)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_secs());
            let id = id.to_string_lossy().into_owned();
            let (name, size) = (file_name(&path), size_of(&path));
            found.push(Removed {
                id,
                name,
                kind,
                place,
                path,
                size,
                changed,
            });
        }
    }
    found.sort_by_cached_key(|r| (r.name.to_lowercase(), r.id.clone()));
    Ok(found)
}

/// `removed\` and its numbered folders.
fn slots(top: &Path) -> io::Result<Vec<PathBuf>> {
    let entries = match fs::read_dir(top) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut numbers: Vec<u32> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| e.file_name().to_str()?.parse().ok())
        .collect();
    numbers.sort_unstable();
    let numbered = numbers.into_iter().map(|n| top.join(n.to_string()));
    Ok(std::iter::once(top.to_owned()).chain(numbered).collect())
}

/// Moves a mod between `mods\` and `mods\disabled\`, its settings with it.
/// Does nothing when it is already where it should be. Settings another mod of
/// the same name still needs stay, and none take the place of others.
pub fn set_enabled(dir: &Path, id: &str, enabled: bool) -> io::Result<()> {
    check_writable(dir)?;
    check_id(id)?;
    let disabled = dir.join(DISABLED_DIR);
    let (from, to) = if enabled {
        (disabled.as_path(), dir)
    } else {
        (dir, disabled.as_path())
    };
    match (find(from, id)?, find(to, id)?) {
        (Some(_), Some(_)) => Err(fail(
            ErrorKind::AlreadyExists,
            format!("{id} is both enabled and disabled; remove it, then add the copy you want"),
        )),
        (Some(source), None) => {
            let settings = settings_of(&source)?.filter(|ini| {
                // Off: a mod that stays on may read them. On: they are needed there.
                (enabled || !shared(&source, &[from])) && !to.join(file_name(ini)).exists()
            });
            let mut moves = Moves::default();
            moves.go(&source, &carried(&source, from, to))?;
            if let Some(ini) = settings {
                moves.go(&ini, &carried(&ini, from, to))?;
            }
            moves.keep();
            Ok(())
        }
        (None, Some(_)) => Ok(()),
        (None, None) => Err(not_found(id)),
    }
}

/// Copies the `.dll` or `.asi` file `source` into `mods\`, enabled. A mod of
/// the same name, enabled or disabled, is only replaced when `overwrite` is
/// set (else [`ErrorKind::AlreadyExists`]), and then moves to `removed\`.
pub fn add(dir: &Path, source: &Path, overwrite: bool) -> io::Result<PathBuf> {
    check_writable(dir)?;
    let name = source.file_name().and_then(OsStr::to_str).ok_or_else(|| {
        fail(
            ErrorKind::InvalidInput,
            format!("{} is not a mod file", source.display()),
        )
    })?;
    check_name(name)?;
    if !source.is_file() {
        return Err(fail(
            ErrorKind::NotFound,
            format!("{} is not a file", source.display()),
        ));
    }
    let disabled = dir.join(DISABLED_DIR);
    let existing: Vec<PathBuf> = [find(dir, name)?, find(&disabled, name)?]
        .into_iter()
        .flatten()
        .collect();
    if existing
        .iter()
        .any(|installed| same_file(installed, source))
    {
        return Err(fail(
            ErrorKind::InvalidInput,
            format!("{name} is that file already; use enable or disable"),
        ));
    }
    if !existing.is_empty() && !overwrite {
        return Err(fail(
            ErrorKind::AlreadyExists,
            format!("{name} is already installed"),
        ));
    }
    fs::create_dir_all(dir)?;
    // Copy first, under a name that is not loaded, so that a failed copy
    // leaves the installed mod as it was.
    let part = dir.join(format!("{name}.part"));
    let target = dir.join(name);
    check_not_link(&part)?;
    let copied = fs::copy(source, &part).and_then(|_| {
        let mut moves = Moves::default();
        install(&mut moves, dir, name, &part, dir)?;
        moves.keep();
        Ok(())
    });
    if let Err(error) = copied {
        let _ = fs::remove_file(&part);
        return Err(error);
    }
    Ok(target)
}

/// Moves the file `from` to its place as the mod `id` in `home` (`mods\` or
/// `disabled\`). One that is there, on or off, moves to `removed\`; its
/// settings stay, and come along when the new one goes to the other folder.
fn install(moves: &mut Moves, dir: &Path, id: &str, from: &Path, home: &Path) -> io::Result<()> {
    let disabled = dir.join(DISABLED_DIR);
    for folder in [dir, disabled.as_path()] {
        let Some(old) = find(folder, id)? else {
            continue;
        };
        let settings = settings_of(&old)?;
        to_removed(moves, dir, folder, &old, None)?;
        if let Some(ini) = settings.filter(|_| folder != home) {
            let there = carried(&ini, folder, home);
            if !there.exists() && !shared(&old, &[folder]) {
                moves.go(&ini, &there)?;
            }
        }
    }
    moves.go(from, &home.join(id))
}

/// Removes a mod by moving it (both copies, should there be two) and its
/// settings to `removed\`. Returns what it is there ([`Removed::id`]).
pub fn remove(dir: &Path, id: &str) -> io::Result<String> {
    check_writable(dir)?;
    check_id(id)?;
    let disabled = dir.join(DISABLED_DIR);
    let mut moves = Moves::default();
    let mut gone = None;
    for folder in [dir, disabled.as_path()] {
        let Some(path) = find(folder, id)? else {
            continue;
        };
        let settings = settings_of(&path)?.filter(|_| !shared(&path, &[dir, &disabled]));
        let now = to_removed(&mut moves, dir, folder, &path, settings.as_deref())?;
        gone.get_or_insert(now);
    }
    let gone = gone.ok_or_else(|| not_found(id))?;
    moves.keep();
    Ok(gone)
}

/// Puts an enabled mod at `position` (from 1; past the end means last) and
/// writes `load-order.txt`. Comment lines move to the top; names it listed for
/// mods that are not enabled now keep their place after the name before them.
pub fn set_position(dir: &Path, name: &str, position: usize) -> io::Result<()> {
    check_writable(dir)?;
    check_name(name)?;
    if position == 0 {
        return Err(fail(ErrorKind::InvalidInput, "positions start at 1".into()));
    }
    let text = order_text(dir)?;
    let old_order = parse_order(&text);
    let mut files = mod_files(dir)?;
    apply_order(&old_order, &mut files);
    let mut names: Vec<String> = files.iter().map(|path| file_name(path)).collect();
    let from = names
        .iter()
        .position(|n| same_name(n, name))
        .ok_or_else(|| fail(ErrorKind::NotFound, format!("{name} is not an enabled mod")))?;
    let moved = names.remove(from);
    if !can_be_listed(&moved) {
        return Err(fail(
            ErrorKind::InvalidInput,
            format!("{moved}: a name starting with # or a space cannot be listed; rename it"),
        ));
    }
    names.insert((position - 1).min(names.len()), moved);
    write_order(dir, &text, old_order, names)
}

/// Writes the whole load order: `ids` as given, of mods that are on or off. A
/// name it listed that is not among them keeps its place after the name before
/// it, and a mod that is not given comes last. A name that cannot be listed (it
/// starts with # or a space) is left out, and loads after the others.
pub fn set_order(dir: &Path, ids: &[String]) -> io::Result<()> {
    check_writable(dir)?;
    let text = order_text(dir)?;
    let mut there: Vec<String> = Vec::new();
    for path in mod_files(dir)?
        .iter()
        .chain(&mod_files(&dir.join(DISABLED_DIR))?)
    {
        let name = file_name(path);
        if !there.iter().any(|n| same_name(n, &name)) {
            there.push(name);
        }
    }
    let mut names: Vec<String> = Vec::new();
    for id in ids {
        check_name(id)?;
        let name = there
            .iter()
            .find(|n| same_name(n, id))
            .ok_or_else(|| not_found(id))?;
        if names.iter().any(|n| same_name(n, name)) {
            return Err(fail(
                ErrorKind::InvalidInput,
                format!("{name} is given twice"),
            ));
        }
        names.push(name.clone());
    }
    names.retain(|name| can_be_listed(name));
    write_order(dir, &text, parse_order(&text), names)
}

fn can_be_listed(name: &str) -> bool {
    !name.starts_with('#') && name == name.trim()
}

/// Writes `names` as the load order, with the comments and the other names of
/// the old one.
fn write_order(
    dir: &Path,
    text: &str,
    old_order: Vec<String>,
    mut names: Vec<String>,
) -> io::Result<()> {
    let mut previous: Option<usize> = None;
    for old in old_order {
        match names.iter().position(|n| same_name(n, &old)) {
            Some(index) => previous = Some(index),
            None => {
                let index = previous.map_or(0, |i| i + 1);
                names.insert(index, old);
                previous = Some(index);
            }
        }
    }

    let mut lines: Vec<&str> = text
        .trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with('#'))
        .collect();
    if lines.is_empty() {
        lines.push(ORDER_HEADER);
    }
    lines.extend(names.iter().map(String::as_str));
    let part = dir.join(format!("{ORDER_FILE}.part"));
    check_not_link(&part)?;
    fs::write(&part, lines.join("\r\n") + "\r\n")?;
    fs::rename(&part, dir.join(ORDER_FILE))
}

/// Turns all mods off or back on, with the marker file.
pub fn set_all_off(dir: &Path, off: bool) -> io::Result<()> {
    check_writable(dir)?;
    let marker = dir.join(OFF_MARKER);
    if off {
        fs::create_dir_all(dir)?;
        check_not_link(&marker)?;
        fs::write(marker, OFF_TEXT)
    } else {
        match fs::remove_file(marker) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }
}

pub fn is_all_off(dir: &Path) -> bool {
    dir.join(OFF_MARKER).exists()
}

fn fail(kind: ErrorKind, message: String) -> io::Error {
    io::Error::new(kind, message)
}

fn not_found(name: &str) -> io::Error {
    fail(ErrorKind::NotFound, format!("there is no mod named {name}"))
}

fn size_of(path: &Path) -> u64 {
    fs::metadata(path).map_or(0, |m| m.len())
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn same_name(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// The id of the archive at `place`.
fn archive_id(place: &str) -> String {
    format!("{ARCHIVES_DIR}\\{place}")
}

/// The place an archive's id names.
fn archive_place(id: &str) -> Option<&str> {
    let (folder, place) = id.split_once('\\')?;
    folder.eq_ignore_ascii_case(ARCHIVES_DIR).then_some(place)
}

/// An id is a mod's file name, or an archive's: that one is only looked for
/// among the archives there are, so any text will do.
fn check_id(id: &str) -> io::Result<()> {
    if archive_place(id).is_some() {
        Ok(())
    } else {
        check_name(id)
    }
}

/// Every operation takes a bare `.dll` or `.asi` file name, so that none can
/// reach outside the mods folder, and not one Windows takes for a device.
fn check_name(name: &str) -> io::Result<()> {
    let path = Path::new(name);
    let bare = !name.contains(['/', '\\', ':']) && path.file_name() == Some(OsStr::new(name));
    if bare && mod_kind(path).is_some() && !windows_reserved(name) {
        Ok(())
    } else {
        Err(fail(
            ErrorKind::InvalidInput,
            format!("{name} is not a mod file name (a .dll or .asi file, without folders)"),
        ))
    }
}

/// A name Windows does not treat as an ordinary file name: a device (`CON`,
/// `NUL`, `COM1`, `LPT²` and so on, in any case, whatever follows the first
/// dot) or one ending in a dot or a space.
fn windows_reserved(name: &str) -> bool {
    if name.ends_with(['.', ' ']) {
        return true;
    }
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end_matches(' ')
        .to_ascii_uppercase();
    let numbered = |prefix: &str| {
        stem.strip_prefix(prefix).is_some_and(|digit| {
            let mut chars = digit.chars();
            matches!(
                (chars.next(), chars.next()),
                (Some('0'..='9' | '\u{b9}' | '\u{b2}' | '\u{b3}'), None)
            )
        })
    };
    matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || numbered("COM")
        || numbered("LPT")
}

/// The mod or archive of `folder` that `id` names, in any case.
fn find(folder: &Path, id: &str) -> io::Result<Option<PathBuf>> {
    if let Some(place) = archive_place(id) {
        let archives = archives_in(&folder.join(ARCHIVES_DIR))?;
        return Ok(archives
            .into_iter()
            .find(|(p, _)| same_name(p, place))
            .map(|(_, path)| path));
    }
    Ok(mod_files(folder)?
        .into_iter()
        .find(|path| same_name(&file_name(path), id)))
}

/// Where the file `path` of `from` is in `to`.
fn carried(path: &Path, from: &Path, to: &Path) -> PathBuf {
    path.strip_prefix(from)
        .map_or_else(|_| to.join(file_name(path)), |inside| to.join(inside))
}

fn stem(path: &Path) -> String {
    path.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The settings of the native mod `path`: the `.ini` of its name beside it.
fn settings_of(path: &Path) -> io::Result<Option<PathBuf>> {
    let (Some(folder), Some(_)) = (path.parent(), mod_kind(path)) else {
        return Ok(None);
    };
    let wanted = format!("{}.ini", stem(path));
    Ok(fs::read_dir(folder)?
        .flatten()
        .map(|entry| entry.path())
        .find(|p| same_name(&file_name(p), &wanted) && p.is_file()))
}

/// Whether another mod in `folders` has the name of `path` before the dot, and
/// so the same settings.
fn shared(path: &Path, folders: &[&Path]) -> bool {
    let name = file_name(path);
    folders
        .iter()
        .flat_map(|folder| mod_files(folder).unwrap_or_default())
        .any(|p| same_name(&stem(&p), &stem(path)) && !same_name(&file_name(&p), &name))
}

fn same_file(a: &Path, b: &Path) -> bool {
    matches!((fs::canonicalize(a), fs::canonicalize(b)), (Ok(a), Ok(b)) if a == b)
}

/// Moves the mod `path` of `folder`, and `settings` with it, into `removed\`,
/// or its first numbered folder where neither would take the place of an
/// earlier one. Returns what it is there.
fn to_removed(
    moves: &mut Moves,
    dir: &Path,
    folder: &Path,
    path: &Path,
    settings: Option<&Path>,
) -> io::Result<String> {
    let top = dir.join(REMOVED_DIR);
    let files: Vec<&Path> = std::iter::once(path).chain(settings).collect();
    let free = |slot: &Path| {
        files
            .iter()
            .all(|file| carried(file, folder, slot).symlink_metadata().is_err())
    };
    let mut slot = top.clone();
    let mut number = 2;
    while !free(&slot) {
        slot = top.join(number.to_string());
        number += 1;
    }
    for file in &files {
        moves.go(file, &carried(file, folder, &slot))?;
    }
    let now = carried(path, folder, &slot);
    Ok(now
        .strip_prefix(&top)
        .unwrap_or(&now)
        .to_string_lossy()
        .into_owned())
}

#[cfg(test)]
mod plan_tests;
#[cfg(test)]
mod tests;
