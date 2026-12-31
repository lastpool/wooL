//! File moves that belong together: all of them are done, or none is.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

/// The moves done so far. Dropped before [`Moves::keep`], it undoes them,
/// the last one first.
#[derive(Default)]
pub(crate) struct Moves {
    done: Vec<Step>,
}

enum Step {
    Moved { from: PathBuf, to: PathBuf },
    Made(PathBuf),
}

impl Moves {
    /// Moves `from` to `to`, where nothing may be, making `to`'s folder.
    /// Refused through a link and into the game folder.
    pub fn go(&mut self, from: &Path, to: &Path) -> io::Result<()> {
        crate::check_target(to)?;
        if to.symlink_metadata().is_ok() {
            return Err(crate::fail(
                ErrorKind::AlreadyExists,
                format!("{} is already there", to.display()),
            ));
        }
        if let Some(folder) = to.parent() {
            self.folder(folder)?;
        }
        fs::rename(from, to)?;
        self.done.push(Step::Moved {
            from: from.to_owned(),
            to: to.to_owned(),
        });
        Ok(())
    }

    /// Makes `folder` and those above it that are missing.
    fn folder(&mut self, folder: &Path) -> io::Result<()> {
        if folder.is_dir() {
            return Ok(());
        }
        if let Some(above) = folder.parent() {
            self.folder(above)?;
        }
        fs::create_dir(folder)?;
        self.done.push(Step::Made(folder.to_owned()));
        Ok(())
    }

    /// Lets the moves stand.
    pub fn keep(mut self) {
        self.done.clear();
    }
}

impl Drop for Moves {
    fn drop(&mut self) {
        // What cannot be put back stays where it was moved to: a file is
        // never lost, and nothing takes its place (`go` looks first).
        for step in self.done.drain(..).rev() {
            let _ = match step {
                Step::Moved { from, to } => fs::rename(to, from),
                Step::Made(folder) => fs::remove_dir(folder),
            };
        }
    }
}
