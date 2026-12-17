//! Where the processors go, by thread (`WOOL_THREAD_CPU`): every 5 s a
//! `thread cpu` line in `play.log` with the threads that used the most
//! processor time in it, each as a share of one processor, under its name
//! or the place it started at. A thread of the frame's chain near 100% is
//! the one that holds the frame rate; with none near it the frame waits
//! on something else (the card, a fence, a sleep).
//!
//! A thread of ours reads each thread's times (`GetThreadTimes`, the
//! kernel's 15.6 ms ticks: a few tenths of a percent over 5 s).

use std::collections::HashMap;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcessId, GetThreadTimes, OpenThread, THREAD_QUERY_INFORMATION,
};

use crate::stacks::{name_of, start_of};

const EVERY: Duration = Duration::from_secs(5);
/// The threads named in a line.
const SHOWN: usize = 14;

/// Starts the thread that writes the lines, if `WOOL_THREAD_CPU` is on;
/// `place` names a thread's start address where it has no name.
pub fn thread_cpu_with(place: fn(usize) -> String) {
    if !on(std::env::var("WOOL_THREAD_CPU").ok().as_deref()) {
        return;
    }
    tracing::info!("thread cpu: a line every 5 s with the threads that used the most processor time (WOOL_THREAD_CPU)");
    let spawned = std::thread::Builder::new()
        .name("wool-thread-cpu".into())
        .spawn(move || watch(place));
    if let Err(error) = spawned {
        tracing::warn!(%error, "thread cpu: no thread for it");
    }
}

fn on(value: Option<&str>) -> bool {
    let Some(value) = value.map(str::trim).filter(|v| !v.is_empty()) else { return false };
    !matches!(value.to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no")
}

/// A thread seen before: its label and its processor time then (100 ns).
struct Seen {
    label: String,
    used: u64,
}

fn watch(place: fn(usize) -> String) {
    let processors = std::thread::available_parallelism().map_or(0, |n| n.get());
    let mut seen = HashMap::new();
    let _ = take(&mut seen, place);
    let mut from = Instant::now();
    loop {
        std::thread::sleep(EVERY);
        let used = take(&mut seen, place);
        let now = Instant::now();
        let real = now.duration_since(from).as_secs_f64();
        from = now;
        tracing::info!("{}", summary(real, processors, used));
    }
}

/// Every thread of the process now, with the processor time it used since
/// the last take (all of it for one not seen before): (label, id, 100 ns).
fn take(seen: &mut HashMap<u32, Seen>, place: fn(usize) -> String) -> Vec<(String, u32, u64)> {
    let mut used = Vec::new();
    let mut alive = Vec::new();
    // SAFETY: a snapshot handle closed below; the entries are plain data,
    // each thread handle is closed after its reads.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return used;
        }
        let process = GetCurrentProcessId();
        let mut entry: THREADENTRY32 = std::mem::zeroed();
        entry.dwSize = size_of::<THREADENTRY32>() as u32;
        let mut more = Thread32First(snapshot, &mut entry) != 0;
        while more {
            if entry.th32OwnerProcessID == process {
                let id = entry.th32ThreadID;
                let thread = OpenThread(THREAD_QUERY_INFORMATION, 0, id);
                if !thread.is_null() {
                    let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
                    let (mut created, mut exited, mut kernel, mut user) = (zero, zero, zero, zero);
                    if GetThreadTimes(thread, &mut created, &mut exited, &mut kernel, &mut user) != 0 {
                        let total = ticks(kernel) + ticks(user);
                        let s = seen.entry(id).or_insert_with(|| {
                            let name = name_of(thread);
                            let label = if name.is_empty() { place(start_of(thread)) } else { name };
                            Seen { label, used: 0 }
                        });
                        used.push((s.label.clone(), id, total.saturating_sub(s.used)));
                        s.used = total;
                        alive.push(id);
                    }
                    CloseHandle(thread);
                }
            }
            more = Thread32Next(snapshot, &mut entry) != 0;
        }
        CloseHandle(snapshot);
    }
    seen.retain(|id, _| alive.contains(id));
    used
}

fn ticks(time: FILETIME) -> u64 {
    (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime)
}

/// The line for `real` seconds: the processors used in all, then the
/// threads that used the most, each as a share of one processor.
fn summary(real: f64, processors: usize, mut used: Vec<(String, u32, u64)>) -> String {
    let share = |ticks: u64| ticks as f64 / 1e7 / real.max(1e-3) * 100.0;
    let all: u64 = used.iter().map(|u| u.2).sum();
    used.sort_by_key(|u| std::cmp::Reverse(u.2));
    let most: Vec<String> = used
        .iter()
        .take(SHOWN)
        .map(|(label, id, ticks)| format!("{label} ({id}) {:.0}%", share(*ticks)))
        .collect();
    format!(
        "thread cpu over {real:.2} s: {:.2} processors of {processors} in use by {} threads; the most, each as a share of one \
         processor: {}",
        share(all) / 100.0,
        used.len(),
        most.join(", ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_switch_and_the_line() {
        assert!(!on(None) && !on(Some(" ")) && !on(Some("0")) && !on(Some("Off")));
        assert!(on(Some("1")) && on(Some("yes please")));
        let second = 10_000_000;
        let line = summary(
            5.0,
            16,
            vec![("idle".into(), 3, 0), ("render".into(), 7, 5 * second), ("worker".into(), 9, second)],
        );
        assert_eq!(
            line,
            "thread cpu over 5.00 s: 1.20 processors of 16 in use by 3 threads; the most, each as a share of one \
             processor: render (7) 100%, worker (9) 20%, idle (3) 0%"
        );
    }
}
