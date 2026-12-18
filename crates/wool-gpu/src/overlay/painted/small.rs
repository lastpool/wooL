//! The small performance panel: a smoke glass pill with the pulse tile, the frame rate, a line of
//! the last frames' times, then unless hidden the frame time and the 1 % low. With frame
//! generation on, the rate is the screen's (generated frames included) and a chip marks it with
//! the factor and the title's own rate; the frame time, the line and the low stay the title's.

use super::super::panels::{self, Part};
use super::canvas::Canvas;
use super::paint::Snapshot;
use super::style::{self, DIM, FAINT, INK, INK_2, Line, WARN};

/// The frames the line is of.
pub(super) const TRACED: usize = 34;

/// The layout is drawn for a screen this many pixels high and scaled to the screen's own.
const REF_H: f32 = 1080.0;
/// How large the pill is drawn against that layout: kept small, out of the player's way.
const SIZE: f32 = 0.85;
/// Room around the pill for its shadow.
pub(super) const ROOM: f32 = 12.0;
/// The pill's height.
const HIGH: f32 = 46.0;

/// The pill for a screen `height` pixels high, premultiplied.
pub(super) fn paint(s: &Snapshot, height: u32) -> Canvas {
    paint_with(s, height, true)
}

/// The pill, with its glass or without it (its figures alone, as it opens into the card).
pub(super) fn paint_with(s: &Snapshot, height: u32, glass: bool) -> Canvas {
    let k = (height as f32 / REF_H).max(0.5) * SIZE * panels::scale();
    let rate = if s.counted || s.fps > 0.0 { format!("{:.0}", s.shown_fps()) } else { "--".into() };
    let detail = panels::shows(Part::SmallDetail);
    // With frame generation: the mark, and whether it generates now (else dimmed).
    let generated = s.generating().map(|now| (super::paint::mark(s.generation.0, s.fps), now));

    // The widths, in reference units, left to right.
    let ms = format!("{:.1}", s.frame_ms);
    let low = if s.counted { format!("{:.0}", s.low1_fps) } else { "--".into() };
    let detail_w = style::width(15.0, 600, &ms) + 4.0 + style::width(12.0, 500, "ms") + 12.0
        + style::width(12.0, 500, "1%") + 4.0 + style::width(15.0, 600, &low);
    let chip_w = generated.as_ref().map(|(g, _)| 20.0 + style::width(12.0, 600, g));
    let mut w = 6.0 + 34.0 + 12.0 + style::width(26.0, 700, &rate) + 5.0 + style::width(11.0, 600, "FPS") + 12.0 + 84.0;
    if detail {
        w += 12.0 + 1.0 + 12.0 + detail_w;
    }
    if let Some(chip) = chip_w {
        w += 10.0 + chip;
    }
    w += 16.0;

    let room = ROOM * k;
    let mut c = Canvas::new(((w + 2.0 * ROOM) * k).ceil() as u32, ((HIGH + 2.0 * ROOM) * k).ceil() as u32);
    c.k = k;
    let (x0, y0) = (room, room);
    if glass {
        style::glass(&mut c, (x0, y0, w * k, HIGH * k), HIGH * k / 2.0, k);
    }
    style::pulse_tile(&mut c, (x0 + 6.0 * k, y0 + 6.0 * k), 34.0 * k, 17.0 * k, k);

    let mid = y0 + HIGH * k / 2.0;
    let big = Line { base: mid + 9.0 * k };
    let small = Line { base: mid + 5.5 * k };
    let mut x = x0 + 52.0 * k;
    x += big.put(&mut c, x, 26.0 * k, 700, if s.dip { WARN } else { INK }, &rate) + 5.0 * k;
    x += big.put(&mut c, x, 11.0 * k, 600, DIM, "FPS") + 12.0 * k;
    let (tw, th) = (84.0 * k, 26.0 * k);
    let (points, _) = style::trace(&s.times, (x + 2.0 * k, mid - th / 2.0, tw - 5.0 * k, th), 0.0);
    style::draw_trace(&mut c, &points, mid + th / 2.0, 1.8 * k, 0.3);
    x += tw;
    if detail {
        x += 12.0 * k;
        c.rounded((x, mid - 10.0 * k, k, 20.0 * k), 0.0, |_, _| ([0xFF, 0xFF, 0xFF], 0.14));
        x += 13.0 * k;
        x += small.put(&mut c, x, 15.0 * k, 600, INK_2, &ms) + 4.0 * k;
        x += small.put(&mut c, x, 12.0 * k, 500, FAINT, "ms") + 12.0 * k;
        x += small.put(&mut c, x, 12.0 * k, 500, FAINT, "1%") + 4.0 * k;
        x += small.put(&mut c, x, 15.0 * k, 600, INK_2, &low);
    }
    if let (Some((g, now)), Some(chip)) = (generated, chip_w) {
        x += 10.0 * k;
        let ch = 24.0 * k;
        c.rounded((x, mid - ch / 2.0, chip * k, ch), ch / 2.0, |_, _| (style::VIOLET, if now { 0.22 } else { 0.10 }));
        small.put(&mut c, x + 10.0 * k, 12.0 * k, 600, if now { [0xD9, 0xC4, 0xFF] } else { FAINT }, &g);
    }
    c
}
