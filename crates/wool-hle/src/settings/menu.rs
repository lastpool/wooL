//! The settings menu over the game: toggled with F1, driven by a pad's
//! d-pad or left stick, A and B and the shoulders, or by the keyboard's
//! arrows, Enter, Escape, Tab and the page keys (`crate::modules::gameinput`
//! gives the buttons held at each of its polls). While it is open, and
//! until everything is let go after it closes, the title is given no pad
//! or keyboard input. Drawn by `wool_gpu::overlay`.

use std::time::{Duration, Instant};

use wool_game::settings::{Target, When};
use wool_gpu::overlay;

use crate::modules::gameinput::mouse;

use super::{Pick, QUEUED, State, save, share, state};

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

/// The menu asked to open from elsewhere than a key or a pad (the title's
/// pause menu rows, `crate::pauseentry`), taken at the next poll of the
/// input: [`OPEN`], or [`OPEN_TO_QUIT`] (asking whether to quit, and no
/// more).
static OPEN_ASKED: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
const OPEN: u8 = 1;
const OPEN_TO_QUIT: u8 = 2;

/// Opens the menu at the next poll of the input, as its key does (from any thread).
pub fn ask_open() {
    OPEN_ASKED.store(OPEN, std::sync::atomic::Ordering::Release);
}

/// Opens the menu at the next poll of the input on its question whether to
/// quit the game: yes quits as the menu's Quit row does, no closes the
/// menu again (from any thread).
pub fn ask_quit() {
    OPEN_ASKED.store(OPEN_TO_QUIT, std::sync::atomic::Ordering::Release);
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
    /// Closed, and the title gets nothing until all is let go.
    swallow: bool,
    /// A line for the next panel (a confirmation or refused change).
    pub(super) note: Option<String>,
    /// The menu's own file (text size, console and the start options), as key and value; `None` until read.
    values: Option<std::collections::BTreeMap<String, String>>,
    /// Where the cursor is in the new look.
    pub(super) look: super::look::Place,
    /// When the System section's figures are next read again, while it is in sight.
    system_at: Option<Instant>,
}

/// The menu's own file as it stands: read once, then as changed.
fn values(s: &State) -> std::collections::BTreeMap<String, String> {
    s.menu.values.clone().unwrap_or_else(|| super::menu_values(&s.path))
}

/// A value of the menu's own file.
pub(super) fn value(s: &State, key: &str) -> Option<String> {
    match &s.menu.values {
        Some(v) => v.get(key).cloned(),
        None => super::menu_values(&s.path).remove(key),
    }
}

/// A value of the menu's own file set (`None`: taken out) and the file written.
pub(super) fn set_value(s: &mut State, key: &str, to: Option<&str>) {
    let mut v = values(s);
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

/// The console chosen for the next start (true: Series S).
pub(super) fn series_s(s: &State) -> bool {
    match value(s, "console").as_deref() {
        Some("series-s") => true,
        Some("series-x") => false,
        _ => crate::console::current() == crate::console::Console::SeriesS,
    }
}

/// Whether the command line fixed the console.
pub(super) fn console_fixed() -> bool {
    super::CONSOLE_FROM_COMMAND_LINE.load(std::sync::atomic::Ordering::Relaxed)
}

/// The other console for the next start.
pub(super) fn switch_console(s: &mut State) {
    let to = !series_s(s);
    set_value(s, "console", Some(if to { "series-s" } else { "series-x" }));
    println!("settings       menu: console at the next start -> {}", if to { "Series S" } else { "Series X" });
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
    let mut guard = state();
    let Some(s) = guard.as_mut() else {
        return false;
    };
    // The settings import's file dialog ran on a thread of its own: take its
    // result, and give the title and the menu nothing while it is open.
    if let Some(result) = share::take_picked() {
        let note = share::finish_pick(s, result);
        s.menu.note = Some(note);
        s.menu.held = held;
        s.menu.dialog_release = Some(Instant::now() + DIALOG_RELEASE);
        if s.menu.open {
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
                let saved = mouse::clear_control(meta.key);
                saved_note(s, &format!("{} cleared", meta.key), saved);
                if s.menu.note.is_none() {
                    s.menu.note = Some(wool_core::i18n::format("look.bind.cleared", &[&bind_label(rb.control_idx)]));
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

    let mut pressed = held & !s.menu.held;
    s.menu.held = held;
    // Asked to open: as the key's press, only when closed. A button still down
    // from choosing the row was down before, so it presses nothing in the menu.
    let asked = OPEN_ASKED.swap(0, std::sync::atomic::Ordering::AcqRel);
    let quit_only = asked == OPEN_TO_QUIT && !s.menu.open;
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
            close(s);
        } else {
            s.menu.open = true;
            super::set_menu_open(true);
            s.menu.swallow = false;
            if quit_only {
                s.menu.look.ask_quit = true;
                s.menu.look.quit_only = true;
            }
            show(s);
        }
        return true;
    }
    if !s.menu.open {
        if s.menu.swallow && anything {
            return true;
        }
        s.menu.swallow = false;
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

pub(super) fn close(s: &mut State) {
    s.menu.open = false;
    s.menu.look.choosing = None;
    s.menu.look.ask_quit = false;
    s.menu.look.quit_only = false;
    s.menu.look.reset_everything = false;
    super::set_menu_open(false);
    s.menu.rebind = None;
    s.menu.rebind_swallow = false;
    s.menu.dialog_release = None;
    mouse::set_capturing_rebind(false);
    s.menu.repeat = None;
    s.menu.note = None;
    s.menu.swallow = true;
    overlay::hide();
}

fn act_on(s: &mut State, act: u32) {
    super::look::act_on(s, act);
}

/// The note after a change of `controls.ini` (`what` for the log): none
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

/// Keyboard driving kept in `controls.ini`; the hook reads it at the
/// title's start, so it takes effect after a restart.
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

/// Mouse and keyboard on or off, at once.
pub(super) fn set_mnk(s: &mut State, on: bool) {
    let saved = mouse::set_live_enabled(on);
    saved_note(s, &format!("mouse & keyboard -> {on}"), saved);
}

/// The controls profile `p`: a preset replaces every binding, Custom keeps them.
pub(super) fn set_profile(s: &mut State, p: mouse::Profile) {
    let saved = mouse::set_profile(p);
    saved_note(s, &format!("profile -> {}", p.as_str()), saved);
}

/// Every control back to Standard PC, or to the Standard FPS preset
/// (crouch on Shift, sprint on Ctrl).
pub(super) fn apply_preset(s: &mut State, fps: bool) {
    let saved = if fps { mouse::reset_standard_fps() } else { mouse::reset_defaults() };
    saved_note(s, if fps { "Standard FPS preset" } else { "Standard PC defaults" }, saved);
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
    wool_core::i18n::lookup(&format!("controls.bind.{}.label", meta.key)).unwrap_or(meta.label)
}

/// What `mouse::CONTROLS[i]` does, in the language shown.
pub(super) fn bind_about(i: usize) -> &'static str {
    let meta = mouse::CONTROLS[i];
    wool_core::i18n::lookup(&format!("controls.bind.{}.about", meta.key)).unwrap_or(meta.about)
}

/// Waits for the next key (or Mouse3/4/5) to bind to `mouse::CONTROLS[i]`.
pub(super) fn start_rebind(s: &mut State, i: usize) {
    mouse::set_capturing_rebind(true);
    s.menu.rebind = Some(Rebind { control_idx: i, wait_release: true });
    s.menu.note = Some(wool_core::i18n::text("look.bind.prompt").to_owned());
}

/// The control waiting for its new key, if one is.
pub(super) fn rebinding(s: &State) -> Option<usize> {
    s.menu.rebind.map(|r| r.control_idx)
}
/// The file's value of option `o` becomes `to`: written to the file at
/// once, and given to the title at once or at the next start.
pub(super) fn change(s: &mut State, o: usize, to: Pick) {
    let opt = &mut s.opts[o];
    if opt.wanted == to {
        return;
    }
    let (was, def) = (opt.text(opt.wanted), opt.def);
    opt.wanted = to;
    let text = to.map_or("default", |i| def.choices[i].text);
    s.file.set(def.key, text, def.page);
    let saved = match save(&s.path, &s.file.text()) {
        Ok(()) => format!("written to {}", s.path.display()),
        Err(e) => format!("not written to {} ({e})", s.path.display()),
    };
    let opt = &mut s.opts[o];
    let when = match opt.when(s.live) {
        w @ (When::Now | When::Reset) if !def.target.in_block() => {
            opt.running = to;
            super::ours(def.target, to.map(|i| def.choices[i].value));
            if w == When::Now {
                "at once, by the layer"
            } else {
                "at the title's frame reset, which the layer asks for"
            }
            .to_owned()
        }
        w @ (When::Now | When::Reset) => {
            opt.queued = Some(to);
            QUEUED.store(true, std::sync::atomic::Ordering::Release);
            if w == When::Now {
                "at once"
            } else {
                "at once, by the title's frame reset"
            }
            .to_owned()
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
