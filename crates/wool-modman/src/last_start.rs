//! What became of the mods at the last start of the game: written by the
//! engine beside its logs, read by the launcher.
//!
//! One mod a line, its parts between tabs: `loaded` or `failed <Windows
//! error>`, the file's size in bytes, the second it was last changed, its
//! name. The size and the time tell a file that has been replaced since.

use std::fs;
use std::io;
use std::path::Path;
use std::time::UNIX_EPOCH;

/// The file's name, in the logs folder.
pub const LAST_START_FILE: &str = "mods-last-start.txt";

const HEADER: &str = "# The mods at the last start of the game. Written anew each time.";

/// One mod at the last start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub name: String,
    pub size: u64,
    /// When the file was last changed, in seconds since 1970.
    pub changed: u64,
    /// Windows' error, where it did not load.
    pub error: Option<u32>,
}

/// A file's size and when it was last changed.
fn mark(path: &Path) -> Option<(u64, u64)> {
    let meta = fs::metadata(path).ok()?;
    let changed = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    Some((meta.len(), changed.as_secs()))
}

impl Outcome {
    /// What became of the file `path`; none when it can no longer be read.
    pub fn of(path: &Path, error: Option<u32>) -> Option<Outcome> {
        let (size, changed) = mark(path)?;
        Some(Outcome {
            name: crate::file_name(path),
            size,
            changed,
            error,
        })
    }

    /// Whether this is about the file `path` as it is now.
    pub fn is_of(&self, path: &Path) -> bool {
        crate::same_name(&self.name, &crate::file_name(path))
            && mark(path) == Some((self.size, self.changed))
    }
}

/// Writes the outcomes to `logs`, if that folder is there.
pub fn write_last_start(logs: &Path, outcomes: &[Outcome]) -> io::Result<()> {
    if !logs.is_dir() {
        return Ok(());
    }
    let mut text = format!("{HEADER}\r\n");
    for o in outcomes {
        let what = o
            .error
            .map_or("loaded".to_owned(), |code| format!("failed {code}"));
        text += &format!("{what}\t{}\t{}\t{}\r\n", o.size, o.changed, o.name);
    }
    fs::write(logs.join(LAST_START_FILE), text)
}

/// The mods of the last start; none where nothing is known of it.
pub fn read_last_start(logs: &Path) -> Vec<Outcome> {
    let text = fs::read(logs.join(LAST_START_FILE)).unwrap_or_default();
    String::from_utf8_lossy(&text)
        .lines()
        .filter_map(line)
        .collect()
}

fn line(line: &str) -> Option<Outcome> {
    let mut parts = line.splitn(4, '\t');
    let error = match parts.next()? {
        "loaded" => None,
        what => Some(what.strip_prefix("failed ")?.parse().ok()?),
    };
    let size = parts.next()?.parse().ok()?;
    let changed = parts.next()?.parse().ok()?;
    Some(Outcome {
        name: parts.next()?.to_owned(),
        size,
        changed,
        error,
    })
}
