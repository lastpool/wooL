//! What this PC is: the pad plugged in (which controls to use), and the
//! console `auto` plays as.

use windows::Win32::UI::Input::XboxController::{XINPUT_STATE, XInputGetState};
use windows::Win32::UI::Input::{
    GetRawInputDeviceInfoW, GetRawInputDeviceList, RID_DEVICE_INFO, RIDI_DEVICEINFO, RIM_TYPEHID,
    RAWINPUTDEVICELIST,
};

/// The console `auto` plays as, on every card: the Series S. The Series X
/// (High) and the PS5 Pro are the player's own choice.
pub const AUTO_CONSOLE: &str = "series-s";

/// The console a saved choice plays as: `auto` as [`AUTO_CONSOLE`], a
/// console the player chose as itself.
pub fn console(choice: &str) -> &str {
    if choice == "auto" { AUTO_CONSOLE } else { choice }
}

/// The card memory (MB) the PS5 Pro profile is warned about below: a card
/// sold with 16 GB says a little less than 16,384 (`wool_gpu::console`'s
/// `PS5_PRO_CARD_MB`).
const PS5_PRO_CARD_MB: u64 = 15_000;

/// Whether `console` is the PS5 Pro on a card (its memory in bytes, if
/// known) too small for it.
pub fn too_small(console: &str, card: Option<u64>) -> bool {
    console == "ps5-pro" && card.is_some_and(|bytes| bytes >> 20 < PS5_PRO_CARD_MB)
}

/// Sony's USB vendor id: the DualShock 4 and the DualSense.
const SONY: u32 = 0x054C;

/// The pad plugged in: `ps` (a Sony pad), `xbox` (an XInput pad) or `kbm`.
pub fn pad() -> &'static str {
    if sony_pad() {
        "ps"
    } else if xinput_pad() {
        "xbox"
    } else {
        "kbm"
    }
}

fn xinput_pad() -> bool {
    (0..4).any(|i| {
        let mut state = XINPUT_STATE::default();
        // SAFETY: `state` is ours for the call.
        unsafe { XInputGetState(i, &mut state) == 0 }
    })
}

/// A HID game pad or joystick of Sony's.
fn sony_pad() -> bool {
    let size = size_of::<RAWINPUTDEVICELIST>() as u32;
    let mut count = 0u32;
    // SAFETY: a count query, then a list of that many; the buffer outlives both.
    unsafe {
        if GetRawInputDeviceList(None, &mut count, size) == u32::MAX || count == 0 {
            return false;
        }
        let mut list = vec![RAWINPUTDEVICELIST::default(); count as usize + 4];
        count = list.len() as u32;
        let got = GetRawInputDeviceList(Some(list.as_mut_ptr()), &mut count, size);
        if got == u32::MAX {
            return false;
        }
        list.truncate(got as usize);
        list.iter().filter(|d| d.dwType == RIM_TYPEHID).any(|d| {
            let mut info = RID_DEVICE_INFO { cbSize: size_of::<RID_DEVICE_INFO>() as u32, ..Default::default() };
            let mut len = info.cbSize;
            let read = GetRawInputDeviceInfoW(
                Some(d.hDevice),
                RIDI_DEVICEINFO,
                Some(&mut info as *mut _ as *mut _),
                &mut len,
            );
            if read == u32::MAX || read == 0 {
                return false;
            }
            let hid = info.Anonymous.hid;
            // Generic desktop page, joystick (4) or game pad (5).
            hid.dwVendorId == SONY && hid.usUsagePage == 1 && matches!(hid.usUsage, 4 | 5)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_plays_as_the_series_s_and_a_chosen_console_stays() {
        assert_eq!(console("auto"), "series-s");
        assert_eq!(console("series-x"), "series-x");
        assert_eq!(console("series-s"), "series-s");
        assert_eq!(console("ps5-pro"), "ps5-pro");
    }

    #[test]
    fn only_the_ps5_pro_is_warned_about_and_only_on_a_small_card() {
        let mb = |n: u64| Some(n << 20);
        // A 16 GB card as the system says it, and a 12 GB one.
        assert!(!too_small("ps5-pro", mb(16_045)));
        assert!(too_small("ps5-pro", mb(11_994)));
        assert!(!too_small("series-x", mb(11_994)));
        assert!(!too_small("series-s", mb(8_000)));
        assert!(!too_small("ps5-pro", None), "a card not read is not called small");
    }

    #[test]
    fn a_fresh_install_plays_as_the_series_s() {
        assert_eq!(console(&crate::files::Settings::default().console), "series-s");
    }
}
