//! The rate alone: the frame rate and "FPS" in the panels' corner, with no ground, edged in black
//! and a soft dark shade so that it reads over any scene. With frame generation on, the screen's
//! rate, marked FG.

use super::super::panels;
use super::canvas::Canvas;
use super::paint::Snapshot;
use super::style::{Ink, Line, Type, WARN, WHITE};

/// The layout is drawn for a screen this many pixels high and scaled to the screen's own.
const REF_H: f32 = 1080.0;
/// How large it is drawn against that layout, as the other panels.
const SIZE: f32 = 0.8;
/// Room around the figures for their shade.
const ROOM: f32 = 16.0;
/// Its box's padding (the place it is in the corner), its height and the baseline in it.
const PAD: (f32, f32) = (6.0, 4.0);
const HIGH: f32 = 42.0;
const BASE: f32 = 33.0;
/// The texts.
const RATE: Type = Type(34.0, 800, -0.02);
const WORD: Type = Type(12.0, 800, 0.14);

/// The rate for a screen `height` pixels high, premultiplied.
pub(super) fn paint(s: &Snapshot, height: u32) -> Canvas {
    let k = (height as f32 / REF_H).max(0.5) * SIZE * panels::scale();
    let rate = if s.counted || s.fps > 0.0 { format!("{:.0}", s.shown_fps()) } else { "--".into() };
    let word = if s.generating().is_some() { "FPS FG" } else { "FPS" };
    let gap = 6.0 * k;
    let w = super::style::width(RATE, k, &rate) + gap + super::style::width(WORD, k, word) + 2.0 * PAD.0 * k;
    let mut c = super::style::frame(w, HIGH * k, ROOM * k, height);
    c.k = k;
    let (x0, y0, _, _) = c.panel;
    let put = |c: &mut Canvas, (dx, dy): (f32, f32), inks: (Ink, Ink)| {
        let line = Line { base: y0 + BASE * k + dy, k };
        let x = x0 + PAD.0 * k + dx;
        let x = x + line.put(c, x, RATE, inks.0, &rate) + gap;
        line.put(c, x, WORD, inks.1, word);
    };
    let black = Ink([0; 3], 1.0);
    // The soft shade: the figures in black, blurred, at 45%.
    let mut shade = Canvas::new(c.w, c.h);
    shade.k = k;
    put(&mut shade, (0.0, 0.0), (black, black));
    shade.blur(5.0 * k, 3);
    c.over(&shade, 0.45);
    // The edge: the figures in black a unit to each side, softened by a pixel, at 80%.
    let mut edge = Canvas::new(c.w, c.h);
    edge.k = k;
    for d in [(-k, 0.0), (k, 0.0), (0.0, -k), (0.0, k), (0.0, 0.0)] {
        put(&mut edge, d, (black, black));
    }
    edge.blur(1.0, 1);
    c.over(&edge, 0.8);
    put(&mut c, (0.0, 0.0), (Ink(if s.dip { WARN } else { WHITE }, 1.0), Ink(WHITE, 0.75)));
    c
}
