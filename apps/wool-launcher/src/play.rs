//! Starting `wool.exe` as the old start scripts did, with its output in a
//! log; making the shaders ahead of it; and asking it for the shader heap.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use crate::files::{GAME_EXE, Paths};

/// No console window for the child (`CREATE_NO_WINDOW`).
const NO_WINDOW: u32 = 0x0800_0000;
/// `BELOW_NORMAL_PRIORITY_CLASS`: the PC stays usable while shaders are made.
const BELOW_NORMAL: u32 = 0x0000_4000;

/// `wool.exe` with the folders and switches of every start. The shaders are
/// made ahead with the very same ones: a pipeline made ahead is known again by
/// them (`wool-gpu` `pipeline/manifest.rs`), so what only the game gets
/// ([`start`]) has to be a switch that changes no pipeline.
fn wool(paths: &Paths, game_dir: &Path) -> Command {
    let root = &paths.root;
    let mut cmd = Command::new(paths.wool_exe());
    cmd.current_dir(root)
        .env("WOOL_ROOT", root)
        .env("WOOL_GAME_DIR", game_dir)
        .env("WOOL_CACHE_DIR", root.join("cache"))
        .env("WOOL_DATA_DIR", root.join("data"))
        .env("WOOL_DLSS_PATH", paths.bin.join("dlss"))
        .env("WOOL_FSR_PATH", paths.bin.join("fsr"))
        .env("WOOL_SHADER_REPLACE", paths.bin.join("shader-replace"))
        .env("WOOL_PRELOAD_THREADS", "high")
        .env("NO_COLOR", "1")
        .stdin(Stdio::null());
    cmd
}

/// Starts the title: `console` is `series-x`, `series-s` or
/// `ps5-pro`, `input` (for
/// the log's name; the controls are in the F1 menu's file) is
/// `kbm`, `xbox` or `ps`, `owned` the store ids of the paid add-ons the user
/// owns, `restart` the name of the event it asks to be started again with.
/// What the Game Settings page keeps is read by the engine itself.
/// Returns the child and its log's path.
pub fn start(
    paths: &Paths,
    game_dir: &Path,
    console: &str,
    input: &str,
    owned: Option<&str>,
    restart: Option<&str>,
) -> std::io::Result<(Child, PathBuf)> {
    let logs = paths.logs();
    std::fs::create_dir_all(&logs)?;
    let log = logs.join(format!("{}-{input}-{}.log", log_name(console), crate::win::stamp()));
    let out = std::fs::File::create(&log)?;
    let err = out.try_clone()?;
    let mut cmd = wool(paths, game_dir);
    cmd.arg("run").arg(game_dir.join(GAME_EXE)).args(["--console", console, "--execute"]);
    if let Some(ids) = owned {
        cmd.env("WOOL_OWNED", ids);
    }
    match restart {
        Some(name) => cmd.env(crate::restart::EVENT, name),
        None => cmd.env_remove(crate::restart::EVENT),
    };
    let child = cmd.stdout(out).stderr(err).creation_flags(NO_WINDOW).spawn()?;
    Ok((child, log))
}

/// How a console's logs begin: `wool-series` in each, which the report
/// folder and the last run's figures find them by, then the console's own
/// word, which the pages' lists read.
fn log_name(console: &str) -> &'static str {
    match console {
        "series-s" => "wool-seriess",
        "ps5-pro" => "wool-seriespro",
        _ => "wool-seriesx",
    }
}

/// Starts making the shaders' pipelines ahead of the title (`wool prepare`),
/// below normal priority, its own log in `logs\wool-prepare-<stamp>.log`;
/// its progress lines come on the child's stdout ([`Progress::read`]).
pub fn prepare(paths: &Paths, game_dir: &Path, console: &str) -> std::io::Result<Child> {
    let logs = paths.logs();
    std::fs::create_dir_all(&logs)?;
    let err = std::fs::File::create(logs.join(format!("wool-prepare-{}.log", crate::win::stamp())))?;
    wool(paths, game_dir)
        .arg("prepare")
        .arg(game_dir.join(GAME_EXE))
        .args(["--console", console])
        .stdout(Stdio::piped())
        .stderr(err)
        .creation_flags(NO_WINDOW | BELOW_NORMAL)
        .spawn()
}

/// The logs, settings and newest reports in one zip (`wool zip-logs`); where it is.
pub fn zip_logs(paths: &Paths) -> Option<PathBuf> {
    let out = Command::new(paths.wool_exe())
        .arg("zip-logs")
        .current_dir(&paths.root)
        .env("WOOL_ROOT", &paths.root)
        .env("WOOL_DATA_DIR", paths.root.join("data"))
        .env("NO_COLOR", "1")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(NO_WINDOW | BELOW_NORMAL)
        .output()
        .ok()
        .filter(|out| out.status.success())?;
    let name = zip_name(&String::from_utf8_lossy(&out.stdout))?;
    [paths.logs(), paths.root.clone()].into_iter().map(|dir| dir.join(&name)).find(|zip| zip.is_file())
}

/// The zip's name in what the command says, by its last line that has one.
fn zip_name(said: &str) -> Option<String> {
    let line = said.lines().rev().find(|l| l.contains("wool-logs-"))?;
    let name = &line[line.rfind("wool-logs-")?..];
    let name = &name[..name.find(".zip")? + 4];
    name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.')).then(|| name.to_owned())
}

/// A line of `wool prepare`'s.
#[derive(Debug, PartialEq, Eq)]
pub enum Progress {
    /// `prepare <done> <of>`.
    At { done: u64, of: u64 },
    /// `prepared <done> <of> <compiled> <ready> <skipped> <failed>`.
    End { of: u64, compiled: u64, failed: u64 },
}

impl Progress {
    pub fn read(line: &str) -> Option<Progress> {
        let mut words = line.split_whitespace();
        let first = words.next()?;
        let n: Vec<u64> = words.map(str::parse).collect::<Result<_, _>>().ok()?;
        match (first, n.as_slice()) {
            ("prepare", &[done, of]) => Some(Progress::At { done, of }),
            ("prepared", &[_, of, compiled, _, _, failed]) => Some(Progress::End { of, compiled, failed }),
            _ => None,
        }
    }
}

/// NVIDIA's shader heap for `wool.exe`, as `wool nv-profile` tells it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heap {
    /// `Some(mb)` set, `None` the driver's default.
    Read(Option<u32>),
    /// `wool.exe` found no NVIDIA driver or card.
    NoNvidia,
    /// Not known: `wool.exe` is not there, or gave no answer.
    Unread,
}

pub fn heap(paths: &Paths) -> Heap {
    let Ok(out) = Command::new(paths.wool_exe())
        .arg("nv-profile")
        .current_dir(&paths.root)
        .stdin(Stdio::null())
        .stderr(Stdio::piped())
        .creation_flags(NO_WINDOW)
        .output()
    else {
        return Heap::Unread;
    };
    if !out.status.success() {
        return no_nvidia(&String::from_utf8_lossy(&out.stderr));
    }
    parse_heap(&String::from_utf8_lossy(&out.stdout)).map_or(Heap::Unread, Heap::Read)
}

/// What a failed `wool nv-profile` means: no NVIDIA driver or card when it
/// says so, else not known.
fn no_nvidia(error: &str) -> Heap {
    let error = error.to_ascii_lowercase();
    if error.contains("nvapi64.dll is not on this pc") || error.contains("no nvidia") {
        Heap::NoNvidia
    } else {
        Heap::Unread
    }
}

fn parse_heap(text: &str) -> Option<Option<u32>> {
    let line = text.lines().find(|l| l.to_ascii_lowercase().starts_with("wool.exe:"))?;
    let (_, after) = line.split_once("shader heap ")?;
    if after.starts_with("not set") {
        return Some(None);
    }
    let mb: String = after.chars().take_while(char::is_ascii_digit).collect();
    mb.parse().ok().map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_heap_line_is_read() {
        assert_eq!(parse_heap("wool.exe: in no profile, shader heap not set (the driver's 512 MiB)\n"), Some(None));
        assert_eq!(
            parse_heap("x\r\nwool.exe: profile \"wooL (shader heap)\", shader heap 2048 MiB (0x80000000)\r\n"),
            Some(Some(2048))
        );
        assert_eq!(parse_heap("no driver"), None);
    }

    /// Only `wool.exe` saying so means no NVIDIA card; anything else is not known.
    #[test]
    fn no_nvidia_only_when_wool_says_so() {
        assert_eq!(no_nvidia("Error: nvapi64.dll is not on this PC: no NVIDIA driver, nothing to do"), Heap::NoNvidia);
        assert_eq!(no_nvidia("Error: NvAPI_Initialize failed (-1): no NVIDIA card in use?"), Heap::NoNvidia);
        assert_eq!(no_nvidia("Error: NvAPI_DRS_LoadSettings failed (-3)"), Heap::Unread);
        assert_eq!(no_nvidia(""), Heap::Unread);
        // No wool.exe beside the launcher: not read, not "no NVIDIA card".
        let paths = crate::files::Paths { root: std::env::temp_dir(), bin: std::env::temp_dir().join("no-such-wool-bin") };
        assert_eq!(heap(&paths), Heap::Unread);
    }

    #[test]
    fn the_zip_is_found_in_what_the_command_says() {
        let said = "in the zip: logs/a.log\r\nLogs zipped (12 KB, Windows username stripped): D:\\wool-logs-x\\logs\\wool-logs-1766750000-2.zip\r\n\r\n";
        assert_eq!(zip_name(said).as_deref(), Some("wool-logs-1766750000-2.zip"));
        assert_eq!((zip_name("nothing"), zip_name("wool-logs-1"), zip_name("wool-logs-..\\x.zip")), (None, None, None));
    }

    #[test]
    fn the_prepare_lines_are_read() {
        assert_eq!(Progress::read("prepare 12 340"), Some(Progress::At { done: 12, of: 340 }));
        assert_eq!(
            Progress::read("prepared 340 340 7 330 3 0\r"),
            Some(Progress::End { of: 340, compiled: 7, failed: 0 })
        );
        assert_eq!(Progress::read("prepare x 1"), None);
        assert_eq!(Progress::read("D3D12 runtime: asking"), None);
    }
}
