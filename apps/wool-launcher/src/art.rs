//! The release package's page artwork: its images, packed in one file beside
//! the launcher's programs (`bin\ui-art.pak`) and sealed with AES-256-GCM.
//! The pack is opened in memory only, never written out, and the images are
//! served to the page from there. Without the pack, or with one that does
//! not open, the launcher shows the page a build from source shows.
//!
//! The images are the package's own, not part of the source: the pack is
//! made from screen-size copies of them by [`seal`] (the test
//! `art::tests::pack` with `WOOL_UI_ART_FROM` and `WOOL_UI_ART_TO`).
//!
//! A pack: `WOOLART1`, a 12-byte nonce, then the sealed list (the magic as
//! its additional data). The list: the images' count (u32), then each one's
//! path (u16 length and its bytes), its media type (the same) and its bytes
//! (u32 length and the bytes); little-endian.

use std::path::Path;
use std::sync::OnceLock;

use ring::aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};

/// The pack's name, in the folder of the launcher's programs.
pub const FILE: &str = "ui-art.pak";

const MAGIC: &[u8; 8] = b"WOOLART1";

/// The key (64 hex digits) is the release build's own: given then as
/// `WOOL_UI_ART_KEY`, never kept in the source. A build without it opens no
/// pack and shows the page from source. It keeps the images from being
/// opened by hand, not from a determined reader of the program.
const KEY_HEX: Option<&str> = option_env!("WOOL_UI_ART_KEY");

/// An image of the page: the path the page asks for, its media type, its bytes.
pub struct Image {
    pub path: String,
    pub mime: String,
    pub data: Vec<u8>,
}

static ART: OnceLock<Option<Vec<Image>>> = OnceLock::new();

/// Opens the pack in `bin`, once; nothing when it is missing or does not open.
pub fn load(bin: &Path) {
    ART.get_or_init(|| std::fs::read(bin.join(FILE)).ok().and_then(|pack| open(&pack)));
}

/// Whether the pack opened (the release page is shown).
pub fn here() -> bool {
    ART.get().is_some_and(Option::is_some)
}

/// The image the page asks for at `path`, and its media type.
pub fn image(path: &str) -> Option<(&'static [u8], &'static str)> {
    ART.get()?.as_ref()?.iter().find(|i| i.path == path).map(|i| (i.data.as_slice(), i.mime.as_str()))
}

/// The release build's key, if it was given one.
fn key() -> Option<LessSafeKey> {
    key_of(KEY_HEX?)
}

fn key_of(hex: &str) -> Option<LessSafeKey> {
    let hex = hex.trim();
    if hex.len() != 64 {
        return None;
    }
    let bytes: Option<Vec<u8>> = (0..32).map(|i| u8::from_str_radix(hex.get(2 * i..2 * i + 2)?, 16).ok()).collect();
    Some(LessSafeKey::new(UnboundKey::new(&AES_256_GCM, &bytes?).ok()?))
}

/// The images of a pack, if it is one and it opens with the release key.
fn open(pack: &[u8]) -> Option<Vec<Image>> {
    open_with(&key()?, pack)
}

fn open_with(key: &LessSafeKey, pack: &[u8]) -> Option<Vec<Image>> {
    let rest = pack.strip_prefix(MAGIC.as_slice())?;
    if rest.len() < NONCE_LEN {
        return None;
    }
    let (nonce, sealed) = rest.split_at(NONCE_LEN);
    let mut buffer = sealed.to_vec();
    let plain = key.open_in_place(Nonce::try_assume_unique_for_key(nonce).ok()?, Aad::from(MAGIC), &mut buffer).ok()?;
    list(plain)
}

fn list(mut b: &[u8]) -> Option<Vec<Image>> {
    fn take<'a>(b: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
        let (head, tail) = (b.len() >= n).then(|| b.split_at(n))?;
        *b = tail;
        Some(head)
    }
    let count = u32::from_le_bytes(take(&mut b, 4)?.try_into().ok()?);
    let mut out = Vec::new();
    for _ in 0..count {
        let mut text = || -> Option<String> {
            let n = u16::from_le_bytes(take(&mut b, 2)?.try_into().ok()?) as usize;
            String::from_utf8(take(&mut b, n)?.to_vec()).ok()
        };
        let (path, mime) = (text()?, text()?);
        let n = u32::from_le_bytes(take(&mut b, 4)?.try_into().ok()?) as usize;
        out.push(Image { path, mime, data: take(&mut b, n)?.to_vec() });
    }
    b.is_empty().then_some(out)
}

/// A pack of `images`, sealed with `key` and `nonce` (a new one for each pack):
/// for the packer (`tests::pack`).
#[cfg(test)]
fn seal(key: &LessSafeKey, images: &[Image], nonce: [u8; NONCE_LEN]) -> Option<Vec<u8>> {
    let mut plain = Vec::new();
    plain.extend_from_slice(&u32::try_from(images.len()).ok()?.to_le_bytes());
    for i in images {
        for text in [&i.path, &i.mime] {
            plain.extend_from_slice(&u16::try_from(text.len()).ok()?.to_le_bytes());
            plain.extend_from_slice(text.as_bytes());
        }
        plain.extend_from_slice(&u32::try_from(i.data.len()).ok()?.to_le_bytes());
        plain.extend_from_slice(&i.data);
    }
    key.seal_in_place_append_tag(Nonce::assume_unique_for_key(nonce), Aad::from(MAGIC), &mut plain).ok()?;
    let mut pack = MAGIC.to_vec();
    pack.extend_from_slice(&nonce);
    pack.extend_from_slice(&plain);
    Some(pack)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<Image> {
        vec![
            Image { path: "/back.png".into(), mime: "image/jpeg".into(), data: vec![1, 2, 3, 4] },
            Image { path: "/wool-logo.png".into(), mime: "image/png".into(), data: vec![9; 70] },
        ]
    }

    /// A key for the tests only (the release key is never in the source).
    fn test_key() -> LessSafeKey {
        key_of(&"5a".repeat(32)).unwrap()
    }

    #[test]
    fn a_pack_opens_and_a_changed_one_does_not() {
        let key = test_key();
        let open = |p: &[u8]| open_with(&key, p);
        let pack = seal(&key, &sample(), [7; NONCE_LEN]).unwrap();
        let back = open(&pack).unwrap();
        assert_eq!(back.len(), 2);
        assert_eq!((back[1].path.as_str(), back[1].mime.as_str(), back[1].data.len()), ("/wool-logo.png", "image/png", 70));
        // The images are not readable in it.
        assert!(!pack.windows(14).any(|w| w == b"/wool-logo.png"));
        for at in [3, 12, 30, pack.len() - 1] {
            let mut bad = pack.clone();
            bad[at] ^= 1;
            assert!(open(&bad).is_none(), "a change at {at} is refused");
        }
        assert!(open(&pack[..pack.len() - 1]).is_none());
        assert!(open(b"not a pack").is_none());
        // Another key opens nothing.
        assert!(open_with(&key_of(&"a5".repeat(32)).unwrap(), &pack).is_none());
        assert!(key_of("12").is_none());
    }

    /// Makes the pack: the screen-size images in `WOOL_UI_ART_FROM`
    /// (`back.jpg`, served as `/back.png`, and `wool-logo.png`) sealed into
    /// `WOOL_UI_ART_TO` with the build's `WOOL_UI_ART_KEY`. Nothing without them.
    #[test]
    fn pack() {
        let (Some(from), Some(to)) = (std::env::var_os("WOOL_UI_ART_FROM"), std::env::var_os("WOOL_UI_ART_TO")) else { return };
        let from = Path::new(&from);
        let images = vec![
            Image { path: "/back.png".into(), mime: "image/jpeg".into(), data: std::fs::read(from.join("back.jpg")).expect("back.jpg") },
            Image { path: "/wool-logo.png".into(), mime: "image/png".into(), data: std::fs::read(from.join("wool-logo.png")).expect("wool-logo.png") },
        ];
        let mut nonce = [0u8; NONCE_LEN];
        ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut nonce).expect("a nonce");
        let key = key().expect("the build's WOOL_UI_ART_KEY");
        let pack = seal(&key, &images, nonce).expect("sealed");
        assert_eq!(open(&pack).map(|i| i.len()), Some(images.len()));
        std::fs::write(Path::new(&to), pack).expect("written");
    }
}
