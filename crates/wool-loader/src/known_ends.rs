//! Places where the title ends itself, with what is known of why and what
//! the player can do about it: section 3 of `docs/troubleshooting-and-crashes.md`,
//! so that the crash report can say it beside the address.

use crate::hooks::{BUILD_1_0_2_1, WATCHDOG_TRAP};

/// One such place.
pub(crate) struct KnownEnd {
    /// Where in the title: `title+rva`, as the crash report's first line has it.
    pub rvas: &'static [usize],
    /// Only where the frame before it is here (`title+rva`), for a place that
    /// is reached from many.
    pub from: Option<usize>,
    pub cause: &'static str,
    pub what_helps: &'static str,
}

/// Where a request of a character's motion is ended: reached from 37 places.
pub(crate) const ENDED_REQUEST: usize = 0x2f1edf;

/// Those of 1.0.2.1, one for each heading of the paper's section 3. A test
/// holds the two to the same addresses.
const KNOWN_ENDS: &[KnownEnd] = &[
    KnownEnd {
        rvas: &[0x3e42541],
        from: None,
        cause: "the game folder has no data\\ttdb\\graphics\\ttdb_graphics.ttpf (34,411,776 bytes), so the title's lookup in the graphics texture database fails as it enters the world",
        what_helps: "restore that file from a complete game package, and check in the launcher that the complete game folder is chosen",
    },
    KnownEnd {
        rvas: &[0x247af2d],
        from: None,
        cause: "the title's check of its UI render-target pool, after `resolution` was set to an output size this build has no pool for",
        what_helps: "delete the `resolution` line from data\\7952987A\\settings.ini, or pick one of the sizes the F1 menu lists",
    },
    KnownEnd {
        rvas: &[0x2473e88],
        from: None,
        cause: "the title's render-target alias pool is full: the render targets it needs at one step (rax) are more than the pool holds (rcx)",
        what_helps: "lower the render size (`upscaler_mode = quality` or `balanced`), or set the [untested] quality options in settings.ini back to `default`",
    },
    KnownEnd {
        rvas: &[0x2219650],
        from: None,
        cause: "when rdx and rdi are 0x882000: the Series S profile has no room for native 1920x1080 (`upscaler_mode = native`)",
        what_helps: "set `upscaler_mode` to `quality` or `performance`, or play as the Xbox Series X",
    },
    KnownEnd {
        rvas: &[0x2237178, 0x2237320],
        from: None,
        cause: "the title could not mount its packages: appdata0.rpf is missing, damaged or renamed, or game_scarlett_master.exe is not in the folder of the .rpf files",
        what_helps: "keep game_scarlett_master.exe in the same folder as appdata0.rpf and the other .rpf files, then choose the game folder again in the launcher",
    },
    KnownEnd {
        rvas: &[0x1ce6e13, 0x29defb1],
        from: None,
        cause: "an .rpf file of the game is cut short or filled with zeros (an interrupted copy or extraction can leave one at its full size)",
        what_helps: "check the game's files again and copy the damaged .rpf files anew from your backup",
    },
    KnownEnd {
        rvas: &[0x4dcbc9d],
        from: None,
        cause: "the title could not set up the default playback device, went on without an audio output, and one of its audio command buffers filled",
        what_helps: "set Spatial sound on the playback device once (Windows Settings, System, Sound, the device), then start again; say so in a report if the log has `hook: audio mix unlock` with `not patched`",
    },
    KnownEnd {
        rvas: &[0x2279daa],
        from: None,
        cause: "the title's own streaming deadlock check: it was paused for a scripted prestream while its stream pool was full, which happens when the pool's budget is far below what the title is sized for (6 GB and 8 GB cards)",
        what_helps: "on 6 GB and 8 GB cards play as the Xbox Series S and lower Texture detail in the F1 menu",
    },
    KnownEnd {
        rvas: &[ENDED_REQUEST],
        from: Some(0x4a63d7f),
        cause: "most likely a mistake of the title's own: a character's motion went on using a request after the list it was in had moved (wooL corrects this by itself; `kept request fix` in the report says whether it was on)",
        what_helps: "start again. If the fix was on, please send this report (you may be asked for its memory.txt too, which can show what was missed)",
    },
    KnownEnd {
        rvas: &[0x2215c35, WATCHDOG_TRAP],
        from: None,
        cause: "the title's 30-second watchdog ended the run because its main loop stood still (usually pipelines compiling for the first time, or a slow disk)",
        what_helps: "start again: the pipelines made so far are kept. The report of the hang, ten seconds before this one, shows what stood still; WOOL_TITLE_WATCHDOG=0 tells the watchdog to quit",
    },
];

/// What is known of an end at `rva` in the module `name`: `None` for another
/// than the title's copy (whose name carries its build), another build, or a
/// place not in [`KNOWN_ENDS`]. `came_from` says whether the frame before is at
/// a place in the title. Allocates nothing: a crash report asks.
pub(crate) fn at(name: &str, rva: usize, came_from: impl Fn(usize) -> bool) -> Option<&'static KnownEnd> {
    let same = |from: usize, part: &str| name.get(from..from + part.len()).is_some_and(|p| p.eq_ignore_ascii_case(part));
    let (before, build, after) = ("wool-image-", BUILD_1_0_2_1, ".dll");
    let title = name.len() == before.len() + build.len() + after.len()
        && same(0, before)
        && same(before.len(), build)
        && same(before.len() + build.len(), after);
    KNOWN_ENDS.iter().find(|end| title && end.rvas.contains(&rva) && end.from.is_none_or(&came_from))
}

#[cfg(test)]
mod tests {
    use super::*;

    const IMAGE: &str = "wool-image-b99f876b74d4a77f.dll";

    fn never(_: usize) -> bool {
        false
    }

    /// 37 places in the title end a request, and only one of them is part 19's.
    #[test]
    fn the_ended_request_has_a_cause_only_from_the_one_place_and_a_likely_one() {
        assert!(at(IMAGE, ENDED_REQUEST, never).is_none());
        let end = at(IMAGE, ENDED_REQUEST, |from| from == 0x4a63d7f).unwrap();
        assert!(end.cause.starts_with("most likely "));
    }

    #[test]
    fn a_known_end_is_found_by_the_title_image_and_address() {
        assert!(at(IMAGE, 0x2279daa, never).expect("the streaming deadlock check").cause.contains("streaming deadlock check"));
        // Both addresses of one heading give the same entry.
        assert!(std::ptr::eq(at(IMAGE, 0x1ce6e13, never).unwrap(), at(IMAGE, 0x29defb1, never).unwrap()));
        // Windows hands the file name back as the disk has it.
        assert!(at("WOOL-IMAGE-B99F876B74D4A77F.DLL", WATCHDOG_TRAP, never).is_some());
    }

    #[test]
    fn another_module_build_or_address_is_not_known() {
        for name in ["wool.exe", "ntdll.dll", "wool-image-0000000000000000.dll", "wool-image-b99f876b74d4a77f.dll.bak", ""] {
            assert!(at(name, 0x2279daa, never).is_none(), "{name}");
        }
        assert!(at(IMAGE, 0x2279dab, never).is_none() && at(IMAGE, 0, never).is_none());
    }

    #[test]
    fn every_entry_says_a_cause_and_what_helps_and_fits_its_line() {
        for end in KNOWN_ENDS {
            assert!(!end.rvas.is_empty() && !end.cause.is_empty() && !end.what_helps.is_empty());
            assert!(end.cause.len() < 900 && end.what_helps.len() < 900);
        }
    }

    /// The addresses in the headings of section 3 of the troubleshooting
    /// page (`### `+0x3e42541` — ...`, with `or` between two).
    fn documented() -> Vec<usize> {
        let page = include_str!("../../../docs/troubleshooting-and-crashes.md");
        let mut rvas = Vec::new();
        for heading in page.lines().filter(|l| l.starts_with("### `+0x")) {
            let title = heading.split('\u{2014}').next().unwrap();
            for part in title.split('`').filter_map(|p| p.strip_prefix("+0x")) {
                rvas.push(usize::from_str_radix(part, 16).expect(heading));
            }
        }
        rvas
    }

    #[test]
    fn the_table_and_the_troubleshooting_page_name_the_same_addresses() {
        let mut documented = documented();
        let mut known: Vec<usize> = KNOWN_ENDS
            .iter()
            .flat_map(|end| end.rvas.iter().copied())
            .collect();
        documented.sort_unstable();
        known.sort_unstable();
        assert!(
            documented.len() >= 12,
            "the page's headings were not read: {documented:x?}"
        );
        assert_eq!(
            known, documented,
            "an address is in KNOWN_ENDS or in docs/troubleshooting-and-crashes.md (section 3) but not in both"
        );
    }
}
