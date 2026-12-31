//! Native mods: every `.dll` and `.asi` in the `mods` folder beside
//! `wool.exe`, in `<root>\mods` beside the launcher, in
//! `%LOCALAPPDATA%\wool\mods` (and in `WOOL_MODS_DIR`, when set) is loaded,
//! one copy of each file name. The log says which folders were looked at and
//! what became of each file. `WOOL_NO_MODS=1` turns it off.
//!
//! They are loaded in two parts. Ordinary mods wait until the title is mapped,
//! its imports are bound and our hooks are placed, just before its first
//! thread ([`LateMods`]): a mod then finds the title as it stays, and does not
//! write into it while our hooks compare its bytes. Loaded at the very start,
//! before the image and the device, are the ones that have to be there first
//! ([`needs_early`]): a stand-in for a DLL of Windows, the upscaler libraries,
//! and every file named in the folder's `load-early.txt` (one name a line, `*`
//! for all of them).
//!
//! What became of each mod in `<root>\mods` is written to
//! `<root>\logs\mods-last-start.txt`, which the launcher's Mods page reads
//! ([`Told`]).
//!
//! A `winmm.dll` proxy beside `wool.exe`: `winmm.dll` is delay-loaded
//! (`build.rs`), so it is loaded here, first, by its full path, instead of
//! while Windows starts the process, and under `WOOL_HOST_NAME` where that
//! is set (`host_name`), as the mods are. It always comes at the very start: a
//! proxy may wait on a thread of its own for the title's image, to be there
//! before the title asks for its first files.
//!
//! Rebuilt archives (`.rpf`) below `<root>\mods\rpf` and `WOOL_RPF_DIR` are
//! read in place of the package's ([`redirect_archives`]), unless mods are off.
//!
//! The folder is managed with `wool-modman` (`wool-mods`, the launcher):
//! `load-order.txt` in a mods folder sets the order, the mods in `disabled\`
//! are reported and never loaded, and `all-off.txt` turns mods and rebuilt
//! archives off.
//!
//! `WOOL_ULTRAWIDE=1` (the launcher's Ultrawide toggle) starts the built-in
//! VI-Ultrawide by outcome (github.com/outcome/VI-Ultrawide, crate
//! `wool-ultrawide`), its options in `ultrawide\uw-options.ini`. Choosing 3440x1440
//! or a 16:10 preset through `WOOL_RESOLUTION` starts only the resolution,
//! aspect and UI patches at the requested size.
//!
//! The `.asi` files beside a plugin host ([`ASI_HOSTS`], ViceHook) are left
//! to that host, which loads them itself once it has loaded; if it fails to
//! load, they are loaded here as without it.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use wool_modman::{ASI_HOSTS, EARLY_FILE, Outcome, is_windows_dll, needs_early};

/// What happened to one mod file.
#[derive(Debug, PartialEq, Eq)]
enum ModEvent {
    /// Loaded.
    Loaded(PathBuf),
    /// `LoadLibraryW` failed with this Windows error.
    Failed(PathBuf, u32),
    /// An `.asi` beside a plugin host that loaded: the host loads it. Loaded
    /// here as well, it would run twice, or fail with error 126 when it sorts
    /// before the host DLL it imports.
    LeftToHost { asi: PathBuf, host: PathBuf },
    /// In `disabled\`: not loaded.
    Disabled(PathBuf),
    /// Mods are off: this marker file exists.
    Off(PathBuf),
    /// The counts, after all of the above; none when there were no mods.
    Summary { loaded: usize, failed: usize, disabled: usize },
}

#[cfg(windows)]
fn load_library(path: &Path) -> Result<(), u32> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LoadLibraryW(name: *const u16) -> *mut std::ffi::c_void;
        fn GetLastError() -> u32;
    }
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    // SAFETY: a NUL-terminated UTF-16 path; the module stays loaded for the process.
    let handle = unsafe { LoadLibraryW(wide.as_ptr()) };
    if handle.is_null() {
        // SAFETY: plain query of this thread's last error.
        Err(unsafe { GetLastError() })
    } else {
        Ok(())
    }
}

#[cfg(not(windows))]
fn load_library(_path: &Path) -> Result<(), u32> {
    Err(0)
}

fn has_ext(path: &Path, ext: &str) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext))
}

fn file_stem(path: &Path) -> String {
    path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// A mod file to load; an `.asi` beside a plugin host waits for the host's result.
#[derive(Debug, PartialEq, Eq)]
struct Entry {
    path: PathBuf,
    host: Option<PathBuf>,
}

/// Puts the mods of `folders` (each one's load order and its `.dll` and
/// `.asi` files, the folders in search order) in the order they load in:
/// within a folder in load order and then by file name, a file name already
/// seen in an earlier folder skipped. In a folder with a plugin host, the
/// `.asi` files come last, after the host. Returns those that `is_early`
/// names and the others; an `.asi` goes with its host.
fn plan_folders(
    folders: Vec<(Vec<String>, Vec<PathBuf>)>,
    is_early: impl Fn(&Path) -> bool,
) -> (Vec<Entry>, Vec<Entry>) {
    let lower = |p: &Path| p.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase());
    let mut seen: HashSet<String> = HashSet::new();
    let (mut early, mut late) = (Vec::new(), Vec::new());
    for (order, mut files) in folders {
        wool_modman::apply_order(&order, &mut files);
        let host = files
            .iter()
            .find(|p| lower(p).is_some_and(|n| ASI_HOSTS.contains(&n.as_str()) && !seen.contains(&n)))
            .cloned();
        let mut waiting: Vec<Entry> = Vec::new();
        for path in files {
            let Some(name) = lower(&path) else { continue };
            if !seen.insert(name) {
                tracing::info!(path = %path.display(), "mod skipped: a file of this name comes from an earlier folder");
                continue;
            }
            if host.is_some() && has_ext(&path, "asi") {
                waiting.push(Entry { path, host: host.clone() });
            } else {
                let to = if is_early(&path) { &mut early } else { &mut late };
                to.push(Entry { path, host: None });
            }
        }
        let to = if host.as_deref().is_some_and(&is_early) { &mut early } else { &mut late };
        to.append(&mut waiting);
    }
    (early, late)
}

/// How many mods were loaded, did not load, and were left to a host.
#[derive(Debug, Default)]
struct Counts {
    loaded: usize,
    failed: usize,
    left: usize,
}

/// Loads `entries` with `load` and tells `event` what happened to each. An
/// `.asi` is left to its host once that has loaded, else loaded as without it.
fn load_entries(
    entries: Vec<Entry>,
    counts: &mut Counts,
    mut load: impl FnMut(&Path) -> Result<(), u32>,
    mut event: impl FnMut(ModEvent),
) {
    let mut there: HashSet<PathBuf> = HashSet::new();
    for Entry { path, host } in entries {
        if let Some(host) = host.filter(|host| there.contains(host)) {
            counts.left += 1;
            event(ModEvent::LeftToHost { asi: path, host });
            continue;
        }
        match load(&path) {
            Ok(()) => {
                counts.loaded += 1;
                there.insert(path.clone());
                event(ModEvent::Loaded(path));
            }
            Err(code) => {
                counts.failed += 1;
                event(ModEvent::Failed(path, code));
            }
        }
    }
}

/// The mods that wait until the title is ready ([`LateMods::load`]).
#[derive(Debug, Default)]
pub struct LateMods {
    entries: Vec<Entry>,
    disabled: Vec<PathBuf>,
    /// Of the ones already loaded.
    counts: Counts,
}

impl LateMods {
    /// Loads them, the main module shown as `WOOL_HOST_NAME` meanwhile where
    /// that is set. Call when the title is mapped and every hook placed, and
    /// before its first thread.
    pub fn load(self) {
        let host = (!self.entries.is_empty()).then(crate::host_name::apply);
        self.finish(load_library, report);
        drop(host);
        tell_launcher();
    }

    /// Loads them, then reports the disabled ones and the counts of both parts.
    fn finish(self, load: impl FnMut(&Path) -> Result<(), u32>, mut event: impl FnMut(ModEvent)) {
        let Self { entries, disabled, mut counts } = self;
        load_entries(entries, &mut counts, load, &mut event);
        let off = disabled.len();
        for path in disabled {
            event(ModEvent::Disabled(path));
        }
        let Counts { loaded, failed, left } = counts;
        if loaded + failed + left + off > 0 {
            event(ModEvent::Summary { loaded, failed, disabled: off });
        }
    }
}

/// Finds the mods of the mods folders `dirs` ([`plan_folders`]) and loads those
/// that have to come first ([`needs_early`]); the others are returned. An
/// `all-off.txt` in any of the folders turns all of them off. Folders that are
/// missing or empty report nothing.
fn begin(
    dirs: &[PathBuf],
    of_windows: impl Fn(&str) -> bool,
    load: impl FnMut(&Path) -> Result<(), u32>,
    mut event: impl FnMut(ModEvent),
) -> LateMods {
    if let Some(dir) = dirs.iter().find(|dir| wool_modman::is_all_off(dir)) {
        event(ModEvent::Off(dir.join(wool_modman::OFF_MARKER)));
        return LateMods::default();
    }
    let files_in = |dir: &Path| wool_modman::mod_files(dir).unwrap_or_default();
    for dir in dirs {
        let found = if dir.is_dir() { format!("{} files", files_in(dir).len()) } else { "no such folder".to_owned() };
        tracing::info!(dir = %dir.display(), found, "mods: folder looked at");
    }
    let listed: Vec<(&PathBuf, Vec<String>)> = dirs
        .iter()
        .map(|dir| (dir, wool_modman::read_early(dir)))
        .collect();
    let is_early = |path: &Path| {
        let folder = listed.iter().find(|(dir, _)| path.parent() == Some(dir.as_path()));
        let names: &[String] = folder.map(|(_, names)| names.as_slice()).unwrap_or_default();
        path.file_name().is_some_and(|name| needs_early(&name.to_string_lossy(), &of_windows, names))
    };
    let folders = dirs.iter().map(|dir| (wool_modman::read_order(dir), files_in(dir))).collect();
    let (early, entries) = plan_folders(folders, is_early);
    let mut disabled = Vec::new();
    for dir in dirs {
        let mut files = files_in(&dir.join(wool_modman::DISABLED_DIR));
        files.sort();
        disabled.append(&mut files);
    }
    let mut counts = Counts::default();
    load_entries(early, &mut counts, load, event);
    LateMods { entries, disabled, counts }
}

/// What the usual `LoadLibraryW` errors mean for a mod.
fn error_meaning(code: u32) -> Option<&'static str> {
    match code {
        126 => Some("a DLL it depends on was not found"),
        127 => Some("a function it needs is missing from a DLL it depends on"),
        193 => Some("not a valid 64-bit Windows DLL"),
        _ => None,
    }
}

/// The folders mods are read from, in order: `WOOL_MODS_DIR` when set, `mods`
/// beside the launcher (the folder above the executable's), `mods` beside the
/// executable, `%LOCALAPPDATA%\wool\mods`.
fn mod_dirs() -> Vec<PathBuf> {
    let set = |key: &str| std::env::var_os(key).filter(|v| !v.is_empty()).map(PathBuf::from);
    mod_dirs_from(set("WOOL_MODS_DIR"), std::env::current_exe().ok().as_deref(), set("LOCALAPPDATA"))
}

fn mod_dirs_from(named: Option<PathBuf>, exe: Option<&Path>, local: Option<PathBuf>) -> Vec<PathBuf> {
    let bin = exe.and_then(Path::parent);
    let all = [
        named,
        bin.and_then(Path::parent).map(|root| root.join("mods")),
        bin.map(|bin| bin.join("mods")),
        local.map(|local| local.join("wool").join("mods")),
    ];
    let mut dirs: Vec<PathBuf> = Vec::new();
    for dir in all.into_iter().flatten() {
        if !dirs.contains(&dir) {
            dirs.push(dir);
        }
    }
    dirs
}

/// Pending resolution patches. The title can still report a listed size
/// when the mod renders to a different output and UI target.
#[derive(Clone, Copy)]
pub struct UltrawideTarget {
    pub output: (u32, u32),
    pub ui: (u32, u32),
    pub hosted: bool,
}

static ULTRAWIDE_TARGET: std::sync::OnceLock<UltrawideTarget> = std::sync::OnceLock::new();

pub fn ultrawide_target() -> Option<UltrawideTarget> {
    ULTRAWIDE_TARGET.get().copied()
}

/// Starts the built-in VI-Ultrawide ([`wool_ultrawide`]) when
/// `WOOL_ULTRAWIDE=1`, its options in `ultrawide\uw-options.ini` beside the
/// executable; or, for a Resolution the title does not list
/// ([`unlisted_resolution`], 3440x1440 or 16:10), only its resolution, aspect and UI
/// patches at that size, whatever the toggle says: the ini is not used
/// then, and the back-buffer block, heaps and page pool stay this layer's
/// (`hooks` capacities and `backbuffer_budget`, sized from that output).
/// `game_dir` is the title's folder (its version check).
pub fn start_ultrawide(game_dir: Option<&Path>) {
    let toggled = std::env::var("WOOL_ULTRAWIDE").is_ok_and(|v| v.trim() == "1");
    let custom = unlisted_resolution(game_dir);
    if !toggled && custom.is_none() {
        return;
    }
    let Some(dir) = std::env::current_exe().ok().and_then(|exe| exe.parent().map(|d| d.join("ultrawide"))) else {
        return;
    };
    let started = wool_ultrawide::start_at(dir, game_dir.map(Path::to_path_buf), custom);
    if started.patching
        && let Some(output) = started.res
    {
        let _ = ULTRAWIDE_TARGET.set(UltrawideTarget {
            output,
            ui: started.ui.unwrap_or(output),
            hosted: started.hosted,
        });
        wool_hle::settings::any_size_patches(wool_ultrawide::settle);
        if let Some(plane) = started.map_plane {
            wool_hle::settings::interface_plane(output, plane);
        }
    }
    let res = started.res.map_or("the title's own".to_string(), |(w, h)| format!("{w}x{h}"));
    tracing::info!(res = %res, patching = started.patching, toggled, hosted = started.hosted, "ultrawide on");
    match custom {
        Some(_) => eprintln!(
            "Resolution {res} requests the built-in VI-Ultrawide patches by outcome. This preset ignores uw-options.ini."
        ),
        None => eprintln!(
            "Ultrawide on (VI-Ultrawide by outcome): {res} resolution; options in {}.",
            started.ini.display()
        ),
    }
}

/// The Resolution option's size (`WOOL_RESOLUTION`, else the settings file
/// of the title in `game_dir`) when the title's own mode list lacks it (ultrawide or a 16:10 preset). These sizes need
/// [`wool_ultrawide`]'s any-resolution patches, which this then starts
/// with that size whatever the Ultrawide toggle says. A size that is no
/// choice of the option is said and not used.
fn unlisted_resolution(game_dir: Option<&Path>) -> Option<(u32, u32)> {
    let named = std::env::var("WOOL_RESOLUTION").ok();
    if let Some((w, h)) = named.as_deref().and_then(wool_game::settings::size_named)
        && named.as_deref().and_then(wool_game::settings::output_choice).is_none()
    {
        tracing::warn!("resolution: {w}x{h} is not one of the sizes offered; the one saved in the title is used");
    }
    let cfg = wool_core::Config::load().ok()?;
    let settings = crate::translate::settings_path(&cfg, &[game_dir.unwrap_or(Path::new(".")).to_owned()]);
    let (w, h) = wool_hle::settings::output_size_in(&settings)?;
    (!wool_game::settings::title_lists(w, h)).then_some((w, h))
}

/// Loads `winmm.dll` (a proxy beside `wool.exe`, else Windows' own) and the
/// mods that have to come first, in that order; the others are returned.
/// `host` (from `host_name::apply`, called before anything else that can load
/// a mod) is dropped, and the main module's real name back, when they are
/// loaded.
pub fn load_first(host: crate::host_name::Guard) -> LateMods {
    load_winmm(host.shown_as());
    let late = load_mods();
    drop(host);
    late
}

/// Loads (or finds) `winmm.dll` and says which one it is: the proxy beside
/// `wool.exe`, loaded by its full path, or Windows' own.
#[cfg(windows)]
fn load_winmm(host_name: Option<&str>) {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::LibraryLoader::{GetModuleFileNameW, GetModuleHandleW, LoadLibraryW};
    use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;

    fn wide(s: &std::ffi::OsStr) -> Vec<u16> {
        s.encode_wide().chain(Some(0)).collect()
    }
    let beside = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|d| d.join("winmm.dll")))
        .filter(|p| p.is_file());
    let name = wide("winmm.dll".as_ref());
    // SAFETY: NUL-terminated name.
    let mut module = unsafe { GetModuleHandleW(name.as_ptr()) };
    let already = !module.is_null();
    if module.is_null() {
        let target = beside.as_ref().map_or(name.clone(), |p| wide(p.as_os_str()));
        // SAFETY: NUL-terminated path or name.
        module = unsafe { LoadLibraryW(target.as_ptr()) };
    }
    if module.is_null() {
        tracing::warn!("winmm.dll did not load");
        eprintln!("mods: winmm.dll did not load.");
        return;
    }
    let mut path = [0u16; 520];
    // SAFETY: our own buffer and its length.
    let n = unsafe { GetModuleFileNameW(module, path.as_mut_ptr(), path.len() as u32) };
    let path = String::from_utf16_lossy(&path[..n as usize]);
    let mut system = [0u16; 260];
    // SAFETY: our own buffer and its length.
    let n = unsafe { GetSystemDirectoryW(system.as_mut_ptr(), system.len() as u32) };
    let system = String::from_utf16_lossy(&system[..n as usize]).to_ascii_lowercase();
    let is_system = path.to_ascii_lowercase().starts_with(&system);
    let kind = if is_system { "Windows' own" } else { "proxy beside wool" };
    let when = if already { "already loaded at startup" } else { "loaded now" };
    let host = host_name.map_or("real name".to_owned(), |n| format!("shown as {n}"));
    tracing::info!(path = %path, kind, when, host = %host, "winmm.dll");
    println!("mods           winmm.dll: {path} ({kind}, {when}); program {host} while it loaded");
    if is_system && beside.is_some() {
        tracing::warn!("a winmm.dll beside wool.exe exists, but Windows' own is the one loaded");
        println!("mods           winmm.dll beside wool.exe NOT in use: Windows' own was loaded first");
    }
}

#[cfg(not(windows))]
fn load_winmm(_host_name: Option<&str>) {}

/// Points the package's archives at rebuilt copies: every `.rpf` below
/// `WOOL_RPF_DIR` and `<wool-root>\mods\rpf`, at the same path as in the package
/// (`wool_hle::modules::files::redirect_archives`; the first folder wins).
/// None when mods are off (`WOOL_NO_MODS=1`, or an `all-off.txt` in any of the
/// mods folders): then the title reads its own.
/// Call once `G:` is mounted. Returns how many archives are rebuilt copies.
pub fn redirect_archives() -> usize {
    let named = std::env::var_os("WOOL_RPF_DIR").filter(|v| !v.is_empty()).map(PathBuf::from);
    archive_dirs(named, root().as_deref(), wool_modman::env_off(), &mod_dirs())
        .iter()
        .map(|dir| wool_hle::modules::files::redirect_archives(dir))
        .sum()
}

/// The play folder: the one above the executable's.
fn root() -> Option<PathBuf> {
    std::env::current_exe().ok()?.parent()?.parent().map(Path::to_owned)
}

/// The folders rebuilt archives are read from, in order: none when mods are off.
fn archive_dirs(named: Option<PathBuf>, root: Option<&Path>, env_off: bool, mod_dirs: &[PathBuf]) -> Vec<PathBuf> {
    let marker = mod_dirs.iter().find(|dir| wool_modman::is_all_off(dir));
    let dirs: Vec<PathBuf> =
        named.into_iter().chain(root.map(|root| root.join("mods").join(wool_modman::ARCHIVES_DIR))).collect();
    if (env_off || marker.is_some()) && dirs.iter().any(|dir| dir.is_dir()) {
        tracing::info!(env_off, marker = ?marker, "rebuilt archives: off, as mods are");
        return Vec::new();
    }
    dirs
}

/// Whether a file is a mod that drives the DualSense's haptics itself.
fn is_dualsense_mod(path: &Path) -> bool {
    path.file_name().and_then(|n| n.to_str()).is_some_and(|name| {
        wool_hle::modules::gameinput::DUALSENSE_MOD.iter().any(|known| name.eq_ignore_ascii_case(known))
    })
}

/// Loads the `.dll` and `.asi` mods that have to come first ([`mod_dirs`],
/// [`begin`]), unless `WOOL_NO_MODS=1`, and returns the others. What our own
/// hooks have to know of the mods is settled here for both parts, since they
/// are placed between the two.
fn load_mods() -> LateMods {
    if wool_modman::env_off() {
        tracing::info!("mods: off (WOOL_NO_MODS=1)");
        tell_launcher();
        return LateMods::default();
    }
    let late = begin(&mod_dirs(), is_windows_dll, load_library, |event| {
        if let ModEvent::Loaded(ref path) = event
            && is_dualsense_mod(path)
        {
            wool_hle::modules::gameinput::defer_dualsense_haptics_to_mod();
        }
        report(event);
    });
    // In place of the last start's, whatever becomes of this one.
    tell_launcher();
    if late.entries.iter().any(|entry| is_dualsense_mod(&entry.path)) {
        wool_hle::modules::gameinput::defer_dualsense_haptics_to_mod();
    }
    if !late.entries.is_empty() {
        let names: Vec<_> = late.entries.iter().filter_map(|e| e.path.file_name()).collect();
        tracing::info!(
            ?names,
            "mods: these load once the title is ready ({EARLY_FILE} beside a mod names those that must not wait)"
        );
    }
    if late.counts.loaded + late.counts.left + late.entries.len() > 0 {
        let off = quiet_job_hooks(
            |key| std::env::var_os(key).map(|v| v.to_string_lossy().into_owned()),
            std::env::var("WOOL_MODS_KEEP_JOB_HOOKS").ok().as_deref(),
            std::env::var("WOOL_MODS_DISABLE_JOB_HOOKS").ok().as_deref(),
        );
        for key in off {
            // SAFETY: Windows guards its environment block; the switches are
            // read later, when the title's hooks are placed.
            unsafe { std::env::set_var(key, "0") };
        }
    }
    late
}

/// The job-system hooks (from the sister fork) that clash with most ASI
/// mods: with them off, a tester's mods worked again (engine v0.4.3).
const JOB_HOOKS: &[&str] = &[
    "WOOL_JOB_FUTEX",
    "WOOL_TTAS_SPINFIX",
    "WOOL_JOIN_WAKE",
    "WOOL_JOINWAKE_5DF640",
    "WOOL_PHASE_AWARE_SPIN",
    "WOOL_SYSDEP_LINKED_RECHECK",
];

/// Which [`JOB_HOOKS`] `WOOL_MODS_DISABLE_JOB_HOOKS` names: a comma list of
/// switches, with or without their `WOOL_` prefix, any case (`TTAS_SPINFIX`
/// isolates the spin fix alone). `None` when unset, empty or `all`: every
/// hook. Unknown names are reported and skipped.
fn named_job_hooks(list: Option<&str>) -> Option<Vec<&'static str>> {
    let list = list.map(str::trim).filter(|l| !l.is_empty() && !l.eq_ignore_ascii_case("all"))?;
    let mut named = Vec::new();
    for item in list.split(',').map(str::trim).filter(|i| !i.is_empty()) {
        let bare = item.get(..5).filter(|p| p.eq_ignore_ascii_case("WOOL_")).map_or(item, |_| &item[5..]);
        match JOB_HOOKS.iter().copied().find(|key| key[5..].eq_ignore_ascii_case(bare)) {
            Some(key) if !named.contains(&key) => named.push(key),
            Some(_) => {}
            None => tracing::warn!(name = item, known = ?JOB_HOOKS, "mods: WOOL_MODS_DISABLE_JOB_HOOKS names no job-system hook"),
        }
    }
    Some(named)
}

/// Job hooks that act only through another: `wool_hle::joinwake::install`
/// places the `WOOL_JOINWAKE_5DF640` descriptor wait, and returns before it
/// when `WOOL_JOIN_WAKE` is off. Asking for the child alone keeps its parent.
const JOB_HOOK_PARENTS: &[(&str, &str)] = &[("WOOL_JOINWAKE_5DF640", "WOOL_JOIN_WAKE")];

/// A job-hook switch's value that turns it off (what the hooks' own parsers
/// read as off).
fn asks_off(value: &str) -> bool {
    matches!(value.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no")
}

/// With mods loaded, the [`JOB_HOOKS`] the user did not set are turned off,
/// unless `WOOL_MODS_KEEP_JOB_HOOKS=1`. A hook the user set (to a non-empty
/// value) is left as set, so `WOOL_JOB_FUTEX=1` alone keeps that one hook on
/// and the other five off: a one-of-six A/B with the mods' safety kept for
/// the rest. A hook asked for that needs another ([`JOB_HOOK_PARENTS`]) keeps
/// that one too, unless the user set it. `WOOL_MODS_DISABLE_JOB_HOOKS` narrows
/// the hooks turned off to those it names ([`named_job_hooks`]), so a tester
/// can find the one that clashes with their mods and keep the others.
/// `value` reads a switch. Returns the switches to set to `0`.
fn quiet_job_hooks(
    value: impl Fn(&str) -> Option<String>,
    keep: Option<&str>,
    only: Option<&str>,
) -> Vec<&'static str> {
    if keep.is_some_and(|v| v.trim() == "1") {
        tracing::info!("mods: job-system hooks kept (WOOL_MODS_KEEP_JOB_HOOKS=1)");
        return Vec::new();
    }
    let given = |key: &str| value(key).filter(|v| !v.trim().is_empty());
    let mut needed: Vec<&'static str> = Vec::new();
    for &(child, parent) in JOB_HOOK_PARENTS {
        if !given(child).is_some_and(|v| !asks_off(&v)) {
            continue;
        }
        match given(parent) {
            None => needed.push(parent),
            Some(v) if asks_off(&v) => tracing::warn!(
                hook = child,
                parent,
                "mods: a job-system hook was asked for while the hook it acts through is off; it does nothing"
            ),
            Some(_) => {}
        }
    }
    let named = named_job_hooks(only);
    let off: Vec<&'static str> = JOB_HOOKS
        .iter()
        .copied()
        .filter(|key| given(key).is_none() && !needed.contains(key) && named.as_ref().is_none_or(|n| n.contains(key)))
        .collect();
    let kept: Vec<&'static str> = JOB_HOOKS.iter().copied().filter(|key| !off.contains(key)).collect();
    if named.is_some() {
        tracing::info!(off = ?off, kept = ?kept, "mods: job-system hooks off as named (WOOL_MODS_DISABLE_JOB_HOOKS)");
        eprintln!("mods: job-system CPU hooks off while mods are loaded: {off:?} (WOOL_MODS_DISABLE_JOB_HOOKS).");
    } else if !off.is_empty() {
        tracing::info!(
            off = ?off,
            kept = ?kept,
            "mods: job-system hooks off, they clash with ASI mods (WOOL_MODS_KEEP_JOB_HOOKS=1 keeps them)"
        );
        eprintln!("mods: job-system CPU hooks are off while mods are loaded (WOOL_MODS_KEEP_JOB_HOOKS=1 keeps them).");
        if !kept.is_empty() {
            eprintln!("mods: job-system CPU hooks kept as set: {kept:?}.");
        }
        eprintln!("mods: to test one hook with your mods, set it alone, e.g. WOOL_JOB_FUTEX=1.");
        eprintln!(
            "mods: to find the one that clashes, turn off only some, e.g. WOOL_MODS_DISABLE_JOB_HOOKS=WOOL_TTAS_SPINFIX."
        );
    }
    off
}

/// What became of the mods of the launcher's folder at this start, for its Mods page: kept here
/// from the first part to the second, and written after each. A mod that ends the program while it
/// loads leaves the first part's word.
struct Told {
    outcomes: Mutex<Vec<Outcome>>,
}

static TOLD: Told = Told { outcomes: Mutex::new(Vec::new()) };

impl Told {
    /// Takes in `event`, if it is about a mod in `mods`.
    fn hear(&self, event: &ModEvent, mods: &Path) {
        let (path, error) = match event {
            ModEvent::Loaded(path) => (path, None),
            ModEvent::Failed(path, code) => (path, Some(*code)),
            _ => return,
        };
        if path.parent() == Some(mods)
            && let Some(outcome) = Outcome::of(path, error)
        {
            self.outcomes.lock().unwrap_or_else(|e| e.into_inner()).push(outcome);
        }
    }

    /// Writes what is known so far, in place of the last start's.
    fn write(&self, logs: &Path) {
        let outcomes = self.outcomes.lock().unwrap_or_else(|e| e.into_inner());
        if let Err(error) = wool_modman::write_last_start(logs, &outcomes) {
            tracing::warn!(%error, "mods: what became of them could not be written for the launcher");
        }
    }
}

/// Writes for the launcher what became of the mods so far ([`Told`]).
fn tell_launcher() {
    if let Some(root) = root() {
        TOLD.write(&root.join("logs"));
    }
}

/// Logs one mod event and prints its line.
fn report(event: ModEvent) {
    if let Some(root) = root() {
        TOLD.hear(&event, &root.join("mods"));
    }
    match event {
        ModEvent::Loaded(dll) => {
            let name = file_stem(&dll);
            tracing::info!(mod_name = %name, path = %dll.display(), "mod loaded");
            eprintln!("Mod {name} loaded ({}).", dll.display());
        }
        ModEvent::Failed(dll, code) => {
            let name = file_stem(&dll);
            let meaning = error_meaning(code).map(|m| format!(": {m}")).unwrap_or_default();
            tracing::warn!(mod_name = %name, path = %dll.display(), error = code, "mod failed to load");
            eprintln!("Mod {name} did not load (Windows error {code}{meaning}): running without it.");
        }
        ModEvent::LeftToHost { asi, host } => {
            let name = file_stem(&asi);
            let host_file = host.file_name().unwrap_or_default().to_string_lossy();
            tracing::info!(mod_name = %name, path = %asi.display(), host = %host.display(), "mod left to its plugin host");
            eprintln!("Mod {name}: left to {host_file}, which loads the .asi files beside it.");
        }
        ModEvent::Disabled(dll) => {
            let name = file_stem(&dll);
            tracing::info!(mod_name = %name, path = %dll.display(), "mod skipped (disabled)");
            eprintln!("Mod {name}: skipped (disabled).");
        }
        ModEvent::Off(marker) => {
            tracing::info!(marker = %marker.display(), "mods: off");
            eprintln!("mods: off ({} exists)", marker.display());
        }
        ModEvent::Summary { loaded, failed, disabled } => {
            tracing::info!(loaded, failed, disabled, "mods summary");
            eprintln!("mods: {loaded} loaded, {failed} failed, {disabled} disabled");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Counts, JOB_HOOK_PARENTS, JOB_HOOKS, ModEvent, Told, archive_dirs, begin, error_meaning, load_entries,
        named_job_hooks, needs_early, plan_folders, quiet_job_hooks,
    };
    use std::path::{Path, PathBuf};

    /// The switches `set` gives, read as `load_mods` reads them.
    fn env<'a>(set: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |key| set.iter().find(|(k, _)| *k == key).map(|(_, v)| (*v).to_owned())
    }

    #[test]
    fn mods_turn_off_the_job_hooks_the_user_did_not_set() {
        let off = quiet_job_hooks(env(&[("WOOL_JOB_FUTEX", "1")]), None, None);
        assert!(!off.contains(&"WOOL_JOB_FUTEX"));
        assert!(off.contains(&"WOOL_TTAS_SPINFIX"));
        assert_eq!(off.len(), JOB_HOOKS.len() - 1);
        assert!(quiet_job_hooks(env(&[]), Some("1"), None).is_empty());
        // An empty value is not a choice: the hook is turned off with the rest.
        assert_eq!(quiet_job_hooks(env(&[("WOOL_JOB_FUTEX", " ")]), None, None), JOB_HOOKS);
        // A hook the user turned off stays theirs (it is already off).
        assert!(!quiet_job_hooks(env(&[("WOOL_JOB_FUTEX", "0")]), None, None).contains(&"WOOL_JOB_FUTEX"));
    }

    #[test]
    fn each_job_hook_alone_keeps_only_itself_and_what_it_acts_through() {
        for &hook in JOB_HOOKS {
            let off = quiet_job_hooks(env(&[(hook, "1")]), None, None);
            let parent = JOB_HOOK_PARENTS.iter().find(|(child, _)| *child == hook).map(|&(_, parent)| parent);
            let kept: Vec<&str> = JOB_HOOKS.iter().copied().filter(|key| !off.contains(key)).collect();
            let mut expected = vec![hook];
            expected.extend(parent);
            expected.sort_unstable_by_key(|key| JOB_HOOKS.iter().position(|k| k == key));
            assert_eq!(kept, expected, "{hook} alone");
        }
        // The descriptor wait is placed by the join wake: asking for it keeps both.
        let off = quiet_job_hooks(env(&[("WOOL_JOINWAKE_5DF640", "on")]), None, None);
        assert!(!off.contains(&"WOOL_JOIN_WAKE") && !off.contains(&"WOOL_JOINWAKE_5DF640"));
        assert_eq!(off.len(), JOB_HOOKS.len() - 2);
        // Unless the user turned the parent off themselves, or the child off.
        let off = quiet_job_hooks(env(&[("WOOL_JOINWAKE_5DF640", "1"), ("WOOL_JOIN_WAKE", "0")]), None, None);
        assert_eq!(off.len(), JOB_HOOKS.len() - 2);
        assert!(quiet_job_hooks(env(&[("WOOL_JOINWAKE_5DF640", "off")]), None, None).contains(&"WOOL_JOIN_WAKE"));
        // A named list still only narrows what is turned off.
        assert!(quiet_job_hooks(env(&[("WOOL_JOINWAKE_5DF640", "1")]), None, Some("JOIN_WAKE")).is_empty());
    }

    #[test]
    fn a_named_list_turns_off_only_those_job_hooks() {
        // Isolate the spin fix: every other hook stays on.
        assert_eq!(quiet_job_hooks(env(&[]), None, Some("WOOL_TTAS_SPINFIX")), vec!["WOOL_TTAS_SPINFIX"]);
        assert_eq!(
            quiet_job_hooks(env(&[]), None, Some(" ttas_spinfix , WOOL_JOB_FUTEX,bogus,TTAS_SPINFIX ")),
            vec!["WOOL_JOB_FUTEX", "WOOL_TTAS_SPINFIX"]
        );
        // A hook the user set themselves is never overwritten.
        assert!(quiet_job_hooks(env(&[("WOOL_TTAS_SPINFIX", "1")]), None, Some("TTAS_SPINFIX")).is_empty());
        // Unset, empty or `all`: the 0.4.3 default, every hook.
        for all in [None, Some(""), Some("  "), Some("ALL")] {
            assert_eq!(named_job_hooks(all), None);
            assert_eq!(quiet_job_hooks(env(&[]), None, all), JOB_HOOKS);
        }
        // Only unknown names: nothing is turned off.
        assert!(quiet_job_hooks(env(&[]), None, Some("nothing")).is_empty());
        // Keeping them all still wins over a list.
        assert!(quiet_job_hooks(env(&[]), Some("1"), Some("TTAS_SPINFIX")).is_empty());
    }

    fn run(folders: Vec<Vec<&str>>, fail: &[&str]) -> Vec<ModEvent> {
        let folders = folders.into_iter().map(|f| (Vec::new(), f.into_iter().map(PathBuf::from).collect())).collect();
        let mut events = Vec::new();
        let (early, late) = plan_folders(folders, |_| false);
        assert!(early.is_empty());
        load_entries(
            late,
            &mut Counts::default(),
            |p| if fail.iter().any(|f| p.ends_with(f)) { Err(126) } else { Ok(()) },
            |e| events.push(e),
        );
        events
    }

    #[test]
    fn loads_dlls_and_asis_and_skips_duplicate_names() {
        let events = run(vec![vec!["a/menu.dll", "a/trainer.asi"], vec!["b/MENU.dll", "b/other.dll"]], &[]);
        assert_eq!(
            events,
            vec![
                ModEvent::Loaded("a/menu.dll".into()),
                ModEvent::Loaded("a/trainer.asi".into()),
                ModEvent::Loaded("b/other.dll".into()),
            ]
        );
    }

    #[test]
    fn asis_beside_vicehook_are_left_to_it_unless_it_fails() {
        let events = run(vec![vec!["m/x.asi", "m/ViceHook.dll"]], &[]);
        assert_eq!(
            events,
            vec![
                ModEvent::Loaded("m/ViceHook.dll".into()),
                ModEvent::LeftToHost { asi: "m/x.asi".into(), host: "m/ViceHook.dll".into() },
            ]
        );
        let events = run(vec![vec!["m/x.asi", "m/ViceHook.dll"]], &["ViceHook.dll"]);
        assert_eq!(
            events,
            vec![ModEvent::Failed("m/ViceHook.dll".into(), 126), ModEvent::Loaded("m/x.asi".into())]
        );
    }

    /// A temporary folder, removed when dropped.
    struct Temp(PathBuf);

    impl Temp {
        fn new(test: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("wool-mods-{test}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Temp(dir)
        }

        fn write(&self, name: &str, text: &str) -> PathBuf {
            let path = self.0.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, text).unwrap();
            path
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn from(dirs: &[&Path], fail: &[&str]) -> Vec<ModEvent> {
        let dirs: Vec<PathBuf> = dirs.iter().map(|d| d.to_path_buf()).collect();
        let mut events = Vec::new();
        let load = |p: &Path| if fail.iter().any(|f| p.ends_with(f)) { Err(193) } else { Ok(()) };
        begin(&dirs, |_| false, load, |e| events.push(e)).finish(load, |e| events.push(e));
        events
    }

    #[test]
    fn mods_are_looked_for_beside_the_launcher_the_program_and_in_the_users_folder() {
        let p = |s: &str| PathBuf::from(s);
        let exe = p(r"D:\wool\bin\wool.exe");
        let local = || Some(p(r"C:\u\Local"));
        assert_eq!(
            super::mod_dirs_from(None, Some(&exe), local()),
            [p(r"D:\wool\mods"), p(r"D:\wool\bin\mods"), p(r"C:\u\Local\wool\mods")]
        );
        // The named folder comes first, and is not read twice.
        assert_eq!(
            super::mod_dirs_from(Some(p(r"D:\wool\bin\mods")), Some(&exe), None),
            [p(r"D:\wool\bin\mods"), p(r"D:\wool\mods")]
        );
        assert_eq!(super::mod_dirs_from(None, None, None), Vec::<PathBuf>::new());
    }

    /// The same trainer beside the launcher and beside the program: once.
    #[test]
    fn a_file_in_two_folders_loads_from_the_first() {
        let temp = Temp::new("twice");
        let first = temp.write("mods/Trainer.asi", "");
        temp.write("bin/mods/trainer.asi", "");
        let other = temp.write("bin/mods/other.dll", "");
        assert_eq!(
            from(&[&temp.0.join("mods"), &temp.0.join("bin/mods"), &temp.0.join("none")], &[]),
            vec![
                ModEvent::Loaded(first),
                ModEvent::Loaded(other),
                ModEvent::Summary { loaded: 2, failed: 0, disabled: 0 },
            ]
        );
    }

    #[test]
    fn what_has_to_be_there_first_is_told_by_its_name_or_by_the_list() {
        let windows = |name: &str| ["winmm.dll", "dwmapi.dll", "dxgi.dll"].contains(&name);
        for name in ["WINMM.dll", "dwmapi.dll", "dxgi.dll", "XInput1_4.dll", "nvngx_dlssg.dll", "MfgUnlocker.dll"] {
            assert!(needs_early(name, windows, &[]), "{name}");
        }
        for name in ["trainer.asi", "worldsmith.dll", "ViceHook.dll"] {
            assert!(!needs_early(name, windows, &[]), "{name}");
            assert!(needs_early(name, windows, &["other.dll".into(), name.to_uppercase()]), "{name} listed");
            assert!(needs_early(name, windows, &["*".into()]), "{name}: all");
        }
    }

    #[test]
    fn ordinary_mods_wait_and_the_counts_are_of_both_parts() {
        let temp = Temp::new("late");
        let trainer = temp.write("mods/a-trainer.asi", "");
        let proxy = temp.write("mods/winmm.dll", "");
        let named = temp.write("mods/z-named.dll", "");
        temp.write("mods/load-early.txt", "# these first\r\nZ-Named.dll\r\n");
        let (mut first, mut then) = (Vec::new(), Vec::new());
        let late = begin(&[temp.0.join("mods")], |name| name == "winmm.dll", |_| Ok(()), |e| first.push(e));
        assert_eq!(first, vec![ModEvent::Loaded(proxy), ModEvent::Loaded(named)]);
        late.finish(|_| Ok(()), |e| then.push(e));
        assert_eq!(
            then,
            vec![ModEvent::Loaded(trainer), ModEvent::Summary { loaded: 3, failed: 0, disabled: 0 }]
        );
    }

    /// The host and the `.asi` files beside it stay together, early or late.
    #[test]
    fn the_asis_of_a_host_go_with_it() {
        let folder = || vec![(Vec::new(), vec!["m/x.asi".into(), "m/ViceHook.dll".into(), "m/y.dll".into()])];
        let names = |entries: &[super::Entry]| -> Vec<String> {
            entries.iter().map(|e| e.path.file_name().unwrap().to_string_lossy().into_owned()).collect()
        };
        let (early, late) = plan_folders(folder(), |p: &Path| p.ends_with("ViceHook.dll"));
        assert_eq!(names(&early), ["ViceHook.dll", "x.asi"]);
        assert_eq!(names(&late), ["y.dll"]);
        let (early, late) = plan_folders(folder(), |p: &Path| p.ends_with("x.asi"));
        assert!(early.is_empty());
        assert_eq!(names(&late), ["ViceHook.dll", "y.dll", "x.asi"]);
    }

    #[test]
    fn a_missing_or_empty_mods_folder_reports_nothing() {
        let temp = Temp::new("empty");
        assert_eq!(from(&[&temp.0.join("mods")], &[]), vec![]);
        temp.write("mods/readme.txt", "");
        temp.write("mods/load-order.txt", "gone.dll\n");
        std::fs::create_dir_all(temp.0.join("mods/disabled")).unwrap();
        assert_eq!(from(&[&temp.0.join("mods")], &[]), vec![]);
    }

    #[test]
    fn follows_the_load_order_skips_disabled_and_counts() {
        let temp = Temp::new("order");
        let a = temp.write("mods/a.dll", "");
        let b = temp.write("mods/b.asi", "");
        let c = temp.write("mods/c.dll", "");
        let off = temp.write("mods/disabled/d.dll", "");
        temp.write("mods/removed/e.dll", "");
        temp.write("mods/load-order.txt", "# first\r\n\r\nC.DLL\r\nunknown.dll\r\nd.dll\r\nc.dll\r\n");
        assert_eq!(
            from(&[&temp.0.join("mods")], &["a.dll"]),
            vec![
                ModEvent::Loaded(c),
                ModEvent::Failed(a, 193),
                ModEvent::Loaded(b),
                ModEvent::Disabled(off),
                ModEvent::Summary { loaded: 2, failed: 1, disabled: 1 },
            ]
        );
    }

    #[test]
    fn the_off_marker_of_any_folder_turns_every_folder_off() {
        let temp = Temp::new("off");
        temp.write("one/a.dll", "");
        temp.write("two/b.dll", "");
        let marker = temp.write("two/all-off.txt", "");
        assert_eq!(from(&[&temp.0.join("one"), &temp.0.join("two")], &[]), vec![ModEvent::Off(marker)]);
    }

    /// All mods off is all of them: no rebuilt archive either, from any folder.
    #[test]
    fn mods_off_leaves_the_titles_own_archives() {
        let temp = Temp::new("archives-off");
        temp.write("mods/rpf/data/a.rpf", "");
        temp.write("named/data/b.rpf", "");
        let named = || Some(temp.0.join("named"));
        let folders = [temp.0.join("mods"), temp.0.join("bin/mods")];
        let dirs = |env_off: bool| archive_dirs(named(), Some(&temp.0), env_off, &folders);
        let both = vec![temp.0.join("named"), temp.0.join("mods").join("rpf")];
        assert_eq!(dirs(false), both);
        assert!(dirs(true).is_empty());
        for folder in ["mods", "bin/mods"] {
            let marker = temp.write(&format!("{folder}/all-off.txt"), "");
            assert!(dirs(false).is_empty(), "{folder}");
            std::fs::remove_file(marker).unwrap();
        }
        assert_eq!(dirs(false), both);
        assert!(archive_dirs(None, None, false, &folders).is_empty());
    }

    /// The launcher is told of its own folder's mods, first of one part, then of both.
    #[test]
    fn the_launcher_is_told_what_became_of_its_mods() {
        let temp = Temp::new("told");
        let (mods, logs) = (temp.0.join("mods"), temp.0.join("logs"));
        std::fs::create_dir_all(&logs).unwrap();
        temp.write("mods/winmm.dll", "");
        temp.write("mods/a.asi", "");
        temp.write("mods/broken.dll", "");
        temp.write("mods/disabled/off.dll", "");
        temp.write("bin/mods/elsewhere.dll", "");
        temp.write("logs/mods-last-start.txt", "failed 126\t1\t1\tolder.dll\r\n");
        let told = Told { outcomes: Default::default() };
        let load = |p: &Path| if p.ends_with("broken.dll") { Err(126) } else { Ok(()) };
        let known = || -> Vec<(String, Option<u32>)> {
            told.write(&logs);
            wool_modman::read_last_start(&logs).into_iter().map(|o| (o.name, o.error)).collect()
        };
        let folders = [mods.clone(), temp.0.join("bin/mods")];
        let late = begin(&folders, |name| name == "winmm.dll", load, |e| told.hear(&e, &mods));
        assert_eq!(known(), [("winmm.dll".into(), None)]);
        late.finish(load, |e| told.hear(&e, &mods));
        assert_eq!(
            known(),
            [("winmm.dll".into(), None), ("a.asi".into(), None), ("broken.dll".into(), Some(126))]
        );
    }

    #[test]
    fn names_the_usual_load_errors() {
        for code in [126, 127, 193] {
            assert!(error_meaning(code).is_some());
        }
        assert_eq!(error_meaning(5), None);
    }
}
