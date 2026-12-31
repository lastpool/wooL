//! Starting the game again when it asks for it.
//!
//! The game's settings menu asks the player whether to start again now for
//! options that wait for the next start (`wool-hle` `settings/restart.rs`).
//! On a yes it sets the event this launcher gave it by name, then ends its own
//! way. The launcher shows itself meanwhile, makes the shaders the options
//! need and starts the game once, with the console it had. What goes wrong is
//! said on the page, and nothing is tried a second time.

use std::process::Child;
use std::time::{Duration, Instant};

use std::os::windows::io::AsRawHandle;

use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{CreateEventW, INFINITE, WaitForMultipleObjects, WaitForSingleObject};
use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowThreadProcessId, IsWindowVisible, SetForegroundWindow};
use windows::core::{BOOL, HSTRING};

/// The variable the game finds the event's name in.
pub const EVENT: &str = "WOOL_RESTART_EVENT";

/// A game asked to end has this long: its suspend routines get 1 s, its saves 3 s and its
/// pipelines 2 s.
const ENDS_WITHIN: Duration = Duration::from_secs(30);
/// How long the new game's window is waited for with the launcher in sight.
const SHOWS_WITHIN: Duration = Duration::from_secs(60);
const LOOK_EVERY: Duration = Duration::from_millis(100);

/// Where a restart is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Restart {
    #[default]
    No,
    /// Asked for: the game is ending.
    Ending,
    /// The game has ended; it starts when the shaders are made.
    Preparing,
    /// Started; no window of it yet.
    Starting,
    /// The game did not end in time. It is not started again if it does later.
    Late,
    /// The new game did not start, or ended before it showed a window.
    Failed,
}

impl Restart {
    /// The game asked for it.
    pub fn asked(&mut self) {
        *self = Restart::Ending;
    }

    pub fn late(&mut self) {
        if *self == Restart::Ending {
            *self = Restart::Late;
        }
    }

    /// The game ended. Whether it is to be started again.
    pub fn ended(&mut self) -> bool {
        *self = match *self {
            Restart::Ending => Restart::Preparing,
            Restart::Starting => Restart::Failed,
            _ => Restart::No,
        };
        self.again()
    }

    /// Whether the next start is the one asked for.
    pub fn again(&self) -> bool {
        *self == Restart::Preparing
    }

    /// A start was tried, by itself or by the player.
    pub fn started(&mut self, ok: bool) {
        *self = match (*self, ok) {
            (Restart::Preparing, true) => Restart::Starting,
            (Restart::Preparing, false) => Restart::Failed,
            (_, true) => Restart::No,
            (now, false) => now,
        };
    }

    /// The new game's window is there, or was waited for long enough.
    pub fn shown(&mut self) {
        if *self == Restart::Starting {
            *self = Restart::No;
        }
    }

    /// Its word for the page.
    pub fn word(&self) -> &'static str {
        match self {
            Restart::No => "none",
            Restart::Ending => "ending",
            Restart::Preparing => "preparing",
            Restart::Starting => "starting",
            Restart::Late => "late",
            Restart::Failed => "failed",
        }
    }
}

/// The event one run of the game asks with. It is gone when this is dropped, and with the
/// launcher, so a game that finds it knows somebody waits for it.
pub struct Ask {
    event: HANDLE,
    pub name: String,
}

// SAFETY: an event's handle may be used from any thread.
unsafe impl Send for Ask {}

impl Ask {
    pub fn new() -> Option<Ask> {
        static RUN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let run = RUN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let name = format!("Local\\wool-restart-{}-{run}", std::process::id());
        // SAFETY: the name lives through the call; the handle is closed on drop.
        let event = unsafe { CreateEventW(None, true, false, &HSTRING::from(&name)) }.ok()?;
        Some(Ask { event, name })
    }

    fn is_set(&self) -> bool {
        // SAFETY: our own handle.
        unsafe { WaitForSingleObject(self.event, 0) == WAIT_OBJECT_0 }
    }
}

impl Drop for Ask {
    fn drop(&mut self) {
        // SAFETY: our own handle, not used after.
        unsafe {
            let _ = CloseHandle(self.event);
        }
    }
}

/// What a run of the game tells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Told {
    /// Its window is there, by its handle (none: waited for long enough).
    Shown(Option<isize>),
    /// It asks to be started again and ends now.
    Asked,
    /// It asked and has not ended.
    Late,
    /// It ended, with its exit code.
    Exited(Option<i32>),
}

/// Follows a run to its end, telling `tell` in the order it happens; `window`: its window is
/// waited for too.
pub fn follow(child: Child, ask: Option<Ask>, window: bool, tell: impl FnMut(Told)) {
    follow_for(child, ask, window, ENDS_WITHIN, tell);
}

fn follow_for(mut child: Child, ask: Option<Ask>, window: bool, ends_within: Duration, mut tell: impl FnMut(Told)) {
    let game = HANDLE(child.as_raw_handle());
    // The game first: where both are there, it is asked below whether it had asked.
    let both = [Some(game), ask.as_ref().map(|a| a.event)];
    let waits: Vec<HANDLE> = both.into_iter().flatten().collect();
    let mut looking = window.then(Instant::now);
    let asked = loop {
        let most = if looking.is_some() { LOOK_EVERY.as_millis() as u32 } else { INFINITE };
        // SAFETY: the child's handle and the event's, both held through the call.
        let woke = unsafe { WaitForMultipleObjects(&waits, false, most) };
        if woke == WAIT_OBJECT_0 {
            break ask.as_ref().is_some_and(Ask::is_set);
        }
        if woke.0 == WAIT_OBJECT_0.0 + 1 {
            break true;
        }
        let Some(since) = looking else { break false };
        let seen = window_of(child.id());
        if seen.is_some() || since.elapsed() >= SHOWS_WITHIN {
            looking = None;
            tell(Told::Shown(seen));
        }
    };
    if asked {
        tell(Told::Asked);
        // SAFETY: the child's own handle.
        if unsafe { WaitForSingleObject(game, ends_within.as_millis() as u32) } != WAIT_OBJECT_0 {
            tell(Told::Late);
        }
    }
    let code = child.wait().ok().and_then(|s| s.code());
    // Before the end is told: the next run has an event of its own.
    drop(ask);
    tell(Told::Exited(code));
}

/// A visible window of process `id`.
fn window_of(id: u32) -> Option<isize> {
    struct Search {
        id: u32,
        found: Option<isize>,
    }
    extern "system" fn look(window: HWND, search: LPARAM) -> BOOL {
        // SAFETY: `search` is the caller's, alive through the call.
        let search = unsafe { &mut *(search.0 as *mut Search) };
        let mut owner = 0;
        // SAFETY: plain questions about a window the system named.
        let visible = unsafe {
            GetWindowThreadProcessId(window, Some(&raw mut owner));
            IsWindowVisible(window).as_bool()
        };
        if owner == search.id && visible {
            search.found = Some(window.0 as isize);
        }
        BOOL::from(search.found.is_none())
    }
    let mut search = Search { id, found: None };
    // SAFETY: `search` lives through the call. (Ended early, it says so as an error.)
    unsafe {
        let _ = EnumWindows(Some(look), LPARAM(&raw mut search as isize));
    }
    search.found
}

/// Brings the game's window to the front.
pub fn to_front(window: isize) {
    // SAFETY: a plain call; a window gone meanwhile makes it fail.
    unsafe {
        let _ = SetForegroundWindow(HWND(window as *mut _));
    }
}

#[cfg(test)]
mod tests {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};

    use windows::Win32::System::Threading::SetEvent;

    use super::*;

    /// `cmd` with `line`, without a window.
    fn cmd(line: &str) -> Child {
        Command::new("cmd").args(["/c", line]).creation_flags(0x0800_0000).stdin(Stdio::null()).stdout(Stdio::null()).spawn().unwrap()
    }

    fn told(child: Child, ask: Option<Ask>, within: Duration) -> Vec<Told> {
        let mut all = Vec::new();
        follow_for(child, ask, false, within, |t| all.push(t));
        all
    }

    fn set(ask: &Ask) {
        // SAFETY: the test's own event.
        unsafe { SetEvent(ask.event) }.unwrap();
    }

    #[test]
    fn a_run_that_does_not_ask_only_ends() {
        for ask in [Ask::new(), None] {
            assert_eq!(told(cmd("exit 3"), ask, ENDS_WITHIN), [Told::Exited(Some(3))]);
        }
    }

    /// Asked and ended, however close together; the end comes last, once.
    #[test]
    fn a_run_that_asks_is_heard_before_its_end() {
        let ask = Ask::new().unwrap();
        set(&ask);
        assert_eq!(told(cmd("exit 0"), Some(ask), ENDS_WITHIN), [Told::Asked, Told::Exited(Some(0))]);
        // Already gone when it is looked at.
        let ask = Ask::new().unwrap();
        let mut child = cmd("exit 0");
        child.wait().unwrap();
        set(&ask);
        assert_eq!(told(child, Some(ask), ENDS_WITHIN), [Told::Asked, Told::Exited(Some(0))]);
    }

    #[test]
    fn a_run_that_does_not_end_is_said_and_followed_on() {
        let ask = Ask::new().unwrap();
        set(&ask);
        let child = cmd("ping -n 3 127.0.0.1 >nul & exit 5");
        assert_eq!(told(child, Some(ask), Duration::from_millis(50)), [Told::Asked, Told::Late, Told::Exited(Some(5))]);
    }

    #[test]
    fn every_run_has_an_event_of_its_own() {
        let (a, b) = (Ask::new().unwrap(), Ask::new().unwrap());
        assert_ne!(a.name, b.name);
        set(&a);
        assert!(a.is_set() && !b.is_set());
    }

    #[test]
    fn one_yes_is_one_restart() {
        let mut r = Restart::No;
        r.asked();
        assert_eq!(r.word(), "ending");
        assert!(!r.again(), "not before it ended");
        assert!(r.ended() && r.again());
        r.started(true);
        assert_eq!((r, r.again()), (Restart::Starting, false));
        r.shown();
        assert_eq!(r, Restart::No);
        assert!(!r.ended(), "its next end is an end");
        assert_eq!(r, Restart::No);
    }

    /// The new game failing is said, and not tried again by itself; Play is a new start.
    #[test]
    fn a_new_start_that_fails_is_not_repeated() {
        let mut r = Restart::Preparing;
        r.started(false);
        assert_eq!((r, r.again()), (Restart::Failed, false));
        r.started(false);
        assert_eq!(r, Restart::Failed);
        r.started(true);
        assert_eq!(r, Restart::No);
        // It ended before it showed a window.
        let mut r = Restart::Starting;
        assert!(!r.ended());
        assert_eq!(r, Restart::Failed);
    }

    #[test]
    fn a_game_that_does_not_end_is_not_started_again_later() {
        let mut r = Restart::Ending;
        r.late();
        assert_eq!(r, Restart::Late);
        assert!(!r.ended());
        assert_eq!(r, Restart::No);
        // Late is only said of one that was asked to end.
        r.late();
        assert_eq!(r, Restart::No);
        // An ordinary start and end have nothing of it.
        r.started(true);
        r.shown();
        assert!(!r.ended());
        assert_eq!(r, Restart::No);
    }
}
