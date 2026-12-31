//! `WOOL_TRAINER=1` (off by default): a page shared with a mod menu running inside the title
//! (the Z-ROX trainer). We publish the pads' buttons there, and while the menu says it is
//! open, the buttons that drive it (D-pad, A, B, LB, RB) are held back from the title, so they
//! move the menu and not the game. The menu writes a heartbeat; one that stops (the menu gone)
//! ends the hold within a second. Without the switch no page is mapped and nothing changes.
//!
//! The pads are taken as the poll has joined them, so a DualSense read as itself is in it as
//! an Xbox pad is, and before the settings menu, which does not hear the held ones either.
//!
//! Ported from Darner / Zettrox's `cgbj-controller-hold.patch` (Z-ROX), GPL-3.0.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use super::{A, B, DOWN, LEFT, LEFT_SHOULDER, RIGHT, RIGHT_SHOULDER, UP};

/// "ZROX" in the address, 64 KiB aligned; the menu looks for the page here.
const ADDRESS: usize = 0x5A52_4F58_0000;
const MAGIC: u32 = 0x5A52_4F58;
const MENU_BUTTONS: u32 = UP | DOWN | LEFT | RIGHT | A | B | LEFT_SHOULDER | RIGHT_SHOULDER;
/// A heartbeat older than this is a menu that is gone.
const GONE: Duration = Duration::from_secs(1);

#[repr(C)]
#[derive(Default)]
struct Page {
    magic: AtomicU32,
    version: AtomicU32,
    buttons: AtomicU32,
    menu_open: AtomicU32,
    heartbeat: AtomicU32,
}

/// The heartbeat seen last, and when it was new.
type Beat = (u32, Option<Instant>);

static PAGE: LazyLock<Option<&'static Page>> = LazyLock::new(|| {
    let on = ["WOOL_TRAINER", "DARNER_TRAINER"].iter().any(|var| said(std::env::var(var).ok().as_deref()));
    if on { map() } else { None }
});
static BEAT: Mutex<Beat> = Mutex::new((0, None));

/// Whether a value of `WOOL_TRAINER` turns it on. (cmd keeps the space in
/// `set WOOL_TRAINER=1 && wool ...`.)
fn said(value: Option<&str>) -> bool {
    value.is_some_and(|v| v.trim() == "1")
}

fn map() -> Option<&'static Page> {
    use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_READWRITE, VirtualAlloc};
    // SAFETY: a fresh committed page at a fixed address, or null if it is taken.
    let at = unsafe { VirtualAlloc(ADDRESS as *const _, 4096, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE) };
    if at as usize != ADDRESS {
        tracing::info!("trainer menu page not mapped (address taken)");
        return None;
    }
    // SAFETY: committed, zeroed, ours for the process' life; only atomics live there.
    let page = unsafe { &*(at as *const Page) };
    page.version.store(1, Ordering::Relaxed);
    page.magic.store(MAGIC, Ordering::Release);
    tracing::info!("trainer menu page mapped (WOOL_TRAINER=1)");
    Some(page)
}

/// Publishes the pads' `buttons`; returns those to hold back from the title.
pub(super) fn exchange(buttons: u32) -> u32 {
    let Some(page) = *PAGE else { return 0 };
    share(page, &mut BEAT.lock().unwrap_or_else(|e| e.into_inner()), buttons, Instant::now())
}

fn share(page: &Page, last: &mut Beat, buttons: u32, now: Instant) -> u32 {
    page.buttons.store(buttons, Ordering::Release);
    if page.menu_open.load(Ordering::Acquire) != 1 {
        return 0;
    }
    let beat = page.heartbeat.load(Ordering::Acquire);
    if last.0 != beat || last.1.is_none() {
        *last = (beat, Some(now));
    }
    if last.1.is_some_and(|t| now.duration_since(t) > GONE) { 0 } else { MENU_BUTTONS }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_switch_ignores_surrounding_whitespace() {
        for on in ["1", "1 ", " 1", "1\r\n"] {
            assert!(said(Some(on)), "{on:?} turns it on");
        }
        for off in ["0", "", " ", "10", "on"] {
            assert!(!said(Some(off)), "{off:?} leaves it off");
        }
        assert!(!said(None));
    }

    /// What the menu's page says holds its buttons back, and no others, while it beats.
    #[test]
    fn an_open_menu_that_beats_holds_its_buttons() {
        let (page, mut last, start) = (Page::default(), Beat::default(), Instant::now());
        let at = |ms| start + Duration::from_millis(ms);
        assert_eq!(share(&page, &mut last, A | super::super::X, at(0)), 0);
        assert_eq!(page.buttons.load(Ordering::Relaxed), A | super::super::X, "published open or not");
        page.menu_open.store(1, Ordering::Relaxed);
        assert_eq!(share(&page, &mut last, A, at(10)), MENU_BUTTONS);
        assert_eq!(MENU_BUTTONS & (super::super::X | super::super::Y | super::super::MENU | super::super::VIEW), 0);
        // It beats on, and stops.
        page.heartbeat.store(1, Ordering::Relaxed);
        assert_eq!(share(&page, &mut last, A, at(900)), MENU_BUTTONS);
        assert_eq!(share(&page, &mut last, A, at(1_900)), MENU_BUTTONS);
        assert_eq!(share(&page, &mut last, A, at(1_901)), 0);
        page.heartbeat.store(2, Ordering::Relaxed);
        assert_eq!(share(&page, &mut last, A, at(2_000)), MENU_BUTTONS);
        page.menu_open.store(0, Ordering::Relaxed);
        assert_eq!(share(&page, &mut last, A, at(2_001)), 0);
    }

    /// The page is laid out as the menu reads it, and is there with the switch alone.
    #[test]
    fn the_page_is_where_the_menu_looks() {
        const CHILD: &str = "WOOL_TEST_TRAINER_CHILD";
        let Some(on) = std::env::var_os(CHILD) else {
            assert_eq!(exchange(A), 0);
            for on in ["0", "1"] {
                let status = std::process::Command::new(std::env::current_exe().unwrap())
                    .args(["--exact", std::thread::current().name().unwrap()])
                    .env(CHILD, on)
                    .env("WOOL_TRAINER", on)
                    .env_remove("DARNER_TRAINER")
                    .status()
                    .unwrap();
                assert!(status.success(), "WOOL_TRAINER={on}");
            }
            return;
        };
        assert_eq!(exchange(A | B), 0);
        if on != "1" {
            assert!(PAGE.is_none());
            return;
        }
        // SAFETY: the page just mapped, for the process' life.
        let words = unsafe { std::slice::from_raw_parts(ADDRESS as *const AtomicU32, 5) };
        let read = |i: usize| words[i].load(Ordering::Acquire);
        assert_eq!([read(0), read(1), read(2)], [MAGIC, 1, A | B]);
        words[3].store(1, Ordering::Release);
        words[4].store(7, Ordering::Release);
        assert_eq!(exchange(0), MENU_BUTTONS);
        assert_eq!(read(2), 0);
    }
}
