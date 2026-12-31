//! The medium performance panel on its ground: three gauges (the frame rate against its cap,
//! how busy the card is, the card's memory against its budget), the last frames' times as bars,
//! the minute's lows and its longest frame, then rows of the frame time, what a frame copied, the
//! processor's use, the process's and the shared memory, and the pipelines. With frame
//! generation on, the rate gauge shows the screen's rate (generated frames included) marked with
//! the factor and the title's own rate; the line, the lows and the frame time stay the title's.
//! While it stands still, a line under the gauges says why (`crate::fgstill`).

use std::sync::atomic::{AtomicBool, Ordering};

use super::super::panels;
use super::canvas::Canvas;
use super::style::{self, BAD, DIM, FAINT, GOLD, INK, Ink, LILAC, Line, PINK, Type, WARM, WARN, WHITE};

/// What the panel shows, gathered by `perf`'s sampler.
#[derive(Clone, Default)]
pub(crate) struct Medium {
    /// The last second's rate and frame time.
    pub rate: Option<(f32, f32)>,
    /// The rate the frame-rate gauge is full at.
    pub cap: f32,
    /// The rate frame generation presents at.
    pub shown: Option<f32>,
    /// Frame generation: frames shown for each of the title's (0 or 1: off).
    pub generation: u32,
    /// Why it stands still, once it does for longer than a moment.
    pub still: Option<crate::fgstill::Why>,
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
pub(super) const ROOM: f32 = 34.0;
const WIDE: f32 = 340.0;
const PAD: f32 = 18.0;
/// The corners' radius.
pub(super) const RADIUS: f32 = 22.0;
/// A gauge's box across.
const GAUGE: f32 = 88.0;
/// The bars' height, how far in from the panel's inner side they start, and their top at the
/// least: 34 ms, so that the 30 fps line shows.
const GRAPH: f32 = 70.0;
const GRAPH_IN: f32 = 22.0;
const GRAPH_TOP_MS: f32 = 34.0;
/// The frames the bars are of.
const BARS: usize = 48;
/// The lows' height, a row's height, and the footer's content with and without the pill.
const LOWS: f32 = 41.95;
/// The line why frame generation stands still, with the room under it.
const STILL: f32 = 22.0;
const STILL_ROOM: f32 = 12.0;
const ROW: f32 = 26.0;
const FOOT_PILL: f32 = 22.0;
const FOOT_PLAIN: f32 = 18.84;

/// The texts.
const FIGURE: Type = Type(22.0, 700, -0.02);
const UNDER: Type = Type(8.5, 700, 0.16);
const UNDER_GEN: Type = Type(8.5, 700, 0.06);
const GRAPH_FIGURE: Type = Type(9.0, 700, 0.0);
const LOW_LABEL: Type = Type(8.5, 700, 0.16);
const LOW_VALUE: Type = Type(17.0, 600, -0.01);
const UNIT: Type = Type(11.0, 500, 0.0);
const ROW_LABEL: Type = Type(12.5, 400, 0.0);
const ROW_VALUE: Type = Type(13.0, 600, 0.0);
const PILL: Type = Type(10.5, 600, 0.0);
const NOTE: Type = Type(12.0, 600, 0.0);

/// The gauges' colours, from their start to their end.
const RATE_GAUGE: ([u8; 3], [u8; 3]) = (WARM, PINK);
const BUSY_GAUGE: ([u8; 3], [u8; 3]) = (PINK, LILAC);
const VRAM_GAUGE: ([u8; 3], [u8; 3]) = (GOLD, WARM);
const VRAM_OVER: ([u8; 3], [u8; 3]) = (WARN, BAD);
/// Frame generation's line under the rate.
const GENERATED: Ink = Ink(GOLD, 1.0);

/// The compiling pill's dot, strong or faint on alternate pictures (a pulse at the panel's pace).
static BEAT: AtomicBool = AtomicBool::new(false);

fn gb(bytes: u64) -> f32 {
    bytes as f32 / (1u64 << 30) as f32
}

/// The scale (pixels a reference unit) for a screen `height` pixels high.
pub(super) fn scale(height: u32) -> f32 {
    (height as f32 / REF_H).max(0.5) * SIZE * panels::scale()
}

/// How many rows the panel has.
fn rows(m: &Medium) -> f32 {
    4.0 + if m.shared.is_some() { 1.0 } else { 0.0 }
}

/// The height the line under the gauges takes.
fn still_high(m: &Medium) -> f32 {
    if m.still.is_some() { STILL + STILL_ROOM } else { 0.0 }
}

/// The card's size in reference units.
pub(super) fn units(m: &Medium) -> (f32, f32) {
    let foot = if m.compiling.is_some() { FOOT_PILL } else { FOOT_PLAIN };
    let high = PAD + GAUGE + 16.0 + still_high(m) + GRAPH + 16.0 + LOWS + 14.0 + rows(m) * ROW + 4.0 + 12.0 + foot + PAD;
    (WIDE, high)
}

/// The picture the card is drawn in, its `panel` the card.
fn frame(m: &Medium) -> Canvas {
    let k = scale(m.height);
    let (w, h) = units(m);
    let mut c = style::frame(w * k, h * k, ROOM * k, m.height);
    c.k = k;
    c
}

/// The panel for its screen, premultiplied, on its ground.
pub(super) fn paint(m: &Medium) -> Canvas {
    let mut c = frame(m);
    let k = c.k;
    let panel = c.panel;
    style::ground(&mut c, panel, RADIUS * k, k, ROOM * k);
    contents(&mut c, m, 1.0);
    c
}

/// The panel's figures without its ground, the gauges filled to `fill` of their share (as they
/// fill in when the panel opens): on a picture the size [`paint`] makes.
pub(super) fn paint_contents(m: &Medium, fill: f32) -> Canvas {
    let mut c = frame(m);
    contents(&mut c, m, fill);
    c
}

fn contents(c: &mut Canvas, m: &Medium, fill: f32) {
    let k = c.k;
    let (px, py, _, _) = c.panel;
    // A point of the layout, in reference units from the panel's top left.
    let at = |x: f32, y: f32| (px + x * k, py + y * k);
    let line = |y: f32| Line { base: py + y * k, k };
    let (left, right) = (PAD, WIDE - PAD);
    let inner = right - left;

    // The gauges: rate, how busy the card is, the card's memory.
    let gap = (inner - 3.0 * GAUGE) / 2.0;
    let gauge_at = |i: usize| left + i as f32 * (GAUGE + gap);
    let r = rate_gauge(m);
    let under = (r.under.as_str(), if r.generating { UNDER_GEN } else { UNDER }, r.colour);
    gauge(c, at(gauge_at(0), PAD), r.share, fill, RATE_GAUGE, &r.figure, under);
    let busy = m.busy.map_or("--".into(), |b| format!("{b:.0}%"));
    gauge(c, at(gauge_at(1), PAD), m.busy.map(|b| b / 100.0), fill, BUSY_GAUGE, &busy, ("GPU", UNDER, FAINT));
    let (share, used, of) = match m.vram {
        Some(v) => (Some(v.used as f32 / v.budget.max(1) as f32), format!("{:.1}", gb(v.used)), format!("GB \u{b7} {:.1}", gb(v.budget))),
        None => (None, "--".into(), "GB".into()),
    };
    // (Past the layer's target, the gauge warns.)
    let colours = if m.vram.is_some_and(|v| v.used > v.target) { VRAM_OVER } else { VRAM_GAUGE };
    gauge(c, at(gauge_at(2), PAD), share, fill, colours, &used, (&of, UNDER, FAINT));

    // Why frame generation stands still.
    if let Some(why) = m.still {
        let top = PAD + GAUGE + 10.0;
        let (bx, by) = at(left, top);
        c.rounded((bx, by, inner * k, STILL * k), STILL * k / 2.0, |_, _| (GOLD, 0.12));
        line(top + 15.3).put_centred(c, px + (left + right) / 2.0 * k, NOTE, GENERATED, why.text());
    }

    // The frames' times as bars, over the 30 and 60 fps lines.
    let gy = PAD + GAUGE + 16.0 + still_high(m);
    let (bx, by) = at(left + GRAPH_IN, gy);
    let lines = style::bars(c, &m.times, (bx, by, (inner - GRAPH_IN) * k, GRAPH * k), BARS, GRAPH_TOP_MS, true);
    for (fps, ly) in lines {
        let label = if fps < 45.0 { "30" } else { "60" };
        Line { base: ly + 3.475 * k, k }.put(c, px + left * k, GRAPH_FIGURE, FAINT, label);
    }

    // The minute's lows and its longest frame: the title's own frames, with or without frame
    // generation.
    let ly = gy + GRAPH + 16.0;
    let col = inner / 3.0;
    let lows = m.lows;
    let cells = [
        ("perf.1pct_low", lows.map_or("--".into(), |l| format!("{:.0}", 1000.0 / l[0].max(0.001))), ""),
        ("perf.01pct_low", lows.map_or("--".into(), |l| format!("{:.0}", 1000.0 / l[1].max(0.001))), ""),
        ("perf.longest", lows.map_or("--".into(), |l| format!("{:.0}", l[2])), "ms"),
    ];
    for (i, (key, value, unit)) in cells.iter().enumerate() {
        let mut x = left + i as f32 * col;
        if i > 0 {
            let (dx, dy) = at(x, ly - 2.0);
            style::upright(c, (dx, dy), (LOWS + 4.0) * k, k, style::RULE_PEAK);
            x += 12.0;
        }
        let x = px + x * k;
        let name = wool_core::i18n::text(key).to_uppercase();
        line(ly + 9.0).put(c, x, LOW_LABEL, FAINT, &name);
        let w = line(ly + 35.31).put(c, x, LOW_VALUE, INK, value);
        if !unit.is_empty() {
            line(ly + 35.31).put(c, x + w + 3.0 * k, UNIT, FAINT, unit);
        }
    }

    // The rows, each under a divider.
    let mut y = ly + LOWS + 14.0;
    let row = |c: &mut Canvas, y: f32, label: &str, value: &str, unit: &str| {
        style::rule(c, at(left, y), inner * k, k);
        let text = line(y + 19.0);
        text.put(c, px + left * k, ROW_LABEL, DIM, label);
        let end = if unit.is_empty() { px + right * k } else { text.put_right(c, px + right * k, UNIT, FAINT, unit) - 4.0 * k };
        text.put_right(c, end, ROW_VALUE, INK, value);
    };
    let time = m.rate.map_or("--".into(), |(_, ms)| format!("{ms:.1}"));
    row(c, y, &capital(wool_core::i18n::text("perf.frame_time")), &time, "ms");
    y += ROW;
    let copied = m.copied.map_or("--".into(), |v| format!("{v:.0}"));
    row(c, y, &capital(wool_core::i18n::text("perf.copied_frame")), &copied, "MB");
    y += ROW;
    row(c, y, "CPU", &m.cpu.map_or("--".into(), |v| format!("{v:.0}%")), "");
    y += ROW;
    row(c, y, "Commit", &format!("{:.1}", gb(m.commit)), "GB");
    y += ROW;
    if let Some((used, of)) = m.shared {
        row(c, y, &capital(wool_core::i18n::text("perf.shared")), &format!("{:.1}", gb(used)), &format!("/ {:.1} GB", gb(of)));
        y += ROW;
    }

    // The pipelines, and those being made.
    let fy = y + 4.0;
    style::rule(c, at(left, fy), inner * k, k);
    let label = capital(wool_core::i18n::text("perf.pipelines"));
    let count = style::grouped(m.pipelines);
    let pill = m.compiling.is_some();
    line(fy + if pill { 26.94 } else { 25.36 }).put(c, px + left * k, ROW_LABEL, DIM, &label);
    let count_x = line(fy + if pill { 27.58 } else { 26.0 }).put_right(c, px + right * k, ROW_VALUE, INK, &count);
    if let Some((now, queued)) = m.compiling {
        let text = format!("{} {now} \u{b7} {queued}", wool_core::i18n::text("perf.compiling"));
        let w = (10.0 + 6.0 + 7.0 + 10.0) * k + style::width(PILL, k, &text);
        let (bx, by) = (count_x - 8.0 * k - w, py + (fy + 12.0) * k);
        c.rounded((bx, by, w, FOOT_PILL * k), FOOT_PILL * k / 2.0, |_, _| (WARN, 0.13));
        let strong = BEAT.fetch_xor(true, Ordering::Relaxed);
        c.rounded((bx + 10.0 * k, by + 8.0 * k, 6.0 * k, 6.0 * k), 3.0 * k, |_, _| (WARN, if strong { 1.0 } else { 0.35 }));
        line(fy + 26.39).put(c, bx + 23.0 * k, PILL, Ink(WARN, 1.0), &text);
    }
}

/// The rate gauge's figures.
#[derive(Debug, PartialEq)]
struct RateGauge {
    /// The rate large in it, the line under it and that line's colour.
    figure: String,
    under: String,
    colour: Ink,
    /// Whether the line is frame generation's (spaced as its own).
    generating: bool,
    /// Its share of the gauge: the rate over the cap (times the frames shown for each of the
    /// title's, with frame generation).
    share: Option<f32>,
}

/// The rate gauge: the title's rate over "FPS"; with frame generation on, the screen's rate over
/// the factor and the title's rate, the mark dimmed while nothing is generated (a menu, the map,
/// a loading screen).
fn rate_gauge(m: &Medium) -> RateGauge {
    let rate = m.rate.map(|r| r.0);
    let none = || "--".to_owned();
    match (m.shown, m.generation > 1) {
        (Some(shown), true) => {
            let now = rate.is_some_and(|r| super::paint::generates(f64::from(shown), f64::from(r)));
            RateGauge {
                figure: format!("{shown:.0}"),
                under: rate.map_or_else(none, |r| super::paint::mark(m.generation, f64::from(r))),
                colour: if now { GENERATED } else { FAINT },
                generating: true,
                share: Some(shown / (m.cap.max(1.0) * m.generation as f32)),
            }
        }
        _ => RateGauge {
            figure: rate.map_or_else(none, |r| format!("{r:.0}")),
            under: "FPS".to_owned(),
            colour: FAINT,
            generating: false,
            share: rate.map(|r| r / m.cap.max(1.0)),
        },
    }
}

/// A gauge in the 88-unit box at `corner`, filled to `share` (times `fill`): a 270° arc open at
/// the bottom with ticks around it, filled in its colours from start to end with a knob at the
/// fill's end, `figure` large in it and `under` small below.
fn gauge(
    c: &mut Canvas,
    corner: (f32, f32),
    share: Option<f32>,
    fill: f32,
    (from, to): ([u8; 3], [u8; 3]),
    figure: &str,
    (under, under_type, ink): (&str, Type, Ink),
) {
    let k = c.k;
    let centre = (corner.0 + 44.0 * k, corner.1 + 44.0 * k);
    let (start, sweep) = (135f32.to_radians(), 270f32.to_radians());
    let v = share.map_or(0.0, |s| s.clamp(0.0, 1.0) * fill.clamp(0.0, 1.0));
    let point = |a: f32, r: f32| (centre.0 + r * k * a.cos(), centre.1 + r * k * a.sin());
    // The ticks: one every 9°, every fifth longer; those within the share stronger.
    for i in 0..=30 {
        let a = start + sweep * i as f32 / 30.0;
        let major = i % 5 == 0;
        let (outer, width) = if major { (44.0, 1.3) } else { (42.5, 0.9) };
        let strong = i as f32 / 30.0 <= v && share.is_some();
        c.strokes_alpha(&[(point(a, 40.5), point(a, outer))], width * k, WHITE, if strong { 0.34 } else { 0.12 });
    }
    // The track, then the fill in its colours across its own box (as the design's SVG gradient,
    // from the bottom left to the top right of the filled arc).
    c.arc(centre, 34.0 * k, 5.0 * k, (start, sweep), 1.0, 0.08, |_, _, _| WHITE);
    if v > 0.002 {
        let end = start + sweep * v;
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for step in 0..=64 {
            let (x, y) = point(start + (end - start) * step as f32 / 64.0, 34.0);
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
        }
        let (bw, bh) = ((x1 - x0).max(1.0), (y1 - y0).max(1.0));
        c.arc(centre, 34.0 * k, 5.0 * k, (start, sweep), v, 1.0, |_, x, y| {
            let t = ((x - x0) / bw + 1.0 - (y - y0) / bh) / 2.0;
            style::blend(from, to, t.clamp(0.0, 1.0))
        });
        let knob = point(end, 34.0);
        c.shadow((knob.0 - 5.5 * k, knob.1 - 5.5 * k, 11.0 * k, 11.0 * k), 5.5 * k, 6.0 * k, to, 0.55);
        c.rounded((knob.0 - 3.4 * k, knob.1 - 3.4 * k, 6.8 * k, 6.8 * k), 3.4 * k, |_, _| (WHITE, 1.0));
    }
    let middle = corner.0 + 44.0 * k;
    Line { base: corner.1 + 44.34 * k, k }.put_centred(c, middle, FIGURE, INK, figure);
    Line { base: corner.1 + 61.34 * k, k }.put_centred(c, middle, under_type, ink, &under.to_uppercase());
}

/// `text` with its first letter a capital.
fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or(String::new(), |c| c.to_uppercase().chain(chars).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn medium(rate: f32, shown: Option<f32>, generation: u32) -> Medium {
        Medium { rate: Some((rate, 1000.0 / rate)), cap: 60.0, shown, generation, ..Medium::default() }
    }

    #[test]
    fn the_rate_gauge_is_the_titles_without_frame_generation() {
        let r = rate_gauge(&medium(58.0, None, 0));
        assert_eq!((r.figure.as_str(), r.under.as_str(), r.colour), ("58", "FPS", FAINT));
        assert!((r.share.unwrap() - 58.0 / 60.0).abs() < 1e-6);
        assert_eq!(rate_gauge(&Medium::default()).figure, "--");
    }

    /// The line fits across the card in every language, and the card is higher by it alone.
    #[test]
    fn the_reason_it_stands_still_fits_the_card() {
        use crate::fgstill::Why;
        for lang in ["en", "de", "es", "fr", "pl", "pt-BR", "ru", "tr", "zh-CN", "zh-TW"] {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../locales/{lang}.json"));
            let words = std::fs::read_to_string(path).expect("the language's words");
            for key in ["perf.fg_window", "perf.fg_nothing"] {
                let from = words.split_once(&format!("\"{key}\": \"")).unwrap_or_else(|| panic!("{lang}: {key}")).1;
                let text = from.split_once('"').expect("a whole text").0;
                let wide = style::width(NOTE, 4.0, text) / 4.0;
                assert!(wide <= WIDE - 2.0 * PAD - 16.0, "{lang}: {text} is {wide} wide");
            }
        }
        let still = Medium { still: Some(Why::Window), ..medium(54.0, Some(54.0), 2) };
        let (w, h) = units(&medium(54.0, Some(54.0), 2));
        assert_eq!(units(&still), (w, h + STILL + STILL_ROOM));
    }

    #[test]
    fn with_frame_generation_the_gauge_is_the_screens_rate() {
        let r = rate_gauge(&medium(58.0, Some(116.0), 2));
        assert_eq!((r.figure.as_str(), r.under.as_str(), r.colour), ("116", "\u{d7}2 \u{b7} 58", GENERATED));
        // Full at the cap times the frames shown for each of the title's.
        assert!((r.share.unwrap() - 116.0 / 120.0).abs() < 1e-6);
        // On, but nothing generated (a menu): the title's rate twice, the mark dimmed.
        let idle = rate_gauge(&medium(60.0, Some(60.0), 2));
        assert_eq!((idle.figure.as_str(), idle.colour), ("60", FAINT));
    }
}
