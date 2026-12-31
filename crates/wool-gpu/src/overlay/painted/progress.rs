//! The shaders' progress at the top of the picture, in the launcher's look: a card while the
//! title waits for them (its menu held, or its world's loading), with what is done, how much
//! and how long is left; a small pill for a few new ones made during play.

use super::canvas::{Canvas, Face};
use super::style::{blend, grouped};

/// The launcher's colours, which this card keeps (the performance panels have their own).
pub(super) const INK: [u8; 3] = [0xFF, 0xF4, 0xFB];
pub(super) const DIM: [u8; 3] = [0xB9, 0xA3, 0xCF];
pub(super) const PINK: [u8; 3] = [0xF0, 0x6B, 0xC8];
const VIOLET: [u8; 3] = [0x9B, 0x5C, 0xF6];

/// Rubik, the launcher's face, unless the text needs Windows' Chinese, Japanese or Korean faces.
pub(super) fn face_for(text: &str) -> Face {
    if text.chars().any(|c| c as u32 >= 0x2E80) { Face::Ui } else { Face::Rubik }
}

/// What the panel shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Progress {
    pub made: u64,
    pub of: u64,
    /// Seconds left, once the pace is known.
    pub left: Option<u64>,
    /// The title waits for them (the card); else it plays on (the pill).
    pub waiting: bool,
}

/// The layout is drawn for a screen this many pixels high and scaled to the screen's own.
pub(super) const REF_H: f32 = 1080.0;
/// Room around the panel for its shadow.
pub(super) const ROOM: f32 = 28.0;
/// The panels' size against the layout's units: about three quarters, so they cover less of
/// the picture.
pub(super) const SIZE: f32 = 0.77;

/// The launcher's card glass, top to bottom: a violet dark, then near black
/// (`rgb(26 10 34/.62), rgb(8 4 14/.76) 50%, rgb(3 1 6/.92)`).
const GLASS: [([u8; 3], f32); 3] = [([26, 10, 34], 0.62), ([8, 4, 14], 0.76), ([3, 1, 6], 0.92)];

/// The panel for a screen `height` pixels high, premultiplied.
pub(crate) fn paint(p: &Progress, height: u32) -> Canvas {
    let k = (height as f32 / REF_H).max(0.5) * SIZE;
    if p.waiting { card(p, k) } else { pill(p, k) }
}

/// The time left, in minutes from a minute on.
fn left_text(secs: u64) -> String {
    if secs >= 60 {
        wool_core::i18n::format("overlay.shaders_min_left", &[&secs.div_ceil(60)])
    } else {
        wool_core::i18n::format("overlay.shaders_sec_left", &[&secs.max(1)])
    }
}

/// The download arrow on the gradient tile, `size` across at (`x`, `y`), round (`r`).
fn tile(c: &mut Canvas, (x, y): (f32, f32), size: f32, r: f32, k: f32) {
    c.shadow((x, y + 4.0 * k, size, size), r, 14.0 * k, PINK, 0.32);
    c.rounded((x, y, size, size), r, |fx, fy| (blend(VIOLET, PINK, (fx + fy) / 2.0), 1.0));
    // Tabler's "download", drawn on its 24-unit grid.
    let u = size * 0.55 / 24.0;
    let (ox, oy) = (x + (size - 24.0 * u) / 2.0, y + (size - 24.0 * u) / 2.0);
    let at = |px: f32, py: f32| (ox + px * u, oy + py * u);
    let mut lines = vec![(at(4.0, 17.0), at(4.0, 19.0)), (at(6.0, 21.0), at(18.0, 21.0)), (at(20.0, 19.0), at(20.0, 17.0))];
    // The tray's corners, a quarter circle of radius 2 each.
    for (cx, cy, from) in [(6.0f32, 19.0f32, 180.0f32), (18.0, 19.0, 90.0)] {
        for step in 0..6 {
            let (a, b) = ((from - step as f32 * 15.0).to_radians(), (from - (step + 1) as f32 * 15.0).to_radians());
            lines.push((at(cx + 2.0 * a.cos(), cy + 2.0 * a.sin()), at(cx + 2.0 * b.cos(), cy + 2.0 * b.sin())));
        }
    }
    lines.extend([(at(7.0, 11.0), at(12.0, 16.0)), (at(12.0, 16.0), at(17.0, 11.0)), (at(12.0, 4.0), at(12.0, 16.0))]);
    c.strokes(&lines, 2.0 * u, [0xFF, 0xFF, 0xFF]);
}

/// The bar: a dim track, the part done in the gradient.
fn bar(c: &mut Canvas, (x, y, w, h): (f32, f32, f32, f32), done: f32) {
    c.rounded((x, y, w, h), h / 2.0, |_, _| ([0xFF, 0xFF, 0xFF], 0.12));
    let fill = (w * done.clamp(0.0, 1.0)).max(if done > 0.0 { h } else { 0.0 });
    if fill > 0.0 {
        c.rounded((x, y, fill, h), h / 2.0, |fx, _| (blend(VIOLET, PINK, fx), 1.0));
    }
}

/// The glass at `fy` (0 at the top, 1 at the bottom).
fn glass(fy: f32) -> ([u8; 3], f32) {
    let (a, b, t) = if fy < 0.5 { (GLASS[0], GLASS[1], fy * 2.0) } else { (GLASS[1], GLASS[2], fy * 2.0 - 1.0) };
    (blend(a.0, b.0, t), a.1 + (b.1 - a.1) * t)
}

/// The panel's backdrop: its shadow, the launcher's card glass and its light top edge.
pub(super) fn backdrop(c: &mut Canvas, rect: (f32, f32, f32, f32), r: f32, k: f32) {
    c.shadow((rect.0, rect.1 + 10.0 * k, rect.2, rect.3), r, 24.0 * k, [0, 0, 0], 0.40);
    c.rounded(rect, r, |_, fy| glass(fy));
    c.card_edges(rect, r, k / SIZE);
}

fn card(p: &Progress, k: f32) -> Canvas {
    let title = wool_core::i18n::text("overlay.shaders_preparing");
    let once = wool_core::i18n::text("overlay.shaders_once");
    // Wider for a language whose lines are longer than the English ones.
    let words = Canvas::measure(face_for(title), 21.0 * k, 600, title).max(Canvas::measure(face_for(once), 14.0 * k, 400, once));
    let (w, h) = ((560.0 * k).max(82.0 * k + words + 100.0 * k), 137.0 * k);
    let room = ROOM * k;
    let mut c = Canvas::new((w + 2.0 * room).ceil() as u32, (h + 2.0 * room).ceil() as u32);
    c.k = k;
    let (x, y) = (room, room);
    // 16 pixels at 1080, as the launcher's cards.
    backdrop(&mut c, (x, y, w, h), 16.0 * k / SIZE, k);
    let pad = 24.0 * k;
    tile(&mut c, (x + pad, y + 20.0 * k), 44.0 * k, 13.0 * k, k);

    let tx = x + pad + 58.0 * k;
    c.label(face_for(title), tx, y + 17.0 * k, 21.0 * k, 600, INK, title);
    c.label(face_for(once), tx, y + 45.0 * k, 14.0 * k, 400, DIM, once);

    // The share done, against the right edge: the figure, then a smaller "%".
    let done = if p.of == 0 { 1.0 } else { p.made as f32 / p.of as f32 };
    let pct = format!("{}", (done * 100.0).floor().min(100.0) as u32);
    let (pw, sw) = (Canvas::measure(Face::Rubik, 30.0 * k, 700, &pct), Canvas::measure(Face::Rubik, 18.0 * k, 500, "%"));
    let right = x + w - pad;
    c.label(Face::Rubik, right - pw - sw - 2.0 * k, y + 18.0 * k, 30.0 * k, 700, PINK, &pct);
    c.label(Face::Rubik, right - sw, y + 29.0 * k, 18.0 * k, 500, DIM, "%");

    let by = y + 80.0 * k;
    bar(&mut c, (x + pad, by, w - 2.0 * pad, 8.0 * k), done);

    let sy = by + 15.0 * k;
    let made = grouped(p.made);
    let at = x + pad + c.label(Face::Rubik, x + pad, sy, 14.0 * k, 600, INK, &made);
    c.label(Face::Rubik, at + 5.0 * k, sy, 14.0 * k, 400, DIM, &format!("/ {}", grouped(p.of)));
    if let Some(secs) = p.left {
        let text = left_text(secs);
        let lw = Canvas::measure(face_for(&text), 14.0 * k, 400, &text);
        c.label(face_for(&text), right - lw, sy, 14.0 * k, 400, DIM, &text);
    }
    c
}

fn pill(p: &Progress, k: f32) -> Canvas {
    let title = wool_core::i18n::text("overlay.shaders_new");
    let count = format!("{} / {}", grouped(p.made), grouped(p.of));
    let tw = Canvas::measure(face_for(title), 16.0 * k, 600, title);
    let cw = Canvas::measure(Face::Rubik, 15.0 * k, 400, &count);
    let (dot, gap, meter) = (34.0 * k, 12.0 * k, 120.0 * k);
    let w = 8.0 * k + dot + gap + tw + gap + meter + gap + cw + 18.0 * k;
    let h = 50.0 * k;
    let room = ROOM * k;
    let mut c = Canvas::new((w + 2.0 * room).ceil() as u32, (h + 2.0 * room).ceil() as u32);
    c.k = k;
    let (x, y) = (room, room);
    backdrop(&mut c, (x, y, w, h), h / 2.0, k);
    tile(&mut c, (x + 8.0 * k, y + 8.0 * k), dot, dot / 2.0, k);
    let mut at = x + 8.0 * k + dot + gap;
    at += c.label(face_for(title), at, y + 15.0 * k, 16.0 * k, 600, INK, title) + gap;
    let done = if p.of == 0 { 1.0 } else { p.made as f32 / p.of as f32 };
    bar(&mut c, (at, y + h / 2.0 - 2.5 * k, meter, 5.0 * k), done);
    at += meter + gap;
    c.label(Face::Rubik, at, y + 15.0 * k, 15.0 * k, 400, DIM, &count);
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_are_grouped_by_thousands() {
        assert_eq!(grouped(7), "7");
        assert_eq!(grouped(1000), "1,000");
        assert_eq!(grouped(60621), "60,621");
        assert_eq!(grouped(1234567), "1,234,567");
    }
}
