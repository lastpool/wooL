//! Shared plumbing for every wool crate and tool.
//!
//! * [`config`]: where the user's files live (never inside the repository).
//! * [`policy`]: the runtime half of rule #1, refusing to write
//!   game-derived data into the source tree.
//! * [`i18n`]: the player's language.
//! * `sealed` (a feature): packs of images sealed with a build's key.
//! * [`logging`]: one tracing setup for all binaries.

pub mod card;
pub mod config;
pub mod controls;
pub mod i18n;
pub mod large_pages;
pub mod logging;
pub mod pad;
pub mod phase;
pub mod policy;
pub mod ram_hooks;
#[cfg(feature = "sealed")]
pub mod sealed;
pub mod switch;
pub mod thread_policy;

pub use config::Config;
pub use policy::{PolicyError, ensure_outside_repo};

/// The ultrawide output of this run (3440x1440 or 5120x1440), once its patches
/// are in the title (`apps/wool`): what acts on such an output alone asks here.
pub static NATIVE_OUTPUT: std::sync::OnceLock<(u32, u32)> = std::sync::OnceLock::new();

/// Temporary test directory. Never remove a pre-existing folder.
#[cfg(test)]
struct Scratch(std::path::PathBuf);

#[cfg(test)]
impl Scratch {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("wool-core-{name}-{}", std::process::id()));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}

#[cfg(test)]
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
