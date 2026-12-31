//! The player's own pictures for the cards of the add-ons' page
//! (`super::addons`): files in a folder beside the settings, one a card, by
//! the card's file name. The layer brings none and writes none. What Windows
//! itself reads them with decodes them (WIC), after a look at how large they
//! are; a file that is damaged or too large is left out. The pictures of a
//! sealed pack (`super::picture_pack`) are decoded here too.

use std::path::{Path, PathBuf};

use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};

use super::pictures::{Art, Part, Picture};

/// The folder's name, beside the title's settings.
const FOLDER: &str = "store-pictures";
const ENDINGS: [&str; 4] = ["png", "jpg", "jpeg", "webp"];

/// The largest file and the longest side read; far above a full screen's.
const LARGEST_FILE: u64 = 32 << 20;
const LONGEST_SIDE: u32 = 8192;
/// What a picture is made to fit in before it is kept, behind the page and on
/// a card: about what is shown of it at 1440 lines.
pub(super) const LARGE: (usize, usize) = (1600, 900);
pub(super) const SMALL: (usize, usize) = (640, 360);

/// Where the running title's folder is, whether or not it is there.
pub(super) fn folder() -> Option<PathBuf> {
    let storage = crate::runtime::title().storage;
    (!storage.as_os_str().is_empty()).then(|| storage.with_file_name(FOLDER))
}

/// The file for the card `name` in `folder`, if there is one.
pub(super) fn find(folder: &Path, name: &str) -> Option<PathBuf> {
    ENDINGS
        .iter()
        .map(|ending| folder.join(format!("{name}.{ending}")))
        .find(|path| path.is_file())
}

/// Reads the picture in `path`, `part` of it.
pub(super) fn read(path: &Path, part: Part) -> Result<Art, String> {
    let size = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    if size > LARGEST_FILE {
        return Err(format!(
            "{} MB large, over {} MB",
            size >> 20,
            LARGEST_FILE >> 20
        ));
    }
    decode(&std::fs::read(path).map_err(|e| e.to_string())?, part)
}

/// The picture whose file's bytes are `bytes`, `part` of it.
pub(super) fn decode(bytes: &[u8], part: Part) -> Result<Art, String> {
    let known = bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        || bytes.starts_with(&[0xFF, 0xD8, 0xFF])
        || (bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP"));
    if !known {
        return Err("not a PNG or JPG".into());
    }
    // SAFETY: COM for this thread, given back below once nothing of it is left.
    let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
    let art = through_windows(bytes, part)
        .map_err(|e| e.to_string())
        .and_then(|art| art);
    if com {
        // SAFETY: as above.
        unsafe { CoUninitialize() };
    }
    art
}

fn through_windows(bytes: &[u8], part: Part) -> windows::core::Result<Result<Art, String>> {
    // SAFETY: `bytes` outlives every object made of it here, and each call is
    // given sizes and buffers of its own.
    unsafe {
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let stream = factory.CreateStream()?;
        stream.InitializeFromMemory(bytes)?;
        let decoder = factory.CreateDecoderFromStream(
            &stream,
            std::ptr::null(),
            WICDecodeMetadataCacheOnDemand,
        )?;
        let frame = decoder.GetFrame(0)?;
        let (mut width, mut height) = (0, 0);
        frame.GetSize(&mut width, &mut height)?;
        if width == 0 || height == 0 || width.max(height) > LONGEST_SIDE {
            return Ok(Err(format!(
                "{width} x {height}, over {LONGEST_SIDE} a side"
            )));
        }
        let plain = factory.CreateFormatConverter()?;
        plain.Initialize(
            &frame,
            &GUID_WICPixelFormat24bppRGB,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )?;
        let cut = factory.CreateBitmapClipper()?;
        let of = |share: f32, side: u32| ((share * side as f32).round() as u32).min(side - 1);
        let (x, y) = (of(part.left, width), of(part.top, height));
        // Its height is the width's share of the picture's, whatever shape that has.
        let long = |from: u32, side: u32| {
            ((part.width * side as f32).round() as u32).clamp(1, side - from)
        };
        let (width, height) = (long(x, width), long(y, height));
        cut.Initialize(
            &plain,
            &WICRect {
                X: x as i32,
                Y: y as i32,
                Width: width as i32,
                Height: height as i32,
            },
        )?;
        let large = fitted(&factory, &cut, (width, height), LARGE)?;
        let (width, height) = (large.width as u32, large.height as u32);
        // The small one of the large one: the file is decoded once.
        let again = factory.CreateBitmapFromMemory(
            width,
            height,
            &GUID_WICPixelFormat24bppRGB,
            width * 3,
            large.pixels.as_flattened(),
        )?;
        let small = fitted(&factory, &again, (width, height), SMALL)?;
        Ok(Ok(Art {
            large,
            small: Some(small),
            from_file: true,
        }))
    }
}

/// `source`, `width` x `height`, made to fit in `most` if it is larger.
///
/// # Safety
/// `source` must be of 24-bit RGB and of that size.
unsafe fn fitted(
    factory: &IWICImagingFactory,
    source: &IWICBitmapSource,
    (width, height): (u32, u32),
    most: (usize, usize),
) -> windows::core::Result<Picture> {
    let k = (most.0 as f32 / width as f32)
        .min(most.1 as f32 / height as f32)
        .min(1.0);
    let side = |v: u32| ((v as f32 * k).round() as u32).max(1);
    let (width, height) = (side(width), side(height));
    let mut pixels = vec![[0u8; 3]; (width * height) as usize];
    // SAFETY: the buffer is as many rows of `width * 3` bytes as are asked for.
    unsafe {
        let scaler = factory.CreateBitmapScaler()?;
        scaler.Initialize(source, width, height, WICBitmapInterpolationModeFant)?;
        scaler.CopyPixels(std::ptr::null(), width * 3, pixels.as_flattened_mut())?;
    }
    Ok(Picture {
        width: width as usize,
        height: height as usize,
        pixels,
    })
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// A made-up picture as a file of the kind `container`, by Windows' own encoder.
    pub(in crate::settings) fn made_up(
        container: &windows::core::GUID,
        width: u32,
        height: u32,
    ) -> Vec<u8> {
        use windows::Win32::System::Com::StructuredStorage::CreateStreamOnHGlobal;
        use windows::Win32::System::Com::{STATFLAG_NONAME, STREAM_SEEK_SET};
        let pixels: Vec<u8> = (0..height)
            .flat_map(|y| {
                (0..width)
                    .flat_map(move |x| [(x * 200 / width) as u8, (y * 200 / height) as u8, 40])
            })
            .collect();
        // SAFETY: objects and buffers of this function's own.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let factory: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).unwrap();
            let stream = CreateStreamOnHGlobal(Default::default(), true).unwrap();
            let encoder = factory.CreateEncoder(container, std::ptr::null()).unwrap();
            encoder
                .Initialize(&stream, WICBitmapEncoderNoCache)
                .unwrap();
            let mut frame = None;
            encoder
                .CreateNewFrame(&mut frame, std::ptr::null_mut())
                .unwrap();
            let frame = frame.unwrap();
            frame.Initialize(None).unwrap();
            let source = factory
                .CreateBitmapFromMemory(
                    width,
                    height,
                    &GUID_WICPixelFormat24bppRGB,
                    width * 3,
                    &pixels,
                )
                .unwrap();
            frame.WriteSource(&source, std::ptr::null()).unwrap();
            frame.Commit().unwrap();
            encoder.Commit().unwrap();
            let mut about = Default::default();
            stream.Stat(&mut about, STATFLAG_NONAME).unwrap();
            stream.Seek(0, STREAM_SEEK_SET, None).unwrap();
            let mut bytes = vec![0u8; about.cbSize as usize];
            let mut read = 0;
            stream
                .Read(
                    bytes.as_mut_ptr().cast(),
                    bytes.len() as u32,
                    Some(&mut read),
                )
                .ok()
                .unwrap();
            assert_eq!(read as usize, bytes.len());
            bytes
        }
    }

    #[test]
    fn a_png_and_a_jpg_are_read_and_made_to_fit() {
        for container in [&GUID_ContainerFormatPng, &GUID_ContainerFormatJpeg] {
            let art = decode(&made_up(container, 1920, 1080), Part::WHOLE).unwrap();
            let small = art.small.as_ref().unwrap();
            assert_eq!(
                (art.large.width, art.large.height, small.width, small.height),
                (1600, 900, 640, 360)
            );
            for picture in [&art.large, small] {
                assert_eq!(picture.pixels.len(), picture.width * picture.height);
                // Red to the right, green downwards, and blue the same all over.
                let [r, g, b] = picture.pixels[picture.width - 1];
                assert!(r > 185 && g < 15 && (25..55).contains(&b), "{r} {g} {b}");
                let [r, g, _] = picture.pixels[picture.width * (picture.height - 1)];
                assert!(r < 15 && g > 185, "{r} {g}");
            }
            // A small one is kept as it is; one of another shape keeps it.
            let art = decode(&made_up(container, 300, 100), Part::WHOLE).unwrap();
            assert_eq!((art.large.width, art.large.height), (300, 100));
            let art = decode(&made_up(container, 1000, 2000), Part::WHOLE).unwrap();
            assert_eq!((art.large.width, art.large.height), (450, 900));
        }
    }

    #[test]
    fn a_part_of_it_is_that_part_and_stays_inside() {
        let whole = made_up(&GUID_ContainerFormatPng, 1920, 1080);
        let art = decode(
            &whole,
            Part {
                left: 0.5,
                top: 0.25,
                width: 0.5,
            },
        )
        .unwrap();
        assert_eq!((art.large.width, art.large.height), (960, 540));
        let [r, g, _] = art.large.pixels[0];
        assert!((98..103).contains(&r) && (48..53).contains(&g), "{r} {g}");
        // Past the sides: what there is of it.
        let art = decode(
            &whole,
            Part {
                left: 0.9,
                top: 1.5,
                width: 0.5,
            },
        )
        .unwrap();
        assert_eq!((art.large.width, art.large.height), (192, 1));
    }

    #[test]
    fn what_is_damaged_or_too_large_is_refused_and_nothing_panics() {
        assert!(decode(b"", Part::WHOLE).is_err());
        assert!(decode(b"GIF89a not one of these", Part::WHOLE).is_err());
        assert!(
            decode(&made_up(&GUID_ContainerFormatPng, 8200, 2), Part::WHOLE)
                .is_err_and(|e| e.contains("8200"))
        );
        for container in [&GUID_ContainerFormatPng, &GUID_ContainerFormatJpeg] {
            let whole = made_up(container, 64, 36);
            for cut in [8, 12, whole.len() / 4, whole.len() / 2] {
                let _ = decode(&whole[..cut], Part::WHOLE);
            }
            assert!(decode(&whole[..12], Part::WHOLE).is_err());
            for at in 0..whole.len().min(400) {
                let mut hurt = whole.clone();
                hurt[at] ^= 0x55;
                if let Ok(art) = decode(&hurt, Part::WHOLE) {
                    assert_eq!(art.large.pixels.len(), art.large.width * art.large.height);
                }
            }
        }
    }

    #[test]
    fn a_file_is_found_by_its_cards_name() {
        let folder =
            std::env::temp_dir().join(format!("wool-picture-files-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        assert_eq!(find(&folder, "one"), None);
        std::fs::write(folder.join("one.jpg"), b"x").unwrap();
        assert_eq!(find(&folder, "one"), Some(folder.join("one.jpg")));
        assert!(read(&folder.join("one.jpg"), Part::WHOLE).is_err());
        assert_eq!(find(&folder, "on"), None);
        // Too large by its size alone: nothing of it is read.
        let huge = std::fs::File::create(folder.join("two.png")).unwrap();
        huge.set_len(LARGEST_FILE + 1).unwrap();
        drop(huge);
        assert!(read(&folder.join("two.png"), Part::WHOLE).is_err_and(|e| e.contains("MB")));
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
