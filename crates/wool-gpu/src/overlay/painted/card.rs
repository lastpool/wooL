//! A small card for a moment at the top of the picture, in the performance panels' look
//! ([`super::style`]): the medium panel's gauge as the mark, a title, and a line under it. An
//! alert of the performance advisor's, a saved report or photo, an achievement.

use super::super::panels;
use super::canvas::Canvas;
use super::style::{self, BAD, DIM, GOLD, INK, Ink, Line, PINK, Type, WHITE};

/// The layout is drawn for a screen this many pixels high and scaled to the screen's own.
const REF_H: f32 = 1080.0;
/// How large the card is drawn against that layout, as the panels.
const SIZE: f32 = 0.8;
/// Room around the card for its shadow.
const ROOM: f32 = 34.0;
/// The most of the output's width it covers, with its shadow's room.
const MOST: f32 = 0.9;

/// The scale (pixels a reference unit) for a screen `height` pixels high.
fn scale(height: u32) -> f32 {
    (height as f32 / REF_H).max(0.5) * SIZE * panels::scale()
}

/// The room around the card for its shadow, in pixels, on the sides and below.
pub(crate) fn shadow_room(height: u32) -> f32 {
    ROOM * scale(height)
}

/// The card for an output `width` x `height`, premultiplied. A long line goes on below; the card
/// is made smaller only where even its shortest rows would not fit across the output.
pub(crate) fn paint(title: &str, line: &str, bad: bool, out: (u32, u32)) -> Canvas {
    let mut k = scale(out.1);
    loop {
        let most = out.0 as f32 * MOST - 2.0 * ROOM * k;
        let laid = Laid::new(title, line, k, most);
        if laid.wide * k <= most || k < 0.1 {
            return draw(&laid, bad, k, out.1);
        }
        k *= 0.9;
    }
}

/// [`broken`], and then as even as its number of rows allows: no word is left alone at the end.
fn rows(t: Type, k: f32, text: &str, room: f32) -> Vec<String> {
    let mut best = broken(t, k, text, room);
    let mut narrow = room;
    while best.len() > 1 && narrow > room * 0.6 {
        narrow -= room * 0.04;
        let next = broken(t, k, text, narrow);
        if next.len() > best.len() {
            break;
        }
        best = next;
    }
    best
}

/// `text` in rows no wider than `room` pixels: between words, or between the letters of a text
/// without spaces (Chinese, a path).
fn broken(t: Type, k: f32, text: &str, room: f32) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut row = String::new();
    let fits = |s: &str| style::width(t, k, s) <= room;
    for word in text.split_whitespace() {
        let joined = if row.is_empty() { word.to_owned() } else { format!("{row} {word}") };
        if fits(&joined) {
            row = joined;
            continue;
        }
        // (Chinese has its spaces beside Latin words only: its rows are filled.)
        if !row.is_empty() && fits(word) && !word.chars().any(|c| c as u32 >= 0x2E80) {
            out.push(std::mem::replace(&mut row, word.to_owned()));
            continue;
        }
        if !row.is_empty() {
            row.push(' ');
        }
        for c in word.chars() {
            row.push(c);
            // (A mark that ends a sentence stays with its last letter.)
            if !fits(&row) && row.chars().count() > 1 && !matches!(c, '\u{3002}' | '\u{ff0c}' | '\u{ff1b}' | '\u{3001}' | '.' | ',') {
                row.pop();
                out.push(std::mem::take(&mut row).trim_end().to_owned());
                row.push(c);
            }
        }
    }
    if !row.is_empty() {
        out.push(row);
    }
    out
}

const TITLE: Type = Type(17.0, 700, -0.01);
const LINE: Type = Type(14.5, 500, 0.0);
const TITLE_ROW: f32 = 22.0;
const LINE_ROW: f32 = 19.0;

/// The gauge's box, the padding beside and above it, and the gap to the words.
const GAUGE: f32 = 44.0;
const PAD: f32 = 18.0;
const PAD_Y: f32 = 15.0;
const GAP: f32 = 15.0;
/// The card's corners, as the medium panel's.
const RADIUS: f32 = 22.0;
/// The most a row of its words is wide, and the room between the title and the line.
const WORDS: f32 = 470.0;
const UNDER: f32 = 3.0;

/// The words in their rows, their height, and the card's size in reference units.
struct Laid {
    title: Vec<String>,
    line: Vec<String>,
    words: f32,
    wide: f32,
    high: f32,
}

impl Laid {
    /// For a card at most `most` pixels wide at `k`, if its words can be broken so.
    fn new(title: &str, line: &str, k: f32, most: f32) -> Laid {
        let widest = |t: Type, rows: &[String]| rows.iter().map(|r| style::width(t, k, r) / k).fold(0.0, f32::max);
        let beside = PAD + GAUGE + GAP + PAD + 6.0;
        let room = WORDS.min(most / k - beside).max(60.0);
        let (title, line) = (rows(TITLE, k, title, room * k), rows(LINE, k, line, room * k));
        let words = title.len() as f32 * TITLE_ROW + if line.is_empty() { 0.0 } else { UNDER + line.len() as f32 * LINE_ROW };
        Laid { words, wide: beside + widest(TITLE, &title).max(widest(LINE, &line)), high: words.max(GAUGE) + 2.0 * PAD_Y, title, line }
    }
}

/// The picture for a card `w` by `h` pixels: at the top less room, so that the card stands as far
/// below the output's edge as the panels (the overlay leaves 16 pixels at 1080 of their 24).
fn frame(w: f32, h: f32, k: f32, height: u32) -> Canvas {
    let room = ROOM * k;
    let above = (8.0 * height as f32 / REF_H).min(room);
    let mut c = Canvas::new((w + 2.0 * room).ceil() as u32, (above + h + room).ceil() as u32);
    c.k = k;
    c.panel = (room, above, w, h);
    c
}

fn draw(laid: &Laid, bad: bool, k: f32, height: u32) -> Canvas {
    let mut c = frame(laid.wide * k, laid.high * k, k, height);
    let panel = c.panel;
    let (x, y, _, h) = panel;
    style::ground(&mut c, panel, RADIUS * k, k, ROOM * k);
    gauge(&mut c, (x + (PAD + GAUGE / 2.0) * k, y + h / 2.0), k, bad);
    // The rows of a text, the first one's box at `top`; its letters stand in the middle of it.
    let left = x + (PAD + GAUGE + GAP) * k;
    let put = |c: &mut Canvas, top: f32, high: f32, t: Type, ink: Ink, rows: &[String]| {
        for (i, row) in rows.iter().enumerate() {
            let base = top + (i as f32 * high + high / 2.0 + t.0 * 0.36) * k;
            Line { base, k }.put(c, left, t, ink, row);
        }
    };
    let top = y + (h - laid.words * k) / 2.0;
    put(&mut c, top, TITLE_ROW, TITLE, INK, &laid.title);
    put(&mut c, top + (laid.title.len() as f32 * TITLE_ROW + UNDER) * k, LINE_ROW, LINE, SAID, &laid.line);
    c
}

/// The line: brighter than the panels' row labels, for it is read once and in play.
const SAID: Ink = Ink(WHITE, DIM.1 + 0.18);

/// The start of a bad gauge's colours, a deeper [`BAD`].
const RED: [u8; 3] = [0xE8, 0x2F, 0x48];

/// The medium panel's gauge, full: in its warm colours with a tick, or for something bad in red
/// with an exclamation mark.
fn gauge(c: &mut Canvas, centre: (f32, f32), k: f32, bad: bool) {
    let (from, to) = if bad { (RED, BAD) } else { (GOLD, PINK) };
    let (start, sweep) = (135f32.to_radians(), 270f32.to_radians());
    let point = |a: f32, r: f32| (centre.0 + r * k * a.cos(), centre.1 + r * k * a.sin());
    for i in 0..=15 {
        let a = start + sweep * i as f32 / 15.0;
        let long = i % 5 == 0;
        c.strokes_alpha(&[(point(a, 20.6), point(a, if long { 23.0 } else { 22.2 }))], if long { 1.2 } else { 0.9 } * k, WHITE, 0.34);
    }
    let r = 16.5 * k;
    c.arc(centre, r, 3.4 * k, (start, sweep), 1.0, 1.0, |_, x, y| {
        style::blend(from, to, (((x - centre.0) - (y - centre.1)) / (2.0 * r) / 1.42 + 0.5).clamp(0.0, 1.0))
    });
    let at = |x: f32, y: f32| (centre.0 + x * k, centre.1 + y * k);
    if bad {
        c.strokes(&[(at(0.0, -7.0), at(0.0, 1.6))], 2.6 * k, WHITE);
        c.strokes(&[(at(0.0, 6.2), at(0.0, 6.3))], 3.0 * k, WHITE);
    } else {
        c.strokes(&[(at(-5.6, 0.4), at(-1.8, 4.4)), (at(-1.8, 4.4), at(6.0, -4.4))], 2.6 * k, WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_line_makes_the_card_no_wider_than_the_output() {
        let words = "every word of it ".repeat(25);
        for line in [&"x".repeat(400), &words, &"\u{53cd}\u{5c04}".repeat(120)] {
            for out in [(640, 480), (1280, 720), (1920, 1080), (3840, 2160), (720, 1280)] {
                let c = paint("Card memory nearly full", line, true, out);
                assert!(c.w <= out.0, "{} on {out:?}", c.w);
                let short = paint("Card memory nearly full", "", false, out);
                assert!(short.h < c.h && short.w <= c.w);
            }
        }
    }

    /// No word is lost or cut in two where it fits a row.
    #[test]
    fn a_line_is_broken_between_its_words() {
        let line = "If the game stutters, lower Texture detail in F1 or close other programs. F11 hides this.";
        let got = rows(LINE, 1.0, line, 200.0);
        assert!(got.len() > 2 && got.iter().all(|r| style::width(LINE, 1.0, r) <= 200.0));
        assert_eq!(got.join(" "), line);
        let chinese = "\u{5982}\u{679c}\u{6e38}\u{620f}\u{5361}\u{987f}\u{ff0c}\u{8bf7}\u{964d}\u{4f4e}\u{3002}";
        assert_eq!(rows(LINE, 1.0, chinese, 60.0).concat(), chinese);
        assert!(rows(LINE, 1.0, "", 60.0).is_empty());
    }
}
