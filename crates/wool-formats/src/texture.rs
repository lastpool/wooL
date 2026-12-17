//! Texture layouts of the console GPU (RDNA2, GFX10.3): a texture's size and
//! alignment, where each mip and array slice starts, the address of each
//! element, and copies between tiled memory and linear rows.
//!
//! Units: an element is a texel, or a 4x4 block of a block-compressed
//! format. Mips of one array slice (or one depth slab of a thick 3D texture)
//! are stored together, smallest first: the mip tail (the small mips sharing
//! one block) at offset 0, mip 0 last.
//!
//! The algorithm follows AMD's address library (addrlib), as shipped in Mesa
//! under `src/amd/addrlib`: block dimensions, mip placement and mip tails
//! from `gfx10addrlib.cpp` and `addrlib2.cpp`
//! (`ComputeSurfaceInfoMacroTiled`, `ComputeThinBlockDimension`,
//! `GetMipTailDim`, `GetMaxNumMipsInTail`, `HwlComputeSurfaceInfoLinear`,
//! `ComputeSurfaceAddrFromCoordMacroTiled`), and the 256-byte micro tile
//! patterns in `MICRO` from `gfx10SwizzlePattern.h` (the RB+ tables, as on
//! RDNA2). addrlib carries this notice:
//!
//! Copyright (C) 2007-2026 Advanced Micro Devices, Inc. All rights reserved.
//! SPDX-License-Identifier: MIT
//!
//! Permission is hereby granted, free of charge, to any person obtaining a
//! copy of this software and associated documentation files (the
//! "Software"), to deal in the Software without restriction, including
//! without limitation the rights to use, copy, modify, merge, publish,
//! distribute, sublicense, and/or sell copies of the Software, and to permit
//! persons to whom the Software is furnished to do so, subject to the
//! following conditions: the above copyright notice and this permission
//! notice shall be included in all copies or substantial portions of the
//! Software. THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
//! EXPRESS OR IMPLIED.

use std::sync::atomic::{AtomicUsize, Ordering};

/// A swizzle mode, by its hardware number (addrlib's `ADDR_SW_*` order).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Swizzle(pub u32);

impl Swizzle {
    pub const LINEAR: Swizzle = Swizzle(0);
    pub const SW_256B_S: Swizzle = Swizzle(1);
    pub const SW_256B_D: Swizzle = Swizzle(2);
    pub const SW_4KB_S: Swizzle = Swizzle(5);
    pub const SW_4KB_D: Swizzle = Swizzle(6);
    pub const SW_64KB_S: Swizzle = Swizzle(9);
    pub const SW_64KB_D: Swizzle = Swizzle(10);
    pub const SW_64KB_S_T: Swizzle = Swizzle(17);
    pub const SW_64KB_D_T: Swizzle = Swizzle(18);
    pub const SW_4KB_S_X: Swizzle = Swizzle(21);
    pub const SW_4KB_D_X: Swizzle = Swizzle(22);
    pub const SW_4KB_R_X: Swizzle = Swizzle(23);
    pub const SW_64KB_Z_X: Swizzle = Swizzle(24);
    pub const SW_64KB_S_X: Swizzle = Swizzle(25);
    pub const SW_64KB_D_X: Swizzle = Swizzle(26);
    pub const SW_64KB_R_X: Swizzle = Swizzle(27);

    /// log2 of the block size in bytes (0 for linear); `None` for modes
    /// GFX10 does not have.
    pub fn block_log2(self) -> Option<u32> {
        Some(match self.0 {
            0 => 0,
            1 | 2 => 8,
            5 | 6 | 21..=23 => 12,
            9 | 10 | 17 | 18 | 24..=27 => 16,
            _ => return None,
        })
    }

    fn standard(self) -> bool {
        matches!(self.0, 1 | 5 | 9 | 17 | 21 | 25)
    }

    fn display(self) -> bool {
        matches!(self.0, 2 | 6 | 10 | 18 | 22 | 26)
    }

    fn z_order(self) -> bool {
        self.0 == 24
    }

    /// Pipe and bank XOR modes (`_T`, `_X`): their addresses depend on the
    /// GPU's pipe configuration.
    pub fn xor(self) -> bool {
        self.0 >= 16
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dimension {
    Tex1d,
    Tex2d,
    Tex3d,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// The description makes no texture (zero size, bad element size, a
    /// mode this dimension cannot use, too many mips).
    Invalid,
    /// A valid layout whose addressing is not implemented here.
    Unsupported,
    /// A buffer is smaller than the layout or the rows need.
    TooSmall,
}

/// One plane of a texture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Desc {
    pub dimension: Dimension,
    /// In texels.
    pub width: u32,
    pub height: u32,
    /// Depth of a 3D texture, else the array size.
    pub depth: u32,
    pub mips: u32,
    /// 1, 2, 4, 8 or 16.
    pub element_bytes: u32,
    /// Texels per element side: 1, or 4 for block compression.
    pub block: u32,
    pub samples: u32,
    pub swizzle: Swizzle,
}

/// Elements along one side of mip `mip`, as data and copies see it: texels
/// halve rounding down (to at least 1), then round up to whole elements.
fn dim(texels: u32, mip: u32, block: u32) -> u32 {
    (texels >> mip).max(1).div_ceil(block)
}

/// Elements along one side of mip `mip` for placement (padding, tail,
/// offsets): addrlib halves mip 0's elements rounding up, which can be one
/// more than [`dim`] for odd sizes.
fn padded_dim(texels: u32, mip: u32, block: u32) -> u32 {
    texels.max(1).div_ceil(block).div_ceil(1 << mip)
}

/// Where one mip lives inside a slice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mip {
    /// Size in elements (depth 1 unless the texture is 3D).
    pub width: u32,
    pub height: u32,
    pub depth: u32,
    /// Padded size in elements: whole blocks, or the tail's share of one.
    pub pitch: u32,
    pub rows: u32,
    pub depth_pitch: u32,
    /// Byte offset of its first block in the slice (0 in the tail).
    pub offset: u64,
    /// In the mip tail: byte offset inside the tail block and the element
    /// position the mip starts at.
    pub tail: Option<Tail>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tail {
    pub offset: u32,
    pub x: u32,
    pub y: u32,
    pub z: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    pub desc: Desc,
    /// Block dimensions in elements (linear: the pitch alignment, 1, 1).
    pub block: [u32; 3],
    /// `log2(block[i])` cached for shift/mask coordinate math.
    block_log2: [u8; 3],
    /// 3D blocks span `block[2]` depth slices (GFX10 3D `S` and `D` modes).
    pub thick: bool,
    /// Array slices, depth slabs of `block[2]` slices (thick), or depth
    /// slices (thin and linear 3D).
    pub slices: u32,
    /// Bytes of one slice: its whole mip chain.
    pub slice_size: u64,
    pub size: u64,
    pub alignment: u64,
    /// The first mip in the tail; `mips.len()` without one.
    pub first_tail_mip: u32,
    pub mips: Vec<Mip>,
    /// Byte offsets inside a block of each element coordinate bit, per
    /// axis; empty for linear and unsupported modes.
    pattern: [Vec<u32>; 3],
    /// A thick layout as #1436 made it ([`thick_slabs_old`]): each mip's
    /// slabs packed together in one slice, slab `s` of a mip at
    /// `offset + s * slab`. Otherwise every slab holds its whole chain, as
    /// addrlib addresses it (#3845, #4123).
    mip_major: bool,
}

/// Whether thick 3D volumes keep #1436's layout (each mip's depth slabs
/// packed together, the volume one slice): the default. `WOOL_THICK_SLABS=new`
/// takes addrlib's instead, where every 16-slice slab holds its whole mip
/// chain (#3845, upstream's open #4123). Off by default since 2026-12-11:
/// with it the clouds came out thick and light ones never showed, which is
/// unexplained (to return to it: `=new`, and compare thin clouds against
/// `=old`). Read once.
pub fn thick_slabs_old() -> bool {
    static OLD: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *OLD.get_or_init(|| parse_thick_slabs(std::env::var("WOOL_THICK_SLABS").ok().as_deref()))
}

/// `old` (and unset, or anything but `new`): #1436's layout.
fn parse_thick_slabs(value: Option<&str>) -> bool {
    !value.is_some_and(|v| v.trim().eq_ignore_ascii_case("new"))
}

/// Micro tile (256 bytes) patterns by log2 of the element size: for each
/// address bit, the element coordinate bit it takes (`x0`, `y1`, `z0`...),
/// `--` for the bits inside an element. Thin `S`, thin `D`, thick `S`
/// (also the `D` 3D modes). From addrlib's `GFX10_SW_256_S_RBPLUS`,
/// `GFX10_SW_256_D_RBPLUS` and `GFX10_SW_4K_S3_RBPLUS` patterns; the larger
/// blocks add bits Y, X (thin) or Y, X, Z (thick) in turn.
const MICRO: [[&[u8; 16]; 5]; 3] = [
    [
        b"x0x1x2x3y0y1y2y3",
        b"--x0x1x2y0y1y2x3",
        b"----x0x1y0y1y2x2",
        b"------x0y0y1x1x2",
        b"--------y0y1x0x1",
    ],
    [
        b"x0x1x2y1y0y2x3y3",
        b"--x0x1x2y0y1y2x3",
        b"----x0x1y0y1x2y2",
        b"------x0y0x1x2y1",
        b"--------x0y0x1y1",
    ],
    [
        b"x0x1z0y0z1y1x2z2",
        b"--x0z0y0z1y1x1z2",
        b"----x0y0z0y1x1z1",
        b"------x0z0y0x1z1",
        b"--------z0y0x0z1",
    ],
];

/// For each axis, the address bit each coordinate bit lands on.
fn pattern(kind: usize, element_log2: u32, block_log2: u32) -> [Vec<u32>; 3] {
    let mut axes: [Vec<u32>; 3] = Default::default();
    let micro = MICRO[kind][element_log2 as usize];
    for bit in 0..8u32 {
        let (axis, index) = (micro[2 * bit as usize], micro[2 * bit as usize + 1]);
        let axis = match axis {
            b'x' => 0,
            b'y' => 1,
            b'z' => 2,
            _ => continue,
        };
        let index = usize::from(index - b'0');
        let to = &mut axes[axis];
        if to.len() <= index {
            to.resize(index + 1, 0);
        }
        to[index] = bit;
    }
    let order: &[usize] = if kind == 2 { &[1, 0, 2] } else { &[1, 0] };
    for (bit, axis) in (8..block_log2).zip(order.iter().cycle()) {
        axes[*axis].push(bit);
    }
    axes
}

/// Byte offsets inside a block for coordinates 0..2^bits of one axis.
fn spread(bits: &[u32]) -> Vec<u32> {
    (0..1u32 << bits.len())
        .map(|c| {
            bits.iter()
                .enumerate()
                .map(|(i, &to)| ((c >> i) & 1) << to)
                .sum()
        })
        .collect()
}

const MAX_MIPS: u32 = 16;

/// The largest width, height and depth (or array size) accepted, in texels.
/// GFX10's image descriptors hold at most 16384 texels per side, so no
/// texture the GPU can use is refused. The bound also keeps every size
/// computed below within `u64` (and its `u32` steps), which unchecked
/// values from a title would otherwise overflow.
const MAX_EXTENT: u32 = 1 << 14;

/// 256-byte micro tile dimensions by log2 element size, 2D and 3D.
const BLOCK_256_2D: [[u32; 2]; 5] = [[16, 16], [16, 8], [8, 8], [8, 4], [4, 4]];
const BLOCK_256_3D: [[u32; 3]; 5] = [[8, 4, 8], [4, 4, 8], [4, 4, 4], [4, 2, 4], [2, 2, 4]];
const BLOCK_1K_3D: [[u32; 3]; 5] = [[16, 8, 8], [8, 8, 8], [8, 8, 4], [8, 4, 4], [4, 4, 4]];

impl Layout {
    pub fn new(desc: &Desc) -> Result<Layout, Error> {
        let d = *desc;
        let block_log2 = d.swizzle.block_log2().ok_or(Error::Invalid)?;
        let valid = (1..=MAX_EXTENT).contains(&d.width)
            && (1..=MAX_EXTENT).contains(&d.height)
            && (1..=MAX_EXTENT).contains(&d.depth)
            && (1..=MAX_MIPS).contains(&d.mips)
            && d.element_bytes.is_power_of_two()
            && d.element_bytes <= 16
            && matches!(d.block, 1 | 4)
            && d.samples.is_power_of_two()
            && d.samples <= 8
            && (d.samples == 1 || (d.dimension == Dimension::Tex2d && d.mips == 1))
            && (d.dimension != Dimension::Tex1d || d.height == 1)
            && (d.dimension != Dimension::Tex3d
                || matches!(d.swizzle.0, 0 | 5 | 9 | 17 | 21 | 24..=27));
        if !valid {
            return Err(Error::Invalid);
        }
        if block_log2 == 0 {
            Ok(Layout::linear(d))
        } else {
            Ok(Layout::tiled(d, block_log2, thick_slabs_old()))
        }
    }

    /// `HwlComputeSurfaceInfoLinear`: rows aligned to 256 bytes, mips packed
    /// smallest first, a 3D texture's depth slices each hold the chain.
    fn linear(d: Desc) -> Layout {
        let bpe = u64::from(d.element_bytes);
        let align = 256 / d.element_bytes;
        let three_d = d.dimension == Dimension::Tex3d;
        let mut mips = vec![];
        let mut offset = 0;
        for i in (0..d.mips).rev() {
            let h = padded_dim(d.height, i, d.block);
            let pitch = padded_dim(d.width, i, d.block).next_multiple_of(align);
            mips.push(Mip {
                width: dim(d.width, i, d.block),
                height: dim(d.height, i, d.block),
                depth: if three_d { dim(d.depth, i, 1) } else { 1 },
                pitch,
                rows: h,
                depth_pitch: if three_d { d.depth } else { 1 },
                offset,
                tail: None,
            });
            offset += u64::from(pitch) * u64::from(h) * bpe;
        }
        mips.reverse();
        Layout {
            desc: d,
            block: [align, 1, 1],
            block_log2: [align.trailing_zeros() as u8, 0, 0],
            thick: false,
            slices: d.depth,
            slice_size: offset,
            size: offset * u64::from(d.depth),
            alignment: 256,
            first_tail_mip: d.mips,
            mips,
            pattern: Default::default(),
            mip_major: false,
        }
    }

    /// `old`: [`thick_slabs_old`], for a thick layout only.
    fn tiled(d: Desc, block_log2: u32, old: bool) -> Layout {
        let element_log2 = d.element_bytes.trailing_zeros();
        let bpe = u64::from(d.element_bytes);
        let block_bytes = 1u64 << block_log2;
        let thick = d.dimension == Dimension::Tex3d && (d.swizzle.standard() || d.swizzle.display());
        let mip_major = thick && old;
        let block = if thick {
            // ComputeThickBlockDimension
            let amp = (block_log2 - 10) / 3;
            let rest = (block_log2 - 10) % 3;
            let b = BLOCK_1K_3D[element_log2 as usize];
            [b[0] << amp, b[1] << (amp + rest / 2), b[2] << (amp + u32::from(rest != 0))]
        } else {
            // ComputeThinBlockDimension
            let samples_log2 = d.samples.trailing_zeros();
            let elements_log2 = block_log2 - element_log2 - samples_log2;
            let wide = samples_log2 & 1 == 0 || block_log2 & 1 != 0;
            let w = (elements_log2 + u32::from(wide)) / 2;
            [1 << w, 1 << (elements_log2 - w), 1]
        };
        let slices = d.depth.next_multiple_of(block[2]);
        let three_d = d.dimension == Dimension::Tex3d;
        // Mip depths placed by a thick layout (thin ones store depth as
        // slices).
        let mip_depth = |i: u32| if thick { padded_dim(d.depth, i, 1) } else { 1 };
        let depth_of = |i: u32| if three_d { dim(d.depth, i, 1) } else { 1 };
        let (width, height) = (|i| dim(d.width, i, d.block), |i| dim(d.height, i, d.block));
        let padded = |i| (padded_dim(d.width, i, d.block), padded_dim(d.height, i, d.block));
        let addressable = !d.swizzle.xor() && d.samples == 1;
        let pattern = if addressable {
            let kind = if thick {
                2
            } else {
                usize::from(d.swizzle.display())
            };
            pattern(kind, element_log2, block_log2).map(|bits| spread(&bits))
        } else {
            Default::default()
        };
        let mut mips = Vec::with_capacity(d.mips as usize);
        let mut first_tail_mip = d.mips;
        let mut slice_size = 0u64;
        if d.mips == 1 {
            let pitch = width(0).next_multiple_of(block[0]);
            let rows = height(0).next_multiple_of(block[1]);
            mips.push(Mip {
                width: width(0),
                height: height(0),
                depth: depth_of(0),
                pitch,
                rows,
                depth_pitch: if three_d { slices } else { 1 },
                offset: 0,
                tail: None,
            });
            slice_size = if mip_major {
                u64::from(pitch) * u64::from(rows) * u64::from(slices) * bpe * u64::from(d.samples)
            } else {
                u64::from(pitch) * u64::from(rows) * bpe * u64::from(d.samples)
            };
        } else {
            // GetMipTailDim: the largest mip the tail takes.
            let mut tail_max = block;
            if thick {
                match block_log2 % 3 {
                    0 => tail_max[1] >>= 1,
                    1 => tail_max[0] >>= 1,
                    _ => tail_max[2] >>= 1,
                }
            } else {
                tail_max[0] >>= 1;
            }
            // GetMaxNumMipsInTail; 256-byte blocks have no tail
            // (`ComputeSurfaceInfoMicroTiled`).
            let effective = if thick {
                block_log2 - (block_log2 - 8) / 3
            } else {
                block_log2
            };
            let max_in_tail = match effective {
                8 => 0,
                9..=11 => 1 + (1 << (effective - 9)),
                _ => effective - 4,
            };
            // dsMipmapHtileFix: 8- and 16-bit depth enter the tail as 32-bit.
            let mut fixed = tail_max;
            if d.swizzle.z_order() && element_log2 <= 1 {
                let b = BLOCK_256_2D[element_log2 as usize];
                fixed[0] /= b[0] / BLOCK_256_2D[2][0];
                fixed[1] /= b[1] / BLOCK_256_2D[2][1];
            }
            let mut sizes = vec![];
            for i in 0..d.mips {
                let (w, h) = padded(i);
                // IsInMipTail: width, height and mip count only, also for
                // thick layouts (a deep tail mip spans several slabs).
                // #1436's layout also asked the depth to fit one slab.
                if w <= fixed[0]
                    && h <= fixed[1]
                    && (!mip_major || mip_depth(i) <= fixed[2])
                    && d.mips - i <= max_in_tail
                {
                    first_tail_mip = i;
                    slice_size += if mip_major {
                        block_bytes
                    } else {
                        block_bytes / u64::from(block[2])
                    };
                    break;
                }
                let pitch = w.next_multiple_of(block[0]);
                let rows = h.next_multiple_of(block[1]);
                let depth = mip_depth(i).next_multiple_of(block[2]);
                let one = u64::from(pitch) * u64::from(rows) * bpe;
                if mip_major {
                    // #1436: the mip's whole depth, its slabs together.
                    let mip_bytes = one * u64::from(depth);
                    slice_size += mip_bytes;
                    sizes.push(mip_bytes);
                } else {
                    slice_size += one;
                    // mipSliceSize: one slab of this mip.
                    sizes.push(one * u64::from(block[2]));
                }
                mips.push(Mip {
                    width: width(i),
                    height: height(i),
                    depth: depth_of(i),
                    pitch,
                    rows,
                    depth_pitch: if three_d { depth } else { 1 },
                    offset: 0,
                    tail: None,
                });
            }
            // Standard mips from the smallest up, after the tail block.
            let mut offset = if first_tail_mip < d.mips {
                block_bytes
            } else {
                0
            };
            for i in (0..first_tail_mip as usize).rev() {
                mips[i].offset = offset;
                offset += sizes[i];
            }
            let micro = if thick {
                let b = BLOCK_256_3D[element_log2 as usize];
                [b[0], b[1]]
            } else {
                BLOCK_256_2D[element_log2 as usize]
            };
            let (mut pitch, mut rows) = (tail_max[0], tail_max[1]);
            for i in first_tail_mip..d.mips {
                let m = max_in_tail - 1 - (i - first_tail_mip);
                let offset = if m > 6 { 16 << m } else { m << 8 };
                // Address bits 8.. of the offset, odd ones x, even ones y.
                let bits = |from: u32| (0..6).map(|b| ((offset >> (from + 2 * b)) & 1) << b).sum();
                let (mut x, mut y): (u32, u32) = (bits(9), bits(8));
                if block_log2 & 1 != 0 {
                    std::mem::swap(&mut x, &mut y);
                    if element_log2 & 1 != 0 {
                        y = (y << 1) | (x & 1);
                        x >>= 1;
                    }
                }
                let tx = x * micro[0];
                let ty = y * micro[1];
                let tz = 0;
                let tail_offset = if thick {
                    if !pattern[0].is_empty() {
                        pattern[0][tx as usize] | pattern[1][ty as usize] | pattern[2][tz as usize]
                    } else {
                        (0..6)
                            .map(|b| (((y >> b) & 1) << (8 + 3 * b)) | (((x >> b) & 1) << (9 + 3 * b)))
                            .sum()
                    }
                } else {
                    offset
                };
                mips.push(Mip {
                    width: width(i),
                    height: height(i),
                    depth: depth_of(i),
                    pitch,
                    rows,
                    depth_pitch: if thick {
                        mip_depth(i).next_multiple_of(BLOCK_256_3D[element_log2 as usize][2])
                    } else {
                        1
                    },
                    offset: 0,
                    tail: Some(Tail {
                        offset: tail_offset,
                        x: tx,
                        y: ty,
                        z: tz,
                    }),
                });
                pitch = (pitch >> 1).max(micro[0]);
                rows = (rows >> 1).max(micro[1]);
            }
        }
        // Thick layouts store each depth slab's whole chain together
        // (addrlib: `sliceSize * blockSlices` per slab, #3845).
        // `Mip::offset` is addrlib's `macroBlockOffset`; the mip-major
        // `ADDR2_MIP_INFO::offset` is not used for addressing. #1436's
        // layout ([`thick_slabs_old`]) packed each mip's own slabs
        // contiguously instead, the whole volume one slice.
        let (slices, slice_size) = if mip_major {
            (1, slice_size)
        } else {
            (slices / block[2], slice_size * u64::from(block[2]))
        };
        Layout {
            desc: d,
            block,
            block_log2: [
                block[0].trailing_zeros() as u8,
                block[1].trailing_zeros() as u8,
                block[2].trailing_zeros() as u8,
            ],
            thick,
            slices,
            slice_size,
            size: slice_size * u64::from(slices),
            alignment: block_bytes,
            first_tail_mip,
            mips,
            pattern,
            mip_major,
        }
    }

    /// Whether [`Layout::offset`] and the copies work for this layout:
    /// linear and the modes without pipe or bank XOR, single-sampled.
    ///
    /// shortcut: no addressing for the XOR modes (`_X`, `_T`) and MSAA;
    /// they need the GPU's pipe and bank configuration (Series X and S
    /// differ). Titles use them for render targets and depth, which the
    /// host renders; add them when a title copies into or out of one.
    pub fn addressable(&self) -> bool {
        self.desc.swizzle == Swizzle::LINEAR || !self.pattern[0].is_empty()
    }

    /// The slice and the depth inside it for `z` (an array slice or a 3D
    /// depth slice).
    fn split(&self, z: u32) -> (u32, u32) {
        if self.thick {
            let bz = self.block_log2[2];
            (z >> bz, z & ((1 << bz) - 1))
        } else {
            (z, 0)
        }
    }

    /// Byte offset of element (`x`, `y`) of mip `mip` in array slice or
    /// depth slice `z`. Coordinates must lie inside the mip.
    pub fn offset(&self, mip: u32, x: u32, y: u32, z: u32) -> Result<u64, Error> {
        let m = self.mips.get(mip as usize).ok_or(Error::Invalid)?;
        let depth = if self.desc.dimension == Dimension::Tex3d {
            m.depth
        } else {
            self.slices
        };
        let inside = x < m.width && y < m.height && z < depth;
        if !inside || !self.addressable() {
            return Err(if inside {
                Error::Unsupported
            } else {
                Error::Invalid
            });
        }
        let (slice, z) = self.split(z);
        let base = if self.mip_major {
            let slab = u64::from(m.pitch)
                * u64::from(m.rows)
                * u64::from(self.block[2])
                * u64::from(self.desc.element_bytes);
            m.offset + u64::from(slice) * slab
        } else {
            u64::from(slice) * self.slice_size + m.offset
        };
        if self.desc.swizzle == Swizzle::LINEAR {
            let row = u64::from(y) * u64::from(m.pitch) + u64::from(x);
            return Ok(base + row * u64::from(self.desc.element_bytes));
        }
        Ok(base + self.row(m, y, z) + self.column(m, x))
    }

    /// The part of an address that depends on the row (and depth in a
    /// thick block).
    fn row(&self, m: &Mip, y: u32, z: u32) -> u64 {
        let [bw_l2, bh_l2, _] = self.block_log2;
        let log2 = self.alignment.trailing_zeros();
        // In the tail the pattern of the shifted position gives the mip's
        // offset inside the tail block.
        let y = y + m.tail.map_or(0, |t| t.y);
        let z = z + m.tail.map_or(0, |t| t.z);
        let blocks = u64::from(y >> bh_l2) * u64::from(m.pitch >> bw_l2);
        (blocks << log2) + u64::from(self.pattern[1][(y & ((1 << bh_l2) - 1)) as usize] | self.pattern[2][z as usize])
    }

    /// The part of an address that depends on the column.
    fn column(&self, m: &Mip, x: u32) -> u64 {
        let bw_l2 = self.block_log2[0];
        let x = x + m.tail.map_or(0, |t| t.x);
        (u64::from(x >> bw_l2) << self.alignment.trailing_zeros())
            + u64::from(self.pattern[0][(x & ((1 << bw_l2) - 1)) as usize])
    }

    /// Depth slices a subresource of mip `mip` covers: the mip's depth for
    /// 3D textures, else 1 (one array slice).
    pub fn subresource_depth(&self, mip: u32) -> u32 {
        self.mips.get(mip as usize).map_or(0, |m| m.depth)
    }

    /// The bytes from the texture's start that mip `first` and the smaller
    /// ones take: the smaller a mip, the nearer the start it lies, so a
    /// title that streams textures has memory for the smaller mips only and
    /// another texture right behind them. All of the layout where slices
    /// follow each other (each holds its whole chain).
    pub fn bytes_from(&self, first: u32) -> u64 {
        let whole = first == 0
            || self.slices != 1
            || self.thick
            || self.desc.dimension == Dimension::Tex3d
            || self.desc.samples != 1
            || first >= self.desc.mips;
        if whole {
            return self.size;
        }
        self.mips[first as usize..]
            .iter()
            .map(|m| match m.tail {
                Some(_) => self.alignment,
                None => m.offset + u64::from(m.pitch) * u64::from(m.rows) * u64::from(self.desc.element_bytes),
            })
            .max()
            .unwrap_or(self.size)
            .min(self.size)
    }

    /// Copies one subresource out of tiled memory (the whole texture,
    /// [`Layout::size`] bytes, or the [`Layout::bytes_from`] of the mip)
    /// into linear rows: mip `mip` of array slice
    /// `slice` (3D: every depth slice of the mip, `slice` 0). Rows are
    /// `row_pitch` bytes apart, depth slices `depth_pitch`.
    ///
    /// A large one (16 MiB or more) is split into bands of rows on helper
    /// threads (#3635), unless `WOOL_DETILE_BANDS=0` ([`detile_bands`]).
    pub fn detile(
        &self,
        tiled: &[u8],
        mip: u32,
        slice: u32,
        linear: &mut [u8],
        row_pitch: usize,
        depth_pitch: usize,
    ) -> Result<(), Error> {
        let bands = if detile_bands() { Bands::LARGE } else { Bands::NONE };
        self.walk::<true>(tiled, linear, mip, slice, row_pitch, depth_pitch, bands, &DETILE_HELPERS_BUSY)
            .map(|_| ())
    }

    /// The reverse of [`Layout::detile`]: linear rows into tiled memory.
    pub fn tile(
        &self,
        tiled: &mut [u8],
        mip: u32,
        slice: u32,
        linear: &[u8],
        row_pitch: usize,
        depth_pitch: usize,
    ) -> Result<(), Error> {
        // Tiling writes the tiled copy, where the rows of bands interleave:
        // always on this thread.
        self.walk::<false>(linear, tiled, mip, slice, row_pitch, depth_pitch, Bands::NONE, &DETILE_HELPERS_BUSY)
            .map(|_| ())
    }

    /// Copies contiguous runs in one direction between the two layouts.
    /// A detile as large as `bands` asks is split into bands of rows, run
    /// by this thread and helpers from the budget `busy` counts. Returns
    /// how many threads copied: 1, or the bands.
    #[allow(clippy::too_many_arguments)]
    fn walk<const DETILE: bool>(
        &self,
        src: &[u8],
        dst: &mut [u8],
        mip: u32,
        slice: u32,
        row_pitch: usize,
        depth_pitch: usize,
        bands: Bands,
        busy: &AtomicUsize,
    ) -> Result<usize, Error> {
        let m = self.mips.get(mip as usize).ok_or(Error::Invalid)?;
        let depth = m.depth;
        let first = if self.desc.dimension == Dimension::Tex3d {
            if slice != 0 {
                return Err(Error::Invalid);
            }
            0
        } else {
            slice
        };
        if first >= self.slices {
            return Err(Error::Invalid);
        }
        if !self.addressable() {
            return Err(Error::Unsupported);
        }
        let n = self.desc.element_bytes as usize;
        let bytes = m.width as usize * n;
        let need = (depth as usize - 1)
            .checked_mul(depth_pitch)
            .zip((m.height as usize - 1).checked_mul(row_pitch))
            .and_then(|(depth_offset, row_offset)| depth_offset.checked_add(row_offset))
            .and_then(|offset| offset.checked_add(bytes))
            .ok_or(Error::TooSmall)?;
        let (tiled_len, linear_len) = if DETILE {
            (src.len(), dst.len())
        } else {
            (dst.len(), src.len())
        };
        if tiled_len < self.bytes_from(mip) as usize || linear_len < need || row_pitch < bytes {
            return Err(Error::TooSmall);
        }
        if self.desc.swizzle == Swizzle::LINEAR {
            for z in 0..depth {
                let (s, _) = self.split(first + z);
                let base = u64::from(s) * self.slice_size + m.offset;
                for y in 0..m.height {
                    let linear_row = z as usize * depth_pitch + y as usize * row_pitch;
                    let tiled_row = base + u64::from(y) * u64::from(m.pitch) * n as u64;
                    copy_run::<DETILE>(src, dst, tiled_row as usize, linear_row, bytes);
                }
            }
            return Ok(1);
        }
        // The row and depth contribute one common base to every column, so
        // the same contiguous runs repeat on every row, including mip tails.
        thread_local! {
            static RUNS: std::cell::RefCell<Vec<(usize, usize, usize)>> =
                const { std::cell::RefCell::new(Vec::new()) };
        }
        let workers = RUNS.with(|runs| {
            let mut runs = runs.borrow_mut();
            runs.clear();
            let mut first_linear = 0;
            let mut first_tiled = self.column(m, 0) as usize;
            for x in 1..m.width {
                let offset = self.column(m, x) as usize;
                let at = x as usize * n;
                if offset != first_tiled + (at - first_linear) {
                    runs.push((first_tiled, first_linear, at - first_linear));
                    first_tiled = offset;
                    first_linear = at;
                }
            }
            runs.push((first_tiled, first_linear, bytes - first_linear));
            // A mip can end partway through the last run. Check the other runs
            // once so each row can copy them as fixed-size chunks.
            let (body, last) = runs.split_at(runs.len().saturating_sub(1));
            let chunk_size = body.first().map(|run| run.2).filter(|&size| {
                body.iter()
                    .all(|&(offset, _, len)| len == size && offset.is_multiple_of(size))
            });
            let slab = u64::from(m.pitch)
                * u64::from(m.rows)
                * u64::from(self.block[2])
                * n as u64;
            // Rows `y0..y1` of depth slice `z`, into or out of `dst`, whose
            // first byte is linear offset `dst_at` (0: all of it).
            let rows = |dst: &mut [u8], dst_at: usize, z: u32, y0: u32, y1: u32| {
                let (s, inner) = self.split(first + z);
                let base = if self.mip_major {
                    m.offset + u64::from(s) * slab
                } else {
                    u64::from(s) * self.slice_size + m.offset
                };
                for y in y0..y1 {
                    let linear_row = z as usize * depth_pitch + y as usize * row_pitch - dst_at;
                    let tiled_row = (base + self.row(m, y, inner)) as usize;
                    match chunk_size {
                        Some(8) if tiled_row.is_multiple_of(8) => {
                            copy_runs::<8, DETILE>(src, dst, body, tiled_row, linear_row)
                        }
                        Some(16) if tiled_row.is_multiple_of(16) => {
                            copy_runs::<16, DETILE>(src, dst, body, tiled_row, linear_row)
                        }
                        Some(32) if tiled_row.is_multiple_of(32) => {
                            copy_runs::<32, DETILE>(src, dst, body, tiled_row, linear_row)
                        }
                        Some(64) if tiled_row.is_multiple_of(64) => {
                            copy_runs::<64, DETILE>(src, dst, body, tiled_row, linear_row)
                        }
                        Some(128) if tiled_row.is_multiple_of(128) => {
                            copy_runs::<128, DETILE>(src, dst, body, tiled_row, linear_row)
                        }
                        _ => copy_runs::<0, DETILE>(src, dst, body, tiled_row, linear_row),
                    }
                    copy_runs::<0, DETILE>(src, dst, last, tiled_row, linear_row);
                }
            };

            // A large detile (a 4K mip 0 of 4 bytes a texel or a block of 16,
            // or a 3D mip of many slices) is split into up to 4 bands of rows
            // across all its slices (#3635): each band writes its own rows of
            // the linear copy. This thread runs the last band and helper
            // threads the others, as many as the process-wide budget has free
            // ([`Helpers`]). Upstream bands macro-tile rows; this walk goes
            // row by row, so its bands are of rows.
            let height = m.height as usize;
            let units = depth as usize * height;
            let total = units * bytes;
            // Bands split the linear rows in order: they must not overlap,
            // which a depth pitch shorter than a slice's rows would make them.
            let ordered = depth == 1 || depth_pitch >= (height - 1) * row_pitch + bytes;
            let wanted = if DETILE && ordered { bands.count(total, units) } else { 1 };
            let helpers = Helpers::take(busy, wanted.saturating_sub(1));
            let workers = 1 + helpers.0;
            if workers <= 1 {
                for z in 0..depth {
                    rows(dst, 0, z, 0, m.height);
                }
                return 1;
            }
            // The rows of units `u0..u1` (unit `u`: row `u % height` of depth
            // slice `u / height`) into `band`, which starts at linear offset
            // `band_start`.
            let band_rows = |band: &mut [u8], band_start: usize, u0: usize, u1: usize| {
                let mut u = u0;
                while u < u1 {
                    let (z, y0) = (u / height, u % height);
                    let y1 = (y0 + (u1 - u)).min(height);
                    rows(band, band_start, z as u32, y0 as u32, y1 as u32);
                    u += y1 - y0;
                }
            };
            let unit_at = |u: usize| (u / height) * depth_pitch + (u % height) * row_pitch;
            let per_band = units.div_ceil(workers);
            let band_rows = &band_rows;
            std::thread::scope(|scope| {
                let mut rest = &mut dst[..need];
                let mut at = 0usize;
                let mut u0 = 0usize;
                while u0 < units {
                    let u1 = (u0 + per_band).min(units);
                    let band_end = if u1 < units { unit_at(u1) } else { need };
                    let (band, tail) = std::mem::take(&mut rest).split_at_mut(band_end - at);
                    rest = tail;
                    let band_start = at;
                    at = band_end;
                    let mut run = move || band_rows(band, band_start, u0, u1);
                    if u1 < units {
                        scope.spawn(run);
                    } else {
                        // The last band: this thread's own.
                        run();
                    }
                    u0 = u1;
                }
            });
            drop(helpers);
            workers
        });
        Ok(workers)
    }
}

/// `WOOL_DETILE_BANDS`: whether a large detile is split into bands of rows
/// on helper threads (#3635). On by default (unset, `1`, `on`); `0` or
/// `off` copies every detile on the calling thread, as before. The two
/// write the same bytes. Read once.
pub fn detile_bands() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| parse_detile_bands(std::env::var("WOOL_DETILE_BANDS").ok().as_deref()))
}

/// Off for `0` and `off`; on otherwise (unset, `1`, `on`, a value not read).
fn parse_detile_bands(value: Option<&str>) -> bool {
    !value.is_some_and(|v| {
        let v = v.trim();
        v == "0" || v.eq_ignore_ascii_case("off")
    })
}

/// How large a detile has to be to split into bands, and the least each
/// band copies.
#[derive(Debug, Clone, Copy)]
struct Bands {
    /// 0: never.
    min_bytes: usize,
    band_bytes: usize,
}

impl Bands {
    /// Every detile on the calling thread.
    const NONE: Bands = Bands {
        min_bytes: 0,
        band_bytes: 0,
    };
    /// 16 MiB or more, at least 2 MiB a band (upstream's). At 8 MiB (4K
    /// BC1) a large-cache desktop CPU detiles in about 0.2 ms by upstream's
    /// walk, less than starting and joining the threads costs (+43%
    /// measured upstream on a 5950X).
    const LARGE: Bands = Bands {
        min_bytes: 16 << 20,
        band_bytes: 2 << 20,
    };

    /// How many bands a detile of `total` bytes in `units` rows takes: 1
    /// is one thread.
    fn count(self, total: usize, units: usize) -> usize {
        if self.min_bytes == 0 || total < self.min_bytes || units < 2 {
            return 1;
        }
        static CPUS: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
        let cpus = *CPUS.get_or_init(|| std::thread::available_parallelism().map_or(1, |n| n.get()));
        cpus.min(4).min(total / self.band_bytes.max(1)).min(units).max(1)
    }
}

/// Helper threads that all detiles in the process may run at once. The
/// texture thread, the drains, mip readbacks and XG copy-outs can each be
/// in a large detile at the same time: between them they start no more
/// than this many threads, beside their own.
const DETILE_HELPERS: usize = 3;

/// How many of [`DETILE_HELPERS`] are running now.
static DETILE_HELPERS_BUSY: AtomicUsize = AtomicUsize::new(0);

/// Helper threads one detile holds from a budget, given back on drop.
struct Helpers<'a>(usize, &'a AtomicUsize);

impl<'a> Helpers<'a> {
    /// Up to `want` helpers, as many as are free now (none if none are):
    /// a detile that finds the budget spent runs its bands inline.
    fn take(busy: &'a AtomicUsize, want: usize) -> Self {
        // (A detile run inline does not touch the shared counter.)
        if want == 0 {
            return Helpers(0, busy);
        }
        let mut now = busy.load(Ordering::Relaxed);
        loop {
            let n = want.min(DETILE_HELPERS.saturating_sub(now));
            if n == 0 {
                return Helpers(0, busy);
            }
            match busy.compare_exchange_weak(now, now + n, Ordering::AcqRel, Ordering::Relaxed) {
                Ok(_) => return Helpers(n, busy),
                Err(seen) => now = seen,
            }
        }
    }
}

impl Drop for Helpers<'_> {
    fn drop(&mut self) {
        if self.0 > 0 {
            self.1.fetch_sub(self.0, Ordering::AcqRel);
        }
    }
}

fn copy_run<const DETILE: bool>(
    src: &[u8],
    dst: &mut [u8],
    tiled: usize,
    linear: usize,
    len: usize,
) {
    let (from, to) = if DETILE {
        (tiled, linear)
    } else {
        (linear, tiled)
    };
    dst[to..][..len].copy_from_slice(&src[from..][..len]);
}

/// A row of equal runs is contiguous in linear memory. Treat it as a
/// slice of arrays so only the tiled chunk needs a bounds check per copy.
/// Use the byte ranges for irregular runs and the last run of each row.
fn copy_runs<const N: usize, const DETILE: bool>(
    src: &[u8],
    dst: &mut [u8],
    runs: &[(usize, usize, usize)],
    tiled_row: usize,
    linear_row: usize,
) {
    if N == 0 {
        for &(tiled, linear, len) in runs {
            copy_run::<DETILE>(src, dst, tiled_row + tiled, linear_row + linear, len);
        }
    } else if DETILE {
        let tiled = src.as_chunks::<N>().0;
        let linear = dst[linear_row..][..runs.len() * N].as_chunks_mut::<N>().0;
        for (out, &(offset, ..)) in linear.iter_mut().zip(runs) {
            *out = tiled[(tiled_row + offset) / N];
        }
    } else {
        let tiled = dst.as_chunks_mut::<N>().0;
        let linear = src[linear_row..][..runs.len() * N].as_chunks::<N>().0;
        for (input, &(offset, ..)) in linear.iter().zip(runs) {
            tiled[(tiled_row + offset) / N] = *input;
        }
    }
}

/// What a DXGI format stores per element: bytes, texels per element side
/// (4 for block compression), and whether its stencil is a second plane
/// (the GPU keeps depth and stencil apart).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Format {
    pub bytes: u32,
    pub block: u32,
    pub stencil: bool,
}

/// By DXGI format number. `None` for 96-bit, 1-bit, packed 4:2:2 and video
/// formats.
///
/// shortcut: those formats have no layout here; add them when a title uses
/// one.
pub fn format(dxgi: u32) -> Option<Format> {
    let (bytes, block, stencil) = match dxgi {
        1..=4 => (16, 1, false),
        9..=18 => (8, 1, false),
        19..=22 | 44..=47 => (4, 1, true),
        23..=43 | 67 | 87..=93 | 116 | 117 => (4, 1, false),
        48..=59 | 85 | 86 | 115 => (2, 1, false),
        118..=120 => (2, 1, true),
        60..=65 => (1, 1, false),
        70..=72 | 79..=81 => (8, 4, false),
        73..=78 | 82..=84 | 94..=99 => (16, 4, false),
        _ => return None,
    };
    Some(Format {
        bytes,
        block,
        stencil,
    })
}

/// A texture as the console allocates it: a D3D12-style description with
/// a swizzle mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextureDesc {
    pub dimension: Dimension,
    /// In texels.
    pub width: u32,
    pub height: u32,
    /// Depth of a 3D texture, else the array size.
    pub depth_or_array: u32,
    /// 0: the full chain.
    pub mips: u32,
    /// DXGI format number.
    pub format: u32,
    pub samples: u32,
    pub swizzle: Swizzle,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plane {
    /// From the start of the texture.
    pub offset: u64,
    pub stencil: bool,
    pub layout: Layout,
}

/// Every data plane of a texture (depth, then stencil), placed one after
/// the other.
///
/// shortcut: no compression metadata planes (HTILE, CMASK, FMASK, DCC);
/// the console adds them to render targets and depth buffers unless the
/// description denies them, so those are smaller here than on the console.
/// The host GPU renders them, so nothing reads that memory; add the planes
/// if a title sizes a pool from console sizes and runs out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Texture {
    pub planes: Vec<Plane>,
    pub size: u64,
    pub alignment: u64,
}

impl Texture {
    pub fn new(desc: &TextureDesc) -> Result<Texture, Error> {
        let f = format(desc.format).ok_or(Error::Invalid)?;
        let depth3d = if desc.dimension == Dimension::Tex3d {
            desc.depth_or_array
        } else {
            1
        };
        let mips = match desc.mips {
            0 => 32 - desc.width.max(desc.height).max(depth3d).max(1).leading_zeros(),
            n => n,
        };
        let plane = |bytes| Desc {
            dimension: desc.dimension,
            width: desc.width,
            height: desc.height,
            depth: desc.depth_or_array,
            mips,
            element_bytes: bytes,
            block: f.block,
            samples: desc.samples.max(1),
            swizzle: desc.swizzle,
        };
        let mut planes = vec![Plane {
            offset: 0,
            stencil: false,
            layout: Layout::new(&plane(f.bytes))?,
        }];
        if f.stencil {
            let layout = Layout::new(&plane(1))?;
            let offset = planes[0].layout.size.next_multiple_of(layout.alignment);
            planes.push(Plane {
                offset,
                stencil: true,
                layout,
            });
        }
        let last = &planes[planes.len() - 1];
        let size = last.offset + last.layout.size;
        let alignment = planes.iter().map(|p| p.layout.alignment).max().unwrap_or(1);
        Ok(Texture {
            planes,
            size,
            alignment,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A thick 3D RGBA8 `SW_64KB_S` volume; `mips` 0 is the full chain. In
    /// addrlib's layout (`WOOL_THICK_SLABS=new`), whatever the default.
    fn thick_rgba8(width: u32, height: u32, depth: u32, mips: u32) -> Layout {
        let tex = Texture::new(&TextureDesc {
            dimension: Dimension::Tex3d,
            width,
            height,
            depth_or_array: depth,
            mips,
            format: 28,
            samples: 1,
            swizzle: Swizzle(9),
        })
        .unwrap();
        let l = &tex.planes[0].layout;
        let l = Layout::tiled(l.desc, l.alignment.trailing_zeros(), false);
        assert!(l.thick);
        assert_eq!(l.block, [32, 32, 16]);
        l
    }

    #[test]
    fn thick_3d_slabs_repeat_the_whole_chain_like_addrlib() {
        // #3845 (clouds): 64x64x32 has two 16-slice slabs. addrlib
        // (Gfx10Lib::ComputeSurfaceAddrFromCoordMacroTiled) places slab `s`
        // at `s * sliceSize * blockSlices + macroBlockOffset`, where
        // sliceSize is one depth slice of the whole chain: 16 KiB (mip 0)
        // + 4 KiB (mip 1) + 64 KiB / 16 (tail) = 0x6000.
        let l = thick_rgba8(64, 64, 32, 0);
        assert_eq!(l.first_tail_mip, 2);
        assert_eq!(l.slices, 2);
        assert_eq!(l.slice_size, 0x60000);
        assert_eq!(l.size, 0xC0000);
        // macroBlockOffset: the tail block, then one slab of each mip.
        assert_eq!(l.mips[1].offset, 0x10000);
        assert_eq!(l.mips[0].offset, 0x20000);
        // Slab 1 of mip 0 lies one whole chain further, not right after
        // slab 0 of mip 0 (0x60000, as #1436 packed it).
        assert_eq!(l.offset(0, 0, 0, 0).unwrap(), 0x20000);
        assert_eq!(l.offset(0, 0, 0, 16).unwrap(), 0x80000);
        assert_eq!(l.offset(1, 0, 0, 0).unwrap(), 0x10000);
        let tail = l.mips[2].tail.unwrap();
        assert_eq!(l.offset(2, 0, 0, 0).unwrap(), u64::from(tail.offset));
    }

    #[test]
    fn thick_3d_partial_last_slab_takes_a_whole_slab() {
        // Depth 17 rounds up to two 16-slice slabs, like 32.
        let l = thick_rgba8(64, 64, 17, 0);
        assert_eq!(l.first_tail_mip, 2);
        assert_eq!(l.slices, 2);
        assert_eq!(l.slice_size, 0x60000);
        assert_eq!(l.size, 0xC0000);
        assert_eq!(l.mips[0].depth, 17);
        assert_eq!(l.offset(0, 0, 0, 16).unwrap(), 0x80000);
        assert_eq!(l.offset(0, 0, 0, 17), Err(Error::Invalid));
        // One mip: a slab is 16 slices of 64x64 elements.
        let l = thick_rgba8(64, 64, 17, 1);
        assert_eq!((l.slices, l.slice_size, l.size), (2, 0x40000, 0x80000));
        assert_eq!(l.offset(0, 0, 0, 16).unwrap(), 0x40000);
    }

    #[test]
    fn thick_3d_shallower_than_a_block_takes_one_slab() {
        // Depth 8 rounds up to one 16-slice slab.
        let l = thick_rgba8(64, 64, 8, 0);
        assert_eq!(l.first_tail_mip, 2);
        assert_eq!((l.slices, l.slice_size, l.size), (1, 0x60000, 0x60000));
        assert_eq!(l.mips[0].offset, 0x20000);
        let last = l.offset(0, 0, 0, 7).unwrap();
        assert!((0x20000..0x30000).contains(&last) && last != 0x20000);
        assert_eq!(l.offset(0, 0, 0, 8), Err(Error::Invalid));
        let l = thick_rgba8(64, 64, 8, 1);
        assert_eq!((l.slices, l.slice_size, l.size), (1, 0x40000, 0x40000));
    }

    #[test]
    fn thick_3d_deep_tail_repeats_in_every_slab() {
        // IsInMipTail looks at width and height only, so a 16x16x64 volume
        // is all tail, and each of its four slabs holds a tail block.
        let l = thick_rgba8(16, 16, 64, 0);
        assert_eq!(l.first_tail_mip, 0);
        assert_eq!(l.slices, 4);
        assert_eq!(l.slice_size, 0x10000);
        assert_eq!(l.size, 0x40000);
        let first = l.offset(0, 0, 0, 0).unwrap();
        assert!(first < 0x10000);
        for s in 1..4 {
            let slab = first + 0x10000 * u64::from(s);
            assert_eq!(l.offset(0, 0, 0, 16 * s).unwrap(), slab);
        }
    }

    /// #1436's layout (the default; `WOOL_THICK_SLABS=old` names it) is
    /// given back exactly: the values its own tests pinned, and the 64x64x32
    /// case of #3845 as #1436 had it. Only `=new` takes addrlib's.
    #[test]
    fn thick_slabs_old_brings_back_the_1436_layout() {
        assert!(parse_thick_slabs(None));
        assert!(parse_thick_slabs(Some("old")));
        assert!(parse_thick_slabs(Some("")));
        assert!(parse_thick_slabs(Some("addrlib")));
        assert!(!parse_thick_slabs(Some("new")));
        assert!(!parse_thick_slabs(Some(" NEW ")));
        let old = |l: &Layout| Layout::tiled(l.desc, l.alignment.trailing_zeros(), true);

        // #3845's case: slab 1 of mip 0 right after slab 0, size 0xA0000.
        let l = old(&thick_rgba8(64, 64, 32, 0));
        assert_eq!((l.slices, l.size), (1, 0xA0000));
        assert_eq!(l.offset(0, 0, 0, 0).unwrap(), 0x20000);
        assert_eq!(l.offset(0, 0, 0, 16).unwrap(), 0x60000);

        // #1436's chain: 4736 KiB, mip 0 at 640 KiB.
        let l = old(&thick_rgba8(128, 128, 64, 0));
        assert_eq!(l.first_tail_mip, 3);
        assert_eq!(l.mips[2].offset, 64 * 1024);
        assert_eq!(l.mips[1].offset, 128 * 1024);
        assert_eq!(l.mips[0].offset, 640 * 1024);
        assert_eq!(l.size, 4736 * 1024);

        // #1436's tail rule: a 16x16x64 volume's tail starts at mip 2.
        let l = old(&thick_rgba8(16, 16, 64, 0));
        assert_eq!(l.first_tail_mip, 2);
        assert!(l.mips[0].tail.is_none());
        assert!(l.mips[1].tail.is_none());
        assert!(l.mips[2].tail.is_some());

        // One mip: the same addresses either way.
        let new = thick_rgba8(64, 64, 17, 1);
        let l = old(&new);
        assert_eq!(l.size, new.size);
        for z in 0..17 {
            assert_eq!(l.offset(0, 5, 3, z), new.offset(0, 5, 3, z));
        }

        // Thin layouts never take it.
        let tex = Texture::new(&TextureDesc {
            dimension: Dimension::Tex2d,
            width: 256,
            height: 256,
            depth_or_array: 6,
            mips: 0,
            format: 28,
            samples: 1,
            swizzle: Swizzle(9),
        })
        .unwrap();
        let thin = &tex.planes[0].layout;
        assert_eq!(&old(thin), thin);
    }

    #[test]
    fn thick_3d_mip_chain_shrinks_and_round_trips() {
        // 64KB SW_64KB_S (9), RGBA8 (4 BPE), 128x128x64 full mip chain,
        // in addrlib's layout.
        let l = &thick_rgba8(128, 128, 64, 0);
        assert!(l.thick);
        assert_eq!(l.block, [32, 32, 16]);
        assert_eq!(l.first_tail_mip, 3);
        // Each 16-slice slab holds the whole chain: the tail block (64 KiB),
        // then one slab of mip 2 (32x32: 64 KiB), mip 1 (64x64: 256 KiB)
        // and mip 0 (128x128: 1 MiB). Four slabs.
        assert_eq!(l.mips[2].offset, 64 * 1024);
        assert_eq!(l.mips[1].offset, 128 * 1024);
        assert_eq!(l.mips[0].offset, 384 * 1024);
        assert_eq!(l.slice_size, 1408 * 1024);
        assert_eq!(l.size, 4 * 1408 * 1024);

        // Verify distinct offsets and valid tail base offset matching Layout::offset.
        let mut ranges: Vec<(u64, u64)> = Vec::new();
        let mut tiled = vec![0u8; l.size as usize];
        for mip in 0..l.mips.len() as u32 {
            let m = &l.mips[mip as usize];
            if let Some(t) = m.tail {
                assert_eq!(u64::from(t.offset), l.offset(mip, 0, 0, 0).unwrap());
            } else {
                let slab = u64::from(m.pitch) * u64::from(m.rows) * 16 * 4;
                for s in 0..u64::from(m.depth_pitch / 16) {
                    let start = s * l.slice_size + m.offset;
                    ranges.push((start, start + slab));
                }
            }
            let row_pitch = m.width as usize * 4;
            let depth_pitch = m.height as usize * row_pitch;
            let linear_len = m.depth as usize * depth_pitch;
            let src: Vec<u8> = (0..linear_len)
                .map(|i| ((i as u32 + mip * 17) & 0xff) as u8)
                .collect();
            l.tile(&mut tiled, mip, 0, &src, row_pitch, depth_pitch)
                .unwrap();
            let mut roundtrip = vec![0u8; linear_len];
            l.detile(&tiled, mip, 0, &mut roundtrip, row_pitch, depth_pitch)
                .unwrap();
            assert_eq!(roundtrip, src, "mip {mip} 3D round-trip mismatch");
        }
        ranges.sort_by_key(|r| r.0);
        for w in ranges.windows(2) {
            assert!(w[0].1 <= w[1].0, "overlapping mips: {:?} vs {:?}", w[0], w[1]);
        }
        assert!(ranges.iter().all(|&(start, _)| start >= l.alignment));
    }

    #[test]
    fn block_log2_matches_block_and_tile_detile_round_trips() {
        for (dim, swizzle, bpe, width, height, depth) in [
            (Dimension::Tex2d, Swizzle::LINEAR, 4, 37, 19, 1),
            (Dimension::Tex2d, Swizzle::SW_64KB_S, 4, 128, 64, 1),
            (Dimension::Tex2d, Swizzle::SW_64KB_D, 16, 64, 32, 1),
            (Dimension::Tex3d, Swizzle::SW_64KB_S, 4, 32, 16, 12),
        ] {
            let layout = Layout::new(&Desc {
                dimension: dim,
                width,
                height,
                depth,
                mips: 2,
                element_bytes: bpe,
                block: 1,
                samples: 1,
                swizzle,
            })
            .unwrap();
            for i in 0..3 {
                assert_eq!(1u32 << layout.block_log2[i], layout.block[i]);
            }
            let row_pitch = width as usize * bpe as usize;
            let depth_pitch = row_pitch * height as usize;
            let linear: Vec<u8> = (0..(depth_pitch * depth as usize))
                .map(|i| ((i * 31 + 7) & 0xff) as u8)
                .collect();
            let mut tiled = vec![0u8; layout.size as usize];
            layout.tile(&mut tiled, 0, 0, &linear, row_pitch, depth_pitch).unwrap();
            let mut round = vec![0u8; linear.len()];
            layout.detile(&tiled, 0, 0, &mut round, row_pitch, depth_pitch).unwrap();
            assert_eq!(round, linear);
        }
    }

    fn verify_roundtrip(desc: Desc, mip: u32, slice: u32, extra_pitch: usize) {
        verify_roundtrip_after(desc, mip, slice, extra_pitch, &|| {});
    }

    /// [`verify_roundtrip`], calling `ready` just before the first detile.
    fn verify_roundtrip_after(desc: Desc, mip: u32, slice: u32, extra_pitch: usize, ready: &dyn Fn()) {
        let layout = Layout::new(&desc).expect("valid layout");
        let m = &layout.mips[mip as usize];
        let n = desc.element_bytes as usize;
        let row_bytes = m.width as usize * n;
        let row_pitch = row_bytes + extra_pitch;
        let depth_pitch = row_pitch * m.height as usize;

        let mut tiled = vec![0u8; layout.size as usize];
        for (i, b) in tiled.iter_mut().enumerate() {
            *b = ((i.wrapping_mul(131) ^ (i >> 7)) & 0xFF) as u8;
        }
        let mut linear = vec![0xAAu8; depth_pitch * m.depth as usize];
        ready();
        layout
            .detile(&tiled, mip, slice, &mut linear, row_pitch, depth_pitch)
            .expect("detile");

        // Spot-check exact element placement against scalar `Layout::offset`.
        let step_x = (m.width / 17).max(1);
        let step_y = (m.height / 17).max(1);
        for z in 0..m.depth {
            let z_coord = if desc.dimension == Dimension::Tex3d { z } else { slice };
            for y in (0..m.height).step_by(step_y as usize) {
                for x in (0..m.width).step_by(step_x as usize) {
                    let off = layout.offset(mip, x, y, z_coord).unwrap() as usize;
                    let lin = z as usize * depth_pitch + y as usize * row_pitch + x as usize * n;
                    assert_eq!(&linear[lin..lin + n], &tiled[off..off + n]);
                }
            }
        }

        // Round-trip back via `tile` and verify re-detiling matches byte-for-byte.
        let mut retiled = vec![0u8; layout.size as usize];
        layout
            .tile(&mut retiled, mip, slice, &linear, row_pitch, depth_pitch)
            .expect("tile");
        let mut redetiled = vec![0x55u8; depth_pitch * m.depth as usize];
        layout
            .detile(&retiled, mip, slice, &mut redetiled, row_pitch, depth_pitch)
            .expect("re-detile");
        for z in 0..m.depth as usize {
            for y in 0..m.height as usize {
                let off = z * depth_pitch + y * row_pitch;
                assert_eq!(&redetiled[off..off + row_bytes], &linear[off..off + row_bytes]);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn plain(dimension: Dimension, width: u32, height: u32, depth: u32, mips: u32, element_bytes: u32, block: u32, swizzle: Swizzle) -> Desc {
        Desc {
            dimension,
            width,
            height,
            depth,
            mips,
            element_bytes,
            block,
            samples: 1,
            swizzle,
        }
    }

    #[test]
    fn detile_and_tile_match_offset_for_small_odd_and_large_parallel_mips() {
        // Small BC7 with non-power-of-two width (exercises body + partial trailing run).
        verify_roundtrip(plain(Dimension::Tex2d, 300, 204, 1, 4, 16, 4, Swizzle::SW_64KB_S), 0, 0, 64);
        // 2048x1024 BC7 mip-0 (512x256 blocks * 16 B = 2 MiB: one thread).
        verify_roundtrip(plain(Dimension::Tex2d, 2048, 1024, 1, 1, 16, 4, Swizzle::SW_64KB_D), 0, 0, 256);
        // 4-byte RGBA8 512x512 (1 MiB: one thread, another chunk size).
        verify_roundtrip(plain(Dimension::Tex2d, 512, 512, 1, 1, 4, 1, Swizzle::SW_64KB_S), 0, 0, 0);
    }

    /// A 2D mip 0 of 16 MiB: detiled in bands of rows on several threads,
    /// with and without padding between rows.
    #[test]
    fn detile_of_a_large_mip_bands_its_rows() {
        for extra_pitch in [0, 64] {
            verify_roundtrip(plain(Dimension::Tex2d, 2048, 2048, 1, 1, 4, 1, Swizzle::SW_64KB_S), 0, 0, extra_pitch);
        }
    }

    /// A 3D mip whose slices are each under the threshold but together over
    /// it: one set of bands across all its slices, with and without padding
    /// between rows.
    #[test]
    fn detile_of_a_3d_mip_bands_rows_across_its_slices() {
        for extra_pitch in [0, 64] {
            verify_roundtrip(plain(Dimension::Tex3d, 256, 256, 64, 1, 4, 1, Swizzle::SW_64KB_S), 0, 0, extra_pitch);
        }
    }

    /// The helper budget hands out at most `DETILE_HELPERS` at once, what
    /// is left when less is free, none when it is spent, and takes them
    /// back on drop.
    #[test]
    fn detile_helpers_are_bounded_across_callers() {
        let busy = AtomicUsize::new(0);
        let a = Helpers::take(&busy, 3);
        assert_eq!(a.0, 3);
        let b = Helpers::take(&busy, 3);
        assert_eq!(b.0, 0, "a spent budget gives none: the detile runs inline");
        drop(a);
        let c = Helpers::take(&busy, 2);
        let d = Helpers::take(&busy, 3);
        assert_eq!((c.0, d.0), (2, 1), "only what is free");
        drop((b, c, d));
        assert_eq!(busy.load(Ordering::SeqCst), 0);

        // Many callers at once never hold more than the budget.
        let peak = AtomicUsize::new(0);
        std::thread::scope(|s| {
            for _ in 0..8 {
                s.spawn(|| {
                    for _ in 0..2000 {
                        let h = Helpers::take(&busy, 3);
                        peak.fetch_max(busy.load(Ordering::SeqCst), Ordering::SeqCst);
                        drop(h);
                    }
                });
            }
        });
        assert!(peak.load(Ordering::SeqCst) <= DETILE_HELPERS);
        assert_eq!(busy.load(Ordering::SeqCst), 0);
    }

    /// Large detiles on several threads at once (as the texture thread, the
    /// drains, mip readbacks and XG copy-outs can be) share the helpers and
    /// each still writes exactly its own bytes, also when some find none
    /// free and run inline. A barrier just before the first detile starts
    /// the four together.
    #[test]
    fn large_detiles_at_once_share_the_helpers() {
        let start = std::sync::Barrier::new(4);
        std::thread::scope(|s| {
            for extra_pitch in [0, 64, 0, 64] {
                let start = &start;
                s.spawn(move || {
                    verify_roundtrip_after(
                        plain(Dimension::Tex2d, 2048, 2048, 1, 1, 4, 1, Swizzle::SW_64KB_S),
                        0,
                        0,
                        extra_pitch,
                        &|| {
                            start.wait();
                        },
                    );
                });
            }
        });
    }

    /// Bands for every detile with two rows or more, one row a band at the
    /// least: what the comparisons below take so that small layouts band.
    const EVERY: Bands = Bands {
        min_bytes: 1,
        band_bytes: 1,
    };

    /// Detiles mip `mip` of `slice` of `layout` from a patterned tiled copy
    /// twice, on this thread and in `bands` (with a budget of its own, so
    /// other tests cannot spend it), into buffers that start the same, and
    /// asserts every byte of the two equal, the padding between rows and
    /// slices included. Returns the threads the banded one ran on.
    fn banded_matches_inline(layout: &Layout, mip: u32, slice: u32, row_pitch: usize, depth_pitch: usize, bands: Bands, seed: u64) -> usize {
        let mut tiled = vec![0u8; layout.size as usize];
        let mut x = seed | 1;
        for b in &mut tiled {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            *b = x as u8;
        }
        banded_matches_inline_from(layout, &tiled, mip, slice, row_pitch, depth_pitch, bands)
    }

    /// [`banded_matches_inline`] from the tiled copy `tiled`.
    fn banded_matches_inline_from(layout: &Layout, tiled: &[u8], mip: u32, slice: u32, row_pitch: usize, depth_pitch: usize, bands: Bands) -> usize {
        let m = &layout.mips[mip as usize];
        let len = (m.depth as usize - 1) * depth_pitch + (m.height as usize - 1) * row_pitch + m.width as usize * layout.desc.element_bytes as usize;
        // Spare bytes past the end too: neither may write there.
        let mut inline = vec![0xA5u8; len + 64];
        let mut banded = inline.clone();
        let quiet = AtomicUsize::new(0);
        let a = layout.walk::<true>(tiled, &mut inline, mip, slice, row_pitch, depth_pitch, Bands::NONE, &quiet);
        let busy = AtomicUsize::new(0);
        let b = layout.walk::<true>(tiled, &mut banded, mip, slice, row_pitch, depth_pitch, bands, &busy);
        assert_eq!(busy.load(Ordering::SeqCst), 0, "helpers given back");
        assert_eq!(quiet.load(Ordering::SeqCst), 0);
        match (a, b) {
            (Ok(1), Ok(workers)) => {
                assert!(inline == banded, "banded detile differs: {:?} mip {mip} slice {slice} pitches {row_pitch}/{depth_pitch}, {workers} bands", layout.desc);
                workers
            }
            (a, b) => {
                assert_eq!(a.map(|_| ()), b.map(|_| ()), "{:?} mip {mip}", layout.desc);
                0
            }
        }
    }

    /// Every swizzle mode, element size, mip (tails included), array slice
    /// and 3D layout (thin and thick, both slab orders), with tight and
    /// padded rows and slices: a detile in bands writes exactly the bytes
    /// the one on a single thread does.
    #[test]
    fn detile_in_bands_writes_the_same_bytes_as_one_thread() {
        let swizzles = [1, 2, 5, 6, 9, 10, 17, 18, 21, 22, 23, 24, 25, 26, 27].map(Swizzle);
        let mut banded = 0;
        let mut made = 0;
        let mut seed = 1;
        for swizzle in swizzles {
            for (bytes, block) in [(1, 1), (2, 1), (4, 1), (8, 1), (16, 1), (8, 4), (16, 4)] {
                for (dimension, width, height, depth) in [
                    (Dimension::Tex2d, 300, 204, 1),
                    (Dimension::Tex2d, 256, 64, 3),
                    (Dimension::Tex2d, 67, 129, 1),
                    (Dimension::Tex3d, 96, 40, 20),
                    (Dimension::Tex3d, 64, 64, 33),
                ] {
                    let deep = if dimension == Dimension::Tex3d { depth } else { 1 };
                    let mips = 32 - u32::max(width, height).max(deep).leading_zeros();
                    let desc = plain(dimension, width, height, depth, mips, bytes, block, swizzle);
                    let Ok(layout) = Layout::new(&desc) else { continue };
                    made += 1;
                    let mut layouts = vec![layout];
                    if dimension == Dimension::Tex3d && layouts[0].thick {
                        let l = &layouts[0];
                        let other = Layout::tiled(l.desc, l.alignment.trailing_zeros(), !thick_slabs_old());
                        layouts.push(other);
                    }
                    for layout in &layouts {
                        let slices = if dimension == Dimension::Tex3d { 1 } else { layout.slices };
                        for mip in 0..layout.mips.len() as u32 {
                            let m = &layout.mips[mip as usize];
                            let row = m.width as usize * bytes as usize;
                            for slice in 0..slices {
                                for (pad_row, pad_slice) in [(0, 0), (48, 0), (16, 96)] {
                                    let row_pitch = row + pad_row;
                                    let depth_pitch = row_pitch * m.height as usize + pad_slice;
                                    seed += 1;
                                    let w = banded_matches_inline(layout, mip, slice, row_pitch, depth_pitch, EVERY, seed);
                                    if w > 1 {
                                        banded += 1;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        // The comparisons ran in bands (not all inline), across the modes.
        assert!(made > 200, "only {made} layouts made");
        assert!(banded > 1000, "only {banded} detiles banded");
        eprintln!("{made} layouts, {banded} detiles compared in bands");
    }

    /// A depth pitch shorter than a slice's rows would make bands overlap:
    /// such a detile stays on one thread.
    #[test]
    fn detile_with_overlapping_slices_stays_on_one_thread() {
        let layout = Layout::new(&plain(Dimension::Tex3d, 64, 64, 8, 1, 4, 1, Swizzle::SW_64KB_S)).unwrap();
        let row_pitch = 64 * 4;
        let workers = banded_matches_inline(&layout, 0, 0, row_pitch, row_pitch * 32, EVERY, 7);
        assert_eq!(workers, 1);
    }

    /// The bands as the game takes them: 16 MiB or more, up to 4 threads,
    /// 2 MiB a band at the least; 8 MiB (4K BC1) and tiling on one thread.
    #[test]
    fn large_bands_start_at_16_mib() {
        let cpus = std::thread::available_parallelism().map_or(1, |n| n.get());
        let large = Layout::new(&plain(Dimension::Tex2d, 4096, 4096, 1, 1, 16, 4, Swizzle::SW_64KB_S)).unwrap();
        let w = banded_matches_inline(&large, 0, 0, 1024 * 16, 1024 * 16 * 1024, Bands::LARGE, 3);
        assert_eq!(w, cpus.min(4));
        let bc1 = Layout::new(&plain(Dimension::Tex2d, 4096, 4096, 1, 1, 8, 4, Swizzle::SW_64KB_S)).unwrap();
        let w = banded_matches_inline(&bc1, 0, 0, 1024 * 8, 1024 * 8 * 1024, Bands::LARGE, 4);
        assert_eq!(w, 1);
        assert_eq!(Bands::LARGE.count(16 << 20, 1024), cpus.min(4));
        assert_eq!(Bands::LARGE.count(16 << 20, 1), 1);
        assert_eq!(Bands::NONE.count(1 << 30, 1 << 20), 1);
        // Tiling never bands.
        let mut tiled = vec![0u8; large.size as usize];
        let linear = vec![7u8; 1024 * 16 * 1024];
        let busy = AtomicUsize::new(0);
        let w = large.walk::<false>(&linear, &mut tiled, 0, 0, 1024 * 16, 1024 * 16 * 1024, Bands::LARGE, &busy);
        assert_eq!(w, Ok(1));
    }

    #[test]
    fn detile_bands_switch_reads_off_and_on() {
        assert!(parse_detile_bands(None));
        for on in ["1", "on", "ON", " 1 ", "yes"] {
            assert!(parse_detile_bands(Some(on)), "{on}");
        }
        for off in ["0", "off", "Off", " 0 "] {
            assert!(!parse_detile_bands(Some(off)), "{off}");
        }
    }

    /// Times detiles of large mips on one thread and in bands. Run with
    /// `cargo test -p wool-formats --release -- --ignored --nocapture detile_bands_timing`.
    #[test]
    #[ignore]
    fn detile_bands_timing() {
        for (name, width, bytes, block) in [
            ("2K BC7 (4 MiB)", 2048, 16, 4),
            ("4K BC1 (8 MiB)", 4096, 8, 4),
            ("4K BC7 (16 MiB)", 4096, 16, 4),
            ("4K RGBA8 (64 MiB)", 4096, 4, 1),
        ] {
            for swizzle in [Swizzle::SW_64KB_S, Swizzle::SW_64KB_D, Swizzle::SW_4KB_S] {
                let layout = Layout::new(&plain(Dimension::Tex2d, width, width, 1, 1, bytes, block, swizzle)).unwrap();
                let m = &layout.mips[0];
                let row_pitch = (m.width * bytes) as usize;
                let depth_pitch = row_pitch * m.height as usize;
                let tiled = vec![3u8; layout.size as usize];
                let mut linear = vec![0u8; depth_pitch];
                let mut best = [f64::MAX; 2];
                for _ in 0..12 {
                    for (i, bands) in [Bands::NONE, EVERY].into_iter().enumerate() {
                        let busy = AtomicUsize::new(0);
                        let t = std::time::Instant::now();
                        layout.walk::<true>(&tiled, &mut linear, 0, 0, row_pitch, depth_pitch, bands, &busy).unwrap();
                        best[i] = best[i].min(t.elapsed().as_secs_f64() * 1e3);
                    }
                }
                println!("{name} {swizzle:?}: one thread {:.2} ms, bands {:.2} ms", best[0], best[1]);
            }
        }
    }
}
