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
  - **Light** outputs a `1920x1080` picture (upscaled with DLSS or FSR from a lower render size, e.g. 720p at Quality or 540p at Performance).
  - **High** outputs `3840x2160` (4K) by default (upscaled with DLSS or FSR, e.g. 1440p at Quality or 1080p at Performance).
  - **Playing High below 4K (to use less card memory):** set the output to `2560x1440` (`1440p`), `1920x1080` (`1080p`), `1664x936` (`936p`), or `1280x720` (`720p`) in **F1 → Display → Resolution** (takes effect at the next start), in `settings.ini` (`resolution = 1440p`), or with `WOOL_RESOLUTION=1440p`. The title's UI pool (`+0x247AD4A`) is patched automatically, so the HUD and menus stay scaled properly while render-target and G-buffer memory drops substantially. Combine with **F1 → Memory** (Streaming budget, VRAM limit) or **Texture detail** if needed.

The mode is chosen in the launcher (**Settings → Console**) or in **F1 → Display → Console**. See [Launcher settings](setup-and-quickstart.md#4-launcher-settings).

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
  1. Check the shader heap in the launcher's **Settings** page: it should say 2048 MB, not 512 MB.
  2. Play as **Light**, and set **F1 → Memory → Streaming budget** to **2000 MB** so streamed textures don't exceed the card's memory as you drive across the map.
  3. Lower **Texture detail** in F1 if the card's memory still fills up.
  4. On 16 GB RAM PCs, make sure your Windows **page file (virtual memory)** is on, on an SSD (System managed, or 16–32 GB).
- **Stutters / frame drops in new areas:**
  - Optional tuning switches: `WOOL_PIPELINE_WAIT_MS=8` (8 ms per-frame graphics pipeline wait budget), `WOOL_KEPT_MIPS_MB=512` (8–12 GB VRAM relief), `WOOL_KEEP_GRAPHICS_PIPELINES=1` (keep *all* ~100k warmed graphics PSOs — **64 GB+ RAM only**), and `WOOL_WAIT_SPIN_US=50` (opt-in polling for all title-imported non-alertable single-object waits; off by default, capped at 200 µs; start at 50 µs and benchmark the same route because longer spins can hurt frame time). See [how to set them](environment-variables.md#2-environment-variables-wool_).
  - Keep the game and `wooL\cache` on an **NVMe SSD**. You can move `cache\pipelines` to another SSD with `pipeline_cache_dir` in `data\7952987A\settings.ini`, and add that folder to Windows Security's exclusions so it isn't scanned on every pipeline write.
  - Driver updates don't need a cache wipe: the pipeline cache is kept per card and driver version (`blobs-windows-v1-...`).

---

### 7. How do I switch between controller and keyboard/mouse?
- **Automatic (the default):** both work at the same time — press a button on your controller or move the mouse. The mouse moves the camera directly (`WOOL_MOUSE_CAMERA=direct`; set it to `stick` for an emulated right stick).
- **Controller only or keyboard and mouse only:** pick it in the launcher (**Settings → Controls**), or in **F1 → Controls → Controller** (takes effect at the next start). The button prompts (`Auto`, `Xbox`, `PlayStation`, `Keys`) are chosen right beside it.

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
