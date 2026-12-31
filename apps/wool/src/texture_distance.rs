//! Streamed textures come in at the level an upscaler reads (`WOOL_TEXTURE_DISTANCE`).
//!
//! The title streams a texture's finer levels by its distance and by the size of the picture it
//! renders. While an upscaler makes that larger, the samplers read finer levels to match
//! (`WOOL_MIP_BIAS`): 0.585 of a level at Quality. Nothing asks the streaming for them, so that is
//! often a level which is not loaded, and the picture has the next coarser one.
//!
//! The title has the number for it: its streaming goes by a scale of `exp2(-bias)`, taken once a
//! frame from its own upscaler. But every quality preset sets a flag by which it loads a constant 1
//! instead. Here the flag is passed over and the bias is ours: as many levels as the samplers read,
//! 1.5 times nearer at Quality and twice at Performance, and none without an upscaler.
//!
//! Finer textures take memory, and views written again. So there is a brake ([`Glide`]): half of it
//! once the card's memory fills, all of it at once where the card is short, and back only slowly,
//! after a calm that gets longer each time it did not last. `play.log` says at `textures:` what the
//! scale is and what the brake takes of it.
//!
//! Adapted from engine v1.0.0's `texture_distance.rs`, itself adapted from LarpSandwich Native by
//! MochaMishu (engine/texture_distance.rs, render/samplers.rs and render/governor.rs,
//! GPL-3.0-or-later). Its scale at Quality is 2.9; the part beyond the samplers' own is left out here.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use crate::together::{self, Refused};

/// The title build the offsets are of.
const BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";

/// `je +0ah`, to the call below where the presets' flag is not set; `jmp` goes there always.
const BRANCH: (usize, [u8; 2]) = (0x00b1_8f8a, [0x74, 0x0a]);
const ALWAYS: [u8; 2] = [0xeb, 0x0a];
/// `call +2475fe0h`, which returns the bias. What follows takes its negative, `exp2` of that, and
/// keeps the result and its square.
const CALL: (usize, [u8; 5]) = (0x00b1_8f96, [0xe8, 0x45, 0xd0, 0x95, 0x01]);

/// The most levels finer, whatever is asked: four times nearer.
const MOST: f32 = 2.0;

/// How many levels finer the textures are to come in.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Asked {
    /// As many as the samplers read (`wool_gpu::finer_levels`).
    Samplers,
    /// So many, upscaler or not.
    Levels(f32),
}

/// `WOOL_TEXTURE_DISTANCE`: `None` leaves the title's own scale.
fn asked(value: Option<&str>) -> Option<Asked> {
    let word = value.unwrap_or_default().trim().to_ascii_lowercase();
    match word.as_str() {
        "0" | "off" | "false" | "no" => None,
        "" | "1" | "on" | "true" | "yes" | "auto" => Some(Asked::Samplers),
        _ => match word.strip_suffix('x').unwrap_or(&word).parse::<f32>() {
            Ok(times) if times.is_finite() && times >= 1.0 => Some(Asked::Levels(times.log2().min(MOST))),
            _ => {
                tracing::warn!("textures: WOOL_TEXTURE_DISTANCE={word} is not known (0, 1, or times from 1 to 4); 1");
                Some(Asked::Samplers)
            }
        },
    }
}

impl Asked {
    fn levels(self, samplers: f32) -> f32 {
        match self {
            Asked::Samplers if samplers.is_finite() => samplers.clamp(0.0, MOST),
            Asked::Samplers => 0.0,
            Asked::Levels(levels) => levels,
        }
    }
}

/// What the card says of its memory, in bytes.
#[derive(Clone, Copy, Debug)]
struct Card {
    dedicated: u64,
    used: u64,
    /// What may be used before memory is given back; 0 while nothing is known of it.
    target: u64,
    /// Under pressure, or coming out of a spill.
    short: bool,
}

fn card() -> Card {
    let room = wool_gpu::cardmem::card_room();
    Card {
        dedicated: wool_gpu::cardmem::dedicated_bytes(),
        used: room.as_ref().map_or(0, |r| r.used),
        target: room.as_ref().map_or(0, |r| r.target),
        short: room.as_ref().is_some_and(|r| r.short),
    }
}

/// How much of the finer levels the card has room for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Room {
    None,
    Half,
    All,
}

/// Smaller cards have half at most, and those below the second none. An 8 GB card reports about
/// 7.8 GiB, one of 6 GB about 5.9.
const WHOLE_CARD: u64 = 10 << 30;
const LEAST_CARD: u64 = 7 << 30;
/// How much of the target (%) may be used with all of it, and with half.
const ALL_USE: u64 = 84;
const HALF_USE: u64 = 90;
/// What was taken is given back only this many points below its limit.
const GAP: u64 = 4;

impl Room {
    /// After `self`, for what the card says now.
    fn next(self, card: Card) -> Room {
        if card.short || card.target == 0 || card.dedicated < LEAST_CARD {
            return Room::None;
        }
        let under = |most: u64, held: bool| card.used * 100 < card.target * if held { most } else { most - GAP };
        if !under(HALF_USE, self >= Room::Half) {
            Room::None
        } else if card.dedicated < WHOLE_CARD || !under(ALL_USE, self >= Room::All) {
            Room::Half
        } else {
            Room::All
        }
    }

    fn part(self) -> f32 {
        match self {
            Room::None => 0.0,
            Room::Half => 0.5,
            Room::All => 1.0,
        }
    }
}

/// Levels a second, either way.
const PACE: f32 = 0.25;
/// Without a call for so long, the title was loading: no need to go slowly.
const AWAY: Duration = Duration::from_secs(2);
/// How long the card is left in peace after it was short; twice as long each time the finer levels
/// did not last for [`LASTS`] after they came back.
const CALM: Duration = Duration::from_secs(8);
const LONGEST_CALM: Duration = Duration::from_secs(128);
const LASTS: Duration = Duration::from_secs(60);

/// The levels in force, from frame to frame.
struct Glide {
    last: Option<(f32, Instant)>,
    /// When the card last had no room, until the levels are allowed again.
    shed: Option<Instant>,
    calm: Duration,
    /// Since when they are allowed again.
    back: Option<Instant>,
}

impl Glide {
    const NEW: Glide = Glide { last: None, shed: None, calm: CALM, back: None };

    fn step(&mut self, now: Instant, wanted: f32, room: Room) -> f32 {
        let since = |at: Instant| now.saturating_duration_since(at);
        if room == Room::None {
            if let Some(back) = self.back.take() {
                self.calm = if since(back) < LASTS { (self.calm * 2).min(LONGEST_CALM) } else { CALM };
            }
            self.shed = Some(now);
            self.last = Some((0.0, now));
            return 0.0;
        }
        let mut coming_back = false;
        if let Some(shed) = self.shed {
            if since(shed) < self.calm {
                self.last = Some((0.0, now));
                return 0.0;
            }
            (self.shed, self.back, coming_back) = (None, Some(now), true);
        }
        let to = wanted * room.part();
        let level = match self.last {
            Some((was, at)) if since(at) < AWAY => {
                let most = PACE * since(at).as_secs_f32();
                was + (to - was).clamp(-most, most)
            }
            _ if coming_back => 0.0,
            _ => to,
        };
        self.last = Some((level, now));
        level
    }
}

/// What the log says every so often.
const EVERY: Duration = Duration::from_secs(30);

struct Window {
    since: Instant,
    frames: u32,
    /// Frames in which the brake took some of it.
    braked: u32,
    least: f32,
    most: f32,
    sum: f64,
}

impl Window {
    fn new(since: Instant) -> Self {
        Window { since, frames: 0, braked: 0, least: f32::MAX, most: 0.0, sum: 0.0 }
    }

    fn add(&mut self, level: f32, wanted: f32) {
        let scale = level.exp2();
        self.frames += 1;
        self.braked += u32::from(level + 1e-3 < wanted);
        (self.least, self.most) = (self.least.min(scale), self.most.max(scale));
        self.sum += f64::from(scale);
    }
}

struct State {
    room: Room,
    glide: Glide,
    /// What was last said: the levels wanted and the room for them.
    said: Option<(f32, Room)>,
    window: Option<Window>,
}

static ASKED: OnceLock<Asked> = OnceLock::new();
/// Off in the stretches in which `WOOL_AB` has the switch off.
static ON: AtomicBool = AtomicBool::new(true);
static STATE: Mutex<State> = Mutex::new(State { room: Room::All, glide: Glide::NEW, said: None, window: None });

/// In place of the title's bias, once a frame: below 0 for finer levels, 0 for its own scale of 1.
extern "system" fn bias() -> f32 {
    let Some(asked) = ASKED.get() else { return 0.0 };
    let wanted = if ON.load(Ordering::Relaxed) { asked.levels(wool_gpu::finer_levels()) } else { 0.0 };
    let (card, now) = (card(), Instant::now());
    let mut state = STATE.lock().unwrap_or_else(PoisonError::into_inner);
    let state = &mut *state;
    state.room = state.room.next(card);
    let level = state.glide.step(now, wanted, state.room);
    if state.said != Some((wanted, state.room)) {
        state.said = Some((wanted, state.room));
        tracing::info!(
            wanted = format_args!("{:.2}x", wanted.exp2()),
            allowed = format_args!("{:.2}x", (wanted * state.room.part()).exp2()),
            now = format_args!("{:.2}x", level.exp2()),
            room = ?state.room,
            calm_s = state.glide.calm.as_secs(),
            used_mib = card.used >> 20,
            target_mib = card.target >> 20,
            short = card.short,
            "textures: how much nearer they are streamed for, and what the brake allows of it"
        );
    }
    let window = state.window.get_or_insert_with(|| Window::new(now));
    window.add(level, wanted);
    if now.saturating_duration_since(window.since) >= EVERY {
        tracing::info!(
            mean = format_args!("{:.2}x", window.sum / f64::from(window.frames)),
            least = format_args!("{:.2}x", window.least),
            most = format_args!("{:.2}x", window.most),
            frames = window.frames,
            braked = window.braked,
            used_mib = card.used >> 20,
            target_mib = card.target >> 20,
            "textures: the scale they were streamed with"
        );
        *window = Window::new(now);
    }
    -level
}

/// Puts it in the title image at `base` whose hash is `hash`. Call before the title runs. An error
/// means that the title must not start.
pub fn install(hash: &str, base: usize) -> anyhow::Result<()> {
    const WITHOUT: &str = "textures: streamed for the size the title renders, whatever an upscaler makes of it";
    let Some(asked) = asked(std::env::var("WOOL_TEXTURE_DISTANCE").ok().as_deref()) else {
        tracing::info!("{WITHOUT} (WOOL_TEXTURE_DISTANCE=0)");
        return Ok(());
    };
    if !hash.eq_ignore_ascii_case(BUILD) {
        tracing::warn!("{WITHOUT}: not this title build");
        return Ok(());
    }
    // Before the call can come here.
    let _ = ASKED.set(asked);
    // SAFETY: the image of that hash, mapped at `base`; no title thread runs yet.
    match unsafe { install_at(base) } {
        Ok(()) => {
            wool_gpu::on_ab_turn("WOOL_TEXTURE_DISTANCE", |on| ON.store(on, Ordering::Relaxed));
            tracing::info!(?asked, "textures: streamed for the level an upscaler reads (WOOL_TEXTURE_DISTANCE=0 for the title's own)");
            Ok(())
        }
        Err(refused) => refused.said(WITHOUT),
    }
}

/// # Safety
/// An image with both places in it is mapped at `base`, and no thread runs its code yet.
unsafe fn install_at(base: usize) -> Result<(), Refused> {
    // SAFETY: by contract; a call of a function that takes nothing and returns a float gives way to
    // one of ours that does the same, and a jump on a condition to the same jump without it.
    unsafe {
        together::put_in(base, [(CALL.0, &CALL.1[..]), (BRANCH.0, &BRANCH.1)], |i, at, title| {
            if i == 0 {
                wool_loader::call_site(at, &CALL.1, bias as *const () as usize)
            } else {
                wool_loader::patch(at, title, &ALWAYS)
            }
            .map_err(|e| e.to_string())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_the_samplers_read_unless_it_says_otherwise() {
        for auto in [None, Some(""), Some("1"), Some(" ON "), Some("auto"), Some("near"), Some("-2"), Some("0.5"), Some("inf")] {
            assert_eq!(asked(auto), Some(Asked::Samplers), "{auto:?}");
        }
        for off in ["0", " Off ", "false", "no"] {
            assert_eq!(asked(Some(off)), None, "{off}");
        }
        for (word, times) in [("1.5", 1.5f32), ("2x", 2.0), ("2.9", 2.9), ("4", 4.0), ("9", 4.0)] {
            let Some(Asked::Levels(levels)) = asked(Some(word)) else { panic!("{word}") };
            assert!((levels.exp2() - times).abs() < 1e-4, "{word}: {levels}");
        }
    }

    #[test]
    fn quality_asks_one_and_a_half_times_and_no_upscaler_none() {
        // What the samplers read at Quality, Balanced and Performance.
        for (scale, times) in [(1712.0f32 / 2560.0, 1.495), (0.58, 1.724), (0.5, 2.0), (1.0, 1.0), (0.2, 4.0)] {
            let levels = Asked::Samplers.levels(-scale.log2());
            assert!((levels.exp2() - times).abs() < 0.01, "{scale}: {}", levels.exp2());
        }
        assert_eq!([-1.0, f32::NAN, f32::INFINITY].map(|n| Asked::Samplers.levels(n)), [0.0; 3]);
        assert_eq!(Asked::Levels(1.0).levels(0.0), 1.0);
    }

    fn at(percent: u64) -> Card {
        Card { dedicated: 16 << 30, used: percent << 20, target: 100 << 20, short: false }
    }

    #[test]
    fn the_brake_takes_half_and_then_all_and_gives_back_below_a_gap() {
        let mut room = Room::All;
        let mut go = |percent| {
            room = room.next(at(percent));
            room
        };
        use Room::*;
        let used = [70, 83, 84, 81, 80, 79, 89, 90, 87, 86, 85, 81, 79, 95, 60];
        assert_eq!(used.map(&mut go), [All, All, Half, Half, Half, All, Half, None, None, None, Half, Half, All, None, All]);
    }

    /// What a 16 GB card had in use at most in the city at 1440p with every ray traced (2026-12-30).
    #[test]
    fn a_16_gb_card_in_the_city_has_all_of_it() {
        let card = Card { dedicated: 16_045 << 20, used: 11_980 << 20, target: 14_799 << 20, short: false };
        assert_eq!(Room::All.next(card), Room::All);
        assert_eq!(Room::None.next(Card { short: true, ..card }), Room::None);
        // 450 MB more and it has half, 1.3 GB more and it has none.
        assert_eq!(Room::All.next(Card { used: 12_440 << 20, ..card }), Room::Half);
        assert_eq!(Room::Half.next(Card { used: 13_330 << 20, ..card }), Room::None);
    }

    #[test]
    fn small_cards_have_half_or_none_and_so_does_one_nothing_is_known_of() {
        let of = |gib: u64| Room::All.next(Card { dedicated: gib << 30, ..at(10) });
        assert_eq!([6, 7, 9, 10].map(of), [Room::None, Room::Half, Room::Half, Room::All]);
        assert_eq!(Room::All.next(Card { target: 0, ..at(0) }), Room::None);
        assert_eq!(Room::All.next(Card { short: true, ..at(10) }), Room::None);
    }

    /// Steps `glide` every 100 ms for `secs`, and gives what it ends with.
    fn run(glide: &mut Glide, clock: &mut Instant, secs: u64, wanted: f32, room: Room) -> f32 {
        (0..secs * 10).fold(0.0, |_, _| {
            *clock += Duration::from_millis(100);
            glide.step(*clock, wanted, room)
        })
    }

    #[test]
    fn it_moves_a_quarter_of_a_level_a_second_and_at_once_after_a_load() {
        let (mut glide, mut clock) = (Glide::NEW, Instant::now());
        assert_eq!(glide.step(clock, 0.5, Room::All), 0.5, "the first frame");
        assert!((run(&mut glide, &mut clock, 1, 0.0, Room::All) - 0.25).abs() < 1e-3);
        assert!(run(&mut glide, &mut clock, 2, 0.0, Room::All).abs() < 1e-6);
        assert!((run(&mut glide, &mut clock, 1, 1.0, Room::Half) - 0.25).abs() < 1e-3);
        assert!((run(&mut glide, &mut clock, 9, 1.0, Room::Half) - 0.5).abs() < 1e-3);
        clock += AWAY;
        assert_eq!(glide.step(clock, 1.0, Room::All), 1.0);
    }

    #[test]
    fn a_short_card_gets_all_of_it_at_once_and_peace_for_longer_each_time() {
        let (mut glide, mut clock) = (Glide::NEW, Instant::now());
        glide.step(clock, 0.5, Room::All);
        for calm in [8, 16, 32, 64, 128, 128] {
            clock += Duration::from_millis(16);
            assert_eq!(glide.step(clock, 0.5, Room::None), 0.0);
            assert_eq!(run(&mut glide, &mut clock, calm - 1, 0.5, Room::All), 0.0, "{calm}");
            // Then slowly, and it is short again before a minute is over.
            assert!((run(&mut glide, &mut clock, 13, 0.5, Room::All) - 0.5).abs() < 1e-3, "{calm}");
        }
        // It lasted: the next peace is a short one again.
        run(&mut glide, &mut clock, 200, 0.5, Room::All);
        assert_eq!(glide.step(clock, 0.5, Room::None), 0.0);
        assert_eq!(glide.calm, CALM);
        // A load in between does not bring it back at once.
        clock += Duration::from_secs(20);
        assert_eq!(glide.step(clock, 0.5, Room::All), 0.0);
        // Short from the first frame on: the peace does not grow meanwhile.
        let (mut glide, mut clock) = (Glide::NEW, Instant::now());
        run(&mut glide, &mut clock, 100, 0.5, Room::None);
        assert_eq!(glide.calm, CALM);
    }

    #[test]
    fn a_window_counts_what_the_brake_took() {
        let mut window = Window::new(Instant::now());
        for level in [0.0, 0.585, 0.585, 0.2925] {
            window.add(level, 0.585);
        }
        assert_eq!((window.frames, window.braked, window.least), (4, 2, 1.0));
        assert!((window.most - 1.5).abs() < 0.001 && (window.sum / 4.0 - 1.306).abs() < 0.001);
    }

    #[test]
    fn both_places_change_or_neither() {
        let mut image = vec![0u8; CALL.0 + 0x100];
        let base = image.as_mut_ptr() as usize;
        image[CALL.0..CALL.0 + 5].copy_from_slice(&CALL.1);
        image[BRANCH.0..BRANCH.0 + 2].copy_from_slice(&BRANCH.1);
        // The branch goes to the call.
        assert_eq!(BRANCH.0 + 2 + usize::from(BRANCH.1[1]), CALL.0);
        for at in [CALL.0, CALL.0 + 4, BRANCH.0, BRANCH.0 + 1] {
            let before = image[at];
            image[at] ^= 1;
            let was = image.clone();
            // SAFETY: an image of our own nothing runs.
            assert!(matches!(unsafe { install_at(base) }, Err(Refused::Whole(_))));
            assert!(image == was, "nothing written");
            image[at] = before;
        }
        // SAFETY: as above.
        unsafe { install_at(base) }.unwrap();
        assert_eq!(image[BRANCH.0..BRANCH.0 + 2], ALWAYS);
        assert!(image[CALL.0] == 0xe8 && image[CALL.0..CALL.0 + 5] != CALL.1);
        // Another build is not even looked at.
        install(&"0".repeat(64), 0).unwrap();
    }

    #[test]
    #[ignore = "requires WOOL_TITLE_OPT_TEST_IMAGE pointing at the retail image"]
    fn the_titles_program_has_both_places() {
        let base = crate::title_image::lay_out();
        // SAFETY: a copy of the program of which nothing runs.
        unsafe {
            assert!(together::has(base, CALL.0, &CALL.1) && together::has(base, BRANCH.0, &BRANCH.1));
            // `vmovss xmm0, [bias] ; ret`: what the call was to.
            assert!(together::has(base, 0x0247_5fe0, &[0xc5, 0xfa, 0x10, 0x05, 0x38, 0xd1, 0x13, 0x05, 0xc3]));
            install_at(base).unwrap();
            assert!(together::has(base, BRANCH.0, &ALWAYS));
        }
    }
}
