# wooL

💬 [Join wooL on Discord](https://discord.gg/cNrZR9qhUx) · ☕ [Support on Ko-fi](https://ko-fi.com/lastpool) · ⬇️ [Download the latest release](https://github.com/lastpool/wooL-releases/releases/latest)

wooL is a compatibility layer that runs a console title on Windows PCs. It loads the title's own executable, answers its system calls on the PC, and translates its graphics work and shaders to Direct3D 12.

wooL does not include any game files. You need your own copy of the title.

This is the source of the wooL release with the same version number. The ready-to-run release ZIP (launcher and `bin\`) is published separately, in [lastpool/wooL-releases](https://github.com/lastpool/wooL-releases).

## Building

Requirements:

- Windows 10 or 11, x64
- Rust (the toolchain in `rust-toolchain.toml` is installed automatically by `rustup`)
- Visual Studio 2022 C++ Build Tools
- The Windows 10/11 SDK (for `dxc.exe`)

```powershell
cargo build --release
```

The programs are written to `target\release\`: `wool.exe` (the layer) and `wool-launcher.exe` (the launcher). The launcher built from source has a plainer page than the one in the release, whose artwork is not part of the source; it has no Mods page yet, but the `mods` folder and `wool-mods.exe` work the same.

## Tests

The workspace has 6,961 tests that run without the title or a graphics card. Run them all with (the loader's write to their own code while they run, so they go one at a time):

```powershell
cargo test --workspace --exclude wool-loader
cargo test -p wool-loader -- --test-threads=1
```

Or one part at a time, for example `cargo test -p wool-gpu`:

| Part | What it covers | Tests |
|---|---|---|
| `crates/wool-gpu` | Command streams and GPU memory, translated onto host D3D12, upscaling and frame generation | 3,763 |
| `crates/wool-hle` | The system API surface the title imports, input, settings and guards | 1,076 |
| `crates/wool-shader` | Shader containers to host shaders | 946 |
| `apps/wool` | The front end: preparing the shaders, starting the title, and the changes made to its image | 491 |
| `crates/wool-formats` | Texture layouts, compressed textures, audio codecs | 127 |
| `crates/wool-core` | Paths, logging, processors, and the guard that keeps game data out of the source tree | 102 |
| `crates/wool-loader` | Runs the title's original x86-64 image inside the process | 99 |
| `crates/wool-game` | The title's containers, build identities and patches | 92 |
| `apps/wool-launcher` | The launcher window | 59 |
| `crates/wool-pipeline` | Offline conversion of user-supplied game data, with a content-addressed cache | 57 |
| `crates/wool-recomp` | Functions of the title written anew | 54 |
| `crates/wool-ultrawide` | Ultrawide screens | 46 |
| `crates/wool-modman` | The mods folder: adding, order, removing, ZIPs | 39 |
| `crates/wool-opus` | Voice audio (libopus) | 8 |
| `crates/wool-deflate` | Unpacking (libdeflate) | 2 |

Two tools have their own tests:

- **Audio** ([`tools/audio-tests`](tools/audio-tests/)): runs the real audio module and codec on 64-bit macOS or Linux, without the Windows renderer.
  `cargo test --locked --manifest-path tools/audio-tests/Cargo.toml --lib`
- **Frame report** ([`tools/frame-report`](tools/frame-report/)): compares frame timing between two parts of a log. Needs Python 3.9 or newer.
  `python -m unittest` (in that folder)

## How it works

wooL runs the title's own code on the PC's processor and replaces the console underneath it:

| Part | What it does |
|---|---|
| **Loader** (`crates/wool-loader`) | Loads the title's original x86-64 executable into the process and starts it. |
| **System layer** (`crates/wool-hle`) | Answers the console system calls the title imports: files, memory, threads, input, audio, saves and settings. |
| **Graphics** (`crates/wool-gpu`) | Reads the title's GPU command streams and replays them on Direct3D 12, with its own memory, texture and ray-tracing handling, DLSS or FSR upscaling, and frame generation. |
| **Shaders** (`crates/wool-shader`) | Translates the console's GPU programs to DXIL, with rules for specific programs where a plain translation is the wrong shape. |
| **First start** (`apps/wool`, `wool prepare`) | Before the game opens, reads the shader programs from the player's own game files and builds every pipeline, so the world loads without shader stutter. |
| **Launcher** (`apps/wool-launcher`) | Picks the game folder and the console profile, runs the first start, manages the mods folder, and updates wooL with a SHA-256 check and a backup to go back to. |

Every translated shader and pipeline is kept in a local cache, keyed by its own content, so later starts reuse it.

## Tested on

wooL 0.5.0 was tested on one PC:

| Part | Model |
|---|---|
| Graphics card | NVIDIA GeForce RTX 4080 SUPER, 16 GB |
| CPU | AMD Ryzen 9 9950X, 16 cores / 32 threads |
| Memory | 64 GB DDR5-6000 |
| System | Windows 11 Pro |
| Game settings | 2560×1440 output, DLSS Quality |

Windows 11 x64 with an NVIDIA GeForce RTX card is the tested configuration. Windows 10, AMD and Intel cards are untested. Reports from other graphics cards (AMD, Intel, and NVIDIA cards with 8 to 12 GB) are the most useful help right now: see [Community and support](#community-and-support).

## Docs

In [`docs/`](docs/):

- [Setup and quick start](docs/setup-and-quickstart.md)
- [Releases and updates](docs/releases.md)
- [Controls and input](docs/controls-and-input.md)
- [Environment variables](docs/environment-variables.md)
- [Troubleshooting and crashes](docs/troubleshooting-and-crashes.md)
- [FAQ](docs/faq.md)

## Community and support

- **Help, bug reports and news:** [Discord](https://discord.gg/cNrZR9qhUx)
- **Support the project:** [Ko-fi](https://ko-fi.com/lastpool)
- **Releases:** [lastpool/wooL-releases](https://github.com/lastpool/wooL-releases/releases/latest)

## License

wooL is licensed under the **GNU General Public License v3.0 or later** (`GPL-3.0-or-later`). See [LICENSE](LICENSE).

Bundled third-party code keeps its own license, next to it in the tree: libopus (`third-party/opus-1.5.2/`), libdeflate (`third-party/libdeflate-1.27/`), D3D12 Memory Allocator (`crates/wool-gpu/d3d12ma/`), VI-Ultrawide (`crates/wool-ultrawide/`), NVIDIA Image Scaling (`crates/wool-gpu/src/nis/`), the fonts (`crates/wool-gpu/src/overlay/painted/`, `apps/wool-launcher/ui/release/fonts/`) and the Tabler icons (`apps/wool-launcher/ui/icons/LICENSE`).

## Credits

wooL began as a fork of **[larp](https://github.com/gamingwithhomie/larp)** (Community Enhanced Fork) and stands on the work of many others. The license is unchanged.

### Engine
Since December 2026 the engine (loader, console services, renderer, shader translator, replacement shaders) is the one of **Tequila v0.6.0**, renamed. The full original credits are in [`work/ATTRIBUTION-engine.md`](work/ATTRIBUTION-engine.md), and what each file said about its origin in [`work/ORIGINS.md`](work/ORIGINS.md).
- **Tequila** by **recompdev** and **Xmarc** (`GPL-3.0-or-later`): v0.6.0, with chosen fixes of 0.7.x and chosen parts of v1.0.0. With those came work of **LarpSandwich Native** (MochaMishu), **PengVIn**, **Suspect Native** (DKSus17), nbidal18 and dd-drs, all `GPL-3.0-or-later`.
- **[VODKA](https://github.com/skuza-oss/vodka)** by skuza, skuzadev and contributors (`GPL-3.0-or-later`): the runtime, D3D12 layer and translator Tequila is built on. Among its contributors named in the code: hodenbaer, man4red, tomk134, somacoder, SergeAx, pLexiiCoGrapher, otormund, Selene0623, marquezinii, sanleesam, dazacode, MrHumanRebel, KleynArt, Testgithub-cpu, megafist-dragon, Hoernchen, Zedjones, iPixzl, dekrom, rison1337, rinsrevenge, borxR.
- **larp-more-better (LMB)** (`GPL-3.0-or-later`): recording order, processor and memory work, guards, translator passes, ray-tracing work, controller sound, and the raw reflections by way of **Beer** (readmet3xt-lab).
- **LarpCity** (`larpcity/larp`, `gamingwithhomie69/larpcity`, `GPL-3.0-or-later`) with ZerefDragnee1l, Bud-Open, eyyun, lysergia25, lanjak, deebsy, SASKOMANDO, wh0am-i.
- **Whiskey** (nerofrizzy / frizzynero), **NEAT** (clemthohere), **Darner** (tyr0nsur, TrustNo1), **DarlingLucia**, **DILIH** and Nipeno's `RicerBoy/DropItLikeItsHot`, all `GPL-3.0-or-later`.
- Forks: ka1qux (`clancy-larp`), iceboerg00 (`larp-amd`, with lemonteaau), VGLALALA (`vodka-rdna`), Nerr (`larp-nerr`) by way of aqu1nex, cuddlyblanket (`larp-frontier`), lobomfz (`VIctory-xmem`), rickestrickster, SousaTrashBin.
- **Weather:** sov87 (`larp-weather-fix`, `GPL-3.0-or-later`). **Rain:** Enlil and kGierek (`GPL-3.0-or-later`), on KetcappDev's Larp Universal Rain Fix (`MIT`). **First-person view:** ChuangHoward902 and erfet (`MIT`, references only). **Ultrawide:** [VI-Ultrawide](https://github.com/outcome/VI-Ultrawide) by outcome (`MIT`, text in `crates/wool-ultrawide/LICENSE.txt`).
- **Pictures and shaders:** zeldapkmn, MarkPorohnja, PoolBoyVI, jstBRA, ly05010419, PandaChanMan, ZiZc3, clshortfuse (RenoDX, `MIT`), Jx275, morphberry, Git-Uzair, bangforyourbuck-sudo, Giuseppe Barchetta, chasmlol, ddxsuperman.
- **Controllers, photos and presence:** Ememas07.
- **Libraries:** libopus 1.5.2 (Xiph.Org, `BSD-3-Clause`), libdeflate 1.27 (Eric Biggers, `MIT`), D3D12 Memory Allocator (AMD, `MIT`), NVIDIA Image Scaling (`MIT`), fast-bcpack (`MIT OR Apache-2.0`), tables from FFmpeg (`LGPL-2.1-or-later`).

### Upstream foundations
- **CNF (`larp` commit `1c2a608`, `GPL-3.0-or-later`)** — original `larp` base preserved untouched on the [`stock-original`](https://github.com/gamingwithhomie/larp/tree/stock-original) branch.
- **[VIctory](https://github.com/Marvisak/VIctory)** by Marvisak and contributors (`GPL-3.0-or-later`).
- **[Darner](https://github.com/tyr0nsur/Darner)** and contributors (`GPL-3.0-or-later`) for DualSense HID, button prompts, `nv-profile`, HDR10, exposure, AMD `amdxc64` fixes, phone audio, direct mouse camera, and Z-ROX controller hold.
- **[VODKA](https://github.com/skuza-oss/vodka)** and contributors (`GPL-3.0-or-later`) for the ray-traced shadow fixes: the shadow mask atlas byte (issue 2806, `efcd2aed7`), the mean of nine samples by `@Zedjones` (`#4057`), the list masks taken before the branch by Hoernchen (`#3958`), the 32-lane shadow rules by `megafist-dragon` (`#468`), the shadow classifier in lane pairs by `@frizzynero` (`60e4ffd27`), and the mirror makeup blur kept inside its table by `@iPixzl` (issue 3259, `#3261`; its companion `#3260` is not taken yet).
- **[XCL](https://github.com/ivall/xcl)** by ivall and contributors (`GPL-2.0-only`) as behavioral reference.

### Community contributors and maintainers
Huge thanks to everyone whose PRs, debugging, DRED/RGD captures, and hardware testing made this fork possible:
- **Core Reviewers, GPU, Shaders, Memory & Stability:** `@vanya890`, `@ZerefDragnee1l`, `@Kal0s-design`, `@weidana678-star`, `@snakeed`, `@erdtreefaithful`, `@yyc160`, `@kadiratesdev`, `@ambrosia-works`, `@Lakanya`, `@smacket-dev`, `@prikhi`, `@SteamEngineAmur`, `@ExzoTikStyle`, `@unluckiestly`, `@mikakod`, `@az1111mb`, `@HolyRoses`, `@DriifterSelf`, `@Logan1h`, `@iws322112`, `@rtho782`, `@kirksw`, `@talfour`, `@Sans0001010`, `@owsware`, `@Bud-Open`, **Mitto** (`drawn-pipelines.txt` hot-PSO residency design).
- **AMD RDNA Debugging, Live-Quads Breakthrough & Community Forks:** `@Dyll-Dot`, `@Skilletz-ttv`, `@Spo7ty`, `@iceboerg00` (`larp-amd`), `@Bov3rs` (`larp-amd`), `@Zelbrad` (`VIda-LARP`), `@StormicK` (`larp-amd-linux`), `@MrStuffnStuff` ([`MrStuffnStuff/larp-amd-linux`](https://github.com/MrStuffnStuff/larp-amd-linux)).
- **Linux / SteamOS / Proton:** `@cadae`, `@r32601366`.
- **Controls, Input, Ultrawide, UI & Localisation:** `@greedtv92`, `@IndianStalker`, `@Kassadd`, `@860776819`, `@Logard0`, `@Lynat1k`, `@Wraithstalker90`, `@H-Bole`, `@Magn-coder`, `@SheppardX`, `@Omnicrash`, `@compl3xity1337`.
- **Fluxer Community Moderators:** **Xinsys** (`Xinsys#6772`) and **NotPecunia** (`9soqko#7988`).
