//! Updates: the launcher asks once, as it opens, for the latest release
//! (one HTTPS request; nothing is said when it fails). When a newer one is
//! there the page offers it; on the player's word the release's zip is
//! downloaded, checked against its SHA-256 file and unpacked into a folder
//! of its own under the temporary folder.
//!
//! The files are swapped by a copy of the launcher run as the installer
//! (`--install-update`, from `bin\wool-updater.exe`), once the launcher has
//! closed and `wool.exe` is not running: each file that is replaced is first
//! copied to `<root>\backup-<old version>`, and on any error those are put
//! back and the files the release added are removed. The player's own files
//! ([`protected`]) are never written or removed. Then the launcher starts
//! again, told how it went (`--update-result`).
//!
//! The same installer takes the play folder back to a saved version (its
//! `backup-<version>` folder in place of a release): the files it replaces
//! are kept as a backup of the version left, so it can be gone back to.
//! [`saved`] lists the backups, [`prune`] keeps the newest few.
//!
//! A release has two files: `wooL-<version>.zip`, laid out as the play
//! folder (`wool-launcher.exe`, `bin\wool.exe`, ...), and
//! `wooL-<version>.zip.sha256`. Versions before 0.1.1 kept the launcher in
//! `bin`; a swap takes away the launcher left at the other place, so the
//! play folder has one, and going back puts that one back.
//!
//! To try it without publishing, in a development build or one built with
//! the `update-test` feature only ([`TEST_SWITCHES`]): `WOOL_UPDATE_FEED` is
//! read in place of GitHub's answer, a URL or a local file of the same JSON
//! (whose download URLs may be local files too); `WOOL_RELEASES_REPO` asks
//! another repository.

use std::io;
use std::path::{Component, Path, PathBuf};

use serde_json::Value;

/// The repository the releases are published in (`owner/name`).
pub const RELEASES_REPO: &str = "lastpool/wooL-releases";

/// This launcher's version: the workspace's (`Cargo.toml`), raised for each
/// release.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Sent as the User-Agent: the program only, nothing of the player's.
const USER_AGENT: &str = "wooL-launcher";

/// Files of the player's at the root, and folders of theirs under it: an
/// update never writes or removes anything there.
const PROTECTED_FILES: [&str; 4] = ["controls.ini", "bindings.ini", "launcher.json", "game-dir.txt"];
/// The player's own beside the engine: the keyboard's and mouse's files, mods, and
/// the ultrawide patches' options and what they write.
const PROTECTED_IN_BIN: [&str; 4] = ["controls.ini", "bindings.ini", "mods", "ultrawide"];
const PROTECTED_DIRS: [&str; 5] = ["cache", "logs", "reports", "mods", "data"];

/// The launcher's file, at the root of the play folder (or, before 0.1.1,
/// in `bin`), started after the swap.
const LAUNCHER: &str = "wool-launcher.exe";

/// The program's folder under the root: `wool.exe`, the installer, ...
const BIN: &str = "bin";

/// The installer: a copy of the launcher beside it, run while the launcher
/// is closed (never written by a swap, as it runs it).
pub const INSTALLER: &str = "wool-updater.exe";

/// Whether the variables that point updates elsewhere (and local files as
/// downloads) are taken: in a development build, or one built with the
/// `update-test` feature; never in the launcher that is handed out.
const TEST_SWITCHES: bool = cfg!(debug_assertions) || cfg!(feature = "update-test");

/// How many saved versions are kept when the settings say nothing.
pub const KEEP: usize = 3;

/// The largest download taken (bytes), and the most a release unpacks to.
const MOST_DOWNLOADED: u64 = 2 << 30;
const MOST_UNPACKED: u64 = 4 << 30;

/// A release newer than this launcher.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    pub notes: String,
    /// Where its zip and its SHA-256 file are.
    pub zip: String,
    pub sha: String,
}

/// Why an update did not go ahead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fail {
    /// The download failed.
    Download,
    /// The zip does not match its SHA-256 file.
    Checksum,
    /// The zip could not be read or unpacked, or has no launcher.
    Package,
}

impl Fail {
    /// The page's message for it (`t_<key>`).
    pub fn key(self) -> &'static str {
        match self {
            Fail::Download => "updFail",
            Fail::Checksum => "updBad",
            Fail::Package => "updBadZip",
        }
    }
}

fn var(name: &str) -> Option<String> {
    std::env::var(name).ok().map(|v| v.trim().to_owned()).filter(|v| !v.is_empty())
}

/// Where the latest release is asked for.
pub fn feed() -> String {
    if TEST_SWITCHES && let Some(feed) = var("WOOL_UPDATE_FEED") {
        return feed;
    }
    let repo = TEST_SWITCHES.then(|| var("WOOL_RELEASES_REPO")).flatten().unwrap_or_else(|| RELEASES_REPO.to_owned());
    format!("https://api.github.com/repos/{repo}/releases/latest")
}

/// The latest release, if it is newer than this launcher; `None` on any
/// failure.
pub fn check() -> Option<Release> {
    let body = get(&feed(), &mut |_, _| {}).ok()?;
    let json: Value = serde_json::from_slice(&body).ok()?;
    let release = release_of(&json)?;
    newer(&release.version, VERSION).then_some(release)
}

/// A release from GitHub's answer: its tag (a leading `v` dropped), its
/// notes, and its two files.
pub fn release_of(json: &Value) -> Option<Release> {
    let tag = json.get("tag_name")?.as_str()?.trim();
    let version = tag.strip_prefix(['v', 'V']).unwrap_or(tag).to_owned();
    parse_version(&version)?;
    let notes = json.get("body").and_then(Value::as_str).unwrap_or_default().trim().to_owned();
    let assets = json.get("assets")?.as_array()?;
    let url = |name: &str| {
        assets
            .iter()
            .find(|a| a.get("name").and_then(Value::as_str).is_some_and(|n| n.eq_ignore_ascii_case(name)))
            .and_then(|a| a.get("browser_download_url")?.as_str())
            .map(str::to_owned)
    };
    let zip_name = format!("wooL-{version}.zip");
    let zip = url(&zip_name)?;
    let sha = url(&format!("{zip_name}.sha256"))?;
    Some(Release { version, notes, zip, sha })
}

/// `1.2.3`, `1.2.3-beta.1` or `1.2` as its numbers and what follows a `-`.
fn parse_version(v: &str) -> Option<(Vec<u64>, Option<&str>)> {
    let v = v.split_once('+').map_or(v, |(v, _)| v);
    let (core, pre) = match v.split_once('-') {
        Some((core, pre)) => (core, Some(pre).filter(|p| !p.is_empty())),
        None => (v, None),
    };
    let numbers = core.split('.').map(|n| n.parse().ok()).collect::<Option<Vec<u64>>>()?;
    (!numbers.is_empty() && numbers.len() <= 4).then_some((numbers, pre))
}

/// Whether `candidate` is a later version than `current`; a pre-release
/// (`-beta`) is earlier than the same numbers without one.
pub fn newer(candidate: &str, current: &str) -> bool {
    let (Some((a, a_pre)), Some((b, b_pre))) = (parse_version(candidate), parse_version(current)) else {
        return false;
    };
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (a.get(i).copied().unwrap_or(0), b.get(i).copied().unwrap_or(0));
        if x != y {
            return x > y;
        }
    }
    match (a_pre, b_pre) {
        (None, Some(_)) => true,
        (Some(x), Some(y)) => x > y,
        _ => false,
    }
}

/// The SHA-256 of `bytes`, in lower-case hexadecimal.
pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// The hash a `.sha256` file gives: its first word, if that is 64
/// hexadecimal digits (`sha256sum`'s `<hash>  <name>` too).
pub fn expected_sha(text: &str) -> Option<String> {
    let word = text.trim_start_matches('\u{feff}').split_whitespace().next()?;
    (word.len() == 64 && word.bytes().all(|c| c.is_ascii_hexdigit())).then(|| word.to_ascii_lowercase())
}

/// Whether `zip` is the file `sha_file` names.
pub fn verify(zip: &[u8], sha_file: &str) -> bool {
    expected_sha(sha_file).is_some_and(|want| sha256_hex(zip) == want)
}

/// Downloads `release`, checks it, and unpacks it into `staging` (made
/// anew); `progress` is told the bytes so far and of how many (0 when not
/// known).
pub fn fetch(release: &Release, staging: &Path, progress: &mut dyn FnMut(u64, u64)) -> Result<(), Fail> {
    let sha = get(&release.sha, &mut |_, _| {}).map_err(|_| Fail::Download)?;
    let zip = get(&release.zip, progress).map_err(|_| Fail::Download)?;
    if !verify(&zip, &String::from_utf8_lossy(&sha)) {
        return Err(Fail::Checksum);
    }
    let files = unzip(&zip).ok_or(Fail::Package)?;
    if !files.iter().any(|(p, _)| is_launcher(p)) {
        return Err(Fail::Package);
    }
    let _ = std::fs::remove_dir_all(staging);
    for (path, data) in &files {
        let to = staging.join(path);
        if let Some(dir) = to.parent() {
            std::fs::create_dir_all(dir).map_err(|_| Fail::Package)?;
        }
        std::fs::write(&to, data).map_err(|_| Fail::Package)?;
    }
    Ok(())
}

/// Whether `path` (relative to the root) is the installer, which runs while
/// the files are swapped.
fn is_installer(path: &Path) -> bool {
    let parts: Vec<_> = path.iter().map(|p| p.to_string_lossy().to_ascii_lowercase()).collect();
    parts.len() == 2 && parts[0] == BIN && parts[1] == INSTALLER
}

/// Whether `path` (relative to the root) is the launcher: at the root, or
/// in `bin` as before 0.1.1.
fn is_launcher(path: &Path) -> bool {
    launchers().contains(&path.iter().map(|p| p.to_string_lossy().to_ascii_lowercase()).collect::<PathBuf>())
}

/// The launcher's two places, relative to the root: at the root first.
fn launchers() -> [PathBuf; 2] {
    [PathBuf::from(LAUNCHER), Path::new(BIN).join(LAUNCHER)]
}

/// The launcher at the place `files` (relative to the root) do not have it,
/// when they have it at the other: the one a swap of them leaves behind.
fn launcher_left(files: &[PathBuf]) -> Option<PathBuf> {
    let has = |l: &PathBuf| files.iter().any(|f| f.iter().map(|p| p.to_string_lossy().to_ascii_lowercase()).collect::<PathBuf>() == *l);
    let [root, bin] = launchers();
    match (has(&root), has(&bin)) {
        (true, false) => Some(bin),
        (false, true) => Some(root),
        _ => None,
    }
}

/// Whether a path in the play folder (relative to its root) is the
/// player's own: never written or removed by an update. Backups are kept
/// out too.
pub fn protected(rel: &Path) -> bool {
    let parts: Vec<String> = rel
        .components()
        .filter_map(|c| match c {
            Component::Normal(p) => Some(p.to_string_lossy().to_ascii_lowercase()),
            _ => None,
        })
        .collect();
    let Some(first) = parts.first() else { return true };
    PROTECTED_DIRS.contains(&first.as_str())
        || first.starts_with("backup-")
        || (parts.len() == 1 && PROTECTED_FILES.contains(&first.as_str()))
        || (first == BIN && parts.get(1).is_some_and(|p| PROTECTED_IN_BIN.contains(&p.as_str())))
}

/// A name in a zip as a relative path, if it stays inside the folder it is
/// unpacked into.
fn safe_path(name: &str) -> Option<PathBuf> {
    if name.starts_with(['/', '\\']) || name.contains(':') || name.contains('\0') {
        return None;
    }
    let mut path = PathBuf::new();
    for part in name.split(['/', '\\']).filter(|p| !p.is_empty()) {
        if part == "." || part == ".." || part.ends_with(['.', ' ']) {
            return None;
        }
        path.push(part);
    }
    (path.components().count() > 0).then_some(path)
}

fn u16_at(b: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?).into())
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// The files of a zip (stored or deflated, each checked by its CRC), as
/// relative paths. `None` if it cannot be read, a name leaves the folder, or
/// it is encrypted or a zip64. A release laid out in one folder of its own
/// (`wooL-1.2.0\bin\...`) is taken from inside it.
pub fn unzip(zip: &[u8]) -> Option<Vec<(PathBuf, Vec<u8>)>> {
    const END: u32 = 0x0605_4b50;
    const CENTRAL: u32 = 0x0201_4b50;
    const LOCAL: u32 = 0x0403_4b50;
    let from = zip.len().saturating_sub(22 + 0xFFFF);
    let end = (from..=zip.len().checked_sub(22)?).rev().find(|&i| u32_at(zip, i) == Some(END))?;
    let count = u16_at(zip, end + 10)?;
    let mut at = u32_at(zip, end + 16)? as usize;
    let mut files = Vec::new();
    let mut total = 0u64;
    for _ in 0..count {
        if u32_at(zip, at)? != CENTRAL {
            return None;
        }
        let flags = u16_at(zip, at + 8)?;
        let method = u16_at(zip, at + 10)?;
        let crc = u32_at(zip, at + 16)?;
        let (packed, size) = (u32_at(zip, at + 20)?, u32_at(zip, at + 24)?);
        let (name_len, extra_len, note_len) = (u16_at(zip, at + 28)?, u16_at(zip, at + 30)?, u16_at(zip, at + 32)?);
        let local = u32_at(zip, at + 42)? as usize;
        let name = std::str::from_utf8(zip.get(at + 46..at + 46 + name_len)?).ok()?.to_owned();
        at += 46 + name_len + extra_len + note_len;
        if flags & 1 != 0 || packed == u32::MAX || size == u32::MAX || local == u32::MAX as usize {
            return None;
        }
        if name.ends_with(['/', '\\']) {
            continue;
        }
        let path = safe_path(&name)?;
        total += u64::from(size);
        if total > MOST_UNPACKED {
            return None;
        }
        if u32_at(zip, local)? != LOCAL {
            return None;
        }
        let start = local + 30 + u16_at(zip, local + 26)? + u16_at(zip, local + 28)?;
        let data = zip.get(start..start + packed as usize)?;
        let out = match method {
            0 => data.to_vec(),
            8 => {
                let mut out = vec![0u8; size as usize];
                let (done, rc) = zlib_rs::decompress_slice(&mut out, data, zlib_rs::InflateConfig { window_bits: -15 });
                if rc != zlib_rs::ReturnCode::Ok || done.len() != size as usize {
                    return None;
                }
                out
            }
            _ => return None,
        };
        if out.len() != size as usize || zlib_rs::crc32::crc32(0, &out) != crc {
            return None;
        }
        files.push((path, out));
    }
    Some(unwrap_folder(files))
}

/// Files laid out in one folder of their own, taken from inside it when
/// the launcher is there.
fn unwrap_folder(files: Vec<(PathBuf, Vec<u8>)>) -> Vec<(PathBuf, Vec<u8>)> {
    if files.iter().any(|(p, _)| is_launcher(p)) {
        return files;
    }
    let first = |p: &Path| p.components().next().map(|c| c.as_os_str().to_owned());
    let Some(top) = files.first().and_then(|(p, _)| first(p)) else { return files };
    let inside: Option<Vec<_>> = files
        .iter()
        .map(|(p, d)| p.strip_prefix(&top).ok().filter(|r| r.components().count() > 0).map(|r| (r.to_path_buf(), d.clone())))
        .collect();
    match inside {
        Some(inside) if inside.iter().any(|(p, _)| is_launcher(p)) => inside,
        _ => files,
    }
}

/// Every file under `dir`, relative to it.
fn files_under(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        for entry in std::fs::read_dir(&d)? {
            let path = entry?.path();
            if path.is_dir() {
                todo.push(path);
            } else if let Ok(rel) = path.strip_prefix(dir) {
                out.push(rel.to_path_buf());
            }
        }
    }
    out.sort();
    Ok(out)
}

/// `<root>\backup-<version>`, or with `-2`, `-3`... after it if that is taken.
fn backup_dir(root: &Path, version: &str) -> PathBuf {
    let first = root.join(format!("backup-{version}"));
    (2..)
        .map(|n| if n == 2 { first.clone() } else { root.join(format!("backup-{version}-{}", n - 1)) })
        .find(|p| !p.exists())
        .unwrap_or(first)
}

/// In a backup folder, the files the swap that made it added to the play
/// folder (relative to the root, one a line): going back to that version
/// takes them away again, so no newer file (a program of the card's under
/// `bin\shader-replace`, say) is left for the older `wool.exe` to read.
pub const ADDED_LIST: &str = "wool-added.txt";

/// The files a backup folder's [`ADDED_LIST`] names, that a swap may touch.
fn added_list(dir: &Path) -> Vec<PathBuf> {
    let Ok(text) = std::fs::read_to_string(dir.join(ADDED_LIST)) else { return Vec::new() };
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .filter_map(safe_path)
        .filter(|p| !protected(p) && !is_installer(p) && !is_added_list(p))
        .collect()
}

fn is_added_list(path: &Path) -> bool {
    path.components().count() == 1 && path.to_string_lossy().eq_ignore_ascii_case(ADDED_LIST)
}

/// Removes the folders above `rel` (relative to `root`) that are left
/// empty, up to the root.
fn remove_empty_parents(root: &Path, rel: &Path) {
    let mut dir = rel.parent();
    while let Some(d) = dir.filter(|d| d.components().count() > 0) {
        if std::fs::remove_dir(root.join(d)).is_err() {
            break;
        }
        dir = d.parent();
    }
}

/// Swaps the files in `from` (a release unpacked, or a backup folder) into
/// the play folder at `root`, and takes away the files `from`'s
/// [`ADDED_LIST`] names (a backup's: what the version left had added).
/// Each file replaced or taken away is copied to `<root>\backup-<old>`
/// first, and that folder's own list names the files this swap added; on
/// any error the copies are put back and the added files removed. The
/// player's files ([`protected`]) are left alone. Returns the backup folder.
pub fn install(from: &Path, root: &Path, old: &str) -> Result<PathBuf, String> {
    let files: Vec<PathBuf> = files_under(from)
        .map_err(|e| e.to_string())?
        .into_iter()
        .filter(|p| !protected(p) && !is_installer(p) && !is_added_list(p))
        .collect();
    let mut take_away: Vec<PathBuf> = added_list(from);
    // One launcher in the play folder: the one at the place `from` has none.
    take_away.extend(launcher_left(&files));
    take_away.sort();
    take_away.dedup();
    take_away.retain(|p| !files.contains(p) && root.join(p).is_file());
    if files.is_empty() && take_away.is_empty() {
        return Err("nothing to swap".into());
    }
    let backup = backup_dir(root, old);
    let mut saved: Vec<PathBuf> = Vec::new();
    let mut added: Vec<PathBuf> = Vec::new();
    let mut gone: Vec<PathBuf> = Vec::new();
    let swap = (|| -> io::Result<()> {
        std::fs::create_dir_all(&backup)?;
        for rel in files.iter().chain(&take_away) {
            let dest = root.join(rel);
            if dest.exists() {
                let copy = backup.join(rel);
                if let Some(dir) = copy.parent() {
                    std::fs::create_dir_all(dir)?;
                }
                std::fs::copy(&dest, &copy)?;
                saved.push(rel.clone());
            }
        }
        for rel in &files {
            let dest = root.join(rel);
            if let Some(dir) = dest.parent() {
                std::fs::create_dir_all(dir)?;
            }
            let existed = saved.contains(rel);
            std::fs::copy(from.join(rel), &dest)?;
            if !existed {
                added.push(rel.clone());
            }
        }
        for rel in &take_away {
            std::fs::remove_file(root.join(rel))?;
            gone.push(rel.clone());
        }
        // What this swap added, for going back from it.
        let list: String = added.iter().map(|p| format!("{}\r\n", p.to_string_lossy())).collect();
        std::fs::write(backup.join(ADDED_LIST), list)?;
        Ok(())
    })();
    match swap {
        Ok(()) => {
            for rel in &gone {
                remove_empty_parents(root, rel);
            }
            Ok(backup)
        }
        Err(e) => {
            // The files replaced and taken away are put back from their copies.
            let mut back = true;
            for rel in &saved {
                if let Some(dir) = root.join(rel).parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                back &= std::fs::copy(backup.join(rel), root.join(rel)).is_ok();
            }
            for rel in &added {
                let _ = std::fs::remove_file(root.join(rel));
            }
            // The copies go only once every one is back.
            if back {
                let _ = std::fs::remove_dir_all(&backup);
            }
            Err(e.to_string())
        }
    }
}

/// The update's own folder under the temporary folder.
pub fn work_dir() -> PathBuf {
    std::env::temp_dir().join("wooL-update")
}

/// What the installer does: put in a downloaded release, or go back (or
/// forward) to a saved version.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Update,
    Restore,
}

/// Starts the installer (this launcher copied to `bin\wool-updater.exe`,
/// so the running one can close) for the files in `from`: a release
/// unpacked, or a saved version's folder. It waits for this process and
/// `wool.exe` to end, swaps the files, and starts the launcher again.
pub fn start_installer(from: &Path, root: &Path, bin: &Path, mode: Mode) -> io::Result<()> {
    let installer = bin.join(INSTALLER);
    std::fs::copy(std::env::current_exe()?, &installer)?;
    std::process::Command::new(&installer)
        .arg("--install-update")
        .arg(from)
        .arg(root)
        .arg(VERSION)
        .arg(std::process::id().to_string())
        .arg(match mode {
            Mode::Update => "update",
            Mode::Restore => "restore",
        })
        .spawn()
        .map(drop)
}

/// The installer (`--install-update <from> <root> <version now> <pid> <update|restore>`).
pub fn run_installer(args: &[std::ffi::OsString]) {
    let [from, root, now, pid, mode] = args else { return };
    let (from, root) = (PathBuf::from(from), PathBuf::from(root));
    let now = now.to_string_lossy().into_owned();
    let restore = mode == "restore";
    if let Ok(pid) = pid.to_string_lossy().parse::<u32>() {
        wait_for_process(pid, 60_000);
    }
    // The game: a minute at most, then the swap waits for another time.
    let mut waited = 0;
    while running("wool.exe") {
        if waited >= 60 {
            relaunch(&root, "updWait");
            return;
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
        waited += 1;
    }
    let result = match install(&from, &root, &now) {
        // The release's unpacked copy, or the saved version now in place.
        Ok(_) => {
            let _ = std::fs::remove_dir_all(&from);
            if restore { "verDone" } else { "updDone" }
        }
        Err(_) => "updRolled",
    };
    relaunch(&root, result);
}

/// A saved version: its folder (`backup-<version>`), its version, when it
/// was saved (seconds since 1970) and its size.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Saved {
    pub name: String,
    pub version: String,
    pub when: u64,
    pub bytes: u64,
}

/// The version a backup folder's name is of (`backup-0.1.0`, or
/// `backup-0.1.0-2` for a second one).
fn version_of(name: &str) -> Option<String> {
    let v = name.strip_prefix("backup-")?;
    if let Some((head, n)) = v.rsplit_once('-')
        && !n.is_empty()
        && n.bytes().all(|c| c.is_ascii_digit())
        && parse_version(head).is_some()
    {
        return Some(head.to_owned());
    }
    parse_version(v).map(|_| v.to_owned())
}

/// The saved versions under `root`, newest first.
pub fn saved(root: &Path) -> Vec<Saved> {
    let Ok(entries) = std::fs::read_dir(root) else { return Vec::new() };
    let mut out: Vec<Saved> = entries
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let version = version_of(&name)?;
            let meta = e.metadata().ok()?;
            let when = meta
                .created()
                .or_else(|_| meta.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_secs());
            let bytes = files_under(&e.path())
                .map(|files| files.iter().filter_map(|f| std::fs::metadata(e.path().join(f)).ok()).map(|m| m.len()).sum())
                .unwrap_or(0);
            Some(Saved { name, version, when, bytes })
        })
        .collect();
    out.sort_by(|a, b| b.when.cmp(&a.when).then_with(|| b.name.cmp(&a.name)));
    out
}

/// The saved version `name` under `root`, if it is one.
pub fn saved_dir(root: &Path, name: &str) -> Option<PathBuf> {
    let clean = !name.contains(['/', '\\', ':']) && name != "." && name != "..";
    let dir = root.join(name);
    (clean && version_of(name).is_some() && dir.is_dir()).then_some(dir)
}

/// Deletes the saved version `name` (a `backup-<version>` folder of `root`).
pub fn delete_saved(root: &Path, name: &str) -> io::Result<()> {
    let dir = saved_dir(root, name).ok_or_else(|| io::Error::other("not a saved version"))?;
    std::fs::remove_dir_all(dir)
}

/// Keeps the newest `keep` saved versions and deletes the rest; returns the
/// ones deleted.
pub fn prune(root: &Path, keep: usize) -> Vec<String> {
    saved(root)
        .into_iter()
        .skip(keep.max(1))
        .filter(|s| delete_saved(root, &s.name).is_ok())
        .map(|s| s.name)
        .collect()
}

/// Starts the launcher (`<root>\wool-launcher.exe`, else the one in
/// `bin`), to say `result` (`t_<result>`).
fn relaunch(root: &Path, result: &str) {
    let Some(launcher) = launchers().into_iter().map(|l| root.join(l)).find(|l| l.is_file()) else { return };
    let _ = std::process::Command::new(launcher).arg("--update-result").arg(result).spawn();
}

/// Waits up to `ms` for process `pid` to end.
fn wait_for_process(pid: u32, ms: u32) {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};
    // SAFETY: a handle opened here and closed after the wait.
    unsafe {
        if let Ok(handle) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            WaitForSingleObject(handle, ms);
            let _ = CloseHandle(handle);
        }
    }
}

/// Whether a process of that file name runs.
pub fn running(exe: &str) -> bool {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
    };
    // SAFETY: the snapshot is walked with an entry of its size and closed.
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return false };
        let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut found = false;
        let mut ok = Process32FirstW(snap, &mut entry).is_ok();
        while ok {
            let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
            if String::from_utf16_lossy(&entry.szExeFile[..len]).eq_ignore_ascii_case(exe) {
                found = true;
                break;
            }
            ok = Process32NextW(snap, &mut entry).is_ok();
        }
        let _ = CloseHandle(snap);
        found
    }
}

/// The bytes at `url`: HTTPS only, or (with [`TEST_SWITCHES`]) a local file
/// (a path or `file:///`), for trying an update without publishing it.
pub fn get(url: &str, progress: &mut dyn FnMut(u64, u64)) -> io::Result<Vec<u8>> {
    let lower = url.to_ascii_lowercase();
    if lower.starts_with("https://") {
        return https_get(url, progress);
    }
    if lower.starts_with("http://") || !TEST_SWITCHES {
        return Err(io::Error::other("only https is used"));
    }
    let path = url.strip_prefix("file:///").unwrap_or(url);
    let bytes = std::fs::read(path)?;
    progress(bytes.len() as u64, bytes.len() as u64);
    Ok(bytes)
}

/// A WinHTTP handle, closed when dropped.
struct Handle(*mut core::ffi::c_void);

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: a handle WinHTTP gave, closed once.
            unsafe {
                let _ = windows::Win32::Networking::WinHttp::WinHttpCloseHandle(self.0);
            }
        }
    }
}

/// A GET over HTTPS with Windows' own client (its proxy settings, its
/// certificate checks; redirects followed, never to plain http).
fn https_get(url: &str, progress: &mut dyn FnMut(u64, u64)) -> io::Result<Vec<u8>> {
    use windows::Win32::Networking::WinHttp::*;
    use windows::core::{HSTRING, PCWSTR, PWSTR, w};
    let fail = |what: &str| io::Error::other(format!("{what} failed"));
    let wide: Vec<u16> = url.encode_utf16().collect();
    let mut host = vec![0u16; 256];
    let mut path = vec![0u16; 4096];
    let mut extra = vec![0u16; 4096];
    let mut parts = URL_COMPONENTS {
        dwStructSize: size_of::<URL_COMPONENTS>() as u32,
        lpszHostName: PWSTR(host.as_mut_ptr()),
        dwHostNameLength: host.len() as u32,
        lpszUrlPath: PWSTR(path.as_mut_ptr()),
        dwUrlPathLength: path.len() as u32,
        lpszExtraInfo: PWSTR(extra.as_mut_ptr()),
        dwExtraInfoLength: extra.len() as u32,
        ..Default::default()
    };
    // SAFETY: the buffers outlive the calls, their lengths as given; every
    // handle is closed by `Handle`.
    unsafe {
        WinHttpCrackUrl(&wide, 0, &mut parts).map_err(|_| fail("reading the address"))?;
        if parts.nScheme != WINHTTP_INTERNET_SCHEME_HTTPS {
            return Err(fail("https"));
        }
        let mut object: Vec<u16> = path[..parts.dwUrlPathLength as usize].to_vec();
        object.extend_from_slice(&extra[..parts.dwExtraInfoLength as usize]);
        object.push(0);
        host.truncate(parts.dwHostNameLength as usize);
        host.push(0);
        let session = Handle(WinHttpOpen(&HSTRING::from(USER_AGENT), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0));
        if session.0.is_null() {
            return Err(fail("opening"));
        }
        let _ = WinHttpSetTimeouts(session.0, 10_000, 10_000, 15_000, 30_000);
        let connect = Handle(WinHttpConnect(session.0, PCWSTR(host.as_ptr()), parts.nPort, 0));
        if connect.0.is_null() {
            return Err(fail("connecting"));
        }
        let request = Handle(WinHttpOpenRequest(
            connect.0,
            w!("GET"),
            PCWSTR(object.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ));
        if request.0.is_null() {
            return Err(fail("the request"));
        }
        let headers: Vec<u16> = "Accept: application/vnd.github+json, application/octet-stream, */*\r\n".encode_utf16().collect();
        WinHttpSendRequest(request.0, Some(&headers), None, 0, 0, 0).map_err(|_| fail("sending"))?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut()).map_err(|_| fail("the answer"))?;
        let number = |info: u32| -> Option<u64> {
            let mut value = 0u32;
            let mut len = size_of::<u32>() as u32;
            WinHttpQueryHeaders(
                request.0,
                info | WINHTTP_QUERY_FLAG_NUMBER,
                PCWSTR::null(),
                Some(&mut value as *mut u32 as *mut _),
                &mut len,
                std::ptr::null_mut(),
            )
            .ok()
            .map(|()| u64::from(value))
        };
        if number(WINHTTP_QUERY_STATUS_CODE) != Some(200) {
            return Err(fail("the answer's status"));
        }
        let total = number(WINHTTP_QUERY_CONTENT_LENGTH).unwrap_or(0);
        let mut out: Vec<u8> = Vec::with_capacity(total.min(MOST_DOWNLOADED) as usize);
        loop {
            let mut ready = 0u32;
            WinHttpQueryDataAvailable(request.0, &mut ready).map_err(|_| fail("reading"))?;
            if ready == 0 {
                break;
            }
            let at = out.len();
            out.resize(at + ready as usize, 0);
            let mut read = 0u32;
            WinHttpReadData(request.0, out[at..].as_mut_ptr().cast(), ready, &mut read).map_err(|_| fail("reading"))?;
            out.truncate(at + read as usize);
            if out.len() as u64 > MOST_DOWNLOADED {
                return Err(fail("the size"));
            }
            progress(out.len() as u64, total);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_their_numbers() {
        assert!(newer("0.2.0", "0.1.0"));
        assert!(newer("0.1.10", "0.1.9"));
        assert!(newer("1.0", "0.9.9"));
        assert!(newer("0.1.0", "0.1.0-beta"));
        assert!(newer("0.1.0-rc2", "0.1.0-rc1"));
        assert!(!newer("0.1.0", "0.1.0"));
        assert!(!newer("0.1", "0.1.0"));
        assert!(!newer("0.0.9", "0.1.0"));
        assert!(!newer("0.1.0-beta", "0.1.0"));
        assert!(!newer("garbage", "0.1.0"));
        assert!(!newer("0.2.0", "garbage"));
    }

    #[test]
    fn a_release_is_read_from_githubs_answer() {
        let json: Value = serde_json::json!({
            "tag_name": "v0.2.0",
            "body": "  Faster loading.\nNew menu.  ",
            "assets": [
                {"name": "wooL-0.2.0.zip.sha256", "browser_download_url": "https://x/s"},
                {"name": "wooL-0.2.0.zip", "browser_download_url": "https://x/z"},
            ],
        });
        let r = release_of(&json).unwrap();
        assert_eq!(r, Release { version: "0.2.0".into(), notes: "Faster loading.\nNew menu.".into(), zip: "https://x/z".into(), sha: "https://x/s".into() });
        // Without its SHA-256 file there is nothing to check it by.
        let json: Value = serde_json::json!({"tag_name": "0.2.0", "assets": [{"name": "wooL-0.2.0.zip", "browser_download_url": "https://x/z"}]});
        assert_eq!(release_of(&json), None);
    }

    #[test]
    fn the_checksum_must_match() {
        let zip = b"a release";
        let sum = sha256_hex(zip);
        assert_eq!(sha256_hex(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert!(verify(zip, &sum));
        assert!(verify(zip, &format!("{}  wooL-0.2.0.zip\n", sum.to_ascii_uppercase())));
        assert!(!verify(b"another file", &sum));
        assert!(!verify(zip, ""));
        assert!(!verify(zip, "not a hash"));
        assert!(!verify(zip, &sum[..63]));
    }

    #[test]
    fn the_players_files_are_protected() {
        for p in ["controls.ini", "Launcher.JSON", "game-dir.txt", "cache/pipelines/x.bin", "logs/a.log", "reports/r.txt", "mods/m.dll", "mods", "data/7952987A/menu_style.ini", "backup-0.1.0/bin/wool.exe", "", "bindings.ini", "bin/Bindings.ini", "bin/controls.ini", "bin/mods", "bin/mods/a.asi", "bin/ultrawide/uw-options.ini"] {
            assert!(protected(Path::new(p)), "{p}");
        }
        for p in ["bin/wool.exe", "bin/wool-launcher.exe", "bin/dlss/nvngx_dlss.dll", "README.txt", "bin/first-start/x.bin", "bin/modsx.dll"] {
            assert!(!protected(Path::new(p)), "{p}");
        }
    }

    #[test]
    fn names_that_leave_the_folder_are_refused() {
        assert_eq!(safe_path("bin/wool.exe"), Some(PathBuf::from("bin").join("wool.exe")));
        assert_eq!(safe_path("bin\\dlss\\a.dll"), Some(PathBuf::from("bin").join("dlss").join("a.dll")));
        for bad in ["../x", "bin/../../x", "/abs", "\\abs", "C:/x", "bin/./x", "bin/x.", ""] {
            assert_eq!(safe_path(bad), None, "{bad}");
        }
    }

    /// A zip of `files` (deflated when `deflate`), as a release has.
    fn zip_of(files: &[(&str, &[u8])], deflate: bool) -> Vec<u8> {
        let mut out = Vec::new();
        let mut central = Vec::new();
        for (name, data) in files {
            let packed = if deflate {
                let mut buf = vec![0u8; data.len() + 64];
                let cfg = zlib_rs::DeflateConfig { window_bits: -15, ..Default::default() };
                let (done, rc) = zlib_rs::compress_slice(&mut buf, data, cfg);
                assert_eq!(rc, zlib_rs::ReturnCode::Ok);
                done.to_vec()
            } else {
                data.to_vec()
            };
            let crc = zlib_rs::crc32::crc32(0, data);
            let local = out.len() as u32;
            let method: u16 = if deflate { 8 } else { 0 };
            let head = |sig: u32| {
                let mut h = Vec::new();
                h.extend(sig.to_le_bytes());
                h
            };
            let mut l = head(0x0403_4b50);
            l.extend(20u16.to_le_bytes());
            l.extend(0u16.to_le_bytes());
            l.extend(method.to_le_bytes());
            l.extend([0u8; 4]);
            l.extend(crc.to_le_bytes());
            l.extend((packed.len() as u32).to_le_bytes());
            l.extend((data.len() as u32).to_le_bytes());
            l.extend((name.len() as u16).to_le_bytes());
            l.extend(0u16.to_le_bytes());
            l.extend(name.as_bytes());
            out.extend(l);
            out.extend(&packed);
            let mut c = head(0x0201_4b50);
            c.extend(20u16.to_le_bytes());
            c.extend(20u16.to_le_bytes());
            c.extend(0u16.to_le_bytes());
            c.extend(method.to_le_bytes());
            c.extend([0u8; 4]);
            c.extend(crc.to_le_bytes());
            c.extend((packed.len() as u32).to_le_bytes());
            c.extend((data.len() as u32).to_le_bytes());
            c.extend((name.len() as u16).to_le_bytes());
            c.extend([0u8; 12]);
            c.extend(local.to_le_bytes());
            c.extend(name.as_bytes());
            central.extend(c);
        }
        let at = out.len() as u32;
        out.extend(&central);
        out.extend(0x0605_4b50u32.to_le_bytes());
        out.extend([0u8; 4]);
        out.extend((files.len() as u16).to_le_bytes());
        out.extend((files.len() as u16).to_le_bytes());
        out.extend((central.len() as u32).to_le_bytes());
        out.extend(at.to_le_bytes());
        out.extend(0u16.to_le_bytes());
        out
    }

    #[test]
    fn a_release_unpacks() {
        let big = b"wool ".repeat(5000);
        for deflate in [false, true] {
            let zip = zip_of(&[("bin/wool-launcher.exe", b"MZ launcher"), ("bin/wool.exe", &big)], deflate);
            let files = unzip(&zip).unwrap();
            assert_eq!(files.len(), 2);
            assert_eq!(files[1].1, big);
        }
        // In a folder of its own.
        let zip = zip_of(&[("wooL-0.2.0/bin/wool-launcher.exe", b"MZ"), ("wooL-0.2.0/README.txt", b"r")], true);
        let files = unzip(&zip).unwrap();
        assert!(files.iter().any(|(p, _)| is_launcher(p)));
        // A name leaving the folder, or a damaged file.
        assert_eq!(unzip(&zip_of(&[("../evil.exe", b"x")], false)), None);
        let mut zip = zip_of(&[("bin/wool-launcher.exe", b"MZ launcher")], false);
        let i = zip.windows(11).position(|w| w == b"MZ launcher").unwrap();
        zip[i] ^= 1;
        assert_eq!(unzip(&zip), None);
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("wool-update-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn put(dir: &Path, rel: &str, text: &str) {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    fn read(dir: &Path, rel: &str) -> Option<String> {
        std::fs::read_to_string(dir.join(rel)).ok()
    }

    #[test]
    fn an_install_backs_up_and_leaves_the_players_files() {
        let (root, staging) = (scratch("root"), scratch("staging"));
        put(&root, "bin/wool.exe", "old wool");
        put(&root, "bin/wool-launcher.exe", "old launcher");
        put(&root, "controls.ini", "mine");
        put(&staging, "bin/wool.exe", "new wool");
        put(&staging, "bin/wool-launcher.exe", "new launcher");
        put(&staging, "bin/new.dll", "added");
        put(&staging, "controls.ini", "theirs");
        put(&staging, "cache/x.bin", "theirs");
        let backup = install(&staging, &root, "0.1.0").unwrap();
        assert_eq!(backup, root.join("backup-0.1.0"));
        assert_eq!(read(&root, "bin/wool.exe").as_deref(), Some("new wool"));
        assert_eq!(read(&root, "bin/new.dll").as_deref(), Some("added"));
        assert_eq!(read(&backup, "bin/wool.exe").as_deref(), Some("old wool"));
        assert_eq!(read(&backup, "bin/wool-launcher.exe").as_deref(), Some("old launcher"));
        assert_eq!(read(&root, "controls.ini").as_deref(), Some("mine"));
        assert!(!root.join("cache").exists());
        // A second update to the same version keeps the first backup.
        assert_eq!(install(&staging, &root, "0.1.0").unwrap(), root.join("backup-0.1.0-2"));
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&staging);
    }

    #[test]
    fn a_failed_install_puts_everything_back() {
        let (root, staging) = (scratch("root-fail"), scratch("staging-fail"));
        put(&root, "bin/wool.exe", "old wool");
        put(&staging, "bin/wool.exe", "new wool");
        put(&staging, "bin/added.dll", "added");
        // Last in the swap, a file it cannot write (its folder is a file),
        // after the others were already swapped.
        put(&staging, "bin/zz/last.dll", "blocked");
        put(&root, "bin/zz", "a file in the way");
        assert!(install(&staging, &root, "0.1.0").is_err());
        assert_eq!(read(&root, "bin/wool.exe").as_deref(), Some("old wool"));
        assert!(!root.join("bin/added.dll").exists());
        assert_eq!(read(&root, "bin/zz").as_deref(), Some("a file in the way"));
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&staging);
    }

    #[test]
    fn saved_versions_are_named_by_their_version() {
        assert_eq!(version_of("backup-0.1.0").as_deref(), Some("0.1.0"));
        assert_eq!(version_of("backup-0.1.0-2").as_deref(), Some("0.1.0"));
        assert_eq!(version_of("backup-0.2.0-beta").as_deref(), Some("0.2.0-beta"));
        assert_eq!(version_of("backup-"), None);
        assert_eq!(version_of("cache"), None);
        assert_eq!(version_of("backup-notes"), None);
    }

    #[test]
    fn the_installer_is_never_swapped() {
        let (root, staging) = (scratch("root-inst"), scratch("staging-inst"));
        put(&staging, "bin/wool-launcher.exe", "new launcher");
        put(&staging, "bin/wool-updater.exe", "would be written while it runs");
        put(&root, "bin/wool-updater.exe", "running");
        install(&staging, &root, "0.1.0").unwrap();
        assert_eq!(read(&root, "bin/wool-updater.exe").as_deref(), Some("running"));
        assert_eq!(read(&root, "bin/wool-launcher.exe").as_deref(), Some("new launcher"));
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&staging);
    }

    /// An update to 0.2.0, back to 0.1.0, and forward to 0.2.0 again, as the
    /// installer does them (the folder it took from removed after).
    #[test]
    fn a_saved_version_goes_back_and_forward() {
        let (root, staging) = (scratch("root-back"), scratch("staging-back"));
        put(&root, "bin/wool.exe", "wool 0.1.0");
        put(&root, "bin/wool-launcher.exe", "launcher 0.1.0");
        put(&root, "controls.ini", "mine");
        put(&staging, "bin/wool.exe", "wool 0.2.0");
        put(&staging, "bin/wool-launcher.exe", "launcher 0.2.0");
        install(&staging, &root, "0.1.0").unwrap();
        let names: Vec<_> = saved(&root).into_iter().map(|s| s.name).collect();
        assert_eq!(names, ["backup-0.1.0"]);
        // Back to 0.1.0: the files of 0.2.0 are kept to go forward again.
        let from = saved_dir(&root, "backup-0.1.0").unwrap();
        install(&from, &root, "0.2.0").unwrap();
        std::fs::remove_dir_all(&from).unwrap();
        assert_eq!(read(&root, "bin/wool.exe").as_deref(), Some("wool 0.1.0"));
        assert_eq!(read(&root, "bin/wool-launcher.exe").as_deref(), Some("launcher 0.1.0"));
        let list = saved(&root);
        assert_eq!(list.len(), 1);
        assert_eq!((list[0].name.as_str(), list[0].version.as_str()), ("backup-0.2.0", "0.2.0"));
        assert!(list[0].bytes > 0);
        // Forward to 0.2.0.
        let from = saved_dir(&root, "backup-0.2.0").unwrap();
        install(&from, &root, "0.1.0").unwrap();
        std::fs::remove_dir_all(&from).unwrap();
        assert_eq!(read(&root, "bin/wool.exe").as_deref(), Some("wool 0.2.0"));
        assert_eq!(saved(&root).into_iter().map(|s| s.name).collect::<Vec<_>>(), ["backup-0.1.0"]);
        assert_eq!(read(&root, "controls.ini").as_deref(), Some("mine"));
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&staging);
    }

    #[test]
    fn a_saved_version_is_deleted_and_nothing_else() {
        let root = scratch("root-del");
        put(&root, "backup-0.1.0/bin/wool.exe", "old");
        put(&root, "cache/x.bin", "theirs");
        assert!(delete_saved(&root, "cache").is_err());
        assert!(delete_saved(&root, "../cache").is_err());
        assert!(delete_saved(&root, "backup-0.1.0/bin").is_err());
        assert!(delete_saved(&root, "backup-9.9.9").is_err());
        delete_saved(&root, "backup-0.1.0").unwrap();
        assert!(!root.join("backup-0.1.0").exists());
        assert_eq!(read(&root, "cache/x.bin").as_deref(), Some("theirs"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn only_the_newest_versions_are_kept() {
        let root = scratch("root-keep");
        for (i, v) in ["0.1.0", "0.2.0", "0.3.0", "0.4.0", "0.5.0"].iter().enumerate() {
            put(&root, &format!("backup-{v}/bin/wool.exe"), v);
            // Saved in this order, a little apart.
            if i < 4 {
                std::thread::sleep(std::time::Duration::from_millis(1100));
            }
        }
        put(&root, "logs/a.log", "theirs");
        assert_eq!(prune(&root, KEEP), ["backup-0.2.0", "backup-0.1.0"]);
        let names: Vec<_> = saved(&root).into_iter().map(|s| s.name).collect();
        assert_eq!(names, ["backup-0.5.0", "backup-0.4.0", "backup-0.3.0"]);
        assert_eq!(prune(&root, 1), ["backup-0.4.0", "backup-0.3.0"]);
        // Never fewer than one.
        assert!(prune(&root, 0).is_empty());
        assert!(root.join("logs/a.log").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// An update that adds a program of the card's under `bin\shader-replace`:
    /// going back takes it away (kept with the newer version's backup),
    /// going forward brings it back, and going back again takes it away again.
    #[test]
    fn the_launcher_moves_to_the_root_and_back() {
        let (root, staging) = (scratch("root-move"), scratch("staging-move"));
        put(&root, "bin/wool.exe", "wool 0.1.0");
        put(&root, "bin/wool-launcher.exe", "launcher 0.1.0");
        put(&root, "bin/wool-updater.exe", "running");
        put(&staging, "bin/wool.exe", "wool 0.1.1");
        put(&staging, "wool-launcher.exe", "launcher 0.1.1");
        // A zip with the launcher at its root is a release, wrapped or not.
        let zipped = |p: &str| unwrap_folder(vec![(PathBuf::from(p), b"MZ".to_vec())]);
        assert_eq!(zipped("wooL-0.1.1/wool-launcher.exe")[0].0, PathBuf::from("wool-launcher.exe"));
        assert!(is_launcher(&zipped("wool-launcher.exe")[0].0));
        // Up to 0.1.1: one launcher, at the root.
        let old = install(&staging, &root, "0.1.0").unwrap();
        assert_eq!(read(&root, "wool-launcher.exe").as_deref(), Some("launcher 0.1.1"));
        assert!(!root.join("bin/wool-launcher.exe").exists());
        assert!(root.join("bin").is_dir());
        assert_eq!(read(&old, "bin/wool-launcher.exe").as_deref(), Some("launcher 0.1.0"));
        assert_eq!(read(&root, "bin/wool-updater.exe").as_deref(), Some("running"));
        let back = |from: &Path, now: &str| {
            let made = install(from, &root, now).unwrap();
            std::fs::remove_dir_all(from).unwrap();
            made
        };
        // Back to 0.1.0: the launcher in bin again, none at the root.
        let newer = back(&old, "0.1.1");
        assert_eq!(read(&root, "bin/wool-launcher.exe").as_deref(), Some("launcher 0.1.0"));
        assert!(!root.join("wool-launcher.exe").exists());
        assert_eq!(read(&root, "bin/wool.exe").as_deref(), Some("wool 0.1.0"));
        // Forward to 0.1.1 again.
        back(&newer, "0.1.0");
        assert_eq!(read(&root, "wool-launcher.exe").as_deref(), Some("launcher 0.1.1"));
        assert!(!root.join("bin/wool-launcher.exe").exists());
        assert_eq!(read(&root, "bin/wool.exe").as_deref(), Some("wool 0.1.1"));
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&staging);
    }

    #[test]
    fn going_back_takes_away_what_the_update_added() {
        let (root, staging) = (scratch("root-added"), scratch("staging-added"));
        put(&root, "bin/wool.exe", "wool 0.1.0");
        put(&root, "bin/shader-replace/a.bin", "a 0.1.0");
        put(&root, "controls.ini", "mine");
        put(&staging, "bin/wool.exe", "wool 0.2.0");
        put(&staging, "bin/shader-replace/a.bin", "a 0.2.0");
        put(&staging, "bin/shader-replace/new/b.bin", "b 0.2.0");
        put(&staging, "bin/new.dll", "dll 0.2.0");
        let old = install(&staging, &root, "0.1.0").unwrap();
        let mut listed = added_list(&old);
        listed.sort();
        assert_eq!(listed, [PathBuf::from("bin").join("new.dll"), PathBuf::from("bin").join("shader-replace").join("new").join("b.bin")]);
        let back = |from: &Path, now: &str| {
            let made = install(from, &root, now).unwrap();
            std::fs::remove_dir_all(from).unwrap();
            made
        };
        // Back to 0.1.0: what 0.2.0 added is gone, its empty folder too.
        let newer = back(&old, "0.2.0");
        assert_eq!(read(&root, "bin/wool.exe").as_deref(), Some("wool 0.1.0"));
        assert_eq!(read(&root, "bin/shader-replace/a.bin").as_deref(), Some("a 0.1.0"));
        assert!(!root.join("bin/new.dll").exists());
        assert!(!root.join("bin/shader-replace/new").exists());
        assert!(root.join("bin/shader-replace").is_dir());
        assert_eq!(read(&newer, "bin/shader-replace/new/b.bin").as_deref(), Some("b 0.2.0"));
        assert_eq!(read(&newer, "bin/new.dll").as_deref(), Some("dll 0.2.0"));
        // Forward to 0.2.0: they are back, and listed again for going back.
        let old = back(&newer, "0.1.0");
        assert_eq!(read(&root, "bin/shader-replace/new/b.bin").as_deref(), Some("b 0.2.0"));
        assert_eq!(read(&root, "bin/new.dll").as_deref(), Some("dll 0.2.0"));
        assert_eq!(read(&root, "bin/wool.exe").as_deref(), Some("wool 0.2.0"));
        assert_eq!(added_list(&old).len(), 2);
        // Back again.
        back(&old, "0.2.0");
        assert!(!root.join("bin/new.dll").exists());
        assert!(!root.join("bin/shader-replace/new/b.bin").exists());
        assert_eq!(read(&root, "controls.ini").as_deref(), Some("mine"));
        // A list naming the player's files, or leaving the folder, takes nothing away.
        let odd = root.join("backup-0.0.1");
        put(&odd, "bin/wool.exe", "wool 0.0.1");
        put(&odd, ADDED_LIST, "controls.ini\r\nlogs/a.log\r\n../outside.txt\r\nbin/wool-updater.exe\r\n");
        put(&root, "logs/a.log", "theirs");
        put(&root, "bin/wool-updater.exe", "running");
        install(&odd, &root, "0.1.0").unwrap();
        assert_eq!(read(&root, "controls.ini").as_deref(), Some("mine"));
        assert_eq!(read(&root, "logs/a.log").as_deref(), Some("theirs"));
        assert_eq!(read(&root, "bin/wool-updater.exe").as_deref(), Some("running"));
        assert!(!root.join("wool-added.txt").exists());
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&staging);
    }
}
