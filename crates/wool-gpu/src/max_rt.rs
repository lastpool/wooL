//! Max Ray Tracing as the player sees it: the raw reflections (`crate::rrraw`) with NVIDIA's Ray
//! Reconstruction (`crate::rr`) to clean them, one option for both. Where it can run, how it
//! stands in this run, and the card that tells the player when it stopped.
//!
//! Once the title is patched for it, its own cleaning of the reflections is off until it ends. So
//! everything is looked at before that, and what could take Ray Reconstruction away in play is
//! held (`wool_hle::settings`, `crate::rr`, `crate::dlss::ask_upscaler`).

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use wool_core::card::{Lack, max_ray_tracing_lacks};
use wool_core::i18n;

use crate::overlay::{self, Shown};
use crate::rrraw::state;

/// What this PC lacks for it, from the card and the files beside the program. Looked at once: at
/// the start where the option may run ([`ask`]), else when the menu first shows it, and then from
/// what is known of the device's card. The system is asked for its cards only before the device
/// is made.
pub fn lacks() -> Option<Lack> {
    static LACKS: OnceLock<Option<Lack>> = OnceLock::new();
    *LACKS.get_or_init(|| {
        if crate::host::host().is_some() {
            return lacks_on_device(file_there());
        }
        let file = file_there();
        let Some(card) = crate::host::adapter_ahead() else { return Some(Lack::Card) };
        let name = String::from_utf16_lossy(&card.Description);
        let memory = crate::cardmem::imitated_bytes().unwrap_or(card.DedicatedVideoMemory as u64);
        max_ray_tracing_lacks(card.VendorId, name.trim_end_matches('\0'), memory, file)
    })
}

/// Whether NVIDIA's file is there; looked at once, at the start ([`ask`]).
fn file_there() -> bool {
    static THERE: OnceLock<bool> = OnceLock::new();
    *THERE.get_or_init(crate::dlss::rr_file_there)
}

/// How it stands in this run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// Not asked for at the start.
    Off,
    Running,
    /// It runs, and a program of the water has no raw version ([`state::water_stock`]).
    WaterStock,
    /// It runs, and a long run of pictures had nothing to clean them by: grainy for now.
    Uncleaned,
    /// Asked for, and the title runs with its own reflections: why.
    NotStarted(&'static str),
    /// NVIDIA refuses to clean the reflections: they are raw until it takes them again
    /// (`crate::rr::ask_again`).
    Stopped,
    /// The title went to an upscaler of its own (`wool_hle::rrtitle::route_picked`): they are raw
    /// until it is started again, and nothing asks for them before.
    LetGo,
}

pub fn standing() -> Standing {
    if state::title_patched() {
        match grain() {
            Some(Grain::LetGo) => Standing::LetGo,
            Some(Grain::Stopped) => Standing::Stopped,
            Some(Grain::Uncleaned) => Standing::Uncleaned,
            None if state::water_stock() => Standing::WaterStock,
            None => Standing::Running,
        }
    } else {
        match state::refused_at_start().or_else(|| *NOT_ASKED.lock().unwrap_or_else(|e| e.into_inner())) {
            Some(why) => Standing::NotStarted(why),
            None => Standing::Off,
        }
    }
}

/// Why the reflections of a patched title are shown as they come, if they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Grain {
    /// [`Standing::LetGo`].
    LetGo,
    /// [`Standing::Stopped`].
    Stopped,
    /// `crate::rr::uncleaned`: the title gave nothing to clean them by for some seconds.
    Uncleaned,
}

fn grain() -> Option<Grain> {
    grain_of(state::armed(), crate::rr::stopped(), crate::rr::uncleaned())
}

/// `armed`: the title left its upscaler to ours. What lasts for the run is said before what is
/// asked for again.
fn grain_of(armed: bool, stopped: bool, uncleaned: bool) -> Option<Grain> {
    if !armed {
        Some(Grain::LetGo)
    } else if stopped {
        Some(Grain::Stopped)
    } else {
        uncleaned.then_some(Grain::Uncleaned)
    }
}

/// Whether the title runs patched for it: what it needs stays as it is until the title ends.
pub fn running() -> bool {
    state::title_patched()
}

/// Why the option was passed over before the start.
static NOT_ASKED: Mutex<Option<&'static str>> = Mutex::new(None);

/// The option as the settings file has it, before anything of this run is made. It is passed over
/// where the PC lacks something for it, and where the upscaler chosen is not DLSS (`dlss`): the
/// start would refuse it for that later ([`check_start`]), and a preparation has no such later.
pub fn ask(on: bool, dlss: bool) {
    file_there();
    let why = if on { passed_over(lacks(), dlss) } else { None };
    if let Some(why) = why {
        *NOT_ASKED.lock().unwrap_or_else(|e| e.into_inner()) = Some(why);
        println!("max rt         not in this run: {why}; the game's own reflections");
    }
    state::ask_beer(on && why.is_none());
    // (Settled here, so that nothing asked later in the run counts.)
    let _ = state::requested();
}

/// Why the option asked for is passed over; what the PC lacks is said first.
fn passed_over(lack: Option<Lack>, dlss: bool) -> Option<&'static str> {
    lack.map(Lack::word).or((!dlss).then_some(NOT_DLSS))
}

/// What stands against it as the start goes on, on the device there is; before the title is
/// patched. The programs are made last: that takes the longest.
pub fn check_start() -> Result<(), &'static str> {
    if !crate::dlss::dlss_asked() {
        return Err(NOT_DLSS);
    }
    if !crate::dlss::rr_available() {
        return Err("no_ray_reconstruction_in_the_driver");
    }
    if !state::asked_by_variable()
        && let Some(lack) = lacks_on_device(true)
    {
        return Err(lack.word());
    }
    Ok(())
}

/// The upscaler chosen is not DLSS.
const NOT_DLSS: &str = "upscaler_not_dlss";

/// [`lacks`] for the card the device was made on, should it be another one; `file`: whether
/// NVIDIA's file is there.
fn lacks_on_device(file: bool) -> Option<Lack> {
    let card = crate::host::host().and_then(|h| h.nr_adapter());
    let Some(card) = card else { return Some(Lack::Card) };
    let name = String::from_utf16_lossy(&card.Description);
    max_ray_tracing_lacks(card.VendorId, name.trim_end_matches('\0'), crate::cardmem::dedicated_bytes(), file)
}

/// The menu's line for it, in the language shown.
pub fn status() -> String {
    status_of(standing())
}

fn status_of(standing: Standing) -> String {
    match standing {
        Standing::Off => String::new(),
        Standing::Running => i18n::text("look.max_rt.running").to_owned(),
        Standing::WaterStock => i18n::text("look.max_rt.running_water").to_owned(),
        Standing::Uncleaned => i18n::text("look.max_rt.uncleaned").to_owned(),
        Standing::Stopped => i18n::text("look.max_rt.stopped").to_owned(),
        Standing::LetGo => i18n::text("look.max_rt.let_go").to_owned(),
        Standing::NotStarted(why) => {
            let known = [Lack::Card, Lack::Memory, Lack::File].into_iter().find(|l| l.word() == why).map(Lack::key);
            match known.or((why == NOT_DLSS).then_some("look.max_rt.not_dlss")) {
                Some(key) => i18n::text(key).to_owned(),
                None => i18n::format("look.max_rt.not_started", &[&why]),
            }
        }
    }
}

/// It has to be refused this long before the player is told: one picture is none.
const LASTS: Duration = Duration::from_secs(1);
/// The card stays this long, or until the player takes it away.
const TOLD: Duration = Duration::from_secs(40);

/// The card that says the reflections are not cleaned: once for each time NVIDIA stops, and once
/// a run where the title gave nothing to clean them by (the menu's row says it each time).
struct Tell {
    grain: Option<Grain>,
    told_uncleaned: bool,
    since: Option<Instant>,
    said: bool,
    until: Option<Instant>,
    card: Option<Shown>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Nothing,
    Show(Grain),
    Hide,
}

impl Tell {
    const NEW: Tell = Tell { grain: None, told_uncleaned: false, since: None, said: false, until: None, card: None };

    fn step(&mut self, now: Instant, grain: Option<Grain>) -> Step {
        if self.grain != grain {
            self.grain = grain;
            self.since = None;
            self.said = grain == Some(Grain::Uncleaned) && self.told_uncleaned;
            if self.until.take().is_some() {
                self.since = grain.map(|_| now);
                return Step::Hide;
            }
        }
        let Some(grain) = grain else { return Step::Nothing };
        let since = *self.since.get_or_insert(now);
        if !self.said && now.duration_since(since) >= LASTS {
            self.said = true;
            self.told_uncleaned |= grain == Grain::Uncleaned;
            self.until = Some(now + TOLD);
            return Step::Show(grain);
        }
        if self.until.is_some_and(|until| now >= until) {
            self.until = None;
            return Step::Hide;
        }
        Step::Nothing
    }
}

static TELL: Mutex<Tell> = Mutex::new(Tell::NEW);
/// The card is on the picture ([`dismiss`] asks from the input's thread).
static TELLING: AtomicBool = AtomicBool::new(false);

/// One look by the advisor's worker, twice a second. Whether the place of the cards is taken.
pub(crate) fn tell(now: Instant) -> bool {
    if !state::title_patched() {
        return false;
    }
    let mut tell = TELL.lock().unwrap_or_else(|e| e.into_inner());
    match tell.step(now, grain()) {
        Step::Show(grain) => {
            let (title, line) = match grain {
                Grain::LetGo => {
                    tracing::warn!("Max Ray Tracing stopped for this run: the title went to an upscaler of its own, nothing cleans the reflections");
                    ("look.max_rt.stopped_title", "look.max_rt.let_go")
                }
                Grain::Stopped => {
                    tracing::warn!("Max Ray Tracing stopped: nothing cleans the reflections, they are raw until NVIDIA takes them again");
                    ("look.max_rt.stopped_title", "look.max_rt.stopped")
                }
                Grain::Uncleaned => {
                    tracing::warn!("Max Ray Tracing: a long run of pictures without what the reflections are cleaned by; they are raw for now");
                    ("look.max_rt.uncleaned_title", "look.max_rt.uncleaned")
                }
            };
            let hide = i18n::format("alert.hide", &[&overlay::advisor::DISMISS_KEY]);
            tell.card = Some(overlay::show_card(i18n::text(title), &format!("{} {hide}", i18n::text(line)), true));
        }
        Step::Hide => tell.card = None,
        Step::Nothing => {}
    }
    TELLING.store(tell.card.is_some(), Relaxed);
    tell.card.is_some()
}

/// The advisor's key was pressed: takes the card away. Whether there was one.
pub(crate) fn dismiss() -> bool {
    if !TELLING.swap(false, Relaxed) {
        return false;
    }
    let mut tell = TELL.lock().unwrap_or_else(|e| e.into_inner());
    tell.until = None;
    tell.card.take().is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_player_is_told_once_when_it_stops_and_again_when_it_stops_again() {
        let t = Instant::now();
        let at = |ms: u64| t + Duration::from_millis(ms);
        let mut tell = Tell::NEW;
        assert_eq!(tell.step(at(0), None), Step::Nothing);
        // A refusal of one look, then none: nothing is said.
        assert_eq!(tell.step(at(500), Some(Grain::Stopped)), Step::Nothing);
        assert_eq!(tell.step(at(1000), None), Step::Nothing);
        assert_eq!(tell.step(at(1500), Some(Grain::Stopped)), Step::Nothing);
        assert_eq!(tell.step(at(2000), Some(Grain::Stopped)), Step::Nothing);
        assert_eq!(tell.step(at(2500), Some(Grain::Stopped)), Step::Show(Grain::Stopped));
        assert_eq!(tell.step(at(3000), Some(Grain::Stopped)), Step::Nothing);
        // It goes by itself and does not come back while nothing has changed.
        let gone = Duration::from_millis(2500) + TOLD;
        assert_eq!(tell.step(t + gone, Some(Grain::Stopped)), Step::Hide);
        assert_eq!(tell.step(t + gone + TOLD, Some(Grain::Stopped)), Step::Nothing);
        // Cleaned again (another size), and stopped once more.
        assert_eq!(tell.step(t + gone + TOLD * 2, None), Step::Nothing);
        assert_eq!(tell.step(t + gone + TOLD * 3, Some(Grain::Stopped)), Step::Nothing);
        assert_eq!(tell.step(t + gone + TOLD * 3 + LASTS, Some(Grain::Stopped)), Step::Show(Grain::Stopped));
        // Back while the card shows: it goes at once.
        assert_eq!(tell.step(t + gone + TOLD * 3 + LASTS * 2, None), Step::Hide);
    }

    /// Nothing to clean by: told once a run, for as long as it lasts, and a refusal after it is
    /// told by its own card.
    #[test]
    fn a_long_run_without_guides_is_told_once() {
        let t = Instant::now();
        let at = |s: u64| t + Duration::from_secs(s);
        let mut tell = Tell::NEW;
        assert_eq!(tell.step(at(0), Some(Grain::Uncleaned)), Step::Nothing);
        assert_eq!(tell.step(at(1), Some(Grain::Uncleaned)), Step::Show(Grain::Uncleaned));
        assert_eq!(tell.step(at(5), None), Step::Hide);
        for s in 10..30 {
            assert_eq!(tell.step(at(s), Some(Grain::Uncleaned)), Step::Nothing);
        }
        assert_eq!(tell.step(at(30), Some(Grain::Stopped)), Step::Nothing);
        assert_eq!(tell.step(at(31), Some(Grain::Stopped)), Step::Show(Grain::Stopped));
        // Back to the other: the card of the refusal does not stay.
        assert_eq!(tell.step(at(32), Some(Grain::Uncleaned)), Step::Hide);
        assert_eq!(tell.step(at(40), Some(Grain::Uncleaned)), Step::Nothing);
    }

    /// Every standing has its words, and a reason the PC gives says what is missing.
    #[test]
    fn every_standing_has_its_words() {
        assert_eq!(status_of(Standing::Off), "");
        let mut seen = std::collections::HashSet::new();
        for standing in [
            Standing::Running,
            Standing::WaterStock,
            Standing::Uncleaned,
            Standing::Stopped,
            Standing::LetGo,
            Standing::NotStarted(NOT_DLSS),
            Standing::NotStarted(Lack::Card.word()),
            Standing::NotStarted(Lack::Memory.word()),
            Standing::NotStarted(Lack::File.word()),
            Standing::NotStarted("bytes_differ"),
        ] {
            let text = status_of(standing);
            assert!(!text.is_empty() && !text.contains("look.max_rt"), "{standing:?}: {text}");
            assert!(seen.insert(text), "{standing:?}");
        }
        assert!(status_of(Standing::NotStarted("bytes_differ")).contains("bytes_differ"));
        assert!(i18n::lookup("look.max_rt.stopped_title").is_some() && i18n::lookup("look.max_rt.uncleaned_title").is_some());
    }

    /// "Asked for again by itself" is said only where it is.
    #[test]
    fn a_title_that_went_to_its_own_upscaler_is_told_that_it_lasts() {
        assert_eq!(grain_of(true, false, false), None);
        assert_eq!(grain_of(true, false, true), Some(Grain::Uncleaned));
        for uncleaned in [false, true] {
            assert_eq!(grain_of(true, true, uncleaned), Some(Grain::Stopped));
            for stopped in [false, true] {
                assert_eq!(grain_of(false, stopped, uncleaned), Some(Grain::LetGo));
            }
        }
        // It has its own card, also after that of a refusal.
        let t = Instant::now();
        let mut tell = Tell::NEW;
        assert_eq!(tell.step(t, Some(Grain::Stopped)), Step::Nothing);
        assert_eq!(tell.step(t + LASTS, Some(Grain::Stopped)), Step::Show(Grain::Stopped));
        assert_eq!(tell.step(t + LASTS * 2, Some(Grain::LetGo)), Step::Hide);
        assert_eq!(tell.step(t + LASTS * 3, Some(Grain::LetGo)), Step::Show(Grain::LetGo));
    }

    /// Where the start would refuse it, neither the start nor a preparation asks for it.
    #[test]
    fn it_is_passed_over_with_another_upscaler_than_dlss() {
        assert_eq!(passed_over(None, true), None);
        assert_eq!(passed_over(None, false), Some(NOT_DLSS));
        for lack in [Lack::Card, Lack::Memory, Lack::File] {
            assert_eq!(passed_over(Some(lack), true), Some(lack.word()));
            assert_eq!(passed_over(Some(lack), false), Some(lack.word()));
        }
    }

    /// A run nobody asked it for has none of it, and nothing is held.
    #[test]
    fn a_run_without_it_is_untouched() {
        assert_eq!(standing(), Standing::Off);
        assert!(!running() && !tell(Instant::now()) && !dismiss());
        assert!(!state::needs_reconstruction());
    }
}
