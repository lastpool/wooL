//! Our implementation of the Xbox system API surface.
//!
//! A title imports from three kinds of DLLs, and each gets its own policy:
//!
//! | kind | examples | handled by |
//! |------|----------|------------|
//! | Windows API sets the console shares with PC | `api-ms-win-core-synch-*`, `ws2_32.dll` | host pass-through, overridden here where console behaviour differs (paths, memory) |
//! | console-only system APIs | `xgameruntime.dll`, `xmem.dll`, `d3d12_xs.dll` | implemented here, in [`modules`] |
//! | anything else | | an unimplemented-import stub from the loader |
//!
//! Resolution order for every import: an implementation in [`modules`],
//! then the host if [`HostPolicy`] allows that DLL, then `Missing`.

// Adapted from LMB v0.6.3 (GPL-3.0-or-later): guards freed composite child
// entities against null-vtable dereferences (`WOOL_CHILD_GUARD=0` disables).
pub mod crashguard;
pub mod firstperson;
/// The title's game clocks against the real one: the game's speed (`WOOL_GAME_CLOCK`: each clock).
pub mod gameclock;
mod host;
pub mod joinwake;
/// A mistake of the title's own corrected: a kept address follows its list when that moves.
pub mod kept_request;
pub mod modules;
pub mod mouselook;
pub mod native_actions;
pub mod pauseentry;
pub mod population;
mod registry;
pub mod rainrange;
// Adapted from LMB v0.6.3 (GPL-3.0-or-later): stops the title's 16-bit record-set
// cap truncation from writing below its buffer (`WOOL_RECSET_GUARD=1|report|0`).
pub mod recguard;
// Adapted from LMB v0.8.1 (Beer, GPL-3.0-or-later): `WOOL_RR_RAW_TITLE=beer` boot
// arm for raw reflections under DLSS RR (off by default; every refusal leaves the stock path).
pub mod rrtitle;
pub mod repairguard;
// Adapted from LMB v0.6.3 (GPL-3.0-or-later): always-on Q3 ray-tracing guards (NaN
// roughness/remap vectors, SR_UPSCALE/GI tier sync, SR_DESTROY double free) and opt-in RT tuning.
pub mod rtultra;
pub mod runtime;
pub mod settings;
// Ported from upstream v1.3.0 (#3179): rescues the title's spatial audio setup when the
// default endpoint refuses it, which otherwise leaves the game silent.
pub mod spatial_fallback;
mod title_code;
pub mod vehicle;
// Adapted from engine v1.0.0 (GPL-3.0-or-later): a vehicle's list of positions stays short enough for the
// title's buffer, which a long pause overran (`WOOL_VEHICLE_LIST_GUARD=0` disables).
pub mod vehicle_lod_distances;
// Adapted from engine v1.0.0 (GPL-3.0-or-later): the title's search for the closest person passes over
// one with a part missing (`WOOL_VEHICLE_SEARCH_GUARD=0` disables).
pub mod vehicleguard;
pub mod viewwatch;
// From LMB v0.8.1 (GPL-3.0-or-later): the ripples and foam of small waters in order.
pub mod water_order;

pub use host::HostPolicy;
pub use registry::{HleExport, HleModule, registry};
pub use wool_gpu::bvh;
pub use wool_gpu::cardmem;
pub use wool_gpu::cardzones;
pub use wool_gpu::dlss;
pub use wool_gpu::dlssfg;
pub use wool_gpu::reports;

/// What each report says of our own doing in the title.
pub fn report_facts() -> String {
    format!("{}\n{}", firstperson::said(), kept_request::said())
}
pub use wool_gpu::rr;
pub use wool_gpu::ffx;
pub use wool_gpu::fsr;
pub use wool_gpu::xess;
pub use wool_gpu::xefg;
pub use wool_gpu::sharpen;
pub use wool_gpu::console;
pub use wool_gpu::copyback;
pub use wool_gpu::descriptor::translate_as_host;
pub use wool_gpu::reflex;
pub use wool_gpu::nvprofile;
pub use modules::xmem::{alias_pool_pages, map_alias_target};
pub use wool_gpu::title_wc_heap;
pub use wool_gpu::wcdemand;
pub use wool_gpu::descriptor::view_slot_freed;
pub use wool_gpu::descriptor::view_slot_freeing;
pub use wool_gpu::heapfeed;
pub use wool_gpu::mips;
pub use wool_gpu::slotfree;
#[cfg(feature = "diagnostics")]
pub use wool_gpu::tableslots;
pub use wool_gpu::rootsize;
pub use wool_gpu::pager;
pub use wool_gpu::pieces;
pub use wool_gpu::streamed;
pub use wool_gpu::tablefill;
pub use wool_gpu::texevents;
pub use wool_gpu::fence::wait_on_address;
pub use wool_gpu::list::thin_drain;
pub use wool_gpu::wcheap;

use wool_loader::{ImportResolver, Provenance, Resolution};
use wool_pe::ImportSymbol;

// Adapted from readmet3xt-lab/Beer-by-Foxhound 9b40356 (GPL-3.0-or-later).
// A return hook without a saved address cannot safely resume the caller.
#[cold]
pub(crate) fn abort_lost_return(site: &str) -> ! {
    use std::io::Write;
    let current = std::thread::current();
    let thread = current.name().unwrap_or("unnamed");
    tracing::error!(site, thread, "camera hook lost its return address");
    wool_loader::log_crash(&format!("camera hook {site} lost its return address on thread {thread:?}"));
    let _ = std::io::stdout().flush();
    let _ = std::io::stderr().flush();
    std::process::abort()
}

/// Resolves a title's imports against our runtime and the host.
#[derive(Debug, Default)]
pub struct HleResolver {
    pub host: HostPolicy,
}

impl HleResolver {
    pub fn new(host: HostPolicy) -> Self {
        HleResolver { host }
    }

    /// Where an import would come from, without binding anything.
    pub fn classify(&self, dll: &str, symbol: &ImportSymbol) -> Option<Provenance> {
        match self.resolve(dll, symbol) {
            Resolution::Found { provenance, .. } => Some(provenance),
            Resolution::Missing => None,
        }
    }
}

impl ImportResolver for HleResolver {
    fn resolve(&self, dll: &str, symbol: &ImportSymbol) -> Resolution {
        // Ordinal imports look up `#n`.
        if let Some(address) = registry::lookup(dll, &symbol.to_string()) {
            return Resolution::Found {
                address,
                provenance: Provenance::Hle,
            };
        }
        // `registry::lookup` above built the registry, which configured
        // `WOOL_CS_SPIN_FLOOR`. The floor only swaps the address of an import
        // the host policy already allows, so a denied DLL stays denied and the
        // import keeps host provenance.
        match self.host.resolve(dll, symbol) {
            Some(address) => Resolution::Found {
                address: modules::waits::spin_floor::enter_override(dll, symbol).unwrap_or(address),
                provenance: Provenance::Host,
            },
            None => Resolution::Missing,
        }
    }
}
