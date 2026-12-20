//! The painted panels' picture: shapes and texts (the built-in Rubik and Windows' own fonts,
//! through GDI) drawn on the processor into a premultiplied RGBA picture, which a small pixel
//! program blends over the swap chain's buffer.

use std::cell::RefCell;

/// A premultiplied RGBA picture (bytes R, G, B, A).
pub(crate) struct Canvas {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>,
    /// The layout's scale: pixels a reference unit.
    pub k: f32,
    /// Where the panel itself is on the picture (x, y, width, height): the rest is room for its
    /// shadow.
    pub panel: (f32, f32, f32, f32),
}

/// A text's face (Verdana where Windows has not got the one asked for).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum Face {
    #[default]
    Plain,
    /// Rubik, the launcher's face, built in ([`rubik`]).
    Rubik,
    /// Inter, the performance panels' face, built in one file a weight ([`inter`]).
    Inter,
    /// Segoe UI, whose links reach Windows' Chinese, Japanese and Korean faces.
    Ui,
}

impl Face {
    /// The name Windows knows it by, and gives back.
    fn name(self) -> &'static str {
        match self {
            Face::Plain => "Verdana",
            Face::Rubik => "Rubik",
            Face::Inter => "Inter",
            Face::Ui => "Segoe UI",
        }
    }

    /// The name Windows knows the face of `weight` by: Inter's weights between regular and
    /// bold, and above bold, are families of their own.
    fn name_at(self, weight: i32) -> &'static str {
        match (self, weight) {
            (Face::Inter, 500) => "Inter Medium",
            (Face::Inter, 600) => "Inter SemiBold",
            (Face::Inter, 800..) => "Inter ExtraBold",
            _ => self.name(),
        }
    }

    /// How far its cell's top is above its baseline, as a share of the size (its Windows
    /// ascent).
    pub fn ascent(self) -> f32 {
        match self {
            Face::Inter => 1984.0 / 2048.0,
            Face::Ui => 2210.0 / 2048.0,
            Face::Plain => 2059.0 / 2048.0,
            Face::Rubik => 0.935,
        }
    }
}

impl Canvas {
    pub fn new(w: u32, h: u32) -> Canvas {
        Canvas {
            w,
            h,
            px: vec![0; (w * h * 4) as usize],
            k: 1.0,
            panel: (0.0, 0.0, w as f32, h as f32),
        }
    }

    /// `color` at `alpha` over what is there, at one pixel.
    fn put(&mut self, x: i32, y: i32, [r, g, b]: [u8; 3], alpha: f32) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 || alpha <= 0.0 {
            return;
        }
        let a = alpha.min(1.0);
        let i = ((y as u32 * self.w + x as u32) * 4) as usize;
        let keep = 1.0 - a;
        let p = &mut self.px[i..i + 4];
        p[0] = (f32::from(r) * a + f32::from(p[0]) * keep).round() as u8;
        p[1] = (f32::from(g) * a + f32::from(p[1]) * keep).round() as u8;
        p[2] = (f32::from(b) * a + f32::from(p[2]) * keep).round() as u8;
        p[3] = (255.0 * a + f32::from(p[3]) * keep).round() as u8;
    }

    /// `text` in `face` as asked (no halo: for a panel with a backdrop of its own), its cell's
    /// top at `y`; returns its width. Figures keep one width each, so a changing count stays put.
    #[allow(clippy::too_many_arguments)]
    pub fn label(&mut self, face: Face, x: f32, y: f32, size: f32, weight: i32, color: [u8; 3], text: &str) -> f32 {
        self.label_ex(face, (x, y), (size, weight, 0.0), (color, 1.0), text)
    }

    /// [`Canvas::label`] with its letters `track` of the size apart (CSS's letter spacing, after
    /// each letter), in `colour` at `alpha`; returns its width.
    pub fn label_ex(&mut self, face: Face, (x, y): (f32, f32), (size, weight, track): (f32, i32, f32), (color, alpha): ([u8; 3], f32), text: &str) -> f32 {
        let Some(found) = glyphs(face, size, weight, track, text) else { return 0.0 };
        let (w, h, mask) = (found.0, found.1, &found.2);
        let (x0, y0) = (x.round() as i32, y.round() as i32);
        for yy in 0..h {
            for xx in 0..w {
                let m = mask[(yy * w + xx) as usize];
                if m > 0 {
                    self.put(x0 + xx as i32, y0 + yy as i32, color, alpha * f32::from(m) / 255.0);
                }
            }
        }
        w.saturating_sub(ROOM_AFTER) as f32
    }

    /// How wide [`Canvas::label`] draws `text`.
    pub fn measure(face: Face, size: f32, weight: i32, text: &str) -> f32 {
        Canvas::measure_ex(face, (size, weight, 0.0), text)
    }

    /// How wide [`Canvas::label_ex`] draws `text`.
    pub fn measure_ex(face: Face, (size, weight, track): (f32, i32, f32), text: &str) -> f32 {
        glyphs(face, size, weight, track, text).map_or(0.0, |g| g.0.saturating_sub(ROOM_AFTER) as f32)
    }

    /// A rectangle with corners of radius `r`, smoothed at its edges; `paint` gives the colour
    /// and opacity at each point (0 to 1 across and down the rectangle).
    pub fn rounded(&mut self, (x, y, w, h): (f32, f32, f32, f32), r: f32, paint: impl Fn(f32, f32) -> ([u8; 3], f32)) {
        self.each_near((x, y, w, h), 1.0, |c, px, py| {
            let cover = (0.5 - rounded_distance((x, y, w, h), r, px, py)).clamp(0.0, 1.0);
            if cover > 0.0 {
                let (colour, alpha) = paint(((px - x) / w).clamp(0.0, 1.0), ((py - y) / h).clamp(0.0, 1.0));
                c.put(px as i32, py as i32, colour, alpha * cover);
            }
        });
    }

    /// A soft shadow of such a rectangle, `blur` wide, `alpha` at its edge.
    pub fn shadow(&mut self, (x, y, w, h): (f32, f32, f32, f32), r: f32, blur: f32, colour: [u8; 3], alpha: f32) {
        self.each_near((x, y, w, h), blur, |c, px, py| {
            let d = rounded_distance((x, y, w, h), r, px, py);
            let t = (1.0 - (d + blur * 0.25) / (blur * 1.25)).clamp(0.0, 1.0);
            c.put(px as i32, py as i32, colour, alpha * t * t);
        });
    }

    /// Lines of `width` with round ends, smoothed: where they meet the colour is laid once.
    pub fn strokes(&mut self, lines: &[((f32, f32), (f32, f32))], width: f32, colour: [u8; 3]) {
        self.strokes_alpha(lines, width, colour, 1.0);
    }

    /// [`Canvas::strokes`] at `alpha`.
    pub fn strokes_alpha(&mut self, lines: &[((f32, f32), (f32, f32))], width: f32, colour: [u8; 3], alpha: f32) {
        let xs = lines.iter().flat_map(|l| [l.0.0, l.1.0]);
        let ys = lines.iter().flat_map(|l| [l.0.1, l.1.1]);
        let (x0, x1) = xs.fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v), b.max(v)));
        let (y0, y1) = ys.fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v), b.max(v)));
        self.each_near((x0, y0, x1 - x0, y1 - y0), width, |c, px, py| {
            let d = lines.iter().map(|&(a, b)| segment_distance(a, b, (px, py))).fold(f32::MAX, f32::min);
            let cover = (width / 2.0 + 0.5 - d).clamp(0.0, 1.0);
            c.put(px as i32, py as i32, colour, alpha * cover);
        });
    }

    /// The launcher's card glass's light edges on such a rectangle, as its CSS has them
    /// (`inset 0 1px 0` white at .10 and `inset 3px 5px 0 -3px` white at .18): a light
    /// band about two pixels deep along the top, fading down the sides.
    pub fn card_edges(&mut self, rect: (f32, f32, f32, f32), r: f32, k: f32) {
        let d = |px: f32, py: f32| rounded_distance(rect, r, px, py);
        self.each_near(rect, 1.0, |c, px, py| {
            let here = d(px, py);
            let cover = (0.5 - here).clamp(0.0, 1.0);
            if cover <= 0.0 {
                return;
            }
            let depth = (-here).max(0.0);
            let up = (d(px, py - 0.5) - d(px, py + 0.5)).max(0.0);
            let band = |width: f32| (1.0 - depth / width).clamp(0.0, 1.0);
            let light = (0.10 * band(k) + 0.18 * band(2.0 * k)) * up;
            c.put(px as i32, py as i32, [0xFF, 0xFF, 0xFF], light * cover);
        });
    }

    /// An arc around `centre` of radius `r` (to its middle), `width` thick, with round ends: from
    /// `start` (radians from the right, clockwise, y down) over `share` (0 to 1) of `sweep`.
    /// `paint` gives the colour at each pixel from how far along the arc it is (0 to 1) and where
    /// it is.
    #[allow(clippy::too_many_arguments)]
    pub fn arc(&mut self, centre: (f32, f32), r: f32, width: f32, (start, sweep): (f32, f32), share: f32, alpha: f32, paint: impl Fn(f32, f32, f32) -> [u8; 3]) {
        let share = share.clamp(0.0, 1.0);
        if share <= 0.0 {
            return;
        }
        let tau = std::f32::consts::TAU;
        let end = sweep * share;
        let at = |a: f32| (centre.0 + r * a.cos(), centre.1 + r * a.sin());
        let (head, tip) = (at(start), at(start + end));
        let outer = r + width;
        self.each_near((centre.0 - outer, centre.1 - outer, 2.0 * outer, 2.0 * outer), 1.0, |c, px, py| {
            let (dx, dy) = (px - centre.0, py - centre.1);
            let along = (dy.atan2(dx) - start).rem_euclid(tau);
            let d = if end >= tau || along <= end {
                (dx.hypot(dy) - r).abs()
            } else {
                // Past either end: the distance to the nearer round end.
                (px - tip.0).hypot(py - tip.1).min((px - head.0).hypot(py - head.1))
            };
            let cover = (width / 2.0 + 0.5 - d).clamp(0.0, 1.0);
            if cover > 0.0 {
                let t = if along <= end { along / end } else if along > (end + tau) / 2.0 { 0.0 } else { 1.0 };
                c.put(px as i32, py as i32, paint(t, px, py), alpha * cover);
            }
        });
    }

    /// The performance panels' edges on such a rectangle: a hairline all round in white at
    /// `line`, and a light along the top edge in white at `top`, each `k` deep.
    pub fn hairline(&mut self, rect: (f32, f32, f32, f32), r: f32, k: f32, (line, top): (f32, f32)) {
        let d = |px: f32, py: f32| rounded_distance(rect, r, px, py);
        self.each_near(rect, 1.0, |c, px, py| {
            let here = d(px, py);
            let cover = (0.5 - here).clamp(0.0, 1.0);
            if cover <= 0.0 {
                return;
            }
            let band = (1.0 - (-here).max(0.0) / k).clamp(0.0, 1.0);
            let up = (d(px, py - 0.5) - d(px, py + 0.5)).clamp(0.0, 1.0);
            let light = band * (line + top * up);
            c.put(px as i32, py as i32, [0xFF, 0xFF, 0xFF], light.min(1.0) * cover);
        });
    }

    /// The picture blurred by a box `radius` pixels each way, `passes` times (three come close
    /// to a gaussian).
    pub fn blur(&mut self, radius: f32, passes: u32) {
        let n = radius.round().max(1.0) as i32;
        let (w, h) = (self.w as i32, self.h as i32);
        for _ in 0..passes {
            for (len, lines, step, line_step) in [(w, h, 4, w * 4), (h, w, w * 4, 4)] {
                let mut row = vec![[0u32; 4]; len as usize];
                for l in 0..lines {
                    let base = l * line_step;
                    for i in 0..len {
                        let at = (base + i * step) as usize;
                        row[i as usize] = std::array::from_fn(|ch| u32::from(self.px[at + ch]));
                    }
                    let mut sum = [0u32; 4];
                    let span = (2 * n + 1) as u32;
                    for i in -n..=n {
                        let v = row[i.clamp(0, len - 1) as usize];
                        (0..4).for_each(|ch| sum[ch] += v[ch]);
                    }
                    for i in 0..len {
                        let at = (base + i * step) as usize;
                        (0..4).for_each(|ch| self.px[at + ch] = (sum[ch] / span) as u8);
                        let (out, inn) = (row[(i - n).clamp(0, len - 1) as usize], row[(i + n + 1).clamp(0, len - 1) as usize]);
                        (0..4).for_each(|ch| sum[ch] = sum[ch] + inn[ch] - out[ch]);
                    }
                }
            }
        }
    }

    /// `src` (premultiplied, the same size) at `alpha` over this picture.
    pub fn over(&mut self, src: &Canvas, alpha: f32) {
        for (d, s) in self.px.chunks_exact_mut(4).zip(src.px.chunks_exact(4)) {
            let sa = f32::from(s[3]) * alpha / 255.0;
            if sa > 0.0 {
                for n in 0..4 {
                    d[n] = (f32::from(s[n]) * alpha + f32::from(d[n]) * (1.0 - sa)).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
    }

    /// Calls `f` with each pixel's middle within `margin` of the rectangle.
    fn each_near(&mut self, (x, y, w, h): (f32, f32, f32, f32), margin: f32, mut f: impl FnMut(&mut Canvas, f32, f32)) {
        let (xa, ya) = (((x - margin).floor().max(0.0)) as u32, ((y - margin).floor().max(0.0)) as u32);
        let xb = ((x + w + margin).ceil().max(0.0) as u32).min(self.w);
        let yb = ((y + h + margin).ceil().max(0.0) as u32).min(self.h);
        for py in ya..yb {
            for px in xa..xb {
                f(self, px as f32 + 0.5, py as f32 + 0.5);
            }
        }
    }
}

/// The room [`Gdi::draw`] leaves right of a text, for what reaches past it.
const ROOM_AFTER: u32 = 4;

/// How far a point is outside a rectangle with corners of radius `r` (negative inside).
fn rounded_distance((x, y, w, h): (f32, f32, f32, f32), r: f32, px: f32, py: f32) -> f32 {
    let r = r.min(w / 2.0).min(h / 2.0);
    let (hx, hy) = (w / 2.0 - r, h / 2.0 - r);
    let (dx, dy) = ((px - (x + w / 2.0)).abs() - hx, (py - (y + h / 2.0)).abs() - hy);
    (dx.max(0.0).hypot(dy.max(0.0))) + dx.max(dy).min(0.0) - r
}

/// How far `p` is from the line from `a` to `b`.
fn segment_distance(a: (f32, f32), b: (f32, f32), p: (f32, f32)) -> f32 {
    let (bx, by) = (b.0 - a.0, b.1 - a.1);
    let (px, py) = (p.0 - a.0, p.1 - a.1);
    let along = ((px * bx + py * by) / (bx * bx + by * by).max(f32::EPSILON)).clamp(0.0, 1.0);
    (px - bx * along).hypot(py - by * along)
}

/// A text's coverage in `face`, from this thread's GDI.
fn glyphs(face: Face, size: f32, weight: i32, track: f32, text: &str) -> Option<std::rc::Rc<(u32, u32, Vec<u8>)>> {
    match face {
        Face::Rubik => rubik(),
        Face::Inter => inter(),
        _ => {}
    }
    GDI.with(|g| {
        let mut g = g.borrow_mut();
        let g = g.get_or_insert_with(Gdi::new);
        g.choose(face);
        g.cached(size, weight, track, text)
    })
}

/// Hands Windows the built-in Inter for this process' GDI, once: a file a weight (GDI does not
/// choose a weight of a variable font).
fn inter() {
    static ADDED: std::sync::Once = std::sync::Once::new();
    ADDED.call_once(|| {
        const FONTS: [&[u8]; 5] = [
            include_bytes!("Inter-Regular.ttf"),
            include_bytes!("Inter-Medium.ttf"),
            include_bytes!("Inter-SemiBold.ttf"),
            include_bytes!("Inter-Bold.ttf"),
            include_bytes!("Inter-ExtraBold.ttf"),
        ];
        for font in FONTS {
            let fonts = 0u32;
            // SAFETY: the font's bytes and their length; Windows copies them.
            let added = unsafe {
                windows_sys::Win32::Graphics::Gdi::AddFontMemResourceEx(font.as_ptr().cast(), font.len() as u32, std::ptr::null(), &fonts)
            };
            if added.is_null() {
                tracing::warn!("overlay: the built-in Inter is not taken, panels fall back to Segoe UI");
            }
        }
    });
}

/// Hands Windows the built-in Rubik for this process' GDI, once.
fn rubik() {
    static ADDED: std::sync::Once = std::sync::Once::new();
    ADDED.call_once(|| {
        const FONT: &[u8] = include_bytes!("Rubik.ttf");
        let fonts = 0u32;
        // SAFETY: the font's bytes and their length; Windows copies them.
        let added = unsafe {
            windows_sys::Win32::Graphics::Gdi::AddFontMemResourceEx(
                FONT.as_ptr().cast(),
                FONT.len() as u32,
                std::ptr::null(),
                &fonts,
            )
        };
        if added.is_null() {
            tracing::warn!("overlay: the built-in Rubik is not taken, panels fall back to Segoe UI");
        }
    });
}

fn is_digit(unit: u16) -> bool {
    (u16::from(b'0')..=u16::from(b'9')).contains(&unit)
}

/// Whether a text is laid out digit by digit: Segoe UI's semibold digits differ in width (its
/// regular and bold ones do not). (Not with a surrogate pair, which must not be split.)
fn tabular(weight: i32, wide: &[u16]) -> bool {
    weight == 600
        && wide.iter().any(|&u| is_digit(u))
        && !wide.iter().any(|u| (0xD800..0xE000).contains(u))
}

thread_local! {
    static GDI: RefCell<Option<Gdi>> = const { RefCell::new(None) };
}

/// A memory device context with a 32-bit picture to draw text into, and the fonts made so far.
struct Gdi {
    dc: windows_sys::Win32::Graphics::Gdi::HDC,
    bits: *mut u8,
    bitmap: windows_sys::Win32::Graphics::Gdi::HBITMAP,
    bw: u32,
    bh: u32,
    fonts: Vec<((Face, u32, i32), windows_sys::Win32::Graphics::Gdi::HFONT)>,
    /// The face of the texts now, and which of the narrow ones Windows has (each asked once).
    face: Face,
    found: std::collections::HashMap<Face, bool>,
    /// Texts drawn before (labels repeat every picture; numbers often do).
    cache: std::collections::HashMap<(Face, u32, i32, i32, String), std::rc::Rc<(u32, u32, Vec<u8>)>>,
}

impl Drop for Gdi {
    /// The painting thread ends with its panel: what it made is given back.
    fn drop(&mut self) {
        use windows_sys::Win32::Graphics::Gdi::{DeleteDC, DeleteObject};
        // SAFETY: our DC, deleted first so that nothing of ours is selected into a live one,
        // then the bitmap and the fonts we made; none is used after.
        unsafe {
            DeleteDC(self.dc);
            DeleteObject(self.bitmap);
            for &(_, font) in &self.fonts {
                DeleteObject(font);
            }
        }
    }
}

impl Gdi {
    fn new() -> Gdi {
        use windows_sys::Win32::Graphics::Gdi::*;
        let (bw, bh) = (4096u32, 512u32);
        // SAFETY: a memory DC and a DIB section of our own, selected into it for the run.
        unsafe {
            let dc = CreateCompatibleDC(std::ptr::null_mut());
            let mut bi: BITMAPINFO = std::mem::zeroed();
            bi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            bi.bmiHeader.biWidth = bw as i32;
            bi.bmiHeader.biHeight = -(bh as i32);
            bi.bmiHeader.biPlanes = 1;
            bi.bmiHeader.biBitCount = 32;
            bi.bmiHeader.biCompression = BI_RGB;
            let mut bits = std::ptr::null_mut();
            let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
            SelectObject(dc, bmp);
            SetBkMode(dc, TRANSPARENT as i32);
            SetTextColor(dc, 0x00FF_FFFF);
            Gdi {
                dc,
                bits: bits.cast(),
                bitmap: bmp,
                bw,
                bh,
                fonts: Vec::new(),
                face: Face::Plain,
                found: std::collections::HashMap::new(),
                cache: std::collections::HashMap::new(),
            }
        }
    }

    /// The face for the texts from here on: `face` if Windows gives it (it gives another for a
    /// name it has not got, which is asked back), else Segoe UI.
    fn choose(&mut self, face: Face) {
        use windows_sys::Win32::Graphics::Gdi::GetTextFaceW;
        if face != Face::Plain && !self.found.contains_key(&face) {
            self.face = face;
            self.font(20.0, 400);
            let mut name = [0u16; 64];
            // SAFETY: our DC, with the font just selected; the buffer and its length.
            let n = unsafe { GetTextFaceW(self.dc, name.len() as i32, name.as_mut_ptr()) };
            let got = String::from_utf16_lossy(&name[..(n.max(0) as usize).min(name.len())]);
            self.found
                .insert(face, got.trim_end_matches('\0') == face.name());
        }
        let here = self.found.get(&face) == Some(&true);
        self.face = if here { face } else { Face::Plain };
    }

    fn font(&mut self, size: f32, weight: i32) {
        use windows_sys::Win32::Graphics::Gdi::*;
        let key = (self.face, size.round() as u32, weight);
        let font = match self.fonts.iter().find(|f| f.0 == key) {
            Some(f) => f.1,
            None => {
                let face: Vec<u16> = self.face.name_at(weight).encode_utf16().chain([0]).collect();
                // SAFETY: a plain font creation; kept for the run.
                let f = unsafe {
                    CreateFontW(
                        -(key.1 as i32),
                        0,
                        0,
                        0,
                        weight,
                        0,
                        0,
                        0,
                        u32::from(DEFAULT_CHARSET),
                        u32::from(OUT_TT_PRECIS),
                        u32::from(CLIP_DEFAULT_PRECIS),
                        u32::from(ANTIALIASED_QUALITY),
                        u32::from(VARIABLE_PITCH | FF_SWISS),
                        face.as_ptr(),
                    )
                };
                self.fonts.push((key, f));
                f
            }
        };
        // SAFETY: our DC and a font of ours.
        unsafe { SelectObject(self.dc, font) };
    }

    /// How many times as large a text of `size` is drawn before it is brought down: GDI fits
    /// small letters to the pixels, which opened holes in words ("Tem p"); drawn large and
    /// averaged down they keep their shapes. Less for a text too tall for the picture.
    fn times(&self, size: f32) -> u32 {
        (self.bh / (size.round().max(1.0) as u32 * 2)).clamp(1, 4)
    }

    /// Where each character of `wide` goes in the font selected when every digit takes the same
    /// room (a narrower one in its middle), and the whole width: a live figure
    /// keeps its size and place as it changes.
    fn places(&self, wide: &[u16], extra: i32) -> (Vec<i32>, u32) {
        use windows_sys::Win32::Graphics::Gdi::GetTextExtentPoint32W;
        // (A character's extent carries the spacing after it: taken off, then added between.)
        let width = |unit: u16| {
            let mut sz = windows_sys::Win32::Foundation::SIZE::default();
            // SAFETY: our DC; one character.
            unsafe { GetTextExtentPoint32W(self.dc, &unit, 1, &mut sz) };
            (sz.cx - extra).max(0)
        };
        let cell = (u16::from(b'0')..=u16::from(b'9'))
            .map(width)
            .max()
            .unwrap_or(0);
        let mut x = 0;
        let places = wide
            .iter()
            .map(|&unit| {
                let own = width(unit);
                let room = if is_digit(unit) { cell } else { own };
                let at = x + (room - own) / 2;
                x += room + extra;
                at
            })
            .collect();
        (places, x.max(0) as u32)
    }

    /// [`Gdi::draw`], kept: a text drawn before is not drawn again.
    fn cached(
        &mut self,
        size: f32,
        weight: i32,
        track: f32,
        text: &str,
    ) -> Option<std::rc::Rc<(u32, u32, Vec<u8>)>> {
        let key = (
            self.face,
            (size * 4.0).round() as u32,
            weight,
            (track * 1000.0).round() as i32,
            text.to_owned(),
        );
        if let Some(found) = self.cache.get(&key) {
            return Some(found.clone());
        }
        if self.cache.len() > 2000 {
            self.cache.clear();
        }
        let made = std::rc::Rc::new(self.draw(size, weight, track, text)?);
        self.cache.insert(key, made.clone());
        Some(made)
    }

    /// The text's coverage, one byte a pixel: (width, height, mask).
    fn draw(&mut self, size: f32, weight: i32, track: f32, text: &str) -> Option<(u32, u32, Vec<u8>)> {
        use windows_sys::Win32::Graphics::Gdi::*;
        if self.dc.is_null() || self.bits.is_null() || text.is_empty() {
            return None;
        }
        let times = self.times(size);
        self.font(size.round() * times as f32, weight);
        let wide: Vec<u16> = text.encode_utf16().collect();
        // The letters' spacing, in the large picture's pixels.
        let extra = (track * size * times as f32).round() as i32;
        let mut sz = windows_sys::Win32::Foundation::SIZE::default();
        // SAFETY: our DC, its DIB's memory (bw x bh x 4 bytes), the string and its length.
        unsafe {
            SetTextCharacterExtra(self.dc, extra);
            GetTextExtentPoint32W(self.dc, wide.as_ptr(), wide.len() as i32, &mut sz);
            let places = ((self.face == Face::Plain && tabular(weight, &wide))
                || (matches!(self.face, Face::Rubik | Face::Inter) && wide.iter().any(|&u| is_digit(u))))
            .then(|| self.places(&wide, extra));
            if let Some((_, total)) = &places {
                sz.cx = *total as i32;
            }
            // The picture's size once brought down (a little room right and under for what
            // reaches past the text's own), and the large one that gives it.
            let (w, h) = (
                ((sz.cx.max(1) as u32).div_ceil(times) + ROOM_AFTER).min(self.bw / times),
                ((sz.cy.max(1) as u32).div_ceil(times) + 2).min(self.bh / times),
            );
            let (lw, lh) = (w * times, h * times);
            for row in 0..lh {
                std::ptr::write_bytes(
                    self.bits.add((row * self.bw * 4) as usize),
                    0,
                    (lw * 4) as usize,
                );
            }
            if let Some((places, _)) = &places {
                for (unit, &at) in wide.iter().zip(places) {
                    TextOutW(self.dc, at, 0, unit, 1);
                }
            } else {
                TextOutW(self.dc, 0, 0, wide.as_ptr(), wide.len() as i32);
            }
            SetTextCharacterExtra(self.dc, 0);
            GdiFlush();
            let mut sum = vec![0u32; (w * h) as usize];
            for row in 0..lh {
                for col in 0..lw {
                    let p = self.bits.add(((row * self.bw + col) * 4) as usize);
                    let cover = (*p).max(*p.add(1)).max(*p.add(2));
                    sum[((row / times) * w + col / times) as usize] += u32::from(cover);
                }
            }
            // (Thin strokes averaged down look faint: lifted a little.)
            let whole = (times * times * 255) as f32;
            let mask = sum
                .iter()
                .map(|&v| ((v as f32 / whole).powf(0.8) * 255.0).round() as u8)
                .collect();
            Some((w, h, mask))
        }
    }
}
