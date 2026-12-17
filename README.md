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

The workspace has 1,068 unit tests. Run them all with:

```powershell
cargo test --workspace
```

Or one part at a time, for example `cargo test -p wool-gpu`:

| Part | What it covers | Tests |
|---|---|---|
| `crates/wool-gpu` | Command streams and GPU memory, translated onto host D3D12 | 439 |
| `crates/wool-hle` | The system API surface the title imports | 241 |
| `crates/wool-shader` | Shader containers to host shaders | 148 |
| `crates/wool-game` | The title's containers, build identities and patches | 64 |
| `crates/wool-formats` | Texture layouts, compressed textures, audio codecs | 61 |
| `apps/wool` | Command-line front end: inspect, census, convert, run | 56 |
| `crates/wool-core` | Paths, logging, and the guard that keeps game data out of the source tree | 23 |
| `apps/wool-launcher` | The launcher window | 23 |
| `crates/wool-loader` | Runs the title's original x86-64 image inside the process | 10 |
| `crates/wool-pipeline` | Offline conversion of user-supplied game data, with a content-addressed cache | 3 |

Two tools have their own tests:

- **Audio** ([`tools/audio-tests`](tools/audio-tests/)): runs the real audio module and codec on 64-bit macOS or Linux, without the Windows renderer.
  `cargo test --locked --manifest-path tools/audio-tests/Cargo.toml --lib`
- **Frame report** ([`tools/frame-report`](tools/frame-report/)): compares frame timing between two parts of a log. Needs Python 3.9 or newer.
  `python -m unittest` (in that folder)

## Docs

In [`docs/`](docs/):

- [Setup and quick start](docs/setup-and-quickstart.md)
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

Bundled third-party code keeps its own license, next to it in the tree: D3D12 Memory Allocator (`crates/wool-gpu/d3d12ma/`), NVIDIA Image Scaling (`crates/wool-gpu/src/nis/`), the Rubik font (`crates/wool-gpu/src/overlay/painted/Rubik-OFL.txt`) and the Tabler icons (`apps/wool-launcher/ui/icons/LICENSE`).

## Credits

wooL is a fork of **[larp](https://github.com/gamingwithhomie/larp)** (Community Enhanced Fork). Most of the code is the work of the larp authors and contributors, and of the projects larp builds on. The license is unchanged.

### Upstream foundations

- **larp** (`GPL-3.0-or-later`), from the original commit `1c2a608` and the Community Enhanced Fork.
- **[VIctory](https://github.com/Marvisak/VIctory)** by Marvisak and contributors (`GPL-3.0-or-later`).
- **[Darner](https://github.com/tyr0nsur/Darner)** and contributors (`GPL-3.0-or-later`) for DualSense HID, button prompts, `nv-profile`, HDR10, exposure, AMD `amdxc64` fixes, phone audio, direct mouse camera, and Z-ROX controller hold.
- **[XCL](https://github.com/ivall/xcl)** by ivall and contributors (`GPL-2.0-only`) as behavioral reference.

### larp community contributors and maintainers

- **Core Reviewers, GPU, Shaders, Memory & Stability:** `@vanya890`, `@ZerefDragnee1l`, `@Kal0s-design`, `@weidana678-star`, `@snakeed`, `@erdtreefaithful`, `@yyc160`, `@kadiratesdev`, `@ambrosia-works`, `@Lakanya`, `@smacket-dev`, `@prikhi`, `@SteamEngineAmur`, `@ExzoTikStyle`, `@unluckiestly`, `@mikakod`, `@az1111mb`, `@HolyRoses`, `@DriifterSelf`, `@Logan1h`, `@iws322112`, `@rtho782`, `@kirksw`
- **AMD RDNA Debugging, Live-Quads Breakthrough & Community Forks:** `@Dyll-Dot`, `@Skilletz-ttv`, `@Spo7ty`, `@iceboerg00` (`larp-amd`), `@Bov3rs` (`larp-amd`), `@Zelbrad` (`VIda-LARP`), `@StormicK` (`larp-amd-linux`), `@MrStuffnStuff` ([`MrStuffnStuff/larp-amd-linux`](https://github.com/MrStuffnStuff/larp-amd-linux)).
- **Linux / SteamOS / Proton:** `@cadae`, `@r32601366`.
- **Controls, Input, Ultrawide, UI & Localisation:** `@greedtv92`, `@IndianStalker`, `@Kassadd`, `@860776819`, `@Logard0`, `@Lynat1k`, `@Wraithstalker90`, `@H-Bole`, `@Magn-coder`, `@SheppardX`, `@Omnicrash`, `@compl3xity1337`.
- **Fluxer Community Moderators:** **Xinsys** (`Xinsys#6772`) and **NotPecunia** (`9soqko#7988`).
