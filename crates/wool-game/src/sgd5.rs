//! `SGD5`: the engine's shader file. Each record holds one shader container,
//! deflate-packed. The header tables are not decoded yet, so records are
//! found by their marker and cross-checked by their sizes:
//!
//! ```text
//! u8 name length (with NUL), name, NUL, u8 kind,
//! u32 n, u32 0x000DDCE7, u32 n, u32 unpacked size, raw deflate (n - 12 bytes)
//! ```

pub const MAGIC: &[u8; 4] = b"SGD5";
const MARKER: [u8; 4] = 0x000D_DCE7_u32.to_le_bytes();
/// Containers are at most a few MiB; refuse to allocate for absurd sizes.
const MAX_UNPACKED: usize = 64 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Record<'a> {
    /// Offset of the marker in the file.
    pub offset: usize,
    /// Like `PS_<name>_<hash>_Wrapped`; `None` if the bytes before the
    /// record do not read as one.
    pub name: Option<&'a str>,
    /// Record type, meaning unknown (0x32 most shaders, 0x41 mesh shaders
    /// and some material families, 0x3c compute, 0x40, 0x42).
    pub kind: u8,
    packed: &'a [u8],
    unpacked_size: usize,
}

impl Record<'_> {
    /// The container, or `None` if the stream is corrupt.
    pub fn unpack(&self) -> Option<Vec<u8>> {
        let mut state = zlib_rs::Inflate::new(false, 15);
        let mut out = Vec::new();
        let (mut in_pos, mut out_pos) = (0usize, 0usize);
        loop {
            if out_pos == self.unpacked_size {
                let mut extra = [0u8; 1];
                let status = state
                    .decompress(
                        &self.packed[in_pos..],
                        &mut extra,
                        zlib_rs::InflateFlush::NoFlush,
                    )
                    .ok()?;
                return (status == zlib_rs::Status::StreamEnd
                    && state.total_out() as usize == self.unpacked_size)
                    .then_some(out);
            }
            if out_pos == out.len() {
                let next_len = if out.is_empty() {
                    self.unpacked_size
                        .min(self.packed.len().saturating_mul(4).max(4096))
                } else {
                    out.len().saturating_mul(2).min(self.unpacked_size)
                };
                out.resize(next_len, 0);
            }
            let status = state
                .decompress(
                    &self.packed[in_pos..],
                    &mut out[out_pos..],
                    zlib_rs::InflateFlush::NoFlush,
                )
                .ok()?;
            let next_in = state.total_in() as usize;
            let next_out = state.total_out() as usize;
            match status {
                zlib_rs::Status::StreamEnd => {
                    out.truncate(next_out);
                    return (next_out == self.unpacked_size).then_some(out);
                }
                zlib_rs::Status::Ok if next_in != in_pos || next_out != out_pos => {
                    in_pos = next_in;
                    out_pos = next_out;
                }
                zlib_rs::Status::Ok | zlib_rs::Status::BufError => return None,
            }
        }
    }
}

/// An SGD5 file, or a file holding one (an archive: records are found by
/// their marker, so no index is needed).
pub fn is_sgd5(file: &[u8]) -> bool {
    memchr::memmem::find(file, MAGIC).is_some()
}

/// Every record in an SGD5 file, in file order.
pub fn records(file: &[u8]) -> impl Iterator<Item = Record<'_>> {
    memchr::memmem::find_iter(file, &MARKER).filter_map(|at| record(file, at))
}

fn record(file: &[u8], at: usize) -> Option<Record<'_>> {
    let u32_at = |o: usize| {
        file.get(o..o + 4)
            .map(|b| u32::from_le_bytes(b.try_into().expect("4 bytes")) as usize)
    };
    let n = u32_at(at.checked_sub(4)?)?;
    let unpacked_size = u32_at(at + 8)?;
    if u32_at(at + 4)? != n || n < 12 || unpacked_size > MAX_UNPACKED {
        return None;
    }
    let nul = at.checked_sub(6)?;
    Some(Record {
        offset: at,
        name: (file[nul] == 0).then(|| name_before(file, nul)).flatten(),
        kind: file[at - 5],
        packed: file.get(at + 12..at + n)?,
        unpacked_size,
    })
}

/// The printable name that ends at `nul` and follows its length byte.
fn name_before(file: &[u8], nul: usize) -> Option<&str> {
    let run = file[..nul]
        .iter()
        .rposition(|b| !b.is_ascii_graphic())
        .map_or(0, |p| p + 1);
    // From 32 characters on, the length byte is printable too.
    (run.saturating_sub(1)..nul)
        .find(|&l| usize::from(file[l]) == nul - l)
        .and_then(|l| std::str::from_utf8(&file[l + 1..nul]).ok())
}

/// How much of a file [`scan_file`] holds at once: the records whose marker
/// lies in a window of [`WINDOW`] bytes, read with what follows it up to
/// [`MAX_UNPACKED`] (no packed record is longer than its container) and the
/// few bytes before it that a record's header takes.
const WINDOW: usize = 64 << 20;
const HEAD: usize = 64;

/// Every record in the file at `path`, in file order, read a window at a
/// time (an archive of the title's holds its shader files among others, so
/// no index is read: records are found by their marker, as in [`records`]).
/// `emit` says whether to go on.
pub fn scan_file(path: &std::path::Path, emit: impl FnMut(Record<'_>) -> bool) -> std::io::Result<()> {
    scan_windows(&mut std::fs::File::open(path)?, WINDOW, MAX_UNPACKED, emit)
}

fn scan_windows(
    input: &mut (impl std::io::Read + std::io::Seek),
    window: usize,
    after: usize,
    mut emit: impl FnMut(Record<'_>) -> bool,
) -> std::io::Result<()> {
    use std::io::SeekFrom;
    let mut len = input.seek(SeekFrom::End(0))? as usize;
    let mut buf = Vec::new();
    // The first marker offset this window owns.
    let mut start = 0usize;
    while start < len {
        let from = start.saturating_sub(HEAD);
        let to = start.saturating_add(window).saturating_add(after).min(len);
        buf.resize(to - from, 0);
        input.seek(SeekFrom::Start(from as u64))?;
        // Every byte asked for: a read may return fewer, and only 0 is the end
        // (a file that shrank meanwhile: only what was read).
        let mut got = 0;
        while got < buf.len() {
            match input.read(&mut buf[got..]) {
                Ok(0) => break,
                Ok(n) => got += n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        if got < buf.len() {
            buf.truncate(got);
            len = from + got;
        }
        let owned = start..start.saturating_add(window).min(len);
        for record in records(&buf) {
            if owned.contains(&(from + record.offset)) && !emit(Record { offset: from + record.offset, ..record }) {
                return Ok(());
            }
        }
        start = owned.end.max(start + 1);
    }
    Ok(())
}

/// The title's archives under `dir` that may hold its shader files: every
/// `.rpf` of at most `most` bytes, `shader` in the name first, then by size.
/// (Records are found by their marker, so an archive is read whole; the
/// largest hold the world's data and no shaders.)
pub fn archives(dir: &std::path::Path, most: u64) -> Vec<(std::path::PathBuf, u64)> {
    fn walk(dir: &std::path::Path, depth: u32, most: u64, out: &mut Vec<(std::path::PathBuf, u64)>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = entry.metadata() else { continue };
            if meta.is_dir() {
                if depth > 0 {
                    walk(&path, depth - 1, most, out);
                }
            } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("rpf")) && meta.len() <= most {
                out.push((path, meta.len()));
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, 3, most, &mut out);
    let named = |p: &std::path::Path| {
        p.file_name().is_some_and(|n| n.to_string_lossy().to_ascii_lowercase().contains("shader"))
    };
    out.sort_by_key(|(p, size)| (!named(p), *size, p.clone()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One record as the title stores it: `name`, `kind`, `container` deflated.
    fn record_bytes(name: &str, kind: u8, container: &[u8]) -> Vec<u8> {
        let mut packed = vec![0u8; container.len() * 2 + 64];
        let config = zlib_rs::DeflateConfig { window_bits: -15, ..Default::default() };
        let (packed, rc) = zlib_rs::compress_slice(&mut packed, container, config);
        assert_eq!(rc, zlib_rs::ReturnCode::Ok);
        let n = (packed.len() + 12) as u32;
        let mut out = vec![(name.len() + 1) as u8];
        out.extend_from_slice(name.as_bytes());
        out.push(0);
        out.push(kind);
        out.extend_from_slice(&n.to_le_bytes());
        out.extend_from_slice(&MARKER);
        out.extend_from_slice(&n.to_le_bytes());
        out.extend_from_slice(&(container.len() as u32).to_le_bytes());
        out.extend_from_slice(packed);
        out
    }

    fn container(id: u8, len: usize) -> Vec<u8> {
        let mut c = b"DXBC".to_vec();
        c.extend((0..len).map(|i| (i as u8).wrapping_mul(31).wrapping_add(id)));
        c
    }

    /// An archive of records among other bytes: each is found once, in
    /// order, whole, also where it straddles two windows, and the scan stops
    /// when told to.
    #[test]
    fn records_are_found_once_across_windows() {
        let containers: Vec<Vec<u8>> = (0..12).map(|i| container(i, 300 + usize::from(i) * 97)).collect();
        let mut file = vec![0x5au8; 1000];
        for (i, c) in containers.iter().enumerate() {
            let record = record_bytes(&format!("PS_test_{i}_Wrapped"), 0x32, c);
            file.extend_from_slice(&record);
            file.extend(std::iter::repeat_n(0xa5u8, 37 * (i + 1)));
        }
        // Windows small enough that records straddle them, read with less of
        // the file after them than it has (so a full read is not its end).
        let longest = 2000;
        for (window, after) in [(256, 1 << 16), (1000, 1 << 16), (4096, 1 << 16), (1 << 20, 1 << 16), (256, longest), (700, longest)] {
            let mut found = Vec::new();
            scan_windows(&mut std::io::Cursor::new(&file), window, after, |r| {
                found.push((r.offset, r.name.map(str::to_owned), r.unpack().expect("unpacks")));
                true
            })
            .unwrap();
            assert_eq!(found.len(), containers.len(), "window {window} after {after}");
            for (i, (_, name, bytes)) in found.iter().enumerate() {
                assert_eq!(bytes, &containers[i], "window {window} record {i}");
                assert_eq!(name.as_deref(), Some(format!("PS_test_{i}_Wrapped").as_str()));
            }
            assert!(found.windows(2).all(|w| w[0].0 < w[1].0), "in file order");
        }
        // A reader that gives at most 777 bytes a read, as a file may: every
        // record still found, and the file's end not taken for a short read.
        struct Short<'a>(std::io::Cursor<&'a Vec<u8>>);
        impl std::io::Read for Short<'_> {
            fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                let n = buf.len().min(777);
                self.0.read(&mut buf[..n])
            }
        }
        impl std::io::Seek for Short<'_> {
            fn seek(&mut self, to: std::io::SeekFrom) -> std::io::Result<u64> {
                self.0.seek(to)
            }
        }
        let mut found = 0;
        scan_windows(&mut Short(std::io::Cursor::new(&file)), 4096, 1 << 16, |r| {
            assert!(r.unpack().is_some());
            found += 1;
            true
        })
        .unwrap();
        assert_eq!(found, containers.len(), "short reads");
        let mut seen = 0;
        scan_windows(&mut std::io::Cursor::new(&file), 512, 1 << 16, |_| {
            seen += 1;
            seen < 3
        })
        .unwrap();
        assert_eq!(seen, 3, "stops when told");
    }

    /// The title's own shader archive, read where `WOOL_SGD5_ARCHIVE` names
    /// it: how many records, all unpacking to containers.
    #[test]
    #[ignore = "needs the title's files: WOOL_SGD5_ARCHIVE=<archive>"]
    fn the_titles_archive_unpacks() {
        let Some(path) = std::env::var_os("WOOL_SGD5_ARCHIVE") else { return };
        let began = std::time::Instant::now();
        let (mut records, mut containers) = (0usize, 0usize);
        scan_file(std::path::Path::new(&path), |r| {
            records += 1;
            if r.unpack().is_some_and(|c| c.starts_with(b"DXBC")) {
                containers += 1;
            }
            true
        })
        .unwrap();
        eprintln!("{records} records, {containers} containers, {} ms", began.elapsed().as_millis());
        let whole = std::fs::read(&path).unwrap();
        assert_eq!(records, super::records(&whole).count(), "as many as in the whole file at once");
        assert!(records > 0 && containers == records);
    }

    #[test]
    fn archives_are_the_small_rpf_files_shaders_first() {
        let dir = std::env::temp_dir().join(format!("wool-sgd5-archives-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("pack").join("a")).unwrap();
        std::fs::write(dir.join("big.rpf"), vec![0u8; 50]).unwrap();
        std::fs::write(dir.join("small.rpf"), vec![0u8; 5]).unwrap();
        std::fs::write(dir.join("Shaders.RPF"), vec![0u8; 30]).unwrap();
        std::fs::write(dir.join("pack").join("a").join("p.rpf"), vec![0u8; 10]).unwrap();
        std::fs::write(dir.join("notes.txt"), vec![0u8; 1]).unwrap();
        let names: Vec<String> =
            archives(&dir, 40).iter().map(|(p, _)| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(names, ["Shaders.RPF", "small.rpf", "p.rpf"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
