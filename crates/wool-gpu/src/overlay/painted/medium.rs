//! The medium performance panel on the smoke glass: three rings (the frame rate against its cap,
//! how busy the card is, the card's memory against its budget), the last frames' times as a line,
//! the minute's lows and its longest frame, then rows of the frame time, what a frame copied, the
//! processor's use, the process's and the shared memory, and the pipelines. With frame
//! generation on, the rate ring shows the screen's rate (generated frames included) marked with
//! the factor and the title's own rate; the line, the lows and the frame time stay the title's.

use super::super::panels;
use super::canvas::Canvas;
use super::style::{self, BAD, DIM, FAINT, INK, Line, PINK, VIOLET, WARN};

/// What the panel shows, gathered by `perf`'s sampler.
#[derive(Clone, Default)]
pub(crate) struct Medium {
    /// The last second's rate and frame time.
    pub rate: Option<(f32, f32)>,
    /// The rate the frame-rate ring is full at.
    pub cap: f32,
    /// The rate frame generation presents at.
    pub shown: Option<f32>,
    /// Frame generation: frames shown for each of the title's (0 or 1: off).
    pub generation: u32,
    /// The last frames' times, milliseconds, oldest first.
    pub times: Vec<f32>,
    /// The last minute's 1 % low, 0.1 % low and longest frame, as times.
    pub lows: Option<[f32; 3]>,
    /// The card's busy share (percent) and the megabytes of title memory a frame copied.
    pub busy: Option<f32>,
    pub copied: Option<f32>,
    /// The share of the PC's processor the process used (percent of all its threads).
    pub cpu: Option<f32>,
    /// The process's committed memory.
    pub commit: u64,
    pub vram: Option<Vram>,
    /// The PC's memory the card uses, and what it may use.
    pub shared: Option<(u64, u64)>,
    pub pipelines: u64,
    /// Pipelines being made now and queued behind them.
    pub compiling: Option<(u64, u64)>,
    pub height: u32,
}

/// The card's memory: in use, the layer's target and the budget.
#[derive(Clone, Copy, Default)]
pub(crate) struct Vram {
    pub used: u64,
    pub target: u64,
    pub budget: u64,
}

/// The layout is drawn for a screen this many pixels high and scaled to the screen's own.
const REF_H: f32 = 1080.0;
/// How large the card is drawn against that layout: kept small, out of the player's way.
const SIZE: f32 = 0.8;
/// Room around the panel for its shadow.
pub(super) const ROOM: f32 = 14.0;
const WIDE: f32 = 340.0;
const PAD: f32 = 18.0;
/// The corners' radius.
pub(super) const RADIUS: f32 = 24.0;
/// A ring's size across, and its stroke.
const RING: f32 = 88.0;
const STROKE: f32 = 7.0;
/// The graph's height, and its top at the least: a frame at 22 fps, so 30 and 60 fps show.
const GRAPH: f32 = 70.0;
const GRAPH_TOP_MS: f32 = 45.0;
/// A row's height.
const ROW: f32 = 22.0;

/// The rings' colours, from their start to their end.
const RATE_RING: ([u8; 3], [u8; 3]) = (VIOLET, PINK);
const BUSY_RING: ([u8; 3], [u8; 3]) = ([0x7C, 0x4D, 0xFF], [0xC3, 0x8B, 0xFF]);
const VRAM_RING: ([u8; 3], [u8; 3]) = (PINK, WARN);
const VRAM_OVER: ([u8; 3], [u8; 3]) = (WARN, BAD);
/// Frame generation's figure.
const GENERATED: [u8; 3] = [0xE3, 0xD2, 0xFF];

fn gb(bytes: u64) -> f32 {
    bytes as f32 / (1u64 << 30) as f32
}

/// The scale (pixels a reference unit) for a screen `height` pixels high.
pub(super) fn scale(height: u32) -> f32 {
    (height as f32 / REF_H).max(0.5) * SIZE * panels::scale()
}

/// The card's size in reference units.
pub(super) fn units(m: &Medium) -> (f32, f32) {
    let rows = 4.0 + if m.shared.is_some() { 1.0 } else { 0.0 };
    let high = PAD + RING + 14.0 + GRAPH + 16.0 + 44.0 + 10.0 + rows * ROW + 8.0 + 30.0 + PAD - 4.0;
    (WIDE, high)
}

/// The panel for its screen, premultiplied, with its glass.
pub(super) fn paint(m: &Medium) -> Canvas {
    let k = scale(m.height);
    let (w, h) = units(m);
    let mut c = Canvas::new(((w + 2.0 * ROOM) * k).ceil() as u32, ((h + 2.0 * ROOM) * k).ceil() as u32);
    c.k = k;
    style::glass(&mut c, (ROOM * k, ROOM * k, w * k, h * k), RADIUS * k, k);
    contents(&mut c, m, 1.0);
    c
}

/// The panel's figures without its glass, the rings filled to `fill` of their share (as they
/// fill in when the panel opens): on a canvas the size [`paint`] makes.
pub(super) fn paint_contents(m: &Medium, fill: f32) -> Canvas {
    let k = scale(m.height);
    let (w, h) = units(m);
    let mut c = Canvas::new(((w + 2.0 * ROOM) * k).ceil() as u32, ((h + 2.0 * ROOM) * k).ceil() as u32);
    c.k = k;
    contents(&mut c, m, fill);
    c
}

fn contents(c: &mut Canvas, m: &Medium, fill: f32) {
    let k = c.k;
    let at = |u: f32| u * k;
    let (x0, y0) = (at(ROOM), at(ROOM));
    let (left, right) = (x0 + at(PAD), x0 + at(WIDE - PAD));
    let inner = right - left;

    // The rings.
    let mut y = y0 + at(PAD);
    let gap = (inner - 3.0 * at(RING)) / 2.0;
    let ring_at = |i: usize| (left + at(RING) / 2.0 + i as f32 * (at(RING) + gap), y + at(RING) / 2.0);
    let r = rate_ring(m);
    ring(c, ring_at(0), r.share, fill, RATE_RING, &r.figure, (&r.under, r.colour));
    let busy = m.busy.map_or("--".into(), |b| format!("{b:.0}%"));
    ring(c, ring_at(1), m.busy.map(|b| b / 100.0), fill, BUSY_RING, &busy, ("GPU", FAINT));
    let (share, used, of) = match m.vram {
        Some(v) => (Some(v.used as f32 / v.budget.max(1) as f32), format!("{:.1}", gb(v.used)), format!("GB · {:.1}", gb(v.budget))),
        None => (None, "--".into(), "GB".into()),
    };
    // (Past the layer's target, the ring warns.)
    let colours = if m.vram.is_some_and(|v| v.used > v.target) { VRAM_OVER } else { VRAM_RING };
    ring(c, ring_at(2), share, fill, colours, &used, (&of, FAINT));

    // The frames' times, with the 30 and 60 fps lines.
    y += at(RING + 14.0);
    let gh = at(GRAPH);
    let gutter = at(26.0);
    let (points, top_ms) = style::trace(&m.times, (left + gutter, y + at(4.0), inner - gutter, gh - at(4.0)), GRAPH_TOP_MS);
    for (fps, label) in [(30.0f32, "30"), (60.0, "60")] {
        let gy = y + at(4.0) + (gh - at(4.0)) * (1.0 - 1000.0 / fps / top_ms);
        let mut dx = left + gutter;
        while dx < right {
            c.rounded((dx, gy, at(3.0), k.max(1.0)), 0.0, |_, _| ([0xFF, 0xFF, 0xFF], 0.10));
            dx += at(7.0);
        }
        Line { base: gy + at(3.5) }.put(c, left, at(10.0), 600, FAINT, label);
    }
    style::draw_trace(c, &points, y + gh, at(1.8), 0.32);

    // The minute's lows and its longest frame: the title's own frames, with or without frame
    // generation.
    y += gh + at(16.0);
    let col = inner / 3.0;
    let lows = m.lows;
    let cells = [
        ("perf.1pct_low", lows.map_or("--".into(), |l| format!("{:.0}", 1000.0 / l[0].max(0.001))), INK),
        ("perf.01pct_low", lows.map_or("--".into(), |l| format!("{:.0}", 1000.0 / l[1].max(0.001))), INK),
        ("perf.longest", lows.map_or("--".into(), |l| format!("{:.0} ms", l[2])), INK),
    ];
    for (i, (key, value, colour)) in cells.iter().enumerate() {
        let x = left + i as f32 * col;
        let name = wool_core::i18n::text(key).to_uppercase();
        Line { base: y + at(10.0) }.put(c, x, at(10.0), 600, FAINT, &name);
        Line { base: y + at(32.0) }.put(c, x, at(17.0), 600, *colour, value);
    }

    // The rows.
    y += at(44.0 + 10.0);
    let row = |c: &mut Canvas, y: f32, label: &str, main: &str, rest: &str| {
        let line = Line { base: y + at(15.0) };
        line.put(c, left, at(13.5), 400, DIM, label);
        let rx = if rest.is_empty() { right + at(4.0) } else { line.put_right(c, right, at(12.0), 400, FAINT, rest) };
        line.put_right(c, rx - at(4.0), at(13.5), 600, INK, main);
    };
    let time = m.rate.map_or("--".into(), |(_, ms)| format!("{ms:.1}"));
    let longest = lows.map_or(String::new(), |l| format!(" · {} {:.0}", wool_core::i18n::text("perf.longest"), l[2]));
    row(c, y, &capital(wool_core::i18n::text("perf.frame_time")), &time, &format!("ms{longest}"));
    y += at(ROW);
    let copied = m.copied.map_or("--".into(), |v| format!("{v:.0}"));
    row(c, y, &capital(wool_core::i18n::text("perf.copied_frame")), &copied, "MB");
    y += at(ROW);
    row(c, y, "CPU", &m.cpu.map_or("--".into(), |v| format!("{v:.0}%")), "");
    y += at(ROW);
    row(c, y, "Commit", &format!("{:.1}", gb(m.commit)), "GB");
    y += at(ROW);
    if let Some((used, of)) = m.shared {
        row(c, y, &capital(wool_core::i18n::text("perf.shared")), &format!("{:.1}", gb(used)), &format!("/ {:.1} GB", gb(of)));
        y += at(ROW);
    }

    // The pipelines, and those being made.
    y += at(8.0);
    let label = capital(wool_core::i18n::text("perf.pipelines"));
    let foot = Line { base: y + at(19.0) };
    foot.put(c, left, at(13.5), 400, DIM, &label);
    let mut end = right;
    if let Some((now, queued)) = m.compiling {
        let text = format!("{} {now} · {queued}", wool_core::i18n::text("perf.compiling"));
        let w = at(style::width(12.0, 500, &text) + 30.0);
        let (bx, bh) = (right - w, at(26.0));
        c.rounded((bx, y + at(2.0), w, bh), bh / 2.0, |_, _| (WARN, 0.14));
        c.rounded((bx + at(11.0), y + at(12.0), at(6.0), at(6.0)), at(3.0), |_, _| (WARN, 1.0));
        Line { base: y + at(19.5) }.put(c, bx + at(22.0), at(12.0), 500, WARN, &text);
        end = bx - at(8.0);
    }
    foot.put_right(c, end, at(13.5), 600, INK, &style::grouped(m.pipelines));
}

/// The rate ring's figures.
#[derive(Debug, PartialEq)]
struct RateRing {
    /// The rate large in it, the line under it and that line's colour.
    figure: String,
    under: String,
    colour: [u8; 3],
    /// Its share of the ring: the rate over the cap (times the frames shown for each of the
    /// title's, with frame generation).
    share: Option<f32>,
}

/// The rate ring: the title's rate over "FPS"; with frame generation on, the screen's rate over
/// the factor and the title's rate, the mark dimmed while nothing is generated (a menu, the map,
/// a loading screen).
fn rate_ring(m: &Medium) -> RateRing {
    let rate = m.rate.map(|r| r.0);
    let none = || "--".to_owned();
    match (m.shown, m.generation > 1) {
        (Some(shown), true) => {
            let now = rate.is_some_and(|r| super::paint::generates(f64::from(shown), f64::from(r)));
            RateRing {
                figure: format!("{shown:.0}"),
                under: rate.map_or_else(none, |r| super::paint::mark(m.generation, f64::from(r))),
                colour: if now { GENERATED } else { FAINT },
                share: Some(shown / (m.cap.max(1.0) * m.generation as f32)),
            }
        }
        _ => RateRing {
            figure: rate.map_or_else(none, |r| format!("{r:.0}")),
            under: "FPS".to_owned(),
            colour: FAINT,
            share: rate.map(|r| r / m.cap.max(1.0)),
        },
    }
}

/// A ring at `centre` filled to `share` (times `fill`), its colours from start to end, with
/// `figure` large in it and `under` small below in its colour.
fn ring(
    c: &mut Canvas,
    centre: (f32, f32),
    share: Option<f32>,
    fill: f32,
    (from, to): ([u8; 3], [u8; 3]),
    figure: &str,
    (under, colour): (&str, [u8; 3]),
) {
    let k = c.k;
    let r = (RING - STROKE) / 2.0 * k;
    c.arc(centre, r, STROKE * k, 1.0, 0.08, |_| [0xFF, 0xFF, 0xFF]);
    if let Some(share) = share {
        let share = share.clamp(0.0, 1.0) * fill.clamp(0.0, 1.0);
        // A soft glow under the stroke, then the stroke from colour to colour.
        c.arc(centre, r, 2.2 * STROKE * k, share, 0.10, |t| style::blend(from, to, t));
        c.arc(centre, r, STROKE * k, share, 1.0, |t| style::blend(from, to, t));
    }
    let size = if figure.chars().count() > 3 { 20.0 } else { 24.0 };
    let x = centre.0 - style::width(size, 700, figure) * k / 2.0;
    Line { base: centre.1 + 5.0 * k }.put(c, x, size * k, 700, INK, figure);
    let x = centre.0 - style::width(9.5, 600, under) * k / 2.0;
    Line { base: centre.1 + 19.0 * k }.put(c, x, 9.5 * k, 600, colour, under);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn medium(rate: f32, shown: Option<f32>, generation: u32) -> Medium {
        Medium { rate: Some((rate, 1000.0 / rate)), cap: 60.0, shown, generation, ..Medium::default() }
    }

    #[test]
    fn the_rate_ring_is_the_titles_without_frame_generation() {
        let r = rate_ring(&medium(58.0, None, 0));
        assert_eq!((r.figure.as_str(), r.under.as_str(), r.colour), ("58", "FPS", FAINT));
        assert!((r.share.unwrap() - 58.0 / 60.0).abs() < 1e-6);
        assert_eq!(rate_ring(&Medium::default()).figure, "--");
    }

    #[test]
    fn with_frame_generation_the_ring_is_the_screens_rate() {
        let r = rate_ring(&medium(58.0, Some(116.0), 2));
        assert_eq!((r.figure.as_str(), r.under.as_str(), r.colour), ("116", "FG \u{d7}2 \u{b7} 58", GENERATED));
        // Full at the cap times the frames shown for each of the title's.
        assert!((r.share.unwrap() - 116.0 / 120.0).abs() < 1e-6);
        // On, but nothing generated (a menu): the title's rate twice, the mark dimmed.
        let idle = rate_ring(&medium(60.0, Some(60.0), 2));
        assert_eq!((idle.figure.as_str(), idle.colour), ("60", FAINT));
    }
}

/// `text` with its first letter a capital.
fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or(String::new(), |c| c.to_uppercase().chain(chars).collect())
}
