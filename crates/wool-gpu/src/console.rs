//! Which console the title runs on. Titles pick settings (resolution,
//! memory budgets) by it, so the user chooses; Series X unless told.

use std::sync::atomic::{AtomicU8, Ordering};

const GIB: usize = 1 << 30;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Console {
    #[default]
    SeriesX,
    SeriesS,
    /// The title's own preset for the PS5 Pro on the Series X: the title
    /// sees a Series X in everything (device type, memory, name), and only
    /// the graphics preset it loads is the other one (`apps/wool`
    /// `hooks.rs` `ps5_pro_preset`).
    Ps5Pro,
}

/// The card memory (MB, as the card says) the [`Console::Ps5Pro`] profile
/// is warned about below: a card sold with 16 GB says a little less than
/// 16,384. `apps/wool-launcher` `detect.rs` has the same figure.
pub const PS5_PRO_CARD_MB: usize = 15_000;

impl Console {
    /// Every console, in the order a menu lists them.
    pub const ALL: [Console; 3] = [Console::SeriesX, Console::SeriesS, Console::Ps5Pro];

    /// The model the title sees.
    pub const fn seen(self) -> Console {
        match self {
            Console::SeriesX | Console::Ps5Pro => Console::SeriesX,
            Console::SeriesS => Console::SeriesS,
        }
    }

    /// The word for it on the command line and in the settings files.
    pub const fn key(self) -> &'static str {
        match self {
            Console::SeriesX => "series-x",
            Console::SeriesS => "series-s",
            Console::Ps5Pro => "ps5-pro",
        }
    }

    /// The console of a word [`Self::key`] gives.
    pub fn of_key(key: &str) -> Option<Console> {
        Console::ALL.into_iter().find(|c| c.key().eq_ignore_ascii_case(key))
    }

    /// Title memory in bytes: (GPU-optimal, standard). Series X in the
    /// advanced configuration; Series S has one range, counted as standard
    /// (7,776 MiB, the published console-mode figure).
    // shortcut: later system updates gave Series S titles more (amount not
    // published here); the title sizes nothing from this figure
    // (it goes by the device type), so update it if a title does.
    pub const fn title_memory(self) -> (usize, usize) {
        match self.seen() {
            Console::SeriesX | Console::Ps5Pro => (10 * GIB, 7 * GIB / 2),
            Console::SeriesS => (0, 7_776 << 20),
        }
    }

    /// Its name in logs; the title is told [`Self::seen`]'s.
    pub const fn name(self) -> &'static str {
        match self {
            Console::SeriesX => "Xbox Series X",
            Console::SeriesS => "Xbox Series S",
            Console::Ps5Pro => "PS5 Pro",
        }
    }
}

/// The console's place in [`Console::ALL`].
static CURRENT: AtomicU8 = AtomicU8::new(0);

/// Set before the title starts.
pub fn set(console: Console) {
    let at = Console::ALL.iter().position(|&c| c == console).unwrap_or(0);
    CURRENT.store(at as u8, Ordering::Relaxed);
}

pub fn current() -> Console {
    Console::ALL[usize::from(CURRENT.load(Ordering::Relaxed))]
}

#[cfg(test)]
mod tests {
    use super::Console;

    #[test]
    fn the_ps5_pro_is_a_series_x_to_the_title() {
        assert_eq!(Console::Ps5Pro.seen(), Console::SeriesX);
        assert_eq!(Console::Ps5Pro.seen().name(), "Xbox Series X");
        assert_eq!(Console::Ps5Pro.title_memory(), Console::SeriesX.title_memory());
        assert_eq!(Console::SeriesX.seen(), Console::SeriesX);
        assert_eq!(Console::SeriesS.seen(), Console::SeriesS);
        assert_eq!(Console::SeriesS.title_memory(), (0, 7_776 << 20));
    }

    #[test]
    fn each_console_has_a_word_that_names_it() {
        for c in Console::ALL {
            assert_eq!(Console::of_key(c.key()), Some(c));
        }
        assert_eq!(Console::of_key("PS5-Pro"), Some(Console::Ps5Pro));
        assert_eq!(Console::of_key("auto"), None);
    }
}
