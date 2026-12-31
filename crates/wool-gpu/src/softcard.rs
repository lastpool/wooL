//! One test at a time runs lists on Windows' software card. Two devices of
//! it running lists at once crash inside `d3d10warp.dll` (10.0.26100.10248),
//! with Windows calls alone as well. The game never uses that card.

use std::sync::{Mutex, MutexGuard};

/// Held from a test's `ExecuteCommandLists` until its last read.
pub(crate) fn turn() -> MutexGuard<'static, ()> {
    static TURN: Mutex<()> = Mutex::new(());
    TURN.lock().unwrap_or_else(|e| e.into_inner())
}
