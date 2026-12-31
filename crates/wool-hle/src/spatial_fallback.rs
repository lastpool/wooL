//! Diagnostic and fallback detour for the title's spatial audio endpoint
//! initializer (`wool_game::hooks::SpatialAudioInit`, `0x1E7_F580` on 1.0.2.1).
//!
//! On setups where the default playback device is a virtual audio router (such
//! as SteelSeries GG Sonar, #2451) or rejects `ISpatialAudioClient` (#3044),
//! the title's initializer returns 0, leaving `manager+0x52C == 0` and running
//! completely silent.
//!
//! Try the original initializer first. On failure, check which endpoints can
//! enumerate spatial formats and let the title select the actual format.
//! Retry the selected endpoint in stereo, then try other active outputs in
//! form-factor order. A failed stereo retry restores the original flag.
//!
//! Adapted from upstream v1.3.0 (#3179 and #3794).
//!
//! Before that the flag `headphones` is put right for 5.1 speakers ([`told`]). The title sets it when
//! any active output is headphones or a headset, not only the one it plays on: on a PC with a headset
//! plugged in and the sound on an HDMI receiver it says headphones. The flag is read in one place
//! only, with the channels of the selected output's mix format:
//!
//! | channels | headphones 1 | headphones 0 |
//! |---|---|---|
//! | 2 | stereo | stereo |
//! | 6 | stereo | 5.1 (the title's own mix of six) |
//! | 7 and more | 7.1.4 | 7.1.4 |
//!
//! So only a 5.1 output is the worse for it, and only there it is changed. The title calls here at the
//! start, when its sound data is loaded, and whenever the default output, its state or its speaker
//! setup changes; each call looks anew.

use std::cmp::Reverse;
use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Signature of the title's spatial audio initializer (`0x1E7_F580` on 1.0.2.1).
///
/// Register layout verified from disassembly:
/// - `rcx`: `this`
/// - `rdx`: `IMMDevice*`
/// - `r8d`: `headphones` flag (`0` or `1`)
/// - `r9d`: `device_changed` flag (`0` or `1`)
/// - `[rsp+0x28]`: `config` pointer
/// - `eax`: `1` on success, `0` on failure
type SpatialInitFn =
    unsafe extern "system" fn(*mut c_void, *mut c_void, u32, u32, *const c_void) -> u32;

static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
static FORCE_STEREO_ADDR: AtomicUsize = AtomicUsize::new(0);

/// Installs the detour for [`wool_game::hooks::SpatialAudioInit`] before any
/// title thread runs.
///
/// # Safety
/// `base` is the mapped title image matching `spec`, and no title thread is
/// running yet.
pub unsafe fn install(
    base: usize,
    spec: &wool_game::hooks::SpatialAudioInit,
) -> Result<(), wool_loader::DetourError> {
    FORCE_STEREO_ADDR.store(base + spec.force_stereo_rva, Ordering::Release);
    // SAFETY: caller guarantees `base` matches `spec` and no title code runs yet.
    unsafe {
        wool_loader::detour(
            base + spec.init.rva,
            spec.init.entry,
            spec.init.rip_relative,
            hook_spatial_init as *const () as usize,
            &ORIGINAL,
        )
    }
}

/// Summary of an active render endpoint used by the pure candidate selector.
#[derive(Debug, Clone, PartialEq, Eq)]
struct CandidateInfo {
    /// Index in the list of successfully retrieved devices.
    index: usize,
    /// Endpoint ID (`IMMDevice::GetId`), if readable.
    id: Option<String>,
    /// Friendly name (`PKEY_Device_FriendlyName`), if readable.
    friendly_name: Option<String>,
    /// `EndpointFormFactor` (`PKEY_AudioEndpoint_FormFactor`), if readable.
    form_factor: Option<u32>,
    /// Whether `Activate(ISpatialAudioClient)` and format enumeration succeeded.
    spatial_ok: bool,
    /// Number of formats returned by `IAudioFormatEnumerator::GetCount`.
    format_count: u32,
}

/// Priority tier for Windows `EndpointFormFactor` values.
///
/// Lower values are preferred:
/// - `0`: `Headphones` (3), `Headset` (5)
/// - `1`: `Speakers` (1)
/// - `2`: Other known physical outputs (`LineLevel` 2, `Handset` 6,
///   `UnknownDigitalPassthrough` 7, `SPDIF` 8, `DigitalAudioDisplayDevice` 9)
/// - `3`: `RemoteNetworkDevice` (0), `UnknownFormFactor` (10), unreadable, or
///   virtual endpoints
fn form_factor_rank(form_factor: Option<u32>) -> u8 {
    match form_factor {
        Some(3 | 5) => 0,
        Some(1) => 1,
        Some(2 | 6 | 7 | 8 | 9) => 2,
        _ => 3,
    }
}

/// Maps `EndpointFormFactor` to the title's `headphones` argument (`r8d`),
/// preserving `original_headphones` when the form factor is unknown/unreadable.
fn headphones_flag_for_form_factor(form_factor: Option<u32>, original_headphones: u32) -> u32 {
    match form_factor {
        Some(3 | 5) => 1,
        Some(1 | 2 | 7 | 8 | 9) => 0,
        _ => original_headphones,
    }
}

/// Filters and orders active render endpoint candidates for spatial fallback.
///
/// Skips:
/// - the already-failed selected endpoint ID (if known)
/// - any endpoint that failed `ISpatialAudioClient` activation or reported 0
///   supported audio object formats
///
/// Orders viable endpoints by:
/// 1. Physical form factor tier (`Headphones`/`Headset` -> `Speakers` ->
///    other physical outputs -> `UnknownFormFactor`/virtual)
/// 2. Higher supported spatial format count first
/// 3. Original enumeration index as a deterministic tie-breaker
fn rank_fallback_candidates(candidates: &[CandidateInfo], failed_id: Option<&str>) -> Vec<usize> {
    let mut viable: Vec<&CandidateInfo> = candidates
        .iter()
        .filter(|c| c.spatial_ok && c.format_count > 0)
        .filter(|c| match (failed_id, c.id.as_deref()) {
            (Some(bad), Some(id)) => !id.eq_ignore_ascii_case(bad),
            _ => true,
        })
        .collect();
    viable.sort_by_key(|c| {
        (
            form_factor_rank(c.form_factor),
            Reverse(c.format_count),
            c.index,
        )
    });
    viable.into_iter().map(|c| c.index).collect()
}

/// Temporarily sets `*force_stereo_ptr = 1` when it is currently `0`, runs
/// `call`, and restores the previous byte if `call` fails (`ret & 0xFF == 0`).
///
/// Returns `0` without calling `call` if `force_stereo_ptr` is null or already
/// non-zero.
///
/// # Safety
/// If non-null, `force_stereo_ptr` must point to a valid, writable `u8`.
unsafe fn retry_with_force_stereo<F>(force_stereo_ptr: *mut u8, call: F) -> u32
where
    F: FnOnce() -> u32,
{
    if force_stereo_ptr.is_null() {
        return 0;
    }
    // SAFETY: caller guarantees `force_stereo_ptr` is valid and writable.
    let prev = unsafe { force_stereo_ptr.read_volatile() };
    if prev != 0 {
        return 0;
    }
    // SAFETY: as above.
    unsafe { force_stereo_ptr.write_volatile(1) };
    let ret = call();
    if ret & 0xFF == 0 {
        // SAFETY: as above.
        unsafe { force_stereo_ptr.write_volatile(prev) };
    }
    ret
}

/// What Windows says of the selected output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Output {
    /// Of the shared mix format, which the title reads the same way.
    channels: u16,
    /// Its speakers (`dwChannelMask`), 0 where the format does not name them.
    speakers: u32,
    form_factor: Option<u32>,
    /// A spatial format is on for it (Windows Sonic, Dolby Atmos, DTS).
    spatial_format: bool,
}

/// Front left and right, centre, bass, and two at the back or at the sides.
const SPEAKERS_5_1: [u32; 2] = [0x3F, 0x60F];

fn is_5_1(channels: u16, speakers: u32) -> bool {
    channels == 6 && SPEAKERS_5_1.contains(&speakers)
}

/// The flag `headphones` for the title: 0 in place of its own where the selected output is known to
/// be 5.1 speakers and no spatial format is on for it, else its own as it came.
fn told(headphones: u32, output: Option<Output>) -> u32 {
    match output {
        Some(o)
            if is_5_1(o.channels, o.speakers)
                && !o.spatial_format
                && logged_flag(headphones_flag_for_form_factor(o.form_factor, headphones)) == 0 =>
        {
            headphones & !0xFF
        }
        _ => headphones,
    }
}

/// The channels and the speakers a `WAVEFORMATEX` names.
///
/// # Safety
/// `format` points to a whole one, with the `cbSize` bytes it says come after it.
unsafe fn channels_of(format: *const u8) -> (u16, u32) {
    // SAFETY: the caller's; the fields are not aligned.
    unsafe {
        let word = |at: usize| format.add(at).cast::<u16>().read_unaligned();
        let extensible = word(0) == 0xFFFE && word(16) >= 22;
        let speakers = if extensible { format.add(20).cast::<u32>().read_unaligned() } else { 0 };
        (word(2), speakers)
    }
}

// Only the low byte of each flag is meaningful to diagnostics. Leave the
// full register values untouched when forwarding calls to the title.
fn logged_flag(raw: u32) -> u8 {
    raw as u8
}

unsafe extern "system" fn hook_spatial_init(
    this: *mut c_void,
    device: *mut c_void,
    headphones: u32,
    device_changed: u32,
    config: *const c_void,
) -> u32 {
    let orig_addr = ORIGINAL.load(Ordering::Acquire);
    if orig_addr == 0 {
        return 0;
    }
    // SAFETY: `ORIGINAL` holds the trampoline created by `wool_loader::detour`
    // for `SpatialInitFn`.
    let orig: SpatialInitFn = unsafe { std::mem::transmute(orig_addr) };

    let started = std::time::Instant::now();
    #[cfg(windows)]
    let output = if logged_flag(headphones) != 0 {
        // SAFETY: the title's own IMMDevice (or null), live during this call.
        std::panic::catch_unwind(|| unsafe { win_probe::output(device) }).unwrap_or(None)
    } else {
        None
    };
    #[cfg(not(windows))]
    let output = None;
    let flag = told(headphones, output);
    if let Some(o) = output {
        tracing::info!(
            channels = o.channels,
            speakers = format_args!("{:#x}", o.speakers),
            form_factor = ?o.form_factor,
            spatial_format = o.spatial_format,
            told_headphones = logged_flag(flag),
            "audio: one of the active outputs is headphones, so the title takes the selected one for headphones too; what Windows says of it"
        );
    }
    // SAFETY: the title's own arguments, but for the flag that may have been put right.
    let mut ret = unsafe { orig(this, device, flag, device_changed, config) };
    if ret & 0xFF == 0 && flag != headphones {
        tracing::warn!("audio: the title could not set up 5.1 on the selected endpoint; as it was before");
        // SAFETY: the title's exact arguments.
        ret = unsafe { orig(this, device, headphones, device_changed, config) };
    }
    if ret & 0xFF != 0 {
        // Said each time (the start, and each change of playback device): a
        // report of missing sounds otherwise cannot tell this path from the
        // fallback below (#3794).
        tracing::info!(
            headphones = logged_flag(headphones),
            device_changed = logged_flag(device_changed),
            init_us = started.elapsed().as_micros() as u64,
            "audio: the title set up its spatial output on the selected endpoint (no fallback)"
        );
        return ret;
    }

    // Failure path: guard against any panic unwinding across the FFI boundary.
    #[cfg(windows)]
    {
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            // SAFETY: inside the title's audio init call with valid arguments.
            unsafe { recover_spatial_init(orig, this, device, headphones, device_changed, config, started) }
        })) {
            Ok(recovered) => recovered,
            Err(_) => {
                tracing::warn!("audio: panic during spatial audio fallback recovery");
                0
            }
        }
    }
    #[cfg(not(windows))]
    {
        0
    }
}

/// Outcome of the read-only `ISpatialAudioClient` diagnostic probe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SpatialStep {
    ActivateFailed(u32),
    EnumeratorFailed(u32),
    GetCountFailed(u32),
    EmptyFormats,
    FormatsAvailable { format_count: u32 },
}

impl SpatialStep {
    /// Returns `(failing_step, optional_hresult, spatial_format_count)`.
    /// A successful probe cannot identify which later step failed in the title.
    fn summary(&self) -> (&'static str, Option<u32>, u32) {
        match *self {
            Self::ActivateFailed(hr) => ("Activate(ISpatialAudioClient)", Some(hr), 0),
            Self::EnumeratorFailed(hr) => ("GetSupportedAudioObjectFormatEnumerator", Some(hr), 0),
            Self::GetCountFailed(hr) => ("IAudioFormatEnumerator::GetCount", Some(hr), 0),
            Self::EmptyFormats => ("IAudioFormatEnumerator::GetCount(0)", None, 0),
            Self::FormatsAvailable { format_count } => (
                "spatial formats available (exact initialization failure unavailable)",
                None,
                format_count,
            ),
        }
    }

    fn ready(&self) -> bool {
        matches!(self, Self::FormatsAvailable { format_count } if *format_count > 0)
    }

    fn format_count(&self) -> u32 {
        match *self {
            Self::FormatsAvailable { format_count } => format_count,
            _ => 0,
        }
    }
}

#[cfg(windows)]
mod win_probe {
    use std::ffi::c_void;
    use std::sync::atomic::Ordering;

    use windows::Win32::Foundation::PROPERTYKEY;
    use windows::Win32::Media::Audio::{
        DEVICE_STATE_ACTIVE, IAudioClient, IMMDevice, IMMDeviceEnumerator, ISpatialAudioClient,
        MMDeviceEnumerator, eRender,
    };
    use windows::Win32::System::Com::StructuredStorage::PropVariantClear;
    use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree, STGM_READ};
    use windows::Win32::System::Variant::{VT_LPWSTR, VT_UI4};
    use windows::core::{GUID, Interface};

    use super::{
        CandidateInfo, FORCE_STEREO_ADDR, Output, SpatialInitFn, SpatialStep, channels_of,
        headphones_flag_for_form_factor, is_5_1, rank_fallback_candidates, retry_with_force_stereo,
    };

    /// `PKEY_Device_FriendlyName`.
    const PKEY_DEVICE_FRIENDLY_NAME: PROPERTYKEY = PROPERTYKEY {
        fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
        pid: 14,
    };

    /// `PKEY_AudioEndpoint_FormFactor`.
    const PKEY_AUDIO_ENDPOINT_FORM_FACTOR: PROPERTYKEY = PROPERTYKEY {
        fmtid: GUID::from_u128(0x1da5d803_d492_4edd_8c23_e0c0ffee7f0e),
        pid: 0,
    };

    struct DeviceProbe {
        id: Option<String>,
        friendly_name: Option<String>,
        form_factor: Option<u32>,
        spatial: SpatialStep,
    }

    /// Probes an `IMMDevice` for diagnostics and spatial capability.
    ///
    /// # Safety
    /// `device` must be a valid COM `IMMDevice` interface pointer.
    unsafe fn probe_device(device: &IMMDevice) -> DeviceProbe {
        // SAFETY: valid COM interface; `GetId` allocates with CoTaskMemAlloc.
        let id = unsafe {
            device.GetId().ok().and_then(|pwstr| {
                if pwstr.is_null() {
                    return None;
                }
                let s = pwstr.to_string().ok();
                CoTaskMemFree(Some(pwstr.0 as *const c_void));
                s
            })
        };

        let mut friendly_name = None;
        let mut form_factor = None;
        // SAFETY: read-only property store; PROPVARIANTs cleared after reading.
        if let Ok(store) = unsafe { device.OpenPropertyStore(STGM_READ) } {
            if let Ok(mut val) = unsafe { store.GetValue(&PKEY_DEVICE_FRIENDLY_NAME) } {
                // SAFETY: `val` is an initialized PROPVARIANT returned by `GetValue`.
                unsafe {
                    let inner = &val.Anonymous.Anonymous;
                    if inner.vt == VT_LPWSTR && !inner.Anonymous.pwszVal.is_null() {
                        friendly_name = inner.Anonymous.pwszVal.to_string().ok();
                    }
                    let _ = PropVariantClear(&mut val);
                }
            }
            if let Ok(mut val) = unsafe { store.GetValue(&PKEY_AUDIO_ENDPOINT_FORM_FACTOR) } {
                // SAFETY: `val` is an initialized PROPVARIANT returned by `GetValue`.
                unsafe {
                    let inner = &val.Anonymous.Anonymous;
                    if inner.vt == VT_UI4 {
                        form_factor = Some(inner.Anonymous.ulVal);
                    }
                    let _ = PropVariantClear(&mut val);
                }
            }
        }

        // Only check that at least one format exists. The first format need
        // not be the one the title selects, especially on a stereo retry.
        // SAFETY: probing ISpatialAudioClient on the endpoint.
        let spatial = unsafe {
            match device.Activate::<ISpatialAudioClient>(CLSCTX_ALL, None) {
                Err(e) => SpatialStep::ActivateFailed(e.code().0 as u32),
                Ok(client) => match client.GetSupportedAudioObjectFormatEnumerator() {
                    Err(e) => SpatialStep::EnumeratorFailed(e.code().0 as u32),
                    Ok(enumerator) => match enumerator.GetCount() {
                        Err(e) => SpatialStep::GetCountFailed(e.code().0 as u32),
                        Ok(0) => SpatialStep::EmptyFormats,
                        Ok(format_count) => SpatialStep::FormatsAvailable { format_count },
                    },
                },
            }
        };

        DeviceProbe {
            id,
            friendly_name,
            form_factor,
            spatial,
        }
    }

    /// What the selected output is; the last two are asked of 5.1 only, where they matter. `None`
    /// where Windows does not say.
    ///
    /// # Safety
    /// `device` is null or a live `IMMDevice`.
    pub(super) unsafe fn output(device: *mut c_void) -> Option<Output> {
        // SAFETY: the caller's; borrowed for this call only.
        let device = unsafe { IMMDevice::from_raw_borrowed(&device) }?;
        // SAFETY: a live device. The format is a whole one of Windows', let go after it is read.
        let (channels, speakers) = unsafe {
            let client = device.Activate::<IAudioClient>(CLSCTX_ALL, None).ok()?;
            let format = client.GetMixFormat().ok()?;
            if format.is_null() {
                return None;
            }
            let read = channels_of(format as *const u8);
            CoTaskMemFree(Some(format as *const c_void));
            read
        };
        if !is_5_1(channels, speakers) {
            return Some(Output { channels, speakers, form_factor: None, spatial_format: false });
        }
        // SAFETY: a live device. Without a spatial format on, Windows gives no dynamic objects.
        let (form_factor, dynamic) = unsafe {
            let client = device.Activate::<ISpatialAudioClient>(CLSCTX_ALL, None).ok()?;
            (probe_device(device).form_factor, client.GetMaxDynamicObjectCount().ok()?)
        };
        Some(Output { channels, speakers, form_factor, spatial_format: dynamic > 0 })
    }

    /// Diagnoses the failed selected endpoint and attempts recovery via
    /// force-stereo retry and active physical endpoint fallback.
    ///
    /// # Safety
    /// Called from `hook_spatial_init` with the title's live arguments.
    pub(super) unsafe fn recover_spatial_init(
        orig: SpatialInitFn,
        this: *mut c_void,
        device: *mut c_void,
        headphones: u32,
        device_changed: u32,
        config: *const c_void,
        started: std::time::Instant,
    ) -> u32 {
        let force_stereo_ptr = FORCE_STEREO_ADDR.load(Ordering::Acquire) as *mut u8;
        let mut failed_id: Option<String> = None;

        // SAFETY: the caller owns this IMMDevice for the duration of the call.
        if let Some(borrowed) = unsafe { IMMDevice::from_raw_borrowed(&device) } {
            let probe = unsafe { probe_device(borrowed) };
            let (failing_step, hr, fmt_count) = probe.spatial.summary();
            let hr_desc = match hr {
                Some(code) => format!("0x{code:08x}"),
                None => "unavailable".to_string(),
            };
            tracing::warn!(
                endpoint = probe.friendly_name.as_deref().unwrap_or("<unknown>"),
                endpoint_id = probe.id.as_deref().unwrap_or("<unknown>"),
                form_factor = ?probe.form_factor,
                failing_step,
                hresult = %hr_desc,
                spatial_formats = fmt_count,
                "audio: spatial init failed on selected endpoint"
            );

            // Same-device stereo retry if ISpatialAudioClient itself works.
            if probe.spatial.ready() {
                let ret = unsafe {
                    retry_with_force_stereo(force_stereo_ptr, || {
                        orig(this, device, headphones, device_changed, config)
                    })
                };
                if ret & 0xFF != 0 {
                    tracing::info!(
                        endpoint = probe.friendly_name.as_deref().unwrap_or("<unknown>"),
                        headphones = super::logged_flag(headphones),
                        device_changed = super::logged_flag(device_changed),
                        init_us = started.elapsed().as_micros() as u64,
                        "audio: recovered spatial audio on selected endpoint with force_stereo=1"
                    );
                    return ret;
                }
            }

            failed_id = probe.id;
        } else {
            tracing::warn!("audio: spatial init failed with null IMMDevice");
        }

        // Enumerate active render endpoints and try viable spatial fallbacks.
        let Ok(enumerator) = (unsafe {
            CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
        }) else {
            tracing::warn!("audio: spatial fallback could not create IMMDeviceEnumerator");
            return 0;
        };
        let Ok(collection) =
            (unsafe { enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) })
        else {
            tracing::warn!("audio: spatial fallback could not enumerate active render endpoints");
            return 0;
        };
        let count = unsafe { collection.GetCount() }.unwrap_or(0);
        if count == 0 {
            return 0;
        }

        let mut devices: Vec<IMMDevice> = Vec::with_capacity(count as usize);
        let mut candidates: Vec<CandidateInfo> = Vec::with_capacity(count as usize);
        for i in 0..count {
            let Ok(dev) = (unsafe { collection.Item(i) }) else {
                continue;
            };
            if dev.as_raw() == device {
                continue;
            }
            let probe = unsafe { probe_device(&dev) };
            let index = devices.len();
            candidates.push(CandidateInfo {
                index,
                id: probe.id,
                friendly_name: probe.friendly_name,
                form_factor: probe.form_factor,
                spatial_ok: probe.spatial.ready(),
                format_count: probe.spatial.format_count(),
            });
            devices.push(dev);
        }

        let order = rank_fallback_candidates(&candidates, failed_id.as_deref());
        for idx in order {
            let dev = &devices[idx];
            let info = &candidates[idx];
            let fallback_headphones = headphones_flag_for_form_factor(info.form_factor, headphones);
            let raw = dev.as_raw();
            // SAFETY: `dev` stays alive for the duration of `orig`; if the
            // title retains it, COM AddRef owns its reference.
            let ret = unsafe { orig(this, raw, fallback_headphones, device_changed, config) };
            if ret & 0xFF != 0 {
                tracing::info!(
                    endpoint = info.friendly_name.as_deref().unwrap_or("<unknown>"),
                    endpoint_id = info.id.as_deref().unwrap_or("<unknown>"),
                    form_factor = ?info.form_factor,
                    headphones = super::logged_flag(fallback_headphones),
                    device_changed = super::logged_flag(device_changed),
                    init_us = started.elapsed().as_micros() as u64,
                    "audio: recovered spatial audio using fallback endpoint"
                );
                return ret;
            }
            let stereo_ret = unsafe {
                retry_with_force_stereo(force_stereo_ptr, || {
                    orig(this, raw, fallback_headphones, device_changed, config)
                })
            };
            if stereo_ret & 0xFF != 0 {
                tracing::info!(
                    endpoint = info.friendly_name.as_deref().unwrap_or("<unknown>"),
                    endpoint_id = info.id.as_deref().unwrap_or("<unknown>"),
                    form_factor = ?info.form_factor,
                    headphones = super::logged_flag(fallback_headphones),
                    device_changed = super::logged_flag(device_changed),
                    init_us = started.elapsed().as_micros() as u64,
                    "audio: recovered spatial audio using fallback endpoint with force_stereo=1"
                );
                return stereo_ret;
            }
        }

        0
    }
}

#[cfg(windows)]
use win_probe::recover_spatial_init;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logs_only_the_flag_bytes_and_forwards_the_original_arguments() {
        const HEADPHONES: u32 = 2622041089;
        const CHANGED: u32 = 905682688;
        assert_eq!(logged_flag(HEADPHONES), 1);
        assert_eq!(logged_flag(CHANGED), 0);
        assert_eq!(logged_flag(CHANGED + 1), 1);

        unsafe extern "system" fn init(
            this: *mut c_void,
            device: *mut c_void,
            headphones: u32,
            changed: u32,
            config: *const c_void,
        ) -> u32 {
            // SAFETY: the test passes its own counter for the duration of the call.
            unsafe { *this.cast::<usize>() += 1 };
            if device.is_null()
                && headphones == HEADPHONES
                && changed == CHANGED
                && config.is_null()
            {
                0x101
            } else {
                1
            }
        }
        let mut calls = 0usize;
        let saved = ORIGINAL.swap(init as *const () as usize, Ordering::AcqRel);
        // SAFETY: the test initializer accepts a counter and null opaque arguments.
        let result = unsafe {
            hook_spatial_init(
                (&raw mut calls).cast(),
                std::ptr::null_mut(),
                HEADPHONES,
                CHANGED,
                std::ptr::null(),
            )
        };
        ORIGINAL.store(saved, Ordering::Release);
        assert_eq!(result, 0x101);
        assert_eq!(calls, 1);
    }

    fn output(channels: u16, speakers: u32, form_factor: Option<u32>) -> Option<Output> {
        Some(Output { channels, speakers, form_factor, spatial_format: false })
    }

    #[test]
    fn only_5_1_speakers_are_no_longer_told_as_headphones() {
        const RAW: u32 = 0x1234_5601;
        // An HDMI receiver, speakers, SPDIF; back or side speakers.
        for form_factor in [1, 2, 8, 9] {
            for speakers in SPEAKERS_5_1 {
                assert_eq!(told(RAW, output(6, speakers, Some(form_factor))), 0x1234_5600);
            }
        }
        // Stereo, 7.1, four, one: as it came, whatever the output is.
        for (channels, speakers) in [(2, 0x3), (8, 0x63F), (8, 0xFF), (4, 0x33), (1, 0x4), (12, 0x2D63F)] {
            for form_factor in [None, Some(1), Some(3), Some(9)] {
                assert_eq!(told(RAW, output(channels, speakers, form_factor)), RAW);
            }
        }
        // Headphones and headsets with six channels, outputs of no known kind, six channels that are
        // not 5.1 speakers (a studio interface), and nothing known at all.
        for form_factor in [None, Some(0), Some(3), Some(5), Some(6), Some(10)] {
            assert_eq!(told(RAW, output(6, 0x3F, form_factor)), RAW);
        }
        assert_eq!(told(RAW, output(6, 0, Some(1))), RAW);
        assert_eq!(told(RAW, None), RAW);
        // Windows Sonic or Atmos on it.
        let spatial = Output { spatial_format: true, ..output(6, 0x3F, Some(9)).unwrap() };
        assert_eq!(told(RAW, Some(spatial)), RAW);
        // The title's own 0 stays.
        assert_eq!(told(0x100, output(6, 0x3F, Some(9))), 0x100);
    }

    #[test]
    fn the_channels_are_read_from_either_form_of_the_format() {
        let mut format = [0u8; 40];
        format[..4].copy_from_slice(&[0xFE, 0xFF, 6, 0]);
        format[16] = 22;
        format[20..24].copy_from_slice(&0x60Fu32.to_le_bytes());
        // SAFETY: a whole format, as is each below.
        assert_eq!(unsafe { channels_of(format.as_ptr()) }, (6, 0x60F));
        format[16] = 0;
        assert_eq!(unsafe { channels_of(format.as_ptr()) }, (6, 0), "no speakers named");
        let float = [3u8, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        assert_eq!(unsafe { channels_of(float.as_ptr()) }, (2, 0));
    }

    fn cand(
        index: usize,
        id: &str,
        name: &str,
        form_factor: Option<u32>,
        spatial_ok: bool,
        format_count: u32,
    ) -> CandidateInfo {
        CandidateInfo {
            index,
            id: Some(id.to_string()),
            friendly_name: Some(name.to_string()),
            form_factor,
            spatial_ok,
            format_count,
        }
    }

    #[test]
    fn skips_failed_virtual_sonar_and_ranks_physical_endpoints_first() {
        let candidates = vec![
            // Default virtual Sonar endpoint that failed.
            cand(
                0,
                "{sonar-game}",
                "SteelSeries Sonar - Gaming",
                Some(10),
                true,
                4,
            ),
            // Broken virtual cable (no spatial support).
            cand(
                1,
                "{vb-cable}",
                "CABLE Input (VB-Audio)",
                Some(10),
                false,
                0,
            ),
            // Unknown virtual endpoint that supports spatial.
            cand(
                2,
                "{sonar-chat}",
                "SteelSeries Sonar - Chat",
                Some(10),
                true,
                8,
            ),
            // HDMI monitor audio.
            cand(
                3,
                "{hdmi}",
                "NVIDIA High Definition Audio",
                Some(9),
                true,
                4,
            ),
            // Desktop speakers.
            cand(
                4,
                "{speakers}",
                "Speakers (Realtek Audio)",
                Some(1),
                true,
                2,
            ),
            // Physical headset (highest priority).
            cand(
                5,
                "{headset}",
                "Headphones (Arctis Nova Pro)",
                Some(3),
                true,
                2,
            ),
            // Endpoint with 0 formats must be excluded.
            cand(6, "{empty}", "Empty Spatial", Some(5), true, 0),
        ];

        let order = rank_fallback_candidates(&candidates, Some("{SONAR-GAME}"));
        assert_eq!(order, vec![5, 4, 3, 2]);
    }

    #[test]
    fn ties_within_same_form_factor_prefer_higher_format_count_then_index() {
        let candidates = vec![
            cand(0, "{hp-a}", "Headphones A", Some(3), true, 2),
            cand(1, "{hp-b}", "Headset B", Some(5), true, 6),
            cand(2, "{hp-c}", "Headphones C", Some(3), true, 6),
        ];
        let order = rank_fallback_candidates(&candidates, None);
        assert_eq!(order, vec![1, 2, 0]);
    }

    #[test]
    fn headphones_flag_matches_form_factor_or_preserves_original() {
        assert_eq!(headphones_flag_for_form_factor(Some(3), 0), 1);
        assert_eq!(headphones_flag_for_form_factor(Some(5), 0), 1);
        assert_eq!(headphones_flag_for_form_factor(Some(1), 1), 0);
        assert_eq!(headphones_flag_for_form_factor(Some(9), 1), 0);
        assert_eq!(headphones_flag_for_form_factor(Some(10), 1), 1);
        assert_eq!(headphones_flag_for_form_factor(None, 0), 0);
        for form_factor in [None, Some(10)] {
            let raw = headphones_flag_for_form_factor(form_factor, 0x1234_5601);
            assert_eq!(raw, 0x1234_5601);
            assert_eq!(logged_flag(raw), 1);
        }
    }

    #[test]
    fn force_stereo_retry_restores_on_failure_and_keeps_on_success() {
        let mut flag: u8 = 0;

        // Failed retry must restore flag back to 0.
        let r_fail = unsafe {
            retry_with_force_stereo(&raw mut flag, || {
                assert_eq!(flag, 1);
                0x100
            })
        };
        assert_eq!(r_fail, 0x100);
        assert_eq!(flag, 0);

        // Successful retry returns non-zero and keeps flag at 1.
        let r_ok = unsafe {
            retry_with_force_stereo(&raw mut flag, || {
                assert_eq!(flag, 1);
                1
            })
        };
        assert_eq!(r_ok, 1);
        assert_eq!(flag, 1);

        // When flag is already non-zero, retry is skipped.
        let mut called = false;
        let r_skip = unsafe {
            retry_with_force_stereo(&mut flag, || {
                called = true;
                1
            })
        };
        assert_eq!(r_skip, 0);
        assert!(!called);
        assert_eq!(flag, 1);

        // Null pointer is a safe no-op.
        let r_null = unsafe { retry_with_force_stereo(std::ptr::null_mut(), || 1) };
        assert_eq!(r_null, 0);
    }

    #[test]
    fn probe_does_not_invent_a_hresult_for_a_later_failure() {
        assert_eq!(
            SpatialStep::ActivateFailed(0x8889_0008).summary(),
            ("Activate(ISpatialAudioClient)", Some(0x8889_0008), 0)
        );
        assert_eq!(
            SpatialStep::EmptyFormats.summary(),
            ("IAudioFormatEnumerator::GetCount(0)", None, 0)
        );
        let (step, hr, count) = SpatialStep::FormatsAvailable { format_count: 4 }.summary();
        assert_eq!(hr, None);
        assert_eq!(count, 4);
        assert!(step.contains("unavailable"));
        assert!(SpatialStep::FormatsAvailable { format_count: 4 }.ready());
        assert!(!SpatialStep::EmptyFormats.ready());
    }
}
