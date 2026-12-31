//! What guards of single places in the title's code share: the comparison of
//! that code before any of it changes, the switch, and the one line each says
//! at the start.
//!
//! Adapted from engine v1.0.0's `title_code.rs` (GPL-3.0-or-later). Changed:
//! the build's hash is looked at here too, before anything else of the title.
//!
//! A guard that does not fit is left out and said, and the title starts: each
//! stands alone, and the title goes without it as it did before.

/// The title build the guards' offsets are of (BLAKE3).
const BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";

/// Code of the title: its offset in the image, and its bytes.
pub(crate) struct Site {
    pub at: usize,
    pub bytes: &'static [u8],
}

fn wanted(value: Option<&str>) -> bool {
    !matches!(
        value.map(str::trim).map(str::to_ascii_lowercase).as_deref(),
        Some("0" | "off" | "false" | "no")
    )
}

/// Puts a guard in with `place`, unless its switch says no or the title is
/// another build, and says in the log what came of it. `without` is what the
/// title does without it.
pub(crate) fn guard(
    switch: &str,
    what: &str,
    without: &str,
    blake3_hex: &str,
    place: impl FnOnce() -> Result<(), String>,
) {
    if !wanted(std::env::var(switch).ok().as_deref()) {
        tracing::info!("{what}: off ({switch}=0)");
        return;
    }
    let placed = if blake3_hex.eq_ignore_ascii_case(BUILD) {
        place()
    } else {
        Err("another build of the title".to_owned())
    };
    match placed {
        Ok(()) => tracing::info!("{what}: on ({switch}=0 turns it off)"),
        Err(why) => tracing::warn!("{what}: left out: {why}; {without}"),
    }
}

/// Compares all of `sites` with the image, before a guard writes to any.
///
/// # Safety
/// `base` is a mapped image that reaches past every site.
pub(crate) unsafe fn compare(base: usize, sites: &[&Site]) -> Result<(), String> {
    for site in sites {
        // SAFETY: inside the image, by the contract.
        let code =
            unsafe { std::slice::from_raw_parts((base + site.at) as *const u8, site.bytes.len()) };
        if code != site.bytes {
            return Err(format!("title+{:#x} is not the code this was written for", site.at));
        }
    }
    Ok(())
}

/// Memory laid out as the title's image, for the guards' tests: only the pages
/// that are written exist.
#[cfg(test)]
pub(crate) mod image {
    use super::Site;
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_EXECUTE_READWRITE, PAGE_NOACCESS, VirtualAlloc,
        VirtualFree,
    };

    /// Past every offset the guards name.
    const SIZE: usize = 0xb00_0000;

    pub(crate) struct Image {
        pub base: usize,
    }

    impl Image {
        pub fn new(sites: &[&Site]) -> Self {
            // SAFETY: addresses kept for this test alone.
            let base =
                unsafe { VirtualAlloc(std::ptr::null(), SIZE, MEM_RESERVE, PAGE_NOACCESS) } as usize;
            assert_ne!(base, 0);
            let image = Self { base };
            for site in sites {
                image.write(site.at, site.bytes);
            }
            image
        }

        /// The code of the title's own program, which `WOOL_TITLE_OPT_TEST_IMAGE`
        /// names; the file is only read. Its data are not here, so what of it
        /// needs them cannot run.
        pub fn of_the_title() -> Self {
            let path = std::env::var_os("WOOL_TITLE_OPT_TEST_IMAGE").expect("retail image path");
            let file = std::fs::read(path).expect("read retail image");
            assert_eq!(blake3::hash(&file).to_hex().as_str(), super::BUILD, "another build");
            let info = wool_pe::ImageInfo::parse(&file).expect("parse original image");
            let code = info.sections.iter().find(|s| s.name == ".text").expect("its code");
            let len = code.file_size.min(code.virtual_size) as usize;
            let image = Self::new(&[]);
            image.write(code.rva as usize, &file[code.file_offset as usize..][..len]);
            image
        }

        pub fn write(&self, at: usize, bytes: &[u8]) {
            assert!(at + bytes.len() <= SIZE);
            let to = self.base + at;
            // SAFETY: inside the addresses kept above; the pages of these bytes
            // are made first (again changes nothing).
            unsafe {
                let made = VirtualAlloc(
                    to as *const _,
                    bytes.len(),
                    MEM_COMMIT,
                    PAGE_EXECUTE_READWRITE,
                );
                assert!(!made.is_null());
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), to as *mut u8, bytes.len());
            }
        }

        /// Bytes that were written before.
        pub fn read(&self, at: usize, len: usize) -> Vec<u8> {
            // SAFETY: made in `write`.
            unsafe { std::slice::from_raw_parts((self.base + at) as *const u8, len) }.to_vec()
        }

        /// With any one byte of `sites` changed, `place` refuses and changes
        /// nothing at any of them. What `place` writes must lie in `sites`.
        pub fn refuses_other_code(
            &self,
            sites: &[&Site],
            place: unsafe fn(usize) -> Result<(), String>,
        ) {
            let all = || sites.iter().map(|s| self.read(s.at, s.bytes.len())).collect::<Vec<_>>();
            for site in sites {
                for at in site.at..site.at + site.bytes.len() {
                    let was = self.read(at, 1)[0];
                    self.write(at, &[was ^ 1]);
                    let before = all();
                    // SAFETY: the code of the test's own image, which nothing runs now.
                    let why = unsafe { place(self.base) }.expect_err("another build's code");
                    assert!(why.contains("not the code"), "+{at:#x}: {why}");
                    assert_eq!(all(), before, "+{at:#x}");
                    self.write(at, &[was]);
                }
            }
        }
    }

    impl Drop for Image {
        fn drop(&mut self) {
            // SAFETY: made in `new`, and nothing runs in it any more.
            unsafe { VirtualFree(self.base as *mut _, 0, MEM_RELEASE) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_no_leaves_a_guard_out() {
        for on in [None, Some(""), Some("1"), Some("on")] {
            assert!(wanted(on), "{on:?}");
        }
        for off in ["0", " 0 ", "off", " OFF ", "false", "no"] {
            assert!(!wanted(Some(off)), "{off}");
        }
    }

    #[test]
    fn another_build_is_never_touched() {
        // No switch of this name is set anywhere.
        let placed = |hash: &str| {
            let mut placed = false;
            guard("WOOL_TEST_GUARD_UNSET", "test guard", "nothing", hash, || {
                placed = true;
                Ok(())
            });
            placed
        };
        assert!(placed(BUILD) && placed(&BUILD.to_ascii_uppercase()));
        let other = BUILD.replace("93", "94");
        for hash in ["", &BUILD[..16], other.as_str()] {
            assert!(!placed(hash), "{hash:?}");
        }
    }
}
