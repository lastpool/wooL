//! The frame-rate cap: the rate an option's value comes to (`auto` is the
//! display's), and the watch that follows the display while `auto` is in
//! force. The pacing is `wool_gpu::frame`'s; what the title's own field is
//! given is `wool_game::settings::rate_field`'s.

use std::sync::Once;
use std::sync::atomic::Ordering;
use std::time::Duration;

use wool_game::settings::{AUTO_RATE, TITLE_RATE, Target, rate_field};
use wool_gpu::frame::FASTEST;

use super::{Opt, QUEUED, State, state};

/// How often the display's rate is asked for while `auto` is in force.
const EVERY: Duration = Duration::from_secs(1);

/// The cap `auto` comes to on a display of `hz` (60 where it is not known).
fn auto_of(hz: Option<u32>) -> u32 {
    hz.unwrap_or(60).clamp(20, FASTEST)
}

/// The cap `auto` comes to now.
pub(super) fn auto() -> u32 {
    auto_of(wool_gpu::display_rate())
}

/// The cap a value of the option comes to, frames a second.
pub(super) fn cap_of(value: f64) -> u32 {
    if value == AUTO_RATE { auto() } else { (value.max(0.0) as u32).min(FASTEST) }
}

/// `WOOL_FRAME_RATE`'s value, with the text to show for it: `auto`,
/// `title`, or frames a second, above [`FASTEST`] lowered to it.
pub(super) fn from_env(text: &str) -> Option<(String, f64)> {
    let text = text.trim();
    for (name, value) in [("auto", AUTO_RATE), ("title", TITLE_RATE)] {
        if text.eq_ignore_ascii_case(name) {
            return Some((name.to_owned(), value));
        }
    }
    let fps = text.parse::<u64>().ok().filter(|&fps| fps > 0)?;
    if fps > u64::from(FASTEST) {
        tracing::warn!("frame rate: WOOL_FRAME_RATE={fps} lowered to {FASTEST}, the highest cap");
        return Some((FASTEST.to_string(), f64::from(FASTEST)));
    }
    Some((fps.to_string(), fps as f64))
}

/// The cap in words, for the log: `120`, or `auto (120 on this display)`.
pub(super) fn said(value: f64) -> String {
    let cap = cap_of(value);
    if value == AUTO_RATE { format!("auto ({cap} on this display)") } else { cap.to_string() }
}

fn option(opts: &[Opt]) -> Option<&Opt> {
    opts.iter().find(|o| matches!(o.def.target, Target::FrameRate { .. }))
}

/// The cap in force as the options stand: the player's, the layer's default,
/// or the title's own where that is chosen.
pub(super) fn in_force(opts: &[Opt]) -> Option<u32> {
    let o = option(opts)?;
    o.written().or(o.title).map(cap_of)
}

/// Gives the pacer the cap in force, and watches the display from the first
/// time `auto` is.
pub(super) fn pace(opts: &[Opt]) {
    let Some(cap) = in_force(opts) else { return };
    wool_gpu::frame::cap_rate(cap);
    if option(opts).and_then(Opt::written) == Some(AUTO_RATE) {
        static WATCH: Once = Once::new();
        WATCH.call_once(|| {
            if let Err(error) = std::thread::Builder::new().name("wool-display-rate".into()).spawn(watch) {
                tracing::warn!(%error, "frame rate: the display is not watched; auto keeps the rate it has");
            }
        });
    }
}

/// Follows the display: the window moved to another, or its mode changed.
fn watch() {
    loop {
        std::thread::sleep(EVERY);
        // Asked with the state not held: the title's threads take it.
        let cap = auto();
        if cap != wool_gpu::frame::cap()
            && let Some(s) = state().as_mut()
        {
            follow(s, cap);
        }
    }
}

/// `auto` in force and the display's rate now `cap`: the pacer takes it at
/// once where the title's field stays as it is; else the title is given its
/// new value as a change of the option is, and the pacer takes the cap with
/// it. Without that way (the hook) the cap stays until the next start.
fn follow(s: &mut State, cap: u32) {
    let was = wool_gpu::frame::cap();
    let live = s.live;
    let Some(o) = s.opts.iter_mut().find(|o| matches!(o.def.target, Target::FrameRate { .. })) else { return };
    if o.written() != Some(AUTO_RATE) || was == 0 || was == cap {
        return;
    }
    if rate_field(was) == rate_field(cap) {
        wool_gpu::frame::cap_rate(cap);
    } else if live && o.queued.is_none() {
        o.queued = Some(o.running);
        QUEUED.store(true, Ordering::Release);
    } else {
        return;
    }
    tracing::info!(was, now = cap, "frame rate: auto follows the display");
}

#[cfg(test)]
mod tests {
    use wool_game::settings::{BLOCK_SIZE, SETTINGS, Setting};

    use super::super::{file::File, get, options, put};
    use super::*;

    #[test]
    fn auto_is_the_displays_rate_up_to_the_highest_cap() {
        for (hz, cap) in [(Some(60), 60), (Some(75), 75), (Some(120), 120), (Some(144), 120), (Some(240), 120), (None, 60)] {
            assert_eq!(auto_of(hz), cap, "{hz:?}");
        }
    }

    /// The advisor's highest cap is the highest the menu offers.
    #[test]
    fn the_advisor_knows_the_highest_cap_the_menu_offers() {
        let def = SETTINGS.iter().find(|s| s.key == "frame_rate").expect("setting exists");
        let highest = def.choices.iter().filter(|c| ![AUTO_RATE, TITLE_RATE].contains(&c.value)).map(|c| c.value).fold(0.0, f64::max);
        assert_eq!(highest, f64::from(wool_gpu::overlay::advisor::HIGHEST_CAP));
    }

    /// Every choice as the title's field is given it: the cap itself up to
    /// 60, 1000 above, and never 0; the title's own values as they are.
    #[test]
    fn the_titles_field_holds_the_cap_up_to_60_and_1000_above() {
        let def = SETTINGS.iter().find(|s| s.key == "frame_rate").expect("setting exists");
        let texts: Vec<&str> = def.choices.iter().map(|c| c.text).collect();
        assert_eq!(texts, ["auto", "20", "30", "40", "60", "80", "90", "120", "title"]);
        let mut copy = vec![0u128; BLOCK_SIZE.div_ceil(16)];
        let block = copy.as_mut_ptr().cast::<u8>();
        let given = |v: f64| {
            // SAFETY: our copy, BLOCK_SIZE bytes, on this thread only.
            unsafe {
                put(block, def.target, v);
                get(block, def.target)
            }
        };
        for c in def.choices.iter().filter(|c| c.value != TITLE_RATE) {
            let field = given(c.value).unwrap();
            let cap = cap_of(c.value);
            assert!((20..=FASTEST).contains(&cap), "{}: {cap}", c.text);
            assert_eq!(field, if cap > 60 { 1000.0 } else { f64::from(cap) }, "{}", c.text);
        }
        assert_eq!(given(75.0), Some(1000.0));
        assert_eq!(given(30.0), Some(30.0));
        // Nothing to give: what is there stays.
        assert_eq!(given(0.0), Some(30.0));
    }

    /// The cap a run starts with for a settings file's text and the
    /// variable, the title's own being 30.
    fn started(text: &str, var: Option<&str>) -> Option<u32> {
        let env = |s: &Setting| from_env(var?).filter(|_| s.key == "frame_rate");
        let mut opts = options(&File::parse(text), std::path::Path::new("settings.ini"), env);
        for o in opts.iter_mut().filter(|o| o.def.key == "frame_rate") {
            o.title = Some(30.0);
        }
        in_force(&opts)
    }

    #[test]
    fn who_chose_nothing_gets_60_and_a_choice_always_wins() {
        // An empty file, an older one without the line, a new one.
        assert_eq!(started("", None), Some(60));
        assert_eq!(started("[picture]\nresolution = 1440p\nupscaler = dlss\n", None), Some(60));
        assert_eq!(started(&super::super::file::default_text(), None), Some(60));
        // The line as the layer writes it itself: nothing chosen.
        assert_eq!(started("[picture]\nframe_rate = default\n", None), Some(60));
        // Chosen: 30 stays 30, and the title's own is left to it.
        assert_eq!(started("[picture]\nframe_rate = 30\n", None), Some(30));
        assert_eq!(started("[picture]\nframe_rate = 40\n", None), Some(40));
        assert_eq!(started("[picture]\nframe_rate = title\n", None), Some(30));
        // The variable goes first.
        assert_eq!(started("[picture]\nframe_rate = 30\n", Some("90")), Some(90));
        assert_eq!(started("", Some("30")), Some(30));
        assert_eq!(started("", Some("title")), Some(30));
        // One it does not take counts as none.
        assert_eq!(started("", Some("0")), Some(60));
    }

    /// With the title's own chosen nothing is written; by default 60 is.
    #[test]
    fn the_titles_own_is_left_only_by_choice() {
        let of = |text: &str| {
            let opts = options(&File::parse(text), std::path::Path::new(""), |_| None);
            option(&opts).unwrap().written()
        };
        assert_eq!(of(""), Some(60.0));
        assert_eq!(of("frame_rate = title"), None);
        // Every other field of the title's is left by default.
        for o in options(&File::parse(""), std::path::Path::new(""), |_| None) {
            assert!(o.def.key == "frame_rate" || o.written().is_none(), "{}", o.def.key);
        }
    }

    #[test]
    fn the_variable_is_lowered_to_the_highest_cap_and_never_zero() {
        assert_eq!(from_env(" Auto "), Some(("auto".to_owned(), AUTO_RATE)));
        assert_eq!(from_env("Title"), Some(("title".to_owned(), TITLE_RATE)));
        assert_eq!(from_env("60"), Some(("60".to_owned(), 60.0)));
        assert_eq!(from_env("75"), Some(("75".to_owned(), 75.0)));
        assert_eq!(from_env("120"), Some(("120".to_owned(), 120.0)));
        assert_eq!(from_env("121"), Some(("120".to_owned(), 120.0)));
        assert_eq!(from_env("5000"), Some(("120".to_owned(), 120.0)));
        for bad in ["0", "", "-1", "fast", "59.9"] {
            assert_eq!(from_env(bad), None, "{bad:?}");
        }
    }
}
