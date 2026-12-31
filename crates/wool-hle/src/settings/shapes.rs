//! Flat shapes painted on the CPU, for wooL's own drawings (`super::drawings`):
//! paths of straight and curved lines, filled with a colour or a gradient, with
//! smooth edges at any size.

/// A colour, red, green and blue from 0 to 255.
pub(super) type Ink = [f32; 3];

/// The colour written `0xRRGGBB`.
pub(super) const fn ink(rgb: u32) -> Ink {
    [
        (rgb >> 16 & 0xFF) as f32,
        (rgb >> 8 & 0xFF) as f32,
        (rgb & 0xFF) as f32,
    ]
}

/// `a`, `t` of the way to `b`.
pub(super) fn blend(a: Ink, b: Ink, t: f32) -> Ink {
    [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t)
}

pub(super) type Point = (f32, f32);

/// Where a shape's own places lie on the board: moved, scaled as one, and
/// turned over from left to right if `sx` is negative.
#[derive(Clone, Copy)]
pub(super) struct Place {
    x: f32,
    y: f32,
    sx: f32,
    sy: f32,
}

impl Place {
    fn of(&self, (x, y): Point) -> Point {
        (self.x + x * self.sx, self.y + y * self.sy)
    }
}

/// What a shape is filled with.
#[derive(Clone, Copy)]
pub(super) enum Fill<'a> {
    Flat(Ink, f32),
    /// Colours, and how solid each is, along the line from the first point to the second.
    Along(Point, Point, &'a [(f32, Ink, f32)]),
    /// Of one colour, as solid as said at the middle and gone at the radius.
    Glow(Point, f32, Ink, f32),
}

/// A shape: closed outlines. What any of them goes around is inside.
#[derive(Clone, Default)]
pub(super) struct Path(Vec<Vec<Point>>);

impl Path {
    /// The path written as in an SVG file, with `M`, `L`, `Q`, `C` and `Z` and
    /// places that are not relative.
    pub(super) fn of(text: &str) -> Path {
        let mut path = Path::default();
        let mut words = text.split_ascii_whitespace().peekable();
        while let Some(command) = words.next() {
            let mut point = || {
                let mut n = || words.next().and_then(|w| w.parse::<f32>().ok());
                Some((n()?, n()?))
            };
            let line = path.0.last_mut();
            match (command, line) {
                ("M", _) => {
                    let Some(p) = point() else { break };
                    path.0.push(vec![p]);
                }
                ("L", Some(line)) => {
                    let Some(p) = point() else { break };
                    line.push(p);
                }
                ("Q", Some(line)) => {
                    let (Some(b), Some(c)) = (point(), point()) else {
                        break;
                    };
                    let a = line[line.len() - 1];
                    line.extend(steps(12).map(|t| bend(a, b, c, t)));
                }
                ("C", Some(line)) => {
                    let (Some(b), Some(c), Some(d)) = (point(), point(), point()) else {
                        break;
                    };
                    let a = line[line.len() - 1];
                    line.extend(steps(16).map(|t| between(bend(a, b, c, t), bend(b, c, d, t), t)));
                }
                _ => {}
            }
        }
        path
    }

    pub(super) fn polygon(points: &[Point]) -> Path {
        let mut path = Path::default();
        path.piece(points.to_vec());
        path
    }

    pub(super) fn oval((x, y): Point, rx: f32, ry: f32) -> Path {
        let around = (0..72).map(|n| (n as f32 * std::f32::consts::TAU / 72.0).sin_cos());
        Path(vec![
            around.map(|(s, c)| (x + rx * c, y + ry * s)).collect(),
        ])
    }

    /// The box between two corners, its own corners round.
    pub(super) fn slab((x0, y0): Point, (x1, y1): Point, round: f32) -> Path {
        let r = round.min((x1 - x0) / 2.0).min((y1 - y0) / 2.0).max(0.0);
        let corners = [
            (x1 - r, y1 - r),
            (x0 + r, y1 - r),
            (x0 + r, y0 + r),
            (x1 - r, y0 + r),
        ];
        let quarter = std::f32::consts::FRAC_PI_2;
        let mut line = Vec::new();
        for (n, (x, y)) in corners.into_iter().enumerate() {
            for t in 0..=8 {
                let (s, c) = ((n as f32 + t as f32 / 8.0) * quarter).sin_cos();
                line.push((x + r * c, y + r * s));
            }
        }
        Path(vec![line])
    }

    /// A line through `points`, `wide` across, its ends round.
    pub(super) fn line(points: &[Point], wide: f32) -> Path {
        let mut path = Path::default();
        for p in points {
            path.piece(Path::oval(*p, wide / 2.0, wide / 2.0).0.remove(0));
        }
        for w in points.windows(2) {
            let (a, b) = (w[0], w[1]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let k = wide / 2.0 / dx.hypot(dy).max(1e-6);
            let (nx, ny) = (-dy * k, dx * k);
            path.piece(vec![
                (a.0 + nx, a.1 + ny),
                (b.0 + nx, b.1 + ny),
                (b.0 - nx, b.1 - ny),
                (a.0 - nx, a.1 - ny),
            ]);
        }
        path
    }

    /// Adds an outline, turned the way all of a shape's are: overlapping ones
    /// add up and never take from each other.
    pub(super) fn piece(&mut self, mut points: Vec<Point>) {
        let n = points.len();
        let area: f32 = (0..n)
            .map(|i| {
                let (a, b) = (points[i], points[(i + 1) % n]);
                a.0 * b.1 - b.0 * a.1
            })
            .sum();
        if area < 0.0 {
            points.reverse();
        }
        self.0.push(points);
    }

    /// Its first outline: the line it was written as, for [`Path::line`].
    pub(super) fn points(&self) -> &[Point] {
        self.0.first().map_or(&[], |line| line)
    }

    /// `other` too.
    pub(super) fn add(&mut self, other: Path) {
        other.0.into_iter().for_each(|line| self.piece(line));
    }

    pub(super) fn turned(mut self, about: Point, by: f32) -> Path {
        let (s, c) = by.sin_cos();
        for p in self.0.iter_mut().flatten() {
            let (x, y) = (p.0 - about.0, p.1 - about.1);
            *p = (about.0 + x * c - y * s, about.1 + x * s + y * c);
        }
        self
    }
}

fn steps(n: usize) -> impl Iterator<Item = f32> {
    (1..=n).map(move |i| i as f32 / n as f32)
}

fn between(a: Point, b: Point, t: f32) -> Point {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

/// The place `t` along the curve from `a` to `c` that `b` pulls.
pub(super) fn bend(a: Point, b: Point, c: Point, t: f32) -> Point {
    between(between(a, b, t), between(b, c, t), t)
}

/// What is painted on, [`Board::WIDE`] by [`Board::HIGH`] of its own places
/// whatever its size in pixels.
pub(super) struct Board {
    width: usize,
    height: usize,
    pixels: Vec<Ink>,
    place: Place,
}

/// Rows a pixel is looked at in for its share of a shape.
const FINE: usize = 5;

impl Board {
    pub(super) const WIDE: f32 = 1600.0;
    pub(super) const HIGH: f32 = 900.0;

    pub(super) fn new(width: usize, height: usize) -> Board {
        let (sx, sy) = (width as f32 / Board::WIDE, height as f32 / Board::HIGH);
        Board {
            width,
            height,
            pixels: vec![[0.0; 3]; width * height],
            place: Place {
                x: 0.0,
                y: 0.0,
                sx,
                sy,
            },
        }
    }

    /// Paints with `work` about the place `at`, `scale` as large and turned
    /// over if `over`.
    pub(super) fn at(&mut self, at: Point, scale: f32, over: bool, work: impl FnOnce(&mut Board)) {
        let before = self.place;
        let (x, y) = before.of(at);
        self.place = Place {
            x,
            y,
            sx: before.sx * if over { -scale } else { scale },
            sy: before.sy * scale,
        };
        work(self);
        self.place = before;
    }

    pub(super) fn flat(&mut self, path: &Path, ink: Ink) {
        self.fill(path, Fill::Flat(ink, 1.0));
    }

    /// `path` from `top` at the height `y0` to `foot` at `y1`.
    pub(super) fn down(&mut self, path: &Path, y0: f32, top: Ink, y1: f32, foot: Ink) {
        let stops = [(0.0, top, 1.0), (1.0, foot, 1.0)];
        self.fill(path, Fill::Along((0.0, y0), (0.0, y1), &stops));
    }

    pub(super) fn fill(&mut self, path: &Path, fill: Fill) {
        // Its sides, by the row they start in; level ones bound nothing.
        struct Side {
            top: f32,
            foot: f32,
            x: f32,
            lean: f32,
            way: i32,
        }
        let mut sides = Vec::new();
        for line in &path.0 {
            for i in 0..line.len() {
                let a = self.place.of(line[i]);
                let b = self.place.of(line[(i + 1) % line.len()]);
                let (way, a, b) = if a.1 <= b.1 { (1, a, b) } else { (-1, b, a) };
                if b.1 > a.1 && b.1 > 0.0 && a.1 < self.height as f32 {
                    sides.push(Side {
                        top: a.1,
                        foot: b.1,
                        x: a.0,
                        lean: (b.0 - a.0) / (b.1 - a.1),
                        way,
                    });
                }
            }
        }
        sides.sort_unstable_by(|a, b| a.top.total_cmp(&b.top));
        let Some(first) = sides.first() else { return };
        let first = first.top.max(0.0) as usize;
        let last = sides.iter().fold(0.0f32, |m, s| m.max(s.foot));
        let last = (last.ceil() as usize).min(self.height);
        let colour = self.colours(fill);
        let (mut next, mut open) = (0, Vec::<usize>::new());
        let mut crossed: Vec<(f32, i32)> = Vec::new();
        // How much more of each pixel is covered than of the one before it.
        let mut more = vec![0.0f32; self.width + 2];
        for y in first..last {
            let (mut from, mut to) = (self.width, 0);
            for f in 0..FINE {
                let mid = y as f32 + (f as f32 + 0.5) / FINE as f32;
                while next < sides.len() && sides[next].top <= mid {
                    open.push(next);
                    next += 1;
                }
                open.retain(|&s| sides[s].foot > mid);
                crossed.clear();
                crossed.extend(open.iter().map(|&s| {
                    let s = &sides[s];
                    (s.x + (mid - s.top) * s.lean, s.way)
                }));
                crossed.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
                let (mut around, mut start) = (0, 0.0);
                for &(x, way) in &crossed {
                    let x = x.clamp(0.0, self.width as f32);
                    if around == 0 {
                        start = x;
                    }
                    around += way;
                    if around == 0 && x > start {
                        for (x, sign) in [(start, 1.0), (x, -1.0)] {
                            let (i, part) = (x as usize, x.fract());
                            more[i] += sign * (1.0 - part);
                            more[i + 1] += sign * part;
                        }
                        from = from.min(start as usize);
                        to = to.max(x as usize + 1);
                    }
                }
            }
            if from >= to {
                continue;
            }
            let row = &mut self.pixels[y * self.width..][..self.width];
            let mut cover = 0.0;
            let plain = colour.of_row(y);
            for x in from..to.min(self.width) {
                cover += more[x];
                if cover > 1e-3 {
                    let (ink, solid) = plain.unwrap_or_else(|| colour.of(x, y));
                    let a = (cover / FINE as f32).min(1.0) * solid;
                    row[x] = blend(row[x], ink, a);
                }
            }
            more[from..=(to + 1).min(self.width + 1)].fill(0.0);
        }
    }

    fn colours<'a>(&self, fill: Fill<'a>) -> Colours<'a> {
        match fill {
            Fill::Flat(ink, solid) => Colours::Flat(ink, solid),
            Fill::Along(a, b, stops) => {
                let (a, b) = (self.place.of(a), self.place.of(b));
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let long = (dx * dx + dy * dy).max(1e-6);
                let (kx, ky) = (dx / long, dy / long);
                Colours::Along(kx, ky, -(a.0 * kx + a.1 * ky), stops)
            }
            Fill::Glow(at, r, ink, solid) => {
                Colours::Glow(self.place.of(at), r * self.place.sy, ink, solid)
            }
        }
    }

    /// The picture, its shades spread among neighbours: a gradient this slow
    /// would show steps.
    pub(super) fn finish(self) -> Vec<[u8; 3]> {
        const SPREAD: [[f32; 4]; 4] = [
            [0.0, 8.0, 2.0, 10.0],
            [12.0, 4.0, 14.0, 6.0],
            [3.0, 11.0, 1.0, 9.0],
            [15.0, 7.0, 13.0, 5.0],
        ];
        let width = self.width;
        self.pixels
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let spread = (SPREAD[i / width % 4][i % width % 4] + 0.5) / 16.0;
                p.map(|v| (v + spread) as u8)
            })
            .collect()
    }
}

/// A fill, with its places in pixels.
enum Colours<'a> {
    Flat(Ink, f32),
    Along(f32, f32, f32, &'a [(f32, Ink, f32)]),
    Glow(Point, f32, Ink, f32),
}

impl Colours<'_> {
    fn of(&self, x: usize, y: usize) -> (Ink, f32) {
        let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
        match *self {
            Colours::Flat(ink, solid) => (ink, solid),
            Colours::Along(kx, ky, k, stops) => stop(stops, x * kx + y * ky + k),
            Colours::Glow(at, r, ink, solid) => {
                let far = ((x - at.0).hypot(y - at.1) / r.max(1e-6)).min(1.0);
                (ink, solid * (1.0 - far) * (1.0 - far))
            }
        }
    }

    /// The colour of all of row `y`, if it is one.
    fn of_row(&self, y: usize) -> Option<(Ink, f32)> {
        match self {
            Colours::Flat(..) => Some(self.of(0, y)),
            Colours::Along(kx, ..) if *kx == 0.0 => Some(self.of(0, y)),
            _ => None,
        }
    }
}

fn stop(stops: &[(f32, Ink, f32)], t: f32) -> (Ink, f32) {
    let n = stops.partition_point(|s| s.0 <= t);
    match (n.checked_sub(1).map(|n| stops[n]), stops.get(n)) {
        (Some(a), Some(b)) => {
            let t = (t - a.0) / (b.0 - a.0);
            (blend(a.1, b.1, t), a.2 + (b.2 - a.2) * t)
        }
        (Some(s), None) => (s.1, s.2),
        (None, s) => s.map_or(([0.0; 3], 0.0), |s| (s.1, s.2)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How much of a black board 320 x 180 is white with `path` on it, in its own places.
    fn covered(path: &Path) -> f32 {
        let mut b = Board::new(320, 180);
        b.flat(path, [255.0; 3]);
        let sum: f32 = b.pixels.iter().map(|p| p[0] / 255.0).sum();
        sum * 25.0
    }

    #[test]
    fn shapes_cover_what_they_should() {
        let near = |a: f32, b: f32| assert!((a - b).abs() < b * 0.01, "{a} {b}");
        near(covered(&Path::oval((800.0, 450.0), 200.0, 100.0)), 62_752.0);
        near(
            covered(&Path::slab((100.0, 100.0), (503.0, 301.0), 0.0)),
            81_003.0,
        );
        near(
            covered(&Path::of("M 100 100 L 500 100 L 100 500 Z")),
            80_000.0,
        );
        // What two pieces both cover counts once, whichever way they were written.
        let mut two = Path::polygon(&[
            (100.0, 100.0),
            (500.0, 100.0),
            (500.0, 500.0),
            (100.0, 500.0),
        ]);
        two.piece(vec![
            (300.0, 100.0),
            (300.0, 500.0),
            (700.0, 500.0),
            (700.0, 100.0),
        ]);
        near(covered(&two), 240_000.0);
        near(
            covered(&Path::line(&[(200.0, 300.0), (600.0, 300.0)], 40.0)),
            17_254.0,
        );
        // Past the board's sides: what there is of it, and nothing of what is not on it.
        near(
            covered(&Path::slab((-500.0, -500.0), (400.0, 90.0), 0.0)),
            36_000.0,
        );
        assert_eq!(
            covered(&Path::slab((1700.0, 0.0), (1900.0, 900.0), 0.0)),
            0.0
        );
        assert_eq!(
            covered(&Path::slab((0.0, -90.0), (1600.0, -10.0), 0.0)),
            0.0
        );
        for nothing in ["", "L 1 2", "M 5", "M 1 1 Z", "M 0 0 C 1 1 2", "word"] {
            assert_eq!(covered(&Path::of(nothing)), 0.0, "{nothing}");
        }
    }

    #[test]
    fn a_shape_turned_over_is_the_other_way_around() {
        let shape = Path::of("M 0 0 L 300 0 L 0 300 Z");
        let paint = |over| {
            let mut b = Board::new(160, 90);
            b.at((800.0, 300.0), 1.0, over, |b| b.flat(&shape, [255.0; 3]));
            b.finish()
        };
        let (there, back) = (paint(false), paint(true));
        assert!(there != back);
        for (a, b) in there.chunks(160).zip(back.chunks(160)) {
            for (a, b) in a.iter().zip(b.iter().rev()) {
                assert!(a[0].abs_diff(b[0]) <= 2);
            }
        }
    }
}
