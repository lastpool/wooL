//! The list shipped with this release joined into the player's own.
//!
//! An update brings a new list beside `wool.exe`, with the creations that
//! came in since. A cache that has a list never saw it: the player waited for
//! each of them in the game again. Now each shipped list is joined once
//! ([`add_shipped_at`]): the records the player's lacks go behind its own, and
//! so do the drawn and quad mask keys. Nothing of the player's is taken away,
//! looked at with [`shippable`]'s eyes, or put in another order.
//!
//! Which lists were joined is kept by their content ([`JOINED_FILE`]). Reading
//! 57 MB for that at every start is spared by [`quick_id`].
//!
//! Each file is written whole beside the old one and renamed over it, the list
//! first, and [`JOINED_FILE`] last: whatever stops it, each file is the old one
//! or the new one, and the next time goes on from there. One process at a time
//! writes the list ([`claim`]).

use super::ship::{Files, Shippable, bodies, joined, refused, shippable};
use super::*;

/// The shipped lists that are in the player's, a line each: [`full_id`],
/// [`quick_id`].
const JOINED_FILE: &str = "first-start-joined.txt";
/// Read of the end of each file for [`quick_id`].
const TAIL: u64 = 256 << 10;

/// What [`add_shipped`] did.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Added {
    /// There was no list: the shipped one is it.
    First(Shippable),
    /// Joined into the player's.
    Joined(Joined),
}

/// How many of each the player's list lacked, and its records now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Joined {
    pub(crate) records: usize,
    pub(crate) drawn: usize,
    pub(crate) quads: usize,
    pub(crate) of: usize,
}

/// Joins the list shipped in `from` ([`ship_list`]) into the cache's, or puts
/// it there if there is none; what was done. `None` when it is in already, or
/// nothing is shipped.
pub(crate) fn add_shipped(from: &Path) -> io::Result<Option<Added>> {
    let Some(dir) = super::super::blobs::dir() else { return Ok(None) };
    if !from.join(FILE).is_file() {
        return Ok(None);
    }
    std::fs::create_dir_all(dir)?;
    // What a save of this process knew of the files is read again after it.
    let mut disk = DISK.lock().unwrap_or_else(|e| e.into_inner());
    if !claim(dir) {
        return Err(in_use());
    }
    let added = add_shipped_at(from, dir)?;
    if added.is_some() {
        *disk = None;
    }
    Ok(added)
}

pub(super) fn add_shipped_at(from: &Path, dir: &Path) -> io::Result<Option<Added>> {
    if !from.join(FILE).is_file() {
        return Ok(None);
    }
    let had = std::fs::metadata(dir.join(FILE)).is_ok_and(|m| m.len() > TAG.len() as u64);
    let quick = quick_id(from)?;
    // (Not with the list gone: then it is as new.)
    let known = if had { std::fs::read_to_string(dir.join(JOINED_FILE)).unwrap_or_default() } else { String::new() };
    let mut lines = known.lines().filter_map(|l| l.split_once(' '));
    if lines.clone().any(|(_, q)| q == quick) {
        return Ok(None);
    }
    let bytes = std::fs::read(from.join(FILE))?;
    let full = full_id(from, &bytes)?;
    let added = if lines.any(|(f, _)| f == full) {
        None
    } else {
        let new = joined(&[from])?;
        // For a player with a list, only a whole one: its records come again
        // with a mended file. For one with none, what can be read of it.
        let what = shippable(if had { &bytes } else { &new.bytes }).map_err(|why| refused(&from.join(FILE), &why))?;
        let joined = join(&new, dir)?;
        Some(if had { Added::Joined(joined) } else { Added::First(what) })
    };
    // Without it the next time looks again, and finds nothing to add.
    if let Err(e) = write_beside(&dir.join(JOINED_FILE), format!("{known}{full} {quick}\n").as_bytes()) {
        tracing::warn!(error = %e, "pipelines: that the shipped list is in could not be noted");
    }
    Ok(added)
}

/// Puts behind the files of `dir` what they lack of `new`.
fn join(new: &Files, dir: &Path) -> io::Result<Joined> {
    let path = dir.join(FILE);
    let mut list = match std::fs::read(&path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => TAG.to_vec(),
        read => read?,
    };
    if list.len() < TAG.len() {
        list = TAG.to_vec();
    }
    if !list.starts_with(TAG) {
        return Err(refused(&path, "not a list of this version"));
    }
    let mut out = Joined::default();
    let mut seen = HashSet::new();
    let whole = bodies(&list, |body| {
        out.of += 1;
        seen.extend(indexed_key(body).map(|key| Key::of(&key)));
    });
    // A record that a kill cut short is written over, as a run's save does.
    list.truncate(whole as usize);
    bodies(&new.bytes, |body| {
        if indexed_key(body).is_some_and(|key| seen.insert(Key::of(&key))) {
            list.extend_from_slice(&(body.len() as u32).to_le_bytes());
            list.extend_from_slice(body);
            out.records += 1;
        }
    });
    out.of += out.records;
    if out.records != 0 {
        write_beside(&path, &list)?;
    }
    drop(list);
    out.drawn = join_keys(&dir.join(DRAWN_FILE), &new.drawn)?;
    out.quads = join_keys(&dir.join(QUADS_FILE), &new.quads)?;
    Ok(out)
}

/// Puts the `keys` that the file at `path` lacks behind it; how many.
fn join_keys(path: &Path, keys: &[String]) -> io::Result<usize> {
    let mut text = match std::fs::read(path) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(e),
    };
    let has = read_key_lines(text.as_slice());
    let lacks: Vec<&String> = keys.iter().filter(|key| !has.contains(*key)).collect();
    if lacks.is_empty() {
        return Ok(0);
    }
    if text.last().is_some_and(|&last| last != b'\n') {
        text.push(b'\n');
    }
    for key in &lacks {
        text.extend_from_slice(key.as_bytes());
        text.push(b'\n');
    }
    write_beside(path, &text)?;
    Ok(lacks.len())
}

/// The file at `path` with `bytes`, whole or not at all.
fn write_beside(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut part = path.as_os_str().to_owned();
    part.push(".part");
    let written = std::fs::File::create(&part)
        .and_then(|mut file| file.write_all(bytes).and_then(|()| file.sync_data()))
        .and_then(|()| std::fs::rename(&part, path));
    if written.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    written
}

/// What the shipped list in `from` is, by all it holds.
fn full_id(from: &Path, list: &[u8]) -> io::Result<String> {
    let mut hash = blake3::Hasher::new();
    hash.update(&(list.len() as u64).to_le_bytes()).update(list);
    for file in [DRAWN_FILE, QUADS_FILE] {
        let bytes = match std::fs::read(from.join(file)) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Vec::new(),
            read => read?,
        };
        hash.update(&(bytes.len() as u64).to_le_bytes()).update(&bytes);
    }
    Ok(hash.finalize().to_hex().to_string())
}

/// What tells without reading it whole that the list in `from` is the one
/// looked at before: each file's length, time and end. Another date alone only
/// costs one look at the whole ([`full_id`]).
fn quick_id(from: &Path) -> io::Result<String> {
    let mut hash = blake3::Hasher::new();
    for name in [FILE, DRAWN_FILE, QUADS_FILE] {
        let mut file = match std::fs::File::open(from.join(name)) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                hash.update(b"none");
                continue;
            }
            file => file?,
        };
        let meta = file.metadata()?;
        let time = meta.modified()?.duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_nanos());
        hash.update(&meta.len().to_le_bytes()).update(&time.to_le_bytes());
        file.seek(SeekFrom::Start(meta.len().saturating_sub(TAIL)))?;
        let mut end = Vec::new();
        file.take(TAIL).read_to_end(&mut end)?;
        hash.update(&end);
    }
    Ok(hash.finalize().to_hex().to_string())
}

#[cfg(test)]
mod tests {
    use super::super::ship::tests::{Folder, body, records};
    use super::*;

    fn key(n: u8) -> String {
        format!("{n:x}").repeat(32)
    }

    fn all(dir: &Path) -> [Vec<u8>; 3] {
        [FILE, DRAWN_FILE, QUADS_FILE].map(|f| std::fs::read(dir.join(f)).unwrap())
    }

    fn joined_as(records: usize, drawn: usize, quads: usize, of: usize) -> Option<Added> {
        Some(Added::Joined(Joined { records, drawn, quads, of }))
    }

    /// A player's list with a record that would never be shipped, and one of
    /// its own; a shipped one with two that the player's lacks.
    fn both() -> (Folder, Folder) {
        let (from, dir) = (Folder::new("new"), Folder::new("own"));
        from.write(&[body(3, 9, 1), body(1, 9, 1), body(4, 9, 1)], &format!("{}\n{}\n", key(1), key(3)), &format!("{}\n", key(4)));
        dir.write(&[body(2, 0, 7), body(1, 9, 1)], &format!("{}\n{}", key(2), key(1)), "");
        (from, dir)
    }

    #[test]
    fn a_new_shipped_list_goes_behind_the_players_once() {
        let (from, dir) = both();
        assert!(shippable(&std::fs::read(dir.0.join(FILE)).unwrap()).is_err());
        let [own, ..] = all(&dir.0);
        let shipped = records(&from.0);
        assert_eq!(add_shipped_at(&from.0, &dir.0).unwrap(), joined_as(2, 1, 1, 4));
        let after = all(&dir.0);
        assert!(after[0].starts_with(&own), "the player's own, byte for byte and in its order");
        assert_eq!(records(&dir.0)[2..], [shipped[0].clone(), shipped[2].clone()]);
        assert_eq!(after[1], format!("{}\n{}\n{}\n", key(2), key(1), key(3)).into_bytes());
        assert_eq!(after[2], format!("{}\n", key(4)).into_bytes());
        assert_eq!(add_shipped_at(&from.0, &dir.0).unwrap(), None);
        // The next release's, and then the one before it again.
        let next = Folder::new("next");
        next.write(&[body(1, 9, 1), body(5, 9, 1)], "", "");
        assert_eq!(add_shipped_at(&next.0, &dir.0).unwrap(), joined_as(1, 0, 0, 5));
        assert_eq!(add_shipped_at(&from.0, &dir.0).unwrap(), None);
        assert_eq!(add_shipped_at(&next.0, &dir.0).unwrap(), None);
    }

    #[test]
    fn it_is_known_by_what_it_holds_and_not_by_its_date() {
        let (from, dir) = both();
        add_shipped_at(&from.0, &dir.0).unwrap();
        let at = |secs| std::time::UNIX_EPOCH + std::time::Duration::from_secs(secs);
        let date = |secs| {
            for name in [FILE, DRAWN_FILE, QUADS_FILE] {
                let file = std::fs::File::options().write(true).open(from.0.join(name)).unwrap();
                file.set_modified(at(secs)).unwrap();
            }
        };
        let texts = (format!("{}\n{}\n", key(1), key(3)), format!("{}\n", key(4)));
        let noted = || std::fs::read_to_string(dir.0.join(JOINED_FILE)).unwrap();
        date(1_700_000_000);
        assert_eq!(add_shipped_at(&from.0, &dir.0).unwrap(), None);
        assert_eq!(noted().lines().count(), 2, "looked at whole, and its date noted");
        assert_eq!(add_shipped_at(&from.0, &dir.0).unwrap(), None);
        assert_eq!(noted().lines().count(), 2);
        // Another list, of the same length and date.
        from.write(&[body(3, 9, 1), body(1, 9, 1), body(6, 9, 1)], &texts.0, &texts.1);
        date(1_700_000_000);
        assert_eq!(add_shipped_at(&from.0, &dir.0).unwrap(), joined_as(1, 0, 0, 5));
        // The list gone: all of it is new again, and the player's keys stay.
        std::fs::remove_file(dir.0.join(FILE)).unwrap();
        assert!(matches!(add_shipped_at(&from.0, &dir.0).unwrap(), Some(Added::First(_))));
        assert_eq!(records(&dir.0), records(&from.0));
        assert!(all(&dir.0)[1].starts_with(key(2).as_bytes()));
    }

    #[test]
    fn a_broken_shipped_file_changes_nothing() {
        for broken in [0, 1, 2, 3] {
            let (from, dir) = both();
            let list = std::fs::read(from.0.join(FILE)).unwrap();
            match broken {
                0 => std::fs::write(from.0.join(FILE), &list[..list.len() - 1]).unwrap(),
                1 => std::fs::write(from.0.join(FILE), b"something else").unwrap(),
                2 => std::fs::write(from.0.join(DRAWN_FILE), "no key\n").unwrap(),
                // Not what may be shipped.
                _ => {
                    from.write(&[body(3, 0, 1)], "", "");
                }
            }
            let before = all(&dir.0);
            assert!(add_shipped_at(&from.0, &dir.0).is_err(), "{broken}");
            assert_eq!(all(&dir.0), before, "{broken}");
            assert!(!dir.0.join(JOINED_FILE).exists(), "{broken}: a mended one is looked at");
        }
    }

    #[test]
    fn a_stop_in_the_middle_leaves_each_file_whole_and_the_next_time_ends_it() {
        // The second file cannot be written: a folder stands in its place.
        let (from, dir) = both();
        let part = dir.0.join(format!("{DRAWN_FILE}.part"));
        std::fs::create_dir(&part).unwrap();
        let before = all(&dir.0);
        assert!(add_shipped_at(&from.0, &dir.0).is_err());
        assert_eq!(all(&dir.0)[1..], before[1..]);
        assert_eq!(records(&dir.0).len(), 4);
        std::fs::remove_dir(&part).unwrap();
        // What a kill left of the write beside it is no harm either.
        std::fs::write(dir.0.join(format!("{FILE}.part")), b"half").unwrap();
        assert_eq!(add_shipped_at(&from.0, &dir.0).unwrap(), joined_as(0, 1, 1, 4));
        // The first cannot: the list is the old one.
        let (from, dir) = both();
        let before = all(&dir.0);
        std::fs::create_dir(dir.0.join(format!("{FILE}.part"))).unwrap();
        assert!(add_shipped_at(&from.0, &dir.0).is_err());
        assert_eq!(all(&dir.0), before);
    }

    #[test]
    fn a_players_list_cut_short_loses_only_the_record_cut() {
        let (from, dir) = both();
        let own = std::fs::read(dir.0.join(FILE)).unwrap();
        std::fs::write(dir.0.join(FILE), &own[..own.len() - 1]).unwrap();
        // (The one cut is among the shipped.)
        assert_eq!(add_shipped_at(&from.0, &dir.0).unwrap(), joined_as(3, 1, 1, 4));
        // One that this version cannot read is left alone.
        std::fs::remove_file(dir.0.join(JOINED_FILE)).unwrap();
        std::fs::write(dir.0.join(FILE), b"a list of a later version").unwrap();
        assert!(add_shipped_at(&from.0, &dir.0).is_err());
        assert_eq!(std::fs::read(dir.0.join(FILE)).unwrap(), b"a list of a later version");
    }

    #[test]
    fn one_at_a_time_writes_the_list() {
        let dir = Folder::new("one");
        let first = lock_list(&dir.0).unwrap();
        assert!(matches!(lock_list(&dir.0), Err(std::fs::TryLockError::WouldBlock)));
        drop(first);
        assert!(lock_list(&dir.0).is_ok());
    }

    /// The real thing on copies: `WOOL_FIRST_START_LIST` names a folder with
    /// the shipped list, `WOOL_OWN_LIST` one with a player's; both only read.
    #[test]
    #[ignore = "needs two real lists (WOOL_FIRST_START_LIST, WOOL_OWN_LIST)"]
    fn a_real_list_goes_into_a_real_one() {
        let var = |name| std::env::var_os(name).map(std::path::PathBuf::from).unwrap();
        let (from, own) = (var("WOOL_FIRST_START_LIST"), var("WOOL_OWN_LIST"));
        let dir = Folder::new("real");
        for file in [FILE, DRAWN_FILE, QUADS_FILE] {
            std::fs::copy(own.join(file), dir.0.join(file)).unwrap();
        }
        let before = records(&dir.0);
        let began = std::time::Instant::now();
        let added = add_shipped_at(&from, &dir.0).unwrap();
        println!("{added:?} of {} before, {} ms", before.len(), began.elapsed().as_millis());
        let after = records(&dir.0);
        assert_eq!(after[..before.len()], before);
        let have: HashSet<&String> = after.iter().collect();
        assert_eq!(have.len(), after.len(), "each once");
        assert!(records(&from).iter().all(|key| have.contains(key)));
        let began = std::time::Instant::now();
        assert_eq!(add_shipped_at(&from, &dir.0).unwrap(), None);
        println!("known: {} us", began.elapsed().as_micros());
        let noted = std::fs::read_to_string(dir.0.join(JOINED_FILE)).unwrap();
        std::fs::write(dir.0.join(JOINED_FILE), format!("{} another\n", &noted[..64])).unwrap();
        let began = std::time::Instant::now();
        assert_eq!(add_shipped_at(&from, &dir.0).unwrap(), None);
        println!("known, with another date: {} ms", began.elapsed().as_millis());
    }
}
