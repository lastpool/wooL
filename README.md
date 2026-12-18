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

The programs are written to `target\release\`: `wool.exe` (the layer) and `wool-launcher.exe` (the launcher).

## Tests

The workspace has 1,091 unit tests. Run them all with:

```powershell
cargo test --workspace
```

Or one part at a time, for example `cargo test -p wool-gpu`:

| Part | What it covers | Tests |
|---|---|---|
| `crates/wool-gpu` | Command streams and GPU memory, translated onto host D3D12 | 456 |
| `crates/wool-hle` | The system API surface the title imports | 241 |
| `crates/wool-shader` | Shader containers to host shaders | 151 |
| `crates/wool-game` | The title's containers, build identities and patches | 64 |
| `crates/wool-formats` | Texture layouts, compressed textures, audio codecs | 61 |
| `apps/wool` | Command-line front end: inspect, census, convert, run | 58 |
| `crates/wool-core` | Paths, logging, and the guard that keeps game data out of the source tree | 23 |
| `apps/wool-launcher` | The launcher window | 24 |
| `crates/wool-loader` | Runs the title's original x86-64 image inside the process | 10 |
| `crates/wool-pipeline` | Offline conversion of user-supplied game data, with a content-addressed cache | 3 |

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
| **Launcher** (`apps/wool-launcher`) | Picks the game folder and the console profile, runs the first start, and updates wooL with a SHA-256 check and a backup to go back to. |

Every translated shader and pipeline is kept in a local cache, keyed by its own content, so later starts reuse it.

## Tested on

wooL 0.1.0 was tested on one PC:

| Part | Model |
|---|---|
| Graphics card | ASUS ROG Strix GeForce RTX 4080 SUPER 16GB GDDR6X White OC Edition |
| Driver | NVIDIA 621.40 |
| CPU | AMD Ryzen 9 9950X, 16 cores / 32 threads |
| Memory | 64 GB DDR5-6000 |
| PCIe | Gen 3 x16 |
| System | Windows 11 Pro |
| Game settings | 2560×1440 output, DLSS Quality (1712×960 render), frame generation off |

Windows 11 x64 with an NVIDIA GeForce RTX card is the tested configuration. Windows 10, AMD and Intel cards are untested.

Results on that PC:

| Session | Median fps | Average fps | Average frame time | Card memory, at most |
|---|---|---|---|---|
| 7 minutes, four scenes | 43.5 | 43.1 | 23.2 ms | 10.8 GB |
| 137 minutes, capped at 60 fps, some mods running | 45.1 | 45.9 | 22.3 ms | 10.9 GB |

- **First start on a new install:** 10 min 53 s of shader preparation in the launcher, once.
- **The card was 93 to 95% busy**, so on this PC the frame rate is limited by the card.

Every scene, stutter count and the full method are in the [Benchmark](https://github.com/lastpool/wooL-releases#benchmark) section of wooL-releases.

## Roadmap

Released versions are in [lastpool/wooL-releases](https://github.com/lastpool/wooL-releases/releases). Planned next, in order:

- **Less CPU time per draw** in busy streets, where the draw count doubles and the graphics card waits.
- **Sharper textures with DLSS:** an automatic level-of-detail bias that follows the render size.
- **Shadow detail:** a study of the shadow maps' resolution and its cost.
- **Ray tracing:** a rare case where a structure update is larger than the space the title gives it.

Reports from other graphics cards (AMD, Intel, and NVIDIA cards with 8 to 12 GB) are the most useful help right now: see [Community and support](#community-and-support).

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

Bundled third-party code keeps its own license, next to it in the tree: D3D12 Memory Allocator (`crates/wool-gpu/d3d12ma/`), the RCAS sharpening after AMD FidelityFX FSR 1 (MIT, `crates/wool-gpu/src/sharpen.rs`), the Rubik font (`crates/wool-gpu/src/overlay/painted/Rubik-OFL.txt`) and the Tabler icons (`apps/wool-launcher/ui/icons/LICENSE`).

## Credits

wooL is a fork of **[larp](https://github.com/gamingwithhomie/larp)** (Community Enhanced Fork). Most of the code is the work of the larp authors and contributors, and of the projects larp builds on. The license is unchanged.

### Upstream foundations

- **larp** (`GPL-3.0-or-later`), from the original commit `1c2a608` and the Community Enhanced Fork.
- **[VIctory](https://github.com/Marvisak/VIctory)** and contributors (`GPL-3.0-or-later`).
- **[Darner](https://github.com/tyr0nsur/Darner)** and contributors (`GPL-3.0-or-later`) for DualSense HID, button prompts, `nv-profile`, HDR10, exposure, AMD `amdxc64` fixes, phone audio, direct mouse camera, and Z-ROX controller hold.
- **[XCL](https://github.com/ivall/xcl)** and contributors (`GPL-2.0-only`) as behavioral reference.
