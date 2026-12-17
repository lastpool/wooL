//! WDDM video-memory residency priorities (`ID3D12Device1::SetResidencyPriority`).
//!
//! By default every D3D12 heap and committed resource gets
//! `D3D12_RESIDENCY_PRIORITY_NORMAL`. On a card of 6 to 12 GiB with its
//! memory full, WDDM's video memory manager (`VidMm`) then weighs render
//! targets, depth buffers, frame generation surfaces and the card's buffer
//! heaps the same as cold streamed textures or staging buffers in the PC's
//! memory, and may page the hot ones out over PCIe, a stall each time.
//!
//! This module gives four tiers, all within D3D12's guaranteed range for
//! callers without privileges (`LOW`..=`HIGH`; `MAXIMUM` is not guaranteed
//! on all systems and is not used):
//!
//! - [`Priority::Critical`] (`D3D12_RESIDENCY_PRIORITY_HIGH`, `0xA001_0000`):
//!   committed render targets, depth textures and their colour twins, frame
//!   generation and sharpening surfaces, and the heaps of placed card buffers
//!   (`heaps::Kind::Card`).
//! - [`Priority::Elevated`] (`0x9000_0000`, between `NORMAL` and `HIGH`):
//!   committed textures shaders write (unordered access), card buffers
//!   shaders write, and card memory the CPU maps (`GPU_UPLOAD` / NVAPI CVV).
//! - *(WDDM's own `NORMAL`, `0x7800_0000`, left as it is)*: textures that
//!   are only read (streamed and sampled), so WDDM trims cold streamed
//!   textures before hot targets.
//! - [`Priority::Low`] (`D3D12_RESIDENCY_PRIORITY_LOW`, `0x5000_0000`):
//!   upload, read-back and shared buffers and heaps in the PC's memory.
//!
//! D3D12 takes a priority for a committed resource or for the
//! `ID3D12Heap` that holds placed ones, never for a placed resource.
//!
//! Only resource and heap creation calls it, once per made object, never a
//! draw: each call is one small call into the runtime after a creation that
//! costs far more (`priority_cost_on_hardware` measures both).
//!
//! Off by default, and then nothing here calls the runtime;
//! `WOOL_RESIDENCY_PRIORITY=1` (or `on`/`true`/`yes`) turns it on. From
//! upstream 1.3.0.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use windows::Win32::Foundation::{E_NOINTERFACE, E_NOTIMPL};
use windows::Win32::Graphics::Direct3D12::{
    D3D12_RESIDENCY_PRIORITY, D3D12_RESIDENCY_PRIORITY_HIGH, D3D12_RESIDENCY_PRIORITY_LOW,
    ID3D12Device, ID3D12Device1, ID3D12Heap, ID3D12Pageable, ID3D12Resource,
};
use windows::core::Interface;

/// Between `D3D12_RESIDENCY_PRIORITY_NORMAL` (`0x7800_0000`) and
/// `D3D12_RESIDENCY_PRIORITY_HIGH` (`0xA001_0000`).
const PRIORITY_ELEVATED: D3D12_RESIDENCY_PRIORITY =
    D3D12_RESIDENCY_PRIORITY(0x9000_0000_u32 as i32);

/// The tier of a committed resource or an `ID3D12Heap`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Priority {
    /// Render targets, depth buffers, frame generation and sharpening
    /// surfaces, and the card's buffer heaps (`D3D12_RESIDENCY_PRIORITY_HIGH`).
    Critical,
    /// Textures and card buffers shaders write, and card memory the CPU
    /// maps (above WDDM's `NORMAL`, below `Critical`).
    Elevated,
    /// Upload, read-back and shared memory in the PC's memory
    /// (`D3D12_RESIDENCY_PRIORITY_LOW`).
    Low,
}

impl Priority {
    #[inline]
    pub(crate) const fn raw(self) -> D3D12_RESIDENCY_PRIORITY {
        match self {
            Self::Critical => D3D12_RESIDENCY_PRIORITY_HIGH,
            Self::Elevated => PRIORITY_ELEVATED,
            Self::Low => D3D12_RESIDENCY_PRIORITY_LOW,
        }
    }

    #[inline]
    const fn bucket(self) -> usize {
        match self {
            Self::Critical => 0,
            Self::Elevated => 1,
            Self::Low => 2,
        }
    }
}

/// Priorities set, by tier (`[Critical, Elevated, Low]`), then calls that failed.
static COUNTS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

/// Cleared once if the runtime has no `ID3D12Device1` or no `SetResidencyPriority`.
static SUPPORTED: AtomicBool = AtomicBool::new(true);

/// Whether `WOOL_RESIDENCY_PRIORITY` (`value`) turns the priorities on:
/// `1`/`on`/`true`/`yes` (any case, spaces around ignored); unset, empty,
/// an off value or another value leaves them off.
#[cfg(test)]
fn flag_on(value: Option<&std::ffi::OsStr>) -> bool {
    crate::switches::of("WOOL_RESIDENCY_PRIORITY", value.and_then(|v| v.to_str()), false).on
}

/// Whether priorities are set (`WOOL_RESIDENCY_PRIORITY`, off by default).
/// Read once, and said.
#[inline]
pub(crate) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let switch = crate::switches::read("WOOL_RESIDENCY_PRIORITY", false);
        if switch.on {
            tracing::info!(
                "residency: priorities {}, the card's memory kept by priority, targets and depth first and staging last",
                switch.said("WOOL_RESIDENCY_PRIORITY")
            );
        } else {
            tracing::info!(
                "residency: priorities {}, WDDM's default for all",
                switch.said("WOOL_RESIDENCY_PRIORITY")
            );
        }
        switch.on
    })
}

/// The tier of a committed texture by its `D3D12_RESOURCE_FLAGS`, or `None`
/// to leave a texture only read (streamed, sampled) at WDDM's `NORMAL`.
///
/// `0x1` = `ALLOW_RENDER_TARGET`, `0x2` = `ALLOW_DEPTH_STENCIL`,
/// `0x4` = `ALLOW_UNORDERED_ACCESS`.
#[inline]
pub(crate) const fn for_texture_flags(flags: u32) -> Option<Priority> {
    const ALLOW_RENDER_TARGET: u32 = 1;
    const ALLOW_DEPTH_STENCIL: u32 = 2;
    const ALLOW_UNORDERED_ACCESS: u32 = 4;
    if flags & (ALLOW_RENDER_TARGET | ALLOW_DEPTH_STENCIL) != 0 {
        Some(Priority::Critical)
    } else if flags & ALLOW_UNORDERED_ACCESS != 0 {
        Some(Priority::Elevated)
    } else {
        None
    }
}

/// Sets the priority of a **committed** `ID3D12Resource`. Not for a placed
/// one: its heap's ([`set_heap`]) covers it.
pub(crate) fn set_resource(device: &ID3D12Device, resource: &ID3D12Resource, priority: Priority) {
    if !enabled() || !SUPPORTED.load(Ordering::Relaxed) {
        return;
    }
    if let Ok(pageable) = resource.cast::<ID3D12Pageable>() {
        set_pageable(device, &pageable, priority);
    }
}

/// Sets the priority of an `ID3D12Heap`, for all placed in it.
pub(crate) fn set_heap(device: &ID3D12Device, heap: &ID3D12Heap, priority: Priority) {
    if !enabled() || !SUPPORTED.load(Ordering::Relaxed) {
        return;
    }
    if let Ok(pageable) = heap.cast::<ID3D12Pageable>() {
        set_pageable(device, &pageable, priority);
    }
}

/// The call itself. A failure is counted and said once, never more: the
/// object keeps WDDM's default and all goes on.
fn set_pageable(device: &ID3D12Device, pageable: &ID3D12Pageable, priority: Priority) {
    let Ok(device1) = device.cast::<ID3D12Device1>() else {
        if SUPPORTED.swap(false, Ordering::Relaxed) {
            tracing::info!("residency: no ID3D12Device1, WDDM's default priorities kept");
        }
        return;
    };
    let objects = [Some(pageable.clone())];
    let priorities = [priority.raw()];
    // SAFETY: `objects` and `priorities` are arrays of one, the object a live pageable.
    let result = unsafe { device1.SetResidencyPriority(1, objects.as_ptr(), priorities.as_ptr()) };
    match result {
        Ok(()) => {
            let before = COUNTS[priority.bucket()].fetch_add(1, Ordering::Relaxed);
            static FIRST: AtomicBool = AtomicBool::new(false);
            if before == 0 && !FIRST.swap(true, Ordering::Relaxed) {
                tracing::info!(
                    ?priority,
                    "residency: the first priority was set (further ones are not said)"
                );
            }
        }
        Err(e) if e.code() == E_NOTIMPL || e.code() == E_NOINTERFACE => {
            if SUPPORTED.swap(false, Ordering::Relaxed) {
                tracing::info!(error = %e, "residency: SetResidencyPriority not supported, WDDM's default priorities kept");
            }
        }
        Err(e) => {
            COUNTS[3].fetch_add(1, Ordering::Relaxed);
            static SAID: AtomicBool = AtomicBool::new(false);
            if !SAID.swap(true, Ordering::Relaxed) {
                tracing::warn!(
                    error = %e,
                    ?priority,
                    "residency: SetResidencyPriority failed, the object keeps WDDM's default (said once; counted)"
                );
            }
        }
    }
}

/// Priorities set by tier (`[Critical, Elevated, Low]`), then failed calls.
#[cfg(test)]
pub(crate) fn counts() -> [u64; 4] {
    [
        COUNTS[0].load(Ordering::Relaxed),
        COUNTS[1].load(Ordering::Relaxed),
        COUNTS[2].load(Ordering::Relaxed),
        COUNTS[3].load(Ordering::Relaxed),
    ]
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;

    use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_12_0;
    use windows::Win32::Graphics::Direct3D12::{
        D3D12_HEAP_DESC, D3D12_HEAP_FLAG_ALLOW_ONLY_BUFFERS, D3D12_HEAP_FLAG_NONE,
        D3D12_HEAP_PROPERTIES, D3D12_HEAP_TYPE_DEFAULT, D3D12_HEAP_TYPE_UPLOAD,
        D3D12_RESIDENCY_PRIORITY_HIGH, D3D12_RESIDENCY_PRIORITY_LOW,
        D3D12_RESIDENCY_PRIORITY_MAXIMUM, D3D12_RESIDENCY_PRIORITY_MINIMUM,
        D3D12_RESIDENCY_PRIORITY_NORMAL, D3D12_RESOURCE_DESC, D3D12_RESOURCE_DIMENSION_BUFFER,
        D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_COMMON,
        D3D12_RESOURCE_STATE_GENERIC_READ, D3D12_TEXTURE_LAYOUT_ROW_MAJOR, D3D12CreateDevice,
        ID3D12Device, ID3D12Heap, ID3D12Resource,
    };
    use windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC;

    use super::{Priority, counts, flag_on, for_texture_flags, set_heap, set_resource};

    #[test]
    fn switch_is_off_unless_turned_on() {
        assert!(!flag_on(None));
        assert!(!flag_on(Some(OsStr::new(""))));
        assert!(!flag_on(Some(OsStr::new("2"))));
        for on in ["1", " 1 ", "on", "ON", "true", "yes"] {
            assert!(flag_on(Some(OsStr::new(on))), "{on:?} should turn residency priorities on");
        }
        for off in [
            "0", "off", "OFF", "false", "FALSE", "no", "NO", " 0 ", "off\r\n", "\tfalse ",
        ] {
            assert!(
                !flag_on(Some(OsStr::new(off))),
                "{off:?} should turn residency priorities off"
            );
        }
    }

    #[test]
    fn tiers_stay_within_the_guaranteed_range() {
        let min = D3D12_RESIDENCY_PRIORITY_MINIMUM.0 as u32;
        let low = Priority::Low.raw().0 as u32;
        let normal = D3D12_RESIDENCY_PRIORITY_NORMAL.0 as u32;
        let elevated = Priority::Elevated.raw().0 as u32;
        let critical = Priority::Critical.raw().0 as u32;
        let max = D3D12_RESIDENCY_PRIORITY_MAXIMUM.0 as u32;

        assert_eq!(low, D3D12_RESIDENCY_PRIORITY_LOW.0 as u32);
        assert_eq!(critical, D3D12_RESIDENCY_PRIORITY_HIGH.0 as u32);
        assert!(min < low);
        assert!(low < normal);
        assert!(normal < elevated);
        assert!(elevated < critical);
        assert!(critical < max);
    }

    #[test]
    fn texture_flags_pick_targets_writes_and_reads() {
        // Only read (streamed, sampled): WDDM's NORMAL.
        assert_eq!(for_texture_flags(0), None);
        // DENY_SHADER_RESOURCE (0x8) alone: NORMAL.
        assert_eq!(for_texture_flags(0x8), None);
        // A render target or depth, with unordered access or not: Critical.
        assert_eq!(for_texture_flags(0x1), Some(Priority::Critical));
        assert_eq!(for_texture_flags(0x2), Some(Priority::Critical));
        assert_eq!(for_texture_flags(0x1 | 0x4), Some(Priority::Critical));
        assert_eq!(for_texture_flags(0x2 | 0x4), Some(Priority::Critical));
        // Unordered access alone: Elevated.
        assert_eq!(for_texture_flags(0x4), Some(Priority::Elevated));
    }

    fn device() -> ID3D12Device {
        let mut device: Option<ID3D12Device> = None;
        // SAFETY: plain device creation on the default adapter.
        unsafe { D3D12CreateDevice(None, D3D_FEATURE_LEVEL_12_0, &mut device) }
            .expect("D3D12CreateDevice failed");
        device.expect("no D3D12 device")
    }

    fn buffer_desc(
        width: u64,
        flags: windows::Win32::Graphics::Direct3D12::D3D12_RESOURCE_FLAGS,
    ) -> D3D12_RESOURCE_DESC {
        D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            Width: width,
            Height: 1,
            DepthOrArraySize: 1,
            MipLevels: 1,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
            Flags: flags,
            ..Default::default()
        }
    }

    fn committed(
        device: &ID3D12Device,
        kind: windows::Win32::Graphics::Direct3D12::D3D12_HEAP_TYPE,
        desc: &D3D12_RESOURCE_DESC,
    ) -> ID3D12Resource {
        let heap = D3D12_HEAP_PROPERTIES {
            Type: kind,
            ..Default::default()
        };
        let state = if kind == D3D12_HEAP_TYPE_UPLOAD {
            D3D12_RESOURCE_STATE_GENERIC_READ
        } else {
            D3D12_RESOURCE_STATE_COMMON
        };
        let mut made: Option<ID3D12Resource> = None;
        // SAFETY: plain committed buffer creation.
        unsafe {
            device.CreateCommittedResource(
                &heap,
                D3D12_HEAP_FLAG_NONE,
                desc,
                state,
                None,
                &mut made,
            )
        }
        .expect("CreateCommittedResource failed");
        made.expect("no resource")
    }

    // Both tests below are run alone (`--ignored --test-threads=1`, with
    // `WOOL_RESIDENCY_PRIORITY=1`): the counts are the process's.
    #[test]
    #[ignore = "needs a D3D12 device"]
    fn every_tier_is_set_on_hardware() {
        let device = device();
        let before = counts();

        // A committed card buffer shaders write: Elevated.
        let uav = committed(
            &device,
            D3D12_HEAP_TYPE_DEFAULT,
            &buffer_desc(65536, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS),
        );
        set_resource(&device, &uav, Priority::Elevated);

        // A committed upload buffer: Low.
        let upload = committed(
            &device,
            D3D12_HEAP_TYPE_UPLOAD,
            &buffer_desc(65536, Default::default()),
        );
        set_resource(&device, &upload, Priority::Low);

        // A heap of card buffers: Critical.
        let desc = D3D12_HEAP_DESC {
            SizeInBytes: 65536,
            Properties: D3D12_HEAP_PROPERTIES {
                Type: D3D12_HEAP_TYPE_DEFAULT,
                ..Default::default()
            },
            Alignment: 0,
            Flags: D3D12_HEAP_FLAG_ALLOW_ONLY_BUFFERS,
        };
        let mut heap: Option<ID3D12Heap> = None;
        // SAFETY: plain heap creation.
        unsafe { device.CreateHeap(&desc, &mut heap) }.expect("CreateHeap failed");
        set_heap(&device, heap.as_ref().unwrap(), Priority::Critical);

        let after = counts();
        assert_eq!(after[0] - before[0], 1, "Critical on a heap should be set");
        assert_eq!(
            after[1] - before[1],
            1,
            "Elevated on a resource should be set"
        );
        assert_eq!(after[2] - before[2], 1, "Low on a resource should be set");
        assert_eq!(after[3] - before[3], 0, "no call should fail");
    }

    /// What a priority costs next to the creation it follows: committed
    /// card buffers and 128 MiB heaps (as `heaps.rs` makes), each made, then
    /// given a priority, both timed.
    #[test]
    #[ignore = "needs a D3D12 device"]
    fn priority_cost_on_hardware() {
        use std::time::Instant;
        let device = device();
        let before = counts();
        let (mut made_us, mut set_us, mut most_set_us) = (0f64, 0f64, 0f64);
        const BUFFERS: usize = 256;
        let mut kept = Vec::with_capacity(BUFFERS);
        for i in 0..BUFFERS {
            let width = 65536u64 << (i % 6);
            let started = Instant::now();
            let b = committed(
                &device,
                D3D12_HEAP_TYPE_DEFAULT,
                &buffer_desc(width, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS),
            );
            made_us += started.elapsed().as_secs_f64() * 1e6;
            let started = Instant::now();
            set_resource(&device, &b, Priority::Elevated);
            let took = started.elapsed().as_secs_f64() * 1e6;
            set_us += took;
            most_set_us = most_set_us.max(took);
            kept.push(b);
        }
        println!(
            "committed buffers: {BUFFERS}, creation {:.1} us each, priority {:.2} us each (most {:.1} us)",
            made_us / BUFFERS as f64,
            set_us / BUFFERS as f64,
            most_set_us
        );
        const HEAPS: usize = 8;
        let (mut heap_made_us, mut heap_set_us, mut heap_most_us) = (0f64, 0f64, 0f64);
        let mut heaps = Vec::with_capacity(HEAPS);
        for _ in 0..HEAPS {
            let desc = D3D12_HEAP_DESC {
                SizeInBytes: 128 << 20,
                Properties: D3D12_HEAP_PROPERTIES {
                    Type: D3D12_HEAP_TYPE_DEFAULT,
                    ..Default::default()
                },
                Alignment: 0,
                Flags: D3D12_HEAP_FLAG_ALLOW_ONLY_BUFFERS,
            };
            let mut heap: Option<ID3D12Heap> = None;
            let started = Instant::now();
            // SAFETY: plain heap creation.
            unsafe { device.CreateHeap(&desc, &mut heap) }.expect("CreateHeap failed");
            heap_made_us += started.elapsed().as_secs_f64() * 1e6;
            let heap = heap.unwrap();
            let started = Instant::now();
            set_heap(&device, &heap, Priority::Critical);
            let took = started.elapsed().as_secs_f64() * 1e6;
            heap_set_us += took;
            heap_most_us = heap_most_us.max(took);
            heaps.push(heap);
        }
        println!(
            "128 MiB heaps: {HEAPS}, creation {:.1} us each, priority {:.2} us each (most {:.1} us)",
            heap_made_us / HEAPS as f64,
            heap_set_us / HEAPS as f64,
            heap_most_us
        );
        let after = counts();
        assert_eq!(after[1] - before[1], BUFFERS as u64);
        assert_eq!(after[0] - before[0], HEAPS as u64);
        assert_eq!(after[3] - before[3], 0, "no call should fail");
    }
}
