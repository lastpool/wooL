//! What would change, worked out first and then carried out as it was said.
//!
//! A plan is made from files and ZIPs from anywhere ([`plan_add`]) or from a
//! removed mod ([`plan_put_back`]); making it writes nothing. Carrying it out
//! works it out once more and stops when anything is not as it was told: a mod
//! added since, a ZIP that is another file now. Then every new file is written
//! to a folder of its own beside the mods, checked, and only when all are good
//! moved to its place. On any error everything is as it was.
//!
//! Of a ZIP only mods are taken (`.dll`, `.asi`, `.rpf`, and the `.ini` beside
//! a mod that has its name); the rest of it is said and left out. Nothing is
//! ever run or opened.

use std::collections::HashSet;
use std::fmt;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::moves::Moves;
use crate::zip::{Entry, Zip, ZipFault};
use crate::{DISABLED_DIR, ModKind};

/// What happens at a file's place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    /// Nothing is there yet.
    New,
    /// It takes the place of one that is there, which moves to `removed\`.
    Swap,
    /// Settings that are there already stay, and these are not taken.
    Keep,
}

/// One file of a [`Plan`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// The file name.
    pub name: String,
    pub kind: ModKind,
    pub size: u64,
    /// An archive's place in the game's folder.
    pub place: Option<String>,
    pub what: What,
}

impl Item {
    fn id(&self) -> String {
        self.place
            .as_deref()
            .map_or_else(|| self.name.clone(), crate::archive_id)
    }
}

/// Where a file comes from, and what tells whether it is still the same one.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Source {
    File {
        path: PathBuf,
        size: u64,
        changed: Option<SystemTime>,
    },
    Packed {
        zip: usize,
        entry: Entry,
    },
}

/// What was asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Asked {
    Add {
        files: Vec<PathBuf>,
        game: Option<PathBuf>,
    },
    PutBack(String),
}

/// What would change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    dir: PathBuf,
    asked: Asked,
    /// Each mod, and after it its settings.
    pub items: Vec<Item>,
    /// Where each item comes from.
    sources: Vec<Source>,
    /// The names of the files that are not taken.
    pub left_out: Vec<String>,
}

/// Why there is no plan, or it was not carried out. Nothing was changed.
#[derive(Debug)]
pub enum Refused {
    /// No mod among the files.
    NoMod,
    /// No mod in the ZIP.
    NoModInZip,
    Zip(ZipFault),
    /// Two of the files are for this one place.
    Twice(String),
    /// A mod of this name could not be listed or found again.
    Name(String),
    /// This is the installed file itself.
    Itself(String),
    /// An archive, and where the game is is not known.
    NoGame,
    /// The game has no archive of this name.
    NotTheGames(String),
    /// The game has more than one archive of this name, and nothing says which.
    WhichOne(String),
    /// Something is not as it was when the plan was made.
    Changed,
    Io(io::Error),
}

impl From<io::Error> for Refused {
    fn from(error: io::Error) -> Self {
        Refused::Io(error)
    }
}

impl From<ZipFault> for Refused {
    fn from(fault: ZipFault) -> Self {
        match fault {
            ZipFault::Io(error) => Refused::Io(error),
            ZipFault::Twice(name) => Refused::Twice(name),
            other => Refused::Zip(other),
        }
    }
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refused::NoMod => write!(f, "there is no mod among the files"),
            Refused::NoModInZip => write!(f, "there is no mod in the ZIP"),
            Refused::Zip(ZipFault::Unsafe(name)) => write!(f, "the ZIP has an unsafe name: {name}"),
            Refused::Zip(ZipFault::Locked) => write!(f, "the ZIP needs a password"),
            Refused::Zip(ZipFault::TooLarge) => write!(f, "the ZIP is too large"),
            Refused::Zip(_) => write!(f, "the ZIP cannot be read"),
            Refused::Twice(name) => write!(f, "two files are for the place of {name}"),
            Refused::Name(name) => write!(f, "{name} is not a name for a mod"),
            Refused::Itself(name) => write!(f, "{name} is that file already"),
            Refused::NoGame => write!(f, "the game folder is not known"),
            Refused::NotTheGames(name) => write!(f, "the game has no {name}"),
            Refused::WhichOne(name) => write!(f, "the game has more than one {name}"),
            Refused::Changed => write!(f, "something changed since the plan was made"),
            Refused::Io(error) => error.fmt(f),
        }
    }
}

/// The game's archives, looked for once and only when one is asked for.
struct Game<'a> {
    dir: Option<&'a Path>,
    archives: Option<Vec<String>>,
}

impl Game<'_> {
    /// The place of the archive whose path, from anywhere, is `parts`: the
    /// longest end of it the game has, or else the game's only one of its name.
    fn place(&mut self, parts: &[String]) -> Result<String, Refused> {
        let dir = self.dir.ok_or(Refused::NoGame)?;
        let name = parts.last().cloned().unwrap_or_default();
        for start in 0..parts.len().saturating_sub(1) {
            let place: PathBuf = parts[start..].iter().collect();
            if dir.join(&place).is_file() {
                return Ok(place.to_string_lossy().into_owned());
            }
        }
        if self.archives.is_none() {
            let found = crate::archives_in(dir)?
                .into_iter()
                .map(|(place, _)| place)
                .collect();
            self.archives = Some(found);
        }
        let of_that_name = |place: &&String| {
            place
                .rsplit('\\')
                .next()
                .is_some_and(|last| crate::same_name(last, &name))
        };
        let mut found = self.archives.iter().flatten().filter(of_that_name);
        match (found.next(), found.next()) {
            (Some(place), None) => Ok(place.clone()),
            (Some(_), Some(_)) => Err(Refused::WhichOne(name)),
            _ => Err(Refused::NotTheGames(name)),
        }
    }
}

/// A file found, before it is known what it is for.
struct Found {
    parts: Vec<String>,
    kind: ModKind,
    size: u64,
    /// A name that is text, packed in a way that is read.
    usable: bool,
    source: Source,
}

impl Found {
    fn name(&self) -> &str {
        self.parts.last().map_or("", String::as_str)
    }

    /// Whether `ini` holds the settings of this mod: beside it, by its name.
    fn owns(&self, ini: &Found) -> bool {
        let stem = |f: &Found| crate::stem(Path::new(f.name()));
        self.parts.len() == ini.parts.len()
            && self.parts[..self.parts.len() - 1] == ini.parts[..ini.parts.len() - 1]
            && crate::same_name(&stem(self), &stem(ini))
    }
}

/// What the files hold, and what of them is no part of a mod.
fn look(files: &[PathBuf]) -> Result<(Vec<Found>, Vec<String>, Vec<Zip>), Refused> {
    let (mut found, mut left_out, mut zips) = (Vec::new(), Vec::new(), Vec::new());
    for path in files {
        let name = crate::file_name(path);
        let meta = fs::metadata(path)?;
        if meta.is_file()
            && path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("zip"))
        {
            let zip = Zip::open(path)?;
            for entry in &zip.entries {
                // A Mac's own notes beside every file.
                if entry.parts[0].eq_ignore_ascii_case("__MACOSX") {
                    continue;
                }
                match crate::file_kind(Path::new(entry.name())) {
                    Some(kind) => found.push(Found {
                        parts: entry.parts.clone(),
                        kind,
                        size: entry.size,
                        usable: entry.usable,
                        source: Source::Packed {
                            zip: zips.len(),
                            entry: entry.clone(),
                        },
                    }),
                    None => left_out.push(entry.name().to_owned()),
                }
            }
            zips.push(zip);
            continue;
        }
        match crate::file_kind(path).filter(|_| meta.is_file()) {
            Some(kind) => {
                let parts = path.components().filter_map(|c| match c {
                    Component::Normal(part) => Some(part.to_string_lossy().into_owned()),
                    _ => None,
                });
                found.push(Found {
                    parts: parts.collect(),
                    kind,
                    size: meta.len(),
                    usable: true,
                    source: Source::File {
                        path: path.clone(),
                        size: meta.len(),
                        changed: meta.modified().ok(),
                    },
                });
            }
            None => left_out.push(name),
        }
    }
    Ok((found, left_out, zips))
}

/// What adding `files` (mods, their settings, ZIPs) would change. `game` is the
/// game's folder, where archives have their places; it is only looked into.
pub fn plan_add(dir: &Path, game: Option<&Path>, files: &[PathBuf]) -> Result<Plan, Refused> {
    Ok(add(dir, game, files)?.0)
}

fn add(dir: &Path, game: Option<&Path>, files: &[PathBuf]) -> Result<(Plan, Vec<Zip>), Refused> {
    crate::check_writable(dir)?;
    let (found, mut left_out, zips) = look(files)?;
    let disabled = dir.join(DISABLED_DIR);
    let there = |id: &str| -> io::Result<Option<PathBuf>> {
        Ok(crate::find(dir, id)?.or(crate::find(&disabled, id)?))
    };
    let mut games = Game {
        dir: game,
        archives: None,
    };
    let (mut items, mut sources) = (Vec::new(), Vec::new());
    let mut places = HashSet::new();
    let mut settings_taken = HashSet::new();
    for one in found.iter().filter(|f| f.kind != ModKind::Ini) {
        let name = one.name().to_owned();
        if !one.usable {
            return Err(Refused::Zip(ZipFault::Unreadable));
        }
        let place = match one.kind {
            ModKind::Rpf => Some(games.place(&one.parts)?),
            _ if crate::check_name(&name).is_err() || !crate::can_be_listed(&name) => {
                return Err(Refused::Name(name));
            }
            _ => None,
        };
        let mut item = Item {
            name,
            kind: one.kind,
            size: one.size,
            place,
            what: What::New,
        };
        let old = there(&item.id())?;
        if let (Some(old), Source::File { path, .. }) = (&old, &one.source)
            && crate::same_file(old, path)
        {
            return Err(Refused::Itself(item.name));
        }
        if old.is_some() {
            item.what = What::Swap;
        }
        if !places.insert(item.id().to_lowercase()) {
            return Err(Refused::Twice(item.name));
        }
        items.push(item);
        sources.push(one.source.clone());

        let native = one.kind != ModKind::Rpf;
        for (at, ini) in found.iter().enumerate() {
            if !native || ini.kind != ModKind::Ini || !one.owns(ini) || !settings_taken.insert(at) {
                continue;
            }
            let name = ini.name().to_owned();
            if !ini.usable {
                return Err(Refused::Zip(ZipFault::Unreadable));
            }
            if !places.insert(name.to_lowercase()) {
                return Err(Refused::Twice(name));
            }
            let kept = [dir, disabled.as_path()]
                .iter()
                .any(|folder| folder.join(&name).exists());
            let what = if kept { What::Keep } else { What::New };
            items.push(Item {
                name,
                kind: ModKind::Ini,
                size: ini.size,
                place: None,
                what,
            });
            sources.push(ini.source.clone());
        }
    }
    if items.is_empty() {
        return Err(if zips.is_empty() {
            Refused::NoMod
        } else {
            Refused::NoModInZip
        });
    }
    let unowned = found.iter().enumerate();
    left_out.extend(
        unowned
            .filter(|(at, f)| f.kind == ModKind::Ini && !settings_taken.contains(at))
            .map(|(_, f)| f.name().to_owned()),
    );
    let asked = Asked::Add {
        files: files.to_vec(),
        game: game.map(Path::to_owned),
    };
    Ok((
        Plan {
            dir: dir.to_owned(),
            asked,
            items,
            sources,
            left_out,
        },
        zips,
    ))
}

/// What putting back the removed mod `id` ([`crate::Removed::id`]) would
/// change. Settings that were removed with it take their place again too.
pub fn plan_put_back(dir: &Path, id: &str) -> Result<Plan, Refused> {
    crate::check_writable(dir)?;
    let disabled = dir.join(DISABLED_DIR);
    let gone = crate::removed(dir)?
        .into_iter()
        .find(|r| r.id == id)
        .ok_or_else(|| crate::not_found(id))?;
    let source = |path: &Path| -> io::Result<Source> {
        let meta = fs::metadata(path)?;
        Ok(Source::File {
            path: path.to_owned(),
            size: meta.len(),
            changed: meta.modified().ok(),
        })
    };
    let mut item = Item {
        name: gone.name.clone(),
        kind: gone.kind,
        size: gone.size,
        place: gone.place.clone(),
        what: What::New,
    };
    if crate::find(dir, &item.id())?
        .or(crate::find(&disabled, &item.id())?)
        .is_some()
    {
        item.what = What::Swap;
    }
    let (mut items, mut sources) = (vec![item], vec![source(&gone.path)?]);
    if let Some(ini) = crate::settings_of(&gone.path)? {
        let name = crate::file_name(&ini);
        let old = [dir, disabled.as_path()]
            .map(|f| f.join(&name))
            .into_iter()
            .find(|p| p.exists());
        // Settings another mod uses too are not taken from it.
        let what = match old {
            None => What::New,
            Some(_) if crate::shared(&gone.path, &[dir, &disabled]) => What::Keep,
            Some(_) => What::Swap,
        };
        let size = crate::size_of(&ini);
        items.push(Item {
            name,
            kind: ModKind::Ini,
            size,
            place: None,
            what,
        });
        sources.push(source(&ini)?);
    }
    let asked = Asked::PutBack(id.to_owned());
    Ok(Plan {
        dir: dir.to_owned(),
        asked,
        items,
        sources,
        left_out: Vec::new(),
    })
}

impl Plan {
    /// The names of the files that were given.
    pub fn files(&self) -> Vec<String> {
        match &self.asked {
            Asked::Add { files, .. } => files.iter().map(|path| crate::file_name(path)).collect(),
            Asked::PutBack(_) => Vec::new(),
        }
    }

    /// Whether a mod that is there would be replaced.
    pub fn replaces(&self) -> bool {
        self.items.iter().any(|item| item.what == What::Swap)
    }

    /// Does what the plan says, the mods on or off. Returns their ids.
    pub fn carry_out(&self, enabled: bool) -> Result<Vec<String>, Refused> {
        let (now, mut zips) = match &self.asked {
            Asked::Add { files, game } => add(&self.dir, game.as_deref(), files)?,
            Asked::PutBack(id) => (plan_put_back(&self.dir, id)?, Vec::new()),
        };
        if now != *self {
            return Err(Refused::Changed);
        }
        match &self.asked {
            Asked::Add { .. } => self.bring_in(&mut zips, enabled)?,
            Asked::PutBack(_) => self.exchange(enabled)?,
        }
        let mods = self.items.iter().filter(|item| item.kind != ModKind::Ini);
        Ok(mods.map(Item::id).collect())
    }

    fn home(&self, enabled: bool) -> PathBuf {
        if enabled {
            self.dir.clone()
        } else {
            self.dir.join(DISABLED_DIR)
        }
    }

    /// Writes the new files beside the mods, checks them, and moves them in.
    fn bring_in(&self, zips: &mut [Zip], enabled: bool) -> Result<(), Refused> {
        let incoming = Incoming::new(&self.dir)?;
        let taken = || {
            let wanted = self.items.iter().zip(&self.sources).enumerate();
            wanted.filter(|(_, (item, _))| item.what != What::Keep)
        };
        for (n, (_, source)) in taken() {
            let to = incoming.file(n);
            match source {
                Source::File { path, size, .. } => {
                    if fs::copy(path, &to)? != *size {
                        return Err(Refused::Changed);
                    }
                }
                Source::Packed { zip, entry } => {
                    let zip = zips.get_mut(*zip).ok_or(Refused::Changed)?;
                    zip.unpack(entry, &to)?;
                }
            }
        }
        let home = self.home(enabled);
        let mut moves = Moves::default();
        for (n, (item, _)) in taken() {
            let from = incoming.file(n);
            if item.kind == ModKind::Ini {
                moves.go(&from, &home.join(&item.name))?;
            } else {
                crate::install(&mut moves, &self.dir, &item.id(), &from, &home)?;
            }
        }
        moves.keep();
        Ok(())
    }

    /// Moves the removed mod back; what is in its place goes to `removed\`.
    fn exchange(&self, enabled: bool) -> Result<(), Refused> {
        let home = self.home(enabled);
        let disabled = self.dir.join(DISABLED_DIR);
        let from = |n: usize| match &self.sources[n] {
            Source::File { path, .. } => Ok(path.clone()),
            Source::Packed { .. } => Err(Refused::Changed),
        };
        let mut moves = Moves::default();
        let settings = self.items.get(1).map(|item| (item, from(1)));
        // Settings that come back with it: the others go with the mod that goes.
        if let Some((ini, _)) = settings.as_ref().filter(|(ini, _)| ini.what == What::Swap) {
            for folder in [self.dir.as_path(), &disabled] {
                let old = crate::find(folder, &self.items[0].id())?;
                let there = folder.join(&ini.name);
                let there = Some(there).filter(|p| p.exists());
                match (old, there) {
                    (Some(old), there) => {
                        crate::to_removed(&mut moves, &self.dir, folder, &old, there.as_deref())?;
                    }
                    (None, Some(there)) => {
                        crate::to_removed(&mut moves, &self.dir, folder, &there, None)?;
                    }
                    (None, None) => {}
                }
            }
        }
        crate::install(&mut moves, &self.dir, &self.items[0].id(), &from(0)?, &home)?;
        if let Some((ini, from)) = settings.filter(|(ini, _)| ini.what != What::Keep) {
            moves.go(&from?, &home.join(&ini.name))?;
        }
        moves.keep();
        Ok(())
    }
}

/// A new folder for files that are not in their place yet, in the mods folder
/// (so on its drive) under a name nothing is loaded from. Gone when dropped.
struct Incoming {
    dir: PathBuf,
    /// The mods folder, where it was made for this.
    made: Option<PathBuf>,
}

const INCOMING: &str = "incoming-";
/// One this old was left by a launcher that was stopped in the middle.
const LEFT_BEHIND: Duration = Duration::from_secs(24 * 60 * 60);

impl Incoming {
    fn new(mods: &Path) -> io::Result<Incoming> {
        let made = (!mods.exists()).then(|| mods.to_owned());
        fs::create_dir_all(mods)?;
        Incoming::clear(mods);
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let dir = mods.join(format!("{INCOMING}{}-{now}", std::process::id()));
        fs::create_dir(&dir)?;
        Ok(Incoming { dir, made })
    }

    fn file(&self, n: usize) -> PathBuf {
        self.dir.join(n.to_string())
    }

    /// Whether this is the name of such a folder.
    fn is_name(name: &str) -> bool {
        let digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
        name.strip_prefix(INCOMING)
            .and_then(|rest| rest.split_once('-'))
            .is_some_and(|(id, time)| digits(id) && digits(time))
    }

    fn clear(mods: &Path) {
        for entry in fs::read_dir(mods).into_iter().flatten().flatten() {
            let old = entry
                .metadata()
                .and_then(|m| m.modified())
                .is_ok_and(|t| t.elapsed().is_ok_and(|age| age > LEFT_BEHIND));
            let ours = entry.file_name().to_str().is_some_and(Incoming::is_name)
                && entry.file_type().is_ok_and(|t| t.is_dir());
            if old && ours {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
    }
}

impl Drop for Incoming {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
        if let Some(mods) = &self.made {
            // Only when nothing came into it.
            let _ = fs::remove_dir(mods);
        }
    }
}

/// Whether an error is this crate's own refusal to write into the game folder
/// or through a link, not Windows' about rights.
pub fn is_wrong_place(error: &io::Error) -> bool {
    error.kind() == ErrorKind::PermissionDenied && error.raw_os_error().is_none()
}
