use super::*;

/// A folder of this test's own, empty.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wool-reports-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn put(path: PathBuf, bytes: impl AsRef<[u8]>) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

fn places(root: &Path) -> Places {
    let title = root.join("data").join("7952987A");
    put(title.join("settings.ini"), "upscaler_mode = performance\n");
    put(title.join("crashes.log"), "unix time 1, process 2\nan old one\n\nunix time 3, process 4\nwool: a new one\n  #0 x\n");
    put(root.join("data").join("stalls.log"), "a stall\n");
    put(root.join("bin").join("bindings.ini"), "jump = Space\n");
    put(root.join("logs").join("wool-prepare-20261211-100000.log"), "prepared\n");
    put(root.join("logs").join("wool-seriesx-kbm-20261211-100005.log"), "line one\nexe at C:\\Users\\Tester\\wool.exe\n");
    Places {
        root: root.to_path_buf(),
        title_data: Some(title),
        data_dir: Some(root.join("data")),
        play_log: None,
        names: Names::new(&["Tester".into()], "TESTER-PC"),
        started: Some(SystemTime::now() - Duration::from_secs(60)),
    }
}

fn read(folder: &Path, name: &str) -> String {
    std::fs::read_to_string(folder.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

#[test]
fn a_report_holds_what_happened_and_the_run_s_files_and_no_name() {
    let root = scratch("holds");
    let places = places(&root);
    let temp = places.title_data.as_ref().unwrap().join("temp");
    put(temp.join("x.crash.log"), "said C:\\Users\\tester\\a on tester-pc");
    put(temp.join("x.dmp"), "Tester");
    let folder = make_folder(&root.join("reports"), Kind::Hang, "20261211-120000").unwrap();
    assert_eq!(folder, root.join("reports").join("20261211-120000-hang"));
    fill(&places, &folder, Kind::Hang, "stood at C:\\Users\\Tester\\x", "the time").unwrap();
    let why = read(&folder, "why.txt");
    assert!(why.starts_with("wooL report: hang\ntime: the time"), "{why}");
    assert!(why.contains("\nrun: began not known, log wool-seriesx-kbm-20261211-100005.log\n"), "{why}");
    assert!(why.contains("stood at C:\\Users\\<user>\\x"), "{why}");
    assert!(why.contains("x.dmp: a dump of the title's own, left in"), "{why}");
    assert!(why.contains("  menu_style.ini: none found"), "{why}");
    assert_eq!(read(&folder, "play.log"), "line one\nexe at C:\\Users\\<user>\\wool.exe\n");
    assert_eq!(read(&folder, "game-x.crash.log"), "said C:\\Users\\<user>\\a on <pc>");
    for name in ["prepare.log", "settings.ini", "bindings.ini", "crashes.log", "stalls.log", "env.txt", "exe.txt"] {
        read(&folder, name);
    }
    for file in std::fs::read_dir(&folder).unwrap().flatten() {
        let name = file.file_name().into_string().unwrap();
        assert!(OWN_FILES.contains(&&*name) || name.starts_with("game-"), "{name} would never be removed");
        // (This test's own folder is under the name of who runs it.)
        assert!(!read(&folder, &name).to_lowercase().contains("tester"), "{name}");
    }
    // F9's takes nothing of the title's own; a second in the same second gets its own folder.
    let key = make_folder(&root.join("reports"), Kind::Key, "20261211-120000").unwrap();
    fill(&places, &key, Kind::Key, "F9 was pressed", "the time").unwrap();
    assert!(!key.join("game-x.crash.log").exists());
    let again = make_folder(&root.join("reports"), Kind::Hang, "20261211-120000").unwrap();
    assert_eq!(again, root.join("reports").join("20261211-120000-hang-2"));
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_crash_is_told_by_the_last_record_of_the_crash_log() {
    let root = scratch("words");
    let places = places(&root);
    assert_eq!(last_words(&places, 0).unwrap(), "unix time 3, process 4\nwool: a new one\n  #0 x");
    put(places.title_data.as_ref().unwrap().join("crashes.log"), "unix time 5, process 6\nthe only one\n");
    assert_eq!(last_words(&places, 9).unwrap(), "unix time 5, process 6\nthe only one");
    // Two at once: the one whose registers are kept, though it is not the last.
    let two = "unix time 7, process 6, thread 9\nan old one\nunix time 8, process 6, thread 9\nthe first\nunix time 8, process 6, thread 99\nthe other\n";
    put(places.title_data.as_ref().unwrap().join("crashes.log"), two);
    assert_eq!(last_words(&places, 9).unwrap(), "unix time 8, process 6, thread 9\nthe first");
    assert_eq!(last_words(&places, 99).unwrap(), "unix time 8, process 6, thread 99\nthe other");
    assert_eq!(last_words(&places, 0).unwrap(), "unix time 8, process 6, thread 99\nthe other");
    std::fs::remove_dir_all(&root).unwrap();
}

/// Each of our own files in turn cannot be written (a folder stands in its
/// place), as on a full disk: the report is not said to be saved.
#[test]
fn a_report_that_is_not_written_is_not_said_to_be() {
    let root = scratch("unwritten");
    let places = places(&root);
    for name in ["why.txt", "env.txt", "exe.txt"] {
        let folder = root.join("reports").join(name);
        std::fs::create_dir_all(folder.join(name)).unwrap();
        assert!(fill(&places, &folder, Kind::Key, "F9 was pressed", "the time").is_err(), "{name}");
    }
    assert!(fill(&places, &root.join("gone"), Kind::Key, "", "").is_err());
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_picture_is_said_to_be_there_only_when_it_is_whole() {
    let _one = crate::capture::SHOT_TESTS.lock().unwrap_or_else(|e| e.into_inner());
    let root = scratch("picture");
    let most = Duration::from_millis(1);
    put(root.join("why.txt"), "files:\n");
    let png = [&b"\x89PNG\r\n\x1a\nthe picture"[..], b"\0\0\0\0IEND\xAE\x42\x60\x82"].concat();
    // Not there, asked for and never shown; cut short; and whole.
    crate::capture::shoot_for_report(root.join(PICTURE));
    assert!(!picture_done(&root, most));
    put(root.join(PICTURE), &png[..png.len() - 1]);
    assert!(!picture_done(&root, most));
    put(root.join(PICTURE), b"x");
    assert!(!picture_done(&root, most));
    put(root.join(PICTURE), &png);
    assert!(picture_done(&root, most));
    let why = read(&root, "why.txt");
    let lines: Vec<&str> = why.lines().collect();
    assert_eq!(lines.len(), 5, "{why}");
    assert!(lines[1].contains("none, the title showed no picture"), "{why}");
    assert!(lines[2].contains("could not be written") && lines[3] == lines[2], "{why}");
    assert_eq!(lines[4], format!("  picture.png: {} bytes", png.len()));
    // One that comes late, while it is waited for.
    std::fs::remove_file(root.join(PICTURE)).unwrap();
    let late = root.join(PICTURE);
    let writer = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(120));
        std::fs::write(late, png).unwrap();
    });
    assert!(picture_done(&root, Duration::from_secs(20)));
    writer.join().unwrap();
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn the_card_has_words_for_each_end() {
    for saved in [Saved::Whole, Saved::NoPicture, Saved::Not] {
        for key in saved.texts() {
            assert_ne!(wool_core::i18n::text(key), key, "no words for {key}");
        }
    }
    assert_ne!(Saved::Not.texts()[0], Saved::Whole.texts()[0]);
}

/// A thread of the title's is made by Windows, and the one that crashed may hold
/// the heap: nothing is taken from it. (Rust makes its handle of such a thread on
/// the process' own heap, past any allocator that counts, so that heap's blocks
/// are counted, in a process with nothing else going on.)
#[test]
fn a_thread_of_the_titles_asks_for_its_report_without_the_heap() {
    use windows_sys::Win32::System::Memory::{GetProcessHeap, HeapWalk, PROCESS_HEAP_ENTRY};
    use windows_sys::Win32::System::Threading::{CreateThread, INFINITE, WaitForSingleObject};
    const CHILD: &str = "WOOL_TEST_REPORT_HEAP";
    if std::env::var_os(CHILD).is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "reports::tests::a_thread_of_the_titles_asks_for_its_report_without_the_heap"])
            .env(CHILD, "1")
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        return;
    }
    /// The heap's blocks in use.
    fn blocks() -> u32 {
        const BUSY: u16 = 4;
        // SAFETY: zero is where a walk begins; the walk only reads, and nothing else runs.
        unsafe {
            let mut entry: PROCESS_HEAP_ENTRY = std::mem::zeroed();
            let mut n = 0;
            while HeapWalk(GetProcessHeap(), &mut entry) != 0 {
                n += u32::from(entry.wFlags & BUSY != 0);
            }
            n
        }
    }
    static USED: [AtomicU32; 2] = [const { AtomicU32::new(u32::MAX) }; 2];
    unsafe extern "system" fn fell(_: *mut std::ffi::c_void) -> u32 {
        let before = blocks();
        write_and_wait(Kind::Crash, Duration::ZERO);
        crashed(0);
        let asked = blocks();
        // That the count sees what it is for.
        let _ = std::thread::current();
        USED[0].store(asked - before, Release);
        USED[1].store(blocks() - asked, Release);
        0
    }
    // As with a writer that has done one: nothing is waited for.
    let _ = WRITER.set(std::thread::current());
    DONE[Kind::Crash as usize].fetch_add(1, Release);
    // SAFETY: a thread of this program's, waited for.
    unsafe {
        let thread = CreateThread(std::ptr::null(), 0, Some(fell), std::ptr::null(), 0, std::ptr::null_mut());
        assert!(!thread.is_null());
        WaitForSingleObject(thread, INFINITE);
    }
    let [asking, handle] = USED.each_ref().map(|n| n.load(Acquire));
    assert_eq!(asking, 0);
    assert!(handle > 0, "the count would not see a handle being made");
}

#[test]
fn a_long_log_keeps_its_beginning_and_its_end_in_whole_lines() {
    let root = scratch("long");
    let names = Names::new(&[], "");
    let (from, to) = (root.join("from.log"), root.join("to.log"));
    let lines: String = (0..200_000).map(|i| format!("{i:07} a line of a log that goes on for a long time\n")).collect();
    assert!(lines.len() as u64 > HEAD + TAIL);
    std::fs::write(&from, &lines).unwrap();
    assert!(copy_masked(&from, &to, &names).unwrap().starts_with("the beginning and the end of "));
    let cut = std::fs::read_to_string(&to).unwrap();
    let whole = |l: &&str| l.len() == lines.lines().next().unwrap().len();
    assert_eq!(cut.lines().filter(|l| !whole(l)).collect::<Vec<_>>(), ["[wooL: the middle of this file is left out here]"]);
    assert!(cut.starts_with("0000000 ") && cut.contains("\n0199999 "));
    // A shell's UTF-16, whole and cut.
    for (text, last) in [("first\r\nC:\\Users\\Someone\\x سجل\r\n", "<user>\\x سجل\r\n"), (&*lines, "\n0199999 a line of a log that goes on for a long time\n")] {
        let mut wide = vec![0xFF, 0xFE];
        wide.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
        std::fs::write(&from, wide).unwrap();
        copy_masked(&from, &to, &names).unwrap();
        let read = std::fs::read_to_string(&to).unwrap();
        assert!(!read.contains(['\0', '\u{FFFD}', '\u{FEFF}']));
        assert!(read.starts_with(&text[..5]) && read.ends_with(last));
    }
    std::fs::write(&from, "").unwrap();
    assert_eq!(copy_masked(&from, &to, &names).unwrap(), "0 bytes");
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn the_newest_ten_stay_and_only_our_own_files_ever_go() {
    let root = scratch("keep");
    let reports = root.join("reports");
    for i in 0..12 {
        for kind in ["key", "crash"] {
            put(reports.join(format!("20261211-1200{i:02}-{kind}")).join("why.txt"), "x");
        }
    }
    put(reports.join("20261211-120000-key").join("mine.txt"), "the player's");
    put(reports.join("notes").join("why.txt"), "the player's");
    keep_newest(&reports, true);
    let names = |kind: &str| {
        let all = std::fs::read_dir(&reports).unwrap().flatten().map(|e| e.file_name().into_string().unwrap());
        let mut names: Vec<String> = all.filter(|n| n.ends_with(kind)).collect();
        names.sort();
        names
    };
    let last = |from: usize, kind: &str| (from..12).map(|i| format!("20261211-1200{i:02}-{kind}")).collect::<Vec<_>>();
    // The oldest stays for the player's file, without ours.
    let oldest = reports.join("20261211-120000-key");
    assert!(oldest.join("mine.txt").is_file() && !oldest.join("why.txt").exists());
    assert_eq!(names("-key")[1..], last(2, "key")[..]);
    // Presses of F9 take no crash's report away.
    assert_eq!(names("-crash"), last(0, "crash"));
    keep_newest(&reports, false);
    assert_eq!(names("-crash"), last(2, "crash"));
    assert!(reports.join("notes").join("why.txt").is_file());
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn only_our_folders_are_taken_for_reports() {
    for (name, kind) in [
        ("20261211-120000-key", Some(Kind::Key)),
        ("20261211-120000-crash-2", Some(Kind::Crash)),
        ("20261211-120000-hang-12", Some(Kind::Hang)),
        ("20261211-120000-gpu", Some(Kind::Gpu)),
        ("20261211-120000-other", None),
        ("20261211-120000-key-", None),
        ("20261211-120000-key-x", None),
        ("2026121a-120000-key", None),
        ("20261211-120000", None),
        ("لعبة", None),
    ] {
        assert_eq!(report_kind(name), kind, "{name}");
    }
}

#[test]
fn the_frame_times_are_said_with_the_long_ones() {
    assert_eq!(times_text(&[]), "frame times: none yet");
    let mut times = vec![20_000; 99];
    times.push(120_000);
    let text = times_text(&times);
    assert!(text.starts_with("frame times: the title's last 100 pictures, 47.6 a second; median 20.0 ms,"), "{text}");
    assert!(text.contains("longest 120.0\nthe last 60 in ms: 20.0 ") && text.ends_with(" 120.0"), "{text}");
}

#[test]
fn a_known_file_has_its_known_sha256() {
    let root = scratch("sha");
    let file = root.join("abc");
    std::fs::write(&file, b"abc").unwrap();
    let known = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    assert_eq!(sha256_file(&file).unwrap(), (known.to_owned(), 3));
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_variable_that_is_a_secret_is_not_shown() {
    assert!(secret("WOOL_ACHIEVEMENT_TOKEN") && secret("WOOL_UI_ART_KEY"));
    assert!(!secret("WOOL_KEYS_ON_EVENT") && !secret("WOOL_WALK_KEY"));
}

/// The threads themselves, in a process and a folder of their own: F9 twice
/// while it is held, then a crash that waits for its report.
#[test]
fn a_press_and_a_crash_each_leave_a_report() {
    const CHILD: &str = "WOOL_TEST_REPORTS_CHILD";
    if std::env::var_os(CHILD).is_none() {
        // The root is the program's folder: a copy of this program in one.
        let root = scratch("threads");
        let exe = root.join("bin").join("wool-test.exe");
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::copy(std::env::current_exe().unwrap(), &exe).unwrap();
        put(root.join("title").join("crashes.log"), "unix time 1, process 2\nwool: it fell\n");
        let output = std::process::Command::new(&exe)
            .args(["--exact", "reports::tests::a_press_and_a_crash_each_leave_a_report", "--nocapture"])
            .env(CHILD, root.join("title"))
            .output()
            .unwrap();
        let log = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
        assert!(output.status.success(), "{log}");
        assert!(log.contains("exe            sha256 "), "{log}");
        let mut kinds: Vec<_> = std::fs::read_dir(root.join("reports"))
            .unwrap()
            .flatten()
            .map(|e| (report_kind(&e.file_name().to_string_lossy()).unwrap().name(), e.path()))
            .collect();
        kinds.sort();
        assert_eq!(kinds.iter().map(|k| k.0).collect::<Vec<_>>(), ["crash", "key"], "{log}");
        assert!(read(&kinds[0].1, "why.txt").contains("wool: it fell"));
        assert!(read(&kinds[1].1, "why.txt").contains("F9 was pressed"));
        assert!(read(&kinds[1].1, "figures.txt").contains("a screen without the world"));
        std::fs::remove_dir_all(&root).unwrap();
        return;
    }
    wool_core::logging::init();
    // Before the start nothing writes, and nothing is waited for.
    crashed(this_thread());
    crashed(0);
    use_title_data(std::env::var_os(CHILD).unwrap().into());
    start();
    while WRITER.get().is_none() {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(key(true) && key(true) && key(false));
    let began = Instant::now();
    while DONE[Kind::Key as usize].load(Acquire) == 0 && began.elapsed() < Duration::from_secs(20) {
        std::thread::sleep(Duration::from_millis(5));
    }
    // Two threads fall together: one report, and the second goes on once it is there.
    let first = this_thread();
    let second = std::thread::spawn(move || {
        crashed(first);
        DONE[Kind::Crash as usize].load(Acquire)
    });
    crashed(first);
    assert_eq!(DONE[Kind::Crash as usize].load(Acquire), 1);
    assert_eq!(second.join().unwrap(), 1);
    // A key that is the title's is left to it.
    key_given_away_by(|| true);
    assert!(!key(true));
}
