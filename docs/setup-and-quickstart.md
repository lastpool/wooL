# Setup, Quick Start & Save Migration Guide

wooL is started from its launcher, `wool-launcher.exe`. It contains **no** game files: you supply your own copy of the game.

---

## 1. What You Need

- **Windows 11 x64 with an NVIDIA GeForce RTX card** (the tested configuration). Windows 10, AMD and Intel cards are untested.
- **About 5 GB of free disk space** for the shader cache.
- **Your own unpacked game folder**, containing `game_scarlett_master.exe`, the `.rpf` archives (`appdata0.rpf`, `common.rpf`, `levels.rpf`, ...), and `data\ttdb\graphics\ttdb_graphics.ttpf` (`34,411,776` bytes).

---

## 2. Install

1. Download `wooL-X.Y.Z.zip` and `wooL-X.Y.Z.zip.sha256` from the [latest release](https://github.com/lastpool/wooL-releases/releases/latest). Not "Source code (zip)": that is the source, with no program to run.
2. Check the download in PowerShell with `Get-FileHash -Algorithm SHA256 .\wooL-X.Y.Z.zip`, and compare it with the `.sha256` file.
3. Extract the zip to a folder of your own, **outside** the game's folder.

The folder after the first start:

```text
wooL\
├── wool-launcher.exe     start here
├── controls.ini          keyboard and mouse keys (edited from the launcher or F1)
├── game-dir.txt          your game folder, written by the launcher
├── launcher.json         the launcher's own choices
├── cache\                shader and pipeline cache
├── data\                 saves and the game's settings (data\7952987A\)
├── logs\                 one log per run
├── mods\                 (optional) .dll / .asi mods
├── backup-<version>\     earlier versions kept by updates
└── bin\
    ├── wool.exe
    ├── SDL3.dll
    ├── dlss\
    ├── first-start\
    └── shader-replace\
```

---

## 3. First Start

1. **Run `wool-launcher.exe`** and choose your game folder: the one that has `game_scarlett_master.exe`. You're asked once.
2. **Press Play.**
   - **NVIDIA shader memory:** NVIDIA's driver gives `wool.exe` a 512 MB shader heap by default, which ends the game with `0x887A0005` (device removed) right after the loading screen. wooL needs 2048 MB. The first Play asks Windows once for permission to set it. The launcher's **Settings** page shows its current value.
   - **Shaders:** the first start prepares every shader in the launcher, before the game opens. It takes several minutes (about 11 minutes on the tested PC), once. The game starts by itself when they are ready, and later starts are fast.
3. **Grey screen after the logos:** the game is waiting on its start screen. Press **Enter** (keyboard) or **Start**/**A** (controller).

**Laptops and PCs with two graphics chips:** `wool.exe` prefers the dedicated card by itself. If the game still runs on the built-in one (for example `exit -1073740791` with `WaterTarget` in the log), open **Windows Settings > System > Display > Graphics**, add `wooL\bin\wool.exe`, and set it to **High performance**.

---

## 4. Launcher Settings

| GPU VRAM | Recommended Launcher | Recommended `options.ini` | Recommended `F1` Menu Settings |
|---|---|---|---|
| **16–32 GB** (RTX 4080/4090/5070 Ti/5080/5090, RX 7900/9070 XT) | `series-x.cmd` | `stream_budget = default` | DLSS/FSR Quality, Frame Gen 2x–4x, Reflex On |
| **12 GB** (RTX 3060 12GB, 4070, 5070, RX 6700 XT / 9060 XT) | `series-s.cmd` *(or `series-x.cmd` w/ budget)* | `stream_budget = 3000` (if Series X) | DLSS/FSR Quality or Balanced, Frame Gen 2x |
| **8–10 GB** (RTX 3070, 3070 Ti, 3080 10GB, 4060 Ti 8GB) | **`series-s.cmd`** | `stream_budget = 2500` (8 GB cards: auto ≈2500 if unset) | DLSS Quality or Balanced, Frame Gen 2x, Texture detail full / 1 level down |
| **6 GB** (RTX 2060, 3060 Laptop, 4050 Laptop — *tight!*) | **`series-s.cmd`** | `stream_budget = 1500` | DLSS Performance, Texture detail 2 levels down, close browsers/overlays |

Suggested settings by card memory:

| Card memory | Console | F1 → Memory → Streaming budget |
|---|---|---|
| **16 GB or more** | High | Default |
| **12 GB** | Light (or High with a budget) | Default (3000 MB with High) |
| **8–10 GB** | Light | Default (on cards under 10 GB, wooL lowers it by itself to about a third of the card's memory) |
| **6 GB** | Light | 2000 MB, and lower Texture detail in F1 |

To play High below 4K and save card memory, choose a smaller output size under **F1 → Display → Resolution** (`2560x1440`, `1920x1080`, `1664x936` or `1280x720`; takes effect at the next start).

---

## 5. Updates, Drivers and the Cache

- **Updates** come from the launcher, with a backup of every version. See [Releases and updates](releases.md#updating).
- **Driver updates** need nothing from you: the pipeline cache is kept per card and driver, so a new driver starts a new cache folder by itself. Older driver folders in `cache\pipelines\` can be deleted to free disk space.
- **Moving the pipeline cache** to another drive: add `pipeline_cache_dir = D:\wool-pipelines` to `data\7952987A\settings.ini`.
- **Deleting `wooL\cache` never touches your saves:** they live in `wooL\data\`.

---

## 6. Moving Saves From Another Layer (Darner / VIctory / FoxHound)

Saves are compatible across Darner, VIctory, FoxHound and wooL, which use the same save container format, **as long as you copy BOTH `saves` and `storage` into the exact folder level**:

1. **Close the game completely.**
2. Open your source save directory:
   - **Darner:** `%LOCALAPPDATA%\darner\data\7952987A\`
   - **VIctory / FoxHound:** `%LOCALAPPDATA%\victory\data\7952987A\`
3. Copy **both** the **`saves`** folder and the **`storage`** folder.
4. Paste them directly into **`wooL\data\7952987A\`** so the final paths are:
   - `wooL\data\7952987A\saves\`
   - `wooL\data\7952987A\storage\`

> [!IMPORTANT]
> If you only copy `saves` without `storage`, or accidentally create an extra nested folder (`wooL\data\7952987A\7952987A\saves`), the game will treat the profile as empty, start from scratch, and overwrite it! Always keep a backup copy first.

Do **not** copy `settings.ini` or `temp\` from another layer: only `saves` and `storage`.
