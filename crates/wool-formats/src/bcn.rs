//! Block-compressed pixels to RGBA on the processor, for the few pictures the
//! layer draws itself (the host GPU reads its textures as they are): BC1 and
//! BC7, as Direct3D's functional specification lays them out. Any bytes
//! decode to something; nothing here panics on them.

/// The block's side in pixels.
const SIDE: usize = 4;

type Pixel = [u8; 4];

/// A format [`rgba`] decodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Bc1,
    Bc7,
}

impl Format {
    /// By its DXGI number, the colour space aside.
    pub fn of_dxgi(format: u32) -> Option<Format> {
        match format {
            70..=72 => Some(Format::Bc1),
            97..=99 => Some(Format::Bc7),
            _ => None,
        }
    }

    pub fn block_bytes(self) -> usize {
        match self {
            Format::Bc1 => 8,
            Format::Bc7 => 16,
        }
    }

    /// The bytes of a `width` x `height` picture.
    pub fn size(self, width: usize, height: usize) -> usize {
        width.div_ceil(SIDE) * height.div_ceil(SIDE) * self.block_bytes()
    }
}

/// A `width` x `height` picture's pixels, row by row, from its blocks, row by
/// row. `None` if there are not enough of them.
pub fn rgba(format: Format, blocks: &[u8], width: usize, height: usize) -> Option<Vec<Pixel>> {
    let blocks = blocks.get(..format.size(width, height))?;
    let mut out = vec![[0; 4]; width * height];
    let across = width.div_ceil(SIDE);
    for (i, block) in blocks.chunks_exact(format.block_bytes()).enumerate() {
        let pixels = match format {
            Format::Bc1 => bc1(block.try_into().ok()?),
            Format::Bc7 => bc7(block.try_into().ok()?),
        };
        let (left, top) = (i % across * SIDE, i / across * SIDE);
        for (n, pixel) in pixels.into_iter().enumerate() {
            let (x, y) = (left + n % SIDE, top + n / SIDE);
            if x < width && y < height {
                out[y * width + x] = pixel;
            }
        }
    }
    Some(out)
}

fn bc1(block: [u8; 8]) -> [Pixel; 16] {
    let [a0, a1, b0, b1, i0, i1, i2, i3] = block;
    let ends = [u16::from_le_bytes([a0, a1]), u16::from_le_bytes([b0, b1])];
    let [a, b] = ends.map(|c| {
        let wide = |v: u16, bits: u32| {
            let v = v & ((1 << bits) - 1);
            u32::from(v << (8 - bits) | v >> (2 * bits - 8))
        };
        [wide(c >> 11, 5), wide(c >> 5, 6), wide(c, 5)]
    });
    let blend = |x: u32, y: u32, of: u32| -> Pixel {
        let c = [0, 1, 2].map(|i| ((a[i] * x + b[i] * y) / of) as u8);
        [c[0], c[1], c[2], 255]
    };
    let colours = if ends[0] > ends[1] {
        [
            blend(1, 0, 1),
            blend(0, 1, 1),
            blend(2, 1, 3),
            blend(1, 2, 3),
        ]
    } else {
        [blend(1, 0, 1), blend(0, 1, 1), blend(1, 1, 2), [0; 4]]
    };
    let indices = u32::from_le_bytes([i0, i1, i2, i3]);
    std::array::from_fn(|i| colours[(indices >> (2 * i) & 3) as usize])
}

/// How a BC7 mode lays its block out: numbers of bits, but for the subsets.
struct Mode {
    subsets: usize,
    partition: u32,
    rotation: u32,
    /// Which of the two index sets is the colour's.
    choice: u32,
    colour: u32,
    alpha: u32,
    /// A lowest bit for each endpoint, or for each subset's pair.
    own_low: bool,
    shared_low: bool,
    index: u32,
    second: u32,
}

#[rustfmt::skip]
const MODES: [Mode; 8] = [
    Mode { subsets: 3, partition: 4, rotation: 0, choice: 0, colour: 4, alpha: 0, own_low: true, shared_low: false, index: 3, second: 0 },
    Mode { subsets: 2, partition: 6, rotation: 0, choice: 0, colour: 6, alpha: 0, own_low: false, shared_low: true, index: 3, second: 0 },
    Mode { subsets: 3, partition: 6, rotation: 0, choice: 0, colour: 5, alpha: 0, own_low: false, shared_low: false, index: 2, second: 0 },
    Mode { subsets: 2, partition: 6, rotation: 0, choice: 0, colour: 7, alpha: 0, own_low: true, shared_low: false, index: 2, second: 0 },
    Mode { subsets: 1, partition: 0, rotation: 2, choice: 1, colour: 5, alpha: 6, own_low: false, shared_low: false, index: 2, second: 3 },
    Mode { subsets: 1, partition: 0, rotation: 2, choice: 0, colour: 7, alpha: 8, own_low: false, shared_low: false, index: 2, second: 2 },
    Mode { subsets: 1, partition: 0, rotation: 0, choice: 0, colour: 7, alpha: 7, own_low: true, shared_low: false, index: 4, second: 0 },
    Mode { subsets: 2, partition: 6, rotation: 0, choice: 0, colour: 5, alpha: 5, own_low: true, shared_low: false, index: 2, second: 0 },
];

/// The second endpoint's share, of 64, by an index of 2, 3 or 4 bits.
const WEIGHTS: [&[u32]; 3] = [
    &[0, 21, 43, 64],
    &[0, 9, 18, 27, 37, 46, 55, 64],
    &[0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64],
];

/// A block's bits, lowest first; past the end they are 0.
struct Bits(u128);

impl Bits {
    fn take(&mut self, n: u32) -> u32 {
        let v = (self.0 & ((1 << n) - 1)) as u32;
        self.0 >>= n;
        v
    }
}

fn bc7(block: [u8; 16]) -> [Pixel; 16] {
    let whole = u128::from_le_bytes(block);
    let Some(mode) = MODES.get(whole.trailing_zeros() as usize) else {
        // The reserved mode: nothing.
        return [[0; 4]; 16];
    };
    let mut bits = Bits(whole >> (whole.trailing_zeros() + 1));
    let partition = bits.take(mode.partition) as usize;
    let rotation = bits.take(mode.rotation) as usize;
    let swapped = bits.take(mode.choice) != 0;
    // The endpoints, two of each subset, a channel after the other.
    let mut ends = [[0u32; 4]; 6];
    let ends = &mut ends[..2 * mode.subsets];
    for channel in 0..4 {
        let n = if channel < 3 { mode.colour } else { mode.alpha };
        for e in ends.iter_mut() {
            e[channel] = bits.take(n);
        }
    }
    let low = u32::from(mode.own_low || mode.shared_low);
    if low != 0 {
        for pair in ends.chunks_exact_mut(2) {
            let first = bits.take(1);
            let second = if mode.shared_low { first } else { bits.take(1) };
            for (e, bit) in pair.iter_mut().zip([first, second]) {
                *e = e.map(|v| v << 1 | bit);
            }
        }
    }
    let wide = |v: u32, n: u32| {
        let v = v << (8 - n);
        v | v >> n
    };
    for e in ends.iter_mut() {
        for v in &mut e[..3] {
            *v = wide(*v, mode.colour + low);
        }
        e[3] = if mode.alpha == 0 {
            255
        } else {
            wide(e[3], mode.alpha + low)
        };
    }
    let subset = |i: usize| match mode.subsets {
        1 => 0,
        2 => usize::from(TWO[partition] >> i & 1),
        _ => (THREE[partition] >> (2 * i) & 3) as usize,
    };
    // Each subset's first index has its highest bit left out: it is 0.
    let anchor = |i: usize| match (mode.subsets, subset(i)) {
        (_, 0) => i == 0,
        (2, _) => i == usize::from(TWO_ANCHOR[partition]),
        (_, 1) => i == usize::from(THREE_ANCHORS[partition].0),
        _ => i == usize::from(THREE_ANCHORS[partition].1),
    };
    let first: [u32; 16] = std::array::from_fn(|i| bits.take(mode.index - u32::from(anchor(i))));
    let second: [u32; 16] = std::array::from_fn(|i| {
        if mode.second == 0 {
            0
        } else {
            bits.take(mode.second - u32::from(i == 0))
        }
    });
    let weight = |n: u32, index: u32| WEIGHTS[n as usize - 2][index as usize];
    std::array::from_fn(|i| {
        let mut colour = weight(mode.index, first[i]);
        let mut alpha = if mode.second == 0 {
            colour
        } else {
            weight(mode.second, second[i])
        };
        if swapped {
            std::mem::swap(&mut colour, &mut alpha);
        }
        let pair = &ends[2 * subset(i)..][..2];
        let mut pixel: Pixel = std::array::from_fn(|c| {
            let w = if c < 3 { colour } else { alpha };
            (((64 - w) * pair[0][c] + w * pair[1][c] + 32) >> 6) as u8
        });
        if rotation != 0 {
            pixel.swap(rotation - 1, 3);
        }
        pixel
    })
}

/// The pixels of the second subset, a bit each, by partition.
#[rustfmt::skip]
const TWO: [u16; 64] = [
    0xCCCC, 0x8888, 0xEEEE, 0xECC8, 0xC880, 0xFEEC, 0xFEC8, 0xEC80,
    0xC800, 0xFFEC, 0xFE80, 0xE800, 0xFFE8, 0xFF00, 0xFFF0, 0xF000,
    0xF710, 0x008E, 0x7100, 0x08CE, 0x008C, 0x7310, 0x3100, 0x8CCE,
    0x088C, 0x3110, 0x6666, 0x366C, 0x17E8, 0x0FF0, 0x718E, 0x399C,
    0xAAAA, 0xF0F0, 0x5A5A, 0x33CC, 0x3C3C, 0x55AA, 0x9696, 0xA55A,
    0x73CE, 0x13C8, 0x324C, 0x3BDC, 0x6996, 0xC33C, 0x9966, 0x0660,
    0x0272, 0x04E4, 0x4E40, 0x2720, 0xC936, 0x936C, 0x39C6, 0x639C,
    0x9336, 0x9CC6, 0x817E, 0xE718, 0xCCF0, 0x0FCC, 0x7744, 0xEE22,
];
/// Every pixel's subset, two bits each, by partition.
#[rustfmt::skip]
const THREE: [u32; 64] = [
    0xAA685050, 0x6A5A5040, 0x5A5A4200, 0x5450A0A8, 0xA5A50000, 0xA0A05050, 0x5555A0A0, 0x5A5A5050,
    0xAA550000, 0xAA555500, 0xAAAA5500, 0x90909090, 0x94949494, 0xA4A4A4A4, 0xA9A59450, 0x2A0A4250,
    0xA5945040, 0x0A425054, 0xA5A5A500, 0x55A0A0A0, 0xA8A85454, 0x6A6A4040, 0xA4A45000, 0x1A1A0500,
    0x0050A4A4, 0xAAA59090, 0x14696914, 0x69691400, 0xA08585A0, 0xAA821414, 0x50A4A450, 0x6A5A0200,
    0xA9A58000, 0x5090A0A8, 0xA8A09050, 0x24242424, 0x00AA5500, 0x24924924, 0x24499224, 0x50A50A50,
    0x500AA550, 0xAAAA4444, 0x66660000, 0xA5A0A5A0, 0x50A050A0, 0x69286928, 0x44AAAA44, 0x66666600,
    0xAA444444, 0x54A854A8, 0x95809580, 0x96969600, 0xA85454A8, 0x80959580, 0xAA141414, 0x96960000,
    0xAAAA1414, 0xA05050A0, 0xA0A5A5A0, 0x96000000, 0x40804080, 0xA9A8A9A8, 0xAAAAAA44, 0x2A4A5254,
];
/// The pixel of the second subset whose index is a bit short.
#[rustfmt::skip]
const TWO_ANCHOR: [u8; 64] = [
    15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15,
    15, 2, 8, 2, 2, 8, 8, 15, 2, 8, 2, 2, 8, 8, 2, 2,
    15, 15, 6, 8, 2, 8, 15, 15, 2, 8, 2, 2, 2, 15, 15, 6,
    6, 2, 6, 8, 15, 15, 2, 2, 15, 15, 15, 15, 15, 2, 2, 15,
];
/// The same of the second and the third subset.
#[rustfmt::skip]
const THREE_ANCHORS: [(u8, u8); 64] = [
    (3, 15), (3, 8), (15, 8), (15, 3), (8, 15), (3, 15), (15, 3), (15, 8),
    (8, 15), (8, 15), (6, 15), (6, 15), (6, 15), (5, 15), (3, 15), (3, 8),
    (3, 15), (3, 8), (8, 15), (15, 3), (3, 15), (3, 8), (6, 15), (10, 8),
    (5, 3), (8, 15), (8, 6), (6, 10), (8, 15), (5, 15), (15, 10), (15, 8),
    (8, 15), (15, 3), (3, 15), (5, 10), (6, 10), (10, 8), (8, 9), (15, 10),
    (15, 6), (3, 15), (15, 8), (5, 15), (15, 3), (15, 6), (15, 6), (15, 8),
    (3, 15), (15, 3), (5, 15), (5, 15), (5, 15), (8, 15), (5, 15), (10, 15),
    (5, 15), (10, 15), (8, 15), (13, 15), (15, 3), (12, 15), (3, 15), (3, 8),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// 2304 made-up blocks, every mode and the reserved one in turn, against
    /// what an independent decoder (Pillow's) makes of the same blocks.
    #[test]
    fn bc7_decodes_every_mode_as_another_decoder_does() {
        let mut state = 0x9E37_79B9_7F4A_7C15u64;
        let mut next = || {
            state ^= state >> 12;
            state ^= state << 25;
            state ^= state >> 27;
            u128::from(state.wrapping_mul(0x2545_F491_4F6C_DD1D))
        };
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        for i in 0..2304 {
            let v = next() | next() << 64;
            let mode = i % 9;
            let v = if mode == 8 {
                v >> 8 << 8
            } else {
                v >> (mode + 1) << (mode + 1) | 1 << mode
            };
            for byte in bc7(v.to_le_bytes()).as_flattened() {
                hash = (hash ^ u64::from(*byte)).wrapping_mul(0x100_0000_01b3);
            }
        }
        assert_eq!(hash, 0x413b8be38f44b7b);
    }

    #[test]
    fn bc1_blends_two_colours_or_keeps_one_clear() {
        // Red to blue, the indices 0 1 2 3 in each row.
        let four = bc1([0x00, 0xF8, 0x1F, 0x00, 0xE4, 0xE4, 0xE4, 0xE4]);
        assert_eq!(
            four[..4],
            [
                [255, 0, 0, 255],
                [0, 0, 255, 255],
                [170, 0, 85, 255],
                [85, 0, 170, 255]
            ]
        );
        assert_eq!(four[4..8], four[..4]);
        // The first not above the second: the middle, and nothing.
        let three = bc1([0x1F, 0x00, 0x00, 0xF8, 0xE4, 0xE4, 0xE4, 0xE4]);
        assert_eq!(
            three[..4],
            [
                [0, 0, 255, 255],
                [255, 0, 0, 255],
                [127, 0, 127, 255],
                [0; 4]
            ]
        );
    }

    #[test]
    fn pictures_are_cut_to_their_size_and_short_ones_refused() {
        assert_eq!(Format::Bc7.size(512, 256), 0x20000);
        assert_eq!(Format::Bc1.size(5, 5), 32);
        // A 5 x 5 picture of four blocks, each of one colour.
        let blocks: Vec<u8> = [0xF800u16, 0x07E0, 0x001F, 0xFFFF]
            .iter()
            .flat_map(|c| [c.to_le_bytes(), [0; 2], [0; 2], [0; 2]].concat())
            .collect();
        let px = rgba(Format::Bc1, &blocks, 5, 5).unwrap();
        assert_eq!(
            (px.len(), px[0], px[4]),
            (25, [255, 0, 0, 255], [0, 255, 0, 255])
        );
        assert_eq!((px[20], px[24]), ([0, 0, 255, 255], [255; 4]));
        assert!(rgba(Format::Bc1, &blocks[..31], 5, 5).is_none());
        assert_eq!(rgba(Format::Bc7, &[], 0, 0), Some(Vec::new()));
    }
}
