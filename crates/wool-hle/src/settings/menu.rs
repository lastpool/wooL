//! The settings menu over the game: toggled with F1, driven by a pad's
//! d-pad or left stick, A and B and the shoulders, or by the keyboard's
//! arrows, Enter, Escape, Tab and the page keys (`crate::modules::gameinput`
//! gives the buttons held at each of its polls). While it is open, and
//! until everything is let go after it closes, the title is given no pad
//! or keyboard input. Drawn by `wool_gpu::overlay`.

use std::time::{Duration, Instant};

use wool_game::settings::{Target, When};
use wool_gpu::overlay;

use crate::console::Console;

use super::{Pick, QUEUED, State, keys as mouse, save, save_choices, share, state};

/// The menu's actions, as bits of what is held.
pub const UP: u32 = 1;
pub const DOWN: u32 = 2;
pub const LEFT: u32 = 4;
pub const RIGHT: u32 = 8;
pub const CONFIRM: u32 = 0x10;
pub const BACK: u32 = 0x20;
pub const PREV_PAGE: u32 = 0x40;
pub const NEXT_PAGE: u32 = 0x80;
pub const TOGGLE: u32 = 0x100;
/// Not the menu's: F3 switches the `first_person` option, menu open or not.
pub const FIRST_PERSON: u32 = 0x200;
/// The row picked back to its default (X on a pad, Space).
pub const RESET: u32 = 0x400;
/// Every option of the tab back to its default, asked first (Y on a pad, F).
pub const RESET_ALL: u32 = 0x800;

// Keep physical devices distinct while closing, then normalize them to one
// Back action here. The last source is a synthetic script press.
pub(crate) const PAD_BACK: u32 = 0x1000;
pub(crate) const BACK_PADS: usize = 5;
pub(crate) const SCRIPT_BACK: u32 = PAD_BACK << BACK_PADS;
const BACK_SOURCES: u32 = BACK | SCRIPT_BACK | (((1 << BACK_PADS) - 1) * PAD_BACK);

/// The pads whose back button is held, and which pad is in each place.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct BackPads {
    pub held: u32,
    pub ids: [u64; BACK_PADS],
}

/// Closed: what was held then goes no further than the menu, and the title gets
/// nothing at all until everything is let go, but no longer than to `until` (a
/// stick that does not rest would else keep it from the title).
#[derive(Clone, Copy)]
struct CloseHold {
    sources: u32,
    until: Instant,
}

const SWALLOW_MOST: Duration = Duration::from_secs(2);

/// The menu asked to open from elsewhere than a key or a pad (the title's
/// pause menu rows, `crate::pauseentry`), taken at the next poll of the
/// input: [`OPEN`], [`OPEN_TO_QUIT`] (asking whether to quit, and no more)
/// or [`OPEN_TO_ADDONS`] (the page of the add-ons owned, and no more).
static OPEN_ASKED: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
const OPEN: u8 = 1;
const OPEN_TO_QUIT: u8 = 2;
const OPEN_TO_ADDONS: u8 = 3;

/// Opens the menu at the next poll of the input, as its key does (from any thread).
pub fn ask_open() {
    OPEN_ASKED.store(OPEN, std::sync::atomic::Ordering::Release);
}

/// Opens the menu at the next poll of the input on its question whether to
/// quit the game: yes quits it, no closes the menu again (from any thread).
pub fn ask_quit() {
    OPEN_ASKED.store(OPEN_TO_QUIT, std::sync::atomic::Ordering::Release);
}

/// Opens the page of the add-ons owned (`super::addons`) at the next poll of
/// the input; back closes it again (from any thread).
pub fn ask_addons() {
    OPEN_ASKED.store(OPEN_TO_ADDONS, std::sync::atomic::Ordering::Release);
}

/// Whether the last press came from a pad (the new look shows its buttons).
pub fn from_pad(pad: bool) {
    if let Some(s) = state().as_mut() {
        s.menu.look.pad = pad;
    }
}

const DIRECTIONS: u32 = UP | DOWN | LEFT | RIGHT;
/// A direction held repeats after this, then this often.
const REPEAT_AFTER: Duration = Duration::from_millis(350);
const REPEAT_EVERY: Duration = Duration::from_millis(90);
/// How often the System section's figures are read again while it is in sight.
const SYSTEM_EVERY: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug)]
struct Rebind {
    control_idx: usize,
    /// Wait for the Enter/A press that started rebinding to be released first.
    wait_release: bool,
}

#[derive(Default)]
pub(super) struct Menu {
    open: bool,
    /// While waiting for the user to press a key to rebind.
    rebind: Option<Rebind>,
    /// Ignore navigation keys until all keys are released after a rebind finishes.
    rebind_swallow: bool,
    /// After the import's file dialog closed: the menu and the title get no
    /// input until every key has been up this long (the dialog's Enter / Esc
    /// may still be down, or its focus not yet back).
    dialog_release: Option<Instant>,
    /// What was held at the last poll.
    held: u32,
    /// The direction repeating and when it repeats next.
    repeat: Option<(u32, Instant)>,
    /// Closed a moment ago.
    swallow: Option<CloseHold>,
    /// The pads of the last poll.
    back_ids: [u64; BACK_PADS],
    /// A line for the next panel (a confirmation or refused change).
    pub(super) note: Option<String>,
    /// The menu's own file (text size, console and the start options), as key and value; `None` until read.
    values: Option<std::collections::BTreeMap<String, String>>,
    /// Those values as this run started with them, once one was changed.
    started: Option<std::collections::BTreeMap<String, String>>,
    /// Where the cursor is in the new look.
    pub(super) look: super::look::Place,
    /// The options as they were when the menu opened.
    pub(super) visit: Option<super::leave::Visit>,
    /// The page shown over the rows as the menu is left (`super::leave`).
    pub(super) leaving: Option<super::leave::Page>,
    /// The options that were waiting for the next start when the player said no to starting the
    /// game again, with their values (`super::restart`).
    pub(super) refused: std::collections::BTreeMap<&'static str, String>,
    /// When the System section's figures are next read again, while it is in sight.
    system_at: Option<Instant>,
}

impl Menu {
    #[cfg(test)]
    pub(super) fn is_open(&self) -> bool {
        self.open
    }
}

/// The menu's own file as it stands: read once, then as changed.
pub(super) fn values(s: &State) -> std::collections::BTreeMap<String, String> {
    s.menu.values.clone().unwrap_or_else(|| super::menu_values(&s.path))
}

/// A value of the menu's own file.
pub(super) fn value(s: &State, key: &str) -> Option<String> {
    match &s.menu.values {
        Some(v) => v.get(key).cloned(),
        None => super::menu_values(&s.path).remove(key),
    }
}

/// The value this run started with; none where nothing was changed since.
pub(super) fn started_value(s: &State, key: &str) -> Option<Option<String>> {
    s.menu.started.as_ref().map(|v| v.get(key).cloned())
}

/// A value of the menu's own file set (`None`: taken out) and the file written.
pub(super) fn set_value(s: &mut State, key: &str, to: Option<&str>) {
    let mut v = values(s);
    if s.menu.started.is_none() {
        s.menu.started = Some(v.clone());
    }
    match to {
        Some(to) => v.insert(key.to_owned(), to.to_owned()),
        None => v.remove(key),
    };
    let text: String = v.iter().map(|(k, x)| format!("{k} = {x}\n")).collect();
    s.menu.values = Some(v);
    if let Err(e) = save(&super::menu_path(&s.path), &text) {
        println!("settings       menu: menu file not written ({e})");
    }
}

/// The console chosen for the next start.
pub(super) fn console(s: &State) -> Console {
    value(s, "console").and_then(|v| Console::of_key(&v)).unwrap_or_else(crate::console::current)
}

/// Whether the command line fixed the console.
pub(super) fn console_fixed() -> bool {
    super::CONSOLE_FROM_COMMAND_LINE.load(std::sync::atomic::Ordering::Relaxed)
}

/// The console for the next start.
pub(super) fn set_console(s: &mut State, to: Console) {
    set_value(s, "console", Some(to.key()));
    println!("settings       menu: console at the next start -> {}", to.name());
}

/// Where `pick` stands in an option's picks: the default first.
pub(super) fn index(pick: Pick) -> usize {
    pick.map_or(0, |i| i + 1)
}

pub(super) fn pick(index: usize) -> Pick {
    index.checked_sub(1)
}

/// Whether the menu is shown (the map's mouse stays out of the way while it is).
pub fn is_open() -> bool {
    super::menu_open()
}

/// How long every key must be up after the import's file dialog closed.
const DIALOG_RELEASE: Duration = Duration::from_millis(300);

/// One poll while the menu waits for the keys to come up after the file
/// dialog: the deadline to keep waiting for, or `None` when it is over. A key
/// down (the dialog's Enter, Esc, a click) puts the deadline off again.
fn release_step(until: Instant, now: Instant, anything: bool) -> Option<Instant> {
    if anything {
        Some(now + DIALOG_RELEASE)
    } else if now >= until {
        None
    } else {
        Some(until)
    }
}

/// Legacy signature kept for callers/tests without raw key list.
#[allow(dead_code)]
pub fn input(held: u32, anything: bool) -> bool {
    input_with_keys(held, anything, &[])
}

/// The menu's share of a poll of the input: `held` actions, `anything` pressed,
/// and `raw_vks` (currently held keyboard virtual keys for live key rebinding).
/// Returns true if the title is to get no input from this poll.
pub fn input_with_keys(held: u32, anything: bool, raw_vks: &[u8]) -> bool {
    input_with_pad_ids(held, anything, raw_vks, [0; BACK_PADS]).0
}

/// [`input_with_keys`] with the pads whose back buttons `held` has
/// ([`BackPads`]): also which of the presses that closed the menu are still held
/// and to be kept from the title.
pub(crate) fn input_with_pad_ids(held: u32, anything: bool, raw_vks: &[u8], ids: [u64; BACK_PADS]) -> (bool, u32) {
    let mut guard = state();
    let Some(s) = guard.as_mut() else { return (false, 0) };
    let taken = poll_with_pad_ids(s, held, anything, raw_vks, ids);
    (taken, s.menu.swallow.as_ref().map_or(0, |hold| hold.sources))
}

fn poll_with_pad_ids(s: &mut State, held: u32, anything: bool, raw_vks: &[u8], ids: [u64; BACK_PADS]) -> bool {
    // Another pad in a place: its press is a new one.
    if let Some(hold) = &mut s.menu.swallow {
        for (slot, (&old, &new)) in s.menu.back_ids.iter().zip(&ids).enumerate() {
            if old != new {
                hold.sources &= !(PAD_BACK << slot);
            }
        }
    }
    s.menu.back_ids = ids;
    poll(s, held, anything, raw_vks)
}

/// [`input_with_keys`] on the menu's state.
pub(super) fn poll(s: &mut State, held: u32, anything: bool, raw_vks: &[u8]) -> bool {
    // The settings import's file dialog ran on a thread of its own: take its
    // result, and give the title and the menu nothing while it is open.
    if let Some(result) = share::take_picked() {
        let note = share::finish_pick(s, result);
        s.menu.note = Some(note);
        s.menu.held = held;
        s.menu.dialog_release = Some(Instant::now() + DIALOG_RELEASE);
        if s.menu.open {
            show(s);
        } else if super::leave::ask(s) {
            // The menu closed under the dialog: what the import left waiting is still asked about.
            s.menu.open = true;
            super::set_menu_open(true);
            show(s);
        }
        return true;
    }
    if share::picking() {
        s.menu.held = held;
        return true;
    }
    if let Some(until) = s.menu.dialog_release {
        s.menu.dialog_release = release_step(until, Instant::now(), anything);
        // Whatever was down at the end counts as released: nothing fires from it.
        s.menu.held = if s.menu.dialog_release.is_some() { held } else { 0 };
        return true;
    }
    // While listening for a keybind press, capture the next keyboard key.
    if s.menu.open
        && let Some(mut rb) = s.menu.rebind
    {
        if rb.wait_release {
            let _ = mouse::take_rebind_mouse_vk();
            if (held & CONFIRM) == 0 && raw_vks.is_empty() {
                rb.wait_release = false;
                s.menu.rebind = Some(rb);
            }
            s.menu.held = held;
            return true;
        }
        // Prefer a side/middle mouse button click or non-modifier keyboard key
        // if multiple keys are held at once, while still allowing standalone
        // Shift / Ctrl / Alt bindings.
        let is_modifier = |vk: u8| matches!(vk, 0x10..=0x12 | 0xA0..=0xA5);
        let key_vk = mouse::take_rebind_mouse_vk()
            .or_else(|| {
                raw_vks
                    .iter()
                    .copied()
                    .find(|&vk| vk != 0x70 && !is_modifier(vk))
            })
            .or_else(|| raw_vks.iter().copied().find(|&vk| vk != 0x70));
        if let Some(vk) = key_vk {
            s.menu.rebind = None;
            mouse::set_capturing_rebind(false);
            s.menu.rebind_swallow = true;
            s.menu.held = held;
            let meta = mouse::CONTROLS[rb.control_idx];
            let t = wool_core::i18n::text;
            if vk == 0x1B {
                s.menu.note = Some(t("look.bind.cancelled").to_owned());
            } else if vk == 0x2E {
                let cleared = mouse::clear_control(meta.key);
                let left = cleared.as_ref().map(|c| c.0.clone()).unwrap_or_default();
                saved_note(s, &format!("{} cleared", meta.key), cleared.map(|c| c.1));
                if s.menu.note.is_none() {
                    let label = bind_label(rb.control_idx);
                    s.menu.note = Some(match left.as_str() {
                        "none" | "" => wool_core::i18n::format("look.bind.cleared", &[&label]),
                        _ => wool_core::i18n::format("look.bind.bound", &[&label, &left]),
                    });
                }
            } else {
                match mouse::rebind_control(meta.key, vk) {
                    Ok((name, path)) => {
                        println!("controls       rebound {} -> {name} (written to {})", meta.key, path.display());
                        s.menu.note = Some(wool_core::i18n::format("look.bind.bound", &[&bind_label(rb.control_idx), &name]));
                    }
                    Err(e) => s.menu.note = Some(wool_core::i18n::format("look.controls.not_saved", &[&e])),
                }
            }
            show(s);
        }
        return true;
    }

    if s.menu.open && s.menu.rebind_swallow {
        if !anything {
            s.menu.rebind_swallow = false;
            s.menu.held = 0;
        } else {
            s.menu.held = held;
        }
        return true;
    }

    // (Escape and a pad's button one after the other, without a moment of
    // neither, are one press.)
    let mut pressed = held & !s.menu.held & !BACK_SOURCES;
    if held & BACK_SOURCES != 0 && s.menu.held & BACK_SOURCES == 0 {
        pressed |= BACK;
    }
    s.menu.held = held;
    // Asked to open: as the key's press, only when closed. A button still down
    // from choosing the row was down before, so it presses nothing in the menu.
    let asked = OPEN_ASKED.swap(0, std::sync::atomic::Ordering::AcqRel);
    // A page shown as the menu is left takes every press until it is over.
    if s.menu.open && s.menu.leaving.is_some() {
        if super::leave::poll(s, pressed, Instant::now()) {
            show(s);
        }
        return true;
    }
    let quitting = asked == OPEN_TO_QUIT && !s.menu.open;
    if asked != 0 && !s.menu.open {
        pressed |= TOGGLE;
    }
    if pressed & FIRST_PERSON != 0
        && let Some(o) = s.opts.iter().position(|o| o.def.target == Target::FirstPerson)
    {
        // Its choices are off, on.
        change(s, o, Some(usize::from(!crate::firstperson::on())));
        if s.menu.open {
            show(s);
        }
    }
    if pressed & TOGGLE != 0 {
        if s.menu.open {
            leave(s);
            if s.menu.open {
                show(s);
            }
        } else {
            super::leave::opened(s);
            s.menu.open = true;
            super::set_menu_open(true);
            s.menu.swallow = None;
            if quitting {
                s.menu.look.ask_quit = true;
            }
            s.menu.look.addons = (asked == OPEN_TO_ADDONS).then_some(0);
            show(s);
            super::addons::opened(s);
        }
        return true;
    }
    if !s.menu.open {
        if let Some(hold) = &mut s.menu.swallow {
            hold.sources &= held;
            if anything && Instant::now() < hold.until {
                return true;
            }
            if hold.sources == 0 {
                s.menu.swallow = None;
            }
        }
        return false;
    }
    let now = Instant::now();
    let mut act = pressed;
    match s.menu.repeat {
        _ if pressed & DIRECTIONS != 0 => {
            let d = pressed & DIRECTIONS;
            s.menu.repeat = Some((d & d.wrapping_neg(), now + REPEAT_AFTER));
        }
        Some((d, _)) if held & d == 0 => s.menu.repeat = None,
        Some((d, at)) if now >= at => {
            act |= d;
            s.menu.repeat = Some((d, now + REPEAT_EVERY));
        }
        _ => {}
    }
    if act != 0 {
        act_on(s, act);
        if s.menu.open {
            show(s);
        }
    }
    // The System section's figures (the card's memory and load) once a second while in sight.
    if s.menu.open && super::look::shows_system(s) {
        if s.menu.system_at.is_none_or(|at| now >= at) {
            if s.menu.system_at.is_some() && act == 0 {
                show(s);
            }
            s.menu.system_at = Some(now + SYSTEM_EVERY);
        }
    } else {
        s.menu.system_at = None;
    }
    true
}

/// The player leaves the menu: it closes, or asks first about the changes that wait for it.
pub(super) fn leave(s: &mut State) {
    if super::leave::ask(s) {
        s.menu.look.ask_reset = false;
        s.menu.look.reset_everything = false;
        s.menu.repeat = None;
        s.menu.note = None;
    } else {
        close(s);
    }
}

/// Closes the menu, whatever it shows.
pub(super) fn close(s: &mut State) {
    super::leave::closed(s);
    s.menu.open = false;
    s.menu.look.ask_quit = false;
    s.menu.look.addons = None;
    s.menu.look.pictures = None;
    s.menu.look.reset_everything = false;
    super::set_menu_open(false);
    s.menu.rebind = None;
    s.menu.rebind_swallow = false;
    s.menu.dialog_release = None;
    mouse::set_capturing_rebind(false);
    s.menu.repeat = None;
    s.menu.note = None;
    // The menu's key closes it whatever back button is held with it.
    let by = if s.menu.held & TOGGLE != 0 { TOGGLE } else { BACK_SOURCES };
    s.menu.swallow = Some(CloseHold {
        sources: s.menu.held & by,
        until: Instant::now() + SWALLOW_MOST,
    });
    overlay::hide();
}

fn act_on(s: &mut State, act: u32) {
    super::look::act_on(s, act);
}

/// The note after a change of the bindings file (`what` for the log): none
/// when it was written, else that the change holds but was not kept.
fn saved_note(s: &mut State, what: &str, saved: Result<std::path::PathBuf, String>) {
    match saved {
        Ok(path) => {
            println!("controls       menu: {what} (written to {})", path.display());
            s.menu.note = None;
        }
        Err(e) => s.menu.note = Some(wool_core::i18n::format("look.controls.not_saved", &[&e])),
    }
}

/// Keyboard driving, at once and kept in the bindings file.
pub(super) fn set_keyboard_driving(s: &mut State, on: bool) {
    match mouse::set_keyboard_driving(on) {
        Ok(p) => {
            let value = wool_core::i18n::text(if on { "menu.choice.on" } else { "menu.choice.off" });
            let file = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
            println!("controls       menu: keyboard_driving -> {on} (written to {})", p.display());
            s.menu.note = Some(wool_core::i18n::format("controls.saved.keyboard_driving", &[&value, &file]));
        }
        Err(e) => s.menu.note = Some(wool_core::i18n::format("look.controls.not_saved", &[&e])),
    }
}

/// Mouse and keyboard on or off, at once and kept.
pub(super) fn set_mnk(s: &mut State, on: bool) {
    let saved = mouse::set_enabled(on);
    saved_note(s, &format!("mouse and keyboard -> {}", if on { "on" } else { "off" }), saved);
}

/// One of the fixed key layouts in place of every key.
pub(super) fn set_profile(s: &mut State, to: mouse::Profile) {
    let saved = mouse::set_profile(to);
    saved_note(s, &format!("key layout -> {}", to.word()), saved);
}

/// Every control back to its default.
pub(super) fn reset_controls(s: &mut State) {
    let saved = mouse::reset_defaults();
    saved_note(s, "every control -> default", saved);
    if s.menu.note.is_none() {
        s.menu.note = Some(wool_core::i18n::text("look.preset.done").to_owned());
    }
}

/// The rows of the Controls tab back to their defaults, the rest of its file kept.
pub(super) fn reset_control_rows(s: &mut State) {
    let saved = mouse::reset_rows();
    saved_note(s, "every row of the controls -> default", saved);
    if s.menu.note.is_none() {
        s.menu.note = Some(wool_core::i18n::text("look.preset.done").to_owned());
    }
}

/// The key of `mouse::CONTROLS[i]` back to its default.
pub(super) fn reset_binding(s: &mut State, i: usize) {
    let meta = mouse::CONTROLS[i];
    let saved = mouse::reset_control(meta.key);
    saved_note(s, &format!("{} -> default", meta.key), saved);
}

/// The name of `mouse::CONTROLS[i]` in the language shown.
pub(super) fn bind_label(i: usize) -> &'static str {
    let meta = mouse::CONTROLS[i];
    wool_core::i18n::lookup(&format!("controls.bind.{}.label", meta.key)).unwrap_or(meta.key)
}

/// What `mouse::CONTROLS[i]` does, in the language shown.
pub(super) fn bind_about(i: usize) -> &'static str {
    let meta = mouse::CONTROLS[i];
    wool_core::i18n::lookup(&format!("controls.bind.{}.about", meta.key)).unwrap_or_default()
}

/// Waits for the next key or mouse button to bind to `mouse::CONTROLS[i]`.
pub(super) fn start_rebind(s: &mut State, i: usize) {
    mouse::set_capturing_rebind(true);
    s.menu.rebind = Some(Rebind { control_idx: i, wait_release: true });
    s.menu.note = Some(wool_core::i18n::text("look.bind.prompt").to_owned());
}

/// The control waiting for its new key, if one is.
pub(super) fn rebinding(s: &State) -> Option<usize> {
    s.menu.rebind.map(|r| r.control_idx)
}
/// The value of option `o` becomes `to`: written to the file at once, and
/// given to the title at once or at the next start; one the title takes at its
/// frame reset changes in the menu alone, until the menu is left (`super::leave`).
pub(super) fn change(s: &mut State, o: usize, to: Pick) {
    let opt = &mut s.opts[o];
    if opt.wanted == to {
        return;
    }
    let (was, def) = (opt.text(opt.wanted), opt.def);
    opt.wanted = to;
    let when = opt.when(s.live);
    if when == When::Reset {
        println!("settings       menu: {} {was} -> {}, when the menu is left and it is saved", def.key, opt.text(to));
        return;
    }
    opt.saved = to;
    let text = to.map_or("default", |i| def.choices[i].text);
    let saved = match save_choices(&s.path, &mut s.file, &[(def, text)]) {
        Ok(()) => format!("written to {}", s.path.display()),
        Err(e) => format!("not written to {} ({e})", s.path.display()),
    };
    let opt = &mut s.opts[o];
    let when = match when {
        When::Now | When::Reset if !def.target.in_block() => {
            opt.running = to;
            super::ours(def.target, to.map(|i| def.choices[i].value));
            "at once, by the layer".to_owned()
        }
        When::Now | When::Reset => {
            opt.queued = Some(to);
            QUEUED.store(true, std::sync::atomic::Ordering::Release);
            "at once".to_owned()
        }
        When::Start(why) => format!("at the next start ({why})"),
    };
    println!(
        "settings       menu: {} {} -> {}, {when}; {saved}",
        def.key,
        was,
        opt.text(to)
    );
}

pub(super) fn setting_label(def: &wool_game::settings::Setting) -> &str {
    let key = format!("setting.{}.label", def.key);
    wool_core::i18n::lookup(&key).unwrap_or(def.label)
}

pub(super) fn setting_about(def: &wool_game::settings::Setting) -> &str {
    let key = format!("setting.{}.about", def.key);
    wool_core::i18n::lookup(&key).unwrap_or(def.about)
}

/// The menu as it stands, shown from the next present on. If it cannot be
/// painted the menu closes rather than take the input with nothing shown.
fn show(s: &mut State) {
    if !super::look::show(s) {
        println!("settings       menu: the menu could not be painted, so it is closed");
        close(s);
    }
}

/// The menu listening for the first control's new key, as by a press on its row.
#[cfg(test)]
pub(crate) fn rebind_first_key() {
    let mut guard = state();
    let s = guard.as_mut().expect("the settings are loaded");
    start_rebind(s, 0);
    s.menu.rebind.as_mut().expect("listening").wait_release = false;
}

/// The first control, by its line in the file.
#[cfg(test)]
pub(crate) fn first_key() -> &'static str {
    mouse::CONTROLS[0].key
}

#[cfg(test)]
mod release_tests {
    use super::*;

    #[test]
    fn keys_still_down_after_the_dialog_keep_the_menu_waiting() {
        let t0 = Instant::now();
        let until = t0 + DIALOG_RELEASE;
        // Enter still down: the wait starts over from now.
        let later = t0 + DIALOG_RELEASE * 2;
        assert_eq!(release_step(until, later, true), Some(later + DIALOG_RELEASE));
        // Nothing down but the time is not up (focus may not be back yet).
        assert_eq!(release_step(until, t0 + Duration::from_millis(10), false), Some(until));
        // Up for the whole time: over.
        assert_eq!(release_step(until, until, false), None);
    }

    /// Every key of the Controls tab has its name and help in the catalogs
    /// (each catalog has every key, so one language tells).
    #[test]
    fn every_control_has_its_words() {
        for meta in mouse::CONTROLS {
            for part in ["label", "about"] {
                let key = format!("controls.bind.{}.{part}", meta.key);
                assert!(wool_core::i18n::lookup(&key).is_some(), "{key}");
            }
        }
    }
}

/// The menu closed by a held button: nothing of the press reaches the title.
#[cfg(test)]
mod closing_tests {
    use wool_game::settings::SETTINGS;

    use super::super::{Opt, file};
    use super::*;

    fn open_menu() -> State {
        State {
            path: Default::default(),
            file: file::File::parse(""),
            // (With none there is nothing to paint, and the menu closes.)
            opts: SETTINGS
                .iter()
                .map(|def| Opt { def, wanted: None, saved: None, running: None, queued: None, title: None, env: None })
                .collect(),
            menu: Menu { open: true, ..Menu::default() },
            manager: None,
            live: false,
            applied: false,
        }
    }

    #[test]
    fn close_returns_gameplay_at_the_deadline_and_tracks_only_the_original_press() {
        for (action, keys) in [(TOGGLE, &[0x70][..]), (BACK, &[0x1b][..]), (PAD_BACK, &[][..])] {
            let mut s = open_menu();
            assert!(poll(&mut s, action, true, keys));
            assert!(!s.menu.open);
            assert!(poll(&mut s, action, true, keys));
            s.menu.swallow.as_mut().unwrap().until = Instant::now();
            let mut moving = keys.to_vec();
            moving.push(b'W');
            assert!(!poll(&mut s, action | UP, true, &moving));
            assert_eq!(s.menu.swallow.as_ref().unwrap().sources, action);
            assert!(!poll(&mut s, UP, true, b"W"));
            assert!(s.menu.swallow.is_none());
            assert!(!poll(&mut s, 0, false, &[]));
            assert!(!poll(&mut s, BACK, true, &[0x1b]));
        }
    }

    #[test]
    fn closing_back_follows_only_continuous_visible_connections() {
        use crate::modules::gameinput::back_sample;
        let sample = |reports: &[(u64, bool)]| back_sample(true, Some((1, true)), true, reports);
        let hid = sample(&[(8, true)]);
        let replaced = sample(&[(7, true), (8, false)]);
        let disconnected = sample(&[(7, true)]);
        let overlap = back_sample(false, Some((1, true)), false, &[(8, true)]);
        let host = back_sample(false, Some((1, true)), false, &[]);
        let script = back_sample(false, None, true, &[]);
        let script_on_idle_pad = back_sample(false, Some((1, false)), true, &[]);
        assert_eq!(script_on_idle_pad.held, SCRIPT_BACK);
        let both = back_sample(false, Some((1, true)), true, &[]);
        assert_eq!(hid.held, PAD_BACK << 4);
        assert_eq!(sample(&[(7, false), (8, true)]).held, 0);
        assert_eq!(both.held, PAD_BACK | SCRIPT_BACK);
        assert_eq!(overlap.held, PAD_BACK | (PAD_BACK << 4));
        let read = |s: &mut State, b: BackPads| poll_with_pad_ids(s, b.held, b.held != 0, &[], b.ids);
        for (first, next, last, taken) in [
            (hid, hid, hid, true),
            (hid, replaced, replaced, false),
            (hid, replaced, hid, false),
            (hid, disconnected, disconnected, false),
            (overlap, host, host, true),
            (overlap, hid, hid, true),
            (host, both, script, false),
            (script, both, host, false),
            (script_on_idle_pad, both, host, false),
            (both, script, script, true),
            (host, host, back_sample(false, Some((2, true)), false, &[]), false),
            (both, hid, hid, false),
        ] {
            let mut s = open_menu();
            assert!(read(&mut s, first));
            assert!(!s.menu.open);
            s.menu.swallow.as_mut().unwrap().until = Instant::now() + Duration::from_secs(3600);
            assert!(read(&mut s, next));
            s.menu.swallow.as_mut().unwrap().until = Instant::now();
            assert!(!read(&mut s, last));
            assert_eq!(s.menu.swallow.is_some(), taken, "{first:?} -> {next:?} -> {last:?}");
        }
    }

    fn poll_back(s: &mut State, sources: u32) -> bool {
        let keys: &[u8] = if sources & BACK != 0 { &[0x1b] } else { &[] };
        poll(s, sources, sources != 0, keys)
    }

    #[test]
    fn back_handoff_without_a_neutral_poll_keeps_only_the_grace_period() {
        for (first, second) in [(BACK, PAD_BACK), (PAD_BACK, BACK), (PAD_BACK, PAD_BACK << 1)] {
            let mut s = open_menu();
            assert!(poll_back(&mut s, first));
            assert!(!s.menu.open);
            assert!(poll_back(&mut s, second));
            s.menu.swallow.as_mut().unwrap().until = Instant::now();
            assert!(!poll_back(&mut s, second));
            assert!(s.menu.swallow.is_none());
        }
    }

    #[test]
    fn back_handoff_during_overlap_waits_only_for_continuous_closing_presses() {
        for (first, second) in [(BACK, PAD_BACK), (PAD_BACK, BACK), (PAD_BACK << 4, PAD_BACK << 1)] {
            let mut s = open_menu();
            assert!(poll_back(&mut s, first));
            s.menu.swallow.as_mut().unwrap().until = Instant::now();
            assert!(!poll_back(&mut s, first | second));
            assert_eq!(s.menu.swallow.as_ref().unwrap().sources, first);
            assert!(!poll_back(&mut s, second));
            assert!(s.menu.swallow.is_none());

            // Both closed together. Once released, the first button cannot
            // take over again when the second is finally released.
            let mut s = open_menu();
            assert!(poll_back(&mut s, first | second));
            s.menu.swallow.as_mut().unwrap().until = Instant::now();
            assert!(!poll_back(&mut s, second));
            assert!(!poll_back(&mut s, first | second));
            assert_eq!(s.menu.swallow.as_ref().unwrap().sources, second);
            assert!(!poll_back(&mut s, first));
            assert!(s.menu.swallow.is_none());
        }
    }

    #[test]
    fn a_neutral_poll_releases_immediately_but_drift_and_unrelated_holds_are_bounded() {
        let mut s = open_menu();
        assert!(poll(&mut s, TOGGLE, true, &[0x70]));
        assert!(!poll(&mut s, 0, false, &[]));
        assert!(!poll(&mut s, 0, true, b"W"));

        // A trigger or mild drift contributes only to "anything". Larger
        // left-stick drift also contributes a menu direction.
        for (held, keys) in [(0, &[][..]), (UP, &[][..]), (0, &b"W"[..]), (BACK, &[0x1b][..])] {
            let mut s = open_menu();
            assert!(poll(&mut s, TOGGLE | held, true, &[0x70]));
            assert!(poll(&mut s, held, true, keys));
            s.menu.swallow.as_mut().unwrap().until = Instant::now();
            assert!(!poll(&mut s, held, true, keys));
            assert!(s.menu.swallow.is_none());
            assert!(!poll(&mut s, held, true, keys));
        }
    }

    #[test]
    fn reopening_cancels_the_previous_hold_and_a_new_back_press_is_not_the_old_one() {
        let mut s = open_menu();
        assert!(poll(&mut s, TOGGLE, true, &[0x70]));
        assert!(poll(&mut s, 0, true, &[]));
        assert!(poll(&mut s, TOGGLE, true, &[0x70]));
        assert!(s.menu.open && s.menu.swallow.is_none());
        assert!(poll(&mut s, 0, false, &[]));
        assert!(poll(&mut s, PAD_BACK, true, &[]));
        assert!(poll(&mut s, 0, true, &[]));
        s.menu.swallow.as_mut().unwrap().until = Instant::now();
        assert!(!poll(&mut s, PAD_BACK, true, &[]));
    }

    /// Back on the question whether to reset takes the question away; the same
    /// press handed to another button does not close the menu too.
    #[test]
    fn back_handoff_does_not_turn_an_answer_into_a_second_press() {
        let mut s = open_menu();
        s.menu.look.ask_reset = true;
        assert!(poll_back(&mut s, PAD_BACK));
        assert!(s.menu.open && !s.menu.look.ask_reset);
        let mut ids = [0; BACK_PADS];
        ids[0] = 7;
        assert!(poll_with_pad_ids(&mut s, PAD_BACK, true, &[], ids));
        assert!(s.menu.open);
        assert!(poll_back(&mut s, PAD_BACK | BACK));
        assert!(poll_back(&mut s, BACK));
        assert!(s.menu.open);
        assert!(poll_back(&mut s, 0));
        assert!(poll_back(&mut s, BACK));
        assert!(!s.menu.open);
    }
}
