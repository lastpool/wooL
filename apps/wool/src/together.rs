//! Changes of the title's code that go in together or not at all.

/// Why changes that belong together are not in.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Refused {
    /// The title's code is as it was.
    Whole(String),
    /// Some went in and could not be taken back: the title must not start on it.
    Half(String),
}

impl Refused {
    /// A change left out is only said; one half in is an error.
    pub(crate) fn said(self, what: &str) -> anyhow::Result<()> {
        match self {
            Refused::Whole(why) => {
                tracing::warn!("{what}: {why}");
                Ok(())
            }
            Refused::Half(why) => anyhow::bail!("{what}: {why}"),
        }
    }
}

/// Whether the image at `base` has `bytes` at `rva`.
///
/// # Safety
/// `rva..rva + bytes.len()` lies in the image mapped at `base`.
pub(crate) unsafe fn has(base: usize, rva: usize, bytes: &[u8]) -> bool {
    // SAFETY: by contract.
    unsafe { std::slice::from_raw_parts((base + rva) as *const u8, bytes.len()) == bytes }
}

/// Looks at every place (its offset and the title's bytes) before the first is written, then has
/// `write` change each: it is given the place's number, its address and the title's bytes. Where a
/// write is refused, those before it are taken back.
///
/// # Safety
/// The places are whole instructions of the image mapped at `base`, of which no thread runs yet;
/// `write` changes no other bytes, and none at all where it fails.
pub(crate) unsafe fn put_in<const N: usize>(
    base: usize,
    places: [(usize, &[u8]); N],
    mut write: impl FnMut(usize, usize, &[u8]) -> Result<(), String>,
) -> Result<(), Refused> {
    for (rva, old) in places {
        // SAFETY: by contract.
        if !unsafe { has(base, rva, old) } {
            return Err(Refused::Whole(format!("title+{rva:#x} is other code")));
        }
    }
    for (i, (rva, old)) in places.into_iter().enumerate() {
        let Err(why) = write(i, base + rva, old) else { continue };
        for (rva, old) in places.into_iter().take(i).rev() {
            let at = base + rva;
            // SAFETY: by contract; written a moment ago by this thread.
            let now = unsafe { std::slice::from_raw_parts(at as *const u8, old.len()) }.to_vec();
            // SAFETY: as above, with the title's own instructions.
            if let Err(e) = unsafe { wool_loader::patch(at, &now, old) } {
                return Err(Refused::Half(format!("title+{rva:#x} not taken back: {e}, after {why}")));
            }
        }
        return Err(Refused::Whole(format!("title+{rva:#x} not patched: {why}")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLACES: [(usize, &[u8]); 3] = [(0, &[1, 2]), (4, &[5]), (6, &[7, 8])];

    #[test]
    fn nothing_is_written_unless_every_place_is_the_titles() {
        let mut code = [1u8, 2, 3, 4, 5, 6, 7, 8];
        let base = code.as_mut_ptr() as usize;
        for at in [0, 1, 4, 6, 7] {
            code[at] ^= 1;
            // SAFETY: reads the array.
            let refused = unsafe { put_in(base, PLACES, |_, _, _| panic!("written")) };
            assert!(matches!(refused, Err(Refused::Whole(_))), "{at}");
            code[at] ^= 1;
        }
    }

    #[test]
    fn a_refused_write_takes_back_those_before_it() {
        for refused in 0..=PLACES.len() {
            let mut code = [1u8, 2, 3, 4, 5, 6, 7, 8];
            let base = code.as_mut_ptr() as usize;
            // SAFETY: an array of this test's own.
            let done = unsafe {
                put_in(base, PLACES, |i, at, old| {
                    if i == refused {
                        return Err("no".to_owned());
                    }
                    wool_loader::patch(at, old, &vec![0xaa; old.len()]).map_err(|e| e.to_string())
                })
            };
            if refused == PLACES.len() {
                assert_eq!((done, code), (Ok(()), [0xaa, 0xaa, 3, 4, 0xaa, 6, 0xaa, 0xaa]));
            } else {
                assert!(matches!(done, Err(Refused::Whole(_))));
                assert_eq!(code, [1, 2, 3, 4, 5, 6, 7, 8]);
            }
        }
    }

    #[test]
    fn only_a_half_change_stops_the_start() {
        assert!(Refused::Whole("other code".into()).said("a test").is_ok());
        assert!(Refused::Half("not taken back".into()).said("a test").is_err());
    }
}
