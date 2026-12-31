//! wooL's own drawings for the cards of the add-ons' page (`super::addons`)
//! that have no picture: one of each kind of add-on before a sunset, in the
//! menu's colours and with its palms. All of it is drawn here, of plain shapes
//! (`super::shapes`), and of nothing in particular: no make, no name and no
//! sign of anyone's. Cards of one kind differ by their number among them: in
//! the sky, the colours, the way it faces and some of its shape.
//!
//! A drawing is laid out twice: for the card, where what it is of is in the
//! middle over the card's name, and for the page, where that is at the right,
//! out of the dark the words are on.

use super::addons::Kind;
use super::shapes::{Board, Fill, Ink, Path, Point, bend, blend, ink};

/// The drawing of a `kind`, the `number`-th of its cards, `width` x `height`:
/// for the page if `large`, else for the card.
pub(super) fn draw(
    kind: Kind,
    number: usize,
    (width, height): (usize, usize),
    large: bool,
) -> Vec<[u8; 3]> {
    let mut b = Board::new(width, height);
    let look = Look::of(kind, number);
    let afloat = kind == Kind::Boat;
    let (middle, ground, scale) = match (large, afloat) {
        (true, false) => (1085.0, 655.0, 0.98),
        (true, true) => (1070.0, 640.0, 0.90),
        (false, false) => (800.0, 612.0, 1.10),
        (false, true) => (800.0, 590.0, 1.12),
    };
    scene(&mut b, &look, middle, ground, large, afloat);
    let over = look.over && kind != Kind::Pack;
    let (at, up) = ((middle, ground), (middle, ground - 226.0 * scale));
    match kind {
        Kind::Vehicle => b.at(at, scale, over, |b| car(b, &look)),
        Kind::Boat => b.at(at, scale, over, |b| boat(b, &look)),
        Kind::Shop => b.at(at, scale, false, |b| shop(b, &look)),
        Kind::Robbery => b.at(at, scale, over, |b| robbery(b, &look)),
        Kind::Pack => b.at(at, scale, false, |b| pack(b, &look)),
        Kind::Mods => b.at(at, scale, over, |b| mods(b, &look)),
        Kind::Weapon => b.at(up, scale, over, |b| weapon(b, &look)),
        Kind::Clothes => b.at(up, scale, over, |b| clothes(b, &look)),
    }
    b.finish()
}

/// The dark the menu's palms are of, and shades near it.
const NIGHT: Ink = ink(0x27_0D_34);
const DUSK: Ink = ink(0x42_1A_52);
const IVORY: Ink = ink(0xFF_F1_E2);
const LILAC: Ink = ink(0xD5_A2_D4);
const PINK: Ink = ink(0xFD_74_AF);
const GOLD: Ink = ink(0xFF_C8_66);
const MINT: Ink = ink(0x6F_E0_C8);
const WHITE: Ink = ink(0xFF_FF_FF);

/// What a card's number makes of its drawing.
struct Look {
    number: usize,
    /// From the top of the sky to its foot.
    sky: [Ink; 4],
    sun: [Ink; 2],
    /// What the thing is painted with, and what goes with it.
    paint: Ink,
    trim: Ink,
    over: bool,
}

impl Look {
    fn of(kind: Kind, number: usize) -> Look {
        const SKIES: [[u32; 6]; 5] = [
            [0x2A0F52, 0x6C2284, 0xD2488C, 0xFF9C62, 0xFFE59A, 0xFF6D8E],
            [0x1E0C48, 0x4F2090, 0xA8389C, 0xFF7E98, 0xFFD08A, 0xFF4F93],
            [0x3C1160, 0x8E2C82, 0xEE5C78, 0xFFB468, 0xFFF0B4, 0xFF8466],
            [0x17104E, 0x432C98, 0x9446B4, 0xFF94A8, 0xFFDCA8, 0xF45C9E],
            [0x34125E, 0x7C3498, 0xE8648E, 0xFFC284, 0xFFEFC0, 0xFF7C80],
        ];
        const PAINTS: [[u32; 2]; 5] = [
            [0xFF6F61, 0xFFF1E2],
            [0x35C9C0, 0xFFE2A8],
            [0xFFC24D, 0xFF5F8F],
            [0xF25CA2, 0xFFF1E2],
            [0x8E6BF0, 0xFFC866],
        ];
        // Kinds next to each other do not start alike.
        let from = match kind {
            Kind::Pack => 0,
            Kind::Vehicle => 1,
            Kind::Boat => 3,
            Kind::Weapon => 2,
            Kind::Clothes => 4,
            Kind::Shop => 3,
            Kind::Robbery => 1,
            Kind::Mods => 2,
        };
        let sky = SKIES[(from + number) % SKIES.len()].map(ink);
        let [paint, trim] = PAINTS[(from * 2 + number) % PAINTS.len()].map(ink);
        Look {
            number,
            sky: [sky[0], sky[1], sky[2], sky[3]],
            sun: [sky[4], sky[5]],
            paint,
            trim,
            over: number % 2 == 1,
        }
    }
}

/// Numbers that look like none in particular, the same each time.
fn scattered(seed: usize) -> impl FnMut() -> f32 {
    let mut state = 0x9E37_79B9u32.wrapping_mul(seed as u32 + 1) | 1;
    move || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        (state >> 8) as f32 / (1u32 << 24) as f32
    }
}

// ------------------------------------------------------------- the background

/// The sky, the sun behind `middle`, a town far off, the sea, and the shore
/// from `ground` down with its palms.
fn scene(b: &mut Board, look: &Look, middle: f32, ground: f32, large: bool, afloat: bool) {
    let [top, high, low, foot] = look.sky;
    let mut any = scattered(look.number * 7 + 3);
    let far = ground - 95.0;
    let all = |y0: f32, y1: f32| Path::slab((-10.0, y0), (Board::WIDE + 10.0, y1), 0.0);
    let stops = [
        (0.0, top, 1.0),
        (0.38, high, 1.0),
        (0.74, low, 1.0),
        (1.0, foot, 1.0),
    ];
    b.fill(
        &all(-10.0, far + 1.0),
        Fill::Along((0.0, 0.0), (0.0, far), &stops),
    );
    for _ in 0..46 {
        let (x, y) = (any() * Board::WIDE, any() * any() * far * 0.62);
        let r = 1.2 + any() * 1.8;
        b.fill(
            &Path::oval((x, y), r, r),
            Fill::Flat(IVORY, 0.35 + any() * 0.5),
        );
    }

    // The sun, cut by thin bands that grow downwards.
    let (r, mid) = (300.0, far - 190.0);
    b.fill(
        &Path::oval((middle, mid), r * 2.3, r * 2.3),
        Fill::Glow((middle, mid), r * 2.3, look.sun[0], 0.42),
    );
    let bands = [
        (-1.0, 0.10),
        (0.145, 0.29),
        (0.35, 0.47),
        (0.55, 0.66),
        (0.76, 0.86),
    ];
    for (from, to) in bands {
        let side = |t: f32| (1.0f32 - t * t).max(0.0).sqrt() * r;
        let steps = 56;
        let heights: Vec<f32> = (0..=steps)
            .map(|n| {
                // Closer together at the top, where its side turns fastest.
                let t = n as f32 / steps as f32;
                from + (to - from) * t * t
            })
            .collect();
        let right = heights.iter().map(|&t| (middle + side(t), mid + t * r));
        let left = heights
            .iter()
            .rev()
            .map(|&t| (middle - side(t), mid + t * r));
        let band = Path::polygon(&right.chain(left).collect::<Vec<_>>());
        b.down(&band, mid - r, look.sun[0], mid + r, look.sun[1]);
    }

    // Long flat clouds.
    for n in 0..5 {
        let (x, y) = (any() * Board::WIDE, far * (0.30 + 0.12 * n as f32));
        let wide = 170.0 + any() * 240.0;
        let mut cloud = Path::default();
        for (dx, dy, w) in [(0.0, 0.0, 1.0), (0.22, -13.0, 0.5), (-0.16, 12.0, 0.62)] {
            let (x, y) = (x + dx * wide, y + dy);
            let half = wide * w / 2.0;
            cloud.add(Path::slab((x - half, y), (x + half, y + 15.0), 8.0));
        }
        b.fill(&cloud, Fill::Flat(blend(foot, IVORY, 0.35), 0.30));
    }

    // The town, in two rows.
    for (row, (tall, tone)) in [(150.0, 0.42), (88.0, 0.72)].into_iter().enumerate() {
        let wall = blend(low, NIGHT, tone);
        let mut x = -30.0 - any() * 40.0;
        while x < Board::WIDE {
            let wide = 38.0 + any() * 58.0;
            // Lower before the sun, so that what stands there is clear of it.
            let near = 1.0 - ((x + wide / 2.0 - middle).abs() / 430.0).min(1.0);
            let y = far - tall * (0.35 + 0.65 * any()) * (1.0 - 0.72 * near);
            b.flat(&Path::slab((x, y), (x + wide, far + 2.0), 0.0), wall);
            if any() > 0.6 {
                let mast = x + wide * 0.5;
                b.flat(
                    &Path::slab((mast - 1.5, y - 26.0), (mast + 1.5, y), 0.0),
                    wall,
                );
            }
            if row == 1 {
                let mut wy = y + 12.0;
                while wy < far - 10.0 {
                    for n in 0..(wide / 13.0) as usize {
                        if any() > 0.72 {
                            let wx = x + 7.0 + n as f32 * 13.0;
                            b.fill(
                                &Path::slab((wx, wy), (wx + 5.0, wy + 7.0), 0.0),
                                Fill::Flat(GOLD, 0.75),
                            );
                        }
                    }
                    wy += 15.0;
                }
            }
            x += wide + any() * 14.0;
        }
    }

    // The sea, with the sun on it.
    let deep = blend(top, NIGHT, 0.35);
    let sea = [
        (0.0, blend(low, high, 0.35), 1.0),
        (0.45, blend(high, top, 0.3), 1.0),
        (1.0, deep, 1.0),
    ];
    let end = if afloat { 900.0 } else { ground + 60.0 };
    b.fill(&all(far, 910.0), Fill::Along((0.0, far), (0.0, end), &sea));
    let rows = if afloat { 17 } else { 7 };
    for n in 0..rows {
        let y = far + 8.0 + n as f32 * (9.0 + n as f32 * 1.3);
        let wide = (250.0 - n as f32 * 9.0) * (0.45 + 0.75 * any());
        let x = middle + (any() - 0.5) * 120.0;
        let high = 3.0 + n as f32 * 0.35;
        b.fill(
            &Path::slab((x - wide, y), (x + wide, y + high), 3.0),
            Fill::Flat(look.sun[0], 0.62 - n as f32 * 0.028),
        );
    }
    if afloat {
        for _ in 0..26 {
            let (x, y) = (any() * Board::WIDE, ground + 20.0 + any() * 220.0);
            let wide = 30.0 + any() * 90.0;
            b.fill(
                &Path::slab((x - wide, y), (x + wide, y + 4.0), 2.0),
                Fill::Flat(LILAC, 0.20),
            );
        }
    } else {
        // A sidewalk by the water, its edge lit.
        let shore = ground - 38.0;
        b.down(
            &all(shore, 910.0),
            shore,
            blend(high, NIGHT, 0.35),
            900.0,
            blend(top, NIGHT, 0.7),
        );
        b.flat(&all(shore, shore + 7.0), blend(low, IVORY, 0.25));
        let lines = blend(high, NIGHT, 0.6);
        b.flat(&all(shore + 7.0, shore + 11.0), lines);
        for n in -9..=9 {
            // The slabs' joints run to the far point behind the thing.
            let (x0, x1) = (middle + n as f32 * 120.0, middle + n as f32 * 290.0);
            b.fill(
                &Path::polygon(&[
                    (x0 - 1.0, shore + 9.0),
                    (x0 + 1.0, shore + 9.0),
                    (x1 + 4.0, 905.0),
                    (x1 - 4.0, 905.0),
                ]),
                Fill::Flat(lines, 0.55),
            );
        }
    }

    // The palms: small ones far off, and large ones at the sides; by the sea,
    // on an islet each.
    let shift = (look.number % 3) as f32 * 26.0;
    let haze = blend(low, NIGHT, 0.66);
    let (near, away): (&[_], &[_]) = match (large, afloat) {
        (true, false) => (
            &[(1540.0, 760.0, 1.0, -46.0), (640.0, 640.0, 0.86, 36.0)],
            &[(1400.0, 330.0, 0.5, 14.0), (770.0, 270.0, 0.42, -12.0)],
        ),
        (false, false) => (
            &[(1500.0, 800.0, 1.12, -60.0), (95.0, 740.0, 1.05, 56.0)],
            &[(1330.0, 330.0, 0.55, 16.0), (290.0, 300.0, 0.5, -14.0)],
        ),
        (true, true) => (
            &[(1500.0, 500.0, 0.88, -40.0), (1405.0, 350.0, 0.62, -34.0)],
            &[(700.0, 250.0, 0.42, 16.0), (640.0, 190.0, 0.34, -14.0)],
        ),
        (false, true) => (
            &[(1500.0, 470.0, 0.92, -50.0), (90.0, 430.0, 0.86, 44.0)],
            &[(1370.0, 300.0, 0.5, -18.0), (225.0, 260.0, 0.46, 16.0)],
        ),
    };
    let (far_foot, near_foot) = if afloat {
        (far + 6.0, far + 26.0)
    } else {
        (ground - 26.0, 925.0)
    };
    for (palms, foot, ink, shift) in [
        (away, far_foot, haze, -shift),
        (near, near_foot, NIGHT, shift * 0.6),
    ] {
        for &(x, tall, size, lean) in palms {
            if afloat {
                let islet = Path::of("M -230 14 C -150 8 -110 -34 -20 -38 C 80 -40 120 6 230 14 Z");
                b.at((x + shift, foot), size, false, |b| b.flat(&islet, ink));
            }
            palm(b, (x + shift, foot), tall, size, lean, ink, &mut any);
        }
    }
}

/// A palm from `foot` up: how tall, how large its leaves, how far it leans.
fn palm(
    b: &mut Board,
    foot: Point,
    tall: f32,
    size: f32,
    lean: f32,
    ink: Ink,
    any: &mut impl FnMut() -> f32,
) {
    let head = (foot.0 + lean, foot.1 - tall);
    let pull = (foot.0 + lean * 0.05, foot.1 - tall * 0.55);
    let (mut left, mut right) = (Vec::new(), Vec::new());
    for n in 0..=24 {
        let t = n as f32 / 24.0;
        let (x, y) = bend(foot, pull, head, t);
        // Rings make its sides uneven.
        let half = size * (17.0 - 8.0 * t + if n % 2 == 0 { 1.4 } else { 0.0 });
        left.push((x - half, y));
        right.push((x + half, y));
    }
    let mut all = Path::default();
    all.piece(left.into_iter().chain(right.into_iter().rev()).collect());
    all.add(Path::oval(head, 17.0 * size, 15.0 * size));
    const LEAVES: [(f32, f32); 11] = [
        (-172.0, 0.92),
        (-150.0, 1.05),
        (-124.0, 1.0),
        (-101.0, 0.86),
        (-78.0, 0.9),
        (-54.0, 1.02),
        (-30.0, 1.06),
        (-7.0, 0.94),
        (22.0, 0.72),
        (158.0, 0.74),
        (-200.0, 0.8),
    ];
    for (turn, long) in LEAVES {
        let turn = (turn + (any() - 0.5) * 13.0).to_radians();
        leaf(
            &mut all,
            head,
            turn,
            215.0 * size * long * (0.92 + 0.16 * any()),
            1.0,
        );
    }
    b.flat(&all, ink);
}

/// A palm's leaf from `at`, setting out along `turn` and falling as `falls` has
/// it (1 as one does): a rib with blades along both its sides.
fn leaf(all: &mut Path, at: Point, turn: f32, long: f32, falls: f32) {
    let (s, c) = turn.sin_cos();
    let pull = (at.0 + c * long * 0.55, at.1 + s * long * 0.55 - long * 0.10);
    let fall = long * (0.30 + 0.34 * c.abs()) * falls;
    let tip = (at.0 + c * long * 0.98, at.1 + s * long * 0.80 + fall);
    let rib: Vec<Point> = (0..=10)
        .map(|n| bend(at, pull, tip, n as f32 / 10.0))
        .collect();
    all.add(Path::line(&rib, long * 0.022));
    let blades = 19;
    for n in 1..=blades {
        let t = n as f32 / blades as f32;
        let (p, q) = (bend(at, pull, tip, t - 0.035), bend(at, pull, tip, t));
        let along = (q.1 - p.1).atan2(q.0 - p.0);
        let blade = long * 0.36 * (t * 0.92 + 0.10).min(1.0).powf(0.45) * (1.12 - t).powf(0.55);
        for side in [-1.0f32, 1.0] {
            let (s, c) = (along + side * (0.98 - 0.45 * t)).sin_cos();
            // Each hangs a little.
            let end = (q.0 + c * blade, q.1 + s * blade + blade * 0.24);
            let mid = (
                (p.0 + q.0) / 2.0 + c * blade * 0.55,
                (p.1 + q.1) / 2.0 + s * blade * 0.55,
            );
            let half = long * 0.014;
            all.piece(vec![
                p,
                (mid.0 - s * half, mid.1 + c * half),
                end,
                (mid.0 + s * half, mid.1 - c * half),
                q,
            ]);
        }
    }
}

/// What a thing's own shadow on the ground is, about its foot.
fn shadow(b: &mut Board, wide: f32) {
    b.fill(&Path::oval((0.0, 4.0), wide, 17.0), Fill::Flat(NIGHT, 0.72));
}

// ------------------------------------------------------------- the eight things

fn car(b: &mut Board, look: &Look) {
    let (paint, trim) = (look.paint, look.trim);
    let (dark, lit) = (blend(paint, NIGHT, 0.42), blend(paint, IVORY, 0.45));
    // How far the body is off its wheels, and how large those are.
    let (lift, r) = [
        (0.0, 70.0),
        (38.0, 90.0),
        (0.0, 68.0),
        (-6.0, 68.0),
        (0.0, 72.0),
    ][look.number % 5];
    shadow(b, 470.0);
    b.at((0.0, -lift), 1.0, false, |b| {
        let glass = [
            (0.0, blend(IVORY, PINK, 0.35), 1.0),
            (1.0, blend(look.sky[1], NIGHT, 0.25), 1.0),
        ];
        let glass = Fill::Along((0.0, -300.0), (0.0, -180.0), &glass);
        let roof = |b: &mut Board, outer: &str, panes: &[&str]| {
            b.flat(&Path::of(outer), dark);
            for pane in panes {
                b.fill(&Path::of(pane), glass);
            }
        };
        match look.number % 5 {
            // A coupe.
            0 => roof(
                b,
                "M -280 -180 C -230 -236 -170 -282 -90 -288 C 0 -293 60 -286 100 -262 C 142 -236 168 -205 196 -176 Z",
                &[
                    "M -232 -186 C -196 -226 -150 -262 -92 -268 L -40 -270 L -40 -186 Z",
                    "M -22 -186 L -22 -270 C 30 -270 64 -262 88 -246 C 120 -224 142 -204 158 -186 Z",
                ],
            ),
            // One for rough ground, with bars and a lamp on its roof.
            1 => {
                roof(
                    b,
                    "M -240 -180 L -200 -296 Q -194 -308 -180 -308 L 54 -308 Q 70 -308 80 -296 L 150 -176 Z",
                    &[
                        "M -206 -188 L -176 -284 L -84 -284 L -84 -188 Z",
                        "M -66 -188 L -66 -284 L 52 -284 L 112 -188 Z",
                    ],
                );
                b.flat(&Path::line(&[(-190.0, -330.0), (60.0, -330.0)], 9.0), NIGHT);
                for x in [-170.0, -60.0, 44.0] {
                    b.flat(&Path::slab((x - 4.0, -330.0), (x + 4.0, -306.0), 0.0), NIGHT);
                }
                for x in [-20.0, 14.0, 48.0] {
                    b.flat(&Path::oval((x, -344.0), 13.0, 13.0), GOLD);
                }
            }
            // An open one: its seats, its wheel and its windshield.
            2 => {
                for x in [-150.0, -30.0] {
                    b.flat(
                        &Path::slab((x - 46.0, -252.0), (x + 14.0, -160.0), 20.0),
                        blend(trim, NIGHT, 0.2),
                    );
                }
                b.flat(&Path::line(&[(52.0, -224.0), (76.0, -178.0)], 9.0), NIGHT);
                b.fill(&Path::of("M 94 -178 L 60 -264 L 76 -266 L 172 -176 Z"), glass);
                b.flat(&Path::line(&[(62.0, -266.0), (166.0, -178.0)], 9.0), dark);
            }
            // A low one, its tail raised.
            3 => {
                roof(
                    b,
                    "M -330 -172 C -250 -208 -170 -258 -70 -266 C 20 -270 70 -256 116 -232 C 160 -208 200 -186 240 -166 Z",
                    &[
                        "M -190 -186 C -150 -220 -110 -244 -62 -248 L -30 -249 L -30 -186 Z",
                        "M -12 -186 L -12 -249 C 36 -248 74 -238 106 -220 C 134 -204 158 -194 174 -186 Z",
                    ],
                );
                b.flat(&Path::of("M -440 -222 L -330 -222 L -318 -206 L -440 -206 Z"), dark);
                b.flat(&Path::of("M -404 -208 L -380 -208 L -366 -160 L -400 -160 Z"), dark);
            }
            // A long one of old, its roof in the other colour.
            _ => {
                b.flat(
                    &Path::of(
                        "M -262 -178 C -236 -238 -206 -284 -150 -292 C -60 -302 40 -300 84 -286 C 124 -270 146 -220 170 -176 Z",
                    ),
                    trim,
                );
                for pane in [
                    "M -226 -188 C -206 -234 -186 -264 -142 -270 L -80 -274 L -80 -188 Z",
                    "M -62 -188 L -62 -275 L 34 -274 L 34 -188 Z",
                    "M 52 -188 L 52 -272 C 92 -266 112 -226 128 -188 Z",
                ] {
                    b.fill(&Path::of(pane), glass);
                }
            }
        }
        // The body, its shade below and the light along its shoulder.
        let body = match look.number % 5 {
            4 => "M -452 -76 C -462 -120 -458 -168 -440 -196 L -424 -196 C -390 -186 -300 -188 -250 -190 L 170 -190 C 270 -190 370 -184 416 -168 C 444 -156 452 -116 446 -72 L 440 -46 L -444 -46 Z",
            3 => "M -436 -70 C -444 -120 -436 -160 -414 -170 C -340 -184 -200 -190 -80 -190 L 120 -186 C 250 -176 380 -140 434 -96 C 450 -80 448 -58 436 -44 L -426 -44 Z",
            _ => "M -432 -70 C -442 -112 -440 -152 -424 -174 C -360 -188 -300 -192 -250 -194 L 120 -190 C 240 -184 356 -168 404 -144 C 432 -128 440 -96 434 -62 L 428 -46 L -420 -46 Z",
        };
        b.down(&Path::of(body), -196.0, blend(paint, IVORY, 0.10), -40.0, blend(paint, NIGHT, 0.16));
        b.flat(
            &Path::of("M -436 -84 C -200 -98 180 -98 438 -80 L 432 -46 L -424 -46 Z"),
            dark,
        );
        b.flat(
            &Path::line(Path::of("M -404 -168 C -300 -180 60 -182 300 -158").points(), 5.0),
            lit,
        );
        b.flat(&Path::line(&[(-330.0, -118.0), (330.0, -118.0)], 6.0), trim);
        // The doors' joints and a handle.
        for line in ["M -44 -188 L -44 -70", "M 120 -186 Q 134 -130 108 -70"] {
            b.flat(&Path::line(Path::of(line).points(), 3.0), dark);
        }
        b.flat(&Path::line(&[(-24.0, -152.0), (12.0, -152.0)], 7.0), lit);
        // The lamps and what they throw.
        b.fill(
            &Path::of("M 424 -128 L 640 -160 L 640 -40 L 428 -96 Z"),
            Fill::Along(
                (424.0, 0.0),
                (640.0, 0.0),
                &[(0.0, GOLD, 0.55), (1.0, GOLD, 0.0)],
            ),
        );
        b.flat(&Path::oval((416.0, -116.0), 15.0, 20.0), IVORY);
        b.flat(&Path::slab((-444.0, -146.0), (-424.0, -108.0), 6.0), ink(0xFF3D5E));
        b.flat(&Path::slab((-454.0, -66.0), (-392.0, -46.0), 10.0), IVORY);
        b.flat(&Path::slab((392.0, -66.0), (452.0, -46.0), 10.0), IVORY);
        for x in [-268.0, 262.0] {
            b.flat(&Path::oval((x, -r + lift), r + 17.0, r + 17.0), NIGHT);
        }
        b.flat(&Path::slab((-190.0, -52.0), (186.0, -34.0), 6.0), NIGHT);
    });
    for x in [-268.0, 262.0] {
        wheel(b, (x, -r), r, trim, 5);
    }
}

/// A wheel about `at`: its tyre, its rim and as many spokes.
fn wheel(b: &mut Board, at: Point, r: f32, rim: Ink, spokes: usize) {
    b.flat(&Path::oval(at, r, r), ink(0x1A_0A_26));
    b.flat(&Path::oval(at, r * 0.70, r * 0.70), blend(rim, DUSK, 0.45));
    b.flat(&Path::oval(at, r * 0.60, r * 0.60), DUSK);
    for n in 0..spokes {
        let (s, c) = (n as f32 * std::f32::consts::TAU / spokes as f32
            - std::f32::consts::FRAC_PI_2)
            .sin_cos();
        let end = (at.0 + c * r * 0.60, at.1 + s * r * 0.60);
        b.flat(&Path::line(&[at, end], r * 0.17), rim);
    }
    b.flat(&Path::oval(at, r * 0.19, r * 0.19), rim);
    b.flat(&Path::oval(at, r * 0.08, r * 0.08), DUSK);
}

fn boat(b: &mut Board, look: &Look) {
    let (paint, trim) = (look.paint, look.trim);
    let dark = blend(paint, NIGHT, 0.45);
    // What it throws up behind it.
    for (tone, solid, grow) in [(LILAC, 0.55, 14.0), (WHITE, 0.92, 0.0)] {
        let mut foam = Path::default();
        for (x, y, r) in [
            (-420.0, 4.0, 40.0),
            (-468.0, -8.0, 44.0),
            (-520.0, 0.0, 36.0),
            (-566.0, 10.0, 27.0),
            (-606.0, 17.0, 18.0),
            (-640.0, 22.0, 11.0),
        ] {
            foam.add(Path::oval(
                (x - grow, y - grow),
                r + grow * 0.5,
                r * 0.9 + grow * 0.4,
            ));
        }
        b.fill(&foam, Fill::Flat(tone, solid));
    }
    // The seats, the windshield and the rail.
    for x in [-190.0, -80.0] {
        b.flat(
            &Path::slab((x - 40.0, -206.0), (x + 22.0, -110.0), 20.0),
            IVORY,
        );
        b.flat(
            &Path::slab((x - 40.0, -160.0), (x + 22.0, -110.0), 8.0),
            LILAC,
        );
    }
    let glass = [
        (0.0, blend(IVORY, PINK, 0.3), 0.95),
        (1.0, look.sky[1], 0.95),
    ];
    b.fill(
        &Path::of("M 0 -128 L -22 -214 C 30 -212 70 -196 150 -130 Z"),
        Fill::Along((0.0, -214.0), (0.0, -128.0), &glass),
    );
    b.flat(
        &Path::line(
            Path::of("M -24 -216 C 30 -214 72 -196 152 -132").points(),
            8.0,
        ),
        NIGHT,
    );
    b.flat(
        &Path::line(
            Path::of("M 176 -132 L 190 -168 L 360 -186 L 396 -158").points(),
            6.0,
        ),
        IVORY,
    );
    // The motor.
    b.flat(&Path::slab((-476.0, -190.0), (-396.0, -96.0), 22.0), NIGHT);
    b.flat(&Path::slab((-476.0, -166.0), (-396.0, -152.0), 0.0), trim);
    b.flat(&Path::slab((-452.0, -100.0), (-424.0, 20.0), 0.0), NIGHT);
    // The hull: its deck's edge, its side, a stripe and its shade.
    let hull = "M -424 -132 L 150 -138 C 290 -142 410 -156 520 -188 C 470 -84 400 -6 300 34 L -396 34 C -420 -20 -428 -76 -424 -132 Z";
    b.down(
        &Path::of(hull),
        -180.0,
        blend(paint, IVORY, 0.12),
        30.0,
        blend(paint, NIGHT, 0.12),
    );
    b.flat(
        &Path::of("M -418 -40 L 200 -44 C 300 -48 380 -58 452 -82 C 410 -30 360 12 300 34 L -396 34 C -408 10 -414 -14 -418 -40 Z"),
        dark,
    );
    b.flat(
        &Path::of("M -422 -92 L 190 -98 C 300 -102 390 -114 486 -140 L 470 -112 C 390 -90 300 -78 200 -74 L -422 -68 Z"),
        trim,
    );
    b.flat(
        &Path::line(
            Path::of("M -424 -134 L 150 -140 C 290 -144 410 -158 518 -190").points(),
            9.0,
        ),
        IVORY,
    );
    for x in [210.0, 262.0, 314.0] {
        b.flat(&Path::oval((x, -118.0), 9.0, 7.0), NIGHT);
    }
    // The water it lies in, and the wave at its bow.
    let sea = blend(look.sky[0], NIGHT, 0.12);
    b.flat(
        &Path::of("M -660 26 C -560 10 -500 30 -400 18 C -300 6 -220 30 -100 20 C 20 8 120 30 240 16 C 320 6 420 26 640 22 C 560 44 420 58 200 62 L -300 62 C -460 58 -600 44 -660 26 Z"),
        sea,
    );
    for (tone, solid, text) in [
        (
            LILAC,
            0.6,
            "M 180 34 C 270 26 330 0 372 -44 C 392 -14 440 8 520 28 C 420 44 280 44 180 34 Z",
        ),
        (
            WHITE,
            0.92,
            "M 230 36 C 300 30 342 10 374 -20 C 392 4 420 20 476 32 C 400 44 300 44 230 36 Z",
        ),
    ] {
        b.fill(&Path::of(text), Fill::Flat(tone, solid));
    }
    for (x0, x1, y) in [
        (-380.0, 160.0, 30.0),
        (-560.0, -200.0, 50.0),
        (60.0, 420.0, 52.0),
    ] {
        b.fill(
            &Path::line(&[(x0, y), (x1, y)], 5.0),
            Fill::Flat(IVORY, 0.5),
        );
    }
}

/// A gun's dark shape and the light along its top; every other one a revolver.
fn weapon(b: &mut Board, look: &Look) {
    let (body, part, lit) = (NIGHT, DUSK, blend(look.paint, IVORY, 0.25));
    b.at((25.0, -12.0), 1.0, false, |b| {
        let tilt = |p: Path| p.turned((0.0, 0.0), -0.16);
        let flat = |b: &mut Board, text: &str, ink: Ink| b.flat(&tilt(Path::of(text)), ink);
        let line = |b: &mut Board, text: &str, wide: f32, ink: Ink| {
            b.flat(&tilt(Path::line(Path::of(text).points(), wide)), ink)
        };
        if look.number % 2 == 0 {
            // The grip, the guard, the frame and the slide.
            flat(b, "M -300 -30 L -128 -30 C -140 40 -158 130 -176 214 Q -182 236 -204 236 L -346 226 Q -366 222 -360 200 C -336 120 -316 50 -312 -10 Z", body);
            flat(b, "M -296 30 L -164 34 L -196 200 L -334 190 C -316 130 -302 80 -296 30 Z", part);
            for y in [62.0, 90.0, 118.0, 146.0, 174.0] {
                let x = -298.0 - (y - 40.0) * 0.24;
                line(b, &format!("M {} {y} L {} {}", x + 14.0, x + 108.0, y + 3.0), 6.0, body);
            }
            line(b, "M -138 -20 C -128 50 -110 74 -70 74 L -8 74 C 26 74 38 50 38 -20", 17.0, body);
            line(b, "M -84 -20 C -72 6 -74 30 -92 46", 14.0, body);
            flat(b, "M -322 -62 L 332 -62 L 332 -22 Q 330 -8 314 -8 L 70 -8 L 40 -2 L -300 -2 Z", part);
            flat(b, "M -336 -156 Q -334 -166 -322 -166 L 338 -166 Q 352 -166 352 -152 L 352 -58 L -332 -58 L -350 -84 L -350 -142 Z", body);
            flat(b, "M -60 -148 L 40 -148 L 40 -108 L -60 -108 Z", part);
            for x in [-310.0, -290.0, -270.0, -250.0, -230.0, -210.0] {
                line(b, &format!("M {x} -142 L {} -78", x - 8.0), 6.0, part);
            }
            line(b, "M -316 -166 L 336 -166", 7.0, lit);
            line(b, "M 312 -170 L 312 -180", 13.0, body);
            line(b, "M -312 -172 L -290 -172", 15.0, body);
            line(b, "M -296 -84 L 320 -84", 4.0, look.trim);
        } else {
            // The grip, the guard, the frame, the drum and the barrel.
            flat(b, "M -252 -70 L -126 -40 C -122 10 -150 40 -164 84 C -178 128 -178 160 -186 196 Q -194 232 -232 230 L -322 218 Q -352 212 -342 180 C -326 130 -286 90 -272 40 C -262 0 -262 -40 -252 -70 Z", look.paint);
            flat(b, "M -306 192 C -290 150 -254 104 -240 40 L -176 40 C -200 90 -210 140 -216 202 Z", blend(look.paint, NIGHT, 0.22));
            line(b, "M -128 -6 C -112 60 -88 76 -56 76 L -4 76 C 30 76 44 50 44 -10", 16.0, body);
            line(b, "M -66 -8 C -54 12 -56 32 -74 48", 14.0, body);
            flat(b, "M -262 -20 C -262 -80 -240 -128 -190 -148 L 92 -148 L 92 -4 L -120 -4 C -150 -10 -170 10 -180 30 Z", body);
            flat(b, "M -226 -128 C -240 -160 -262 -178 -296 -186 L -286 -204 C -240 -200 -206 -178 -190 -140 Z", body);
            flat(b, "M 80 -148 L 372 -148 L 372 -92 L 80 -92 Z", body);
            flat(b, "M 80 -84 L 300 -84 Q 316 -74 300 -62 L 80 -62 Z", part);
            line(b, "M 352 -152 Q 340 -172 322 -152", 12.0, body);
            b.flat(&tilt(Path::slab((-118.0, -142.0), (62.0, -22.0), 24.0)), part);
            for y in [-120.0, -82.0, -44.0] {
                line(b, &format!("M -56 {y} L 44 {y}"), 13.0, body);
            }
            line(b, "M -184 -150 L 372 -150", 7.0, lit);
        }
    });
}

/// A shirt on its hanger, open at the neck, with a print of its own.
fn clothes(b: &mut Board, look: &Look) {
    let (paint, trim) = (look.paint, look.trim);
    let dark = blend(paint, NIGHT, 0.32);
    b.at((0.0, -20.0), 1.0, false, |b| {
        b.flat(
            &Path::line(
                Path::of("M 0 -196 L 0 -226 C 0 -246 34 -250 34 -274 C 34 -304 -14 -308 -20 -276")
                    .points(),
                9.0,
            ),
            IVORY,
        );
        b.flat(&Path::line(&[(-150.0, -150.0), (0.0, -204.0), (150.0, -150.0)], 12.0), IVORY);
        // The inside of its back, then its sleeves and its front.
        b.flat(&Path::of("M -84 -178 Q 0 -206 84 -178 L 60 -60 L 8 30 L -8 30 L -60 -60 Z"), blend(paint, NIGHT, 0.55));
        for side in [1.0f32, -1.0] {
            b.at((0.0, 0.0), 1.0, side < 0.0, |b| {
                b.flat(&Path::of("M 150 -160 C 214 -140 250 -80 296 14 L 200 66 L 158 -10 Z"), dark);
                b.flat(&Path::line(&[(292.0, 10.0), (200.0, 60.0)], 13.0), trim);
                b.down(
                    &Path::of("M 78 -186 C 120 -178 150 -170 172 -148 C 184 -60 182 80 194 236 Q 100 250 2 240 L 2 10 C 20 -60 60 -120 78 -186 Z"),
                    -186.0,
                    blend(paint, IVORY, 0.10),
                    240.0,
                    blend(paint, NIGHT, 0.10),
                );
            });
        }
        match look.number % 3 {
            0 => {
                for (x, y, turn) in [
                    (-130.0, -70.0, -0.9f32),
                    (-70.0, 60.0, -2.2),
                    (-140.0, 170.0, -0.7),
                    (128.0, -60.0, -2.3),
                    (74.0, 70.0, -0.8),
                    (150.0, 190.0, -2.4),
                ] {
                    let mut print = Path::default();
                    leaf(&mut print, (x - turn.cos() * 40.0, y - turn.sin() * 40.0), turn, 88.0, 0.12);
                    b.flat(&print, trim);
                }
            }
            1 => {
                for x in [-150.0f32, -104.0, -58.0, 58.0, 104.0, 150.0] {
                    let top = if x.abs() < 70.0 { -86.0 } else { -140.0 };
                    b.flat(&Path::line(&[(x, top), (x * 1.06, 222.0)], 15.0), trim);
                }
            }
            _ => {
                for (x, y, r) in [
                    (-124.0, -84.0, 30.0),
                    (-66.0, 34.0, 26.0),
                    (-140.0, 104.0, 32.0),
                    (-60.0, 180.0, 28.0),
                    (126.0, -70.0, 28.0),
                    (68.0, 20.0, 26.0),
                    (140.0, 92.0, 30.0),
                    (72.0, 168.0, 32.0),
                ] {
                    flower(b, (x, y), r, trim, GOLD);
                }
            }
        }
        // The collar, the buttons and the pocket.
        for over in [false, true] {
            b.at((0.0, 0.0), 1.0, over, |b| {
                b.flat(&Path::of("M 70 -196 L 100 -182 C 96 -140 76 -100 46 -66 L 6 -6 C 26 -80 56 -140 70 -196 Z"), dark);
                b.flat(&Path::of("M 70 -196 L 100 -182 C 112 -150 112 -120 96 -92 L 62 -108 L 50 -74 C 52 -116 60 -156 70 -196 Z"), blend(paint, IVORY, 0.32));
            });
        }
        b.flat(&Path::line(&[(0.0, 4.0), (0.0, 238.0)], 3.0), dark);
        for y in [36.0, 92.0, 148.0, 204.0] {
            b.flat(&Path::oval((0.0, y), 7.0, 7.0), IVORY);
        }
    });
}

fn flower(b: &mut Board, (x, y): Point, r: f32, petals: Ink, heart: Ink) {
    for n in 0..5 {
        let (s, c) = (n as f32 * std::f32::consts::TAU / 5.0 - 1.57).sin_cos();
        b.flat(
            &Path::oval((x + c * r * 0.6, y + s * r * 0.6), r * 0.46, r * 0.46),
            petals,
        );
    }
    b.flat(&Path::oval((x, y), r * 0.3, r * 0.3), heart);
}

/// A small shop with a striped awning and a lit sign, of a shape and no word.
fn shop(b: &mut Board, look: &Look) {
    let (paint, trim) = (look.paint, look.trim);
    let wall = blend(blend(paint, IVORY, 0.35), look.sky[1], 0.25);
    let shade = blend(wall, NIGHT, 0.35);
    shadow(b, 450.0);
    b.down(
        &Path::slab((-400.0, -330.0), (400.0, 0.0), 0.0),
        -330.0,
        wall,
        0.0,
        shade,
    );
    // The step of its top, as such houses have, with lines around it.
    b.flat(&Path::slab((-190.0, -432.0), (190.0, -320.0), 16.0), wall);
    b.flat(&Path::slab((-420.0, -346.0), (420.0, -322.0), 5.0), trim);
    b.flat(&Path::slab((-206.0, -446.0), (206.0, -426.0), 8.0), trim);
    // The sign.
    let glow = blend(paint, IVORY, 0.2);
    b.flat(&Path::slab((-164.0, -416.0), (164.0, -334.0), 14.0), NIGHT);
    b.fill(
        &Path::oval((0.0, -375.0), 210.0, 150.0),
        Fill::Glow((0.0, -375.0), 210.0, glow, 0.5),
    );
    b.at((0.0, -375.0), 0.92, false, |b| sign(b, look.number, glow));
    for x in [-118.0, 118.0] {
        b.flat(
            &Path::line(&[(x - 24.0, -388.0), (x + 24.0, -388.0)], 6.0),
            look.sun[0],
        );
        b.flat(
            &Path::line(&[(x - 24.0, -362.0), (x + 24.0, -362.0)], 6.0),
            PINK,
        );
    }
    // The windows, lit from inside, and the door.
    let light = [(0.0, ink(0xFF_E9_B0), 1.0), (1.0, ink(0xFF_9A_7A), 1.0)];
    let light = Fill::Along((0.0, -220.0), (0.0, -40.0), &light);
    for (x0, x1) in [(-366.0, -92.0), (110.0, 366.0)] {
        b.flat(
            &Path::slab((x0 - 10.0, -236.0), (x1 + 10.0, -34.0), 6.0),
            DUSK,
        );
        b.fill(&Path::slab((x0, -226.0), (x1, -44.0), 0.0), light);
        let mid = (x0 + x1) / 2.0;
        // Shelves with this and that on them.
        for (y, n) in [(-110.0, 4), (-46.0, 5)] {
            for i in 0..n {
                let x = x0 + (i as f32 + 0.5) * (x1 - x0) / n as f32;
                let high = 26.0 + ((i * 7 + n + look.number * 3) % 4) as f32 * 7.0;
                let tone = [paint, DUSK, PINK, look.sky[1]][(i + n + look.number) % 4];
                b.flat(&Path::slab((x - 17.0, y - high), (x + 17.0, y), 6.0), tone);
            }
            b.flat(&Path::slab((x0, y), (x1, y + 6.0), 0.0), DUSK);
        }
        b.flat(
            &Path::slab((mid - 3.0, -226.0), (mid + 3.0, -44.0), 0.0),
            DUSK,
        );
        b.fill(
            &Path::polygon(&[
                (x0 + 20.0, -44.0),
                (x0 + 70.0, -44.0),
                (x0 + 150.0, -226.0),
                (x0 + 100.0, -226.0),
            ]),
            Fill::Flat(WHITE, 0.22),
        );
    }
    b.flat(&Path::slab((-66.0, -232.0), (84.0, 0.0), 6.0), DUSK);
    b.fill(&Path::slab((-52.0, -218.0), (70.0, -12.0), 0.0), light);
    b.flat(&Path::slab((-52.0, -88.0), (70.0, -80.0), 0.0), DUSK);
    b.flat(&Path::line(&[(50.0, -130.0), (50.0, -96.0)], 8.0), NIGHT);
    // The awning.
    let (left, wide, n) = (-404.0, 808.0 / 14.0, 14);
    for i in 0..n {
        let (x0, x1) = (left + i as f32 * wide, left + (i + 1) as f32 * wide);
        let lean = |x: f32| x * 1.05;
        let tone = if i % 2 == 0 { paint } else { IVORY };
        b.down(
            &Path::polygon(&[
                (x0, -300.0),
                (x1, -300.0),
                (lean(x1), -226.0),
                (lean(x0), -226.0),
            ]),
            -300.0,
            tone,
            -226.0,
            blend(tone, NIGHT, 0.12),
        );
        let (a, z) = (lean(x0), lean(x1));
        let r = (z - a) / 2.0;
        b.flat(
            &Path::oval((a + r, -227.0), r, 19.0),
            blend(tone, NIGHT, 0.2),
        );
    }
    // Pots by the door.
    for x in [-428.0, 428.0] {
        let mut bush = Path::default();
        for turn in [-2.7f32, -2.2, -1.57, -0.95, -0.45] {
            leaf(&mut bush, (x, -52.0), turn, 78.0, 0.8);
        }
        b.flat(&bush, NIGHT);
        b.flat(
            &Path::of(&format!(
                "M {} -56 L {} -56 L {} 4 L {} 4 Z",
                x - 30.0,
                x + 30.0,
                x + 20.0,
                x - 20.0
            )),
            trim,
        );
    }
}

/// The sign's shape, in lines as of a neon tube.
fn sign(b: &mut Board, number: usize, glow: Ink) {
    let draw = |b: &mut Board, text: &str, closed: bool| {
        let path = Path::of(text);
        let mut points = path.points().to_vec();
        if closed {
            points.push(points[0]);
        }
        b.flat(&Path::line(&points, 9.0), glow);
        b.flat(&Path::line(&points, 3.5), WHITE);
    };
    let ring = |b: &mut Board, r: f32| {
        let path = Path::oval((0.0, 0.0), r, r);
        let mut points = path.points().to_vec();
        points.push(points[0]);
        b.flat(&Path::line(&points, 9.0), glow);
        b.flat(&Path::line(&points, 3.5), WHITE);
    };
    match number % 5 {
        // A wheel, a star, a shirt, a flower and a cut stone.
        0 => {
            ring(b, 33.0);
            ring(b, 13.0);
            for turn in [0.0f32, 1.571, 3.142, 4.712] {
                let (s, c) = (turn + 0.785).sin_cos();
                let (x, y) = (c * 14.0, s * 14.0);
                draw(b, &format!("M {x} {y} L {} {}", c * 32.0, s * 32.0), false);
            }
        }
        1 => draw(
            b,
            "M 0 -38 L 10 -13 L 37 -11 L 16 6 L 23 33 L 0 18 L -23 33 L -16 6 L -37 -11 L -10 -13 Z",
            true,
        ),
        2 => draw(
            b,
            "M -14 -32 Q 0 -20 14 -32 L 42 -18 L 32 4 L 22 0 L 22 34 L -22 34 L -22 0 L -32 4 L -42 -18 Z",
            true,
        ),
        3 => {
            for n in 0..5 {
                let (s, c) = (n as f32 * std::f32::consts::TAU / 5.0 - 1.571).sin_cos();
                let (s1, c1) = (n as f32 * std::f32::consts::TAU / 5.0 - 2.2).sin_cos();
                let (s2, c2) = (n as f32 * std::f32::consts::TAU / 5.0 - 0.942).sin_cos();
                let (r, o) = (11.0, 50.0);
                let text = format!(
                    "M {} {} C {} {} {} {} {} {}",
                    c * r,
                    s * r,
                    c1 * o,
                    s1 * o,
                    c2 * o,
                    s2 * o,
                    c * r,
                    s * r
                );
                draw(b, &text, false);
            }
        }
        _ => {
            draw(b, "M -24 -28 L 24 -28 L 42 -6 L 0 36 L -42 -6 Z", true);
            draw(b, "M -42 -6 L 42 -6", false);
            draw(b, "M 0 34 L -16 -6 L 0 -26 L 16 -6 Z", true);
        }
    }
}

/// A bag full of notes, and more of them beside it.
fn robbery(b: &mut Board, look: &Look) {
    let (cloth, dark) = (blend(look.sky[1], NIGHT, 0.45), NIGHT);
    let lit = blend(cloth, LILAC, 0.35);
    shadow(b, 440.0);
    // The notes in it.
    for (x, y, turn) in [
        (-190.0, -262.0, -0.42f32),
        (-110.0, -292.0, -0.2),
        (-14.0, -306.0, 0.06),
        (86.0, -290.0, 0.26),
        (170.0, -262.0, 0.46),
        (-60.0, -258.0, -0.1),
        (48.0, -256.0, 0.14),
    ] {
        note(b, (x, y), turn);
    }
    // The bag, open at its top.
    b.flat(
        &Path::of("M -270 -240 C -160 -214 160 -214 270 -240 L 262 -196 L -262 -196 Z"),
        dark,
    );
    b.down(
        &Path::of("M -338 -150 C -346 -214 -306 -240 -262 -238 C -160 -206 160 -206 262 -238 C 306 -240 346 -214 338 -150 L 330 -30 Q 326 0 296 0 L -296 0 Q -326 0 -330 -30 Z"),
        -240.0,
        blend(cloth, LILAC, 0.12),
        0.0,
        blend(cloth, NIGHT, 0.4),
    );
    b.flat(
        &Path::line(
            Path::of("M -262 -236 C -160 -204 160 -204 262 -236").points(),
            9.0,
        ),
        look.trim,
    );
    b.flat(
        &Path::line(Path::of("M -318 -170 L -314 -30").points(), 5.0),
        lit,
    );
    // Its ends' seams, the straps and the pocket.
    for x in [-232.0, 232.0] {
        b.flat(&Path::line(&[(x, -222.0), (x, -4.0)], 5.0), dark);
    }
    for x in [-150.0, 150.0] {
        b.flat(
            &Path::slab((x - 19.0, -218.0), (x + 19.0, 0.0), 0.0),
            look.paint,
        );
        b.flat(
            &Path::slab((x - 24.0, -132.0), (x + 24.0, -104.0), 5.0),
            look.trim,
        );
    }
    b.flat(
        &Path::line(
            Path::of("M -150 -200 C -140 -74 140 -74 150 -200").points(),
            24.0,
        ),
        blend(look.paint, NIGHT, 0.25),
    );
    b.flat(
        &Path::slab((-96.0, -84.0), (96.0, -18.0), 10.0),
        blend(cloth, NIGHT, 0.55),
    );
    b.flat(&Path::line(&[(-82.0, -70.0), (82.0, -70.0)], 5.0), lit);
    // Bundles beside it, and one note let fall.
    for (x, y) in [(372.0, -4.0), (372.0, -42.0), (366.0, -80.0)] {
        b.flat(
            &Path::slab((x - 84.0, y - 36.0), (x + 84.0, y), 5.0),
            blend(MINT, NIGHT, 0.25),
        );
        b.flat(
            &Path::slab((x - 84.0, y - 36.0), (x + 84.0, y - 24.0), 5.0),
            MINT,
        );
        b.flat(&Path::slab((x - 20.0, y - 36.0), (x + 20.0, y), 0.0), IVORY);
    }
    note(b, (-406.0, -8.0), 0.08);
}

/// A note of no country's.
fn note(b: &mut Board, at: Point, turn: f32) {
    let (x, y) = at;
    let slab = |w: f32, h: f32, r: f32| {
        Path::slab((x - w, y - h), (x + w, y + h), r).turned(at, turn + 1.2)
    };
    b.flat(&slab(74.0, 37.0, 5.0), blend(MINT, NIGHT, 0.38));
    b.flat(&slab(68.0, 31.0, 4.0), MINT);
    b.flat(&slab(58.0, 22.0, 3.0), blend(MINT, NIGHT, 0.22));
    b.flat(&Path::oval(at, 15.0, 15.0), blend(MINT, IVORY, 0.5));
}

/// A wheel, a wrench and a can of paint at work.
fn mods(b: &mut Board, look: &Look) {
    let (paint, trim) = (look.paint, look.trim);
    let steel = ink(0xE9_D8_EE);
    shadow(b, 400.0);
    // What the can sprays, onto the wheel.
    b.fill(
        &Path::of("M 214 -322 L -40 -440 C -90 -400 -100 -300 -60 -230 Z"),
        Fill::Along(
            (214.0, -322.0),
            (-70.0, -330.0),
            &[(0.0, paint, 0.95), (1.0, paint, 0.0)],
        ),
    );
    let at = (-120.0, -196.0);
    wheel(b, at, 196.0, trim, 5);
    for n in 0..5 {
        let (s, c) = (n as f32 * std::f32::consts::TAU / 5.0 - 0.94).sin_cos();
        b.flat(
            &Path::oval((at.0 + c * 74.0, at.1 + s * 74.0), 10.0, 10.0),
            paint,
        );
    }
    for (from, to) in [(3.5f32, 4.5f32), (0.5, 1.0)] {
        let shine: Vec<Point> = (0..=12)
            .map(|n| {
                let (s, c) = (from + (to - from) * n as f32 / 12.0).sin_cos();
                (at.0 + c * 170.0, at.1 + s * 170.0)
            })
            .collect();
        b.flat(&Path::line(&shine, 8.0), DUSK);
    }
    // The wrench, leaning before it.
    let about = (40.0, -120.0);
    let lean = |p: Path| p.turned(about, 0.72);
    let wrench = "M 22 -270 C 62 -290 84 -330 74 -374 L 40 -342 L 6 -352 L -4 -386 L 28 -420 C -20 -430 -66 -394 -62 -342 C -60 -312 -46 -286 -22 -272 L -22 60 C -60 78 -66 130 -34 156 C -4 178 42 170 58 134 C 72 102 54 70 22 58 Z";
    b.at((62.0, 24.0), 0.94, false, |b| {
        b.flat(&lean(Path::of(wrench)), blend(steel, NIGHT, 0.18));
        b.flat(
            &lean(Path::slab((-10.0, -250.0), (10.0, 44.0), 8.0)),
            blend(steel, NIGHT, 0.42),
        );
        b.flat(&lean(Path::oval((0.0, 112.0), 24.0, 24.0)), DUSK);
    });
    // The can.
    b.flat(&Path::slab((206.0, -262.0), (346.0, 0.0), 14.0), steel);
    b.flat(&Path::slab((206.0, -206.0), (346.0, -44.0), 0.0), paint);
    b.flat(&Path::slab((206.0, -148.0), (346.0, -112.0), 0.0), trim);
    b.flat(
        &Path::slab((318.0, -262.0), (346.0, 0.0), 10.0),
        blend(paint, NIGHT, 0.4),
    );
    b.flat(&Path::slab((220.0, -250.0), (232.0, -12.0), 6.0), WHITE);
    b.flat(
        &Path::of(
            "M 212 -258 C 218 -292 240 -300 250 -300 L 302 -300 C 312 -300 334 -292 340 -258 Z",
        ),
        blend(steel, NIGHT, 0.3),
    );
    b.flat(&Path::slab((250.0, -340.0), (302.0, -298.0), 8.0), IVORY);
    b.flat(&Path::slab((226.0, -330.0), (254.0, -314.0), 4.0), IVORY);
}

/// A box with a bow, and light from behind it.
fn pack(b: &mut Board, look: &Look) {
    let (paint, trim) = (look.paint, look.trim);
    // The rays.
    let heart = (0.0, -190.0);
    for n in 0..14 {
        let turn = (n as f32 + 0.5) * std::f32::consts::TAU / 14.0;
        let (a, z) = ((turn - 0.105).sin_cos(), (turn + 0.105).sin_cos());
        let far = 600.0;
        let ray = Path::polygon(&[
            heart,
            (heart.0 + a.1 * far, heart.1 + a.0 * far),
            (heart.0 + z.1 * far, heart.1 + z.0 * far),
        ]);
        if turn.sin() < 0.25 {
            b.fill(&ray, Fill::Glow(heart, far, IVORY, 0.62));
        }
    }
    shadow(b, 320.0);
    let side = blend(paint, NIGHT, 0.34);
    b.down(
        &Path::slab((-232.0, -262.0), (232.0, 0.0), 10.0),
        -262.0,
        paint,
        0.0,
        blend(paint, NIGHT, 0.2),
    );
    b.flat(&Path::slab((150.0, -262.0), (232.0, 0.0), 10.0), side);
    b.flat(&Path::slab((-40.0, -262.0), (40.0, 0.0), 0.0), trim);
    b.flat(
        &Path::slab((22.0, -262.0), (40.0, 0.0), 0.0),
        blend(trim, NIGHT, 0.22),
    );
    // The lid and its shadow.
    b.fill(
        &Path::slab((-232.0, -262.0), (232.0, -240.0), 0.0),
        Fill::Flat(NIGHT, 0.4),
    );
    b.flat(
        &Path::slab((-262.0, -336.0), (262.0, -254.0), 12.0),
        blend(paint, IVORY, 0.18),
    );
    b.flat(
        &Path::slab((172.0, -336.0), (262.0, -254.0), 12.0),
        blend(paint, NIGHT, 0.2),
    );
    b.flat(
        &Path::slab((-46.0, -336.0), (46.0, -254.0), 0.0),
        blend(trim, IVORY, 0.2),
    );
    // The bow.
    for over in [false, true] {
        b.at((0.0, 0.0), 1.0, over, |b| {
            b.flat(&Path::of("M 0 -340 C 40 -392 92 -470 164 -466 C 224 -460 222 -386 160 -360 C 110 -342 50 -336 0 -336 Z"), trim);
            b.flat(&Path::of("M 30 -350 C 70 -392 106 -434 150 -432 C 184 -428 180 -392 142 -376 C 108 -362 66 -352 30 -350 Z"), blend(trim, NIGHT, 0.4));
            b.flat(&Path::of("M 4 -338 C 50 -330 96 -300 116 -250 L 92 -262 L 74 -238 C 62 -276 36 -306 4 -322 Z"), blend(trim, NIGHT, 0.14));
        });
    }
    b.flat(
        &Path::slab((-32.0, -370.0), (32.0, -316.0), 18.0),
        blend(trim, IVORY, 0.35),
    );
    // A palm on the side of it, and sparks around.
    let mut print = Path::default();
    for turn in [-2.9f32, -2.35, -1.8, -1.3, -0.8, -0.25] {
        leaf(&mut print, (-136.0, -160.0), turn, 74.0, 1.0);
    }
    print.piece(vec![
        (-141.0, -160.0),
        (-131.0, -160.0),
        (-124.0, -34.0),
        (-140.0, -34.0),
    ]);
    b.flat(&print, blend(paint, NIGHT, 0.55));
    for (x, y, r) in [
        (-330.0, -330.0, 34.0),
        (340.0, -410.0, 40.0),
        (-250.0, -470.0, 22.0),
        (390.0, -210.0, 24.0),
        (-400.0, -160.0, 20.0),
        (230.0, -520.0, 18.0),
    ] {
        spark(b, (x, y), r);
    }
}

fn spark(b: &mut Board, (x, y): Point, r: f32) {
    let points: Vec<Point> = (0..8)
        .map(|n| {
            let (s, c) = (n as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
            let r = if n % 2 == 0 { r } else { r * 0.24 };
            (x + c * r, y + s * r)
        })
        .collect();
    b.flat(&Path::polygon(&points), IVORY);
}

#[cfg(test)]
mod tests {
    use super::*;

    const KINDS: [Kind; 8] = [
        Kind::Pack,
        Kind::Vehicle,
        Kind::Boat,
        Kind::Weapon,
        Kind::Clothes,
        Kind::Shop,
        Kind::Robbery,
        Kind::Mods,
    ];

    /// Every kind has a drawing of its own, for the card and for the page, and
    /// cards of one kind differ by more than a little.
    #[test]
    fn every_kind_and_every_card_of_it_has_its_own() {
        for large in [false, true] {
            let mut all: Vec<(Kind, usize, Vec<[u8; 3]>)> = Vec::new();
            for kind in KINDS {
                for number in 0..5 {
                    let drawn = draw(kind, number, (160, 90), large);
                    assert_eq!(drawn, draw(kind, number, (160, 90), large));
                    for (k, n, other) in &all {
                        let far = |(a, b): (&[u8; 3], &[u8; 3])| {
                            (0..3)
                                .map(|i| usize::from(a[i].abs_diff(b[i])))
                                .sum::<usize>()
                        };
                        let sum: usize = drawn.iter().zip(other).map(far).sum();
                        assert!(sum > drawn.len() * 5, "{kind:?} {number}, {k:?} {n}: {sum}");
                    }
                    all.push((kind, number, drawn));
                }
            }
        }
    }

    #[test]
    fn they_are_drawn_at_every_size() {
        for size in [
            (0, 0),
            (1, 1),
            (3, 200),
            (64, 36),
            (640, 360),
            (853, 480),
            (1600, 900),
        ] {
            for kind in KINDS {
                for large in [false, true] {
                    let drawn = draw(kind, 1, size, large);
                    assert_eq!(drawn.len(), size.0 * size.1);
                    // Nothing is left unpainted.
                    assert!(drawn.iter().all(|p| *p != [0; 3]), "{kind:?} {size:?}");
                }
            }
        }
        // Numbers far past what there is.
        draw(Kind::Shop, usize::MAX / 64, (64, 36), false);
    }
}
