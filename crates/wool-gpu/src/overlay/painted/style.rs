//! What the performance panels share: their colours, the ground they sit on, the fading
//! dividers, the frame-time bars, and texts in Inter laid on a common baseline.

use super::canvas::{Canvas, Face};

/// White at a strength: the panels' inks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Ink(pub [u8; 3], pub f32);

pub(super) const WHITE: [u8; 3] = [0xFF, 0xFF, 0xFF];
/// Figures.
pub(super) const INK: Ink = Ink(WHITE, 1.0);
/// The small panel's figures.
pub(super) const INK_2: Ink = Ink(WHITE, 0.86);
/// Row labels.
pub(super) const DIM: Ink = Ink(WHITE, 0.56);
/// Units, small labels, the 30 and 60 lines' figures.
pub(super) const FAINT: Ink = Ink(WHITE, 0.36);
/// The gradients' start and end.
pub(super) const WARM: [u8; 3] = [0xFF, 0x9A, 0x4A];
pub(super) const PINK: [u8; 3] = [0xFF, 0x4F, 0x86];
/// The card's busy gauge's end.
pub(super) const LILAC: [u8; 3] = [0xC3, 0x8B, 0xFF];
/// The memory gauge's start, and frame generation.
pub(super) const GOLD: [u8; 3] = [0xFF, 0xD2, 0x7A];
/// Compiling, a dip, memory over its target.
pub(super) const WARN: [u8; 3] = [0xFF, 0xB8, 0x6B];
/// Hitches, and memory over its target's end.
pub(super) const BAD: [u8; 3] = [0xFF, 0x5F, 0x6D];
/// The dividers' strength at their middle.
const RULE: f32 = 0.12;

/// Inter, unless the text needs Windows' Chinese, Japanese or Korean faces.
pub(super) fn face_for(text: &str) -> Face {
    if text.chars().any(|c| c as u32 >= 0x2E80) { Face::Ui } else { Face::Inter }
}

pub(super) fn blend(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    std::array::from_fn(|i| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * t).round() as u8)
}

/// `23036` as `23,036`.
pub(super) fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// A text's look, in reference units: its size, weight and letter spacing (a share of the size).
#[derive(Clone, Copy)]
pub(super) struct Type(pub f32, pub i32, pub f32);

/// How wide `text` is in `t` at `k` pixels a unit, in pixels.
pub(super) fn width(t: Type, k: f32, text: &str) -> f32 {
    Canvas::measure_ex(face_for(text), (t.0 * k, t.1, t.2), text)
}

/// Texts that share a baseline: each placed by where its letters stand.
pub(super) struct Line {
    /// The baseline's height on the canvas.
    pub base: f32,
    /// Pixels a reference unit.
    pub k: f32,
}

impl Line {
    /// `text` in `t` and `ink` starting at `x`; returns its width in pixels.
    pub fn put(&self, c: &mut Canvas, x: f32, t: Type, ink: Ink, text: &str) -> f32 {
        let face = face_for(text);
        let size = t.0 * self.k;
        c.label_ex(face, (x, self.base - size * face.ascent()), (size, t.1, t.2), (ink.0, ink.1), text)
    }

    /// `text` ending at `right`; returns where it begins.
    pub fn put_right(&self, c: &mut Canvas, right: f32, t: Type, ink: Ink, text: &str) -> f32 {
        let x = right - width(t, self.k, text);
        self.put(c, x, t, ink, text);
        x
    }

    /// `text` centred on `middle`.
    pub fn put_centred(&self, c: &mut Canvas, middle: f32, t: Type, ink: Ink, text: &str) {
        let x = middle - width(t, self.k, text) / 2.0;
        self.put(c, x, t, ink, text);
    }
}

/// The room the overlay leaves between a corner panel's picture and the screen's sides
/// (`overlay.rs`), and where the panel itself goes: 24 pixels in at 1080.
fn edge_room(height: u32) -> f32 {
    let margin = (14 * height).div_ceil(941) as f32;
    (24.0 * height as f32 / 1080.0 - margin).max(0.0)
}

/// A picture for a panel `w` by `h` pixels with `room` pixels around it for its shadow, but no
/// more than [`edge_room`] on the sides towards the screen's corner, so that the panel stands 24
/// pixels in at 1080; its `panel` says where the panel is.
pub(super) fn frame(w: f32, h: f32, room: f32, height: u32) -> Canvas {
    let (right, bottom) = crate::overlay::panels::sides();
    let edge = edge_room(height).min(room);
    let (l, r) = if right { (room, edge) } else { (edge, room) };
    let (t, b) = if bottom { (room, edge) } else { (edge, room) };
    let mut c = Canvas::new((l + w + r).ceil() as u32, (t + h + b).ceil() as u32);
    c.panel = (l, t, w, h);
    c
}

/// Fades what is drawn in the room around the panel towards the picture's sides where that room
/// was cut short ([`frame`]): the shadow ends softly there, not at a line.
fn soften_cut_sides(c: &mut Canvas, room: f32) {
    let (x, y, w, h) = c.panel;
    let (cw, ch) = (c.w, c.h);
    let cuts = [x, y, cw as f32 - x - w, ch as f32 - y - h];
    if cuts.iter().all(|&cut| cut >= room - 0.5) {
        return;
    }
    for py in 0..ch {
        for px in 0..cw {
            let (fx, fy) = (px as f32 + 0.5, py as f32 + 0.5);
            let mut keep = 1.0f32;
            for (cut, from_side) in cuts.into_iter().zip([fx, fy, cw as f32 - fx, ch as f32 - fy]) {
                if cut < room - 0.5 && from_side < cut {
                    keep = keep.min(from_side / cut.max(1.0));
                }
            }
            if keep < 1.0 {
                let i = ((py * cw + px) * 4) as usize;
                for n in 0..4 {
                    c.px[i + n] = (f32::from(c.px[i + n]) * keep).round() as u8;
                }
            }
        }
    }
}

/// The ground under a panel at `rect`: a soft shadow (softened where its room is cut, `room`
/// pixels being the whole), the menu's colour at the shade's strength with a faint light at its
/// top, a hairline all round and a light along the top edge.
pub(super) fn ground(c: &mut Canvas, (x, y, w, h): (f32, f32, f32, f32), r: f32, k: f32, room: f32) {
    let (colour, alpha) = crate::overlay::panels::glass();
    // CSS's `0 10px 28px -6px` black at 55%.
    let spread = 6.0 * k;
    c.shadow((x + spread, y + 10.0 * k + spread, w - 2.0 * spread, h - 2.0 * spread), (r - spread).max(0.0), 28.0 * k, [0, 0, 0], 0.43);
    soften_cut_sides(c, room);
    c.rounded((x, y, w, h), r, |_, _| (colour, alpha));
    c.rounded((x, y, w, h), r, |_, fy| (WHITE, 0.045 * (1.0 - fy / 0.38).max(0.0)));
    c.hairline((x, y, w, h), r, k, (0.07, 0.10));
}

/// A level divider `w` long at (`x`, `y`), one unit high, fading out at both ends.
pub(super) fn rule(c: &mut Canvas, (x, y): (f32, f32), w: f32, k: f32) {
    c.rounded((x, y, w, k), 0.0, |fx, _| (WHITE, RULE * (1.0 - (2.0 * fx - 1.0).abs())));
}

/// An upright divider `h` high at (`x`, `y`), one unit wide, fading out at both ends to `peak`
/// at its middle.
pub(super) fn upright(c: &mut Canvas, (x, y): (f32, f32), h: f32, k: f32, peak: f32) {
    c.rounded((x, y, k, h), 0.0, |_, fy| (WHITE, peak * (1.0 - (2.0 * fy - 1.0).abs())));
}

/// The dividers' strength, for an upright one like the rows'.
pub(super) const RULE_PEAK: f32 = RULE;

/// The frame-time bars: the last `count` of `times` (milliseconds, oldest first), one rounded
/// bar each standing in the box, the newest on the right; a bar's height is its time against the
/// top (the longer of `floor` and 1.12 times the longest), the oldest fade, and a hitch (half
/// again as long as the median) is red. With `lines`, dashed lines at 30 and 60 fps go under the
/// bars; their heights are given back.
pub(super) fn bars(c: &mut Canvas, times: &[f32], (x, y, w, h): (f32, f32, f32, f32), count: usize, floor: f32, lines: bool) -> Vec<(f32, f32)> {
    let list = &times[times.len().saturating_sub(count)..];
    if list.is_empty() {
        return Vec::new();
    }
    let k = c.k;
    let longest = list.iter().copied().fold(0.0f32, f32::max);
    let top = floor.max(1.12 * longest).max(0.001);
    let mut sorted = list.to_vec();
    sorted.sort_by(f32::total_cmp);
    let median = sorted[sorted.len() / 2];
    let mut at = Vec::new();
    if lines {
        for fps in [30.0f32, 60.0] {
            let ly = y + h * (1.0 - 1000.0 / fps / top);
            if ly > y {
                // Dashes of two units every six, fading to white at 18% in the middle.
                let mut dx = 0.0;
                while dx < w {
                    let seg = (2.0 * k).min(w - dx);
                    let mid = (dx + seg / 2.0) / w;
                    c.rounded((x + dx, ly - k / 2.0, seg, k), 0.0, |_, _| (WHITE, 0.18 * (1.0 - (2.0 * mid - 1.0).abs())));
                    dx += 6.0 * k;
                }
                at.push((fps, ly));
            }
        }
    }
    let slot = w / list.len() as f32;
    let bw = (slot * 0.62).max(1.2 * k);
    for (i, &ms) in list.iter().enumerate() {
        let bh = (h * (ms / top).min(1.0)).max(1.5 * k);
        let bx = x + i as f32 * slot + (slot - bw) / 2.0;
        let newest = i + 1 == list.len();
        let fade = if newest { 1.0 } else { 0.9 * (0.25 + 0.75 * ((i + 1) as f32 / list.len() as f32).powf(0.8)) };
        if ms > 1.5 * median {
            c.rounded((bx, y + h - bh, bw, bh), bw / 2.0, |_, _| (BAD, fade));
        } else {
            c.rounded((bx, y + h - bh, bw, bh), bw / 2.0, |_, fy| (blend(PINK, WARM, fy), fade));
        }
    }
    at
}
