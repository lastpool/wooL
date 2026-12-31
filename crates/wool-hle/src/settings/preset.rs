//! The log's proof of the PS5 Pro profile: which preset the title's
//! settings block came from, the nine values that make it one, and which of
//! them the player's own settings take the place of.

use std::sync::atomic::{AtomicU64, Ordering};

use wool_game::preset::{KEY_AT, PS5_PRO, PS5_PRO_CHANGES, name};
use wool_game::settings::Kind;

use super::{Opt, get, read};
use crate::console::{Console, current};

/// The key last told of, past [`u32::MAX`] before the first.
static TOLD: AtomicU64 = AtomicU64::new(u64::MAX);

/// One of the nine: its name, the title's value and the preset's as text,
/// whether they are the same, and the player's value and where it is from.
struct Value {
    key: &'static str,
    title: String,
    preset: String,
    same: bool,
    player: Option<(String, String)>,
}

/// Before the layer's values go into `block`: tells which preset it holds,
/// at the first apply and whenever that changes. Only on the PS5 Pro
/// profile.
///
/// # Safety
/// As [`super::applying`].
pub(super) unsafe fn applying(block: *const u8, opts: &[Opt]) {
    if current() != Console::Ps5Pro {
        return;
    }
    // SAFETY: the caller's block; the key lies inside it.
    let key = unsafe { read(block, KEY_AT, Kind::U32) } as u32;
    if TOLD.swap(u64::from(key), Ordering::Relaxed) == u64::from(key) {
        return;
    }
    let values: Vec<Value> = PS5_PRO_CHANGES
        .iter()
        .filter_map(|&(setting, _, preset)| {
            let o = opts.iter().find(|o| o.def.key == setting)?;
            // SAFETY: the caller's block.
            let was = unsafe { get(block, o.def.target) }?;
            let player = o.written().map(|v| {
                let from = match (&o.env, o.def.env) {
                    (Some(_), Some(var)) => var.to_owned(),
                    _ => "F1 / settings.ini".to_owned(),
                };
                (o.number(v), from)
            });
            Some(Value {
                key: setting,
                title: o.number(was),
                preset: o.number(preset),
                same: (was - preset).abs() < 1e-4,
                player,
            })
        })
        .collect();
    for line in lines(key, &values) {
        println!("{line}");
    }
}

fn lines(key: u32, values: &[Value]) -> Vec<String> {
    let mut out = Vec::new();
    let list: Vec<String> = values.iter().map(|v| format!("{}={}", v.key, v.title)).collect();
    out.push(format!(
        "preset         the title's settings block is of preset {key:#010X} ({}): {}",
        name(key).unwrap_or("not a key of the presets file"),
        list.join(", ")
    ));
    let same = values.iter().filter(|v| v.same).count();
    let all = PS5_PRO_CHANGES.len();
    if key == PS5_PRO && same == all {
        out.push(format!("preset         PS5 Pro loaded: all {all} of its values are in"));
    } else {
        let other: Vec<String> =
            values.iter().filter(|v| !v.same).map(|v| format!("{} is {}, not {}", v.key, v.title, v.preset)).collect();
        out.push(format!(
            "preset         warning: not the PS5 Pro preset as it should be: {same} of its {all} values are in{}{}",
            if key == PS5_PRO { "" } else { ", and the key is another's" },
            if other.is_empty() { String::new() } else { format!(" ({})", other.join(", ")) }
        ));
    }
    let own: Vec<String> = values
        .iter()
        .filter_map(|v| {
            let (value, from) = v.player.as_ref()?;
            Some(format!("{} {value} (the preset's {}; {from})", v.key, v.preset))
        })
        .collect();
    out.push(if own.is_empty() {
        format!("preset         none of the {all} is set by the player: the run plays with the preset's")
    } else {
        format!("preset         the player's own value wins for {} of the {all}: {}", own.len(), own.join(", "))
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use wool_game::preset::SERIES_X;

    fn value(key: &'static str, title: &str, preset: &str, player: Option<(&str, &str)>) -> Value {
        Value {
            key,
            title: title.to_owned(),
            preset: preset.to_owned(),
            same: title == preset,
            player: player.map(|(v, f)| (v.to_owned(), f.to_owned())),
        }
    }

    fn nine(title_is_preset: bool) -> Vec<Value> {
        PS5_PRO_CHANGES
            .iter()
            .map(|&(k, x, p)| value(k, &if title_is_preset { p } else { x }.to_string(), &p.to_string(), None))
            .collect()
    }

    #[test]
    fn the_whole_preset_is_said_to_be_loaded() {
        let l = lines(PS5_PRO, &nine(true));
        assert!(l[0].contains("0xCAFEBABE (PS5 Pro)"), "{}", l[0]);
        assert!(l[0].contains("motion_blur_scale=1.5"), "{}", l[0]);
        assert!(l[1].contains("PS5 Pro loaded: all 9"), "{}", l[1]);
        assert!(l[2].contains("none of the 9"), "{}", l[2]);
    }

    #[test]
    fn another_preset_is_never_said_to_be_the_ps5_pro() {
        let l = lines(SERIES_X, &nine(false));
        assert!(l[1].contains("warning") && l[1].contains("0 of its 9") && l[1].contains("another's"), "{}", l[1]);
        let l = lines(PS5_PRO, &nine(false));
        assert!(l[1].contains("warning") && !l[1].contains("another's"), "{}", l[1]);
        // The values alone, under another key, are not it either.
        assert!(lines(SERIES_X, &nine(true))[1].contains("warning"));
        // Nor is a list with a setting missing.
        let mut eight = nine(true);
        eight.pop();
        assert!(lines(PS5_PRO, &eight)[1].contains("8 of its 9"));
    }

    #[test]
    fn the_players_values_are_named_with_where_they_come_from() {
        let mut v = nine(true);
        v[6].player = Some(("low".to_owned(), "F1 / settings.ini".to_owned()));
        let l = lines(PS5_PRO, &v);
        assert!(l[1].contains("PS5 Pro loaded"), "{}", l[1]);
        assert!(l[2].contains("wins for 1 of the 9: rt_local_shadows low (the preset's 2; F1 / settings.ini)"), "{}", l[2]);
    }
}
