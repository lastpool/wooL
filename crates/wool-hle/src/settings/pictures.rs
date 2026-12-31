//! The pictures on the cards of the add-ons' page (`super::addons`). The
//! player's own for a card (`super::picture_files`) goes first, then one of a
//! sealed pack (`super::picture_pack`), then wooL's own drawing of what the card
//! is (`super::drawings`), so that every card has one.
//!
//! Where it is asked for (`WOOL_STORE_PICTURES=game`), the title's own small
//! ones of its vehicles and weapons go before the drawings: read from the
//! player's copy of the title while the page is open, and only read. None is in
//! the layer, its tests or its releases: a card names its picture by the number
//! the title's store has it under.
//!
//! The store (`RDS5`): a header, a table of chunks and, at its end, an index
//! (`ETPF`) of textures by the 64-bit hash of their names. Chunks are places
//! in one virtual space, each packed on its own; the textures read here lie in
//! one chunk each, their largest mip and nothing else, whatever number of mips
//! the index says.

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::{Arc, OnceLock};
use std::time::Instant;

use wool_formats::bcn::{self, Format};
use wool_formats::texture::{Desc, Dimension, Layout, Swizzle};

use super::addons::Kind;
use super::drawings;
use super::picture_files;
use super::picture_pack::{self, Pack};

/// The title's store of its menus' textures, below the package's root.
const STORE: &str = "data/ttdb/ui/ttdb_ui.ttpf";

/// A picture's pixels, row by row.
pub(super) struct Picture {
    pub(super) width: usize,
    pub(super) height: usize,
    pub(super) pixels: Vec<[u8; 3]>,
}

/// A card's picture: as large as it is kept, and made smaller for the card if
/// that is much, as one of a file or a pack always is. A drawing is laid out
/// anew for the card.
pub(super) struct Art {
    pub(super) large: Picture,
    pub(super) small: Option<Picture>,
    /// It is of a file, the player's own or a pack's.
    pub(super) from_file: bool,
}

impl Art {
    /// wooL's own of a `kind`, the `number`-th of its cards.
    fn drawn((kind, number): (Kind, usize)) -> Art {
        let draw = |(width, height), large| Picture {
            width,
            height,
            pixels: drawings::draw(kind, number, (width, height), large),
        };
        Art {
            large: draw(picture_files::LARGE, true),
            small: Some(draw(picture_files::SMALL, false)),
            from_file: false,
        }
    }

    pub(super) fn small(&self) -> &Picture {
        self.small.as_ref().unwrap_or(&self.large)
    }

    fn bytes(&self) -> usize {
        [Some(&self.large), self.small.as_ref()]
            .into_iter()
            .flatten()
            .map(|p| p.pixels.len() * 3)
            .sum()
    }
}

/// The pictures read, by their cards' file names.
pub(super) type Pictures = HashMap<&'static str, Arc<Art>>;

/// A card to have a picture: the name of the player's own file for it, and the
/// number of the title's, if that has one.
#[derive(Clone, Copy)]
pub(super) struct Wanted {
    pub(super) file: &'static str,
    pub(super) id: Option<u64>,
    /// What of that file is shown.
    pub(super) part: Part,
    /// What is drawn if there is none: its kind, and which of that kind it is.
    pub(super) drawing: (Kind, usize),
}

/// A part of a picture as wide for its height as a card, 16 to 9: its left
/// side, its top and its width as shares of the picture's own. What there is
/// of it, if it would go past a side.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Part {
    pub(super) left: f32,
    pub(super) top: f32,
    pub(super) width: f32,
}

impl Part {
    pub(super) const WHOLE: Part = Part {
        left: 0.0,
        top: 0.0,
        width: 1.0,
    };
}

/// `WOOL_STORE_PICTURES`: on unless `0`, `off`, `false` or `no`, and with
/// `game` (true) the title's own go before the drawings.
pub(super) fn on() -> Option<bool> {
    asked(std::env::var("WOOL_STORE_PICTURES").ok().as_deref())
}

fn asked(value: Option<&str>) -> Option<bool> {
    match value.unwrap_or("").trim().to_ascii_lowercase().as_str() {
        "0" | "off" | "false" | "no" => None,
        value => Some(value == "game"),
    }
}

/// Where a picture is from.
#[derive(Clone, Copy, PartialEq)]
enum Source {
    Folder,
    Pack,
    Drawn,
}

/// Reads the pictures of the cards `wanted`: the player's own from the folder
/// `own`, then those of the sealed pack, which `pack` opens if one is looked
/// for in it, then, if `games`, the title's, and draws the others. `soon` is
/// given the title's while the rest is still at work. One line in the log says
/// how many there are and where from, and one more for each file left out.
pub(super) fn load(
    wanted: &[Wanted],
    own: Option<&Path>,
    pack: impl Fn() -> Option<Pack> + Sync,
    games: bool,
    soon: impl FnOnce(&Pictures),
) -> Pictures {
    let start = Instant::now();
    let opened = OnceLock::new();
    let sealed = |card: &Wanted| opened.get_or_init(&pack).as_ref()?.find(card.file);
    let file = |card: &Wanted| own.and_then(|folder| picture_files::find(folder, card.file));
    let mut pictures = Pictures::new();
    if games {
        let without = |card: &&Wanted| file(card).is_none() && sealed(card).is_none();
        pictures = titles(&wanted.iter().filter(without).copied().collect::<Vec<_>>());
        soon(&pictures);
    }
    let the_games = pictures.len();
    let left: Vec<&Wanted> = wanted
        .iter()
        .filter(|card| !pictures.contains_key(card.file))
        .collect();
    let read = |card: &Wanted| {
        if let Some(path) = file(card) {
            match picture_files::read(&path, card.part) {
                Ok(art) => return (art, Source::Folder),
                Err(why) => {
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    tracing::warn!("add-ons page: your picture {name} is left out ({why})");
                }
            }
        }
        if let Some(bytes) = sealed(card) {
            match picture_files::decode(bytes, card.part) {
                Ok(art) => return (art, Source::Pack),
                Err(why) => tracing::warn!(
                    "add-ons page: {} of {} is left out ({why})",
                    card.file,
                    picture_pack::FILE
                ),
            }
        }
        (Art::drawn(card.drawing), Source::Drawn)
    };
    // A few at a time, each thread taking every so many of them.
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    let hands = (cores / 2).clamp(1, 8).min(left.len());
    let done: Vec<_> = std::thread::scope(|scope| {
        let (left, read) = (&left, &read);
        let work = |n| {
            move || {
                let mine = left.iter().skip(n).step_by(hands);
                mine.map(|card| (card.file, read(card))).collect::<Vec<_>>()
            }
        };
        let threads: Vec<_> = (0..hands).map(|n| scope.spawn(work(n))).collect();
        threads
            .into_iter()
            .flat_map(|t| t.join().unwrap_or_default())
            .collect()
    });
    let from = |source| done.iter().filter(|(_, (_, s))| *s == source).count();
    let [own, packed, drawn] = [Source::Folder, Source::Pack, Source::Drawn].map(from);
    pictures.extend(
        done.into_iter()
            .map(|(file, (art, _))| (file, Arc::new(art))),
    );
    // Two cards may share one.
    let mut kept: Vec<&Arc<Art>> = pictures.values().collect();
    kept.sort_unstable_by_key(|art| Arc::as_ptr(art));
    kept.dedup_by(|a, b| Arc::ptr_eq(a, b));
    let bytes: usize = kept.iter().map(|art| art.bytes()).sum();
    tracing::info!(
        "add-ons page: pictures for {} of {} cards in {} ms ({own} from your folder, {packed} from {}, {the_games} the game's, {drawn} drawn), {} KiB",
        pictures.len(),
        wanted.len(),
        start.elapsed().as_millis(),
        picture_pack::FILE,
        bytes >> 10
    );
    pictures
}

/// The title's own pictures of `cards`, each read once.
fn titles(cards: &[Wanted]) -> Pictures {
    if cards.iter().all(|c| c.id.is_none()) {
        return Pictures::new();
    }
    let opened = crate::modules::files::package()
        .ok_or_else(|| "no package folder".to_owned())
        .and_then(|root| File::open(root.join(STORE)).map_err(|e| e.to_string()))
        .and_then(Store::open);
    let mut store = match opened {
        Ok(store) => store,
        Err(why) => {
            tracing::warn!(
                "add-ons page: none of the game's pictures can be read, theirs are drawn ({why})"
            );
            return Pictures::new();
        }
    };
    let mut read: HashMap<u64, Option<Arc<Art>>> = HashMap::new();
    let mut pictures = Pictures::new();
    for card in cards {
        let Some(id) = card.id else { continue };
        let art = read.entry(id).or_insert_with(|| match store.picture(id) {
            Ok(large) => Some(Arc::new(Art {
                large,
                small: None,
                from_file: false,
            })),
            Err(why) => {
                tracing::warn!(
                    "add-ons page: the game's picture {id:016x} cannot be read, it is drawn ({why})"
                );
                None
            }
        });
        if let Some(art) = art {
            pictures.insert(card.file, art.clone());
        }
    }
    pictures
}

/// The most entries a table may have, the longest side of a picture and the
/// most bytes of a chunk: far above what there is, so that a damaged store
/// asks for no more memory than that.
const MOST_ENTRIES: u64 = 1 << 20;
const LONGEST_SIDE: u32 = 2048;
const LARGEST_CHUNK: u64 = 8 << 20;

/// Where a chunk is in the file and in the virtual space.
struct Chunk {
    offset: u64,
    /// Without the zeros after it.
    packed: u64,
    at: u64,
    size: u64,
    codec: u32,
}

struct Texture {
    id: u64,
    width: u32,
    height: u32,
    format: u32,
    tiling: u32,
    at: u64,
}

struct Store<F> {
    file: F,
    chunks: Vec<Chunk>,
    textures: Vec<Texture>,
}

fn word(bytes: &[u8], at: usize) -> u32 {
    bytes
        .get(at..at + 4)
        .map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

impl<F: Read + Seek> Store<F> {
    fn open(mut file: F) -> Result<Store<F>, String> {
        let length = file.seek(SeekFrom::End(0)).map_err(|e| e.to_string())?;
        let mut read = |at: u64, size: u64| read_at(&mut file, length, at, size);
        let header = read(0, 24)?;
        if !header.starts_with(b"RDS5") {
            return Err("not a texture store".into());
        }
        let count = u64::from(word(&header, 4));
        let index = u64::from(word(&header, 16)) << 8;
        if count > MOST_ENTRIES {
            return Err(format!("{count} chunks"));
        }
        let table = read(24, count * 8)?;
        let head = read(index, 16)?;
        let entries = u64::from(word(&head, 8));
        if !head.starts_with(b"ETPF") || entries > MOST_ENTRIES {
            return Err("no texture index".into());
        }
        let index = read(index + 16, entries * 24)?;

        // A chunk runs to the next one's start, in the file and in the
        // virtual space: the last entry only ends the one before it.
        let starts: Vec<(u64, u64, u32, u64)> = table
            .chunks_exact(8)
            .map(|e| {
                let (a, b) = (word(e, 0), word(e, 4));
                let at = (u64::from(a >> 30) | u64::from(b & 0xF_FFFF) << 2) << 12;
                (
                    u64::from(a & 0x3FF_FFFF) << 8,
                    at,
                    a >> 24 & 0x3C,
                    u64::from(b >> 20),
                )
            })
            .collect();
        let chunks = starts
            .windows(2)
            .map(|w| {
                let ((offset, at, codec, zeros), (end, next, ..)) = (w[0], w[1]);
                let packed = end.saturating_sub(offset).saturating_sub(zeros);
                Chunk {
                    offset,
                    packed,
                    at,
                    size: next.saturating_sub(at),
                    codec,
                }
            })
            .collect();
        // Sixteen bytes that describe each texture, then eight of its hash.
        let (about, hashes) = index.split_at(entries as usize * 16);
        let textures = about
            .chunks_exact(16)
            .zip(hashes.chunks_exact(8))
            .map(|(d, h)| {
                let (size, format, at) = (word(d, 0), word(d, 4), word(d, 8));
                Texture {
                    id: u64::from(word(h, 0)) | u64::from(word(h, 4)) << 32,
                    width: (size & 0x3FFF) + 1,
                    height: (size >> 14 & 0x3FFF) + 1,
                    format: (format & 0x3FF) >> 3,
                    tiling: format >> 24 & 0xF,
                    at: u64::from(at & 0x1F_FFFF) << 12,
                }
            })
            .collect();
        Ok(Store {
            file,
            chunks,
            textures,
        })
    }

    fn picture(&mut self, id: u64) -> Result<Picture, String> {
        let t = self
            .textures
            .iter()
            .find(|t| t.id == id)
            .ok_or("not in the store")?;
        if t.width.max(t.height) > LONGEST_SIDE {
            return Err(format!("{} x {}", t.width, t.height));
        }
        let format = Format::of_dxgi(t.format).ok_or_else(|| format!("format {}", t.format))?;
        let (width, height) = (t.width as usize, t.height as usize);
        let size = format.size(width, height);
        let chunk = self
            .chunks
            .iter()
            .find(|c| c.at == t.at && c.size >= size as u64)
            .ok_or("not in one chunk of its own")?;
        if chunk.size > LARGEST_CHUNK || chunk.packed > LARGEST_CHUNK {
            return Err(format!("a chunk of {} bytes", chunk.size.max(chunk.packed)));
        }
        let length = self
            .file
            .seek(SeekFrom::End(0))
            .map_err(|e| e.to_string())?;
        let packed = read_at(&mut self.file, length, chunk.offset, chunk.packed)?;
        let blocks = detile(
            t,
            format,
            &unpack(chunk.codec, packed, chunk.size as usize)?,
        )?;
        let pixels = bcn::rgba(format, &blocks, width, height).ok_or("too few blocks")?;
        Ok(Picture {
            width,
            height,
            pixels: pixels.into_iter().map(|[r, g, b, _]| [r, g, b]).collect(),
        })
    }
}

/// `size` bytes at `at` of a file `length` long: refused before any memory is
/// asked for if they are not all there.
fn read_at(
    file: &mut (impl Read + Seek),
    length: u64,
    at: u64,
    size: u64,
) -> Result<Vec<u8>, String> {
    if at.checked_add(size).is_none_or(|end| end > length) {
        return Err("the store ends early".into());
    }
    let mut bytes = vec![0; size as usize];
    file.seek(SeekFrom::Start(at))
        .and_then(|_| file.read_exact(&mut bytes))
        .map_err(|e| e.to_string())?;
    Ok(bytes)
}

/// A chunk's `size` bytes: as they are, inflated, or out of BCPack.
fn unpack(codec: u32, packed: Vec<u8>, size: usize) -> Result<Vec<u8>, String> {
    const STORED: u32 = 0;
    const ZLIB: u32 = 0x20;
    match codec {
        STORED => Ok(packed),
        ZLIB => {
            let mut out = vec![0; size];
            let (got, code) =
                zlib_rs::decompress_slice(&mut out, &packed, zlib_rs::InflateConfig::default());
            let got = got.len();
            if code != zlib_rs::ReturnCode::Ok {
                return Err(format!("zlib: {code:?}"));
            }
            out.truncate(got);
            Ok(out)
        }
        // A BC format's number, above the two bits that are always clear.
        _ if codec < ZLIB => {
            let tables =
                crate::modules::dstorage::bcpack_tables().map_err(|_| "no BCPack tables")?;
            let mut out = vec![0; size];
            wool_formats::bcpack::decode((codec >> 2) as u8, &packed, &mut out, tables)
                .map_err(|e| e.to_string())?;
            Ok(out)
        }
        _ => Err(format!("codec {codec:#x}")),
    }
}

/// The blocks of a texture in rows, out of the console's tiles.
fn detile(t: &Texture, format: Format, tiled: &[u8]) -> Result<Vec<u8>, String> {
    let layout = layout(t.width, t.height, format, t.tiling)?;
    if (tiled.len() as u64) < layout.size {
        return Err("too few tiles".into());
    }
    let mut rows = vec![0; format.size(t.width as usize, t.height as usize)];
    let pitch = t.width.div_ceil(4) as usize * format.block_bytes();
    let all = rows.len();
    layout
        .detile(tiled, 0, 0, &mut rows, pitch, all)
        .map_err(|e| format!("tiles: {e:?}"))?;
    Ok(rows)
}

/// The index's tiling numbers: 0 is the display order in tiles of 64 KiB, 1 the
/// standard order in tiles of 4 KiB.
fn layout(width: u32, height: u32, format: Format, tiling: u32) -> Result<Layout, String> {
    let swizzle = match tiling {
        0 => Swizzle::SW_64KB_D,
        1 => Swizzle::SW_4KB_S,
        _ => return Err(format!("tiling {tiling}")),
    };
    Layout::new(&Desc {
        dimension: Dimension::Tex2d,
        width,
        height,
        depth: 1,
        mips: 1,
        element_bytes: format.block_bytes() as u32,
        block: 4,
        samples: 1,
        swizzle,
    })
    .map_err(|e| format!("tiles: {e:?}"))
}

/// Pictures of made-up pixels for the cards `files`, for the page's tests.
#[cfg(test)]
pub(super) fn made_up(files: impl Iterator<Item = &'static str>) -> Pictures {
    files
        .enumerate()
        .map(|(n, file)| {
            let (width, height) = (512, 256);
            let pixels = (0..width * height)
                .map(|i| {
                    let (x, y) = (i % width, i / width);
                    let ring = (x as i32 - 256).pow(2) + (y as i32 - 128).pow(2) < 90 * 90;
                    if ring {
                        [240, (40 * n % 256) as u8, 90]
                    } else {
                        [(x / 2) as u8, y as u8, 160]
                    }
                })
                .collect();
            (
                file,
                Arc::new(Art {
                    large: Picture {
                        width,
                        height,
                        pixels,
                    },
                    small: None,
                    from_file: false,
                }),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    const LARGE: u64 = 0x1111_2222_3333_4444;
    const ZIPPED: u64 = 0x5555_6666_7777_8888;
    const SMALL: u64 = 0x9999_aaaa_bbbb_cccc;

    /// The colour of block `(x, y)` in the made-up pictures, as BC1 has it.
    fn colour(x: usize, y: usize) -> u16 {
        ((x * 7 + y * 13) % 65536) as u16 | 0x0821
    }

    /// A made-up store of three BC1 pictures, 512 x 256: one in large tiles, the
    /// same with zlib, and one in small tiles.
    fn store() -> Vec<u8> {
        let (w, h) = (512usize, 256usize);
        let rows: Vec<u8> = (0..h / 4)
            .flat_map(|y| {
                (0..w / 4).flat_map(move |x| {
                    [colour(x, y).to_le_bytes(), [0; 2], [0; 2], [0; 2]].concat()
                })
            })
            .collect();
        let [large, small] = [0, 1].map(|tiling| {
            let tiles = layout(w as u32, h as u32, Format::Bc1, tiling).unwrap();
            let mut tiled = vec![0; tiles.size as usize];
            tiles
                .tile(&mut tiled, 0, 0, &rows, w / 4 * 8, rows.len())
                .unwrap();
            tiled
        });
        assert!(large.len() == rows.len() && small.len() == rows.len() && large != small);
        let mut zipped = vec![0; rows.len() * 2];
        let (zipped, code) =
            zlib_rs::compress_slice(&mut zipped, &large, zlib_rs::DeflateConfig::default());
        assert_eq!(code, zlib_rs::ReturnCode::Ok);

        let (mut table, mut data) = (Vec::new(), Vec::new());
        let mut entry = |codec: u32, offset: usize, page: u32, zeros: usize| {
            table.extend(((offset >> 8) as u32 | codec << 24 | page << 30).to_le_bytes());
            table.extend((page >> 2 | (zeros as u32) << 20).to_le_bytes());
        };
        let (base, pages) = (0x400, (rows.len() >> 12) as u32);
        for (n, (codec, bytes)) in [(0, &large[..]), (0x20, &*zipped), (0, &small[..])]
            .into_iter()
            .enumerate()
        {
            let zeros = bytes.len().next_multiple_of(256) - bytes.len();
            entry(codec, base + data.len(), n as u32 * pages, zeros);
            data.extend_from_slice(bytes);
            data.resize(data.len() + zeros, 0);
        }
        entry(0, base + data.len(), 3 * pages, 0);
        let mut out = b"RDS5".to_vec();
        out.extend(4u32.to_le_bytes());
        out.extend([0; 8]);
        out.extend((((base + data.len()) >> 8) as u32).to_le_bytes());
        out.extend([0; 4]);
        out.extend(table);
        out.resize(base, 0);
        out.extend(data);
        out.extend(b"ETPF\0\0\0\0");
        out.extend(3u32.to_le_bytes());
        out.extend([0; 4]);
        for (n, tiling) in [0u32, 0, 1].into_iter().enumerate() {
            // With small tiles two mips are said and one is there, as in the title's.
            out.extend((511u32 | 255 << 14 | tiling << 28).to_le_bytes());
            out.extend((71u32 << 3 | tiling << 24).to_le_bytes());
            out.extend((n as u32 * pages).to_le_bytes());
            out.extend([0; 4]);
        }
        out.extend(
            [LARGE, ZIPPED, SMALL]
                .iter()
                .flat_map(|id| id.to_le_bytes()),
        );
        out
    }

    #[test]
    fn a_picture_is_the_same_however_it_is_kept() {
        let mut s = Store::open(Cursor::new(store())).unwrap();
        for id in [LARGE, ZIPPED, SMALL] {
            let p = s.picture(id).unwrap();
            assert_eq!((p.width, p.height, p.pixels.len()), (512, 256, 512 * 256));
            for (x, y) in [(0, 0), (127, 0), (17, 9), (70, 40), (0, 63), (127, 63)] {
                let c = colour(x, y);
                let red = (c >> 11) << 3 | c >> 13;
                assert_eq!(
                    p.pixels[y * 4 * 512 + x * 4][0],
                    red as u8,
                    "{id:x} {x} {y}"
                );
            }
        }
        assert_eq!(s.picture(1).err().as_deref(), Some("not in the store"));
    }

    /// Cut anywhere or with any byte changed, a store gives pictures or a
    /// reason, never a panic, and asks for no memory the file does not back.
    #[test]
    fn a_damaged_store_is_refused_and_nothing_panics() {
        let whole = store();
        let all = |bytes: Vec<u8>| {
            Store::open(Cursor::new(bytes)).map(|mut s| {
                [LARGE, ZIPPED, SMALL]
                    .iter()
                    .filter(|&&id| s.picture(id).is_ok())
                    .count()
            })
        };
        assert_eq!(all(whole.clone()), Ok(3));
        for cut in (0..whole.len()).step_by(1511).chain(0..64) {
            assert!(all(whole[..cut].to_vec()).is_err(), "{cut}");
        }
        let mut state = 0x2545_F491u32;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state as usize
        };
        let index = whole.windows(4).position(|w| w == b"ETPF").unwrap();
        for i in 0..600 {
            let mut bytes = whole.clone();
            // The tables and the index most often, and the data at times.
            let at = match i % 3 {
                0 => next() % 56,
                1 => index + next() % (whole.len() - index),
                _ => next() % whole.len(),
            };
            bytes[at] = next() as u8;
            let _ = all(bytes);
        }
        assert!(
            all(b"RDS5".to_vec()).is_err()
                && all(vec![0xFF; 4096]).is_err()
                && all(Vec::new()).is_err()
        );
    }

    /// The player's own file goes before the pack's, the pack's before a drawing,
    /// a damaged one of either leaves the next, and a pack that is not needed is
    /// not opened.
    #[test]
    fn the_folder_goes_before_the_pack_and_that_before_a_drawing() {
        use picture_files::tests::made_up;
        use windows::Win32::Graphics::Imaging::GUID_ContainerFormatPng;
        let png = |width| made_up(&GUID_ContainerFormatPng, width, 90);
        let folder =
            std::env::temp_dir().join(format!("wool-picture-order-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("both.png"), png(100)).unwrap();
        std::fs::write(folder.join("hurt.png"), b"not a picture").unwrap();
        let (sealed, hurt) = (png(200), b"nor this");
        let pack = || {
            Some(picture_pack::tests::made_up(&[
                ("both.png", &sealed),
                ("hurt.png", &sealed),
                ("packed.jpg", &sealed),
                ("bad.png", hurt),
            ]))
        };
        let wanted = ["both", "hurt", "packed", "bad", "none"].map(|file| Wanted {
            file,
            id: None,
            part: Part::WHOLE,
            drawing: (Kind::Boat, 0),
        });
        let widths = |pictures: Pictures| {
            let mut all: Vec<_> = pictures
                .iter()
                .map(|(k, art)| (*k, art.large.width))
                .collect();
            all.sort_unstable();
            all
        };
        // 100 wide is the folder's, 200 the pack's, and this a drawing.
        const DRAWN: usize = picture_files::LARGE.0 as usize;
        let own = Some(folder.as_path());
        let of = |own, pack: &(dyn Fn() -> Option<Pack> + Sync), games| {
            widths(load(&wanted, own, pack, games, |_| ()))
        };
        let expected = |both, hurt, packed| {
            let mut all = vec![("both", both), ("hurt", hurt), ("packed", packed)];
            all.extend([("bad", DRAWN), ("none", DRAWN)]);
            all.sort_unstable();
            all
        };
        // None of these is one of the title's, so that asking for those changes nothing.
        for games in [false, true] {
            assert_eq!(of(own, &pack, games), expected(100, 200, 200));
            assert_eq!(of(None, &pack, games), expected(200, 200, 200));
            assert_eq!(of(own, &|| None, games), expected(100, DRAWN, DRAWN));
            assert_eq!(of(None, &|| None, games), expected(DRAWN, DRAWN, DRAWN));
        }
        let unneeded = || -> Option<Pack> { panic!("opened") };
        let one = load(&wanted[..1], own, unneeded, false, |_| ());
        assert!(widths(one) == [("both", 100)]);
        assert!(load(&[], own, unneeded, false, |_| ()).is_empty());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn the_switch_is_on_unless_turned_off() {
        assert!(
            [None, Some(""), Some("1")]
                .iter()
                .all(|v| asked(*v) == Some(false))
        );
        assert_eq!(asked(Some(" Game")), Some(true));
        let off = ["0", "off", " No ", "FALSE"];
        assert!(off.iter().all(|v| asked(Some(v)).is_none()));
    }
}
