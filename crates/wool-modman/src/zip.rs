//! A ZIP from anywhere, read with nothing taken on trust: every name in it is
//! checked before one file is looked at, a single bad one refuses the whole
//! ZIP, and what is unpacked must have the size and the checksum it was said
//! to have. Files are only ever unpacked to a path the caller chose; the names
//! in the ZIP decide nothing but which file is which.
//!
//! Stored and deflated files are read. A ZIP64 (parts over 4 GB) is not.

use std::collections::HashSet;
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;

use zlib_rs::{Inflate, InflateFlush, Status};

/// The most a ZIP may hold.
pub(crate) struct Most {
    /// Files and folders.
    pub entries: usize,
    /// Its own bytes.
    pub bytes: u64,
    /// The bytes of its list.
    pub list: u64,
    /// All of its files, unpacked.
    pub unpacked: u64,
}

pub(crate) const MOST: Most = Most {
    entries: 5_000,
    bytes: 8 << 30,
    list: 16 << 20,
    unpacked: 16 << 30,
};

const END: u32 = 0x0605_4b50;
const END_64: u32 = 0x0706_4b50;
const CENTRAL: u32 = 0x0201_4b50;
const LOCAL: u32 = 0x0403_4b50;

/// The length of the end record, of a list entry and of a file's own header,
/// without their names and extras.
const END_LEN: usize = 22;
const CENTRAL_LEN: usize = 46;
const LOCAL_LEN: usize = 30;

/// Why a ZIP is not taken.
#[derive(Debug)]
pub enum ZipFault {
    /// Not a ZIP, a damaged one, or one of a kind that is not read.
    Unreadable,
    /// This name leads out of the folder, or is none Windows would give a file.
    Unsafe(String),
    /// It needs a password.
    Locked,
    /// Too many files, or too large.
    TooLarge,
    /// Two of its files are for this one place.
    Twice(String),
    /// Reading it, or writing what it holds, failed.
    Io(io::Error),
}

impl From<io::Error> for ZipFault {
    fn from(error: io::Error) -> Self {
        // A ZIP that ends too early is a damaged one, not a failing disk.
        match error.kind() {
            io::ErrorKind::UnexpectedEof => ZipFault::Unreadable,
            _ => ZipFault::Io(error),
        }
    }
}

/// A file in a ZIP.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Entry {
    /// Its folders and its name, each a plain name.
    pub parts: Vec<String>,
    /// Unpacked.
    pub size: u64,
    /// Whether it is packed in a way that is read, and its name is text.
    pub usable: bool,
    packed: u64,
    deflated: bool,
    crc: u32,
    /// Where its bytes start.
    start: u64,
}

impl Entry {
    pub fn name(&self) -> &str {
        self.parts.last().map_or("", String::as_str)
    }
}

pub(crate) struct Zip {
    file: File,
    /// Its files (not its folders), as listed.
    pub entries: Vec<Entry>,
}

fn u16_at(b: &[u8], at: usize) -> Result<usize, ZipFault> {
    let bytes = b.get(at..at + 2).ok_or(ZipFault::Unreadable)?;
    Ok(usize::from(u16::from_le_bytes([bytes[0], bytes[1]])))
}

fn u32_at(b: &[u8], at: usize) -> Result<u32, ZipFault> {
    let bytes = b.get(at..at + 4).ok_or(ZipFault::Unreadable)?;
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

/// The folders and the name of `name`, if each is a name Windows gives a file
/// as it stands and none leads anywhere else.
fn parts_of(name: &str) -> Option<Vec<String>> {
    let whole = name.strip_suffix(['/', '\\']).unwrap_or(name);
    let plain = |part: &str| {
        !part.is_empty()
            && !part.contains(|c: char| c < ' ' || r#"<>:"|?*"#.contains(c))
            // `.`, `..`, and names ending in a dot or a space are among these.
            && !crate::windows_reserved(part)
    };
    let parts: Vec<&str> = whole.split(['/', '\\']).collect();
    parts
        .iter()
        .all(|part| plain(part))
        .then(|| parts.into_iter().map(str::to_owned).collect())
}

/// Whether an entry's attributes say it is a file or a folder, and not a link
/// or a device: the file type of Unix, and Windows' reparse point.
fn is_plain(attributes: u32) -> bool {
    const REPARSE_POINT: u32 = 0x400;
    let unix_type = (attributes >> 16) & 0o170_000;
    matches!(unix_type, 0 | 0o100_000 | 0o040_000) && attributes & REPARSE_POINT == 0
}

/// The end record: how many entries are listed, where the list starts, how
/// long it is.
fn end_record(file: &mut File, len: u64, most: &Most) -> Result<(usize, u64, u64), ZipFault> {
    let tail_len = len.min((END_LEN + 0xFFFF) as u64);
    let mut tail = vec![0u8; tail_len as usize];
    file.seek(SeekFrom::Start(len - tail_len))?;
    file.read_exact(&mut tail)?;
    let last = tail
        .len()
        .checked_sub(END_LEN)
        .ok_or(ZipFault::Unreadable)?;
    // The record that ends the file, its comment included: no other counts.
    let end = (0..=last)
        .rev()
        .find(|&at| {
            u32_at(&tail, at).is_ok_and(|sig| sig == END)
                && u16_at(&tail, at + 20).is_ok_and(|note| at + END_LEN + note == tail.len())
        })
        .ok_or(ZipFault::Unreadable)?;
    if end >= 20 && u32_at(&tail, end - 20)? == END_64 {
        return Err(ZipFault::Unreadable);
    }
    let (disk, list_disk) = (u16_at(&tail, end + 4)?, u16_at(&tail, end + 6)?);
    let (here, count) = (u16_at(&tail, end + 8)?, u16_at(&tail, end + 10)?);
    let (size, start) = (
        u64::from(u32_at(&tail, end + 12)?),
        u64::from(u32_at(&tail, end + 16)?),
    );
    if disk != 0 || list_disk != 0 || here != count {
        return Err(ZipFault::Unreadable);
    }
    if start + size > len - tail_len + end as u64 {
        return Err(ZipFault::Unreadable);
    }
    if count > most.entries || size > most.list {
        return Err(ZipFault::TooLarge);
    }
    Ok((count, start, size))
}

impl Zip {
    /// Reads the list of the ZIP `path` and checks all of it.
    pub fn open(path: &Path) -> Result<Zip, ZipFault> {
        Zip::open_within(path, &MOST)
    }

    pub fn open_within(path: &Path, most: &Most) -> Result<Zip, ZipFault> {
        let mut file = File::open(path)?;
        let len = file.metadata()?.len();
        if len > most.bytes {
            return Err(ZipFault::TooLarge);
        }
        let (count, list_start, list_len) = end_record(&mut file, len, most)?;
        let mut list = vec![0u8; list_len as usize];
        file.seek(SeekFrom::Start(list_start))?;
        file.read_exact(&mut list)?;

        let mut entries = Vec::new();
        let mut names = HashSet::new();
        // The bytes each entry takes, its header included.
        let mut spans = Vec::new();
        let mut unpacked = 0u64;
        let mut at = 0;
        for _ in 0..count {
            if u32_at(&list, at)? != CENTRAL {
                return Err(ZipFault::Unreadable);
            }
            let (flags, method) = (u16_at(&list, at + 8)?, u16_at(&list, at + 10)?);
            let crc = u32_at(&list, at + 16)?;
            let (packed, size) = (u32_at(&list, at + 20)?, u32_at(&list, at + 24)?);
            let name_len = u16_at(&list, at + 28)?;
            let rest_len = u16_at(&list, at + 30)? + u16_at(&list, at + 32)?;
            let disk = u16_at(&list, at + 34)?;
            let attributes = u32_at(&list, at + 38)?;
            let header = u32_at(&list, at + 42)?;
            let raw = list
                .get(at + CENTRAL_LEN..at + CENTRAL_LEN + name_len)
                .ok_or(ZipFault::Unreadable)?;
            at += CENTRAL_LEN + name_len + rest_len;

            // Encrypted, strongly encrypted, its list masked.
            if flags & (1 | 1 << 6 | 1 << 13) != 0 {
                return Err(ZipFault::Locked);
            }
            if [packed, size, header].contains(&u32::MAX) || disk != 0 {
                return Err(ZipFault::Unreadable);
            }
            // A name in an old code page is checked with its odd letters
            // replaced; such a file is never one that is taken.
            let name = String::from_utf8_lossy(raw);
            let is_text = std::str::from_utf8(raw).is_ok();
            let parts = parts_of(&name).ok_or_else(|| ZipFault::Unsafe(name.to_string()))?;
            if !is_plain(attributes) {
                return Err(ZipFault::Unsafe(name.to_string()));
            }
            if name.ends_with(['/', '\\']) {
                continue;
            }
            if !names.insert(parts.join("/").to_lowercase()) {
                return Err(ZipFault::Twice(parts.join("\\")));
            }
            unpacked += u64::from(size);
            if unpacked > most.unpacked {
                return Err(ZipFault::TooLarge);
            }
            let header = u64::from(header);
            let start = data_start(&mut file, header, raw, flags, method)?;
            let end = start + u64::from(packed);
            if end > list_start {
                return Err(ZipFault::Unreadable);
            }
            spans.push((header, end));
            entries.push(Entry {
                parts,
                size: size.into(),
                usable: is_text && (method == 8 || method == 0 && packed == size),
                packed: packed.into(),
                deflated: method == 8,
                crc,
                start,
            });
        }
        // The list holds its entries and nothing else, and no two files share bytes.
        spans.sort_unstable();
        if at as u64 != list_len || spans.windows(2).any(|two| two[1].0 < two[0].1) {
            return Err(ZipFault::Unreadable);
        }
        Ok(Zip { file, entries })
    }

    /// Unpacks a file of it to `to`, which must not be there yet.
    pub fn unpack(&mut self, entry: &Entry, to: &Path) -> Result<(), ZipFault> {
        const PIECE: usize = 256 << 10;
        if !entry.usable {
            return Err(ZipFault::Unreadable);
        }
        let mut out = OpenOptions::new().write(true).create_new(true).open(to)?;
        self.file.seek(SeekFrom::Start(entry.start))?;
        let mut packed = Read::by_ref(&mut self.file).take(entry.packed);
        let mut piece = vec![0u8; PIECE];
        let (mut crc, mut written) = (0u32, 0u64);
        let mut write = |bytes: &[u8]| -> Result<(), ZipFault> {
            written += bytes.len() as u64;
            // More than was said: stopped here, whatever is still to come.
            if written > entry.size {
                return Err(ZipFault::Unreadable);
            }
            crc = zlib_rs::crc32::crc32(crc, bytes);
            Ok(out.write_all(bytes)?)
        };
        if entry.deflated {
            let mut inflate = Inflate::new(false, 15);
            let mut unpacked = vec![0u8; PIECE];
            let (mut have, mut used, mut ended) = (0, 0, false);
            while !ended {
                if used == have {
                    (have, used) = (packed.read(&mut piece)?, 0);
                }
                let (was_in, was_out) = (inflate.total_in(), inflate.total_out());
                let status = inflate
                    .decompress(&piece[used..have], &mut unpacked, InflateFlush::NoFlush)
                    .map_err(|_| ZipFault::Unreadable)?;
                let (took, gave) = (inflate.total_in() - was_in, inflate.total_out() - was_out);
                used += took as usize;
                write(&unpacked[..gave as usize])?;
                ended = matches!(status, Status::StreamEnd);
                if !ended && took == 0 && gave == 0 {
                    return Err(ZipFault::Unreadable);
                }
            }
            if inflate.total_in() != entry.packed {
                return Err(ZipFault::Unreadable);
            }
        } else {
            loop {
                match packed.read(&mut piece)? {
                    0 => break,
                    n => write(&piece[..n])?,
                }
            }
        }
        if written != entry.size || crc != entry.crc {
            return Err(ZipFault::Unreadable);
        }
        out.flush()?;
        Ok(())
    }
}

/// Where the bytes of the file with its own header at `header` start. That
/// header has to say what the list says.
fn data_start(
    file: &mut File,
    header: u64,
    name: &[u8],
    flags: usize,
    method: usize,
) -> Result<u64, ZipFault> {
    let mut own = vec![0u8; LOCAL_LEN + name.len()];
    file.seek(SeekFrom::Start(header))?;
    file.read_exact(&mut own)?;
    let agrees = u32_at(&own, 0)? == LOCAL
        && u16_at(&own, 6)? & 1 == flags & 1
        && u16_at(&own, 8)? == method
        && u16_at(&own, 26)? == name.len()
        && &own[LOCAL_LEN..] == name;
    if !agrees {
        return Err(ZipFault::Unreadable);
    }
    Ok(header + own.len() as u64 + u16_at(&own, 28)? as u64)
}
