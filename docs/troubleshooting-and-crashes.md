# Troubleshooting, Exit Codes & Crash Address Self-Diagnosis

Use this guide to diagnose any startup error, exit code, or mid-game crash using the run's log and `wooL\data\7952987A\crashes.log`.

- **The run's log:** every run writes one to `wooL\logs\` (`wool-<mode>-<input>-<time>.log`). The launcher's **Logs** page opens it, and when the game closes with an error the launcher links to it.
- **Trying a switch (`WOOL_*`) for one run:** open a Command Prompt in your `wooL` folder, `set` the switch, then start `wool-launcher.exe` from that same window. The game started from it gets the switch. See [Environment variables](environment-variables.md#2-environment-variables-wool_).

---

## 1. Quick Exit Code Lookup Table

| Exit Code (Decimal) | Hex Code | Meaning | Primary Fix |
|---|---|---|---|
| **`-2005270523`** | `0x887A0005` | `DXGI_ERROR_DEVICE_REMOVED` (GPU hung / driver reset) | **NVIDIA:** check that the shader heap is 2048 MB (launcher **Settings**), see section 2A.<br>**AMD / low VRAM:** play as **Light** and lower **F1 → Memory → Streaming budget**. |
| **`-2005270522`** | `0x887A0006` | `DXGI_ERROR_DEVICE_HUNG` | See section 2A. Include the removal reason and DRED output from the log when reporting the hang. |
| **`-1073741819`** | `0xC0000005` | Access violation | If `crashes.log` names `amdxc64.dll` during shader compilation on Windows Radeon, see section 2B. |
| **`-1073740791`** | `0xC0000409` | Intentional abort (`WaterTarget: no host copy of the texture; stopping`) | **Laptops/Dual-GPU:** Force `wooL\bin\wool.exe` to **High Performance GPU** in Windows Graphics Settings.<br>**8 GB GPUs:** play as **Light** and set **Streaming budget** to 2000 MB. See section 2C. |
| **`-2147483645`** | `0x80000003` | Engine breakpoint / assertion (`int3`) | Check the `+0x...` offset in `wooL\data\7952987A\crashes.log` against **Section 3** below! (Usually missing `ttdb_graphics.ttpf` or custom `resolution` in `settings.ini`). |

---

## 2. Detailed Fixes for Common Errors

### A. Device removed (`0x887A0005`) or device hung (`0x887A0006`)
- **On NVIDIA GPUs:** Almost always caused by NVIDIA's default **512 MiB shader heap** filling up once ~2,200+ ray-tracing/compute pipelines are loaded right after the loading screen.
  - **Fix:** the first **Play** in the launcher asks Windows once to set it to 2048 MB, and the launcher's **Settings** page shows its value. If it still says 512 MB, open **PowerShell as Administrator** and run:
    ```powershell
    & "C:\path\to\wooL\bin\wool.exe" nv-profile --mb 2048
    ```
    Verify it applied by running `& "C:\path\to\wooL\bin\wool.exe" nv-profile`.
  - Make sure **Resizable BAR** is enabled in BIOS and Windows **Hardware-Accelerated GPU Scheduling (HAGS)** is on.
- **NVIDIA, removal minutes into play with the shader heap already set:** a log line `no breadcrumbs (... 0x887A0004)` is *not* the reason (it only means device-removed data was off); the reason is the `0x887A0005` after it. To find which part of the layer goes with the removal, try one switch at a time (see the top of this page), each until it crashes or clearly outlasts the usual time:
  1. `set WOOL_D3D12_DRED=1` — no change in behaviour; the log then names the command and faulting address. Attach that log to your report. If it says no list was in flight and no page fault, the device was removed outside wooL's command lists: check the shader heap above first.
  2. `set WOOL_SHADER_REPLACE=0` — no replacement shaders (first start rebuilds the affected pipelines).

  The first switch that makes the removal go away names the suspect. The log also names Windows' TDR settings (`TdrLevel`, `TdrDelay`, `TdrDdiDelay`), and warns when a GPU hang would freeze the PC or blue-screen it instead of ending the run with a device removal.
- **On AMD GPUs (e.g., RX 6700 XT / 6900 XT / 7000 / 9000; untested):**
  - Play as **Light** first (High allocates significantly larger heaps and ray-tracing pools).
  - On 8–12 GB cards, set **F1 → Memory → Streaming budget** to 2000 or 3000 MB to prevent VRAM eviction hangs during world entry.
- **Which D3D12 runtime runs:** if `bin\D3D12\D3D12Core.dll` (Microsoft's Agility SDK runtime, 1.620) is beside `wool.exe`, wooL uses it. The release does not include it, so Windows' own runtime runs, and the log says so (`D3D12 runtime: asking Windows for SDK version ...`). `set WOOL_AGILITY=0` forces Windows' own runtime even when the file is there (it also turns byte-offset buffer views off).

### B. `exit -1073741819` (`0xC0000005`) on AMD RX 9060 XT / RX 9070 / RX 9070 XT
- **Cause:** AMD's `amdxc64.dll` shader compiler had two null-pointer crashes on RDNA 3/4 drivers:
  1. When a buffer's `getDimensions` size query shared a uniform heap handle with the buffer's loads.
  2. When compiling pixel shader `cad3ecfdcdcf2a7d` (breakable-glass alpha prepass).
- **Fix:**
  1. Update to the latest wooL release (the launcher offers it when it opens). See [Releases](releases.md#updating).
  2. **Delete the entire `wooL\cache` folder** (otherwise DXIL cached before the translator fix is still fed to `amdxc64.dll`).
  3. Play as **Light**.
  4. If a specific new shader hash still faults on an experimental AMD driver, you can skip it with `set WOOL_LEAVE_OUT=<16-char-hex-hash>`.

### C. `exit -1073740791` (`WaterTarget: no host copy of the texture; stopping`)
- Also check your Windows **commit limit**: this title allocates far beyond physical RAM. Press `Win+R`, run `SystemPropertiesPerformance.exe` → Advanced → Virtual memory: use **System managed size**, or a custom pagefile of at least **2× your physical RAM**, on an SSD with free space. A small/disabled pagefile on 16–32 GB machines is a known cause of this exit (and of multi-second freezes while Windows expands commit).
- **Cause:** `wooL` could not allocate the host D3D12 texture/readback copy for `WaterTarget` at startup.
- **Fix 1 (most cases — laptops, and desktop CPUs with built-in graphics like Ryzen 7000/9000 or Intel non-F):**
  - Windows routed `wool.exe` to your integrated Radeon/Intel graphics instead of your dedicated GPU.
  - Go to **Windows Settings > System > Display > Graphics**, click **Add desktop app**, browse to `wooL\bin\wool.exe`, and set it to **High Performance**.
- **Fix 2 (tight VRAM on 6–8 GB GPUs):**
  - Play as **Light**.
  - Set **F1 → Memory → Streaming budget** to 2000 MB.
  - Close VRAM-heavy background apps (web browsers, Wallpaper Engine, hardware-accelerated overlays).

### D. `Error: no replacement shaders: none of these folders exists`
- **Cause:** `wool.exe` was run outside the play folder, away from `bin\shader-replace\`. (A source build run from `target\release\` finds `target\shader-replace` on its own; with a custom `CARGO_TARGET_DIR`, set `WOOL_SHADER_REPLACE` to the repository's `target\shader-replace`.)
- **Fix:** Start the game with `wool-launcher.exe` from the folder you extracted the release zip to. Don't move `wool.exe` out of `bin\`.

### E. The Game Closes Right After Play
- The launcher says **The game closed with an error** and links to the run's log: open it and look at its last lines.
- If the game folder is wrong (no `game_scarlett_master.exe`), the launcher says so: choose the folder again on its **Settings** page (**Game folder → Change**).
- If you start `wool.exe` yourself instead of the launcher, it needs the game folder in `WOOL_GAME_DIR` (the launcher sets it, with the other folders).

---

## 3. Diagnosing `exit -2147483645` (`0x80000003`) by Exact Crash Offset

Whenever the game exits with **`-2147483645`**, open **`wooL\data\7952987A\crashes.log`** in Notepad and look at `#0` at the end of the file:
```text
wooL: unhandled exception 0x80000003 at wool-image-b99f876b74d4a77f.dll+0x3e42541
```
Match the **`+0x...`** offset after `dll` to the table below:

### `+0x3e42541` — Crashes a Few Seconds After the Title Screen
- **Registers:** `rcx = 0x1f31873945e`, `rsi = 0xf98c39ca2f0cd62a`, `rdi = 0x29db39a8e9fc1f17`
- **Exact Cause:** Your game folder is missing **`data\ttdb\graphics\ttdb_graphics.ttpf`** (exact size **`34,411,776` bytes**). Incomplete game dumps sometimes only have `ttdb_peds.ttpf`, `ttdb_props.ttpf`, and `textures_loose.ttpf` inside `data\ttdb\` with no `graphics\` subfolder. When the game looks up a graphics texture database key while entering the world, it hits this exact breakpoint.
- **Fix:** Check `<game_dir>\data\ttdb\graphics\ttdb_graphics.ttpf`. Restore/recheck that file from a complete game package, and verify `wooL\game-dir.txt` points to the complete game directory.

### `+0x247af2d` — Crashes Immediately at Startup (`System Init, Frame 0`) After Changing Resolution
- **Exact Cause:** A `resolution` away from the mode's native output size (`3840x2160` on High, `1920x1080` on Light) trips the UI render-target pool check at `+0x247af2d`. wooL patches the title's UI pool (`+0x247AD4A` / `+0x247AD45`) for the supported sizes (`2560x1440`, `1920x1080`, `1664x936`, `1280x720`, plus `3440x1440` and `5120x1440`), so this only happens with other, custom sizes.
- **Fix:**
  1. Update to a recent build that supports `2560x1440` / `1440p`, `1920x1080` / `1080p`, `1664x936` / `936p`, and `1280x720` / `720p` on Series X, or delete `resolution = ...` from `wooL\data\7952987A\settings.ini` to reset to console default.
  2. You can also keep output resolution higher and lower **`Upscaler mode`** (`F1` → Upscaling) (`Quality` / `Balanced` / `Performance`) to reduce internal rendering load.
  3. For **21:9 / 32:9 Ultrawide**, use `resolution = 3440x1440` or `5120x1440` (or [VI-Ultrawide](https://github.com/outcome/VI-Ultrawide)).

### `+0x2473e88` — Crashes Seconds After the First Frame, at a High Render Size
- **Registers:** `rcx = 0x80000000`, `rax` above it (for example `0x975d0000`)
- **Exact Cause:** The title's render-target alias pool is full: the render targets it needs at one step (`rax`) are more than the pool holds (`rcx`). Seen on High at `3840x2160` with `upscaler_mode = native` and every `[untested]` quality option at `ultra`.
- **Fix:** Lower the render size (`upscaler_mode = quality` or `balanced`), or set the `[untested]` quality options in `settings.ini` back to `default`.

### `+0x2219650` — Crashes During Boot Screens on Light
- **Registers:** `rdx = rdi = 0x882000`, `r8 = rsi = 0x10000`
- **Exact Cause:** Light mode does not support native `1920x1080` DLAA (`upscaler_mode = native`).
- **Fix:** Open `wooL\data\7952987A\settings.ini` and change `upscaler_mode` to `quality` or `performance`, or play as High.

### `+0x2237178` or `+0x2237320` — Crashes Within 1 Second (`System Init, Frame 0`)
- **Exact Cause:** Package mount failure — `appdata0.rpf` is missing, corrupted, renamed (e.g. `appdata0 (1).rpf`), or `game_scarlett_master.exe` is in a parent folder above the `.rpf` files.
- **Fix:** Keep `game_scarlett_master.exe` in the exact same directory as `appdata0.rpf` and the other `.rpf` archives, and choose that folder again in the launcher.

### `+0x1ce6e13` or `+0x29defb1` — Crashes During Boot or 1–4 Minutes Into Loading Screen
- **Exact Cause:** Truncated or zero-filled `.rpf` files (often `pack\story000_restofworld\story000_restofworld.rpf` or `levels.rpf` from an interrupted copy/extraction that still shows the expected file size).
- **Fix:** Re-verify file integrity and re-copy any corrupted `.rpf` files from your original backup.

### `+0x4dcbc9d` — Crashes About 15 Seconds After Launch (`Frame: 82`)
- **Registers:** `rax = 0x17fb0`, `rbx = 0x50`, `rsi = r8 = 0x6c0`
- **Exact Cause:** The game could not set up your default playback device (it uses Windows spatial audio, `ISpatialAudioClient`, on it) and went on without an audio output. In that mode its audio mix takes the audio stream lock and returns without giving it back (a bug in the game that a console never reaches). The audio thread then waits on that lock forever, nothing empties the effect command buffers the game fills every tick, and the game breaks when one is full.
- **Fix:** Fixed in wooL: the game's early return now goes through its own unlocking exit, so the game keeps running. It has no sound while it has no output, and the log says so (`audio: the title found no audio output it could use`); it may stay silent until the playback device changes or you restart the game. What may help: on the one PC where this was seen, the default playback device had never had its spatial sound set, and setting it once (**Settings → System → Sound → your device → Spatial sound → Windows Sonic for Headphones**, then back to **Off** if you like) made the game's setup succeed from then on. Which step of the setup failed there is not known.

### `+0x2279daa` — Crashes Minutes Into Play at a Scripted Streaming Wait
- **Seen on:** 6 GB and 8 GB cards.
- **Exact Cause:** The title's own streaming deadlock check. The game is paused for a scripted prestream while its stream pool is full, the queued requests stop moving, and the title breaks. The pool is full because its budget is far below what the title is sized for: just under 4000 MB on Light and just under 6000 MB on High.
- **What helps (likely, not certain):**
  1. On 6–8 GB cards use a Series S `.bat` (not Series X) and lower **Texture detail** (`F1` → Memory) to save VRAM.
  2. On 16 GB RAM PCs, give Windows a page file of 16 GB or more on an SSD.

### `+0x2f1edf` — Crashes in Play, Mostly With Much Going On (a Gunfight)
- **Most Likely Cause:** (Not proven, and only if the second line of the stack, `#1`, is `+0x4a63d7f`: the title comes here from 37 places.) A mistake of the title's own. One part of a character's motion keeps the plain address of its request in a list. When the list grows it moves, and the part goes on using the old place, which may hold anything by then.
- **Fix:** wooL corrects the address whenever the list moves. The log says `kept request fix: on` at the start and how often it had to, and each report has the counts. If the game still ends here with the fix on, please send the report (`reports\...-crash\`).

### `+0x2215c35` or `+0x23cf683` — Freeze for 30 Seconds Followed by Crash
- **Exact Cause:** The title's 30-second hang watchdog fired because the main loop stalled (usually heavy first-time shader compilation or disk I/O stall).
- **To ride out a stall:** `set WOOL_TITLE_WATCHDOG=0` tells the watchdog to quit (a real hang then no longer ends by itself).
- **Fix:** Simply relaunch — already-compiled pipeline blobs in `wooL\cache` are kept, so the next start picks up right where it left off.

---

## 4. Visual, Audio & Input Quirks

- **Controller / Keyboard / Mouse Doesn't Respond at Title Screen:**
  - Wait for the pipeline compilation counter at the top of the screen to finish. Input is intentionally held until all queued pipelines finish compiling (the log then says `pipelines: every queued one is made, the title gets its input`).
  - If a controller still doesn't respond afterward, close **Steam** (Steam Input takes over controllers) and **DS4Windows** (not needed: DualSense and DualShock 4 work without it). See [Controls and input](controls-and-input.md).
- **Grey Screen After the Compilation Counter Reaches 100%:**
  - Expected and not a hang: the title is sitting on its idle screen, which renders as a plain grey screen until it receives a Start press. Press **Enter** (keyboard) or **Start**/**A** (controller) and the title menu appears. Input is *not* held at this point — the title is simply waiting, with the process mostly idle and no errors in the log.
  - If the screen stays grey/black for minutes with audio playing but no picture ever appearing (no logos, no menu), that is a different fault — send `zip-logs` (see section 5) instead of deleting the cache.
- **1440p Monitor Shows a White Picture When Pressing `Alt+Enter` on High:**
  - Known quirk when stretching a `3840x2160` swapchain via `Alt+Enter` on certain `2560x1440` displays (opening the pause menu temporarily restores it).
  - **Workaround:** Play in a window (Windows scales it cleanly without white-out), set the output to `2560x1440` (**F1 → Display → Resolution**), or play as Light.
- **Windows Defender Flagging `wool.exe`:**
  - False positive: `wool.exe` is an unsigned Rust compatibility layer that maps and patches the title's executable in memory, which triggers generic heuristic detections. The full GPL-3.0 source is in [lastpool/wooL](https://github.com/lastpool/wooL) if you prefer to audit it and run `cargo build --release` yourself.
- **GTX 10-Series (Pascal, e.g., GTX 1080 Ti) / Older GPUs Without DXR or Mesh Shaders:**
  - The game heavily uses DirectX 12 Ultimate features (Shader Model 6.6, hardware ray tracing / DXR, tiled resources). Cards without DXR / SM 6.6 (GTX 10-series, GTX 16-series) are not supported by wooL's GPU layer. If the log reports `host GPU has no mesh shaders (or no shader model 6.6)`, the host cannot create the affected translated mesh-shader pipeline; missing geometry or black areas can therefore be a hardware-capability limitation, not damaged game textures. Reinstalling the game or clearing its texture cache cannot add these D3D12 features.
- **Linux / Proton:** untested, and there is no release for it. The layer has code paths for Wine and `vkd3d-proton` (the `WOOL_WINE_*` switches in [Environment variables](environment-variables.md)), but this release has not been tried there.
- **AMD Radeon `0x887A0006` / `0x887A0005` (`-2005270523`) at World Entry:**
  - AMD cards are untested. Run once with `set WOOL_D3D12_DRED=1` and send `zip-logs` (section 5).
- **`controls.ini` Seems Ignored / Wrong Keys:**
  - The launcher points the game at `wooL\controls.ini`. The log tells you which file was read: search it for `controls.ini` — either `loaded custom controls.ini path=... entries=N` or `no controls.ini found (default keybinds in use)` with every path searched. The launcher's **Controls** page and **F1 → Controls** edit and save it.
- **Pipelines Compile Again on Every Launch (Same Version):**
  - (1) You are launching from a different folder than last time — `cache\` lives in the `wooL\` folder, so don't alternate between two extracts; (2) something deletes `cache\` (antivirus cleanup, extracting over the folder with "delete extra files"); (3) a new graphics driver starts a new cache folder, once; (4) going back to an earlier version in the launcher's **Versions** page may translate the shaders again, once. When moving folders, copy `cache\`, `data\`, `game-dir.txt`, `controls.ini` and `launcher.json`.
- **Stuck in First-Person View After an Update:**
  - It's a saved setting, not your save file: press **F1** or **F3** (or click the right stick briefly) to toggle it back, or set `first_person = off` in `data\7952987A\settings.ini` (F1 → Controls → *First-person view* also shows its state). An accidental F3 press is the usual cause.
- **Pixelated / Blocky Shadows (Worse Above 1080p):**
  - Try in order: **Ray-traced local shadows** on **Low** (`F1` → Experimental → Shadows), **Light** in the launcher (its shadow setup differs), and F1 → Memory → *Texture detail* at full. If the blocks appear only while pipelines are still compiling at launch and clear after a minute, that's pipeline warm-up, not settings. Still blocky afterwards? Attach `zip-logs` — we need the first `refused`/`dropped` lines.
  - **NVIDIA sun-shadow workaround (e.g. RTX 3080 Ti, Series X & S):** if coarse square shadow blocks persist on sunlit surfaces, set `directional_screen_space_shadow_quality = 0`, `rt_directional_shadows = low`, and `shadow_soft_shadows = low` in `data\7952987A\settings.ini`.
- **Stutter Every 5 Seconds / Progressive Slowdown & Audio Crackle Over Time:**
  - **Update to v1.1.8+**, which removes the blocking 5-second GPU `settle()` hitch (`#464`), fixes the progressive host RAM leak (`#795`/`#826`), decouples XMA audio decoding from mixer stalls (`#515`), and adds `WOOL_AUDIO_LOCK=1` (`#860`).
  - For shader-compile hitches while driving, launch with `WOOL_PIPELINE_WAIT_MS=8`, keep your Windows pagefile on an SSD with room, and check pacing data in the `F2` panel.

---

## 5. How to Report a Bug Properly (`wool.exe zip-logs`)

If your issue isn't solved above, bundle your logs safely in one step (this **automatically strips your Windows username** from all paths):

1. Open **PowerShell** or **Command Prompt** and run:
   ```powershell
   & "C:\path\to\wooL\bin\wool.exe" zip-logs
   ```
2. Find the generated `wool-logs-<timestamp>.zip` inside **`wooL\logs\`**.
3. Post it on [Discord](https://discord.gg/cNrZR9qhUx) with:
   - Your **GPU model + VRAM**, **driver version**, **CPU**, and **RAM**
   - The wooL version, and whether you played as **High** or **Light**
