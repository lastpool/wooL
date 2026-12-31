//! Leaving the settings menu with changes that wait.
//!
//! An option the title takes at its frame reset (`When::Reset`) is changed in
//! the menu alone: its row shows the new value, and neither the file nor the
//! title has it. When the menu is about to close with such changes, by whatever
//! way, a page asks whether to save them ([`ask`]), in the look of the menu's
//! other questions.
//!
//! - **Yes**: the file is written once, a page says that the changes are being
//!   applied, and then all of them are given together, so that the title makes
//!   its renderer's resources again once and not at every press. The menu stays
//!   open until that is over ([`Applying`]), so the title stays paused and gets
//!   no input.
//! - **No**: every option changed since the menu opened is back at its value of
//!   then, those that took effect at once too ([`Visit`]). The keys of the
//!   controls stay as they are, and so does NVIDIA's shader heap, which Windows
//!   asks an administrator about.
//!
//! A change put back by hand waits no more, and nothing is asked.
//!
//! After that, or at once with no such change, a second page asks whether to
//! start the game again for the options that wait for the next start
//! (`super::restart`). Its cursor stands on no.

use std::collections::BTreeMap;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use super::extra::{self, STARTS, Store};
use super::menu::{self, BACK, CONFIRM, LEFT, RIGHT};
use super::{BY_UPSCALER, GIVEN, Pick, QUEUED, State, keys as mouse, ours, restart, save_choices};

/// The options as they were when the menu opened.
pub(super) struct Visit {
    opts: Vec<Pick>,
    /// The menu's own file: the text size, the console and the start options.
    menu: BTreeMap<String, String>,
    /// (None in tests: `controls.ini` is the process's.)
    controls: Option<Controls>,
}

/// The options kept in `controls.ini`, but for its keys.
struct Controls {
    on: bool,
    /// By their index in `STARTS`.
    starts: Vec<(usize, usize)>,
    sensitivity: f32,
    keyboard_driving: bool,
}

impl Visit {
    fn of(s: &State) -> Visit {
        Visit {
            opts: s.opts.iter().map(|o| o.wanted).collect(),
            menu: menu::values(s),
            controls: (!cfg!(test)).then(|| Controls {
                starts: (0..STARTS.len()).filter(|&i| STARTS[i].store == Store::Controls).map(|i| (i, extra::current(s, i))).collect(),
                on: mouse::on(),
                sensitivity: mouse::look_sensitivity(),
                keyboard_driving: mouse::keyboard_driving_wanted(),
            }),
        }
    }

    /// The window was switched by Alt+Enter while the menu was open: no change of the menu's.
    pub(super) fn keep(&mut self, key: &str, now: Option<String>) {
        match now {
            Some(value) => self.menu.insert(key.to_owned(), value),
            None => self.menu.remove(key),
        };
    }
}

/// The page over the menu's rows.
pub(super) enum Page {
    /// Save the changes? Yes or no.
    Ask,
    /// They are being applied.
    Applying(Applying),
    /// Start the game again now? The cursor is on yes, or on no.
    Restart { yes: bool },
    /// It ends to start again.
    Restarting(Restarting),
}

/// The game about to end: the page is on the screen first.
pub(super) struct Restarting {
    since: Instant,
    from: u64,
    asked: bool,
}

/// The menu opens: what no goes back to.
pub(super) fn opened(s: &mut State) {
    s.menu.visit = Some(Visit::of(s));
    s.menu.leaving = None;
}

/// The menu closed. A change still waiting was not said yes to: it is dropped.
pub(super) fn closed(s: &mut State) {
    s.menu.visit = None;
    s.menu.leaving = None;
    for o in &mut s.opts {
        o.wanted = o.saved;
    }
}

/// Whether a change waits for the menu to be left.
pub(super) fn waiting(s: &State) -> bool {
    s.opts.iter().any(super::Opt::waits)
}

/// The question to be asked before the menu closes, in place of its rows; false where there is
/// none.
pub(super) fn ask(s: &mut State) -> bool {
    s.menu.leaving = if waiting(s) {
        Some(Page::Ask)
    } else if restart::to_ask(s) {
        Some(Page::Restart { yes: false })
    } else {
        return false;
    };
    true
}

/// The first question is settled: the second, or the menu closes. Whether there is one to paint.
pub(super) fn settled(s: &mut State) -> bool {
    s.menu.leaving = None;
    let more = ask(s);
    if !more {
        menu::close(s);
    }
    more
}

/// One poll of the input while a page is shown: `pressed`, the actions pressed since the last.
/// Whether the page has to be painted again. The menu may be closed after it.
pub(super) fn poll(s: &mut State, pressed: u32, now: Instant) -> bool {
    match &mut s.menu.leaving {
        None => false,
        Some(Page::Ask) if pressed & CONFIRM != 0 => {
            let changed = write(s);
            s.menu.leaving = Some(Page::Applying(Applying::new(changed, now, wool_gpu::frame::current())));
            true
        }
        Some(Page::Ask) if pressed & BACK != 0 => {
            put_back(s);
            settled(s)
        }
        Some(Page::Ask) => false,
        Some(Page::Restart { yes }) if pressed & (LEFT | RIGHT) != 0 => {
            let to = pressed & LEFT != 0;
            std::mem::replace(yes, to) != to
        }
        Some(Page::Restart { yes: true }) if pressed & CONFIRM != 0 => {
            s.menu.leaving = Some(Page::Restarting(Restarting { since: now, from: wool_gpu::frame::current(), asked: false }));
            true
        }
        Some(Page::Restart { .. }) if pressed & (CONFIRM | BACK) != 0 => {
            println!("settings       menu: not started again now, the options wait for the next start");
            restart::refused(s);
            menu::close(s);
            false
        }
        Some(Page::Restart { .. }) => false,
        Some(Page::Restarting(r)) => {
            if r.asked || !on_the_screen(r.since, r.from, now, wool_gpu::frame::current()) {
                return false;
            }
            r.asked = true;
            println!("settings       menu: the game ends to start again");
            if restart::go() {
                return false;
            }
            println!("settings       menu: the launcher is gone, so the game goes on");
            s.menu.leaving = None;
            s.menu.note = Some(wool_core::i18n::text("look.restart.no_launcher").to_owned());
            true
        }
        Some(Page::Applying(a)) => {
            let step = a.step(now, wool_gpu::frame::current(), over(&s.opts));
            match step {
                Step::Wait => false,
                Step::Give => {
                    let changed = std::mem::take(&mut a.changed);
                    give(s, &changed);
                    false
                }
                Step::Slow => {
                    tracing::warn!("settings: the changes were not all taken after {} s", MOST.as_secs());
                    true
                }
                Step::Done => {
                    println!("settings       menu: the changes were applied in {:.1} s", now.duration_since(a.since).as_secs_f32());
                    settled(s)
                }
                Step::GiveUp => settled(s),
            }
        }
    }
}

/// The waiting changes into the file, in one write; which options they are.
fn write(s: &mut State) -> Vec<usize> {
    let mut changed = Vec::new();
    for (i, o) in s.opts.iter_mut().enumerate().filter(|(_, o)| o.waits()) {
        println!("settings       menu: {} {} -> {} saved", o.def.key, o.text(o.saved), o.text(o.wanted));
        o.saved = o.wanted;
        changed.push(i);
    }
    let texts: Vec<_> = changed
        .iter()
        .map(|&i| {
            let o = &s.opts[i];
            (o.def, o.wanted.map_or("default", |c| o.def.choices[c].text))
        })
        .collect();
    match save_choices(&s.path, &mut s.file, &texts) {
        Ok(()) => println!("settings       menu: {} changes written to {}", changed.len(), s.path.display()),
        Err(e) => println!("settings       menu: {} changes not written to {} ({e})", changed.len(), s.path.display()),
    }
    changed
}

/// The options `changed` are given to the title and the layer. With one of the title's settings
/// among them all wait for the settings manager's next update, which takes them together
/// (`super::asking`); the layer's own alone are asked for here.
fn give(s: &mut State, changed: &[usize]) {
    let mut changed = changed.to_vec();
    if s.live && changed.iter().any(|&i| s.opts[i].def.target == wool_game::settings::Target::Upscaler) {
        // What goes by the upscaler goes with it, where it is not the title's own at either.
        changed.extend((0..s.opts.len()).filter(|i| !changed.contains(i)).filter(|&i| {
            let o = &s.opts[i];
            BY_UPSCALER.contains(&o.def.key) && (o.written().is_some() || o.title.is_some_and(|t| t < 0.0))
        }).collect::<Vec<_>>());
    }
    let title = changed.iter().any(|&i| s.opts[i].def.target.in_block());
    for i in changed {
        let o = &mut s.opts[i];
        if title {
            o.queued = Some(o.wanted);
        } else {
            o.running = o.wanted;
            ours(o.def.target, o.running.map(|c| o.def.choices[c].value));
        }
    }
    if title {
        QUEUED.store(true, Ordering::Release);
    }
}

/// Nothing given is still on its way: not to the title's settings manager, not in it, and no
/// frame reset is asked for or under way.
fn over(opts: &[super::Opt]) -> bool {
    opts.iter().all(|o| o.queued.is_none())
        && !QUEUED.load(Ordering::Acquire)
        && !GIVEN.load(Ordering::Acquire)
        && wool_gpu::dlss::reset_over()
}

/// No: every option changed since the menu opened back to its value of then, through the menu's
/// own way of changing it.
fn put_back(s: &mut State) {
    let Some(visit) = s.menu.visit.take() else { return };
    println!("settings       menu: the changes are not saved, the options go back");
    for (i, &was) in visit.opts.iter().enumerate() {
        menu::change(s, i, was);
    }
    // The start options through their own way, which takes effect at once where they do.
    for (i, o) in STARTS.iter().enumerate().filter(|(_, o)| o.store == Store::Menu) {
        let was = visit.menu.get(o.key);
        if menu::value(s, o.key).as_ref() != was {
            let to = was.and_then(|w| o.values.iter().position(|(v, _)| v == w)).unwrap_or_else(|| extra::default_index(i));
            extra::set(s, i, to);
        }
    }
    let now = menu::values(s);
    for key in now.keys().chain(visit.menu.keys()).cloned().collect::<std::collections::BTreeSet<_>>() {
        if now.get(&key) != visit.menu.get(&key) {
            menu::set_value(s, &key, visit.menu.get(&key).map(String::as_str));
        }
    }
    let Some(controls) = visit.controls else { return };
    for &(i, was) in &controls.starts {
        if extra::current(s, i) == was {
            continue;
        }
        if STARTS[i].key == "sensitivity" {
            // (Any number in the file, not only the row's.)
            if let Err(e) = mouse::set_sensitivity(controls.sensitivity) {
                println!("controls       menu: the sensitivity is not kept ({e})");
            }
        } else {
            extra::set(s, i, was);
        }
    }
    if mouse::keyboard_driving_wanted() != controls.keyboard_driving {
        menu::set_keyboard_driving(s, controls.keyboard_driving);
    }
    if mouse::active() && mouse::on() != controls.on {
        menu::set_mnk(s, controls.on);
    }
}

/// The page that says so is on the screen before anything is given: this many frames, or this
/// long where none are counted. (No picture is shown while the title makes its resources again.)
const SHOWN_FRAMES: u64 = 3;
pub(super) const SHOWN: Duration = Duration::from_millis(500);

/// Whether a page shown since `since`, at frame `from`, has been on the screen.
fn on_the_screen(since: Instant, from: u64, now: Instant, frame: u64) -> bool {
    frame.saturating_sub(from) >= SHOWN_FRAMES || now.duration_since(since) >= SHOWN
}

/// It is over when nothing was on its way for this many frames.
const CALM_FRAMES: u64 = 30;
/// The page stays at least this long, so that it can be read.
const LEAST: Duration = Duration::from_millis(1500);
/// After this long the page says that it takes longer, and for how long it says so.
const MOST: Duration = Duration::from_secs(15);
const SAID: Duration = Duration::from_secs(4);

/// The changes on their way.
pub(super) struct Applying {
    /// The options changed, until they are given.
    changed: Vec<usize>,
    since: Instant,
    from: u64,
    given: bool,
    /// The frame since which nothing was on its way.
    calm: Option<u64>,
    pub(super) slow: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Step {
    Wait,
    Give,
    Slow,
    Done,
    GiveUp,
}

impl Applying {
    fn new(changed: Vec<usize>, now: Instant, frame: u64) -> Applying {
        Applying { changed, since: now, from: frame, given: false, calm: None, slow: false }
    }

    /// One look, at `frame`: `over`, whether nothing is on its way.
    fn step(&mut self, now: Instant, frame: u64, over: bool) -> Step {
        let shown = now.duration_since(self.since);
        if !self.given {
            if !on_the_screen(self.since, self.from, now, frame) {
                return Step::Wait;
            }
            self.given = true;
            return Step::Give;
        }
        let calm = if over { *self.calm.get_or_insert(frame) } else { frame };
        if !over {
            self.calm = None;
        }
        if over && frame.saturating_sub(calm) >= CALM_FRAMES && shown >= LEAST {
            return Step::Done;
        }
        if shown >= MOST + SAID {
            return Step::GiveUp;
        }
        if shown >= MOST && !self.slow {
            self.slow = true;
            return Step::Slow;
        }
        Step::Wait
    }
}

#[cfg(test)]
pub(super) mod tests {
    use wool_game::settings::{BLOCK_SIZE, SETTINGS, Target, When};

    use super::super::menu::{RESET_ALL, RIGHT, TOGGLE};
    use super::super::{Opt, file, get, share, take_queued};
    use super::*;

    /// A menu over a settings file of its own in a scratch folder, with every option at its
    /// default, as while the title runs with its hooks and an upscaler of ours; open.
    pub(in super::super) struct Scratch {
        pub(in super::super) s: State,
        dir: std::path::PathBuf,
    }

    impl Scratch {
        pub(in super::super) fn new(name: &str) -> Scratch {
            static REQUEST: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
            wool_gpu::dlss::reset_hooked(REQUEST.as_ptr() as usize);
            wool_gpu::dlss::render_thread_hooked();
            let dir = std::env::temp_dir().join(format!("wool-leave-{name}-{}", std::process::id()));
            std::fs::create_dir_all(&dir).expect("a scratch folder");
            let file = file::File::parse(&file::default_text());
            super::super::save(&dir.join("settings.ini"), &file.text()).expect("the file");
            let opts = SETTINGS
                .iter()
                .map(|def| Opt { def, wanted: None, saved: None, running: None, queued: None, title: None, env: None })
                .collect();
            let s = State { path: dir.join("settings.ini"), file, opts, menu: Default::default(), manager: None, live: true, applied: true };
            let mut it = Scratch { s, dir };
            it.press(TOGGLE);
            assert!(it.s.menu.is_open());
            it
        }

        /// `what` pressed, then let go.
        pub(in super::super) fn press(&mut self, what: u32) {
            menu::poll(&mut self.s, what, true, &[]);
            menu::poll(&mut self.s, 0, false, &[]);
        }

        pub(in super::super) fn at(&self, key: &str) -> usize {
            self.s.opts.iter().position(|o| o.def.key == key).unwrap_or_else(|| panic!("no option {key}"))
        }

        pub(in super::super) fn change(&mut self, key: &str, to: Pick) {
            let o = self.at(key);
            menu::change(&mut self.s, o, to);
        }

        fn opt(&self, key: &str) -> &Opt {
            &self.s.opts[self.at(key)]
        }

        /// The value of `key` in the file on the disk.
        pub(in super::super) fn filed(&self, key: &str) -> String {
            let text = std::fs::read_to_string(&self.s.path).expect("the file");
            file::File::parse(&text).entries().find(|e| e.key == key).map(|e| e.value.to_owned()).expect("its line")
        }

        pub(in super::super) fn asks(&self) -> bool {
            matches!(self.s.menu.leaving, Some(Page::Ask))
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    #[test]
    fn a_reset_option_waits_and_the_others_do_not() {
        let mut m = Scratch::new("waits");
        for key in ["terrain_quality", "upscaler_mode"] {
            m.change(key, Some(1));
            let o = m.opt(key);
            assert_eq!(o.when(true), When::Reset, "{key}");
            assert_eq!((o.wanted, o.saved, o.running, o.queued), (Some(1), None, None, None), "{key}");
            assert_eq!(m.filed(key), "default", "{key}");
        }
        assert!(waiting(&m.s));
        // At once: the title's by its next update, the layer's own now; the next start's: the file.
        m.change("gamma", Some(1));
        assert_eq!((m.opt("gamma").saved, m.opt("gamma").queued), (Some(1), Some(Some(1))));
        m.change("resolution", Some(0));
        assert_eq!((m.opt("resolution").saved, m.opt("resolution").running), (Some(0), None));
        assert_eq!(m.filed("resolution"), "3840x2160");
        QUEUED.store(false, Ordering::Release);
    }

    /// The preset needs no frame reset: it is there and in the file at the press.
    #[test]
    fn the_dlss_preset_takes_effect_at_once() {
        let mut m = Scratch::new("preset");
        m.change("dlss_preset", Some(2));
        let o = m.opt("dlss_preset");
        assert_eq!((o.when(true), o.saved, o.running), (When::Now, Some(2), Some(2)));
        assert_eq!(m.filed("dlss_preset"), "M");
        m.press(BACK);
        assert!(!m.s.menu.is_open(), "nothing to ask");
    }

    #[test]
    fn every_way_out_asks_while_a_change_waits() {
        for way in [BACK, TOGGLE] {
            let mut m = Scratch::new(&format!("ways{way}"));
            m.change("hair_quality", Some(3));
            m.press(way);
            assert!(m.asks() && m.s.menu.is_open(), "{way:#x}");
            // Nothing but yes and no does anything there.
            for other in [way & !BACK, RIGHT, RESET_ALL, TOGGLE] {
                m.press(other);
                assert!(m.asks(), "{way:#x} then {other:#x}");
            }
            assert_eq!(m.filed("hair_quality"), "default");
        }
        // Out of the question whether to reset, by the menu's key.
        let mut m = Scratch::new("ways-reset");
        m.change("hair_quality", Some(3));
        m.press(RESET_ALL);
        assert!(m.s.menu.look.ask_reset);
        m.press(TOGGLE);
        assert!(m.asks() && !m.s.menu.look.ask_reset);
    }

    /// Lines of the menu's own file that nothing reads now outlive a change of another.
    #[test]
    fn the_menus_file_keeps_what_it_does_not_know() {
        let mut m = Scratch::new("kept");
        let path = m.s.path.with_file_name("menu_style.ini");
        std::fs::write(&path, "fg_backend = streamline\nmfg_unlocker = 1\nstretch = 1\n").expect("the file");
        m.s.menu = Default::default();
        extra::set(&mut m.s, extra::start("panel_corner").unwrap(), 1);
        let text = std::fs::read_to_string(&path).expect("the file");
        for line in ["fg_backend = streamline", "mfg_unlocker = 1", "stretch = 1", "panel_corner = top-right"] {
            assert!(text.contains(line), "{line} in {text}");
        }
    }

    #[test]
    fn a_change_put_back_by_hand_asks_nothing() {
        for way in [BACK, TOGGLE] {
            let mut m = Scratch::new(&format!("byhand{way}"));
            m.change("hair_quality", Some(3));
            m.change("hair_quality", None);
            assert!(!waiting(&m.s));
            m.press(way);
            assert!(!m.s.menu.is_open() && m.s.menu.leaving.is_none());
        }
    }

    /// Yes: one write of the file with all of them, then all given together: one block for the
    /// title's settings manager with every one of the title's, and the layer's own beside it.
    #[test]
    fn yes_saves_and_gives_all_of_them_together() {
        let mut m = Scratch::new("yes");
        for (key, to) in [("terrain_quality", 2), ("hair_quality", 3), ("upscaler_mode", 2)] {
            m.change(key, Some(to));
        }
        m.press(BACK);
        m.press(CONFIRM);
        assert!(matches!(m.s.menu.leaving, Some(Page::Applying(_))) && m.s.menu.is_open());
        assert_eq!((m.filed("terrain_quality").as_str(), m.filed("hair_quality").as_str()), ("high", "ultra"));
        assert!(!waiting(&m.s));
        // Not given before the page is on the screen.
        assert!(m.s.opts.iter().all(|o| o.queued.is_none()));
        poll(&mut m.s, 0, Instant::now() + SHOWN);
        assert_eq!(m.s.opts.iter().filter(|o| o.queued.is_some()).count(), 3);
        // The settings manager's next update.
        let mut copy = vec![0u128; BLOCK_SIZE.div_ceil(16)];
        let block = copy.as_mut_ptr().cast::<u8>();
        // SAFETY: our block, BLOCK_SIZE bytes.
        let (given, own) = unsafe { take_queued(&mut m.s.opts, block) };
        assert_eq!(given.len(), 2, "{given:?}");
        assert_eq!(own.len(), 1);
        assert_eq!(own[0].0, Target::UpscalerScale);
        // SAFETY: as above.
        let held = |key: &str| unsafe { get(block, m.opt(key).def.target) };
        assert_eq!((held("terrain_quality"), held("hair_quality")), (Some(2.0), Some(3.0)));
        assert!(m.s.opts.iter().all(|o| o.queued.is_none()), "given once");
        QUEUED.store(false, Ordering::Release);
    }

    /// No: all that was changed since the menu opened is back, what took effect at once too.
    #[test]
    fn no_puts_every_option_back() {
        let mut m = Scratch::new("no");
        m.change("exposure", Some(1));
        m.press(BACK);
        assert!(!m.s.menu.is_open(), "an earlier visit's change stays");
        m.press(TOGGLE);
        let before = std::fs::read_to_string(&m.s.path).expect("the file");
        let start = extra::start("no_tearing").expect("an option");
        let was = extra::current(&m.s, start);
        m.change("terrain_quality", Some(2));
        m.change("exposure", Some(3));
        m.change("resolution", Some(2));
        extra::set(&mut m.s, start, 1 - was);
        menu::set_value(&mut m.s, "text", Some("large"));
        m.press(BACK);
        m.press(BACK);
        assert!(!m.s.menu.is_open() && m.s.menu.leaving.is_none());
        assert_eq!(std::fs::read_to_string(&m.s.path).expect("the file"), before);
        for (key, value) in [("terrain_quality", None), ("exposure", Some(1)), ("resolution", None)] {
            assert_eq!((m.opt(key).wanted, m.opt(key).saved), (value, value), "{key}");
        }
        assert_eq!(m.opt("exposure").running, Some(1));
        assert_eq!(extra::current(&m.s, start), was);
        assert_eq!(menu::value(&m.s, "text"), None);
    }

    #[test]
    fn resets_to_default_and_an_import_wait_too() {
        let mut m = Scratch::new("reset");
        let o = m.at("terrain_quality");
        (m.s.opts[o].wanted, m.s.opts[o].saved) = (Some(2), Some(2));
        m.s.menu.look.ask_reset = true;
        m.s.menu.look.reset_everything = true;
        m.press(CONFIRM);
        assert_eq!((m.s.opts[o].wanted, m.s.opts[o].saved), (None, Some(2)));
        let mut m = Scratch::new("import");
        let lines = share::parse("[wool-settings]\nversion = 1\n[settings]\nterrain_quality = low\n").expect("a settings file");
        share::apply(&mut m.s, share::plan(&lines));
        assert_eq!((m.s.opts[o].wanted, m.s.opts[o].saved), (Some(0), None));
        m.press(TOGGLE);
        assert!(m.asks());
    }

    #[test]
    fn a_menu_closed_without_an_answer_drops_what_waits() {
        let mut m = Scratch::new("dropped");
        m.change("terrain_quality", Some(2));
        menu::close(&mut m.s);
        assert!(!waiting(&m.s));
        assert_eq!(m.opt("terrain_quality").wanted, None);
    }

    #[test]
    fn the_page_stays_until_nothing_is_on_its_way() {
        let t0 = Instant::now();
        let ms = |n: u64| t0 + Duration::from_millis(n);
        let mut a = Applying::new(vec![0], t0, 100);
        // On the screen first.
        assert_eq!(a.step(ms(10), 101, true), Step::Wait);
        assert_eq!(a.step(ms(50), 103, true), Step::Give);
        // Between giving and the reset nothing may be seen on its way for a frame.
        assert_eq!(a.step(ms(60), 104, true), Step::Wait);
        assert_eq!(a.step(ms(80), 105, false), Step::Wait);
        assert_eq!(a.step(ms(1200), 106, false), Step::Wait);
        assert_eq!(a.step(ms(1220), 107, true), Step::Wait);
        assert_eq!(a.step(ms(1700), 136, true), Step::Wait);
        assert_eq!(a.step(ms(1720), 137, true), Step::Done);
        // Nothing to do: long enough to be read.
        let mut a = Applying::new(vec![0], t0, 0);
        assert_eq!(a.step(ms(50), 3, true), Step::Give);
        assert_eq!(a.step(ms(60), 4, true), Step::Wait);
        assert_eq!(a.step(ms(900), 60, true), Step::Wait);
        assert_eq!(a.step(ms(1500), 90, true), Step::Done);
    }

    #[test]
    fn the_page_gives_the_game_back_when_it_takes_too_long() {
        let t0 = Instant::now();
        let mut a = Applying::new(vec![0], t0, 0);
        assert_eq!(a.step(t0 + SHOWN, 0, false), Step::Give);
        assert_eq!(a.step(t0 + MOST - Duration::from_millis(1), 400, false), Step::Wait);
        assert_eq!(a.step(t0 + MOST, 401, false), Step::Slow);
        assert!(a.slow);
        assert_eq!(a.step(t0 + MOST + Duration::from_millis(10), 402, false), Step::Wait);
        assert_eq!(a.step(t0 + MOST + SAID, 500, false), Step::GiveUp);
    }
}
