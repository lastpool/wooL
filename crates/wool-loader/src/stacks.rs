//! Where every thread is: `WOOL_STACKS=<seconds>[,<seconds>...]` prints
//! each thread's unwound stack as `module+rva` that many seconds after
//! [`dump_stacks_on_schedule`], to find what a title waits on.

use std::ffi::c_void;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Write as _;
use std::sync::Mutex;

use windows_sys::Wdk::System::Threading::{
    NtQueryInformationThread, ThreadBasicInformation, ThreadQuerySetWin32StartAddress,
};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE, LocalFree};
use windows_sys::Win32::System::Diagnostics::Debug::{
    CONTEXT, CONTEXT_FULL_AMD64, GetThreadContext, ReadProcessMemory,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, GetCurrentThreadId, GetThreadDescription, OpenThread, ResumeThread,
    SuspendThread, THREAD_GET_CONTEXT, THREAD_QUERY_INFORMATION, THREAD_SUSPEND_RESUME,
};

use crate::crash::{MAX_FRAMES, diagnostic_bytes};
use crate::crash_memory::Places;
use crate::unwind::Walker;

/// The most of a stack copied for a walk ([`frames_of`]).
const COPY_BYTES: usize = 512 << 10;

/// What walks threads: room for a copy of a stack, made before any suspend.
struct Walk {
    room: Vec<u8>,
    walker: Walker,
}

impl Walk {
    fn new() -> Self {
        Self { room: vec![0; COPY_BYTES], walker: Walker::new() }
    }
}

/// Reads `WOOL_STACKS` and, if set, starts a thread that prints every
/// thread's stack at each listed time (seconds from now).
pub fn dump_stacks_on_schedule() {
    let Ok(list) = std::env::var("WOOL_STACKS") else {
        return;
    };
    let mut times: Vec<f64> = list
        .split(',')
        .filter_map(|t| t.trim().parse().ok())
        .collect();
    times.sort_by(f64::total_cmp);
    let start = std::time::Instant::now();
    std::thread::spawn(move || {
        for t in times {
            let at = std::time::Duration::from_secs_f64(t.max(0.0));
            std::thread::sleep(at.saturating_sub(start.elapsed()));
            dump_stacks();
        }
    });
}

/// `THREAD_BASIC_INFORMATION` (ntddk).
#[repr(C)]
struct BasicInfo {
    exit_status: i32,
    teb: *const usize,
    client_id: [usize; 2],
    affinity: usize,
    priority: i32,
    base_priority: i32,
}

/// `GetThreadContext` wants a 16-byte aligned context.
#[repr(C, align(16))]
struct Aligned(CONTEXT);

/// A thread and where it stood.
struct Stood {
    id: u32,
    thread: HANDLE,
    frames: Vec<u64>,
    /// Its current and base scheduling priority (0-31).
    priority: (i32, i32),
}

impl Drop for Stood {
    fn drop(&mut self) {
        // SAFETY: [`every_thread`] opened it.
        unsafe { CloseHandle(self.thread) };
    }
}

static ONE: Mutex<()> = Mutex::new(());

/// Where every other thread stands. Each is suspended only while its
/// registers and its stack are copied ([`frames_of`]). One caller at a time:
/// two would suspend each other, and both stand for good.
fn every_thread() -> Vec<Stood> {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    // SAFETY: plain queries and a snapshot of this process's threads.
    let (me, process, snapshot) = unsafe {
        (
            GetCurrentThreadId(),
            GetCurrentProcessId(),
            CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0),
        )
    };
    if snapshot == INVALID_HANDLE_VALUE {
        return Vec::new();
    }
    let mut ids = Vec::new();
    // SAFETY: zeroed is a valid THREADENTRY32; its size is set before use.
    let mut entry: THREADENTRY32 = unsafe { std::mem::zeroed() };
    entry.dwSize = size_of::<THREADENTRY32>() as u32;
    // SAFETY: `snapshot` is open; `entry` is sized.
    let mut more = unsafe { Thread32First(snapshot, &mut entry) } != 0;
    while more {
        if entry.th32OwnerProcessID == process && entry.th32ThreadID != me {
            ids.push(entry.th32ThreadID);
        }
        // SAFETY: as above.
        more = unsafe { Thread32Next(snapshot, &mut entry) } != 0;
    }
    // SAFETY: we opened it.
    unsafe { CloseHandle(snapshot) };
    let mut walk = Walk::new();
    let mut taken = Vec::with_capacity(ids.len());
    for id in ids {
        // SAFETY: opens a thread of our own process.
        let thread = unsafe {
            OpenThread(
                THREAD_SUSPEND_RESUME | THREAD_GET_CONTEXT | THREAD_QUERY_INFORMATION,
                0,
                id,
            )
        };
        if thread.is_null() {
            continue;
        }
        let (frames, priority) = frames_of(thread, &mut walk);
        taken.push(Stood { id, thread, frames, priority });
    }
    taken
}

/// Prints every other thread's stack to stderr.
pub fn dump_stacks() {
    // Every thread's frames first, the text after: what a short stall waits
    // for is over by the time some two hundred stacks are named and written.
    let taken = every_thread();
    let mut places = Places::new();
    let mut stderr = std::io::stderr();
    let _ = writeln!(stderr, "wool: stacks of {} threads", taken.len());
    for Stood { id, thread, frames, priority: (priority, base) } in &taken {
        let _ = writeln!(
            stderr,
            "  thread {id} \"{}\" start {} priority {priority} (base {base})",
            name_of(*thread),
            places.of(start_of(*thread))
        );
        for (i, pc) in frames.iter().enumerate() {
            let _ = writeln!(stderr, "    #{i:<2} {}", places.of(*pc as usize));
        }
    }
}

/// Where every other thread stands, as text for the log: threads that stand
/// alike once, a stack to a line, innermost frame first. `again`: only those
/// that have moved since the last call, and how many have not. Places are
/// named without the lock of Windows' loader: a thread that stands or has
/// fallen may hold it.
pub fn stacks_together(again: bool) -> String {
    static BEFORE: Mutex<BTreeMap<u32, Vec<u64>>> = Mutex::new(BTreeMap::new());
    let taken = every_thread();
    let places = std::cell::RefCell::new(Places::new());
    let mut before = BEFORE.lock().unwrap_or_else(|e| e.into_inner());
    let now: BTreeMap<u32, Vec<u64>> = taken.iter().map(|t| (t.id, t.frames.clone())).collect();
    let old = std::mem::replace(&mut *before, now);
    drop(before);
    let moved = |t: &&Stood| !again || old.get(&t.id) != Some(&t.frames);
    let shown: Vec<(&[u64], String)> = taken
        .iter()
        .filter(moved)
        .map(|t| {
            let name = name_of(t.thread);
            // A thread with no name is told by where it began.
            let name = if name.is_empty() { format!("from {}", places.borrow_mut().of(start_of(t.thread))) } else { format!("\"{name}\"") };
            (&t.frames[..], format!("{} {name}", t.id))
        })
        .collect();
    let still = again.then_some(taken.len() - shown.len());
    together(&shown, still, &|pc| places.borrow_mut().of(pc as usize))
}

/// The text of [`stacks_together`].
fn together(threads: &[(&[u64], String)], still: Option<usize>, name: &dyn Fn(u64) -> String) -> String {
    let mut groups: Vec<(&[u64], Vec<&str>)> = Vec::new();
    for (frames, who) in threads {
        match groups.iter_mut().find(|(of, _)| of == frames) {
            Some((_, all)) => all.push(who),
            None => groups.push((frames, vec![who])),
        }
    }
    let mut text = match still {
        Some(still) => format!("{still} threads stand where they stood, {} have moved", threads.len()),
        None => format!("where {} threads stand, those alike together", threads.len()),
    };
    // The threads that stand alone are the ones to read: a pool waits alike.
    groups.sort_by_key(|(_, who)| who.len());
    for (frames, who) in groups {
        let line: Vec<String> = frames.iter().map(|&pc| name(pc)).collect();
        let _ = write!(text, "\n  {}\n    {}", who.join(", "), line.join(" < "));
    }
    text
}

/// The thread's frames and its current and base scheduling priority (0-31).
///
/// The stack is copied while the thread is suspended and walked after it runs
/// again: the walk takes far longer than the copy.
fn frames_of(thread: HANDLE, walk: &mut Walk) -> (Vec<u64>, (i32, i32)) {
    let mut frames = Vec::with_capacity(MAX_FRAMES);
    let mut info: BasicInfo = BasicInfo {
        exit_status: 0,
        teb: std::ptr::null(),
        client_id: [0; 2],
        affinity: 0,
        priority: 0,
        base_priority: 0,
    };
    // SAFETY: writes `info`, whose layout and size are the system's.
    let status = unsafe {
        NtQueryInformationThread(
            thread,
            ThreadBasicInformation,
            (&raw mut info).cast(),
            size_of::<BasicInfo>() as u32,
            std::ptr::null_mut(),
        )
    };
    if status != 0 || info.teb.is_null() {
        return (frames, (0, 0));
    }
    // The thread's NT_TIB: the stack base at +8, the limit at +0x10. Read
    // through the kernel: the thread may have ended, and its block with it.
    let word = |i: usize| diagnostic_bytes(info.teb.wrapping_add(i) as usize).map(usize::from_ne_bytes);
    let (Some(high), Some(low)) = (word(1), word(2)) else {
        return (frames, (info.priority, info.base_priority));
    };
    // SAFETY: zeroed is a valid CONTEXT.
    let mut context = Aligned(unsafe { std::mem::zeroed() });
    context.0.ContextFlags = CONTEXT_FULL_AMD64;
    let mut got = None;
    // SAFETY: suspends, reads and resumes a thread that is not this one;
    // nothing between suspend and resume allocates, prints or takes a lock.
    // The read goes through the kernel, which fails where memory is missing
    // instead of faulting.
    unsafe {
        if SuspendThread(thread) == u32::MAX {
            return (frames, (info.priority, info.base_priority));
        }
        if GetThreadContext(thread, &mut context.0) != 0 {
            let rsp = context.0.Rsp as usize;
            let want = if rsp >= low { high.saturating_sub(rsp).min(COPY_BYTES) } else { 0 };
            let mut read = 0;
            if want > 0 {
                let to = walk.room.as_mut_ptr().cast();
                ReadProcessMemory(GetCurrentProcess(), rsp as *const c_void, to, want, &mut read);
            }
            got = Some((rsp, read.min(want)));
        }
        ResumeThread(thread);
    }
    if let Some((rsp, len)) = got {
        let held = &walk.room[..len];
        let stack = |at: u64| {
            let from = (at as usize).checked_sub(rsp)?;
            Some(u64::from_le_bytes(held.get(from..from.checked_add(8)?)?.try_into().ok()?))
        };
        walk.walker.walk(&context.0, stack, |_, pc| frames.push(pc));
    }
    (frames, (info.priority, info.base_priority))
}

pub(crate) fn start_of(thread: HANDLE) -> usize {
    let mut start = 0usize;
    // SAFETY: writes one pointer-sized start address.
    unsafe {
        NtQueryInformationThread(
            thread,
            ThreadQuerySetWin32StartAddress,
            (&raw mut start).cast(),
            size_of::<usize>() as u32,
            std::ptr::null_mut(),
        )
    };
    start
}

pub(crate) fn name_of(thread: HANDLE) -> String {
    let mut name = std::ptr::null_mut();
    // SAFETY: the system allocates the string; we free it with LocalFree.
    unsafe {
        if GetThreadDescription(thread, &mut name) < 0 || name.is_null() {
            return String::new();
        }
        let len = (0..).take_while(|&i| *name.add(i) != 0).count();
        let text = String::from_utf16_lossy(std::slice::from_raw_parts(name, len));
        LocalFree(name.cast::<c_void>());
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

    #[test]
    fn threads_that_stand_alike_are_written_once_and_the_lone_ones_first() {
        let (pool, lone) = ([1, 2, 3], [7, 2, 3]);
        let threads = [(&pool[..], "10 \"a\"".to_owned()), (&pool[..], "11 \"b\"".into()), (&lone[..], "12 \"c\"".into())];
        let name = |pc| format!("m+{pc:#x}");
        assert_eq!(
            together(&threads, None, &name),
            "where 3 threads stand, those alike together\n  12 \"c\"\n    m+0x7 < m+0x2 < m+0x3\n  \
             10 \"a\", 11 \"b\"\n    m+0x1 < m+0x2 < m+0x3"
        );
        assert_eq!(
            together(&threads[2..], Some(2), &name),
            "2 threads stand where they stood, 1 have moved\n  12 \"c\"\n    m+0x7 < m+0x2 < m+0x3"
        );
    }

    /// Stands `deep` calls down until told to go.
    #[inline(never)]
    fn stand(deep: u32, at: &AtomicU32, go: &AtomicBool) -> u32 {
        let on_stack = std::hint::black_box([deep; 64]);
        if deep == 0 {
            // SAFETY: a plain query.
            at.store(unsafe { GetCurrentThreadId() }, Ordering::Release);
            while !go.load(Ordering::Acquire) {
                std::thread::park();
            }
            return on_stack[1];
        }
        stand(deep - 1, at, go) + on_stack[2]
    }

    #[test]
    fn a_standing_thread_is_walked_to_its_calls_and_runs_on() {
        let (at, go) = (AtomicU32::new(0), AtomicBool::new(false));
        std::thread::scope(|scope| {
            let thread = scope.spawn(|| stand(12, &at, &go));
            while at.load(Ordering::Acquire) == 0 {
                std::thread::yield_now();
            }
            let id = at.load(Ordering::Acquire);
            // It may still be on its way into the wait: walked until it is there.
            let deep = (0..500).any(|_| {
                let all = every_thread();
                let frames = &all.iter().find(|t| t.id == id).expect("the thread").frames;
                // The recursion's return addresses, all the same one.
                let same = frames.iter().map(|pc| frames.iter().filter(|o| *o == pc).count()).max();
                same >= Some(11) || {
                    std::thread::sleep(std::time::Duration::from_millis(1));
                    false
                }
            });
            go.store(true, Ordering::Release);
            thread.thread().unpark();
            assert_eq!(thread.join().unwrap(), (1..=12).sum::<u32>());
            assert!(deep, "the calls of the standing thread");
        });
    }

    /// Threads that load and let go of a module hold, alone, the lock of the
    /// system's function tables, which the walk asks for. Walked while
    /// suspended, such a thread and the walk stood for good.
    #[test]
    fn walking_a_thread_that_holds_the_lock_of_the_function_tables_does_not_stand() {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn LoadLibraryW(name: *const u16) -> *mut c_void;
            fn FreeLibrary(module: *mut c_void) -> i32;
        }
        let (id, done) = (AtomicU32::new(0), AtomicBool::new(false));
        std::thread::scope(|scope| {
            scope.spawn(|| {
                // One nothing here loads, so that it goes and comes each time.
                let name: Vec<u16> = "sfc.dll\0".encode_utf16().collect();
                // SAFETY: a plain query.
                id.store(unsafe { GetCurrentThreadId() }, Ordering::Release);
                while !done.load(Ordering::Relaxed) {
                    // SAFETY: a module of the system, given back at once.
                    unsafe {
                        let module = LoadLibraryW(name.as_ptr());
                        assert!(!module.is_null());
                        FreeLibrary(module);
                    }
                }
            });
            while id.load(Ordering::Acquire) == 0 {
                std::thread::yield_now();
            }
            // SAFETY: opens a thread of our own process.
            let thread = unsafe {
                OpenThread(
                    THREAD_SUSPEND_RESUME | THREAD_GET_CONTEXT | THREAD_QUERY_INFORMATION,
                    0,
                    id.load(Ordering::Acquire),
                )
            };
            assert!(!thread.is_null());
            let mut walk = Walk::new();
            let walked = (0..20_000).filter(|_| frames_of(thread, &mut walk).0.len() > 1).count();
            done.store(true, Ordering::Relaxed);
            // SAFETY: we opened it.
            unsafe { CloseHandle(thread) };
            assert!(walked > 10_000, "{walked}");
        });
    }

    #[test]
    fn a_second_that_walks_every_thread_waits_for_the_first() {
        let first = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let second = std::thread::spawn(|| every_thread().len());
        std::thread::sleep(std::time::Duration::from_millis(500));
        assert!(!second.is_finished());
        drop(first);
        assert!(second.join().unwrap() > 0);
    }

    #[test]
    fn only_what_moved_is_written_again() {
        let first = stacks_together(false);
        assert!(first.starts_with("where ") && first.contains(" < "), "{first}");
        assert!(stacks_together(true).contains(" threads stand where they stood, "));
    }
}
