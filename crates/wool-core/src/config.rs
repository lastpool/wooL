//! Where the user's files live: each from its environment variable, else
//! the default.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::policy::ensure_outside_repo;

/// This engine's folder inside the cache root, and inside a pipelines folder
/// named elsewhere. Earlier wooL versions kept theirs in the root itself, in
/// folders of the same names; this engine renames, counts and clears what it
/// finds in its own. Theirs stay as they are until the player removes them.
pub const ENGINE_CACHE: &str = "engine-2";

#[derive(Debug, Default, Clone)]
pub struct Config {
    /// The user's dump of the title (`WOOL_GAME_DIR`).
    pub game_dir: Option<PathBuf>,
    /// Root for all derived data (`WOOL_CACHE_DIR`). Always outside the
    /// repository.
    pub cache_dir: PathBuf,
    /// What titles write and must keep, persistent local storage
    /// (`WOOL_DATA_DIR`). Never inside the cache, which may be deleted at
    /// any time.
    pub data_dir: PathBuf,
}

impl Config {
    /// Loads configuration from the environment.
    pub fn load() -> Result<Self> {
        let env_path = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
        let cache_dir = env_path("WOOL_CACHE_DIR").map_or_else(|| default_dir("cache"), Ok)?;
        let data_dir = env_path("WOOL_DATA_DIR").map_or_else(|| default_dir("data"), Ok)?;
        Ok(Config { game_dir: env_path("WOOL_GAME_DIR"), cache_dir, data_dir })
    }

    /// Returns `<cache>/engine-2/<sub>` ([`ENGINE_CACHE`]), creating it, after
    /// checking that it is outside the source tree.
    pub fn cache_subdir(&self, sub: &str) -> Result<PathBuf> {
        subdir(&self.cache_dir.join(ENGINE_CACHE), sub)
    }

    /// Returns `<data>/<sub>`, creating it, after checking that it is outside the source tree.
    pub fn data_subdir(&self, sub: &str) -> Result<PathBuf> {
        subdir(&self.data_dir, sub)
    }
}

fn subdir(root: &Path, sub: &str) -> Result<PathBuf> {
    let dir = root.join(sub);
    ensure_outside_repo(&dir)?;
    std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
    Ok(dir)
}

/// What asked for a pipelines folder other than `<cache>/pipelines`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PipelinesFrom {
    /// `WOOL_PIPELINE_CACHE_DIR`.
    Env,
    /// `pipeline_cache_dir` in the title's settings file.
    Settings,
}

/// The pipelines folder asked for and what asked: the environment's
/// (`WOOL_PIPELINE_CACHE_DIR`) before the settings file's
/// (`pipeline_cache_dir`). An empty value, or `default` in the file, asks
/// for none: `<cache>/pipelines` is then the folder.
pub fn pipelines_override(env: Option<&OsStr>, setting: Option<&str>) -> Option<(PathBuf, PipelinesFrom)> {
    // Surrounding spaces and quotes go, as cmd keeps them (`set X="D:\a b"`);
    // a value that is no Unicode is taken as it is.
    let env = env.map(|v| v.to_str().map_or(v, |s| OsStr::new(unquoted(s))));
    if let Some(dir) = env.filter(|v| !v.is_empty()) {
        return Some((PathBuf::from(dir), PipelinesFrom::Env));
    }
    let dir = setting
        .map(unquoted)
        .filter(|v| !v.is_empty() && !v.eq_ignore_ascii_case("default"))?;
    Some((PathBuf::from(dir), PipelinesFrom::Settings))
}

fn unquoted(value: &str) -> &str {
    value.trim().trim_matches('"').trim()
}

/// Returns `dir` as an absolute path, creating it, after checking that it is
/// outside the source tree: a cache folder kept elsewhere than under the
/// cache's root.
pub fn cache_dir_at(dir: &Path) -> Result<PathBuf> {
    let dir = std::path::absolute(dir).with_context(|| format!("resolving {}", dir.display()))?;
    let dir = dir.join(ENGINE_CACHE).join("pipelines");
    ensure_outside_repo(&dir)?;
    std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
    Ok(dir)
}

/// `<name>` beside the running executable when that folder already exists
/// (a portable install keeps `data` and `cache` there), else
/// `%LOCALAPPDATA%/wool/<name>` (elsewhere the XDG or home cache).
fn default_dir(name: &str) -> Result<PathBuf> {
    let exe = std::env::current_exe().ok();
    if let Some(dir) = exe
        .as_deref()
        .and_then(Path::parent)
        .and_then(|dir| portable_dir(dir, name))
    {
        return Ok(dir);
    }
    default_dir_from(name, |key| std::env::var_os(key))
}

fn default_dir_from(name: &str, var: impl Fn(&str) -> Option<OsString>) -> Result<PathBuf> {
    // An empty base would put user data in the current working directory.
    let var = |key| var(key).filter(|value| !value.is_empty());
    let base = var("LOCALAPPDATA")
        .or_else(|| var("XDG_CACHE_HOME"))
        .map(PathBuf::from)
        .or_else(|| var("HOME").map(|home| PathBuf::from(home).join(".cache")))
        .context("cannot determine a user directory; set WOOL_CACHE_DIR and WOOL_DATA_DIR")?;
    Ok(base.join("wool").join(name))
}

/// `<dir>/<name>` when it is an existing folder outside the source tree.
/// A build run from the repository never picks up a folder inside it.
fn portable_dir(dir: &Path, name: &str) -> Option<PathBuf> {
    let candidate = dir.join(name);
    (candidate.is_dir() && ensure_outside_repo(&candidate).is_ok()).then_some(candidate)
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::Scratch;

    fn dir(vars: &[(&str, &str)]) -> Option<PathBuf> {
        let var = |k: &str| {
            vars.iter()
                .find(|(name, _)| *name == k)
                .map(|(_, v)| OsString::from(v))
        };
        default_dir_from("cache", var).ok()
    }

    #[test]
    fn the_default_directory_is_the_first_base_that_is_set() {
        let all = [
            ("HOME", "/home/u"),
            ("XDG_CACHE_HOME", "/xdg"),
            ("LOCALAPPDATA", "/local"),
        ];
        assert_eq!(
            dir(&all).unwrap(),
            Path::new("/local").join("wool").join("cache")
        );
        assert_eq!(
            dir(&all[..2]).unwrap(),
            Path::new("/xdg").join("wool").join("cache")
        );
        assert_eq!(
            dir(&all[..1]).unwrap(),
            Path::new("/home/u")
                .join(".cache")
                .join("wool")
                .join("cache")
        );
        assert_eq!(dir(&[]), None);
    }

    #[test]
    fn an_empty_base_is_read_as_unset() {
        // An empty value would otherwise make the directory relative to
        // wherever the program was started.
        assert_eq!(
            dir(&[
                ("LOCALAPPDATA", ""),
                ("XDG_CACHE_HOME", ""),
                ("HOME", "/home/u")
            ])
            .unwrap(),
            Path::new("/home/u")
                .join(".cache")
                .join("wool")
                .join("cache")
        );
        assert_eq!(dir(&[("XDG_CACHE_HOME", "")]), None);
        assert_eq!(dir(&[("HOME", "")]), None);
    }

    #[test]
    fn portable_dir_uses_an_existing_folder_beside_the_executable() {
        let install = Scratch::new("existing");
        std::fs::create_dir(install.0.join("data")).unwrap();

        assert_eq!(
            portable_dir(&install.0, "data"),
            Some(install.0.join("data"))
        );
        assert_eq!(
            portable_dir(&install.0, "cache"),
            None,
            "a missing folder falls back to the default"
        );
    }

    #[test]
    fn portable_dir_ignores_a_file_with_the_folder_name() {
        let install = Scratch::new("file");
        std::fs::write(install.0.join("cache"), b"").unwrap();

        assert_eq!(portable_dir(&install.0, "cache"), None);
    }

    #[test]
    fn portable_dir_never_picks_a_folder_inside_the_source_tree() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
        // `crates` always exists in the workspace; it stands in for a `data`
        // folder next to a binary built into the checkout.
        assert_eq!(portable_dir(&root, "crates"), None);
    }

    fn env(v: &str) -> Option<&OsStr> {
        Some(OsStr::new(v))
    }

    #[test]
    fn neither_asks_for_no_pipelines_folder() {
        assert_eq!(pipelines_override(None, None), None);
    }

    #[test]
    fn the_environment_names_the_pipelines_folder() {
        assert_eq!(
            pipelines_override(env(r"D:\pso"), None),
            Some((PathBuf::from(r"D:\pso"), PipelinesFrom::Env))
        );
    }

    #[test]
    fn the_settings_file_names_the_pipelines_folder() {
        assert_eq!(
            pipelines_override(None, Some(r"E:\wool\pipelines")),
            Some((PathBuf::from(r"E:\wool\pipelines"), PipelinesFrom::Settings))
        );
    }

    #[test]
    fn the_environment_wins_over_the_settings_file() {
        assert_eq!(
            pipelines_override(env(r"D:\pso"), Some(r"E:\wool\pipelines")),
            Some((PathBuf::from(r"D:\pso"), PipelinesFrom::Env))
        );
    }

    #[test]
    fn an_empty_environment_value_is_as_unset() {
        assert_eq!(pipelines_override(env(""), None), None);
        assert_eq!(
            pipelines_override(env(""), Some(r"E:\wool\pipelines")),
            Some((PathBuf::from(r"E:\wool\pipelines"), PipelinesFrom::Settings))
        );
    }

    #[test]
    fn default_or_nothing_in_the_settings_file_is_as_unset() {
        for nothing in ["", "   ", "default", "Default", " default ", "\"\""] {
            assert_eq!(pipelines_override(None, Some(nothing)), None, "{nothing:?}");
        }
        assert_eq!(
            pipelines_override(env(r"D:\pso"), Some("default")),
            Some((PathBuf::from(r"D:\pso"), PipelinesFrom::Env))
        );
    }

    #[test]
    fn the_settings_file_value_is_trimmed_and_unquoted() {
        assert_eq!(
            pipelines_override(None, Some("  \"E:\\my cache\\pipelines\" ")),
            Some((PathBuf::from(r"E:\my cache\pipelines"), PipelinesFrom::Settings))
        );
    }

    /// cmd keeps the quotes of `set WOOL_PIPELINE_CACHE_DIR="D:\my pso"` and
    /// the space before `&&`; the variable is read as the file's value is.
    #[test]
    fn the_environment_value_is_trimmed_and_unquoted() {
        for value in ["\"D:\\my pso\"", "D:\\my pso ", " \"D:\\my pso\" "] {
            assert_eq!(
                pipelines_override(env(value), None),
                Some((PathBuf::from(r"D:\my pso"), PipelinesFrom::Env)),
                "{value:?}"
            );
        }
        // Quotes alone are as unset.
        assert_eq!(pipelines_override(env("\"\""), None), None);
    }

    /// A folder of this test's own under the system's temporary folder.
    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("wool-core-config-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn a_cache_folder_elsewhere_is_created_and_absolute() {
        let root = scratch("made");
        let made = cache_dir_at(&root.join("a").join("pipelines")).expect("a folder under the temporary folder");
        assert!(made.is_absolute());
        assert!(made.is_dir());
        assert!(made.ends_with(Path::new(ENGINE_CACHE).join("pipelines")), "its own folder there too");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_cache_folder_that_cannot_be_made_is_refused() {
        let root = scratch("refused");
        std::fs::create_dir_all(&root).expect("the scratch folder");
        let file = root.join("a-file");
        std::fs::write(&file, b"").expect("the scratch file");
        assert!(cache_dir_at(&file.join("pipelines")).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_cache_folder_inside_the_source_tree_is_refused() {
        let inside = Path::new(env!("CARGO_MANIFEST_DIR")).join("pipelines-never-made");
        assert!(cache_dir_at(&inside).is_err());
        assert!(!inside.exists());
    }

    /// An earlier version's cache in the same root is never this engine's.
    #[test]
    fn this_engine_keeps_out_of_an_earlier_versions_cache() {
        let root = Scratch::new("earlier");
        for sub in ["shaders", "pipelines", "dstorage", "images"] {
            std::fs::create_dir_all(root.0.join(sub).join("blobs")).unwrap();
            std::fs::write(root.0.join(sub).join("blobs").join("a"), b"old").unwrap();
        }
        let cfg = Config { cache_dir: root.0.clone(), ..Config::default() };
        for sub in ["shaders", "pipelines", "dstorage", "images"] {
            let ours = cfg.cache_subdir(sub).unwrap();
            assert_eq!(ours, root.0.join(ENGINE_CACHE).join(sub));
            assert_eq!(std::fs::read_dir(&ours).unwrap().count(), 0);
            assert_eq!(std::fs::read(root.0.join(sub).join("blobs").join("a")).unwrap(), b"old");
        }
    }
}
