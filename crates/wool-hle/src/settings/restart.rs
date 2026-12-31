//! Starting the game again for the options that wait for the next start.
//!
//! When the menu is left with such an option changed, a page asks whether to
//! start the game again now (`super::leave`). Only the launcher can do that: it
//! makes the shaders the options need and starts the title anew. So the page is
//! there only while a launcher that listens is ([`possible`]): it gives the
//! title the name of an event of its own ([`EVENT`]), which is gone when the
//! launcher is. Started any other way the options only show that they wait.
//!
//! A no is remembered with the options it was said to and their values: the
//! same ones are not asked about again.

use std::collections::BTreeMap;

use super::{State, extra, menu};
use wool_game::settings::When;

/// The launcher's event that asks it to start the game again, by its name.
const EVENT: &str = "WOOL_RESTART_EVENT";

/// An option that waits for the next start.
pub(super) struct Waiting {
    key: &'static str,
    /// The value it has then.
    value: String,
    /// Its name in the language shown.
    pub(super) label: String,
}

/// Every option whose value differs from what this run has until the game
/// starts again: the rows with the dot.
pub(super) fn waiting(s: &State) -> Vec<Waiting> {
    let mut all = Vec::new();
    for o in s.opts.iter().filter(|o| o.def.shown() && o.waits_for_a_start(s.live)) {
        all.push(Waiting { key: o.def.key, value: o.text(o.wanted), label: menu::setting_label(o.def).to_owned() });
    }
    for (i, o) in extra::STARTS.iter().enumerate().filter(|(i, _)| extra::waits(s, *i).is_some()) {
        let label = wool_core::i18n::text(&format!("look.start.{}.label", o.key)).to_owned();
        all.push(Waiting { key: o.key, value: o.values[extra::current(s, i)].0.to_owned(), label });
    }
    if let Some(mb) = extra::heap_waits() {
        all.push(Waiting { key: "shader_heap", value: mb.to_string(), label: wool_core::i18n::text("look.heap.label").to_owned() });
    }
    all
}

/// Whether to ask now: something waits that no was not said to, and the page can keep its word.
/// What was put back since is forgotten, so that a later change of it asks again.
pub(super) fn to_ask(s: &mut State) -> bool {
    let now: BTreeMap<&'static str, String> = waiting(s).into_iter().map(|w| (w.key, w.value)).collect();
    s.menu.refused.retain(|key, value| now.get(key) == Some(value));
    now.iter().any(|(key, _)| !s.menu.refused.contains_key(key)) && possible()
}

/// No was said to all that waits.
pub(super) fn refused(s: &mut State) {
    s.menu.refused = waiting(s).into_iter().map(|w| (w.key, w.value)).collect();
}

/// Whether the launcher that started this run is there to start it again.
fn possible() -> bool {
    #[cfg(test)]
    if let Some(trial) = tests::trial() {
        return trial;
    }
    event(false)
}

/// The launcher is told and the title ends its own way, its saves settled. False, and nothing
/// done, where the launcher is gone.
pub(super) fn go() -> bool {
    #[cfg(test)]
    if let Some(trial) = tests::trial() {
        tests::gone(trial);
        return trial;
    }
    // The launcher shows itself over what is left of the title.
    // SAFETY: a plain call; it lets another process come to the front.
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(u32::MAX) };
    if !event(true) {
        return false;
    }
    crate::modules::lifecycle::end_title("start again from the settings menu", Box::new(|| {}));
    true
}

/// Whether the launcher's event is there; `set`: it is set too.
fn event(set: bool) -> bool {
    std::env::var(EVENT).is_ok_and(|name| !name.is_empty() && event_named(&name, set))
}

fn event_named(name: &str, set: bool) -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{EVENT_MODIFY_STATE, OpenEventW, SetEvent};
    let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
    // SAFETY: a terminated name; the handle is ours and closed here, so that the event is gone
    // with the launcher.
    unsafe {
        let event = OpenEventW(EVENT_MODIFY_STATE, 0, name.as_ptr());
        if event.is_null() {
            return false;
        }
        let done = !set || SetEvent(event) != 0;
        CloseHandle(event);
        done
    }
}

/// The variable is not for a game that the title starts itself: no launcher waits for that one.
pub(crate) fn not_for(command: &mut std::process::Command) {
    command.env_remove(EVENT);
}

impl super::Opt {
    /// Whether the value shown is not what this run has, and needs the next start.
    pub(super) fn waits_for_a_start(&self, live: bool) -> bool {
        self.env.is_none() && self.wanted != self.running && !self.comes_to_the_same() && matches!(self.when(live), When::Start(_))
    }

    /// Off or on is all there is to choose, beside the default that stands for one of them.
    pub(super) fn is_off_on(&self) -> bool {
        matches!(self.def.choices, [off, on] if off.text == "off" && on.text == "on")
    }

    /// Whether `pick` of such an option is on, its default for what that stands for; none while
    /// the title has not said what its own is.
    pub(super) fn stands(&self, pick: super::Pick) -> Option<bool> {
        match pick {
            Some(i) => Some(self.def.choices[i].value != 0.0),
            None => match super::layer_default(self.def.target) {
                Some(ours) => Some(ours == "on"),
                None => self.title.map(|v| v != 0.0),
            },
        }
    }

    /// Such an option turned over from what holds now, or on where that is not known. Back again
    /// it is what the file or this run had, the default too, so that nothing waits for it.
    pub(super) fn turned_over(&self) -> super::Pick {
        let to = self.stands(self.wanted) != Some(true);
        let before = [self.saved, self.running].into_iter().find(|&pick| self.stands(pick) == Some(to));
        before.unwrap_or(Some(usize::from(to)))
    }

    /// Off or on, by a choice or by the default: the next start changes nothing.
    fn comes_to_the_same(&self) -> bool {
        self.is_off_on() && self.stands(self.wanted).is_some_and(|on| self.stands(self.running) == Some(on))
    }
}

#[cfg(test)]
pub(super) mod tests {
    use std::cell::Cell;
    use std::time::Instant;

    use super::super::extra::{self, start};
    use super::super::leave::tests::Scratch;
    use super::super::leave::{self, Page};
    use super::super::menu::{BACK, CONFIRM, LEFT, RIGHT, TOGGLE};
    use super::*;

    thread_local! {
        /// For a test's thread: whether the launcher is there, and how many times the game was
        /// started again.
        static TRIAL: Cell<(Option<bool>, u32)> = const { Cell::new((None, 0)) };
    }

    pub(super) fn trial() -> Option<bool> {
        TRIAL.get().0
    }

    pub(super) fn gone(done: bool) {
        TRIAL.set((TRIAL.get().0, TRIAL.get().1 + u32::from(done)));
    }

    /// The launcher is there (or not) for the rest of this test.
    pub(in super::super) fn launcher(there: bool) {
        TRIAL.set((Some(there), 0));
    }

    fn asks(m: &Scratch) -> bool {
        matches!(m.s.menu.leaving, Some(Page::Restart { .. }))
    }

    fn on_yes(m: &Scratch) -> bool {
        matches!(m.s.menu.leaving, Some(Page::Restart { yes: true }))
    }

    fn with(name: &str) -> Scratch {
        launcher(true);
        Scratch::new(name)
    }

    /// Whatever way out: the page, with the cursor on no, and nothing but its own keys do anything.
    #[test]
    fn leaving_with_an_option_for_the_next_start_asks() {
        for way in [BACK, TOGGLE] {
            let mut m = with(&format!("restart-ways{way}"));
            m.change("resolution", Some(1));
            m.press(way);
            assert!(asks(&m) && m.s.menu.is_open() && !on_yes(&m), "{way:#x}");
            m.press(TOGGLE);
            assert!(asks(&m) && !on_yes(&m));
            assert_eq!(TRIAL.get().1, 0);
            assert_eq!(waiting(&m.s).iter().map(|w| w.key).collect::<Vec<_>>(), ["resolution"]);
        }
        // An option taken at once, or none changed: the menu closes.
        let mut m = with("restart-nothing");
        m.change("exposure", Some(1));
        m.press(BACK);
        assert!(!m.s.menu.is_open());
    }

    /// The start options and what waits beside them are named, in the page's words too.
    #[test]
    fn it_names_the_options_that_wait() {
        let mut m = with("restart-names");
        m.change("resolution", Some(1));
        let skip = start("skip_intro").unwrap();
        extra::set(&mut m.s, skip, 1);
        // (Taken at once.)
        let corner = start("panel_corner").unwrap();
        extra::set(&mut m.s, corner, 1);
        m.change("exposure", Some(1));
        let labels: Vec<String> = waiting(&m.s).into_iter().map(|w| w.label).collect();
        let resolution = menu::setting_label(m.s.opts[m.at("resolution")].def).to_owned();
        assert_eq!(labels, [resolution, wool_core::i18n::text("look.start.skip_intro.label").to_owned()]);
    }

    /// No, by either key: the choice stays with its dot, and the same is not asked again.
    #[test]
    fn no_keeps_the_choice_and_asks_once() {
        for no in [CONFIRM, BACK] {
            let mut m = with(&format!("restart-no{no}"));
            m.change("resolution", Some(1));
            m.press(BACK);
            m.press(no);
            assert!(!m.s.menu.is_open() && m.s.menu.leaving.is_none(), "{no:#x}");
            assert_eq!(TRIAL.get().1, 0);
            assert_eq!(m.filed("resolution"), m.s.opts[m.at("resolution")].def.choices[1].text);
            assert_eq!(waiting(&m.s).len(), 1, "its dot");
            // Opened again, with nothing of the kind changed.
            m.press(TOGGLE);
            m.change("exposure", Some(2));
            m.press(TOGGLE);
            assert!(!m.s.menu.is_open());
            // Another one: both are named.
            m.press(TOGGLE);
            let skip = start("skip_intro").unwrap();
            extra::set(&mut m.s, skip, 1);
            m.press(TOGGLE);
            assert!(asks(&m));
            assert_eq!(waiting(&m.s).len(), 2);
            m.press(BACK);
            // One of the two put back: nothing new.
            m.press(TOGGLE);
            extra::set(&mut m.s, skip, 0);
            m.press(BACK);
            assert!(!m.s.menu.is_open());
            // The same change once more is a change.
            m.press(TOGGLE);
            extra::set(&mut m.s, skip, 1);
            m.press(BACK);
            assert!(asks(&m));
        }
    }

    #[test]
    fn another_value_of_the_same_option_asks_again() {
        let mut m = with("restart-other-value");
        m.change("resolution", Some(1));
        m.press(BACK);
        m.press(BACK);
        m.press(TOGGLE);
        m.change("resolution", Some(2));
        m.press(BACK);
        assert!(asks(&m));
    }

    #[test]
    fn an_option_put_back_to_what_this_run_has_asks_nothing() {
        let mut m = with("restart-put-back");
        m.change("resolution", Some(1));
        let skip = start("skip_intro").unwrap();
        extra::set(&mut m.s, skip, 1);
        m.change("resolution", None);
        extra::set(&mut m.s, skip, 0);
        assert!(waiting(&m.s).is_empty());
        m.press(BACK);
        assert!(!m.s.menu.is_open());
    }

    /// A switch turned over waits, and back again it does not, whether this run has it by its
    /// default or by a choice; nor does its reset where the default comes to the same.
    #[test]
    fn a_switch_turned_over_and_back_waits_for_nothing() {
        for key in ["hdr", "aim_vignette"] {
            for start in [None, Some(0), Some(1)] {
                let mut m = with(&format!("restart-over-{key}-{start:?}"));
                let o = m.at(key);
                let opt = &mut m.s.opts[o];
                (opt.wanted, opt.saved, opt.running) = (start, start, start);
                let default = m.s.opts[o].stands(None);
                for times in 1..=4 {
                    let to = m.s.opts[o].turned_over();
                    m.change(key, to);
                    assert_eq!(waiting(&m.s).len(), times % 2, "{key} from {start:?}, {times} times");
                }
                assert_eq!(m.s.opts[o].wanted, start, "{key}");
                m.press(BACK);
                assert!(!m.s.menu.is_open(), "no question");
                m.change(key, None);
                assert_eq!(waiting(&m.s).is_empty(), m.s.opts[o].stands(start) == default, "{key} from {start:?}, reset");
            }
        }
    }

    /// Yes: the page says so first, then the launcher is told, once whatever is pressed after.
    #[test]
    fn yes_starts_again_once() {
        let mut m = with("restart-yes");
        m.change("resolution", Some(1));
        m.press(BACK);
        m.press(LEFT);
        assert!(on_yes(&m));
        m.press(RIGHT);
        assert!(!on_yes(&m));
        m.press(LEFT);
        m.press(LEFT);
        assert!(on_yes(&m), "it stays there");
        m.press(CONFIRM);
        assert!(matches!(m.s.menu.leaving, Some(Page::Restarting(_))) && m.s.menu.is_open());
        assert_eq!(TRIAL.get().1, 0, "the page is on the screen first");
        for _ in 0..3 {
            leave::poll(&mut m.s, CONFIRM, Instant::now() + leave::SHOWN);
        }
        assert_eq!(TRIAL.get().1, 1);
        // The title gets no input until it is gone.
        for key in [BACK, CONFIRM, TOGGLE] {
            m.press(key);
        }
        assert!(m.s.menu.is_open() && matches!(m.s.menu.leaving, Some(Page::Restarting(_))));
        assert_eq!(TRIAL.get().1, 1);
        // The options are in their files for the new start.
        assert_eq!(m.filed("resolution"), m.s.opts[m.at("resolution")].def.choices[1].text);
    }

    /// Changes of both kinds: the save page first, then this one, whichever way that was answered
    /// where something still waits.
    #[test]
    fn the_save_page_comes_first() {
        let mut m = with("restart-both");
        m.change("hair_quality", Some(3));
        m.change("resolution", Some(1));
        m.press(BACK);
        assert!(m.asks());
        m.press(CONFIRM);
        assert!(matches!(m.s.menu.leaving, Some(Page::Applying(_))));
        assert!(leave::settled(&mut m.s));
        assert!(asks(&m) && m.s.menu.is_open());
        m.press(BACK);
        assert!(!m.s.menu.is_open());
        // Not saved: the option of the next start is back too, so there is nothing to ask.
        let mut m = with("restart-both-no");
        m.change("hair_quality", Some(3));
        m.change("resolution", Some(1));
        m.press(BACK);
        m.press(BACK);
        assert!(!m.s.menu.is_open());
        assert!(waiting(&m.s).is_empty());
    }

    /// Without a launcher that can do it (a script, the program itself): no page, only the dot.
    #[test]
    fn without_the_launcher_nothing_is_asked() {
        launcher(false);
        let mut m = Scratch::new("restart-alone");
        m.change("resolution", Some(1));
        m.press(BACK);
        assert!(!m.s.menu.is_open());
        assert_eq!(waiting(&m.s).len(), 1);
        // It was not said no to: with a launcher it is asked.
        launcher(true);
        m.press(TOGGLE);
        m.press(BACK);
        assert!(asks(&m));
    }

    /// The launcher was closed while the page stood there: the game goes on and the menu says why.
    #[test]
    fn a_launcher_gone_meanwhile_leaves_the_game_running() {
        let mut m = with("restart-gone");
        m.change("resolution", Some(1));
        m.press(BACK);
        m.press(LEFT);
        m.press(CONFIRM);
        launcher(false);
        leave::poll(&mut m.s, 0, Instant::now() + leave::SHOWN);
        assert_eq!(TRIAL.get().1, 0);
        assert!(m.s.menu.is_open() && m.s.menu.leaving.is_none());
        assert_eq!(m.s.menu.note.as_deref(), Some(wool_core::i18n::text("look.restart.no_launcher")));
        m.press(BACK);
        assert!(!m.s.menu.is_open());
    }

    /// The event: there while the launcher holds it, set by a yes, gone with it.
    #[test]
    fn the_event_is_the_launchers() {
        use windows_sys::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0, WAIT_TIMEOUT};
        use windows_sys::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
        let name = format!("Local\\wool-restart-test-{}", std::process::id());
        assert!(!event_named(&name, true));
        let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
        // SAFETY: a terminated name; the handle is closed below.
        unsafe {
            let event = CreateEventW(std::ptr::null(), 1, 0, wide.as_ptr());
            assert!(!event.is_null());
            assert!(event_named(&name, false));
            assert_eq!(WaitForSingleObject(event, 0), WAIT_TIMEOUT, "a look does not set it");
            assert!(event_named(&name, true));
            assert_eq!(WaitForSingleObject(event, 0), WAIT_OBJECT_0);
            CloseHandle(event);
        }
        assert!(!event_named(&name, false));
    }
}
