//! The small performance panel: a pill on the panels' ground with the frame rate, bars of the
//! last frames' times, then unless hidden the frame time and the 1 % low. With frame generation
//! on, the rate is the screen's (generated frames included) and a chip marks it with the factor
//! and the title's own rate; the frame time, the bars and the low stay the title's. While it
//! stands still, the reason goes last (`crate::fgstill`).

use super::super::panels::{self, Part};
use super::canvas::Canvas;
use super::paint::Snapshot;
use super::style::{self, DIM, FAINT, GOLD, INK, INK_2, Ink, Line, Type, WARN};

/// The frames the panels keep for their bars (the small one shows the last [`BARS`]).
pub(super) const TRACED: usize = 34;
/// The frames the bars are of.
const BARS: usize = 20;

/// The layout is drawn for a screen this many pixels high and scaled to the screen's own.
const REF_H: f32 = 1080.0;
/// How large the pill is drawn against that layout: kept small, out of the player's way.
const SIZE: f32 = 0.8;
/// Room around the pill for its shadow.
pub(super) const ROOM: f32 = 34.0;
/// The pill's height, its padding on the left and on the right, and the gap between its parts.
const HIGH: f32 = 46.0;
const PAD_LEFT: f32 = 20.0;
const PAD_RIGHT: f32 = 18.0;
const GAP: f32 = 12.0;
/// The bars' box.
const BARS_BOX: (f32, f32) = (84.0, 26.0);

/// The texts.
const RATE: Type = Type(26.0, 700, -0.02);
const FPS: Type = Type(10.5, 700, 0.14);
const VALUE: Type = Type(15.0, 600, 0.0);
const UNIT: Type = Type(11.0, 600, 0.0);
const LOW_MARK: Type = Type(11.0, 600, 0.04);
const CHIP: Type = Type(11.5, 700, 0.0);
const NOTE: Type = Type(12.0, 600, 0.0);

/// The pill for a screen `height` pixels high, premultiplied.
pub(super) fn paint(s: &Snapshot, height: u32) -> Canvas {
    paint_with(s, height, true)
}

/// The pill, on its ground or without it (its figures alone, as it opens into the card).
pub(super) fn paint_with(s: &Snapshot, height: u32, ground: bool) -> Canvas {
    let k = (height as f32 / REF_H).max(0.5) * SIZE * panels::scale();
    let rate = if s.counted || s.fps > 0.0 { format!("{:.0}", s.shown_fps()) } else { "--".into() };
    let detail = panels::shows(Part::SmallDetail);
    // With frame generation: the mark, and whether it generates now (else dimmed).
    let generated = s.generating().map(|now| (super::paint::mark(s.generation.0, s.fps), now));
    let ms = format!("{:.1}", s.frame_ms);
    let low = if s.counted { format!("{:.0}", s.low1_fps) } else { "--".into() };

    // The widths, in reference units, left to right.
    let units = |t: Type, text: &str| style::width(t, k, text) / k;
    let detail_w = units(VALUE, &ms) + 4.0 + units(UNIT, "ms") + GAP + units(LOW_MARK, "1%") + 4.0 + units(VALUE, &low);
    let chip_w = generated.as_ref().map(|(g, _)| 20.0 + units(CHIP, g));
    let mut wide = PAD_LEFT + units(RATE, &rate) + 5.0 + units(FPS, "FPS") + GAP + BARS_BOX.0;
    if detail {
        wide += GAP + 1.0 + GAP + detail_w;
    }
    if let Some(chip) = chip_w {
        wide += GAP + chip;
    }
    if let Some(why) = s.still {
        wide += GAP + units(NOTE, why.text());
    }
    wide += PAD_RIGHT;

    let mut c = style::frame(wide * k, HIGH * k, ROOM * k, height);
    c.k = k;
    let (x0, y0, pw, ph) = c.panel;
    if ground {
        style::ground(&mut c, (x0, y0, pw, ph), ph / 2.0, k, ROOM * k);
    }
    let line = |y: f32| Line { base: y0 + y * k, k };
    let mut x = x0 + PAD_LEFT * k;
    x += line(31.89).put(&mut c, x, RATE, if s.dip { Ink(WARN, 1.0) } else { INK }, &rate) + 5.0 * k;
    x += line(31.89).put(&mut c, x, FPS, DIM, "FPS") + GAP * k;
    style::bars(&mut c, &s.times, (x, y0 + 10.0 * k, BARS_BOX.0 * k, BARS_BOX.1 * k), BARS, 0.0, false);
    x += BARS_BOX.0 * k;
    if detail {
        x += GAP * k;
        style::upright(&mut c, (x, y0 + 13.0 * k), 20.0 * k, k, 0.20);
        x += (1.0 + GAP) * k;
        let text = line(28.13);
        x += text.put(&mut c, x, VALUE, INK_2, &ms) + 4.0 * k;
        x += text.put(&mut c, x, UNIT, FAINT, "ms") + GAP * k;
        x += text.put(&mut c, x, LOW_MARK, FAINT, "1%") + 4.0 * k;
        x += text.put(&mut c, x, VALUE, INK_2, &low);
    }
    if let (Some((g, now)), Some(chip)) = (generated, chip_w) {
        x += GAP * k;
        let ch = 24.0 * k;
        c.rounded((x, y0 + 11.0 * k, chip * k, ch), ch / 2.0, |_, _| (GOLD, if now { 0.14 } else { 0.07 }));
        line(27.18).put(&mut c, x + 10.0 * k, CHIP, if now { Ink(GOLD, 1.0) } else { FAINT }, &g);
        x += chip * k;
    }
    if let Some(why) = s.still {
        line(27.4).put(&mut c, x + GAP * k, NOTE, Ink(GOLD, 1.0), why.text());
    }
    c
}
