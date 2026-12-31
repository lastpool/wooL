//! The release package's page artwork: its images, sealed in one file beside
//! the launcher's programs (`bin\ui-art.pak`, `wool_core::sealed`). The pack
//! is opened in memory only, never written out, and the images are served to
//! the page from there. Without the pack, or with one that does not open, the
//! launcher shows the page a build from source shows.
//!
//! The images are the package's own, not part of the source: the pack is
//! made from screen-size copies of them by the test `art::tests::pack` with
//! `WOOL_UI_ART_FROM` and `WOOL_UI_ART_TO`.

use std::path::Path;
use std::sync::OnceLock;

use wool_core::sealed::{Image, Key};

/// The pack's name, in the folder of the launcher's programs.
pub const FILE: &str = "ui-art.pak";

static ART: OnceLock<Option<Vec<Image>>> = OnceLock::new();

/// Opens the pack in `bin`, once; nothing when it is missing or does not open.
pub fn load(bin: &Path) {
    ART.get_or_init(|| Key::of_build()?.open(&std::fs::read(bin.join(FILE)).ok()?));
}

/// Whether the pack opened (the release page is shown).
pub fn here() -> bool {
    ART.get().is_some_and(Option::is_some)
}

/// The image the page asks for at `path`, and its media type.
pub fn image(path: &str) -> Option<(&'static [u8], &'static str)> {
    ART.get()?.as_ref()?.iter().find(|i| i.path == path).map(|i| (i.data.as_slice(), i.mime.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Makes the pack: the screen-size images in `WOOL_UI_ART_FROM`
    /// (`back.jpg`, served as `/back.png`, `wool-logo.png`, and `mods.jpg` of the
    /// Mods page, which looks right without it too) sealed into
    /// `WOOL_UI_ART_TO` with the build's `WOOL_UI_ART_KEY`. Nothing without them.
    #[test]
    fn pack() {
        let (Some(from), Some(to)) = (std::env::var_os("WOOL_UI_ART_FROM"), std::env::var_os("WOOL_UI_ART_TO")) else { return };
        let from = Path::new(&from);
        let images = [
            Image { path: "/back.png".into(), mime: "image/jpeg".into(), data: std::fs::read(from.join("back.jpg")).expect("back.jpg") },
            Image { path: "/wool-logo.png".into(), mime: "image/png".into(), data: std::fs::read(from.join("wool-logo.png")).expect("wool-logo.png") },
            Image { path: "/mods.jpg".into(), mime: "image/jpeg".into(), data: std::fs::read(from.join("mods.jpg")).expect("mods.jpg") },
        ];
        let key = Key::of_build().expect("the build's WOOL_UI_ART_KEY");
        let pack = key.seal(&images).expect("sealed");
        assert_eq!(key.open(&pack).map(|i| i.len()), Some(images.len()));
        std::fs::write(Path::new(&to), pack).expect("written");
    }

    /// The pack in `WOOL_UI_ART_BIN` opens with the build's key and has what the
    /// page asks for. Nothing without it.
    #[test]
    fn the_pack_beside_the_programs_opens() {
        let Some(bin) = std::env::var_os("WOOL_UI_ART_BIN") else { return };
        load(Path::new(&bin));
        assert!(here() && image("/back.png").is_some() && image("/wool-logo.png").is_some() && image("/mods.jpg").is_some());
    }
}
