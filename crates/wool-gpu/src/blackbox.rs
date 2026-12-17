//! The black box: what a report of a crash, a hang, a GPU failure or the
//! capture key needs to say which build ran and how it was set.
//!
//! - At start: one line with every `WOOL_*` variable, and one with the
//!   exe's SHA-256, hashed on a short-lived thread so the launch does not
//!   wait for it ([`start`]).
//! - The Windows user-profile path is written as `%USERPROFILE%` in what
//!   this module writes ([`mask_profile`]), so a report can be passed on.
//! - On a crash, a hang, a host GPU failure or the capture key: one folder,
//!   `<root>\reports\<YYYYMMDD-HHMMSS>-<kind>\`, with what the event needs
//!   to be read later ([`pack`]). Nothing runs for it until such an event.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::SystemTime;

/// The exe's SHA-256 (upper-case hex) once the start thread has it.
static EXE_SHA256: OnceLock<String> = OnceLock::new();

/// Every `WOOL_*` variable of the process, sorted by name.
pub fn wool_env() -> Vec<(String, String)> {
    let mut vars: Vec<(String, String)> = std::env::vars_os()
        .filter_map(|(k, v)| Some((k.into_string().ok()?, v.to_string_lossy().into_owned())))
        .filter(|(k, _)| k.starts_with("WOOL_"))
        .collect();
    vars.sort();
    vars
}

/// The start line of the `WOOL_*` variables: `NAME=value`, split on `", "`.
fn env_line(vars: &[(String, String)]) -> String {
    let list: Vec<String> = vars.iter().map(|(k, v)| format!("{k}={v}")).collect();
    format!(
        "environment    WOOL_* variables ({}): {}",
        vars.len(),
        if list.is_empty() { "none".to_owned() } else { list.join(", ") }
    )
}

/// `text` with every occurrence of `profile` (ASCII case ignored, as
/// Windows paths are) written as `%USERPROFILE%`. An empty or very short
/// `profile` changes nothing.
fn mask_profile_in(text: &str, profile: &str) -> String {
    // A match starts at the profile's first byte, ASCII (a drive letter),
    // and ends where its last byte matched exactly: UTF-8 stays whole.
    String::from_utf8(mask_bytes_in(text.as_bytes(), profile)).unwrap_or_else(|_| text.to_owned())
}

/// [`mask_profile_in`] on bytes, for a copied log of any encoding that
/// keeps ASCII as ASCII.
fn mask_bytes_in(data: &[u8], profile: &str) -> Vec<u8> {
    let needle = profile.trim_end_matches(['\\', '/']).as_bytes();
    if needle.len() < 4 {
        return data.to_vec();
    }
    let first = needle[0].to_ascii_lowercase();
    let mut out = Vec::with_capacity(data.len());
    let (mut from, mut i) = (0, 0);
    while i + needle.len() <= data.len() {
        if data[i].to_ascii_lowercase() == first && data[i..i + needle.len()].eq_ignore_ascii_case(needle) {
            out.extend_from_slice(&data[from..i]);
            out.extend_from_slice(b"%USERPROFILE%");
            i += needle.len();
            from = i;
        } else {
            i += 1;
        }
    }
    out.extend_from_slice(&data[from..]);
    out
}

/// The user's profile path, or nothing to mask.
fn profile() -> String {
    std::env::var("USERPROFILE").unwrap_or_default()
}

/// `text` with the user-profile path written as `%USERPROFILE%`.
pub fn mask_profile(text: &str) -> String {
    match std::env::var("USERPROFILE") {
        Ok(profile) => mask_profile_in(text, &profile),
        Err(_) => text.to_owned(),
    }
}

/// The exe's SHA-256, if the start thread has finished it.
pub fn exe_sha256() -> Option<&'static str> {
    EXE_SHA256.get().map(String::as_str)
}

/// The title's build as the start line has it.
static BUILD: OnceLock<String> = OnceLock::new();

/// Keeps the title's build line, for the report key's `frame.txt`.
pub fn note_build(build: String) {
    let _ = BUILD.set(build);
}

pub fn build() -> Option<&'static str> {
    BUILD.get().map(String::as_str)
}

/// The title's `settings.ini`, once the data folder is known.
pub fn settings_file() -> Option<PathBuf> {
    TITLE_DATA.get().map(|dir| dir.join("settings.ini"))
}

/// SHA-256 of the file at `path`, read in 1 MiB pieces, through the
/// system's own hashing (`bcrypt.dll`).
fn sha256_file(path: &std::path::Path) -> std::io::Result<[u8; 32]> {
    use std::io::Read;
    use windows_sys::Win32::Security::Cryptography::{
        BCRYPT_HASH_HANDLE, BCRYPT_SHA256_ALG_HANDLE, BCryptCreateHash, BCryptDestroyHash,
        BCryptFinishHash, BCryptHashData,
    };
    let failed = |what: &str, status: i32| std::io::Error::other(format!("{what}: status {status:#010x}"));
    let mut file = std::fs::File::open(path)?;
    let mut hash: BCRYPT_HASH_HANDLE = std::ptr::null_mut();
    // SAFETY: the SHA-256 pseudo-handle needs no opening; with no hash
    // object given, the system keeps its own.
    let status = unsafe { BCryptCreateHash(BCRYPT_SHA256_ALG_HANDLE, &mut hash, std::ptr::null_mut(), 0, std::ptr::null(), 0, 0) };
    if status < 0 {
        return Err(failed("BCryptCreateHash", status));
    }
    let result = (|| {
        let mut buffer = vec![0u8; 1 << 20];
        loop {
            let n = file.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            // SAFETY: `hash` is open; `n` bytes of `buffer` are read.
            let status = unsafe { BCryptHashData(hash, buffer.as_ptr(), n as u32, 0) };
            if status < 0 {
                return Err(failed("BCryptHashData", status));
            }
        }
        let mut digest = [0u8; 32];
        // SAFETY: `hash` is open; the output is a SHA-256's 32 bytes.
        let status = unsafe { BCryptFinishHash(hash, digest.as_mut_ptr(), 32, 0) };
        if status < 0 {
            return Err(failed("BCryptFinishHash", status));
        }
        Ok(digest)
    })();
    // SAFETY: created above, destroyed once.
    unsafe { BCryptDestroyHash(hash) };
    result
}

fn hex_upper(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02X}")).collect()
}

/// At start: the `WOOL_*` line now, and the exe's hash line from a
/// short-lived thread when it has read the file.
pub fn start() {
    let _ = STARTED.set(SystemTime::now());
    let _ = PLAY_LOG.set(stderr_file());
    println!("{}", mask_profile(&env_line(&wool_env())));
    let spawned = std::thread::Builder::new().name("wool-exe-hash".into()).spawn(|| {
        let Ok(exe) = std::env::current_exe() else {
            println!("exe            sha256 not known: the exe's path is not known");
            return;
        };
        let size = std::fs::metadata(&exe).map_or(0, |m| m.len());
        match sha256_file(&exe) {
            Ok(digest) => {
                let hex = hex_upper(&digest);
                println!(
                    "{}",
                    mask_profile(&format!("exe            sha256 {hex} ({size} bytes, {})", exe.display()))
                );
                let _ = EXE_SHA256.set(hex);
            }
            Err(e) => println!("exe            sha256 not known: {e}"),
        }
    });
    if let Err(e) = spawned {
        println!("exe            sha256 not known: no thread for it ({e})");
    }
}

// The report folder.

/// What a report is for; its folder's name ends in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Crash,
    Hang,
    Gpu,
    Key,
}

impl Kind {
    const ALL: [Kind; 4] = [Kind::Crash, Kind::Hang, Kind::Gpu, Kind::Key];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Crash => "crash",
            Kind::Hang => "hang",
            Kind::Gpu => "gpu",
            Kind::Key => "key",
        }
    }

    /// The least time between two reports of the kind: the key may be
    /// pressed again soon; the events are written once a minute at most.
    fn gap_s(self) -> u64 {
        if self == Kind::Key { 5 } else { 60 }
    }
}

/// Report folders kept: the newest of the key's, and the newest of the
/// other kinds together.
const KEEP: usize = 10;
/// The most of a log a report copies, from its end; a key report's play log
/// is shorter.
const LOG_MAX: u64 = 64 << 20;
const KEY_LOG_MAX: u64 = 256 << 10;
/// The game's own dump is taken only below this size.
const DUMP_MAX: u64 = 256 << 20;
/// The files a report folder holds besides the game's own (named `game-…`):
/// the only ones the retention removes.
const OWN_FILES: [&str; 10] = [
    "why.txt",
    "play.log",
    "prepare.log",
    "settings.ini",
    "crashes.log",
    "stalls.log",
    "env.txt",
    "exe.txt",
    "frame.png",
    "frame.txt",
];

/// A report being written: another (a crash inside one) is not begun.
static PACKING: AtomicBool = AtomicBool::new(false);
/// When each kind's last report was begun, in Unix seconds.
static LAST: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
/// The title's data folder (`<data>\<title id>`): `settings.ini`,
/// `crashes.log`, and the game's own dumps in `temp\`.
static TITLE_DATA: OnceLock<PathBuf> = OnceLock::new();
/// When the run began ([`start`]): the game's files written since are this
/// run's.
static STARTED: OnceLock<SystemTime> = OnceLock::new();
/// The file behind stderr, found at start, so an event never asks.
static PLAY_LOG: OnceLock<Option<PathBuf>> = OnceLock::new();

/// Where the title's data is: `dir` holds `settings.ini` and `crashes.log`.
/// Also takes the game's own dump of the last crash, if it was written
/// after that crash's report (the game writes it after ours).
pub fn use_title_data(dir: PathBuf) {
    if TITLE_DATA.set(dir.clone()).is_err() {
        return;
    }
    let Some(root) = root() else { return };
    let _ = std::thread::Builder::new().name("wool-report-dumps".into()).spawn(move || {
        if let Some(note) = pick_up_game_dumps(&root.join("reports"), &dir.join("temp"), &profile()) {
            println!("report         {note}");
        }
    });
}

/// For a CPU crash (`wool_loader`'s unhandled-exception report): its
/// report folder.
pub fn pack_crash(text: &str) {
    let _ = pack(Kind::Crash, text);
}

/// Unix seconds now.
fn unix_now() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The folder reports go under: `WOOL_ROOT`, else the exe's folder (its
/// parent when that is `bin`).
fn root() -> Option<PathBuf> {
    if let Some(root) = std::env::var_os("WOOL_ROOT").filter(|r| !r.is_empty()) {
        return Some(root.into());
    }
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let root = if dir.file_name().is_some_and(|n| n.eq_ignore_ascii_case("bin")) {
        dir.parent().unwrap_or(dir)
    } else {
        dir
    };
    Some(root.to_path_buf())
}

/// The file behind the process's stderr when it is a disk file (the
/// launcher's log); `None` for a pipe (the `.bat` files' `Tee-Object`) or a
/// console. Asked once, at start: asking for a pipe's name can wait on a
/// write in progress.
fn stderr_file() -> Option<PathBuf> {
    use std::os::windows::io::AsRawHandle;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetFileType(file: *mut std::ffi::c_void) -> u32;
        fn GetFinalPathNameByHandleW(file: *mut std::ffi::c_void, path: *mut u16, len: u32, flags: u32) -> u32;
    }
    const FILE_TYPE_DISK: u32 = 1;
    let handle = std::io::stderr().as_raw_handle();
    // SAFETY: a plain query of our own handle.
    if unsafe { GetFileType(handle) } != FILE_TYPE_DISK {
        return None;
    }
    let mut path = vec![0u16; 1024];
    // SAFETY: as above; the buffer's length is passed.
    let n = unsafe { GetFinalPathNameByHandleW(handle, path.as_mut_ptr(), path.len() as u32, 0) } as usize;
    if n == 0 || n >= path.len() {
        return None;
    }
    let path = String::from_utf16_lossy(&path[..n]);
    Some(PathBuf::from(match path.strip_prefix(r"\\?\UNC\") {
        Some(share) => format!(r"\\{share}"),
        None => path.strip_prefix(r"\\?\").unwrap_or(&path).to_owned(),
    }))
}

/// The newest file in `dir` whose name starts with `prefix` and ends in
/// `.log`.
fn newest_log(dir: &Path, prefix: &str) -> Option<PathBuf> {
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| {
            let name = e.file_name().to_string_lossy().to_ascii_lowercase();
            name.starts_with(prefix) && name.ends_with(".log")
        })
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .max_by_key(|(at, _)| *at)
        .map(|(_, path)| path)
}

/// The local time as a folder's stamp (`YYYYMMDD-HHMMSS`) and as text.
fn local_now() -> (String, String) {
    use windows_sys::Win32::Foundation::SYSTEMTIME;
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    // SAFETY: a zeroed SYSTEMTIME is valid; the call fills it.
    let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() };
    // SAFETY: as above.
    unsafe { GetLocalTime(&mut t) };
    let (y, mo, d, h, mi, s) = (t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond);
    (format!("{y:04}{mo:02}{d:02}-{h:02}{mi:02}{s:02}"), format!("{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}:{s:02}"))
}

/// The kind a report folder's name says (`YYYYMMDD-HHMMSS-kind`, with
/// `-N` after it for a second one in the same second); `None` for a
/// folder that is not one of ours.
fn report_kind(name: &str) -> Option<Kind> {
    let stamp = name.get(..15)?.as_bytes();
    let digits = |b: &[u8]| b.iter().all(u8::is_ascii_digit);
    if !(digits(&stamp[..8]) && stamp[8] == b'-' && digits(&stamp[9..])) {
        return None;
    }
    let rest = name.get(15..)?.strip_prefix('-')?;
    let kind = match rest.split_once('-') {
        Some((kind, n)) if !n.is_empty() && digits(n.as_bytes()) => kind,
        Some(_) => return None,
        None => rest,
    };
    Kind::ALL.into_iter().find(|k| k.name() == kind)
}

/// Copies the end of `from` (at most `max` bytes, from a line's start) to
/// `to`, with the profile path masked; says what was taken.
fn copy_tail(from: &Path, to: &Path, max: u64, profile: &str) -> std::io::Result<String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = std::fs::File::open(from)?;
    let len = file.metadata()?.len();
    let skip = len.saturating_sub(max);
    file.seek(SeekFrom::Start(skip))?;
    let mut data = Vec::with_capacity((len - skip) as usize);
    file.take(max).read_to_end(&mut data)?;
    let mut out = Vec::new();
    let mut left_out = 0;
    if skip > 0 {
        let at = data.iter().position(|&b| b == b'\n').map_or(0, |i| i + 1);
        left_out = skip + at as u64;
        out.extend_from_slice(format!("[wooL: the first {left_out} bytes of this file are left out]\n").as_bytes());
        data.drain(..at);
    }
    out.extend(mask_bytes_in(&data, profile));
    std::fs::write(to, &out)?;
    Ok(if left_out > 0 {
        format!("its last {} of {len} bytes", len - left_out)
    } else {
        format!("{len} bytes")
    })
}

/// What a report needs to find, and how to mask.
struct Places {
    root: PathBuf,
    title_data: Option<PathBuf>,
    /// `WOOL_DATA_DIR`, where `stalls.log` is.
    data_dir: Option<PathBuf>,
    play_log: Option<PathBuf>,
    profile: String,
    started: Option<SystemTime>,
}

impl Places {
    fn now() -> Option<Places> {
        Some(Places {
            root: root()?,
            title_data: TITLE_DATA.get().cloned(),
            data_dir: std::env::var_os("WOOL_DATA_DIR").filter(|d| !d.is_empty()).map(PathBuf::from),
            play_log: PLAY_LOG.get().cloned().flatten(),
            profile: profile(),
            started: STARTED.get().copied(),
        })
    }
}

/// Whether a report of a kind begun at `last` (0: never) lets another
/// begin at `now`.
fn gap_passed(kind: Kind, last: u64, now: u64) -> bool {
    last == 0 || now >= last + kind.gap_s()
}

/// Writes a report folder for `kind`, with `text` (the crash's lines, the
/// stall report, the failure) in `why.txt`; returns the folder.
///
/// Best-effort throughout: a file that cannot be copied is noted in
/// `why.txt` and the rest goes on. No lock of the layer is taken and
/// nothing new is loaded, so a crash may call it. One report at a time;
/// another kind's report that comes during it is not written.
pub fn pack(kind: Kind, text: &str) -> Option<PathBuf> {
    let now = unix_now();
    let last = &LAST[kind as usize];
    if !gap_passed(kind, last.load(Ordering::Relaxed), now) {
        eprintln!("report         {} report not written: one was begun less than {} s ago", kind.name(), kind.gap_s());
        return None;
    }
    if PACKING.swap(true, Ordering::Acquire) {
        eprintln!("report         {} report not written: another report is being written", kind.name());
        return None;
    }
    last.store(now, Ordering::Relaxed);
    let folder = Places::now().and_then(|places| pack_in(&places, kind, text, local_now()));
    PACKING.store(false, Ordering::Release);
    match &folder {
        Some(folder) => eprintln!("report         {} report written: {}", kind.name(), mask_profile(&folder.display().to_string())),
        None => eprintln!("report         {} report could not be written", kind.name()),
    }
    folder
}

fn pack_in(places: &Places, kind: Kind, text: &str, (stamp, when): (String, String)) -> Option<PathBuf> {
    use std::io::Write;
    let reports = places.root.join("reports");
    std::fs::create_dir_all(&reports).ok()?;
    let base = format!("{stamp}-{}", kind.name());
    let mut folder = reports.join(&base);
    for n in 2..100 {
        if !folder.exists() {
            break;
        }
        folder = reports.join(format!("{base}-{n}"));
    }
    std::fs::create_dir(&folder).ok()?;
    let mask = |s: &str| mask_profile_in(s, &places.profile);
    let sha = exe_sha256().unwrap_or("not known yet (the start thread had not finished)");
    // `why.txt` first, so a report cut short still says what it is for.
    let why = folder.join("why.txt");
    let head = format!(
        "wooL report: {}\ntime: {when} (local), process {}\nexe sha256: {sha}\n\n{}\n\nfiles:\n",
        kind.name(),
        std::process::id(),
        mask(text.trim_end())
    );
    let _ = std::fs::write(&why, head);
    let mut notes = Vec::new();
    let mut copy = |name: &str, from: Option<PathBuf>, max: u64| {
        let note = match from {
            None => "none found".to_owned(),
            Some(from) => match copy_tail(&from, &folder.join(name), max, &places.profile) {
                Ok(taken) => format!("from {} ({taken})", mask(&from.display().to_string())),
                Err(e) => format!("not copied from {}: {e}", mask(&from.display().to_string())),
            },
        };
        notes.push(format!("  {name}: {note}"));
    };
    let logs = places.root.join("logs");
    let play = places.play_log.clone().or_else(|| newest_log(&logs, "wool-series"));
    copy("play.log", play, if kind == Kind::Key { KEY_LOG_MAX } else { LOG_MAX });
    copy("prepare.log", newest_log(&logs, "wool-prepare-"), LOG_MAX);
    let in_title = |name: &str| places.title_data.as_ref().map(|d| d.join(name)).filter(|p| p.is_file());
    copy("settings.ini", in_title("settings.ini"), LOG_MAX);
    copy("crashes.log", in_title("crashes.log"), LOG_MAX);
    let stalls = places.data_dir.as_ref().map(|d| d.join("stalls.log")).filter(|p| p.is_file());
    copy("stalls.log", stalls, LOG_MAX);
    let env: String = wool_env().iter().map(|(k, v)| format!("{k}={v}\n")).collect();
    let written = std::fs::write(folder.join("env.txt"), mask(&env));
    notes.push(format!("  env.txt: {}", written.map_or_else(|e| format!("not written: {e}"), |()| "written".into())));
    let exe = std::env::current_exe().ok();
    let size = exe.as_ref().and_then(|e| std::fs::metadata(e).ok()).map_or(0, |m| m.len());
    let exe_text = format!(
        "path: {}\nsize: {size} bytes\nsha256: {sha}\n",
        exe.as_ref().map_or("not known".into(), |e| mask(&e.display().to_string()))
    );
    let written = std::fs::write(folder.join("exe.txt"), exe_text);
    notes.push(format!("  exe.txt: {}", written.map_or_else(|e| format!("not written: {e}"), |()| "written".into())));
    // The game's own dump and crash log of this run (a crash's come after
    // ours: [`use_title_data`] takes them at the next start).
    if kind != Kind::Key
        && let (Some(dir), Some(started)) = (&places.title_data, places.started)
    {
        notes.extend(copy_game_dumps(&dir.join("temp"), &folder, started, None, &places.profile));
    }
    if let Ok(mut file) = std::fs::OpenOptions::new().append(true).open(&why) {
        let _ = writeln!(file, "{}", notes.join("\n"));
    }
    keep_newest(&reports, kind == Kind::Key);
    Some(folder)
}

/// Copies the game's dumps (`*.dmp`) and crash logs (`*.crash.log`) from
/// `temp` written from `since` (and before `until`, if given), below
/// [`DUMP_MAX`], into `folder` as `game-<name>`; the crash logs masked, the
/// dumps as they are. Says what it took.
fn copy_game_dumps(temp: &Path, folder: &Path, since: SystemTime, until: Option<SystemTime>, profile: &str) -> Vec<String> {
    let mut notes = Vec::new();
    let Ok(entries) = std::fs::read_dir(temp) else { return notes };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let lower = name.to_ascii_lowercase();
        let crash_log = lower.ends_with(".crash.log");
        if !(crash_log || lower.ends_with(".dmp")) {
            continue;
        }
        let Ok(meta) = entry.metadata() else { continue };
        let Ok(at) = meta.modified() else { continue };
        if at < since || until.is_some_and(|until| at > until) {
            continue;
        }
        if meta.len() >= DUMP_MAX {
            notes.push(format!("  game-{name}: not taken, {} bytes", meta.len()));
            continue;
        }
        let to = folder.join(format!("game-{name}"));
        let done = if crash_log {
            copy_tail(&entry.path(), &to, DUMP_MAX, profile).map(|_| ())
        } else {
            std::fs::copy(entry.path(), &to).map(|_| ())
        };
        notes.push(match done {
            Ok(()) => format!("  game-{name}: {} bytes{}", meta.len(), if crash_log { "" } else { " (as written, not masked)" }),
            Err(e) => format!("  game-{name}: not copied: {e}"),
        });
    }
    notes
}

/// The game writes its dump after our crash report: at the next start, the
/// newest crash report without one gets the dump written in the ten
/// minutes after it.
fn pick_up_game_dumps(reports: &Path, temp: &Path, profile: &str) -> Option<String> {
    let mut crashes: Vec<String> = std::fs::read_dir(reports)
        .ok()?
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| report_kind(n) == Some(Kind::Crash))
        .collect();
    crashes.sort();
    let folder = reports.join(crashes.last()?);
    let has_game_files = std::fs::read_dir(&folder)
        .ok()?
        .flatten()
        .any(|e| e.file_name().to_string_lossy().starts_with("game-"));
    if has_game_files {
        return None;
    }
    let made = std::fs::metadata(&folder).ok()?.created().ok()?;
    let notes = copy_game_dumps(temp, &folder, made, Some(made + std::time::Duration::from_secs(600)), profile);
    if notes.is_empty() {
        return None;
    }
    if let Ok(mut file) = std::fs::OpenOptions::new().append(true).open(folder.join("why.txt")) {
        use std::io::Write;
        let _ = writeln!(file, "taken at the next start:\n{}", notes.join("\n"));
    }
    Some(format!("the game's own dump of the last crash added to {}", mask_profile_in(&folder.display().to_string(), profile)))
}

/// Keeps the newest [`KEEP`] report folders of the key (`key`) or of the
/// other kinds. An older one loses only the files a report writes; the
/// folder goes only when that leaves it empty. Nothing else in `reports`
/// is touched.
fn keep_newest(reports: &Path, key: bool) {
    let Ok(entries) = std::fs::read_dir(reports) else { return };
    let mut names: Vec<String> = entries
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| report_kind(n).is_some_and(|k| (k == Kind::Key) == key))
        .collect();
    // The stamp leads the name: by name is by time, oldest first.
    names.sort();
    let old = names.len().saturating_sub(KEEP);
    for name in &names[..old] {
        let folder = reports.join(name);
        if let Ok(files) = std::fs::read_dir(&folder) {
            for file in files.flatten() {
                let name = file.file_name().to_string_lossy().into_owned();
                if file.path().is_file() && (OWN_FILES.contains(&name.as_str()) || name.starts_with("game-")) {
                    let _ = std::fs::remove_file(file.path());
                }
            }
        }
        let _ = std::fs::remove_dir(&folder);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_env_line_lists_every_pair_or_says_none() {
        let vars = [("WOOL_A".to_owned(), "1".to_owned()), ("WOOL_B".to_owned(), "x y".to_owned())];
        assert_eq!(env_line(&vars), "environment    WOOL_* variables (2): WOOL_A=1, WOOL_B=x y");
        assert_eq!(env_line(&[]), "environment    WOOL_* variables (0): none");
    }

    #[test]
    fn the_profile_path_is_masked_whatever_its_case() {
        let profile = r"C:\Users\someone";
        let text = r"exe at C:\Users\someone\x.exe and c:\users\SOMEONE\y; D:\Other";
        assert_eq!(
            mask_profile_in(text, profile),
            r"exe at %USERPROFILE%\x.exe and %USERPROFILE%\y; D:\Other"
        );
        // A trailing separator on the variable does not stop the match.
        assert_eq!(mask_profile_in(r"C:\Users\someone\a", r"C:\Users\someone\"), r"%USERPROFILE%\a");
        // Nothing to mask, or no usable profile: unchanged.
        assert_eq!(mask_profile_in("plain", profile), "plain");
        assert_eq!(mask_profile_in(r"C:\a", ""), r"C:\a");
        // Text that is not ASCII around the match keeps its characters.
        assert_eq!(mask_profile_in("é C:\\Users\\someone é", profile), "é %USERPROFILE% é");
    }

    /// A folder of this test's own under the system's temp folder, empty.
    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("wool-blackbox-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn places(root: &Path) -> Places {
        let title = root.join("data").join("7952987A");
        std::fs::create_dir_all(title.join("temp")).unwrap();
        std::fs::create_dir_all(root.join("logs")).unwrap();
        std::fs::write(title.join("settings.ini"), "upscaler_mode = performance\n").unwrap();
        std::fs::write(title.join("crashes.log"), "an old crash\n").unwrap();
        std::fs::write(root.join("data").join("stalls.log"), "a stall\n").unwrap();
        std::fs::write(root.join("logs").join("wool-prepare-20261211-100000.log"), "prepared\n").unwrap();
        let play = root.join("logs").join("wool-seriesx-kbm-20261211-100005.log");
        std::fs::write(&play, "line one\nexe at C:\\Users\\Tester\\wool.exe\n").unwrap();
        Places {
            root: root.to_path_buf(),
            title_data: Some(title),
            data_dir: Some(root.join("data")),
            play_log: Some(play),
            profile: r"C:\Users\Tester".into(),
            started: Some(SystemTime::now() - std::time::Duration::from_secs(60)),
        }
    }

    fn stamp(s: &str) -> (String, String) {
        (s.to_owned(), "the time".to_owned())
    }

    #[test]
    fn a_report_folder_holds_the_event_and_the_run_s_files() {
        let root = scratch("layout");
        let places = places(&root);
        std::fs::write(places.title_data.as_ref().unwrap().join("temp").join("x.crash.log"), "game said C:\\Users\\tester\\a").unwrap();
        let folder = pack_in(&places, Kind::Hang, "no present for 10 s at C:\\Users\\Tester\\x", stamp("20261211-120000")).unwrap();
        assert_eq!(folder, root.join("reports").join("20261211-120000-hang"));
        for name in ["why.txt", "play.log", "prepare.log", "settings.ini", "crashes.log", "stalls.log", "env.txt", "exe.txt", "game-x.crash.log"] {
            assert!(folder.join(name).is_file(), "{name} missing");
        }
        let why = std::fs::read_to_string(folder.join("why.txt")).unwrap();
        assert!(why.starts_with("wooL report: hang\n"));
        assert!(why.contains("no present for 10 s at %USERPROFILE%\\x"), "{why}");
        assert!(why.contains("  play.log: from "));
        let play = std::fs::read_to_string(folder.join("play.log")).unwrap();
        assert_eq!(play, "line one\nexe at %USERPROFILE%\\wool.exe\n");
        assert!(std::fs::read_to_string(folder.join("game-x.crash.log")).unwrap().contains("%USERPROFILE%\\a"));
        // A second one in the same second gets its own folder.
        let again = pack_in(&places, Kind::Hang, "again", stamp("20261211-120000")).unwrap();
        assert_eq!(again, root.join("reports").join("20261211-120000-hang-2"));
        // A key report takes no game files and only the log's end.
        let key = pack_in(&places, Kind::Key, "pressed", stamp("20261211-120001")).unwrap();
        assert!(!key.join("game-x.crash.log").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_long_log_is_cut_at_a_line_start_and_says_so() {
        let root = scratch("tail");
        let from = root.join("long.log");
        std::fs::write(&from, "first line\nsecond line\nthird\n").unwrap();
        let to = root.join("cut.log");
        let taken = copy_tail(&from, &to, 15, "").unwrap();
        let cut = std::fs::read_to_string(&to).unwrap();
        // 29 bytes; the last 15 start inside "second line": from "third".
        assert_eq!(cut, "[wooL: the first 23 bytes of this file are left out]\nthird\n");
        assert_eq!(taken, "its last 6 of 29 bytes");
        assert_eq!(copy_tail(&from, &to, 1000, "").unwrap(), "29 bytes");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn retention_keeps_the_newest_ten_and_removes_only_its_own_files() {
        let root = scratch("keep");
        let reports = root.join("reports");
        for i in 0..12 {
            for kind in ["key", "crash"] {
                let folder = reports.join(format!("20261211-1200{i:02}-{kind}"));
                std::fs::create_dir_all(&folder).unwrap();
                std::fs::write(folder.join("why.txt"), "x").unwrap();
                std::fs::write(folder.join("game-a.dmp"), "x").unwrap();
            }
        }
        // A file of the user's in the oldest key report, and a folder that is not a report.
        std::fs::write(reports.join("20261211-120000-key").join("mine.txt"), "keep").unwrap();
        std::fs::create_dir_all(reports.join("notes")).unwrap();
        keep_newest(&reports, true);
        let names = |kind: &str| -> Vec<String> {
            let mut v: Vec<String> = std::fs::read_dir(&reports)
                .unwrap()
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n.ends_with(kind))
                .collect();
            v.sort();
            v
        };
        // The oldest key folder stays for the user's file, emptied of ours.
        let keys = names("-key");
        assert_eq!(keys.len(), 11);
        assert_eq!(keys[0], "20261211-120000-key");
        assert!(!reports.join("20261211-120001-key").exists());
        let oldest: Vec<_> = std::fs::read_dir(reports.join("20261211-120000-key")).unwrap().flatten().map(|e| e.file_name()).collect();
        assert_eq!(oldest, ["mine.txt"]);
        // The other kinds are counted on their own: untouched by a key's retention.
        assert_eq!(names("-crash").len(), 12);
        keep_newest(&reports, false);
        assert_eq!(names("-crash"), (2..12).map(|i| format!("20261211-1200{i:02}-crash")).collect::<Vec<_>>());
        assert!(reports.join("notes").is_dir());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn only_report_names_are_taken_as_reports() {
        assert_eq!(report_kind("20261211-120000-key"), Some(Kind::Key));
        assert_eq!(report_kind("20261211-120000-crash-2"), Some(Kind::Crash));
        assert_eq!(report_kind("20261211-120000-hang-12"), Some(Kind::Hang));
        assert_eq!(report_kind("20261211-120000-gpu"), Some(Kind::Gpu));
        assert_eq!(report_kind("20261211-120000-other"), None);
        assert_eq!(report_kind("20261211-120000-key-"), None);
        assert_eq!(report_kind("20261211-120000-key-x"), None);
        assert_eq!(report_kind("2026121a-120000-key"), None);
        assert_eq!(report_kind("notes"), None);
        assert_eq!(report_kind("20261211-120000"), None);
    }

    #[test]
    fn a_report_is_never_begun_inside_another_nor_too_soon() {
        assert!(gap_passed(Kind::Crash, 0, 5));
        assert!(!gap_passed(Kind::Crash, 100, 159));
        assert!(gap_passed(Kind::Crash, 100, 160));
        assert!(!gap_passed(Kind::Key, 100, 104));
        assert!(gap_passed(Kind::Key, 100, 105));
        PACKING.store(true, Ordering::SeqCst);
        assert_eq!(pack(Kind::Hang, "inside another"), None);
        PACKING.store(false, Ordering::SeqCst);
    }

    #[test]
    fn without_a_log_file_behind_stderr_the_newest_play_log_is_taken() {
        let root = scratch("newest");
        let logs = root.join("logs");
        std::fs::create_dir_all(&logs).unwrap();
        std::fs::write(logs.join("wool-seriesx-kbm-20261211-090000.log"), "old").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(30));
        std::fs::write(logs.join("wool-seriess-xbox-20261211-100000.log"), "new").unwrap();
        std::fs::write(logs.join("wool-prepare-20261211-110000.log"), "prepare").unwrap();
        assert_eq!(newest_log(&logs, "wool-series"), Some(logs.join("wool-seriess-xbox-20261211-100000.log")));
        assert_eq!(newest_log(&logs, "wool-prepare-"), Some(logs.join("wool-prepare-20261211-110000.log")));
        assert_eq!(newest_log(&root.join("none"), "wool-series"), None);
        let mut places = places(&root);
        places.play_log = None;
        let folder = pack_in(&places, Kind::Gpu, "removed", stamp("20261211-120000")).unwrap();
        // `places` wrote a newer play log of its own; that is the one taken.
        assert!(std::fs::read_to_string(folder.join("play.log")).unwrap().starts_with("line one"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_game_s_dump_of_a_crash_is_taken_at_the_next_start() {
        let root = scratch("pickup");
        let places = places(&root);
        let temp = places.title_data.as_ref().unwrap().join("temp");
        let folder = pack_in(&places, Kind::Crash, "a crash", stamp("20261211-120000")).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(30));
        std::fs::write(temp.join("0000.dmp"), "dump").unwrap();
        let note = pick_up_game_dumps(&root.join("reports"), &temp, &places.profile).unwrap();
        assert!(note.contains("added to"));
        assert!(folder.join("game-0000.dmp").is_file());
        assert!(std::fs::read_to_string(folder.join("why.txt")).unwrap().contains("taken at the next start"));
        // Once it has the game's files, nothing more is taken.
        assert_eq!(pick_up_game_dumps(&root.join("reports"), &temp, &places.profile), None);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn sha256_of_a_file_matches_the_known_digest() {
        let dir = std::env::temp_dir().join(format!("wool-blackbox-sha-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("abc.txt");
        std::fs::write(&file, b"abc").unwrap();
        let digest = sha256_file(&file).unwrap();
        let _ = std::fs::remove_file(&file);
        let _ = std::fs::remove_dir(&dir);
        assert_eq!(
            hex_upper(&digest),
            "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD"
        );
    }
}
