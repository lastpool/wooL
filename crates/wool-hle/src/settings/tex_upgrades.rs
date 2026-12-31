//! The title's cap on finer texture levels in one frame, raised while the card has room for them.
//!
//! The title asks for 5 a frame at most, which leaves large cards on coarse levels for long. The cap
//! follows the card's memory: 20 with ample room, 10 with some, the title's own as soon as memory
//! narrows or is short, and always on a card of less than 12 GB. A value the player gave always wins,
//! and `WOOL_TEX_UPGRADES=0` keeps the title's. How many bytes of them leave in one frame is bounded
//! apart (`PACE_BUDGET_MB` in `wool_gpu::mips`).
//!
//! Adapted from v0.8.2's `tex_upgrades.rs` (GPL-3.0-or-later). Its limit for 20 is here that of its
//! native twin, 78% where it had 70: a 16 GB card at 1440p has 72% in use in the city, and the kept
//! copies begin to go back at 80%.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

pub(super) const KEY: &str = "max_tex_upgrades_per_frame";

/// Smaller cards keep the title's cap. A 12 GB card reports about 11.7 GiB, so not 12.
const MIN_VRAM: u64 = 11 << 30;
/// Cards that may take the higher step. A 16 GB card reports about 15.7 GiB.
const AMPLE_VRAM: u64 = 15 << 30;

/// The two steps, and how much of the target (%) may be used under each.
const AMPLE: u8 = 20;
const AMPLE_USE: u64 = 78;
const CALM: u8 = 10;
const CALM_USE: u64 = 80;
/// A step is left at its limit, and taken again only this many points below it.
const GAP: u64 = 4;

/// The step in force: `AMPLE`, `CALM`, or 0 for the title's own cap.
static STEP: AtomicU8 = AtomicU8::new(0);
/// Whether a step of ours was in force once: only then may one be found back in the title's settings.
static RAISED: AtomicBool = AtomicBool::new(false);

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

/// The step after `was` for what the card says now: down at once, up again only past `GAP`.
fn step(was: u8, card: Card) -> u8 {
    if card.short || card.target == 0 || card.dedicated < MIN_VRAM {
        return 0;
    }
    let under = |most: u64, held: bool| card.used * 100 < card.target * if held { most } else { most - GAP };
    if card.dedicated >= AMPLE_VRAM && under(AMPLE_USE, was >= AMPLE) {
        AMPLE
    } else if under(CALM_USE, was >= CALM) {
        CALM
    } else {
        0
    }
}

/// `WOOL_TEX_UPGRADES`: whether the title's own cap stays whatever room there is.
fn keeps_title() -> bool {
    static KEEPS: OnceLock<bool> = OnceLock::new();
    *KEEPS.get_or_init(|| keeps(std::env::var("WOOL_TEX_UPGRADES").ok().as_deref()))
}

fn keeps(value: Option<&str>) -> bool {
    value.is_some_and(|v| ["0", "off", "false", "no"].iter().any(|off| v.trim().eq_ignore_ascii_case(off)))
}

/// Once a frame: whether the step moved, so that the title has to be given its cap again.
pub(super) fn turns() -> bool {
    if keeps_title() {
        return false;
    }
    let (was, card) = (STEP.load(Ordering::Relaxed), card());
    let now = step(was, card);
    if now == was {
        return false;
    }
    STEP.store(now, Ordering::Relaxed);
    if now != 0 {
        RAISED.store(true, Ordering::Relaxed);
    }
    tracing::info!(
        step = now,
        was,
        used_mib = card.used >> 20,
        target_mib = card.target >> 20,
        short = card.short,
        "settings: max_tex_upgrades_per_frame follows the card's memory, 0 being the title's own (WOOL_TEX_UPGRADES=0 keeps it)"
    );
    true
}

fn raised(key: &str, written: Option<f64>, title: Option<f64>, keeps_title: bool, step: u8) -> Option<f64> {
    let step = f64::from(step);
    (key == KEY && !keeps_title && written.is_none() && title.is_some_and(|t| t < step)).then_some(step)
}

/// The cap in place of the title's own, for the step in force.
pub(super) fn floor(key: &str, written: Option<f64>, title: Option<f64>) -> Option<f64> {
    raised(key, written, title, keeps_title(), STEP.load(Ordering::Relaxed))
}

/// Whether the value found in the title's settings is a step of ours, not one the title chose.
pub(super) fn ours(key: &str, found: f64, title: Option<f64>) -> bool {
    RAISED.load(Ordering::Relaxed) && is_step(key, found, title)
}

fn is_step(key: &str, found: f64, title: Option<f64>) -> bool {
    key == KEY && [CALM, AMPLE].map(f64::from).contains(&found) && title.is_some_and(|t| t < found)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A calm card, in hundredths of a GiB.
    fn calm(dedicated: u64, used: u64, target: u64) -> Card {
        let bytes = |hundredths: u64| (hundredths << 30) / 100;
        Card { dedicated: bytes(dedicated), used: bytes(used), target: bytes(target), short: false }
    }

    /// The steps a card goes through as its use changes, from the title's own cap.
    fn steps(dedicated: u64, target: u64, used: &[u64]) -> Vec<u8> {
        let mut now = 0;
        used.iter()
            .map(|&used| {
                now = step(now, calm(dedicated, used, target));
                now
            })
            .collect()
    }

    #[test]
    fn an_8_gb_card_keeps_the_titles_cap_however_empty_it_is() {
        assert_eq!(steps(780, 680, &[0, 200, 500, 680, 0]), [0; 5]);
        assert_eq!(step(AMPLE, calm(780, 0, 680)), 0);
        assert_eq!(raised(KEY, None, Some(5.0), false, 0), None);
    }

    /// What DXGI reports on a 12 GB card: 11.7 GiB dedicated, a budget of about 11.
    #[test]
    fn a_12_gb_card_takes_10_while_calm_and_never_20() {
        assert_eq!(steps(1170, 1065, &[0, 700, 845, 860, 820, 800]), [10, 10, 10, 0, 0, 10]);
        assert_eq!(step(AMPLE, calm(1170, 0, 1065)), CALM);
        assert_eq!(raised(KEY, None, Some(5.0), false, CALM), Some(10.0));
    }

    #[test]
    fn a_16_gb_card_steps_down_as_room_shrinks_and_back_up_only_past_the_gap() {
        let used = [800, 1100, 1140, 1100, 1070, 1200, 1120, 1100, 1080, 1070];
        assert_eq!(steps(1570, 1453, &used), [20, 20, 10, 10, 20, 0, 0, 10, 10, 20]);
        // Past both limits at once: straight to the title's own.
        assert_eq!(steps(1570, 1453, &[800, 1300]), [20, 0]);
        assert_eq!(raised(KEY, None, Some(5.0), false, AMPLE), Some(20.0));
    }

    /// What a 16 GB card had in use in the city at 1440p, with every ray traced (2026-12-29).
    #[test]
    fn a_16_gb_card_in_the_city_has_the_higher_step() {
        let card = Card { dedicated: 16_048 << 20, used: 10_649 << 20, target: 14_799 << 20, short: false };
        assert_eq!([0, CALM, AMPLE].map(|was| step(was, card)), [AMPLE; 3]);
    }

    #[test]
    fn the_titles_own_cap_is_kept_only_where_it_is_asked_for() {
        for unset in [None, Some(""), Some("1"), Some("on")] {
            assert!(!keeps(unset), "{unset:?}");
        }
        for off in ["0", " OFF ", "false", "no"] {
            assert!(keeps(Some(off)), "{off}");
        }
    }

    #[test]
    fn pressure_or_an_unknown_target_gives_the_title_its_cap_back() {
        let roomy = calm(1570, 100, 1453);
        assert_eq!(step(AMPLE, roomy), AMPLE);
        assert_eq!(step(AMPLE, Card { short: true, ..roomy }), 0);
        assert_eq!(step(CALM, Card { short: true, ..calm(1170, 100, 1065) }), 0);
        assert_eq!(step(AMPLE, Card { used: 0, target: 0, ..roomy }), 0);
        assert_eq!(step(AMPLE, Card { dedicated: 0, ..roomy }), 0);
        // Over the target, as when a budget is cut under what is in use.
        assert_eq!(step(AMPLE, calm(1570, 1500, 1453)), 0);
    }

    #[test]
    fn the_tiers_start_at_11_and_15_gib() {
        let of = |dedicated: u64| step(0, Card { dedicated, used: 0, target: 10 << 30, short: false });
        assert_eq!([of((11 << 30) - 1), of(11 << 30)], [0, CALM]);
        assert_eq!([of((15 << 30) - 1), of(15 << 30)], [CALM, AMPLE]);
    }

    #[test]
    fn a_value_the_player_gave_and_the_titles_switch_always_win() {
        for written in [1.0, 5.0, 10.0, 40.0] {
            assert_eq!(raised(KEY, Some(written), Some(5.0), false, AMPLE), None, "{written}");
        }
        assert_eq!(raised(KEY, None, Some(5.0), true, AMPLE), None);
    }

    #[test]
    fn only_a_lower_cap_of_the_title_is_raised() {
        assert_eq!(raised("lod_scale", None, Some(5.0), false, AMPLE), None);
        assert_eq!(raised(KEY, None, None, false, AMPLE), None);
        assert_eq!(raised(KEY, None, Some(10.0), false, CALM), None);
        assert_eq!(raised(KEY, None, Some(10.0), false, AMPLE), Some(20.0));
        assert_eq!(raised(KEY, None, Some(40.0), false, AMPLE), None);
    }

    #[test]
    fn a_step_found_back_is_not_taken_for_the_titles_own() {
        assert!(is_step(KEY, 20.0, Some(5.0)) && is_step(KEY, 10.0, Some(5.0)));
        assert!(!is_step(KEY, 5.0, Some(5.0)) && !is_step(KEY, 2.0, Some(5.0)) && !is_step(KEY, 40.0, Some(5.0)));
        assert!(!is_step(KEY, 20.0, None) && !is_step(KEY, 20.0, Some(20.0)));
        assert!(!is_step("lod_scale", 20.0, Some(5.0)));
    }
}
