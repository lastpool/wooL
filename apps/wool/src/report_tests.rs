//! A real crash in a process of its own, wired as a run is, leaves its report.

use std::path::{Path, PathBuf};

const CHILD: &str = "WOOL_TEST_CRASH_CHILD";

#[link(name = "kernel32")]
unsafe extern "system" {
    fn SetErrorMode(mode: u32) -> u32;
}

/// `text` as a shell writes it to a file.
fn utf16(text: &str) -> Vec<u8> {
    [0xFF, 0xFE].into_iter().chain(text.encode_utf16().flat_map(u16::to_le_bytes)).collect()
}

/// What of `file` names somebody, whatever its encoding.
fn names_in(file: &Path, names: &[String]) -> Vec<String> {
    let bytes = std::fs::read(file).unwrap();
    let wide = |odd: usize| {
        let words = bytes[odd.min(bytes.len())..].chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]]));
        char::decode_utf16(words).map(|c| c.unwrap_or(' ')).collect::<String>().to_lowercase()
    };
    let read = [String::from_utf8_lossy(&bytes).to_lowercase(), wide(0), wide(1)];
    names.iter().filter(|n| read.iter().any(|text| text.contains(n.as_str()))).cloned().collect()
}

/// Stands beside the names in the memory of the crash.
const MARK: &[u8] = b"beside the name";

/// The memory that `memory.txt` shows in words of eight bytes, as it lay.
fn shown_bytes(memory: &str) -> Vec<u8> {
    let rows = memory.lines().filter_map(|l| l.strip_prefix("  +")?.split_once(' '));
    let words = rows.flat_map(|(_, row)| row.split(' ').take_while(|w| w.len() == 16));
    words.flat_map(|w| u64::from_str_radix(w, 16).unwrap_or(0).to_le_bytes()).collect()
}

#[test]
fn a_crash_of_the_program_leaves_a_report_that_names_nobody() {
    if let Some(title) = std::env::var_os(CHILD).map(PathBuf::from) {
        wool_core::logging::init();
        // SAFETY: no window of Windows' for this crash.
        unsafe { SetErrorMode(0x8003) };
        wool_hle::reports::start();
        wool_loader::report_crashes();
        wool_loader::log_crashes_to(title.join("crashes.log"));
        wool_hle::reports::use_title_data(title);
        wool_loader::after_a_crash(wool_hle::reports::crashed);
        wool_hle::reports::crash_memory_with(wool_loader::crash_memory);
        wool_hle::reports::facts_with(wool_hle::report_facts);
        wool_hle::modules::d3d12x::stacks_at_stop(wool_loader::stacks_together);
        std::thread::sleep(std::time::Duration::from_millis(300));
        // The user's name on the stack and behind a register, both widths.
        let user = std::env::var("USERNAME").unwrap();
        let wide: Vec<u16> = user.encode_utf16().collect();
        let mut held = [0u8; 200];
        held[..user.len()].copy_from_slice(user.as_bytes());
        for (i, unit) in wide.iter().enumerate() {
            held[100 + i * 2..][..2].copy_from_slice(&unit.to_le_bytes());
        }
        // Beside them, what is to be seen.
        held[60..][..MARK.len()].copy_from_slice(MARK);
        let held = std::hint::black_box(held);
        // SAFETY: none: this is the crash, with `held`'s address in rcx.
        unsafe { std::arch::asm!("mov dword ptr [rax], 1", in("rax") 0x40usize, in("rcx") held.as_ptr()) };
        unreachable!("it has crashed");
    }
    let var = |name: &str| std::env::var(name).unwrap_or_default();
    let (profile, user, pc) = (var("USERPROFILE"), var("USERNAME"), var("COMPUTERNAME"));
    assert!(user.len() > 2 && pc.len() > 2 && profile.len() > 4);
    let folder = profile.rsplit('\\').next().unwrap().to_owned();
    // Everything a run could write about whose PC it is.
    let told = format!(
        "wool.exe at {profile}\\wool\nhome={:?}\n{} of {} and {}\n//{}/{}/x\n",
        profile.to_uppercase(),
        user.to_uppercase(),
        pc.to_lowercase(),
        user.to_lowercase(),
        pc,
        folder.to_lowercase()
    );
    let root = std::env::temp_dir().join(format!("wool-crash-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let title = root.join("data").join("7952987A");
    for (path, bytes) in [
        (root.join("logs").join("wool-seriesx-kbm-1.log"), utf16(&told)),
        (root.join("logs").join("wool-prepare-1.log"), told.clone().into_bytes()),
        (root.join("controls.ini"), utf16(&told)),
        (title.join("settings.ini"), told.clone().into_bytes()),
        (title.join("menu_style.ini"), told.clone().into_bytes()),
        (title.join("temp").join("before.crash.log"), told.clone().into_bytes()),
        (root.join("bin").join("wool.exe"), std::fs::read(std::env::current_exe().unwrap()).unwrap()),
    ] {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }
    let output = std::process::Command::new(root.join("bin").join("wool.exe"))
        .args(["--exact", "report_tests::a_crash_of_the_program_leaves_a_report_that_names_nobody", "--nocapture"])
        .env(CHILD, &title)
        .env("WOOL_MODS_DIR", format!("{profile}\\mods"))
        .output()
        .unwrap();
    let log = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0xC000_0005_u32 as i32), "{log}");
    let reports: Vec<_> = std::fs::read_dir(root.join("reports")).unwrap_or_else(|e| panic!("{e}: {log}")).flatten().collect();
    assert_eq!(reports.len(), 1, "{log}");
    let report = reports[0].path();
    assert!(report.to_string_lossy().ends_with("-crash"));
    let why = std::fs::read_to_string(report.join("why.txt")).unwrap();
    assert!(why.contains("wool: unhandled exception 0xc0000005 at ") && why.contains("(write 0x40: "), "{why}");
    // The walk, from where it fell on.
    assert!(why.contains("\n  #0  ") && why.contains("\n  #5  "), "{why}");
    assert!(why.contains("first person: off, switched 0 times") && why.contains("kept request fix: off"), "{why}");
    let read = |name: &str| std::fs::read_to_string(report.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
    let (memory, stacks) = (read("memory.txt"), read("stacks.txt"));
    assert!(why.contains("\n  memory.txt: ") && why.contains("send it only if you are asked for it and agree"), "{why}");
    assert!(memory.contains(" c70001000000"), "the code: {memory}");
    assert!(memory.contains("\nrax 0x40: nothing readable\n") && memory.contains("\nrcx 0x"), "{memory}");
    assert!(memory.contains("  wool.exe+0x") && memory.contains("\n  +3f8 "), "{memory}");
    assert!(stacks.starts_with("where ") && stacks.contains(" < "), "{stacks}");
    let names = [user, pc, folder].map(|n| n.to_lowercase());
    // Nor are they there as numbers, while what stood beside them is.
    let bytes = root.join("bytes");
    std::fs::write(&bytes, shown_bytes(&memory)).unwrap();
    assert!(names_in(&bytes, &[String::from_utf8_lossy(MARK).into_owned()]).len() == 1, "{memory}");
    assert_eq!(names_in(&bytes, &names), Vec::<String>::new(), "{memory}");
    let mut files = 0;
    for file in std::fs::read_dir(&report).unwrap().flatten() {
        assert_eq!(names_in(&file.path(), &names), Vec::<String>::new(), "{:?}", file.file_name());
        files += 1;
    }
    assert!(files >= 10, "{files} files");
    if std::env::var_os("WOOL_TEST_KEEP").is_none() {
        std::fs::remove_dir_all(&root).unwrap();
    }
}
