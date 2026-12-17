//! `F1` pauses the title (`WOOL_F1_PAUSE`; on unless `0`, `off`, `false`
//! or `no`): with the settings menu open the world goes on, so its opening
//! presses Start for the title, which opens its own pause menu under ours
//! (our menu's picture covers it), and its closing presses Start again.
//!
//! Each press is told by the title's clocks (`crate::gameclock::steps`):
//! the world's takes no step while the title is paused, the interface's
//! one every frame. Start is pressed at the opening only if the world ran
//! for [`WATCH`] (not on a loading screen, nor with the title's own menu
//! already open); the title counts as paused by us only if the world then
//! stood still while frames went on; at the closing Start is pressed only
//! then, and only if the world still stands, and B once more if it does
//! not run after it. Anything else is left as it is, with a line in the
//! log. A title of another build (its clock step elsewhere) is never pressed.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::{B, MENU};

/// How long the world is watched at an opening or closing.
const WATCH: Duration = Duration::from_millis(150);
/// How long a press is held (three frames at 30 a second).
const HOLD: Duration = Duration::from_millis(100);
/// After a press: when the world's steps are noted, and when compared.
const SETTLE: Duration = Duration::from_millis(250);
const CHECK: Duration = Duration::from_millis(500);
/// A check with no frame in it this long gives up.
const GIVE_UP: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    /// The menu closed, nothing of ours pending.
    Idle,
    /// The menu open with the title not paused by us: nothing to undo.
    Left,
    /// The menu open and the title paused by our press.
    Paused,
    /// At the opening (`closing` false) or closing: the world's and the
    /// interface's steps at `since`.
    Watch { since: Instant, world: u32, frames: u32, closing: bool },
    /// `button` held for the title until `until`.
    Press { until: Instant, button: u32, closing: bool },
    /// After a press: the steps noted at [`SETTLE`], compared at [`CHECK`].
    Check { since: Instant, mark: Option<(u32, u32)>, button: u32, closing: bool },
}

struct Pause {
    phase: Phase,
}

impl Pause {
    /// The buttons to add to the title's pads this poll, with the menu
    /// `open` and the clocks' `steps` (world, interface) now.
    fn step(&mut self, open: bool, now: Instant, steps: Option<(u32, u32)>) -> u32 {
        let Some((world, frames)) = steps else {
            self.phase = Phase::Idle;
            return 0;
        };
        match self.phase {
            Phase::Idle if open => self.phase = Phase::Watch { since: now, world, frames, closing: false },
            Phase::Idle => {}
            Phase::Left if !open => self.phase = Phase::Idle,
            Phase::Left => {}
            Phase::Paused if !open => self.phase = Phase::Watch { since: now, world, frames, closing: true },
            Phase::Paused => {}
            Phase::Watch { closing: false, .. } if !open => self.phase = Phase::Idle,
            Phase::Watch { closing: true, .. } if open => self.phase = Phase::Paused,
            Phase::Watch { since, world: was, frames: frames_then, closing } => {
                if now.duration_since(since) < WATCH || frames == frames_then {
                    return 0;
                }
                let runs = world != was;
                self.phase = match (closing, runs) {
                    (false, true) => {
                        tracing::info!("F1 pause: the world runs; Start pressed for the title (WOOL_F1_PAUSE=0 to leave it running)");
                        Phase::Press { until: now + HOLD, button: MENU, closing }
                    }
                    (false, false) => {
                        tracing::info!("F1 pause: the world stood still already (a loading screen or the title's own menu); nothing pressed");
                        Phase::Left
                    }
                    (true, false) => Phase::Press { until: now + HOLD, button: MENU, closing },
                    (true, true) => {
                        tracing::info!("F1 pause: the world ran again before our Start; nothing pressed");
                        Phase::Idle
                    }
                };
            }
            Phase::Press { until, button, closing } => {
                if now < until {
                    return button;
                }
                self.phase = Phase::Check { since: now, mark: None, button, closing };
            }
            Phase::Check { since, mark: None, button, closing } => {
                if now.duration_since(since) >= SETTLE {
                    self.phase = Phase::Check { since, mark: Some((world, frames)), button, closing };
                }
            }
            Phase::Check { since, mark: Some((was, frames_then)), button, closing } => {
                let waited = now.duration_since(since);
                if waited < CHECK || frames == frames_then {
                    if waited >= GIVE_UP {
                        tracing::warn!("F1 pause: no frame to tell the title's state by; left as it is");
                        self.phase = if open { Phase::Left } else { Phase::Idle };
                    }
                    return 0;
                }
                let runs = world != was;
                let name = if button == MENU { "Start" } else { "B" };
                self.phase = match (closing, runs) {
                    (false, false) => {
                        tracing::info!("F1 pause: the title paused");
                        Phase::Paused
                    }
                    (false, true) => {
                        tracing::warn!("F1 pause: Start did not pause the title (a scene that takes no pause?); left as it is");
                        if open { Phase::Left } else { Phase::Idle }
                    }
                    (true, true) => {
                        tracing::info!("F1 pause: the title runs again ({name})");
                        Phase::Idle
                    }
                    (true, false) if button == MENU => {
                        tracing::info!("F1 pause: Start did not close the title's menu; B pressed");
                        Phase::Press { until: now + HOLD, button: B, closing }
                    }
                    (true, false) => {
                        tracing::warn!("F1 pause: the title stays paused after Start and B; its menu is left to the player");
                        Phase::Idle
                    }
                };
            }
        }
        0
    }
}

fn on(value: Option<&str>) -> bool {
    value
        .map(str::trim)
        .is_none_or(|v| !matches!(v.to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no"))
}

/// The buttons the title gets this poll beside the player's, with the
/// settings menu `open`.
pub(super) fn buttons(open: bool) -> u32 {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    static PAUSE: Mutex<Pause> = Mutex::new(Pause { phase: Phase::Idle });
    if !*ON.get_or_init(|| on(std::env::var("WOOL_F1_PAUSE").ok().as_deref())) {
        return 0;
    }
    let mut pause = PAUSE.lock().unwrap_or_else(|e| e.into_inner());
    if !open && pause.phase == Phase::Idle {
        return 0;
    }
    pause.step(open, Instant::now(), crate::gameclock::steps())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Polls every 8 ms for `ms`, the world stepping if `runs`; the
    /// buttons asked for at each poll, and the clocks after.
    fn run(p: &mut Pause, t: &mut Instant, c: &mut (u32, u32), open: bool, runs: bool, ms: u64) -> Vec<u32> {
        let mut out = Vec::new();
        for _ in 0..ms / 8 {
            *t += Duration::from_millis(8);
            c.1 += 1;
            if runs {
                c.0 += 1;
            }
            out.push(p.step(open, *t, Some(*c)));
        }
        out
    }

    #[test]
    fn f1_pauses_a_running_world_and_lets_it_go() {
        let (mut p, mut t, mut c) = (Pause { phase: Phase::Idle }, Instant::now(), (0, 0));
        // Opening: the world runs, Start is held for about HOLD.
        let pressed = run(&mut p, &mut t, &mut c, true, true, 400);
        let held = pressed.iter().filter(|&&b| b == MENU).count();
        assert!((10..=14).contains(&held), "{held}");
        // The title paused: the world stands still.
        run(&mut p, &mut t, &mut c, true, false, 800);
        assert_eq!(p.phase, Phase::Paused);
        // Closing: still paused, Start again; the world runs after it.
        let pressed = run(&mut p, &mut t, &mut c, false, false, 300);
        assert!(pressed.contains(&MENU));
        run(&mut p, &mut t, &mut c, false, true, 800);
        assert_eq!(p.phase, Phase::Idle);
    }

    #[test]
    fn a_still_world_is_not_pressed_and_b_follows_a_start_that_did_not_close() {
        let (mut p, mut t, mut c) = (Pause { phase: Phase::Idle }, Instant::now(), (0, 0));
        // The world still at the opening: nothing, then nothing at the closing.
        let pressed = run(&mut p, &mut t, &mut c, true, false, 600);
        assert!(pressed.iter().all(|&b| b == 0));
        assert_eq!(p.phase, Phase::Left);
        let pressed = run(&mut p, &mut t, &mut c, false, false, 600);
        assert!(pressed.iter().all(|&b| b == 0));
        assert_eq!(p.phase, Phase::Idle);

        // Paused by us; Start at the closing leaves it paused: B once, then left.
        p.phase = Phase::Paused;
        let pressed = run(&mut p, &mut t, &mut c, false, false, 2000);
        assert!(pressed.contains(&MENU) && pressed.contains(&B));
        assert_eq!(p.phase, Phase::Idle);
    }

    #[test]
    fn the_switch() {
        assert!(on(None) && on(Some("1")) && on(Some(" ")));
        assert!(!on(Some("0")) && !on(Some("OFF")) && !on(Some("no")));
    }
}
