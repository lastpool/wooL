# Frequently Asked Questions

---

### 1. How does wooL handle the console's shared memory?
Console titles expect a 16 GB **Unified Memory Architecture (UMA)** where CPU and GPU share the same physical RAM. Comparing, guarding and mirroring memory pages every frame costs a lot of CPU and PCIe time. `wooL` avoids that overhead in four ways:
1. **Direct Graphics Heap Feed (`heapfeed.rs`):** Feeds the title's graphics heap (`0x10340000+0xae00000`) into a single GPU buffer over the async copy queue at title announcements — no page guards, no byte-by-byte CPU diffing, and no readbacks.
2. **D3D12 Tiled / Reserved Resources (`sparse.rs`):** Ray-tracing acceleration structures (BVH), triangle position pools, and streamed geometry use hardware tiled resources (`Tier 2+`), mapping physical VRAM tiles only where used.
3. **Pooled Placed Textures (`texheap.rs`):** Cuts textures from 64 MB `D3D12MemAlloc` heaps within your GPU's VRAM budget.
4. **Disk-Backed PSO Release + Hot Drawn-Pipeline Residency (`pipeline/make.rs`):** Unasked graphics pipelines are compiled once to disk blobs and immediately freed from host RAM — saving **~11.7 GB of system RAM** compared to keeping all ~95,000 PSOs resident. `wooL` records only the graphics pipelines actual draws use (`drawn-pipelines.txt`) and keeps that hot subset resident from your 2nd launch onward (with an automatic 4 GiB Windows commit-headroom guard for 16–32 GB PCs; opt-out via `WOOL_KEEP_DRAWN_PIPELINES=0`).

---

### 2. Is ray tracing on by default? What resolution do High and Light run at?
- **Ray tracing:** **Yes.** Hardware ray tracing (DXR `Tier 1.1+` via `bvh.rs` / `rt.rs`) is **enabled automatically** in both modes whenever your GPU supports it.
- **Resolution:**
  - **`series-s.cmd`** outputs a `1920x1080` picture (upscaled via DLSS or FSR from internal render scale, e.g. 720p at Quality or 540p at Performance).
  - **`series-x.cmd`** defaults to `3840x2160` (4K) output (upscaled via DLSS or FSR from internal render scale, e.g. 1440p at Quality or 1080p at Performance).
  - **Playing Series X below 4K (to reduce VRAM usage):** You can set output resolution to `2560x1440` (`1440p`), `1920x1080` (`1080p`), `1664x936` (`936p`), or `1280x720` (`720p`) via **`F1` → Display → `Resolution`** (requires restart), `settings.ini` (`resolution = 1440p`), or `$env:WOOL_RESOLUTION = '1440p'`. The retail UI pool (`+0x247AD4A`) is patched automatically so HUD/menus stay scaled properly while render-target/G-buffer VRAM drops substantially. Combine with **`--card-budget <MB>`** / **`--stream-budget <MB>`** or **`Texture detail`** (`F1` → Memory) if needed.
  - When you press **`Alt + Enter`** for Borderless Fullscreen, the window stretches cleanly to fill your monitor.

---

### 3. How do I go fullscreen?
- wooL opens borderless full screen by default (**F1 → Display → Window mode**: Full screen or Window).
- Press **`Alt + Enter`** at any time in-game to toggle it.

---

### 4. Which file do I download?
`wooL-X.Y.Z.zip` from the [latest release](https://github.com/lastpool/wooL-releases/releases/latest), **not** "Source code (zip)": the source has no program to run. See [Releases and updates](releases.md).

---

### 5. Do I need NVIDIA Profile Inspector for the shader heap?
- **No.** The first **Play** in the launcher asks Windows once for permission and sets the shader heap for `wool.exe` to 2048 MB. The launcher's **Settings** page shows its value.
- **To check or set it by hand:** `& "C:\path\to\wooL\bin\wool.exe" nv-profile` shows it (no Administrator needed). `& "C:\path\to\wooL\bin\wool.exe" nv-profile --mb 2048` sets it, from an **Administrator** PowerShell.
- **With NVIDIA Profile Inspector instead:**
  1. Open `nvidiaProfileInspector.exe`, click **Create new profile** (sun/star icon), name it `wooL`.
  2. Enable the **Show unknown settings** filter icon (top bar) so hidden driver hex keys appear.
  3. Find **`0x001ABC0F`** and set it to **`0x80000000`** (2 GB).
  4. Click **Add application to current profile** and select **`wooL\bin\wool.exe`**.
  5. Click **Apply changes** (top right).
- **If an NVIDIA device-removal crash persists after correcting the shader heap:** follow the [D3D12 device-removal diagnostics](troubleshooting-and-crashes.md#2-detailed-fixes-for-common-errors). `WOOL_D3D12_DRED=1` records the command list and faulting GPU address.

---

### 6. Why does my game crash after 5–10 minutes on an 8 GB GPU (e.g., RTX 3070 Laptop / 4060), or have random frame drops while driving?
- **Crashes after 5–10 minutes:**
  1. Verify the NVIDIA shader heap (`0x001ABC0F`) is actually applied to **`wool.exe`** (`& "C:\path\to\wooL\bin\wool.exe" nv-profile` should say `1024 MiB` or `2048 MiB`, not `512 MiB`).
  2. Open `wooL\options.ini` and set **`stream_budget = 2000`** (or `2200`) so streamed textures don't exceed 8 GB VRAM as you drive across the map.
  3. Press **`F1`** in-game and set **Memory → Texture detail** to **`1 level down`** if VRAM still hits 100%.
  4. On 16 GB RAM PCs, make sure your Windows **Pagefile (Virtual Memory)** is enabled on an SSD (System Managed or 16–32 GB).
- **Stutters / frame drops in new areas:**
  - Optional tuning switches: `WOOL_PIPELINE_WAIT_MS=8` (8 ms per-frame graphics pipeline wait budget), `WOOL_KEPT_MIPS_MB=512` (8–12 GB VRAM relief), `WOOL_KEEP_GRAPHICS_PIPELINES=1` (keep *all* ~100k warmed graphics PSOs — **64 GB+ RAM only**), and `WOOL_WAIT_SPIN_US=50` (opt-in polling for all title-imported non-alertable single-object waits; off by default, capped at 200 µs; start at 50 µs and benchmark the same route because longer spins can hurt frame time). See [how to set them](environment-variables.md#2-environment-variables-wool_).
  - Keep the game and `wooL\cache` on an **NVMe SSD**. You can move `cache\pipelines` to another SSD with `pipeline_cache_dir` in `data\7952987A\settings.ini`, and add that folder to Windows Security's exclusions so it isn't scanned on every pipeline write.
  - Driver updates don't need a cache wipe: the pipeline cache is kept per card and driver version (`blobs-windows-v1-...`).

---

### 7. How do I switch between Gamepad and Keyboard/Mouse?
- **Automatic (default, `WOOL_CONTROLS=auto`):** Both controller and keyboard/mouse work at the same time — just press a button on your controller or move the mouse. Direct 1:1 mouse camera (`WOOL_MOUSE_CAMERA=direct`) is on by default in `v1.1.10+` (set `WOOL_MOUSE_CAMERA=stick` to restore emulated right-stick).
- **Force Gamepad-only or KBM-only:** Pick **Controls** (`Auto` / `Keyboard & mouse` / `Controller`) under **`F1` → Controls → Controller** (takes effect on next start), or set `$env:WOOL_CONTROLS = 'pad'` (or `'mnk'`) in `wooL\bin\launch.ps1`. You can also choose button prompt icons (`Auto`, `Xbox`, `PlayStation`, `Keys`) right beside it in `F1`.

---

### 8. Copying saves crashed wooL or started a new game from scratch!
- **Started from scratch:** You must copy **both** `saves\` **and** `storage\` into `wooL\data\7952987A\` (so you have `wooL\data\7952987A\saves\` and `wooL\data\7952987A\storage\`), with no extra nested folder.
- **Crashed on launch after copying:** Do **NOT** copy `settings.ini` or `temp\` from another layer — only the **`saves`** and **`storage`** folders! Delete `wooL\data\7952987A\settings.ini` if you copied another layer's settings file by mistake.

See [Moving saves](setup-and-quickstart.md#6-moving-saves-from-another-layer-darner--victory--foxhound).

---

### 9. Where does the source come from, and can I build it myself?
- wooL is a fork of [larp](https://github.com/gamingwithhomie/larp), under `GPL-3.0-or-later`. The full source of every release is in [lastpool/wooL](https://github.com/lastpool/wooL), under the same version number.
- If you'd rather not run prebuilt `.exe` files, install Rust, the Visual Studio 2022 C++ Build Tools and the Windows SDK, and run `cargo build --release` yourself (see [Building](../README.md#building)).

---

### 10. Can I disable lens flares or the vignette effect?
There is currently no confirmed setting that disables the title's vignette or lens-flare effects. The settings menu exposes an **Untested** option named **Lens flare resolution shift** (`lens_flares_screen_res_div_exponent`, values `0`–`4`); its description says it divides the flare resolution by a power of two. This is a resolution control, not an on/off switch, and the project marks it untested, so it is not a verified fix for HDR or frame-generation artifacts. If you experiment with it, change only this value at a time and restore the original value if the image gets worse. For a useful bug report, include the wooL version, GPU/driver, HDR state, frame-generation mode, and a comparison with HDR or frame generation disabled.
