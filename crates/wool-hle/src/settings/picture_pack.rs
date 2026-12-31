//! The add-ons page's pictures (`super::addons`) sealed in one file beside the
//! program (`bin\store-art.pak`, `wool_core::sealed`), for the cards the
//! player's folder (`super::picture_files`) has none for. Only a build with the
//! `sealed-pictures` feature and the pack's key reads it; any other goes on as
//! if there were none, and so does this one with a pack that is missing,
//! changed or sealed with another key. It is opened in memory when the page
//! needs it, on the pictures' own threads, never written out, and let go once
//! they are read. No pack is in the source.

/// The pack's name, in the folder of the program.
pub(super) const FILE: &str = "store-art.pak";

/// An opened pack: its pictures, each the name of the file it was made of and
/// that file's bytes.
pub(super) struct Pack(Vec<(String, Vec<u8>)>);

impl Pack {
    /// The file for the card `name`: the one of that name before its ending.
    pub(super) fn find(&self, name: &str) -> Option<&[u8]> {
        let of = |file: &str| file.rsplit_once('.').is_some_and(|(stem, _)| stem == name);
        let (_, bytes) = self.0.iter().find(|(file, _)| of(file))?;
        Some(bytes)
    }
}

/// The pack beside the program, if there is one and it opens.
#[cfg(feature = "sealed-pictures")]
pub(super) fn beside_the_program() -> Option<Pack> {
    let path = std::env::current_exe().ok()?.with_file_name(FILE);
    match open(&path, wool_core::sealed::Key::of_build()) {
        Ok(pack) => pack,
        Err(why) => {
            tracing::warn!("add-ons page: {FILE} is left out ({why})");
            None
        }
    }
}

#[cfg(not(feature = "sealed-pictures"))]
pub(super) fn beside_the_program() -> Option<Pack> {
    None
}

/// The pack in `path`: nothing if there is no such file, and why if there is
/// one that cannot be used.
#[cfg(feature = "sealed-pictures")]
fn open(
    path: &std::path::Path,
    key: Option<wool_core::sealed::Key>,
) -> Result<Option<Pack>, String> {
    /// Every card's picture at several MB each.
    const LARGEST: u64 = 256 << 20;
    let size = match std::fs::metadata(path) {
        Ok(about) => about.len(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    if size > LARGEST {
        return Err(format!("{} MB large", size >> 20));
    }
    let key = key.ok_or("this build has no key")?;
    let images = key
        .open(&std::fs::read(path).map_err(|e| e.to_string())?)
        .ok_or("it is damaged, or sealed with another key")?;
    Ok(Some(Pack(
        images.into_iter().map(|i| (i.path, i.data)).collect(),
    )))
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// A pack as if opened, of the files `(name, bytes)`.
    pub(in crate::settings) fn made_up(files: &[(&str, &[u8])]) -> Pack {
        Pack(
            files
                .iter()
                .map(|(name, bytes)| (name.to_string(), bytes.to_vec()))
                .collect(),
        )
    }

    #[test]
    fn a_picture_is_found_by_its_cards_name() {
        let pack = made_up(&[("one.jpg", b"1"), ("two.b.png", b"2"), ("three", b"3")]);
        assert_eq!(pack.find("one"), Some(&b"1"[..]));
        assert_eq!(pack.find("two.b"), Some(&b"2"[..]));
        for none in ["on", "one.jpg", "two", "three", ""] {
            assert!(pack.find(none).is_none(), "{none}");
        }
    }

    #[cfg(feature = "sealed-pictures")]
    mod sealed {
        use super::*;
        use wool_core::sealed::{Image, Key};

        #[test]
        fn a_pack_opens_and_a_missing_or_changed_one_does_no_harm() {
            // Keys for the tests only.
            let key = |hex: &str| Key::from_hex(&hex.repeat(32));
            let path =
                std::env::temp_dir().join(format!("wool-picture-pack-{}.pak", std::process::id()));
            assert!(open(&path, key("5a")).is_ok_and(|pack| pack.is_none()));
            assert!(open(&path, None).is_ok_and(|pack| pack.is_none()));
            let image = Image {
                path: "one.jpg".into(),
                mime: "image/jpeg".into(),
                data: vec![7; 50],
            };
            let whole = key("5a").unwrap().seal(&[image]).unwrap();
            std::fs::write(&path, &whole).unwrap();
            let pack = open(&path, key("5a")).unwrap().unwrap();
            assert_eq!(pack.find("one"), Some(&[7u8; 50][..]));
            assert!(open(&path, key("a5")).is_err() && open(&path, None).is_err());
            let mut changed = whole.clone();
            changed[40] ^= 1;
            for bad in [&changed[..], &whole[..whole.len() - 1], &whole[..5], b""] {
                std::fs::write(&path, bad).unwrap();
                assert!(open(&path, key("5a")).is_err());
            }
            std::fs::remove_file(&path).unwrap();
        }

        /// Makes the pack: the cards' pictures in the folder
        /// `WOOL_STORE_ART_FROM`, as they are, sealed into `WOOL_STORE_ART_TO`
        /// with the build's `WOOL_UI_ART_KEY`.
        #[test]
        #[ignore = "makes store-art.pak; run with WOOL_STORE_ART_FROM and WOOL_STORE_ART_TO"]
        fn pack() {
            let (Some(from), Some(to)) = (
                std::env::var_os("WOOL_STORE_ART_FROM"),
                std::env::var_os("WOOL_STORE_ART_TO"),
            ) else {
                return;
            };
            let (from, to) = (std::path::Path::new(&from), std::path::Path::new(&to));
            let mut images = Vec::new();
            for card in crate::settings::addons::files() {
                let Some(path) = crate::settings::picture_files::find(from, card) else {
                    println!("{card}: no picture");
                    continue;
                };
                let file = path.file_name().unwrap().to_str().unwrap().to_owned();
                let data = std::fs::read(&path).unwrap();
                let whole = crate::settings::pictures::Part::WHOLE;
                if let Err(why) = crate::settings::picture_files::decode(&data, whole) {
                    panic!("{file}: {why}");
                }
                let kind = match path.extension().and_then(|e| e.to_str()) {
                    Some("png") => "png",
                    Some("webp") => "webp",
                    _ => "jpeg",
                };
                images.push(Image {
                    path: file,
                    mime: format!("image/{kind}"),
                    data,
                });
            }
            assert!(!images.is_empty(), "no pictures in the folder");
            let sealed = Key::of_build()
                .expect("the build's WOOL_UI_ART_KEY")
                .seal(&images)
                .expect("sealed");
            std::fs::write(to, sealed).unwrap();
            // Read back as the page reads it.
            let back = open(to, Key::of_build()).unwrap().unwrap();
            for i in &images {
                let card = i.path.rsplit_once('.').unwrap().0;
                assert_eq!(back.find(card), Some(&i.data[..]), "{card}");
            }
            println!("{} pictures sealed", images.len());
        }
    }
}
