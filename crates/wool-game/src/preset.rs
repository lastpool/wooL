//! The title's graphics presets: which one its settings block was filled
//! from, and what its PS5 Pro preset changes against the Series X's.

/// Where the title keeps the key of the preset a settings block was loaded
/// from (u32; its loader stores the key it was asked for).
pub const KEY_AT: usize = 0x6F0;

/// The Series X preset's key and the PS5 Pro preset's, as the title's
/// presets file has them.
pub const SERIES_X: u32 = 0xBEEF_BABE;
pub const PS5_PRO: u32 = 0xCAFE_BABE;

/// A preset's name by its key; none for a key the presets file lacks.
pub fn name(key: u32) -> Option<&'static str> {
    Some(match key {
        0xDEAD_BEEF => "Series S",
        SERIES_X => "Series X",
        0xCAFE_D00D => "PS5",
        PS5_PRO => "PS5 Pro",
        0x7C3F_7B63 => "safe mode",
        _ => return None,
    })
}

/// Every value of the PS5 Pro preset that is not the Series X preset's:
/// the setting (`crate::settings`), the Series X's value and the PS5 Pro's.
pub const PS5_PRO_CHANGES: [(&str, f64, f64); 9] = [
    ("directional_shadow_quality", 2.0, 0.0),
    ("global_illumination_quality", 1.0, 2.0),
    ("local_shadow_quality", 2.0, 0.0),
    ("bvh_quality", 2.0, 3.0),
    ("motion_blur_scale", 1.0, 1.5),
    ("rt_directional_shadows", 0.0, 2.0),
    ("rt_local_shadows", 0.0, 2.0),
    ("rt_lod_light_shadows", 0.0, 1.0),
    ("shadow_alpha_shadow_quality", 1.0, 2.0),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{SETTINGS, Target};

    #[test]
    fn each_change_is_a_setting_that_names_both_values() {
        for (key, series_x, ps5_pro) in PS5_PRO_CHANGES {
            let s = SETTINGS.iter().find(|s| s.key == key).unwrap_or_else(|| panic!("no setting {key}"));
            assert!(matches!(s.target, Target::Field { .. }), "{key}");
            for v in [series_x, ps5_pro] {
                assert!(s.choices.iter().any(|c| c.value == v), "{key} has no choice of {v}");
            }
            assert_ne!(series_x, ps5_pro, "{key}");
        }
    }

    #[test]
    fn the_keys_are_told_apart() {
        assert_eq!(name(PS5_PRO), Some("PS5 Pro"));
        assert_eq!(name(SERIES_X), Some("Series X"));
        assert_eq!(name(0), None);
    }
}
