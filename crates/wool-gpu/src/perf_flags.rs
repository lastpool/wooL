//! Environment-variable feature flags for GPU CPU-overhead optimizations.
//! Every optimization defaults to ON; set `<FLAG>=0` or `<FLAG>=off` to
//! disable it for A/B testing without rebuilding.

use std::sync::OnceLock;

#[inline]
pub(crate) fn env_bool(cell: &OnceLock<bool>, var: &str, label: &str) -> bool {
    *cell.get_or_init(|| {
        let on = flag_on(std::env::var_os(var).as_deref());
        tracing::info!(on, "perf: {label} ({var})");
        on
    })
}

/// Whether a flag's value leaves its optimization on: unset, or anything but
/// `0` / `off`. The value is trimmed first: `set WOOL_OPT_COPY_BATCH=0 ` in a
/// `.cmd` keeps the space, and the switch must still turn the path off.
fn flag_on(value: Option<&std::ffi::OsStr>) -> bool {
    value
        .and_then(|v| v.to_str())
        .map(str::trim)
        .is_none_or(|v| v != "0" && !v.eq_ignore_ascii_case("off"))
}

#[inline]
pub(crate) fn fast_heap_tables() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(&ON, "WOOL_FAST_HEAP_TABLES", "fast heap table cache")
}

#[inline]
pub(crate) fn opt_copy_batch() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(&ON, "WOOL_OPT_COPY_BATCH", "copy-upload batching & coalescing")
}

#[inline]
pub(crate) fn opt_view_mirror() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(&ON, "WOOL_OPT_VIEW_MIRROR", "descriptor view mirror fast path")
}

#[inline]
pub(crate) fn opt_list_reuse() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(&ON, "WOOL_OPT_LIST_REUSE", "command-list reset/recycle fast path")
}

#[inline]
pub(crate) fn opt_release_held() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(
        &ON,
        "WOOL_OPT_RELEASE_HELD",
        "non-blocking release_held + bounded COM reaper",
    )
}

/// `WOOL_RECORD_PRIORITY`: 1 raises the title's recording threads to
/// `THREAD_PRIORITY_HIGHEST` (`crate::list`'s `recording_priority`), the default since 0.1.2
/// (an opt-in switch in #6004, `79a3a467`; in a crowd here +8% fps at 9k draws and more, the
/// slope per draw 1.32 to 1.07 us); 2 (`ab`) switches that at every frame-rate line of the log,
/// for an A/B measurement in one run; 0 (`0`, `off`, `false` or `no`) leaves them as the title
/// made them. Unset, empty or a value not read (which is warned of) is the default, 1. Read
/// once, at the first reset of a title list, which says the mode in the log and where it came
/// from.
pub(crate) fn opt_record_priority() -> u8 {
    *RECORD_PRIORITY.get_or_init(|| {
        let value = std::env::var("WOOL_RECORD_PRIORITY").ok();
        let (mode, switch) = record_priority_mode(value.as_deref());
        match (mode, switch) {
            (2, _) => tracing::info!(
                "recording threads: raised and as the title made them by turns, switched at every frame-rate line \
                 (WOOL_RECORD_PRIORITY=ab); an A/B line follows each"
            ),
            (_, Some(switch)) if switch.on => tracing::info!(
                "recording threads: raised to HIGHEST priority for the run: {}",
                switch.said(RECORD_PRIORITY_NAME)
            ),
            (_, Some(switch)) => tracing::info!(
                "recording threads: as the title made them: {}",
                switch.said(RECORD_PRIORITY_NAME)
            ),
            (_, None) => {}
        }
        mode
    })
}

const RECORD_PRIORITY_NAME: &str = "WOOL_RECORD_PRIORITY";

/// [`opt_record_priority`]'s mode, read once.
static RECORD_PRIORITY: OnceLock<u8> = OnceLock::new();

/// [`opt_record_priority`]'s mode if it has been read (at the first reset of a title list),
/// else 0, without reading it: a report line asks this and says nothing of the setting before
/// the title has recorded anything.
pub(crate) fn record_priority_if_read() -> u8 {
    RECORD_PRIORITY.get().copied().unwrap_or(0)
}

/// The mode a value of `WOOL_RECORD_PRIORITY` asks for, and for the on/off values the switch
/// it is (`crate::switches`): `ab` (case and surrounding spaces aside) 2 and no switch; else
/// 1 or 0 as `crate::switches::of` reads it with the default on (unset, empty or a value not
/// read: 1, from the default).
fn record_priority_mode(value: Option<&str>) -> (u8, Option<crate::switches::Switch>) {
    if value.is_some_and(|v| v.trim().eq_ignore_ascii_case("ab")) {
        return (2, None);
    }
    let switch = crate::switches::of(RECORD_PRIORITY_NAME, value, true);
    (u8::from(switch.on), Some(switch))
}

#[cfg(test)]
mod tests {
    use super::flag_on;
    use std::ffi::OsStr;

    #[test]
    fn unset_or_other_values_leave_the_optimization_on() {
        assert!(flag_on(None));
        assert!(flag_on(Some(OsStr::new("1"))));
        assert!(flag_on(Some(OsStr::new("on"))));
        assert!(flag_on(Some(OsStr::new(""))));
    }

    #[test]
    fn zero_or_off_turn_it_off_even_with_spaces() {
        for v in ["0", "off", "OFF", "Off", "0 ", " 0", "off ", "\t0\r\n"] {
            assert!(
                !flag_on(Some(OsStr::new(v))),
                "{v:?} should turn the flag off"
            );
        }
    }

    #[test]
    fn record_priority_is_on_by_default() {
        use super::record_priority_mode;
        use crate::switches::Switch;
        let default = Some(Switch { on: true, set: false });
        for (v, mode, switch) in [
            (None, 1, default),
            (Some(""), 1, default),
            (Some("maybe"), 1, default),
            (Some("0"), 0, Some(Switch { on: false, set: true })),
            (Some(" off "), 0, Some(Switch { on: false, set: true })),
            (Some("no"), 0, Some(Switch { on: false, set: true })),
            (Some("1"), 1, Some(Switch { on: true, set: true })),
            (Some(" on "), 1, Some(Switch { on: true, set: true })),
            (Some("yes"), 1, Some(Switch { on: true, set: true })),
            (Some("ab"), 2, None),
            (Some("AB\r\n"), 2, None),
        ] {
            assert_eq!(record_priority_mode(v), (mode, switch), "{v:?}");
        }
    }
}
