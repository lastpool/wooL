//! NVIDIA's shader heap for wool.exe, settled at the start of `wool run --execute`.
//!
//! The driver keeps the compiled code of every pipeline in a heap of 512 MiB
//! by default, too small for the pipelines the pre-making keeps, and the
//! device is removed (`0x887A0005`) after some minutes of play. The heap is
//! a driver profile setting (`nvprofile`), which only an Administrator may
//! write. So when it is not set, Windows is asked once to run
//! `wool nv-profile --mb 2048` as Administrator (its own prompt, no window of
//! ours), and this run starts again so the device is made with it.
//!
//! - Set already (1024 MiB or more), or no NVIDIA driver: nothing is asked.
//! - Refused at the prompt: `<data>/nv-heap-declined` is written and the
//!   prompt is not shown again (delete that file to be asked again); the
//!   advisor keeps warning, as before.
//! - `<data>/nv-profile-drop.txt`, if there, names other shader-heap profiles
//!   (one per line) to remove in the same Administrator run; it is deleted
//!   once that run succeeds.

use std::path::{Path, PathBuf};

use wool_core::i18n;

/// The size asked for, MiB.
const MB: u32 = 2048;
/// Set on the run started again, so it never asks or starts again itself.
const AGAIN_ENV: &str = "WOOL_NV_HEAP_AGAIN";
/// Beside the title's data: the prompt was refused, do not ask again.
const DECLINED: &str = "nv-heap-declined";
/// Beside the title's data: other shader-heap profiles to remove, one per line.
const DROP_LIST: &str = "nv-profile-drop.txt";
/// How long the Administrator run may take, the prompt included.
const WAIT_MS: u32 = 5 * 60 * 1000;

/// Settles the shader heap before anything makes the device. `exe` is this
/// process' file, read before `host_name::apply` can rename it. Returns the
/// exit code of the run started again when there was one: the caller exits
/// with it.
pub fn settle(exe: Option<&Path>) -> Option<i32> {
    if std::env::var_os(AGAIN_ENV).is_some() {
        return None;
    }
    let exe = exe?;
    let own = exe.file_name()?.to_string_lossy().into_owned();
    if !needs_setting(crate::nvprofile::query_heap_mb(&own)) {
        return None;
    }
    let data = wool_core::Config::load().ok()?.data_dir;
    let declined = data.join(DECLINED);
    if declined.exists() {
        return None; // refused before: the advisor warns
    }
    let drop_file = data.join(DROP_LIST);
    let drop = std::fs::read_to_string(&drop_file).map(|t| drop_names(&t)).unwrap_or_default();
    eprintln!("{}", i18n::format("advisor.nv_heap_asking", &[&MB]));
    match run_as_admin(exe, &params(&drop)) {
        Elevated::Refused => {
            let _ = std::fs::create_dir_all(&data);
            let _ = std::fs::write(&declined, "The shader heap prompt was refused. Delete this file to be asked again.\r\n");
            eprintln!("{}", i18n::format("advisor.nv_heap_refused", &[&declined.display()]));
            None
        }
        Elevated::Failed(why) => {
            eprintln!("{}", i18n::format("advisor.nv_heap_failed", &[&why]));
            None
        }
        Elevated::Done(code) => {
            if needs_setting(crate::nvprofile::query_heap_mb(&own)) {
                eprintln!("{}", i18n::format("advisor.nv_heap_failed", &[&format!("exit code {code}")]));
                return None;
            }
            if !drop.is_empty() {
                let _ = std::fs::remove_file(&drop_file);
            }
            eprintln!("{}", i18n::format("advisor.nv_heap_set", &[&MB]));
            start_again(exe)
        }
    }
}

/// Whether the heap still has to be set: an NVIDIA driver is there and the
/// heap is the driver's default or below 1024 MiB.
fn needs_setting(read: Option<Option<u32>>) -> bool {
    matches!(read, Some(heap) if heap.is_none_or(|mb| mb < 1024))
}

/// The names in the drop list: one per line, blank lines and `#` lines left out.
fn drop_names(text: &str) -> Vec<String> {
    text.lines()
        .map(|l| l.trim().trim_start_matches('\u{feff}').replace('"', ""))
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect()
}

/// The Administrator run's arguments.
fn params(drop: &[String]) -> String {
    let mut out = format!("nv-profile --mb {MB}");
    for name in drop {
        out.push_str(&format!(" --drop-profile \"{name}\""));
    }
    out
}

enum Elevated {
    /// It ran, with this exit code.
    Done(u32),
    /// The prompt was answered no.
    Refused,
    /// It could not be started or did not end in time.
    Failed(String),
}

/// Runs `exe params` as Administrator: Windows shows its own prompt; the
/// run's console is hidden. Waits for it to end.
fn run_as_admin(exe: &Path, params: &str) -> Elevated {
    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_CANCELLED, GetLastError, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
    use windows_sys::Win32::UI::Shell::{
        SEE_MASK_FLAG_NO_UI, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW,
    };
    const SW_HIDE: i32 = 0;
    let wide = |t: &str| t.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let verb = wide("runas");
    let file = wide(&exe.to_string_lossy());
    let params = wide(params);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_FLAG_NO_UI,
        lpVerb: verb.as_ptr(),
        lpFile: file.as_ptr(),
        lpParameters: params.as_ptr(),
        nShow: SW_HIDE,
        ..Default::default()
    };
    // SAFETY: `info` and the zero-ended strings it points to live through the call.
    if unsafe { ShellExecuteExW(&mut info) } == 0 {
        // SAFETY: no other call in between.
        let error = unsafe { GetLastError() };
        return if error == ERROR_CANCELLED {
            Elevated::Refused
        } else {
            Elevated::Failed(format!("not started (error {error})"))
        };
    }
    if info.hProcess.is_null() {
        return Elevated::Failed("started without a process to wait for".to_owned());
    }
    // SAFETY: `hProcess` is ours (SEE_MASK_NOCLOSEPROCESS) until closed below.
    let result = unsafe {
        if WaitForSingleObject(info.hProcess, WAIT_MS) != WAIT_OBJECT_0 {
            Elevated::Failed("did not end in time".to_owned())
        } else {
            let mut code = 0u32;
            if GetExitCodeProcess(info.hProcess, &mut code) == 0 {
                Elevated::Failed("its exit code could not be read".to_owned())
            } else {
                Elevated::Done(code)
            }
        }
    };
    // SAFETY: closed once.
    unsafe { CloseHandle(info.hProcess) };
    result
}

/// Starts this run again, with the same arguments and the same console, so
/// the device is made with the heap just set; returns its exit code.
fn start_again(exe: &Path) -> Option<i32> {
    let status = std::process::Command::new(PathBuf::from(exe))
        .args(std::env::args_os().skip(1))
        .env(AGAIN_ENV, "1")
        .status();
    match status {
        Ok(status) => Some(status.code().unwrap_or(1)),
        Err(e) => {
            // Go on in this run: the heap may apply here as well.
            eprintln!("{}", i18n::format("advisor.nv_heap_failed", &[&e]));
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_default_or_small_heap_on_nvidia_is_set() {
        assert!(!needs_setting(None)); // no NVIDIA driver
        assert!(needs_setting(Some(None))); // the driver's 512 MiB
        assert!(needs_setting(Some(Some(512))));
        assert!(!needs_setting(Some(Some(1024))));
        assert!(!needs_setting(Some(Some(2048))));
    }

    #[test]
    fn the_drop_list_reads_one_name_a_line() {
        let text = "\u{feff}# old ones\r\nA (shader heap)\r\n\r\n  B \"x\" (shader heap)  \n";
        assert_eq!(drop_names(text), ["A (shader heap)", "B x (shader heap)"]);
        assert_eq!(
            params(&drop_names(text)),
            "nv-profile --mb 2048 --drop-profile \"A (shader heap)\" --drop-profile \"B x (shader heap)\""
        );
        assert_eq!(params(&[]), "nv-profile --mb 2048");
    }
}
