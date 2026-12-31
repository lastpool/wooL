# Third-Party & Upstream Attribution

Tequila is free and open-source software distributed under the GNU General Public License v3.0 or later ([LICENSE](LICENSE)).
In addition to Tequila's own development (**recompdev**, **Xmarc**), Tequila builds upon and adapts code and fixes from the following upstream open-source projects and community contributors:

## Upstream Projects
- **VODKA** (`skuza-oss/vodka`, up to v0.8.1, GPL-3.0-or-later): base runtime, D3D12 translation layer, shader translator, launcher foundation and its translation system, v0.8.0/v0.8.1 memory, CPU and audio work, 8–10 GB VRAM pool and copy-slab fixes, non-blocking logging, and frame-limit defaults.
- **larp-more-better (LMB)** (up to v0.7.0, GPL-3.0-or-later): stability and crash guards (`crashguard`, `recguard`, `rtultra`, WDDM paging-stall watchdog), visual safety clamps, native ray-tile sorting fixes, whole-refresh VSync, lock-free 64 KiB shadow radix page table, the ray-tile sort group wait and the weather fix.
- **larp-more-better (LMB) v0.8.1 "Beer RR"** (GPL-3.0-or-later): opt-in raw reflections for DLSS Ray Reconstruction, the "Max Ray Tracing" option in Tequila (`LARP_RR_RAW_TITLE=beer`), including the translator's raw sibling programs.
- **larp-more-better (LMB) v0.8.1** (GPL-3.0-or-later): DualSense speaker, police radio, Bluetooth haptics and PS5 feel, ported to Tequila by **Ememas07**.
- **larp-more-better (LMB) v0.8.1** (GPL-3.0-or-later): draw distance held every frame, tree quality above the title's own, hair in the sun's shadow tiles, water disturber order.
- **VODKA** v0.9.0 (GPL-3.0-or-later): raw mouse wheel, key binding, settings, launcher configuration, DirectStorage retry and task queue fixes.
- **VODKA** v0.9.1 (GPL-3.0-or-later): the order textures and geometry are read in and the protection of the first two readers, lamp shadow tiles (by **hodenbaer**), two mission crash guards, no heap destroyed on a frame's thread when RAM runs low, SDR after a refused HDR10 swap chain, the DLSS model by graphics card and the Ray Reconstruction model kept with older drivers (by **skuzadev**).
- **Whiskey** (`nerofrizzy`, GPL-3.0-or-later): core v0.4.0 performance, streaming, shader, and submission optimization work, subrender worker expansion, and paired shadow improvements.
- **NEAT** (`clemthohere/NEAT-Xbox-compatibility-layer`, v0.2.0, GPL-3.0-or-later): opt-in raw sun and lamp shadows for Ray Reconstruction and the RR guide decode fix.
- **Tequila** v1.0.0 (**recompdev**, GPL-3.0-or-later), after **PengVIn** `c9d6c639` (GPL-3.0-or-later) and **dd-drs** (#359): the words that let a power cable keep its own width (`crates/wool-gpu/src/cables.rs`).
- **Tequila** v1.0.0 (**recompdev**, GPL-3.0-or-later), from **Darner** #1229 (**TrustNo1**, GPL-3.0-or-later): 32 jitter positions and no auto exposure for Ray Reconstruction (`crates/wool-gpu/src/dlss.rs`).
- **Tequila** v1.0.0 (**recompdev**, GPL-3.0-or-later), from **nbidal18** (`Ememas07/tequila` #26): the probes' light keeps its history far away (`shaders/replace/34fb51b8a0312e82.compute.hlsl`).
- **Tequila** v1.0.0 (**recompdev**, GPL-3.0-or-later), from **LarpSandwich Native** by **MochaMishu** (GPL-3.0-or-later): near things that fade in (`apps/wool/src/fade_in.rs`).
- **Tequila** v1.0.0 (**recompdev**, GPL-3.0-or-later), from **LarpSandwich Native** by **MochaMishu** (GPL-3.0-or-later): textures streamed for the upscaler (`apps/wool/src/texture_distance.rs`).
- **Tequila** v1.0.0 (**recompdev**, GPL-3.0-or-later): trees in ray traced reflections (`apps/wool/src/tree_reflections.rs`).
- **Tequila** v1.0.0 (**recompdev**, GPL-3.0-or-later), from **LarpSandwich Native** `9ec4754` by **MochaMishu** (GPL-3.0-or-later): meshes that give way slowly (`apps/wool/src/gradient.rs`).
- **Tequila** v1.0.0 (**recompdev**, GPL-3.0-or-later), from **LarpSandwich Native** by **MochaMishu** (GPL-3.0-or-later): trees that keep their stand-in until they are there (`apps/wool/src/tree_change.rs`).
- **Tequila** v1.0.0 (**recompdev**, GPL-3.0-or-later): the title's search for the closest person passes over one with a part missing (`crates/wool-hle/src/vehicleguard.rs`), with the comparison of the title's code (`crates/wool-hle/src/title_code.rs`) from **Suspect Native** 3.1.1 (`DKSus17/Suspect`, GPL-3.0-or-later).
- **Tequila** v1.0.0 (**recompdev**, GPL-3.0-or-later), from **Suspect Native** 3.1.1 (`DKSus17/Suspect`, GPL-3.0-or-later), after **PengVIn** by **PengVIn** (`vehicle_lod_distances.rs`, `789ee140`, GPL-3.0-or-later): a vehicle's list of positions that stays short enough for the title's buffer (`crates/wool-hle/src/vehicle_lod_distances.rs`).
- **larp-weather-fix** (`sov87`, GPL-3.0-or-later, via larp-more-better): the weather cycle fix.
- **Beer** (`readmet3xt-lab/Beer-by-Foxhound`), **Darner** (`tyr0nsur/Darner`) and **DarlingLucia** (GPL-3.0-or-later): smaller fixes adapted in earlier releases.

## Libraries & Community Contributions
- **D3D12 Memory Allocator (D3D12MA)** by **AMD** (MIT): GPU memory allocation backend (see `licenses/D3D12MA-LICENSE.txt` and `licenses/D3D12MA-NOTICES.txt`).
- **Unbounded** (The Unbounded Project Authors), SIL Open Font License 1.1: launcher display type (see `launcher/src/fonts/`) and that of the in-game overlay they had, kept unused (see `work/parked/overlay/fonts/`).
- **VI-Ultrawide** by **outcome**: ultrawide aspect-ratio support (see `crates/wool-ultrawide/CREDITS.txt` and `LICENSE.txt`).
- **LarpCity** (`gamingwithhomie69/larpcity`), **deebsy**, **SASKOMANDO** & **wh0am-i**: warm pipeline manifest foundation and mod loader support.
- **PadLights** (`WaterFB/PadLights`): light colours of third-party RGB controllers, used with **WaterFB**'s permission and adapted by **Ememas07**.
- **Ememas07**: DualSense light bar and audio port, DualSense speaker over Bluetooth, controller light settings, Photo Mode pictures, Discord Rich Presence.
- **lobomfz** (`VIctory-xmem`): memory utilities.
- **@ddxsuperman**: `LARP_HEAP_DIRECT` direct-heap path.
- **tomk134**: experimental Reflex Frame Warp support.
- **Yol**, **Mj** & **Toxik**: in-game testing of the 0.4.3 T-pose fix.
- **Devcloud**: tracking down the 0.4.3 ASI mod clash.
- **Devcloud**, **saintsrfb**, **Dark**, **Wr250r**, **exotxmarzog** & **Aces**: testing the 0.5.0 builds (stutters, crashes, DLSS 5, Support Bundles).
- **Community testers on Fluxer**: live testing, bug reports, and validation across 6–16 GB+ GPUs.
