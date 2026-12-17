//! What this PC is: the card's memory (which console to be) and the pad
//! plugged in (which controls to use).

use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIFactory1};
use windows::Win32::UI::Input::XboxController::{XINPUT_STATE, XInputGetState};
use windows::Win32::UI::Input::{
    GetRawInputDeviceInfoW, GetRawInputDeviceList, RID_DEVICE_INFO, RIDI_DEVICEINFO, RIM_TYPEHID,
    RAWINPUTDEVICELIST,
};

/// A card with this much memory or more plays as the Series X (16 GB cards
/// report a little under 16); less, as the Series S.
const SERIES_X_GIB: f64 = 14.0;
/// Sony's USB vendor id: the DualShock 4 and the DualSense.
const SONY: u32 = 0x054C;

/// The memory of the largest hardware card, in bytes.
pub fn card_memory() -> Option<u64> {
    // SAFETY: plain DXGI calls; every returned interface is released on drop.
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
        let mut best = None::<u64>;
        let mut i = 0;
        while let Ok(adapter) = factory.EnumAdapters1(i) {
            i += 1;
            let Ok(desc) = adapter.GetDesc1() else { continue };
            if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
                continue;
            }
            let bytes = desc.DedicatedVideoMemory as u64;
            best = Some(best.map_or(bytes, |b| b.max(bytes)));
        }
        best
    }
}

/// `series-x` or `series-s` for a card of `bytes`.
pub fn console_for(bytes: Option<u64>) -> &'static str {
    match bytes {
        Some(b) if b as f64 / (1u64 << 30) as f64 >= SERIES_X_GIB => "series-x",
        Some(_) => "series-s",
        None => "series-x",
    }
}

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
    fn a_sixteen_gigabyte_card_is_a_series_x() {
        assert_eq!(console_for(Some(16_376 << 20)), "series-x");
        assert_eq!(console_for(Some(12 << 30)), "series-s");
        assert_eq!(console_for(Some(8 << 30)), "series-s");
        assert_eq!(console_for(None), "series-x");
    }
}
