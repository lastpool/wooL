//! `wool prepare`: everything the next start would make, made ahead of it.
//!
//! The launcher runs it before it lets Play go, and reads its progress
//! ([`prepare`]). The title's shaders come from the player's own files, its
//! pipelines from the list of its creations: the one earlier runs kept, with
//! the one shipped beside `wool.exe` ([`FIRST_START`]) joined into it once.

use std::collections::HashSet;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{Context, Result};
use wool_hle::modules::d3d12x as gpu;

/// The folder beside `wool.exe` with the list of the title's pipeline
/// creations shipped with this release (keys and plain D3D12 states only:
/// `wool first-start-list` writes it from runs' caches).
pub(crate) const FIRST_START: &str = "first-start";

/// The title's archives are looked at for shaders up to this size: the larger
/// ones hold its world's data (and no shaders).
const MOST_ARCHIVE: u64 = 2 << 30;

/// The file in the pipelines' folder that says which of the title's archives
/// were read for shaders (size, time, path a line) and which of the list's
/// shaders were not in them ([`LACKING`], a line each). A start after that reads
/// none again until they change (an update of the title), or the list names a
/// shader that was not looked for (an update of wooL's list).
const SHADERS_READ: &str = "shaders-read.txt";
const LACKING: &str = "lacking\t";

/// Makes the blobs of the pipelines the list names, in the folders a run of
/// `exe` keeps them in, with the settings and the replacement shaders it would
/// have. Says `prepare <done> <of>` on stdout about four times a second, and
/// at the end `prepared <done> <of> <compiled> <ready> <skipped> <failed>`.
pub fn prepare(exe: &Path, threads: Option<usize>, load: bool, only: &[String], console: Option<wool_hle::console::Console>) -> Result<()> {
    let cfg = wool_core::Config::load()?;
    let title_dir = exe.parent().unwrap_or(Path::new("."));
    let settings = crate::translate::settings_path(&cfg, &[title_dir.to_owned()]);
    // What a blob's name follows from, as `run::run` has it before its device.
    wool_hle::settings::prepare_screen_effects(&settings);
    // (What the start plays as decides whether Max Ray Tracing runs by itself.)
    let chosen = wool_hle::settings::layer::chosen_console(&settings);
    wool_hle::settings::prepare_beer(&settings, crate::run::pick_console(console, chosen));
    gpu::use_shader_cache(cfg.cache_subdir("shaders")?, crate::run::pipelines_dir(&cfg, &settings)?);
    gpu::shader_replace::open().map_err(anyhow::Error::msg)?;
    // One core left for the rest of the PC.
    let threads =
        threads.unwrap_or_else(|| std::thread::available_parallelism().map_or(4, |n| n.get()).saturating_sub(1).max(1));
    // The list shipped beside `wool.exe` stands in for the runs' at the first
    // start; after an update, what the runs' lacks of it is put behind.
    if let Some(shipped) = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join(FIRST_START))) {
        match gpu::add_shipped_list(&shipped) {
            Ok(Some(what)) => tracing::info!("prepare: {what} (from {})", shipped.display()),
            Ok(None) => {}
            Err(e) => tracing::warn!("prepare: the list in {} is not used now ({e}); yours is as it was", shipped.display()),
        }
    }
    let also = shaders_from_files(exe, title_dir).unwrap_or_else(|e| {
        tracing::warn!("prepare: the title's shaders could not be read from its files ({e:#}); its first start makes them");
        Vec::new()
    });
    let failures = wool_gpu::shader_cache::store_failures();
    let done = gpu::prepare(threads, &also, load, only, |p| {
        let mut out = std::io::stdout().lock();
        let _ = writeln!(out, "prepare {} {}", p.done, p.of);
        let _ = out.flush();
    })
    .context("no D3D12 device to make pipelines with")?;
    let unwritten = wool_gpu::shader_cache::store_failures().saturating_sub(failures);
    if unwritten != 0 {
        tracing::warn!(unwritten, "prepare: translations were not kept (is the disk full?); the next start makes them again");
    }
    // With Max Ray Tracing: whether its own programs came out, as its start will ask.
    if wool_gpu::rrraw::requested()
        && let Err(why) = wool_gpu::rrraw::make_ready()
    {
        tracing::warn!(why, "prepare: Max Ray Tracing will not run, the title keeps its own reflections");
    }
    println!("prepared {} {} {} {} {} {}", done.done, done.of, done.compiled, done.ready, done.skipped, done.failed);
    Ok(())
}

/// Every `.rpf` under `dir` of at most `most` bytes, `shader` in the name
/// first, then by size: an archive's shaders are found by their marks, so it
/// is read whole.
fn archives(dir: &Path, most: u64) -> Vec<(PathBuf, u64)> {
    fn walk(dir: &Path, depth: u32, most: u64, out: &mut Vec<(PathBuf, u64)>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = entry.metadata() else { continue };
            if meta.is_dir() {
                if depth > 0 {
                    walk(&path, depth - 1, most, out);
                }
            } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("rpf")) && meta.len() <= most {
                out.push((path, meta.len()));
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, 3, most, &mut out);
    let named = |p: &Path| p.file_name().is_some_and(|n| n.to_string_lossy().to_ascii_lowercase().contains("shader"));
    out.sort_by_key(|(p, size)| (!named(p), *size, p.clone()));
    out
}

/// The title's shader containers from its own files (its archives, then `exe`
/// itself), for the first start,
/// before the title runs.
///
/// - With a list whose shaders the store lacks: those are read and stored, so
///   that every listed pipeline can be made now. Returns none.
/// - With no list: every container found is returned, to be translated (the
///   pipelines need the title's states, which only its run gives).
/// - Nothing is read when the list's shaders are all stored, or when the
///   archives are those read before and what the store lacks was looked for
///   then (it is not in them; the title's run gives it).
fn shaders_from_files(exe: &Path, title_dir: &Path) -> Result<Vec<Vec<u8>>> {
    let Some(dir) = gpu::pipeline_dir() else { return Ok(Vec::new()) };
    let (listed, missing) = gpu::listed_shaders()?;
    if !listed.is_empty() && missing.is_empty() {
        return Ok(Vec::new());
    }
    let mut archives = archives(title_dir, MOST_ARCHIVE);
    // The programs its clears use are in the title's executable alone.
    archives.extend(std::fs::metadata(exe).ok().filter(|m| m.is_file()).map(|m| (exe.to_owned(), m.len())));
    let stamp: String = archives
        .iter()
        .map(|(path, size)| {
            let time = std::fs::metadata(path)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_secs());
            format!("{size}\t{time}\t{}\n", path.display())
        })
        .collect();
    let marker = dir.join(SHADERS_READ);
    if archives.is_empty() || std::fs::read_to_string(&marker).is_ok_and(|read| looked_for(&read, &stamp, &missing)) {
        return Ok(Vec::new());
    }
    // (Before the minute that reading takes: nothing can be stored while the
    // title runs.)
    gpu::store_shaders(&[])?;
    let began = Instant::now();
    let mut read = 0usize;
    let mut seen = HashSet::new();
    let (mut wanted, mut all) = (Vec::new(), Vec::new());
    let mut left = missing.len();
    for (path, _) in &archives {
        // With a list, the rest are read only while some of its shaders are
        // still not found.
        if !listed.is_empty() && left == 0 {
            break;
        }
        read += 1;
        crate::translate::visit_containers(path, |container| {
            let key = gpu::shader_key(&container);
            if !seen.contains(&key) {
                if missing.contains(&key) {
                    left -= 1;
                    wanted.push(container.into_owned());
                } else if listed.is_empty() {
                    all.push(container.into_owned());
                }
                seen.insert(key);
            }
            listed.is_empty() || left != 0
        })
        .with_context(|| format!("reading {}", path.display()))?;
    }
    let stored = gpu::store_shaders(&wanted)?;
    // (An archive not read, since all were found before it, is as good as read.)
    let lacking = missing.iter().filter(|key| !seen.contains(*key));
    let read_now = lacking.fold(stamp, |text, key| text + LACKING + key + "\n");
    std::fs::write(&marker, read_now).with_context(|| format!("writing {}", marker.display()))?;
    tracing::info!(
        archives = read,
        of = archives.len(),
        distinct = seen.len(),
        listed = listed.len(),
        lacking = missing.len(),
        stored,
        still_lacking = left,
        to_translate = all.len(),
        ms = began.elapsed().as_millis() as u64,
        "prepare: the title's shaders read from its own files"
    );
    Ok(all)
}

/// Whether what [`SHADERS_READ`] says (`read`) is of the archives of `stamp`,
/// and all of `missing` was looked for in them. One written before the lacking
/// were noted says so of none.
fn looked_for(read: &str, stamp: &str, missing: &HashSet<String>) -> bool {
    let Some(rest) = read.strip_prefix(stamp) else { return false };
    let lacking: HashSet<&str> = rest.lines().filter_map(|l| l.strip_prefix(LACKING)).collect();
    // With no list there is nothing to look for by name: once is enough.
    missing.iter().all(|key| lacking.contains(key.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_archives_are_read_again_only_for_shaders_not_looked_for() {
        let stamp = "40\t1\tshaders.rpf\n10\t1\tb.rpf\n";
        let keys = |names: &[&str]| names.iter().map(|n| (*n).to_owned()).collect::<HashSet<_>>();
        let noted = format!("{stamp}{LACKING}aa\n{LACKING}bb\n");
        assert!(looked_for(&noted, stamp, &keys(&["bb"])) && looked_for(&noted, stamp, &keys(&["aa", "bb"])));
        // An update's list names one more; the archives are the same.
        assert!(!looked_for(&noted, stamp, &keys(&["aa", "cc"])));
        assert!(!looked_for(stamp, stamp, &keys(&["aa"])), "as earlier versions wrote it");
        assert!(looked_for(stamp, stamp, &keys(&[])), "no list: read once");
        assert!(!looked_for(&noted, "41\t1\tshaders.rpf\n10\t1\tb.rpf\n", &keys(&["aa"])), "an update of the title");
        assert!(!looked_for(&noted[..noted.len() - 3], stamp, &keys(&["bb"])), "cut short");
    }

    #[test]
    fn shader_archives_come_first_and_the_worlds_are_left_out() {
        let dir = std::env::temp_dir().join(format!("wool-archives-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("pack")).unwrap();
        for (name, size) in [("a.rpf", 30), ("pack/b.RPF", 10), ("shaders.rpf", 40), ("world.rpf", 99), ("notes.txt", 1)] {
            std::fs::write(dir.join(name), vec![0u8; size]).unwrap();
        }
        let found: Vec<u64> = archives(&dir, 50).into_iter().map(|(_, size)| size).collect();
        assert_eq!(found, [40, 10, 30]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
