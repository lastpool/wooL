//! The list of the title's creations as it is shipped for a first start, and
//! the title's own shaders for it.
//!
//! A list names its shaders by key and holds plain D3D12 states: with it, and
//! with the containers read from the player's own files
//! (`wool_game::sgd5`, [`store_shaders`]), `super::super::make::prepare` makes
//! every pipeline of a first run before the title is started. The runs then
//! add to it as to any list.

use std::collections::{BTreeMap, BTreeSet};

use super::*;

/// The stream subobjects a shipped list may hold: plain state values. Blend,
/// sample mask, rasterizer, depth-stencil, input layout, strip cut, topology,
/// target formats, depth format, sample count, depth-stencil with bounds.
const SHIPPABLE_KINDS: [u32; 11] = [8, 9, 10, 11, INPUT_LAYOUT, 13, 14, 15, 16, 17, 21];

/// The input elements' semantic names a shipped list may hold: D3D's
/// standard ones.
const STANDARD_SEMANTICS: [&str; 9] =
    ["POSITION", "NORMAL", "TANGENT", "BINORMAL", "TEXCOORD", "COLOR", "BLENDINDICES", "BLENDWEIGHT", "PSIZE"];

/// What a list holds, when it may be shipped ([`shippable`]).
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Shippable {
    pub(crate) records: u64,
    pub(crate) shaders: usize,
    pub(crate) bytes: u64,
    pub(crate) kinds: BTreeMap<u32, u64>,
    pub(crate) names: BTreeSet<String>,
}

/// The files of a list: the records, and the drawn and quad mask keys.
pub(super) struct Files {
    pub(super) bytes: Vec<u8>,
    pub(super) drawn: Vec<String>,
    pub(super) quads: Vec<String>,
}

/// Each whole record's body, in the file's order; the length they reach.
pub(super) fn bodies<'a>(bytes: &'a [u8], mut visit: impl FnMut(&'a [u8])) -> u64 {
    if !bytes.starts_with(TAG) {
        return 0;
    }
    let mut at = Reader(&bytes[TAG.len()..]);
    let mut whole = TAG.len() as u64;
    while let Some(body) = at.u32().and_then(|len| at.bytes(len as usize)) {
        if indexed_key(body).is_none() {
            break;
        }
        whole += 4 + body.len() as u64;
        visit(body);
    }
    whole
}

/// Whether `bytes`, a list of the title's creations, holds nothing of the
/// title's but what describes its pipelines: every record reads whole; each
/// names its shaders by stage and key only; its subobjects are
/// [`SHIPPABLE_KINDS`] only, with [`STANDARD_SEMANTICS`] names only; and no
/// shader container's or program's magic is anywhere in it. What it holds, or
/// why not.
pub(crate) fn shippable(bytes: &[u8]) -> Result<Shippable, String> {
    for magic in [b"DXBC", b"DXIL"] {
        if bytes.windows(4).any(|w| w == magic) {
            return Err(format!("it holds {}", String::from_utf8_lossy(magic)));
        }
    }
    let mut out = Shippable { bytes: bytes.len() as u64, ..Default::default() };
    let mut shaders = HashSet::new();
    let mut bad = None;
    let whole = bodies(bytes, |body| {
        out.records += 1;
        let Some((named, stream)) = header(body) else { return };
        shaders.extend(named.into_iter().map(|(_, key)| key));
        let mut at = Reader(stream.unwrap_or_default());
        while let Some((kind, data)) = at.subobject() {
            *out.kinds.entry(kind).or_default() += 1;
            if !SHIPPABLE_KINDS.contains(&kind) {
                bad.get_or_insert_with(|| format!("a subobject of type {kind}"));
            }
            if kind == INPUT_LAYOUT {
                let Some((names, _)) = input_layout(data) else {
                    bad.get_or_insert_with(|| "an input layout that does not read".into());
                    continue;
                };
                for name in names {
                    let name = name.to_string_lossy().into_owned();
                    if !STANDARD_SEMANTICS.contains(&name.as_str()) {
                        bad.get_or_insert_with(|| format!("the semantic name {name:?}"));
                    }
                    out.names.insert(name);
                }
            }
        }
    });
    if let Some(bad) = bad {
        return Err(format!("it holds {bad}"));
    }
    if whole != bytes.len() as u64 || out.records == 0 {
        return Err(format!("it does not read whole ({whole} of {} bytes, {} records)", bytes.len(), out.records));
    }
    out.shaders = shaders.len();
    Ok(out)
}

/// The keys of a file of them, a line each, in its order; an error if any
/// line is something else (32 hex digits each, `make::key_of`).
fn keys_only(path: &Path) -> io::Result<Vec<String>> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let keys: Vec<String> = text.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_owned).collect();
    if keys.iter().any(|k| k.len() != 32 || !k.bytes().all(|b| b.is_ascii_hexdigit())) {
        return Err(refused(path, "not keys only"));
    }
    Ok(keys)
}

pub(super) fn refused(path: &Path, why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!("{}: {why}", path.display()))
}

/// One list of those of the folders `from`: each pipeline once, by its key,
/// as the first folder that has it wrote it down.
pub(super) fn joined(from: &[&Path]) -> io::Result<Files> {
    let mut out = Files { bytes: TAG.to_vec(), drawn: Vec::new(), quads: Vec::new() };
    let mut seen = HashSet::new();
    let mut keys_seen = [HashSet::new(), HashSet::new()];
    for dir in from {
        let path = dir.join(FILE);
        let bytes = std::fs::read(&path)?;
        // A run that was killed can leave a torn last record: what is before
        // it is whole, and `shippable` looks at the joined list again.
        bodies(&bytes, |body| {
            if indexed_key(body).is_some_and(|key| seen.insert(Key::of(&key))) {
                out.bytes.extend_from_slice(&(body.len() as u32).to_le_bytes());
                out.bytes.extend_from_slice(body);
            }
        });
        for (file, keys, seen) in [
            (DRAWN_FILE, &mut out.drawn, 0),
            (QUADS_FILE, &mut out.quads, 1),
        ] {
            keys.extend(keys_only(&dir.join(file))?.into_iter().filter(|k| keys_seen[seen].insert(k.clone())));
        }
    }
    Ok(out)
}

/// Writes one list of those of the pipelines folders `from` into `to`, to be
/// shipped for the first start ([`add_shipped`]), once [`shippable`] passes it;
/// what it holds.
pub(crate) fn ship_list(from: &[&Path], to: &Path) -> io::Result<Shippable> {
    let files = joined(from)?;
    let what = shippable(&files.bytes).map_err(|why| refused(&to.join(FILE), &why))?;
    std::fs::create_dir_all(to)?;
    let lines = |keys: &[String]| keys.iter().flat_map(|k| [k.as_str(), "\n"]).collect::<String>();
    std::fs::write(to.join(DRAWN_FILE), lines(&files.drawn))?;
    std::fs::write(to.join(QUADS_FILE), lines(&files.quads))?;
    // Last: a folder with the list has the rest ([`add_shipped`]).
    let part = to.join(format!("{FILE}.part"));
    std::fs::write(&part, files.bytes)?;
    std::fs::rename(&part, to.join(FILE))?;
    Ok(what)
}

/// The key a container is listed and stored by (`Shader::hash`).
pub(crate) fn shader_key(container: &[u8]) -> String {
    blake3::hash(container).to_hex()[..16].to_owned()
}

/// The shaders the list names (its creations' containers, by key), and of
/// them those the store lacks: no pipeline of theirs can be made until they
/// are stored ([`store_shaders`]). Empty with no cache folder.
pub(crate) fn listed_shaders() -> io::Result<(HashSet<String>, HashSet<String>)> {
    super::super::blobs::dir().map_or_else(|| Ok(Default::default()), |dir| listed_shaders_at(dir))
}

fn listed_shaders_at(dir: &Path) -> io::Result<(HashSet<String>, HashSet<String>)> {
    let bytes = match std::fs::read(dir.join(FILE)) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(e),
    };
    let mut listed = HashSet::new();
    bodies(&bytes, |body| listed.extend(header(body).into_iter().flat_map(|(named, _)| named).map(|(_, key)| key)));
    let (stored, _) = index_file(&dir.join(SHADERS_FILE), SHADERS_TAG, |body| Some(ShaderKey::of_container(body)))?;
    let missing = listed.iter().filter(|key| !stored.contains(&ShaderKey::of(key))).cloned().collect();
    Ok((listed, missing))
}

/// Puts `containers` (the title's own, read from its files) in the store,
/// each one it lacks; how many were put. Under the saves' lock, so a save in
/// this process finds them indexed.
pub(crate) fn store_shaders(containers: &[Vec<u8>]) -> io::Result<usize> {
    let Some(dir) = super::super::blobs::dir() else { return Ok(0) };
    std::fs::create_dir_all(dir)?;
    let mut disk = DISK.lock().unwrap_or_else(|e| e.into_inner());
    if !claim(dir) {
        return Err(in_use());
    }
    if disk.is_none() {
        *disk = Some(load_disk(dir)?);
    }
    store_shaders_at(dir, disk.as_mut().expect("just loaded"), containers)
}

fn store_shaders_at(dir: &Path, disk: &mut Disk, containers: &[Vec<u8>]) -> io::Result<usize> {
    let mut fresh = Vec::new();
    let mut keys = HashSet::new();
    for container in containers {
        let key = ShaderKey::of_container(container);
        if !disk.shaders.contains(&key) && keys.insert(key) {
            fresh.push(container.as_slice());
        }
    }
    if fresh.is_empty() {
        return Ok(0);
    }
    disk.shaders_whole = append(&dir.join(SHADERS_FILE), disk.shaders_whole, SHADERS_TAG, fresh.iter().copied())?;
    disk.shaders.extend(keys);
    Ok(fresh.len())
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::add::{Added, add_shipped_at};
    use super::*;

    pub(in super::super) struct Folder(pub(in super::super) std::path::PathBuf);

    impl Folder {
        pub(in super::super) fn new(name: &str) -> Self {
            // (Several tests use the same names, at the same time.)
            static MADE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            let n = MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!("wool-ship-{name}-{}-{n}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        pub(in super::super) fn write(&self, bodies: &[Vec<u8>], drawn: &str, quads: &str) -> &Path {
            append(&self.0.join(FILE), 0, TAG, bodies.iter().map(Vec::as_slice)).unwrap();
            std::fs::write(self.0.join(DRAWN_FILE), drawn).unwrap();
            std::fs::write(self.0.join(QUADS_FILE), quads).unwrap();
            &self.0
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A record of a pixel shader and one sample mask, or another subobject.
    pub(in super::super) fn body(shader: u64, kind: u32, value: u32) -> Vec<u8> {
        let mut out = vec![1, 1];
        out.extend(shader.to_le_bytes());
        out.push(1);
        for word in [kind, 4, value] {
            out.extend(word.to_le_bytes());
        }
        out
    }

    pub(in super::super) fn records(dir: &Path) -> Vec<String> {
        parse(&std::fs::read(dir.join(FILE)).unwrap()).0.iter().map(Listed::key).collect()
    }

    #[test]
    fn lists_are_joined_each_pipeline_once() {
        let (a, b, to) = (Folder::new("a"), Folder::new("b"), Folder::new("to"));
        let (k1, k2) = ("1".repeat(32), "2".repeat(32));
        a.write(&[body(1, 9, 1), body(2, 9, 1)], &format!("{k1}\n"), "");
        b.write(&[body(2, 9, 1), body(3, 9, 1)], &format!("{k1}\n{k2}\n"), &format!("{k2}\n"));
        let what = ship_list(&[&a.0, &b.0], &to.0).unwrap();
        assert_eq!((what.records, what.shaders), (3, 3));
        let mut want = records(&a.0);
        want.extend(records(&b.0).into_iter().skip(1));
        assert_eq!(records(&to.0), want);
        assert_eq!(std::fs::read_to_string(to.0.join(DRAWN_FILE)).unwrap(), format!("{k1}\n{k2}\n"));
        assert_eq!(std::fs::read_to_string(to.0.join(QUADS_FILE)).unwrap(), format!("{k2}\n"));
        assert!(!to.0.join(SHADERS_FILE).exists(), "no shader of the title goes with it");
    }

    #[test]
    fn a_list_with_anything_else_in_it_is_not_shipped() {
        let (from, to) = (Folder::new("bad"), Folder::new("bad-to"));
        // A root signature's subobject type, then a container's magic in a value.
        for (kind, value) in [(0, 1), (9, u32::from_le_bytes(*b"DXBC"))] {
            from.write(&[body(1, kind, value)], "", "");
            assert!(ship_list(&[&from.0], &to.0).is_err(), "{kind}");
            let _ = std::fs::remove_file(from.0.join(FILE));
        }
        from.write(&[body(1, 9, 1)], "C:\\Users\\someone\n", "");
        assert!(ship_list(&[&from.0], &to.0).is_err(), "a line that is no key");
        assert!(!to.0.join(FILE).exists());
    }

    #[test]
    fn a_shipped_list_is_put_where_there_is_none() {
        let (from, dir) = (Folder::new("seed"), Folder::new("seed-to"));
        from.write(&[body(1, 9, 1)], "", "");
        assert!(matches!(add_shipped_at(&from.0, &dir.0).unwrap(), Some(Added::First(w)) if w.records == 1));
        assert!(add_shipped_at(&from.0, &dir.0).unwrap().is_none(), "it is in");
        assert!(add_shipped_at(&dir.0.join("none"), &from.0).unwrap().is_none(), "nothing shipped");
    }

    #[test]
    fn the_titles_shaders_fill_the_store_once() {
        let dir = Folder::new("store");
        let containers = [b"one".to_vec(), b"two".to_vec(), b"one".to_vec()];
        let named = |c: &[u8]| u64::from_str_radix(&shader_key(c), 16).unwrap();
        dir.write(&[body(named(b"one"), 9, 1), body(named(b"three"), 9, 1)], "", "");
        let (listed, missing) = listed_shaders_at(&dir.0).unwrap();
        assert_eq!((listed.len(), missing.len()), (2, 2));
        let mut disk = load_disk(&dir.0).unwrap();
        assert_eq!(store_shaders_at(&dir.0, &mut disk, &containers).unwrap(), 2);
        assert_eq!(store_shaders_at(&dir.0, &mut disk, &containers).unwrap(), 0);
        let (_, missing) = listed_shaders_at(&dir.0).unwrap();
        assert_eq!(missing, HashSet::from([shader_key(b"three")]));
    }

    /// The real thing, read only: `WOOL_FIRST_START_LIST` names a folder with
    /// a list (the one shipped with 0.1.4, or a run's); it reads whole, and the
    /// keys kept beside it are those this engine gives its pipelines.
    #[test]
    #[ignore = "needs a real list (WOOL_FIRST_START_LIST)"]
    fn a_real_list_reads_whole_and_its_keys_are_ours() {
        let Some(dir) = std::env::var_os("WOOL_FIRST_START_LIST").map(std::path::PathBuf::from) else { return };
        let what = shippable(&std::fs::read(dir.join(FILE)).unwrap()).unwrap();
        let keys: HashSet<String> = records(&dir).into_iter().collect();
        println!("{} records, {} shaders, {} keys", what.records, what.shaders, keys.len());
        assert_eq!(keys.len() as u64, what.records, "each pipeline once");
        for (file, all) in [(QUADS_FILE, true), (DRAWN_FILE, false)] {
            let named = keys_only(&dir.join(file)).unwrap();
            let ours = named.iter().filter(|k| keys.contains(*k)).count();
            println!("{file}: {ours} of {} are keys of the list", named.len());
            // The drawn ones hold quad mask variants' own keys too.
            assert!(if all { ours * 100 >= named.len() * 95 } else { ours * 2 > named.len() }, "{file}");
        }
    }
}
