//! `WOOL_TITLE_WATCHDOG=0`: the title's own watchdog, which ends the run when
//! its main loop has stood for 30 s, is told to quit. For a PC on which a long
//! stall is no hang; a real hang then stays one. (Two other values of the
//! variable are of `hooks`.)

use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Duration;

fn quits(value: Option<&str>) -> bool {
    value.is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "off"))
}

/// Tells it, if asked, and again every half second: the title may clear the
/// flag while it starts.
pub fn quiet(base: usize, hash: &blake3::Hash) {
    if !quits(std::env::var("WOOL_TITLE_WATCHDOG").ok().as_deref()) {
        return;
    }
    let Some(flag) = wool_loader::watchdog_quit_flag(base, hash) else {
        tracing::warn!("title watchdog: not where it is in 1.0.2.1; left alone (WOOL_TITLE_WATCHDOG)");
        return;
    };
    let made = std::thread::Builder::new().name("wool-watchdog-off".into()).spawn(move || {
        // SAFETY: a byte of the image's writable data, which stays mapped.
        let flag = unsafe { &*(flag as *const AtomicU8) };
        loop {
            flag.fetch_or(1, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(500));
        }
    });
    match made {
        Ok(_) => tracing::info!("title watchdog: told to quit; a hang no longer ends the run (WOOL_TITLE_WATCHDOG=0)"),
        Err(error) => tracing::warn!(%error, "title watchdog: no thread to tell it to quit"),
    }
}

#[test]
fn only_nought_and_off_tell_it_to_quit() {
    assert!(quits(Some("0")) && quits(Some(" Off ")));
    assert!([None, Some(""), Some("1"), Some("lock-retry"), Some("table-probe")].into_iter().all(|v| !quits(v)));
}
