//! The rate alone: the frame rate and "FPS" in the panels' corner, with no glass, edged in a soft
//! dark so that it reads over any scene. With frame generation on, the screen's rate, marked FG.

use super::super::panels;
use super::canvas::Canvas;
use super::paint::Snapshot;
use super::style::{self, INK, INK_2, Line, WARN};

/// The layout is drawn for a screen this many pixels high and scaled to the screen's own.
const REF_H: f32 = 1080.0;
/// Room around the figures for their dark edge, and from the screen's sides.
const ROOM: f32 = 14.0;
/// The figure's size and the word's.
const BIG: f32 = 28.0;
const SMALL: f32 = 13.0;
/// How dark the edge is.
const EDGE: f32 = 0.55;

/// The rate for a screen `height` pixels high, premultiplied.
pub(super) fn paint(s: &Snapshot, height: u32) -> Canvas {
    let k = (height as f32 / REF_H).max(0.5) * panels::scale();
    let rate = if s.counted || s.fps > 0.0 { format!("{:.0}", s.shown_fps()) } else { "--".into() };
    let word = if s.generating().is_some() { "FPS FG" } else { "FPS" };
    let gap = 5.0;
    let w = style::width(BIG, 700, &rate) + gap + style::width(SMALL, 700, word);
    let mut c = Canvas::new(((w + 2.0 * ROOM) * k).ceil() as u32, ((BIG + 2.0 * ROOM) * k).ceil() as u32);
    c.k = k;
    let line = Line { base: (ROOM + BIG * 0.78) * k };
    let put = |c: &mut Canvas, dx: f32, dy: f32, colours: ([u8; 3], [u8; 3])| {
        let at = ROOM * k + dx;
        let shifted = Line { base: line.base + dy };
        let x = at + shifted.put(c, at, BIG * k, 700, colours.0, &rate) + gap * k;
        shifted.put(c, x, SMALL * k, 700, colours.1, word);
    };
    // The edge: the figures in black around themselves, then all of it made see-through.
    let r = 1.6 * k;
    for (dx, dy) in [(-r, 0.0), (r, 0.0), (0.0, -r), (0.0, r), (-r, -r), (r, -r), (-r, r), (r, r), (0.0, 2.0 * r)] {
        put(&mut c, dx, dy, ([0; 3], [0; 3]));
    }
    for p in c.px.chunks_exact_mut(4) {
        p[3] = (f32::from(p[3]) * EDGE).round() as u8;
    }
    put(&mut c, 0.0, 0.0, (if s.dip { WARN } else { INK }, INK_2));
    c
}
