//! A folder that tells what a player's report needs: which build ran, how it
//! was set, what the log says, and what happened.
//!
//! `<root>\reports\<YYYYMMDD-HHMMSS>-<kind>\`, written at a crash, a hang, a
//! card that is lost, and at F9 ([`key`]), which also takes the picture and
//! the figures of the moment. Nothing in it names the player ([`mask`]). The
//! newest ten of F9 stay, and the newest ten of the others.
//!
//! A thread of its own, made at the start, writes them: the thread that
//! crashed may hold the allocator's lock, and one that lost the card a lock of
//! the driver's. It asks and waits a while ([`write_and_wait`]), with nothing
//! but loads, stores and a sleep.

use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::{Acquire, Relaxed, Release}};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

mod mask;

pub use mask::Names;

/// What a report is for; its folder's name ends in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum Kind {
    Crash = 0,
    Hang,
    Gpu,
    Key,
}

impl Kind {
    const ALL: [Kind; 4] = [Kind::Crash, Kind::Hang, Kind::Gpu, Kind::Key];

    pub fn name(self) -> &'static str {
        ["crash", "hang", "gpu", "key"][self as usize]
    }

    /// The least time between two of the kind.
    fn gap_s(self) -> u64 {
        if self == Kind::Key { 5 } else { 60 }
    }
}

/// Report folders kept: the newest of the key's, and of the other kinds
/// together, so that no key press takes a crash's away.
const KEEP: usize = 10;
/// The memory behind a crash's registers. It stays in the folder: known names
/// are taken out of it, but what else lies in memory nobody can know, so a
/// zip of the reports leaves it out.
pub const MEMORY: &str = "memory.txt";
const MEMORY_SAID: &str = "  memory.txt: what the registers pointed to, in numbers. Your user name and the PC's are taken out, but what else \
                           lies in memory cannot be known for certain. zip-logs leaves this file out: send it only if you are asked for \
                           it and agree.";
/// Of a longer log its beginning, which says how the run was set, and its end.
const HEAD: u64 = 256 << 10;
const TAIL: u64 = 8 << 20;
/// The files a report holds besides the title's own (`game-...`): the only
/// ones that are ever removed.
const OWN_FILES: [&str; 15] = [
    "why.txt",
    "figures.txt",
    PICTURE,
    MEMORY,
    "stacks.txt",
    "play.log",
    "prepare.log",
    "settings.ini",
    "menu_style.ini",
    "bindings.ini",
    "controls.ini",
    "crashes.log",
    "stalls.log",
    "env.txt",
    "exe.txt",
];

/// The title's data folder: its settings, `crashes.log`, and `temp\`, where
/// it writes its own dumps.
static TITLE_DATA: OnceLock<PathBuf> = OnceLock::new();
static STARTED: OnceLock<(Instant, SystemTime)> = OnceLock::new();
/// [`STARTED`] in local time, to be read.
static BEGAN: OnceLock<String> = OnceLock::new();
/// The file behind stderr, found at the start: asking for a pipe's name can
/// wait for a write in progress.
static PLAY_LOG: OnceLock<Option<PathBuf>> = OnceLock::new();
static EXE_SHA256: OnceLock<String> = OnceLock::new();
static BUILD: OnceLock<String> = OnceLock::new();

/// The writing thread, what it is asked for (a bit for each kind), and how
/// often it has done each.
static WRITER: OnceLock<std::thread::Thread> = OnceLock::new();
/// The writing thread's number and that of the one that crashed first, as
/// Windows has them: Rust's own handle of a thread that it did not start is
/// made on the heap when first asked for.
static WRITER_ID: AtomicU32 = AtomicU32::new(0);
static CRASHED: AtomicU32 = AtomicU32::new(0);
static ASKED: AtomicU32 = AtomicU32::new(0);
static DONE: [AtomicU32; 4] = [const { AtomicU32::new(0) }; 4];
/// What a hang's report says; a crash's and a lost card's are the last words
/// of `crashes.log`.
static HANG: Mutex<String> = Mutex::new(String::new());

/// What gives the memory behind a crash's registers (`wool_loader`), names
/// taken out by what it is handed; and what every report says of our own doing
/// in the title (`wool_hle`).
static CRASH_MEMORY: OnceLock<CrashMemory> = OnceLock::new();
static FACTS: OnceLock<fn() -> String> = OnceLock::new();

/// The text of `memory.txt`; `None` if no thread's registers were kept.
type CrashMemory = fn(&dyn Fn(&mut [u8])) -> Option<String>;

pub fn crash_memory_with(memory: CrashMemory) {
    let _ = CRASH_MEMORY.set(memory);
}

pub fn facts_with(facts: fn() -> String) {
    let _ = FACTS.set(facts);
}

/// The title's build, for `figures.txt`.
pub fn note_build(build: String) {
    let _ = BUILD.set(build);
}

/// Where the title's data is.
pub fn use_title_data(dir: PathBuf) {
    let _ = TITLE_DATA.set(dir);
}

/// At the start of a run: says every `WOOL_*` variable and the program's
/// SHA-256 in the log, and makes the writing thread.
pub fn start() {
    if STARTED.set((Instant::now(), SystemTime::now())).is_err() {
        return;
    }
    let _ = BEGAN.set(local_now().1);
    let _ = PLAY_LOG.set(stderr_file());
    let names = Names::of_this_pc();
    let vars = wool_env();
    let list: Vec<String> = vars.iter().map(|(k, v)| format!("{k}={v}")).collect();
    println!("{}", names.mask(&format!("environment    {} WOOL_* variables: {}", vars.len(), list.join(", "))));
    let made = std::thread::Builder::new().name("wool-reports".into()).spawn(|| {
        WRITER_ID.store(this_thread(), Release);
        let _ = WRITER.set(std::thread::current());
        if let Some((hash, size)) = std::env::current_exe().ok().and_then(|exe| sha256_file(&exe).ok()) {
            println!("exe            sha256 {hash} ({size} bytes)");
            let _ = EXE_SHA256.set(hash);
        }
        loop {
            let asked = ASKED.swap(0, Acquire);
            if asked == 0 {
                std::thread::park();
                continue;
            }
            for kind in Kind::ALL {
                if asked & 1 << kind as u32 != 0 {
                    write(kind);
                    DONE[kind as usize].fetch_add(1, Release);
                }
            }
        }
    });
    if let Err(error) = made {
        tracing::warn!(%error, "report: no thread for them, none will be written");
    }
}

fn this_thread() -> u32 {
    // SAFETY: takes nothing.
    unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() }
}

/// Has the report written; no lock, no allocation. False: nothing writes it.
fn ask(kind: Kind) -> bool {
    let Some(writer) = WRITER.get() else { return false };
    ASKED.fetch_or(1 << kind as u32, Release);
    writer.unpark();
    true
}

/// Has the report of a run that ends written, and waits for it up to `most`:
/// if what stopped this thread stops the writing one too, the run still ends.
/// No lock, no allocation.
pub fn write_and_wait(kind: Kind, most: Duration) {
    let done = DONE[kind as usize].load(Acquire);
    if WRITER_ID.load(Acquire) != this_thread() && ask(kind) {
        wait(kind, done, most);
    }
}

/// Until more than `done` reports of `kind` are written, up to `most`.
fn wait(kind: Kind, done: u32, most: Duration) {
    let step = Duration::from_millis(10);
    let mut waited = Duration::ZERO;
    while DONE[kind as usize].load(Acquire) == done && waited < most {
        std::thread::sleep(step);
        waited += step;
    }
}

/// A run that ends is held up no longer than this for its report.
const PATIENCE: Duration = Duration::from_secs(8);

/// For a crash (`wool_loader`), once `crashes.log` has it. `first`: the thread
/// that crashed first, whose registers are kept. Its report is written; another
/// that crashes meanwhile only waits for that one.
pub fn crashed(first: u32) {
    let me = this_thread();
    if first == me {
        CRASHED.store(first, Release);
        write_and_wait(Kind::Crash, PATIENCE);
    } else if WRITER.get().is_some() && WRITER_ID.load(Acquire) != me {
        wait(Kind::Crash, 0, PATIENCE);
    }
}

/// The run ends itself by a host's abort: no thread's registers are kept.
pub fn aborted() {
    write_and_wait(Kind::Crash, PATIENCE);
}

/// The title has stood for long: `why`, and what waits for what.
pub(crate) fn hung(why: String) {
    *HANG.lock().unwrap_or_else(|e| e.into_inner()) = why;
    ask(Kind::Hang);
}

// The key.

/// Whether F9 is held, as last seen.
static HELD: AtomicBool = AtomicBool::new(false);
/// What says that the player has given F9 to something of the title's, which
/// then is all it does.
static GIVEN_AWAY: OnceLock<fn() -> bool> = OnceLock::new();
/// From a press until its report is written.
static BUSY: AtomicBool = AtomicBool::new(false);

/// F9 as the title's input or the presenting thread sees it: a press has a
/// report written. False: the key is the title's.
pub fn key(held: bool) -> bool {
    if held && GIVEN_AWAY.get().is_some_and(|given| given()) {
        return false;
    }
    if HELD.swap(held, Relaxed) != held && held && !BUSY.swap(true, Relaxed) {
        tracing::info!("report: F9 was pressed here");
        if !ask(Kind::Key) {
            BUSY.store(false, Relaxed);
        }
    }
    true
}

/// Has `given` asked whether the player's keys have F9. (The presenting
/// thread hears the key too, which does not know them.)
pub fn key_given_away_by(given: fn() -> bool) {
    let _ = GIVEN_AWAY.set(given);
}

// The figures.

/// The times of the last pictures of the title's, in microseconds.
const TIMES: usize = 1024;
static TIME: [AtomicU32; TIMES] = [const { AtomicU32::new(0) }; TIMES];
static PICTURES: AtomicU64 = AtomicU64::new(0);
static LAST_US: AtomicU64 = AtomicU64::new(0);

/// One of the title's pictures was presented (the presenting thread).
pub(crate) fn picture() {
    let Some((started, _)) = STARTED.get() else { return };
    let now = started.elapsed().as_micros() as u64;
    let took = now - LAST_US.swap(now, Relaxed).min(now);
    let n = PICTURES.fetch_add(1, Relaxed);
    if n > 0 {
        TIME[n as usize % TIMES].store(took.min(u64::from(u32::MAX)) as u32, Relaxed);
    }
}

/// `times` (microseconds, the newest last) in a line, and the last sixty.
fn times_text(times: &[u32]) -> String {
    if times.is_empty() {
        return "frame times: none yet".into();
    }
    let mut sorted = times.to_vec();
    sorted.sort_unstable();
    let at = |share: f64| f64::from(sorted[((sorted.len() - 1) as f64 * share).round() as usize]) / 1e3;
    let all: u64 = times.iter().map(|&t| u64::from(t)).sum();
    let last: Vec<String> = times[times.len().saturating_sub(60)..].iter().map(|&t| format!("{:.1}", f64::from(t) / 1e3)).collect();
    format!(
        "frame times: the title's last {} pictures, {:.1} a second; median {:.1} ms, 95 of 100 under {:.1}, 99 under {:.1}, \
         longest {:.1}\nthe last {} in ms: {}",
        times.len(),
        times.len() as f64 * 1e6 / all.max(1) as f64,
        at(0.5),
        at(0.95),
        at(0.99),
        at(1.0),
        last.len(),
        last.join(" ")
    )
}

fn last_times() -> Vec<u32> {
    let n = PICTURES.load(Relaxed);
    let have = n.saturating_sub(1).min(TIMES as u64);
    (n - have..n).map(|i| TIME[i as usize % TIMES].load(Relaxed)).collect()
}

/// `figures.txt`: the moment F9 was pressed. In the player's language where
/// the menu's own lines are taken.
fn figures() -> String {
    const MB: u64 = 20;
    let mut lines = vec![
        format!("title: {}, as {}", BUILD.get().map_or("not known", |b| b), crate::console::current().name()),
        format!("the run is {} s old", STARTED.get().map_or(0, |(at, _)| at.elapsed().as_secs())),
        match crate::draw::world_drawn_for() {
            Some(shown) => format!("the world is shown, for {} s", shown.as_secs()),
            None => "a screen without the world (a menu, the map, loading)".into(),
        },
        format!(
            "picture {}, frame {}; the window is {}",
            crate::queue::presented(),
            crate::frame::current(),
            crate::frame::window_place()
        ),
        times_text(&last_times()),
    ];
    // (Asked for only once the card is open: asking opens it.)
    let open = crate::host::made_host().is_some();
    if let Some(p) = open.then(crate::sysinfo::parts).flatten() {
        lines.push(format!("card: {}, {} MB, driver {}", p.gpu, p.card >> MB, p.driver));
        lines.push(format!("processor: {}; memory {} MB", p.cpu, p.ram >> MB));
    }
    if let Some(u) = open.then(crate::sysinfo::usage).flatten() {
        lines.push(format!(
            "the card's memory: {} MB ours{}; busy {}",
            u.ours >> MB,
            u.all.map_or(String::new(), |all| format!(", {} MB of all programs", all >> MB)),
            u.busy.map_or("not known".into(), |b| format!("{b:.0}%"))
        ));
    }
    let left = |bytes: Option<u64>| bytes.map_or("not known".into(), |b| format!("{} MB", b >> MB));
    lines.push(format!(
        "the PC's memory: {} MB ours, {} free, {} before Windows gives no more",
        crate::host::private_bytes() >> MB,
        left(crate::host::available_physical_ram()),
        left(crate::host::available_commit_headroom())
    ));
    let [made, loaded, making, waiting] = crate::pipeline::host_counts();
    lines.push(format!("pipelines: {made} made and {loaded} loaded in this run, {making} being made, {waiting} waiting"));
    let (started, finished) = crate::host::submissions();
    lines.push(format!("the card's submissions: {started} sent, {finished} finished"));
    let said = [
        ("upscaler", crate::dlss::status()),
        ("frame generation", crate::dlssfg::status()),
        ("DLSS frame generation's count", crate::dlssfg::figures()),
        ("Ray Reconstruction", crate::rr::status()),
        ("Max Ray Tracing", crate::max_rt::status()),
        ("Reflex", crate::reflex::status()),
        ("HDR", crate::hdr::status()),
        ("window", crate::host::display_mode_status()),
    ];
    lines.extend(said.into_iter().filter(|(_, s)| !s.is_empty()).map(|(what, s)| format!("{what}: {s}")));
    lines.join("\n") + "\n"
}

// The folder.

/// What a report needs to find, and what it takes out.
struct Places {
    root: PathBuf,
    title_data: Option<PathBuf>,
    /// `WOOL_DATA_DIR`, where `stalls.log` is.
    data_dir: Option<PathBuf>,
    play_log: Option<PathBuf>,
    names: Names,
    started: Option<SystemTime>,
}

impl Places {
    fn now() -> Option<Places> {
        Some(Places {
            root: root()?,
            title_data: TITLE_DATA.get().cloned(),
            data_dir: std::env::var_os("WOOL_DATA_DIR").filter(|d| !d.is_empty()).map(PathBuf::from),
            play_log: PLAY_LOG.get().cloned().flatten(),
            names: Names::of_this_pc(),
            started: STARTED.get().map(|s| s.1),
        })
    }
}

/// wooL's folder: the program's, or the one above it if that is `bin`.
fn root() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let bin = dir.file_name().is_some_and(|n| n.eq_ignore_ascii_case("bin"));
    Some(if bin { dir.parent().unwrap_or(dir) } else { dir }.to_path_buf())
}

/// Writes the report, on the writing thread.
fn write(kind: Kind) {
    /// When the last of each kind was begun, in seconds of the run.
    static LAST: [AtomicU64; 4] = [const { AtomicU64::new(u64::MAX) }; 4];
    let now = STARTED.get().map_or(0, |(at, _)| at.elapsed().as_secs());
    let last = LAST[kind as usize].load(Relaxed);
    if last != u64::MAX && now < last + kind.gap_s() {
        eprintln!("report: no second {} report within {} s", kind.name(), kind.gap_s());
    } else {
        LAST[kind as usize].store(now, Relaxed);
        write_now(kind);
    }
    if kind == Kind::Key {
        BUSY.store(false, Relaxed);
    }
}

fn write_now(kind: Kind) {
    let Some(places) = Places::now() else { return };
    let (stamp, when) = local_now();
    let Some(folder) = make_folder(&places.root.join("reports"), kind, &stamp) else {
        eprintln!("report: no folder could be made for the {} report", kind.name());
        if kind == Kind::Key {
            tell(|| Saved::Not);
        }
        return;
    };
    let mut figured = Ok(());
    if kind == Kind::Key {
        // First what does not last.
        crate::capture::shoot_for_report(folder.join(PICTURE));
        figured = std::fs::write(folder.join("figures.txt"), places.names.mask(&figures()));
    }
    if matches!(kind, Kind::Key | Kind::Hang) {
        wool_core::logging::flush();
    }
    let text = match kind {
        Kind::Key => "F9 was pressed".into(),
        Kind::Hang => std::mem::take(&mut *HANG.lock().unwrap_or_else(|e| e.into_inner())),
        Kind::Crash | Kind::Gpu => {
            last_words(&places, CRASHED.load(Acquire)).unwrap_or_else(|| "crashes.log says nothing about it".into())
        }
    };
    let written = fill(&places, &folder, kind, &text, &when).and(figured);
    // Last, as the least sure to come to an end.
    if kind == Kind::Crash
        && let Some(text) = CRASH_MEMORY.get().and_then(|memory| memory(&|bytes: &mut [u8]| places.names.blank(bytes)))
        // Said first, so that the file is never there without it.
        && add_to_why(&folder, MEMORY_SAID).is_ok()
    {
        let _ = std::fs::write(folder.join(MEMORY), places.names.mask(&text));
    }
    if matches!(kind, Kind::Crash | Kind::Gpu)
        && let Some(stacks) = crate::stall::every_stack()
    {
        let _ = std::fs::write(folder.join("stacks.txt"), places.names.mask(&stacks) + "\n");
    }
    let name = folder.file_name().unwrap_or_default().to_string_lossy().into_owned();
    match &written {
        Ok(()) => {
            keep_newest(&places.root.join("reports"), kind == Kind::Key);
            eprintln!("report: written into reports\\{name}");
        }
        Err(error) => {
            eprintln!("report: NOT written whole into reports\\{name}: {error}");
            // (Only if nothing at all is in it.)
            let _ = std::fs::remove_dir(&folder);
        }
    }
    if kind == Kind::Key {
        let written = written.is_ok();
        tell(move || {
            let picture = picture_done(&folder, PICTURE_PATIENCE);
            match (written, picture) {
                (false, _) => Saved::Not,
                (true, false) => Saved::NoPicture,
                (true, true) => Saved::Whole,
            }
        });
    }
}

/// What the player is told of a report by F9.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Saved {
    Whole,
    NoPicture,
    Not,
}

impl Saved {
    /// The card's two lines.
    fn texts(self) -> [&'static str; 2] {
        match self {
            Saved::Whole => ["overlay.report_saved", "overlay.report_where"],
            Saved::NoPicture => ["overlay.report_saved", "overlay.report_no_picture"],
            Saved::Not => ["overlay.report_failed", "overlay.report_failed_why"],
        }
    }
}

/// Shows the card once `saved` knows, on a thread of its own: a crash's report
/// does not wait for a picture.
fn tell(saved: impl FnOnce() -> Saved + Send + 'static) {
    let _ = std::thread::Builder::new().name("wool-report-card".into()).spawn(move || {
        let [title, line] = saved().texts().map(wool_core::i18n::text);
        if let Some(_card) = crate::overlay::try_show_news(title, line) {
            std::thread::sleep(Duration::from_secs(4));
        }
    });
}

const PICTURE: &str = "picture.png";
/// The next picture the title presents is taken: a window that is minimised
/// shows none. Less than the time between two presses that count
/// ([`Kind::gap_s`]), so that each has its own.
const PICTURE_PATIENCE: Duration = Duration::from_secs(4);

/// Waits for the picture to be whole in `folder`, and says in `why.txt` how it
/// went; whether it is there.
fn picture_done(folder: &Path, most: Duration) -> bool {
    let path = folder.join(PICTURE);
    let began = Instant::now();
    let size = loop {
        if let Some(size) = whole_png(&path) {
            break Some(size);
        }
        if began.elapsed() >= most {
            break None;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let said = match size {
        Some(size) => format!("  {PICTURE}: {size} bytes"),
        None if crate::capture::unshoot(&path) => format!("  {PICTURE}: none, the title showed no picture for {} s", most.as_secs()),
        None => format!("  {PICTURE}: could not be written (is the disk full?); play.log may say why"),
    };
    let _ = add_to_why(folder, &said);
    if size.is_none() {
        eprintln!("report:{}", &said[1..]);
    }
    size.is_some()
}

/// The length of the file at `path`, if it is a PNG to its end.
fn whole_png(path: &Path) -> Option<u64> {
    const END: [u8; 12] = *b"\0\0\0\0IEND\xAE\x42\x60\x82";
    let mut file = std::fs::File::open(path).ok()?;
    let mut end = [0; END.len()];
    let size = file.seek(SeekFrom::End(-(END.len() as i64))).ok()? + END.len() as u64;
    file.read_exact(&mut end).ok()?;
    (end == END).then_some(size)
}

fn add_to_why(folder: &Path, line: &str) -> std::io::Result<()> {
    let mut why = std::fs::OpenOptions::new().append(true).open(folder.join("why.txt"))?;
    writeln!(why, "{line}")
}

fn make_folder(reports: &Path, kind: Kind, stamp: &str) -> Option<PathBuf> {
    std::fs::create_dir_all(reports).ok()?;
    let base = format!("{stamp}-{}", kind.name());
    // A second one in the same second gets a number.
    std::iter::once(base.clone())
        .chain((2..100).map(|n| format!("{base}-{n}")))
        .map(|name| reports.join(name))
        .find(|folder| std::fs::create_dir(folder).is_ok())
}

/// The last record of `crashes.log`, which begins with its time: `thread`'s,
/// if it has one (0: whichever is last).
fn last_words(places: &Places, thread: u32) -> Option<String> {
    let bytes = std::fs::read(places.title_data.as_ref()?.join("crashes.log")).ok()?;
    let text = String::from_utf8_lossy(&bytes[bytes.len().saturating_sub(256 << 10)..]).into_owned();
    let starts = text.match_indices("unix time ").map(|(at, _)| at).filter(|&at| at == 0 || text[..at].ends_with('\n'));
    let starts: Vec<usize> = starts.collect();
    let records = starts.iter().enumerate().map(|(i, &at)| &text[at..starts.get(i + 1).copied().unwrap_or(text.len())]);
    let records: Vec<&str> = records.collect();
    let its = format!(", thread {thread}");
    let own = records.iter().rfind(|r| r.lines().next().is_some_and(|head| head.ends_with(&its)));
    Some(own.or(records.last()).copied().unwrap_or(&text).trim_end().to_owned())
}

/// Everything but the picture and the figures. What cannot be copied is said
/// in `why.txt`, and the rest goes on; an error if what is our own could not
/// be written.
fn fill(places: &Places, folder: &Path, kind: Kind, text: &str, when: &str) -> std::io::Result<()> {
    let mask = |s: &str| places.names.mask(s);
    let sha = EXE_SHA256.get().map_or("not known yet", |s| s);
    // First, so that a report cut short still says what it is for.
    let logs = places.root.join("logs");
    let play_log = places.play_log.clone().or_else(|| newest_log(&logs, "wool-series"));
    let log_name = play_log.as_ref().and_then(|p| p.file_name()).map_or("not known".into(), |n| n.to_string_lossy());
    // (Always the run that writes it: none is written at the next start.)
    let head = format!(
        "wooL report: {}\ntime: {when} (local), process {}\nrun: began {}, log {}\nwool.exe sha256: {sha}\n{}\n\n{}\n\nfiles:\n",
        kind.name(),
        std::process::id(),
        BEGAN.get().map_or("not known", |b| b),
        mask(&log_name),
        FACTS.get().map_or(String::new(), |facts| facts()),
        mask(text.trim_end())
    );
    let mut written = std::fs::write(folder.join("why.txt"), head);
    let mut notes = Vec::new();
    let mut copy = |name: &str, from: Option<PathBuf>| {
        notes.push(match from {
            None => format!("  {name}: none found"),
            Some(from) => match copy_masked(&from, &folder.join(name), &places.names) {
                Ok(taken) => format!("  {name}: {} ({taken})", mask(&from.display().to_string())),
                Err(e) => format!("  {name}: not copied from {}: {e}", mask(&from.display().to_string())),
            },
        });
    };
    copy("play.log", play_log);
    copy("prepare.log", newest_log(&logs, "wool-prepare-"));
    let first = |of: Vec<PathBuf>| of.into_iter().find(|p| p.is_file());
    for name in ["settings.ini", "menu_style.ini", "crashes.log"] {
        copy(name, first(places.title_data.iter().map(|d| d.join(name)).collect()));
    }
    copy("bindings.ini", first(vec![places.root.join("bindings.ini"), places.root.join("bin").join("bindings.ini")]));
    let title_data = places.title_data.as_ref();
    let beside = [Some(&places.root), title_data, Some(&places.root.join("bin"))].map(|d| d.map(|d| d.join("controls.ini")));
    copy("controls.ini", first(beside.into_iter().flatten().collect()));
    copy("stalls.log", first(places.data_dir.iter().map(|d| d.join("stalls.log")).collect()));
    let env: String = wool_env().iter().map(|(k, v)| format!("{k}={v}\n")).collect();
    written = written.and(std::fs::write(folder.join("env.txt"), mask(&env)));
    let exe = std::env::current_exe().ok();
    let size = exe.as_ref().and_then(|e| std::fs::metadata(e).ok()).map_or(0, |m| m.len());
    let path = exe.map_or("not known".into(), |e| mask(&e.display().to_string()));
    written = written.and(std::fs::write(folder.join("exe.txt"), format!("path: {path}\nsize: {size} bytes\nsha256: {sha}\n")));
    if kind != Kind::Key
        && let (Some(dir), Some(started)) = (&places.title_data, places.started)
    {
        notes.extend(title_s_own(&dir.join("temp"), folder, started, &places.names));
    }
    written.and(add_to_why(folder, &notes.join("\n")))
}

/// Copies `from`, or its beginning and its end, as UTF-8 and without names;
/// says what was taken.
fn copy_masked(from: &Path, to: &Path, names: &Names) -> std::io::Result<String> {
    let mut file = std::fs::File::open(from)?;
    let len = file.metadata()?.len();
    let mut mark = [0; 2];
    let marked = file.read(&mut mark)? == 2;
    // What a script's shell writes may be UTF-16, by its first two bytes.
    let wide: Option<fn([u8; 2]) -> u16> = match mark {
        [0xFF, 0xFE] if marked => Some(u16::from_le_bytes),
        [0xFE, 0xFF] if marked => Some(u16::from_be_bytes),
        _ => None,
    };
    let mut part = |at: u64, most: u64| -> std::io::Result<String> {
        file.seek(SeekFrom::Start(at))?;
        let mut bytes = Vec::new();
        (&mut file).take(most).read_to_end(&mut bytes)?;
        Ok(match wide {
            Some(word) => char::decode_utf16(bytes.chunks_exact(2).map(|b| word([b[0], b[1]])))
                .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
                .collect(),
            None => String::from_utf8_lossy(&bytes).into_owned(),
        })
    };
    let (text, taken) = if len <= HEAD + TAIL {
        // (A log that is being written grows meanwhile: not past what was there.)
        (part(0, len)?, format!("{len} bytes"))
    } else {
        // Both parts whole lines, and whole words of UTF-16.
        let head = part(0, HEAD)?;
        let head = &head[..head.rfind('\n').map_or(head.len(), |at| at + 1)];
        let tail = part((len - TAIL).next_multiple_of(2), TAIL)?;
        let tail = &tail[tail.find('\n').map_or(0, |at| at + 1)..];
        let gap = "[wooL: the middle of this file is left out here]\n";
        (format!("{head}{gap}{tail}"), format!("the beginning and the end of {len} bytes"))
    };
    std::fs::write(to, names.mask(text.trim_start_matches('\u{FEFF}')))?;
    Ok(taken)
}

/// The title's own crash logs of this run. Its dumps hold the program's memory,
/// names and all: said, not taken.
fn title_s_own(temp: &Path, folder: &Path, since: SystemTime, names: &Names) -> Vec<String> {
    let mut notes = Vec::new();
    for entry in std::fs::read_dir(temp).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let lower = name.to_ascii_lowercase();
        let (log, dump) = (lower.ends_with(".crash.log"), lower.ends_with(".dmp"));
        if !log && !dump || entry.metadata().and_then(|m| m.modified()).map_or(true, |at| at < since) {
            continue;
        }
        let shown = names.mask(&name);
        notes.push(if dump {
            format!("  {shown}: a dump of the title's own, left in data\\...\\temp: it cannot be cleaned of names")
        } else {
            match copy_masked(&entry.path(), &folder.join(format!("game-{shown}").replace(['<', '>'], "_")), names) {
                Ok(taken) => format!("  game-{shown}: {taken}"),
                Err(e) => format!("  game-{shown}: not copied: {e}"),
            }
        });
    }
    notes
}

/// Keeps the newest [`KEEP`] folders of the key (`key`) or of the other
/// kinds. An older one loses the files a report writes, and goes if that
/// leaves it empty; nothing else in `reports` is touched.
fn keep_newest(reports: &Path, key: bool) {
    let mut names: Vec<String> = std::fs::read_dir(reports)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| report_kind(n).is_some_and(|k| (k == Kind::Key) == key))
        .collect();
    // The time leads the name.
    names.sort();
    for name in &names[..names.len().saturating_sub(KEEP)] {
        let folder = reports.join(name);
        for file in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            let name = file.file_name().to_string_lossy().into_owned();
            let ours = OWN_FILES.contains(&name.as_str()) || name.starts_with("game-");
            if ours && file.file_type().is_ok_and(|t| t.is_file()) {
                let _ = std::fs::remove_file(file.path());
            }
        }
        let _ = std::fs::remove_dir(&folder);
    }
}

/// The kind a report folder's name says, `YYYYMMDD-HHMMSS-kind`, with `-N`
/// after it for a second one in the same second; `None`: not one of ours.
pub fn report_kind(name: &str) -> Option<Kind> {
    let (stamp, rest) = (name.get(..15)?, name.get(15..)?.strip_prefix('-')?);
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !(digits(&stamp[..8]) && &stamp[8..9] == "-" && digits(&stamp[9..])) {
        return None;
    }
    let kind = match rest.split_once('-') {
        Some((kind, n)) if digits(n) => kind,
        Some(_) => return None,
        None => rest,
    };
    Kind::ALL.into_iter().find(|k| k.name() == kind)
}

/// The newest file of `dir` whose name begins with `prefix` and ends in `.log`.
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

/// Every `WOOL_*` variable, by name; what is a secret by its name is not shown.
fn wool_env() -> Vec<(String, String)> {
    let mut vars: Vec<(String, String)> = std::env::vars_os()
        .filter_map(|(k, v)| Some((k.into_string().ok()?, v.to_string_lossy().into_owned())))
        .filter(|(k, _)| k.starts_with("WOOL_"))
        .map(|(k, v)| if secret(&k) { (k, "(not shown)".into()) } else { (k, v) })
        .collect();
    vars.sort();
    vars
}

fn secret(name: &str) -> bool {
    ["_TOKEN", "_SECRET", "_PASSWORD", "ART_KEY"].iter().any(|end| name.ends_with(end))
}

/// The local time, for a folder's name and to be read.
fn local_now() -> (String, String) {
    use windows_sys::Win32::Foundation::SYSTEMTIME;
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    // SAFETY: a zeroed SYSTEMTIME is valid; the call fills it.
    let t = unsafe {
        let mut t: SYSTEMTIME = std::mem::zeroed();
        GetLocalTime(&mut t);
        t
    };
    let (y, mo, d, h, mi, s) = (t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond);
    (format!("{y:04}{mo:02}{d:02}-{h:02}{mi:02}{s:02}"), format!("{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}:{s:02}"))
}

/// The file behind the process's stderr when it is a file on disk (the
/// launcher's log); `None` for a pipe or a console.
fn stderr_file() -> Option<PathBuf> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{FILE_TYPE_DISK, GetFileType, GetFinalPathNameByHandleW};
    let handle = std::io::stderr().as_raw_handle();
    // SAFETY: a plain query of our own handle.
    if handle.is_null() || unsafe { GetFileType(handle) } != FILE_TYPE_DISK {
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

/// The SHA-256 of the file at `path`, as releases give it, and its size.
fn sha256_file(path: &Path) -> std::io::Result<(String, u64)> {
    use windows_sys::Win32::Security::Cryptography::{
        BCRYPT_HASH_HANDLE, BCRYPT_SHA256_ALG_HANDLE, BCryptCreateHash, BCryptDestroyHash, BCryptFinishHash,
        BCryptHashData,
    };
    let done = |status: i32| if status < 0 { Err(std::io::Error::other(format!("status {status:#010x}"))) } else { Ok(()) };
    let mut file = std::fs::File::open(path)?;
    let mut hash: BCRYPT_HASH_HANDLE = std::ptr::null_mut();
    // SAFETY: the system's own SHA-256; it keeps the hash's memory itself.
    done(unsafe { BCryptCreateHash(BCRYPT_SHA256_ALG_HANDLE, &mut hash, std::ptr::null_mut(), 0, std::ptr::null(), 0, 0) })?;
    let result = (|| {
        let (mut buffer, mut size) = (vec![0u8; 1 << 20], 0);
        loop {
            let n = file.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            size += n as u64;
            // SAFETY: `hash` is open; `n` bytes of the buffer were read.
            done(unsafe { BCryptHashData(hash, buffer.as_ptr(), n as u32, 0) })?;
        }
        let mut digest = [0u8; 32];
        // SAFETY: `hash` is open; the output has a SHA-256's 32 bytes.
        done(unsafe { BCryptFinishHash(hash, digest.as_mut_ptr(), 32, 0) })?;
        Ok((digest.iter().map(|b| format!("{b:02x}")).collect(), size))
    })();
    // SAFETY: made above.
    unsafe { BCryptDestroyHash(hash) };
    result
}

#[cfg(test)]
mod tests;
