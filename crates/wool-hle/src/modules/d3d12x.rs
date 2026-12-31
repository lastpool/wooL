//! `d3d12_xs.dll`: virtual memory setup, device creation, root signature
//! serialization. The device and everything it creates live in
//! `wool-gpu`.

use std::ffi::c_void;

use wool_gpu::device;
use wool_gpu::object::{HRESULT, Iid, Object};

use crate::{HleExport, HleModule};

/// Device creation; first hands the device the title's general allocator
/// (`XMemAlloc`, which honours the title's hooks) for resource memory.
extern "system" fn create_device(
    adapter: *const c_void,
    parameters: *const u32,
    iid: *const Iid,
    out: *mut *const Object,
) -> HRESULT {
    wool_gpu::resource::use_allocator(super::xmem::XMemAlloc, super::xmem::XMemFree);
    wool_gpu::on_failure(host_gpu_failed);
    wool_gpu::on_window_gone(super::lifecycle::window_gone);
    device::create(adapter, parameters, iid, out)
}

/// A host GPU failure ends the run like a crash: reported to the crash log,
/// then the process ends as the console ends a title.
fn host_gpu_failed(what: &str) -> ! {
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};
    wool_loader::log_crash(&format!("wool: host GPU failure: {what}"));
    super::gameinput::shutdown();
    wool_gpu::reports::write_and_wait(wool_gpu::reports::Kind::Gpu, std::time::Duration::from_secs(8));
    const DXGI_ERROR_DEVICE_REMOVED: u32 = 0x887A_0005;
    // SAFETY: ends our own process.
    unsafe { TerminateProcess(GetCurrentProcess(), DXGI_ERROR_DEVICE_REMOVED) };
    unreachable!("the process has ended")
}

/// Keeps the host's translations of the title's shaders in `dir` (a
/// folder of the cache) across runs, and its compiled pipelines in
/// `pipelines` (beside it, or where the player keeps them).
pub fn use_shader_cache(dir: std::path::PathBuf, pipelines: std::path::PathBuf) {
    wool_gpu::pipeline::use_pipeline_cache(pipelines);
    wool_gpu::shader_links::use_link_cache(dir.clone());
    wool_gpu::shader_cache::use_shader_cache(dir);
}

pub use wool_gpu::pipeline::{save_pipeline_cache, stacks_at_stall, stacks_at_stop, wait_until_all_made};
/// The pipelines made ahead of a run (`wool prepare`), and the list shipped for a first start.
pub use wool_gpu::pipeline::{
    Prepared, add_shipped_list, listed_shaders, pipeline_dir, prepare, ship_list, shader_key, store_shaders,
};
/// Offline shader cache warming helpers (`wool prepare-shaders`).
pub use wool_gpu::pipeline::warm_container;
pub use wool_gpu::shader_cache::{prepare_host_for_cache, stats as shader_cache_stats};
/// Our own compiled shaders in place of translations, for the run's start and the offline
/// translator.
pub use wool_gpu::shader_replace;

/// The title's watchdog heartbeat is at `at`: it is fed while the title's
/// threads wait for pipelines.
pub fn feed_watchdog_at(at: usize) {
    wool_gpu::pipeline::feed_watchdog_at(at);
}

pub(crate) fn module() -> HleModule {
    HleModule {
        name: "d3d12x",
        dlls: &["d3d12_xs.dll"],
        exports: vec![
            HleExport {
                name: "D3D12ConfigureVirtualMemoryX",
                address: device::configure_virtual_memory as *const () as usize,
            },
            HleExport {
                name: "D3D12XboxCreateDevice",
                address: create_device as *const () as usize,
            },
            HleExport {
                name: "D3D12SerializeRootSignature",
                address: wool_gpu::root::serialize as *const () as usize,
            },
            HleExport {
                name: "D3D12SerializeVersionedRootSignature",
                address: wool_gpu::root::serialize_versioned as *const () as usize,
            },
            // The AMD upscaler's (Series S).
            HleExport {
                name: "D3D12CreateRootSignatureDeserializer",
                address: wool_gpu::root::create_deserializer as *const () as usize,
            },
            // A data import: the title reads the id at this address.
            HleExport {
                name: "IID_ID3D12Device",
                address: (&raw const device::IID) as usize,
            },
        ],
    }
}
