//! Images packed in one file and sealed with AES-256-GCM: the launcher's page
//! artwork (`bin\ui-art.pak`) and the add-ons page's pictures
//! (`bin\store-art.pak`). A pack is opened in memory only, never written out.
//! No image and no key is in the source, and a build without the `sealed`
//! feature has none of this.
//!
//! A pack: `WOOLART1`, a 12-byte nonce, then the sealed list (the magic as
//! its additional data). The list: the images' count (u32), then each one's
//! path (u16 length and its bytes), its media type (the same) and its bytes
//! (u32 length and the bytes); little-endian.

use ring::aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use ring::rand::{SecureRandom, SystemRandom};

const MAGIC: &[u8; 8] = b"WOOLART1";

/// The build's key (64 hex digits), given to it as `WOOL_UI_ART_KEY` and never
/// kept in the source. A build without it opens no pack. It keeps the images
/// from being opened by hand, not from a determined reader of the program.
const KEY_HEX: Option<&str> = option_env!("WOOL_UI_ART_KEY");

/// An image of a pack: the path it is asked for by, its media type, its bytes.
pub struct Image {
    pub path: String,
    pub mime: String,
    pub data: Vec<u8>,
}

/// What a pack is sealed with.
pub struct Key(LessSafeKey);

impl Key {
    /// The build's own, if it was given one.
    pub fn of_build() -> Option<Key> {
        Key::from_hex(KEY_HEX?)
    }

    /// The key of 64 hex digits.
    pub fn from_hex(hex: &str) -> Option<Key> {
        let hex = hex.trim();
        if hex.len() != 64 {
            return None;
        }
        let bytes: Option<Vec<u8>> = (0..32)
            .map(|i| u8::from_str_radix(hex.get(2 * i..2 * i + 2)?, 16).ok())
            .collect();
        let key = UnboundKey::new(&AES_256_GCM, &bytes?).ok()?;
        Some(Key(LessSafeKey::new(key)))
    }

    /// The images of `pack`, if it is one, is whole and was sealed with this key.
    pub fn open(&self, pack: &[u8]) -> Option<Vec<Image>> {
        let rest = pack.strip_prefix(MAGIC.as_slice())?;
        let (nonce, sealed) = rest.split_at_checked(NONCE_LEN)?;
        let nonce = Nonce::try_assume_unique_for_key(nonce).ok()?;
        let mut buffer = sealed.to_vec();
        list(
            self.0
                .open_in_place(nonce, Aad::from(MAGIC), &mut buffer)
                .ok()?,
        )
    }

    /// A pack of `images`, under a nonce of its own: for the packers, which
    /// are tests (`art::tests::pack` of the launcher, `picture_pack::tests::pack`
    /// of `wool-hle`).
    pub fn seal(&self, images: &[Image]) -> Option<Vec<u8>> {
        let mut nonce = [0u8; NONCE_LEN];
        SystemRandom::new().fill(&mut nonce).ok()?;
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
        self.0
            .seal_in_place_append_tag(
                Nonce::assume_unique_for_key(nonce),
                Aad::from(MAGIC),
                &mut plain,
            )
            .ok()?;
        Some([MAGIC.as_slice(), &nonce, &plain].concat())
    }
}

fn list(mut b: &[u8]) -> Option<Vec<Image>> {
    fn take<'a>(b: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
        let (head, tail) = b.split_at_checked(n)?;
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
        out.push(Image {
            path,
            mime,
            data: take(&mut b, n)?.to_vec(),
        });
    }
    b.is_empty().then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pack_opens_and_a_changed_one_does_not() {
        // Keys for the tests only.
        let key = Key::from_hex(&"5a".repeat(32)).unwrap();
        let image = |path: &str, mime: &str, data| Image {
            path: path.into(),
            mime: mime.into(),
            data,
        };
        let images = [
            image("/back.png", "image/jpeg", vec![1, 2, 3, 4]),
            image("/wool-logo.png", "image/png", vec![9; 70]),
        ];
        let pack = key.seal(&images).unwrap();
        let back = key.open(&pack).unwrap();
        assert_eq!(back.len(), 2);
        for (a, b) in back.iter().zip(&images) {
            assert_eq!((&a.path, &a.mime, &a.data), (&b.path, &b.mime, &b.data));
        }
        // The images are not readable in it, and no two packs are the same.
        assert!(!pack.windows(14).any(|w| w == b"/wool-logo.png"));
        assert_ne!(pack, key.seal(&images).unwrap());
        for at in 0..pack.len() {
            let mut bad = pack.clone();
            bad[at] ^= 1;
            assert!(key.open(&bad).is_none(), "a change at {at} is refused");
            assert!(key.open(&pack[..at]).is_none(), "cut at {at}");
        }
        assert!(key.open(b"not a pack").is_none());
        // Another key opens nothing.
        let other = Key::from_hex(&"a5".repeat(32)).unwrap();
        assert!(other.open(&pack).is_none());
        assert!(Key::from_hex("12").is_none() && Key::from_hex(&"zz".repeat(32)).is_none());
    }
}
