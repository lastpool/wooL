//! The small performance panel, painted: the frame thread only records frame times ([`frame`]); a
//! thread of its own paints the panel twice a second (GDI, Windows' own fonts) into a picture the
//! overlay blends over the output. The drawing is the author's own, ported from his panels for
//! two earlier loaders (`painted/*`).

mod canvas;
mod card;
mod fps;
mod medium;
mod paint;
pub(crate) mod progress;
mod small;
mod style;

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub(crate) use medium::{Medium, Vram};
use paint::Snapshot;

/// How often the panel is painted anew.
const EVERY: Duration = Duration::from_millis(500);
/// What the 1 % low is of.
const MINUTE_MS: f64 = 60_000.0;
/// After the panel opens, frames are not counted for this long (the first frames after a load or
/// a switch are not the game's usual ones).
const WARM_MS: f64 = 2000.0;
/// The shortest while a rate is figured over.
const MIN_RATE_MS: f64 = 100.0;

/// The output's size the panel was last asked for, as `width << 32 | height` (0: not yet).
static OUTPUT: AtomicU64 = AtomicU64::new(0);

/// The frames recorded while the panel shows.
struct Recorder {
    start: Instant,
    /// The last minute's counted frames: when each ended (ms since `start`) and its time.
    minute: VecDeque<(f64, f32)>,
    /// The presents' count and the time at the last paint, and the title's frames since.
    counts: (u64, f64, u32),
    last_paint: f64,
    /// When the last frame was noted.
    last_frame: Option<Instant>,
    to_paint: Sender<Snapshot>,
}

static RECORDER: Mutex<Option<Recorder>> = Mutex::new(None);

/// The small panel's last figures: the pill the card opens from.
static LAST_PILL: Mutex<Option<Snapshot>> = Mutex::new(None);
/// The card is to open from the pill (F2 went from the small panel to the medium one).
static EXPAND: AtomicBool = AtomicBool::new(false);

/// One of the title's frames reached the host's present, while the rate alone or the small panel
/// shows.
pub(super) fn frame(presents: u64) {
    let mut held = RECORDER.lock().unwrap_or_else(|e| e.into_inner());
    // The size is read again under the lock that hiding the panel takes: a present that read it
    // before F2 turned the panel off must not make a record (and a thread) anew.
    if !super::perf::size().painted() {
        return;
    }
    let r = held.get_or_insert_with(|| Recorder {
        start: Instant::now(),
        minute: VecDeque::new(),
        counts: (presents, 0.0, 0),
        last_paint: -1e9,
        last_frame: None,
        to_paint: painter(),
    });
    let at = Instant::now();
    let now = at.duration_since(r.start).as_secs_f64() * 1000.0;
    // (The time since the last frame: none at the first.)
    let ms = r
        .last_frame
        .replace(at)
        .map_or(0.0, |last| at.duration_since(last).as_secs_f32() * 1000.0);
    r.counts.2 += 1;
    if ms > 0.0 && now >= WARM_MS {
        r.minute.push_back((now, ms));
        while r.minute.front().is_some_and(|f| now - f.0 > MINUTE_MS) {
            r.minute.pop_front();
        }
    }
    // (Not at the first frames: a rate over a few milliseconds is not one.)
    if now - r.last_paint < EVERY.as_secs_f64() * 1000.0 || now - r.counts.1 < MIN_RATE_MS {
        return;
    }
    r.last_paint = now;
    let snapshot = r.snapshot(now, presents);
    let _ = r.to_paint.send(snapshot);
}

/// F2 or the menu changed the panel's size to `size`: the record goes with the panel.
pub(super) fn sized(size: super::perf::Size) {
    // Under the record's lock, with the painting thread's showing the picture: what it paints for
    // the size left is not shown after this.
    let mut held = RECORDER.lock().unwrap_or_else(|e| e.into_inner());
    EXPAND.store(size == super::perf::Size::Medium && held.is_some(), Ordering::Release);
    if !size.painted() {
        *held = None;
    }
    if size == super::perf::Size::Off {
        super::hide_corner();
    }
}

impl Recorder {
    fn snapshot(&mut self, now: f64, presents: u64) -> Snapshot {
        // Rates over the last paint's while.
        let (presents0, at0, frames) = self.counts;
        let secs = ((now - at0) / 1000.0).max(0.001);
        let title = f64::from(frames) / secs;
        let screen = (presents - presents0) as f64 / secs;
        self.counts = (presents, now, 0);
        let lows = super::perf::frame_lows(self.minute.iter().map(|f| f.1));
        let (times, _, amd, streamline) = super::perf::generation();
        let (_, height) = output();
        Snapshot {
            fps: title,
            frame_ms: if title > 0.0 { 1000.0 / title } else { 0.0 },
            low1_fps: lows.map_or(0.0, |[ms, _, _]| 1000.0 / f64::from(ms)),
            generation: (times, amd),
            still: crate::fgstill::why(),
            // (Through Streamline our presents are the title's: the generated ones are its own.)
            screen_fps: if times > 1 && streamline {
                title * f64::from(times)
            } else if times > 1 {
                screen
            } else {
                title
            },
            counted: lows.is_some(),
            times: self.minute.iter().rev().take(small::TRACED).rev().map(|f| f.1).collect(),
            dip: lows.is_some() && title > 0.0 && 1000.0 / title > 1.2 * f64::from(median(&self.minute)),
            height,
        }
    }
}

/// The median of the minute's frame times.
fn median(minute: &VecDeque<(f64, f32)>) -> f32 {
    let mut times: Vec<f32> = minute.iter().map(|f| f.1).collect();
    if times.is_empty() {
        return 0.0;
    }
    let middle = times.len() / 2;
    *times.select_nth_unstable_by(middle, f32::total_cmp).1
}

fn output() -> (u32, u32) {
    match OUTPUT.load(Ordering::Relaxed) {
        0 => (1920, 1080),
        v => ((v >> 32) as u32, v as u32),
    }
}

/// A painted picture: its size and straight-alpha pixels.
type Strip = Arc<(u32, u32, Vec<[u8; 4]>)>;

/// Starts the painting thread; it ends when the recorder (the sender) goes.
fn painter() -> Sender<Snapshot> {
    let (to, from) = std::sync::mpsc::channel::<Snapshot>();
    let _ = std::thread::Builder::new()
        .name("wool-perf-panel".into())
        .spawn(move || paint_loop(from));
    to
}

fn paint_loop(from: Receiver<Snapshot>) {
    while let Ok(mut s) = from.recv() {
        // Only the newest.
        while let Ok(newer) = from.try_recv() {
            s = newer;
        }
        if RECORDER.lock().unwrap_or_else(|e| e.into_inner()).is_none() {
            continue;
        }
        let size = super::perf::size();
        let canvas = if size == super::perf::Size::Fps { fps::paint(&s, s.height) } else { small::paint(&s, s.height) };
        let strip = Arc::new((canvas.w, canvas.h, straight(&canvas.px)));
        if size == super::perf::Size::Small {
            *LAST_PILL.lock().unwrap_or_else(|e| e.into_inner()) = Some(s.clone());
        }
        // Under the record's lock, which a change of size takes: a picture made as the panel is
        // hidden, or for the size before, is not shown after.
        let held = RECORDER.lock().unwrap_or_else(|e| e.into_inner());
        if held.is_some() && super::perf::size() == size {
            super::show_painted_in_corner(shows(strip));
        }
    }
}

/// The medium panel's painting thread, started at its first figures.
static MEDIUM: Mutex<Option<Sender<Medium>>> = Mutex::new(None);

/// Shows the medium panel with `m`'s figures: painted on a thread of its own (GDI takes a few
/// milliseconds, too long for the present), for the output it last showed on.
pub(crate) fn show_medium(mut m: Medium) {
    m.height = output().1;
    let mut held = MEDIUM.lock().unwrap_or_else(|e| e.into_inner());
    let to = held.get_or_insert_with(|| {
        let (to, from) = std::sync::mpsc::channel::<Medium>();
        let _ = std::thread::Builder::new()
            .name("wool-perf-medium".into())
            .spawn(move || medium_loop(from));
        to
    });
    let _ = to.send(m);
}

fn medium_loop(from: Receiver<Medium>) {
    while let Ok(mut m) = from.recv() {
        // Only the newest.
        while let Ok(newer) = from.try_recv() {
            m = newer;
        }
        if EXPAND.swap(false, Ordering::AcqRel) {
            expand(&m);
        }
        let canvas = medium::paint(&m);
        show_medium_canvas(&canvas);
    }
}

/// Shows `canvas` as the medium panel: under the sampler's lock, which a change of size takes, so
/// that a picture made as the panel went to another size is not shown after.
fn show_medium_canvas(canvas: &canvas::Canvas) {
    let strip = Arc::new((canvas.w, canvas.h, straight(&canvas.px)));
    super::perf::while_medium(|| super::show_painted_in_corner(shows(strip)));
}

/// How long the card takes to open from the pill, and its steps (milliseconds from the press):
/// the pill's figures fade, the ground grows across and then down, the card's figures come in and
/// its gauges fill.
const OPEN_MS: f32 = 900.0;
const PILL_GONE_MS: f32 = 110.0;
const ACROSS: (f32, f32) = (0.0, 200.0);
const DOWN: (f32, f32) = (120.0, 450.0);
const FIGURES: (f32, f32) = (200.0, 400.0);
const RINGS: (f32, f32) = (0.0, 450.0);
/// The time between two pictures of the opening.
const OPEN_STEP: Duration = Duration::from_millis(16);

/// The card opening from the pill, painted step by step on this thread (each step a picture the
/// overlay shows at its next present); stops if the panel goes to another size.
fn expand(m: &Medium) {
    let Some(pill) = LAST_PILL.lock().unwrap_or_else(|e| e.into_inner()).clone() else { return };
    let figures = small::paint_with(&pill, m.height, false);
    let start = Instant::now();
    loop {
        let t = start.elapsed().as_secs_f32() * 1000.0;
        if t >= OPEN_MS || super::perf::size() != super::perf::Size::Medium {
            return;
        }
        show_medium_canvas(&opening(m, &figures, t));
        std::thread::sleep(OPEN_STEP);
    }
}

/// The opening `t` milliseconds in: the ground from the pill's size (its figures, `figures`,
/// fading) to the card's (its figures coming in, the gauges filling).
fn opening(m: &Medium, figures: &canvas::Canvas, t: f32) -> canvas::Canvas {
    let (fx, fy, pw, ph) = figures.panel;
    let k = medium::scale(m.height);
    let (uw, uh) = medium::units(m);
    let (cw, ch) = (uw * k, uh * k);
    let (right, bottom) = super::panels::sides();
    let ease = |t: f32| 1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3);
    let between = |t: f32, (a, b): (f32, f32)| ((t - a) / (b - a)).clamp(0.0, 1.0);
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let (across, down) = (ease(between(t, ACROSS)), ease(between(t, DOWN)));
    let (rw, rh) = (lerp(pw, cw, across), lerp(ph, ch, down));
    let room = medium::ROOM * k;
    let mut frame = style::frame(rw, rh, room, m.height);
    frame.k = k;
    let rect = frame.panel;
    style::ground(&mut frame, rect, lerp(ph / 2.0, medium::RADIUS * k, down), k, room);
    // Where a box `w` by `h` sits on the ground: in the panels' corner.
    let anchor = |w: f32, h: f32| (rect.0 + if right { rw - w } else { 0.0 }, rect.1 + if bottom { rh - h } else { 0.0 });
    let fade = 1.0 - t / PILL_GONE_MS;
    if fade > 0.0 {
        let (x, y) = anchor(pw, ph);
        over(&mut frame, figures, (x - fx, y - fy), rect, fade);
    }
    let shown = between(t, FIGURES);
    if shown > 0.0 {
        let card = medium::paint_contents(m, ease(between(t, RINGS)));
        let (x, y) = anchor(cw, ch);
        over(&mut frame, &card, (x - card.panel.0, y - card.panel.1), rect, shown);
    }
    frame
}

/// `src` (premultiplied) at `alpha` over `dst`, its top left at `at`, kept inside `clip`.
fn over(dst: &mut canvas::Canvas, src: &canvas::Canvas, at: (f32, f32), (cx, cy, cw, ch): (f32, f32, f32, f32), alpha: f32) {
    let (ox, oy) = (at.0.round() as i64, at.1.round() as i64);
    let (x0, y0) = (cx.floor().max(0.0) as i64, cy.floor().max(0.0) as i64);
    let (x1, y1) = (((cx + cw).ceil() as i64).min(i64::from(dst.w)), ((cy + ch).ceil() as i64).min(i64::from(dst.h)));
    for y in y0..y1 {
        let sy = y - oy;
        if sy < 0 || sy >= i64::from(src.h) {
            continue;
        }
        for x in x0..x1 {
            let sx = x - ox;
            if sx < 0 || sx >= i64::from(src.w) {
                continue;
            }
            let si = ((sy * i64::from(src.w) + sx) * 4) as usize;
            let sa = f32::from(src.px[si + 3]) * alpha / 255.0;
            if sa <= 0.0 {
                continue;
            }
            let di = ((y * i64::from(dst.w) + x) * 4) as usize;
            for n in 0..4 {
                let v = f32::from(src.px[si + n]) * alpha + f32::from(dst.px[di + n]) * (1.0 - sa);
                dst.px[di + n] = v.round().clamp(0.0, 255.0) as u8;
            }
        }
    }
}

/// The output's size the progress panel was last shown on, as `width << 32 | height`.
static PROGRESS_OUTPUT: AtomicU64 = AtomicU64::new(0);

/// Shows the shaders' progress at the top ([`progress`]), painted here (on the caller's thread)
/// for the output it last showed on.
pub(crate) fn show_progress(p: &progress::Progress) {
    let seen = PROGRESS_OUTPUT.load(Ordering::Relaxed);
    let height = if seen == 0 { 1080 } else { (seen & 0xFFFF_FFFF) as u32 };
    let canvas = progress::paint(p, height);
    let (w, h, px) = (canvas.w, canvas.h, straight(&canvas.px));
    super::show_painted_at_top(Arc::new(move |ow, oh| {
        // (Painted for another height it still shows; the next one fits.)
        PROGRESS_OUTPUT.store((u64::from(ow) << 32) | u64::from(oh), Ordering::Relaxed);
        Some((w, h, px.clone()))
    }));
}

/// A painter for a small card ([`card`]).
pub(super) fn card(title: &str, line: &str, bad: bool) -> super::Painter {
    let (title, line) = (title.to_owned(), line.to_owned());
    Arc::new(move |w, h| {
        let canvas = card::paint(&title, &line, bad, (w, h));
        Some((canvas.w, canvas.h, straight(&canvas.px)))
    })
}

/// The room for its shadow around a small card, in pixels: the card itself is that much inside its
/// picture, as a corner panel is on the sides away from the corner.
pub(super) fn card_shadow_room(height: u32) -> u32 {
    card::shadow_room(height) as u32
}

/// Premultiplied RGBA bytes as straight-alpha pixels.
fn straight(px: &[u8]) -> Vec<[u8; 4]> {
    px.chunks_exact(4)
        .map(|p| {
            let a = p[3];
            if a == 0 {
                [0, 0, 0, 0]
            } else {
                let un =
                    |c: u8| ((u32::from(c) * 255 + u32::from(a) / 2) / u32::from(a)).min(255) as u8;
                [un(p[0]), un(p[1]), un(p[2]), a]
            }
        })
        .collect()
}

/// A painter for the overlay giving `strip`, if it was painted for that output.
fn shows(strip: Strip) -> super::Painter {
    let painted_for = output();
    Arc::new(move |w, h| {
        OUTPUT.store((u64::from(w) << 32) | u64::from(h), Ordering::Relaxed);
        // (Whether it fits is the overlay's to say, once squeezed as the picture is.)
        ((w, h) == painted_for && strip.1 > 0).then(|| (strip.0, strip.1, strip.2.clone()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A recorder with `frames` counted frames in its last minute, as 10 ms ones.
    fn recorder_with(frames: usize) -> Recorder {
        let (to_paint, _) = std::sync::mpsc::channel();
        Recorder {
            start: Instant::now(),
            minute: (0..frames).map(|i| (i as f64, 10.0)).collect(),
            counts: (0, 0.0, 0),
            last_paint: -1e9,
            last_frame: None,
            to_paint,
        }
    }

    /// With frame generation on, the large rate is the screen's and the mark carries the factor
    /// and the title's rate; while it generates nothing (a menu), the mark says so by its dim
    /// colour, and the rate is the title's own.
    #[test]
    fn frame_generation_shows_the_screens_rate() {
        let mut s = sample_pill(1080);
        assert_eq!((s.generating(), s.shown_fps()), (None, 58.0));
        s.generation = (2, false);
        s.screen_fps = 116.0;
        assert_eq!((s.generating(), s.shown_fps()), (Some(true), 116.0));
        assert_eq!(paint::mark(2, s.fps), "\u{d7}2 \u{b7} 58");
        // On, in a menu: no dispatch to generate from, the screen shows the title's frames.
        s.fps = 60.0;
        s.screen_fps = 60.0;
        assert_eq!((s.generating(), s.shown_fps()), (Some(false), 60.0));
        // A single frame shown for each of the title's is no generation.
        s.generation = (1, false);
        assert_eq!(s.generating(), None);
    }

    /// The 1 % low is shown from 100 frames and includes the whole slow tail.
    #[test]
    fn low_needs_enough_frames() {
        assert!(!recorder_with(0).snapshot(1000.0, 0).counted);
        assert!(!recorder_with(1).snapshot(1000.0, 0).counted);
        assert!(!recorder_with(99).snapshot(1000.0, 0).counted);
        assert!(recorder_with(100).snapshot(1000.0, 0).counted);
        let mut r = recorder_with(200);
        r.minute[0].1 = 90.0;
        assert_eq!(r.snapshot(2000.0, 0).low1_fps, 20.0);
    }

    /// The shaders' panels over a purple picture, written where `WOOL_PANEL_PICTURES` says.
    #[test]
    fn progress_pictures() {
        let Some(dir) = std::env::var_os("WOOL_PANEL_PICTURES") else {
            return;
        };
        let shown = [
            ("card", progress::Progress { made: 23036, of: 60621, left: Some(170), waiting: true }),
            ("pill", progress::Progress { made: 18, of: 30, left: None, waiting: false }),
        ];
        let sizes = [("en", 1920u32, 1080u32), ("en", 2560, 1440), ("en", 1280, 720), ("fr", 1920, 1080), ("ru", 1920, 1080), ("zh-CN", 1920, 1080)];
        for (lang, w, h) in sizes {
            wool_core::i18n::set_language(Some(lang));
            let mut px: Vec<[u8; 3]> = (0..w * h)
                .map(|i| {
                    let (x, y) = ((i % w) as f32 / w as f32, (i / w) as f32 / h as f32);
                    [(90.0 + 80.0 * x) as u8, (60.0 + 40.0 * y) as u8, (140.0 + 60.0 * (1.0 - y)) as u8]
                })
                .collect();
            for (n, (_, p)) in shown.iter().enumerate() {
                let canvas = progress::paint(p, h);
                let pic = straight(&canvas.px);
                let (x0, y0) = ((w - canvas.w) / 2, (16 * h).div_ceil(1080) + n as u32 * h / 3);
                for y in 0..canvas.h.min(h.saturating_sub(y0)) {
                    for x in 0..canvas.w.min(w.saturating_sub(x0)) {
                        let [r, g, b, a] = pic[(y * canvas.w + x) as usize];
                        let d = &mut px[((y0 + y) * w + x0 + x) as usize];
                        let mix = |o: u8, c: u8| ((u32::from(c) * u32::from(a) + u32::from(o) * (255 - u32::from(a))) / 255) as u8;
                        *d = [mix(d[0], r), mix(d[1], g), mix(d[2], b)];
                    }
                }
            }
            let mut out = format!("P6 {w} {h} 255\n").into_bytes();
            out.extend(px.iter().flatten());
            std::fs::write(std::path::Path::new(&dir).join(format!("progress-{lang}-{w}x{h}.ppm")), out).expect("written");
        }
    }

    /// The panel over a grey picture, at several screens' sizes, written where
    /// `WOOL_PANEL_PICTURES` says (nothing is written without it).
    #[test]
    fn pictures() {
        let Some(dir) = std::env::var_os("WOOL_PANEL_PICTURES") else {
            return;
        };
        for (w, h) in [
            (1280u32, 720u32),
            (1920, 1080),
            (2560, 1440),
            (3840, 2160),
            (2560, 1600),
        ] {
            let wave = |i: usize| 16.4 + ((i * 37 % 11) as f32) * 0.22;
            let s = Snapshot {
                fps: 58.0,
                frame_ms: 17.2,
                low1_fps: 49.0,
                generation: (2, false),
                still: None,
                screen_fps: 116.0,
                counted: true,
                times: (0..small::TRACED).map(|i| if i == 24 { 31.0 } else { wave(i) }).collect(),
                dip: false,
                height: h,
            };
            over_ground(&dir, &format!("small-{w}x{h}.ppm"), &small::paint(&s, h), (w, h));
            over_ground(&dir, &format!("fps-{w}x{h}.ppm"), &fps::paint(&s, h), (w, h));
        }
    }

    /// The medium panel's figures for the pictures.
    fn sample_medium(h: u32) -> Medium {
        let gib = |g: f32| (g * (1u64 << 30) as f32) as u64;
        let wave = |i: usize| 16.4 + ((i * 37 % 11) as f32) * 0.22;
        Medium {
            rate: Some((58.0, 17.2)),
            cap: 60.0,
            shown: Some(116.0),
            generation: 2,
            still: None,
            times: (0..120).map(|i| match i { 50 => 31.0, 88 => 38.0, _ => wave(i) }).collect(),
            lows: Some([20.4, 24.4, 38.0]),
            busy: Some(92.0),
            copied: Some(412.0),
            cpu: Some(37.0),
            commit: gib(14.2),
            vram: Some(Vram { used: gib(7.4), target: gib(7.6), budget: gib(8.0) }),
            shared: Some((gib(1.1), gib(15.9))),
            pipelines: 83_938,
            compiling: Some((3, 12)),
            height: h,
        }
    }

    /// The pill's figures for the pictures.
    fn sample_pill(h: u32) -> Snapshot {
        let wave = |i: usize| 16.4 + ((i * 37 % 11) as f32) * 0.22;
        Snapshot {
            fps: 58.0,
            frame_ms: 17.2,
            low1_fps: 49.0,
            generation: (0, false),
            still: None,
            screen_fps: 58.0,
            counted: true,
            times: (0..small::TRACED).map(|i| if i == 24 { 31.0 } else { wave(i) }).collect(),
            dip: false,
            height: h,
        }
    }

    /// The small card in each language, the panels and the shaders' card at 1440p, each as straight
    /// RGBA in `card-{name}-{w}x{h}.rgba` in `WOOL_PANEL_PICTURES`.
    #[test]
    fn card_pictures() {
        let Some(dir) = std::env::var_os("WOOL_PANEL_PICTURES") else {
            return;
        };
        let write = |name: &str, c: &canvas::Canvas| {
            let bytes: Vec<u8> = straight(&c.px).into_iter().flatten().collect();
            std::fs::write(std::path::Path::new(&dir).join(format!("card-{name}-{}x{}.rgba", c.w, c.h)), bytes).expect("written");
        };
        use wool_core::i18n::{format as say, text};
        for lang in ["en", "de", "es", "fr", "pl", "pt-BR", "ru", "tr", "zh-CN", "zh-TW"] {
            wool_core::i18n::set_language(Some(lang));
            let hide = say("alert.hide", &[&"F11"]);
            let shown = [
                ("f9", text("overlay.report_saved").to_owned(), text("overlay.report_where").to_owned(), false),
                ("bad", say("alert.vram.title", &[&"15.2", &"15.4"]), format!("{} {hide}", text("alert.vram.fix")), true),
                ("rt", text("look.max_rt.stopped_title").to_owned(), format!("{} {hide}", text("look.max_rt.stopped")), true),
            ];
            for (name, title, line, bad) in &shown {
                write(&format!("{name}-{lang}"), &card::paint(title, line, *bad, (2560, 1440)));
            }
        }
        wool_core::i18n::set_language(Some("en"));
        let pill = Snapshot { fps: 54.0, generation: (2, false), screen_fps: 108.0, ..sample_pill(1440) };
        write("f2-small", &small::paint(&pill, 1440));
        write("f2-medium", &medium::paint(&sample_medium(1440)));
        write("shaders", &progress::paint(&progress::Progress { made: 23036, of: 60621, left: Some(170), waiting: true }, 1440));
        write("shaders-pill", &progress::paint(&progress::Progress { made: 18, of: 30, left: None, waiting: false }, 1440));
        wool_core::i18n::set_language(None);
    }

    /// The medium panel on a purple ground, as `medium-{w}x{h}.ppm` in `WOOL_PANEL_PICTURES`,
    /// and its opening from the pill as `open-{ms}.ppm` (1920 x 1080).
    #[test]
    fn medium_pictures() {
        let Some(dir) = std::env::var_os("WOOL_PANEL_PICTURES") else {
            return;
        };
        for (w, h) in [(1920u32, 1080u32), (2560, 1440), (3840, 2160)] {
            over_ground(&dir, &format!("medium-{w}x{h}.ppm"), &medium::paint(&sample_medium(h)), (w, h));
        }
        let figures = small::paint_with(&sample_pill(1080), 1080, false);
        for t in [0, 60, 150, 300, 450, 600, 950] {
            over_ground(&dir, &format!("open-{t}.ppm"), &opening(&sample_medium(1080), &figures, t as f32), (1920, 1080));
        }
    }

    /// The panels while frame generation stands still, in each language, as `still-*.ppm` there.
    #[test]
    fn standing_still_pictures() {
        use crate::fgstill::Why;
        let Some(dir) = std::env::var_os("WOOL_PANEL_PICTURES") else {
            return;
        };
        for lang in ["en", "de", "ru", "fr", "zh-CN"] {
            wool_core::i18n::set_language(Some(lang));
            for (name, why) in [("window", Why::Window), ("nothing", Why::Nothing)] {
                let pill = Snapshot { fps: 54.0, generation: (2, false), screen_fps: 54.0, still: Some(why), ..sample_pill(1080) };
                over_ground(&dir, &format!("still-{name}-small-{lang}.ppm"), &small::paint(&pill, 1080), (1920, 1080));
                let card = Medium { rate: Some((54.0, 18.5)), shown: Some(54.0), still: Some(why), ..sample_medium(1080) };
                over_ground(&dir, &format!("still-{name}-medium-{lang}.ppm"), &medium::paint(&card), (1920, 1080));
            }
        }
        wool_core::i18n::set_language(None);
    }

    /// `canvas` in the panels' corner of a purple ground `w` by `h`, written as a PPM.
    fn over_ground(dir: &std::ffi::OsStr, name: &str, canvas: &canvas::Canvas, (w, h): (u32, u32)) {
        let shown = straight(&canvas.px);
        let mut px: Vec<[u8; 3]> = (0..w * h)
            .map(|i| {
                let (x, y) = ((i % w) as f32 / w as f32, (i / w) as f32 / h as f32);
                [(90.0 + 80.0 * x) as u8, (60.0 + 40.0 * y) as u8, (140.0 + 60.0 * (1.0 - y)) as u8]
            })
            .collect();
        let (x0, y0) = super::super::panels::place((canvas.w, canvas.h), (w, h), (14 * h).div_ceil(941));
        for y in 0..canvas.h.min(h.saturating_sub(y0)) {
            for x in 0..canvas.w.min(w.saturating_sub(x0)) {
                let [r, g, b, a] = shown[(y * canvas.w + x) as usize];
                let d = &mut px[((y0 + y) * w + x0 + x) as usize];
                let mix = |o: u8, c: u8| {
                    ((u32::from(c) * u32::from(a) + u32::from(o) * (255 - u32::from(a))) / 255) as u8
                };
                *d = [mix(d[0], r), mix(d[1], g), mix(d[2], b)];
            }
        }
        let mut out = format!("P6 {w} {h} 255\n").into_bytes();
        out.extend(px.iter().flatten());
        std::fs::write(std::path::Path::new(dir).join(name), out).expect("written");
    }
}
