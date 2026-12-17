//! What the painted panels share, in the launcher's look: its colours, the smoke glass the
//! performance panels sit on, the gradient tile, and texts laid on a common baseline.

use super::canvas::{Canvas, Face};

pub(super) const INK: [u8; 3] = [0xFF, 0xF4, 0xFB];
pub(super) const INK_2: [u8; 3] = [0xE7, 0xD6, 0xF2];
pub(super) const DIM: [u8; 3] = [0xB9, 0xA3, 0xCF];
pub(super) const FAINT: [u8; 3] = [0x9A, 0x8A, 0xB0];
pub(super) const PINK: [u8; 3] = [0xF0, 0x6B, 0xC8];
pub(super) const VIOLET: [u8; 3] = [0x9B, 0x5C, 0xF6];
pub(super) const WARN: [u8; 3] = [0xFF, 0xB8, 0x6B];
pub(super) const BAD: [u8; 3] = [0xFF, 0x6B, 0x8B];
pub(super) const WHITE: [u8; 3] = [0xFF, 0xFF, 0xFF];

/// Rubik, unless the text needs Windows' Chinese, Japanese or Korean faces.
pub(super) fn face_for(text: &str) -> Face {
    if text.chars().any(|c| c as u32 >= 0x2E80) { Face::Ui } else { Face::Rubik }
}

pub(super) fn blend(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    std::array::from_fn(|i| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * t).round() as u8)
}

/// The violet to pink gradient at `t` (0 to 1).
pub(super) fn gradient(t: f32) -> [u8; 3] {
    blend(VIOLET, PINK, t.clamp(0.0, 1.0))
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

/// The smoke glass under a panel: its soft shadow, the glass in the menu's colour, its edges.
pub(super) fn glass(c: &mut Canvas, (x, y, w, h): (f32, f32, f32, f32), r: f32, k: f32) {
    let (colour, alpha) = crate::overlay::panels::glass();
    c.shadow((x + 3.0 * k, y + 7.0 * k, w - 6.0 * k, h - 6.0 * k), r, 12.0 * k, [0, 0, 0], 0.5 * alpha);
    c.rounded((x, y, w, h), r, |_, _| (colour, alpha));
    c.glass_edges((x, y, w, h), r, k);
}

/// The panels' gradient tile, `size` across at (`x`, `y`) with corners of `r`, and a pulse on it.
pub(super) fn pulse_tile(c: &mut Canvas, (x, y): (f32, f32), size: f32, r: f32, k: f32) {
    c.shadow((x, y + 3.0 * k, size, size), r, 10.0 * k, PINK, 0.35);
    c.rounded((x, y, size, size), r, |fx, fy| (gradient((fx + fy) / 2.0), 1.0));
    // Tabler's "activity", on its 24-unit grid.
    let u = size * 0.56 / 24.0;
    let (ox, oy) = (x + (size - 24.0 * u) / 2.0, y + (size - 24.0 * u) / 2.0);
    let at = |px: f32, py: f32| (ox + px * u, oy + py * u);
    let points = [at(3.0, 12.0), at(7.0, 12.0), at(10.0, 20.0), at(14.0, 4.0), at(17.0, 12.0), at(21.0, 12.0)];
    let lines: Vec<_> = points.windows(2).map(|p| (p[0], p[1])).collect();
    c.strokes(&lines, 2.4 * u, WHITE);
}

/// Texts that share a baseline: each placed by where its letters stand.
pub(super) struct Line {
    /// The baseline's height on the canvas.
    pub base: f32,
}

impl Line {
    /// How far a face's cell top is above its baseline, as a share of the size.
    const ASCENT: f32 = 0.935;

    /// `text` at `x` on the line; returns its width.
    #[allow(clippy::too_many_arguments)]
    pub fn put(&self, c: &mut Canvas, x: f32, size: f32, weight: i32, colour: [u8; 3], text: &str) -> f32 {
        c.label(face_for(text), x, self.base - size * Self::ASCENT, size, weight, colour, text)
    }

    /// `text` ending at `right`; returns where it begins.
    pub fn put_right(&self, c: &mut Canvas, right: f32, size: f32, weight: i32, colour: [u8; 3], text: &str) -> f32 {
        let x = right - Canvas::measure(face_for(text), size, weight, text);
        self.put(c, x, size, weight, colour, text);
        x
    }
}

/// How wide [`Line::put`] draws `text`.
pub(super) fn width(size: f32, weight: i32, text: &str) -> f32 {
    Canvas::measure(face_for(text), size, weight, text)
}

/// Frame times (milliseconds, oldest first) as a line through a box whose top is the longer of
/// the longest and `floor` (given back): each point's x, y and whether its frame is a hitch (half
/// again as long as the median).
pub(super) fn trace(times: &[f32], (x, y, w, h): (f32, f32, f32, f32), floor: f32) -> (Vec<(f32, f32, bool)>, f32) {
    if times.len() < 2 {
        return (Vec::new(), floor);
    }
    let mut sorted = times.to_vec();
    sorted.sort_by(f32::total_cmp);
    let median = sorted[sorted.len() / 2];
    let top = sorted[sorted.len() - 1].max(floor).max(0.001);
    let step = w / (times.len() - 1) as f32;
    let points = times
        .iter()
        .enumerate()
        .map(|(i, &ms)| (x + i as f32 * step, y + h * (1.0 - (ms / top).clamp(0.0, 1.0)), ms > 1.5 * median))
        .collect();
    (points, top)
}

/// [`trace`]'s line drawn: the area under it down to `bottom` fading from the line's top, the
/// line in the gradient, hitches in red, and a dot at the newest frame.
pub(super) fn draw_trace(c: &mut Canvas, points: &[(f32, f32, bool)], bottom: f32, width: f32, fill: f32) {
    if points.len() < 2 {
        return;
    }
    let line: Vec<(f32, f32)> = points.iter().map(|p| (p.0, p.1)).collect();
    let top = line.iter().map(|p| p.1).fold(bottom, f32::min);
    c.under(&line, top, bottom, |t| (blend(PINK, VIOLET, t), fill * (1.0 - t)));
    let (x0, x1) = (points[0].0, points[points.len() - 1].0);
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let colour = if a.2 || b.2 { BAD } else { gradient(((a.0 + b.0) / 2.0 - x0) / (x1 - x0).max(1.0)) };
        c.strokes(&[((a.0, a.1), (b.0, b.1))], width, colour);
    }
    let last = points[points.len() - 1];
    let r = width * 1.45;
    c.rounded((last.0 - r, last.1 - r, 2.0 * r, 2.0 * r), r, |_, _| (WHITE, 1.0));
}
