# Controls, Mouse & Keyboard, DualSense & Trainer Guide

---

## 1. Mouse & Keyboard (`WOOL_CONTROLS=auto|mnk|pad`)

wooL reads the mouse with Raw Input (`WM_INPUT`): mouse camera look, mouse triggers, scroll-wheel cycling, PC keyboard key-cap prompts, and customizable `controls.ini` keybinds, on top of keyboard-as-gamepad buttons.

### Capturing & Releasing the Mouse
- In `auto`, an active physical controller takes priority. Keyboard/mouse mapping returns after the last active pad has been idle for 300 ms, or immediately when it disconnects. `mnk` keeps the configured bindings available regardless of past controller input.
- While captured, a sampled short button/trigger press remains available to the next current pad reading for up to 100 ms. This does not change key bindings, extend mouse movement or generate repeated presses.
- **Capture mouse:** Wait for startup shader compilation to finish, then **left-click inside the game window** (when no controller is active, or anytime when `WOOL_CONTROLS=mnk`).
- **Release mouse:** Open the wooL settings menu (**`Ctrl+F1`** or **`Shift+F1`**, or the pause menu's **wooL Settings** row) or **`Alt+Tab`** out of the window.

### Default PC Keyboard & Mouse Bindings

| Action | Default Key / Mouse Button | Controller Equivalent |
|---|---|---|
| **Move / Steer** | `W` `A` `S` `D` | Left Stick |
| **Camera Look / Aim** | **Mouse Movement** *(or `I` `J` `K` `L`)* | Right Stick |
| **Shoot / Accelerate (Gas)** | **Left Mouse Button** *(or `X`)* | Right Trigger (`RT`) |
| **Aim / Brake / Reverse** | **Right Mouse Button** *(or `Z`)* | Left Trigger (`LT`) |
| **Sprint** | `Left Shift` | `A` |
| **Confirm / Accept** | `Enter` | `A` |
| **Jump / Handbrake** | `Space` | `X` |
| **Reload / Cancel / Back** | `R` / `Backspace` | `B` |
| **Enter / Exit Vehicle** | `F` | `Y` |
| **Interact / Context** | `E` | D-Pad Right |
| **Weapon Wheel** | `Tab` / **Mouse Side Button 4** | Left Bumper (`LB`) |
| **Take Cover** | `Q` / **Mouse Side Button 5** | Right Bumper (`RB`) |
| **Cycle Weapons / D-Pad Left-Right** | **Mouse Scroll Wheel** | D-Pad Left / Right |
| **Crouch / Stealth** | `Left Ctrl` | Left Stick Click (`L3`) |
| **Look Behind** | `C` / **Middle Mouse Click** | Right Stick Click (`R3`) |
| **Focus / Special** | `CapsLock` *(default; configurable as `focus` in `controls.ini`)* | Left + Right Stick Click (`LS+RS`) |
| **Phone / D-Pad** | `1` `2` `3` `4` *(or Arrow Keys)* | D-Pad Up / Down / Left / Right |
| **Camera Mode / View** | `V` | View / Select |
| **Pause / Map** | `Esc` / `P` / `M` | Menu / Start |
| **wooL Settings Menu** (called the `F1` menu in these docs) | **`Ctrl+F1`** / **`Shift+F1`**, or the pause menu's **wooL Settings** row | `View` + `Menu`, or `LB` + `RB` + `View`; or the pause menu's **wooL Settings** row |
| **First-person view** (on / off) | **`F1`** or **`F3`** | A short click of the Right Stick (`R3`, under ¼ s); a longer hold stays Look Behind |
| **wooL Performance Overlay** | **`F2`** | — |
| **Borderless Window Toggle** | **`Alt + Enter`** | — |

### Controls profiles
`F1` → Controls starts with a **Controls profile** row. **Modern PC (default)** is the built-in layout above (the ini names follow the controller's buttons: `sprint` is A, `jump` is X, `crouch` is L3). **Classic PC** maps traditional PC action-game keys onto the title's Default pad scheme so the in-game *effects* match: `Shift` runs (L3, not A), `Space` jumps (A, not X), `Ctrl` crouches (B, not L3), `F`/`E` interact or enter (Y), `Q` takes cover (RB), `Tab` is the loadout (LB), `C` looks behind (R3), `Caps Lock` is Focus, `Mouse3`/`B` melee (X), `V`/`M` the map (View), `T` the phone, and — in a vehicle — `G` horn (L3), `Q` radio / vehicle menu (D-pad Left), `H` headlights (B), `Space` handbrake (A); in an aircraft's pilot seat the flight keys (below); `Mouse4` / `Mouse5` held for the puzzle drag (below). A `profile = classic` file written before those keys existed stays Classic PC and takes them at the next start. Picking a preset replaces every binding (sensitivity and the other options stay); changing even one binding turns the profile into **Custom**. It is saved as `profile = modern|classic|custom` in `controls.ini`; a file without that line is Modern PC when it binds nothing, Classic PC when it holds exactly that layout, and Custom otherwise, so existing files keep working unchanged. This Classic PC mapping is for the title's **Default** control scheme (not Classic).

### Sharing `F1` settings (export / import)
`F1` → General → **Export settings** writes every `F1` setting to `wool-settings-export.ini` beside `settings.ini` and shows it in Explorer; **Import settings** (same tab) reads such a file chosen in the Windows file dialog and applies it through the menu's own save. The file has `[wool-settings]` (`format`, `version = 1`), `[settings]` (the `settings.ini` options), `[menu]` (the menu's own options and start options) and `[controls]` (profile, mouse options, keyboard driving and, for a Custom profile, every binding). Unknown keys are ignored; invalid values are skipped, and the result line says how many were applied, skipped and ignored and whether some wait for the next start. Never exported or imported: folders and paths (`pipeline_cache_dir`, anything `*_dir` / path / DLL / device-like), and the memory budgets (`stream_budget`, `card_budget`), which depend on the machine. An option fixed by an environment variable or the command line is skipped.

### Optional Vehicle Controls (off by default)
- **Keyboard driving** (`keyboard_driving = 1` in `controls.ini`, or `WOOL_KEYBOARD_DRIVING=1`): in the driver's seat (not aircraft), `W` / `S` are gas / brake, `Shift` / `Ctrl` lean, and the right / left mouse buttons are `LB` / `RB`.
- **No vehicle camera auto-center** (`vehicle_auto_center = 0`, or `WOOL_VEHICLE_AUTO_CENTER=0`): in a vehicle the camera stays where you left it.

- **Horn / radio / headlights** (`horn = G`, `radio_wheel = Q`, `headlights = H` in `controls.ini`; unbound by default): while driving with `keyboard_driving` on, hold to sound the horn (`LS`), send D-pad Left (radio on foot, indicator / vehicle menu at the wheel), or toggle headlights (`B`). The key's on-foot action is replaced at the wheel.

- **Pilot-seat flight keys** (`flight_throttle_up/down`, `flight_yaw_left/right`, `flight_pitch_down/up`, `flight_roll_left/right`, `flight_fire`, `flight_gear`; unbound by default, the **Classic PC** profile binds the keys below): in the pilot's seat of a plane or helicopter the keys send the pad inputs of the game's aircraft scheme: throttle / climb `RT`, brake / descend `LT`, yaw left / right `X` / `B`, pitch and roll on the left stick, fire `RB`, landing gear `L3`. Classic PC profile defaults (plus the numpad as alternates): `W` or `Num8` nose down, `S` or `Num5` nose up, `A` or `Num4` roll left, `D` or `Num6` roll right, `Q` or `Num7` yaw left, `E` or `Num9` yaw right, `Num+` / `Num-` throttle up / down (`LMB` / `RMB` are `RT` / `LT` as always), `Space` or `Num0` fire, `G` landing gear. NumLock must be on for the numpad keys. A key bound to flying does only that while flying; `LMB` / `RMB` stay `RT` / `LT`. `flight_mouse = 1` (or `WOOL_FLIGHT_MOUSE=1`, off by default) flies pitch / roll with the mouse instead of turning the camera. Not yet verified in game: the aircraft pad mapping follows the scheme described in upstream PRs #482 and #794.

These need build 1.0.2.1 (checked at start) and change nothing when left off.

### Puzzle drag (swipe / drag / turn minigames)
Mouse movement normally feeds the right stick as a *speed* (it springs back to the center about 40 ms after the mouse stops) or, with `WOOL_MOUSE_CAMERA=direct`, the camera only; the move keys give the left stick eight full-length directions. Minigames that want a stick *held* at an angle, pushed part-way, or turned round smoothly are hard that way.

`left_stick_drag` / `right_stick_drag` (unbound by default; the **Classic PC** profile binds `Mouse4` / `Mouse5`, the side buttons): hold the key and move the mouse; that stick follows the mouse like a thumb on the stick, stays where you leave it while the key is held, and recenters on release. Circling the mouse turns the stick round its rim. The camera pauses while a drag key is held. `stick_drag_range` (mouse counts from center to a full stick, default 400; `WOOL_STICK_DRAG_RANGE`) sets how far to move. A side button bound to a drag no longer presses `LB` / `RB` (Tab / Q still do in the Classic PC profile).

### Customizing Keybinds & Sensitivity (`controls.ini`)
The release has a `controls.ini` in your **`wooL\`** folder, and the launcher points the game at it. Edit it in one of three ways:
1. The launcher's **Controls** page: click a key, then press the new one.
2. **F1 → Controls** in the game, which saves it live.
3. By hand, in a text editor (then restart the game). [`docs/controls.example.ini`](controls.example.ini) lists every key with its meaning.

Updates never overwrite your `controls.ini`.

### Showing PC Key-Cap Button Prompts In-Game
With `WOOL_PROMPTS=auto` (the default) key caps are chosen at start when `WOOL_CONTROLS=mnk` is set or no controller is connected. To force them anyway (for example with a pad plugged in), pick **Keys** under **F1 → Controls → Controller**, or set `WOOL_PROMPTS=keys` (see [how to set a variable](environment-variables.md#2-environment-variables-wool_)).

---

## 2. PlayStation DualSense / DualSense Edge / DualShock 4

`wool.exe` has its own **HID reader** for PlayStation pads, over **both USB and Bluetooth** — no third-party remappers needed.

> [!IMPORTANT]
> **The release ships `bin\SDL3.dll`, so by default pads are read through SDL (section 3), and SDL gives a DualSense no adaptive triggers and no light bar effects.** To use the HID reader and get them, set `WOOL_SDL_PATH` to an empty folder (for example `set WOOL_SDL_PATH=C:\wooL-no-sdl` after making that folder; see [how to set a variable](environment-variables.md#2-environment-variables-wool_)). Renaming `SDL3.dll` works too, but the next update puts it back.

1. **Close DS4Windows and Steam completely** before launching! Both tools intercept or create virtual Xbox controllers that conflict with native HID polling.
2. Connect your DualSense or DualShock 4 via USB or Bluetooth and press **Play** in the launcher.
3. **PlayStation Prompts** (`Cross`, `Circle`, `Square`, `Triangle`, `L1`–`R2`, `Touchpad`) activate **automatically** when `WOOL_PROMPTS=auto` detects a PlayStation controller.
4. **Full PS5 DualSense Features** activate **automatically** whenever a PlayStation pad is connected — including pads woken from sleep or plugged in **after** `wooL` starts (game build `1.0.2.1`; Xbox controllers keep their own rumble and trigger behavior while no PlayStation pad is connected, and `WOOL_PROMPTS=auto` is still chosen once at start):
   - **Adaptive Triggers** (`WOOL_DS_TRIGGERS=1`, default auto): byte-accurate PS5 trigger effects (`Weapon`, `Feedback`, `MultiFeedback`, `Slope`, `Vibration`, `MultiVibration`) on L2 & R2 over USB and Bluetooth. Active triggers are automatically released (`0x05`) and rumble motors stopped when the game exits so triggers do not stay stiff.
   - **R2 Vehicle Throttle Notch** & **PS5 Rumble Curve**: authentic PS5 70% R2 car throttle bump and PS5 dual-motor rumble split.
   - **Dynamic Light Bar**: follows the title's live PS5 light bar effects (e.g. flashing red/blue police lights) unless overridden via `WOOL_DS_LIGHTBAR`.
   - **USB Audio Haptics (`PadHaptics`)** (`WOOL_DS_HAPTICS=1`, default auto): streams the title's `PadHaptics` submix to channels 3–4 (the actuators) of the 4-channel USB DualSense audio endpoint when connected over USB. Channels 1–2 are zeroed, so the **DualSense built-in speaker stays silent**.
   - **Not with `SDL3.dll`:** the trigger effects and the light bar are sent by wooL's own HID reader, which only runs while pads are read through XInput. If `SDL3.dll` is in `wooL\bin\` (or in the folder `WOOL_SDL_PATH` names) and starts, SDL becomes the pad source and reads the gamepads it recognizes, a DualSense included, and wooL's HID reader is not started, so the triggers and light bar get nothing from the game. The run's log tells which path is active: `host pads: from SDL <version> (<path>)` means SDL, while `PlayStation pad connected` and `PlayStation pad active: ...` mean the HID reader. To get them, remove or rename `SDL3.dll`, or point `WOOL_SDL_PATH` at an empty folder.
5. **Optional customization** ([how to set a variable](environment-variables.md#2-environment-variables-wool_)):
   - `WOOL_DS_LIGHTBAR=FF0080` (override dynamic light bar with a fixed hex RGB color, `'off'`, or `red`/`amber`/`magenta`/`white`)
   - `WOOL_HAPTICS_GAIN_DB=8.0` (adjust USB actuator haptics gain in dB; set `WOOL_DS_HAPTICS=0` to disable)
   - `WOOL_DS_TRIGGER_RUMBLE=wall` (use rigid wall instead of 28–80 Hz vibration for scalar trigger rumble fallback)
   - `WOOL_PROMPTS=xbox` (if you prefer Xbox ABXY icons on a PlayStation pad)

---

## 3. Other Controllers via SDL3 (Switch Pro, 8BitDo, Generic Bluetooth/USB Pads)

Without `SDL3.dll`, `wool.exe` reads pads through **XInput**, which only sees Xbox controllers (and pads that pretend to be one). A Nintendo Switch Pro Controller, 8BitDo pads in Switch/Android mode, or a generic Bluetooth gamepad can work everywhere else in Windows and still do nothing in the game.

`wool.exe` reads those through **SDL3**'s gamepad API. It loads `SDL3.dll` at startup from beside `wool.exe` (or from the folder `WOOL_SDL_PATH` names). **The release ships it in `bin\`**, so this works with nothing to install.

1. Start the game as usual. The run's log says which reader is in use:
   - with SDL, when a pad connects: `host pads: connected: <pad name>`
   - without it: `host pads: from XInput, which sees no DualShock 4 or DualSense: SDL3.dll not loaded from …`
2. To use your own SDL build instead, put its `SDL3.dll` in a folder and set `WOOL_SDL_PATH` to that folder (wooL is built against SDL 3.4's headers; take a 3.4.x or newer [SDL release](https://github.com/libsdl-org/SDL/releases)).
3. As with the DualSense, close Steam (Steam Input) and remappers such as DS4Windows / BetterJoy, so the pad isn't seen twice.

Notes:
- **Button prompts are chosen once at start.** If the pad is connected after the game has picked its prompts, `WOOL_PROMPTS=auto` can show keyboard key caps. Force the style you want: **F1 → Controls → Controller**, or `WOOL_PROMPTS=xbox`. Also make sure `WOOL_CONTROLS` is not `mnk`.
- **Input starts once pipeline compilation reaches 100 %**, the same as for any pad.
- **A DualSense read by SDL gets no adaptive triggers or light bar effects** (see section 2). If you only play with a PlayStation pad, point `WOOL_SDL_PATH` at an empty folder.

### Nintendo Layout: Buttons by Printed Letter Instead of Position

SDL reports face buttons **by position**: the bottom button is Xbox **A**, which on a Nintendo pad is printed **B**. So when the game shows "A", you press the button labelled B (and X/Y are swapped the same way). The shoulders, triggers, `+`/`−` and stick clicks already line up (L/R = LB/RB, ZL/ZR = LT/RT, `+` = Menu, `−` = View).

To have the printed letters match the on-screen Xbox letters instead, give SDL a mapping with A↔B and X↔Y swapped. SDL reads `SDL_GAMECONTROLLERCONFIG` from the environment when it starts: set it in PowerShell, then start `wool-launcher.exe` from that same window. It covers the **Nintendo Switch Pro Controller** over Bluetooth (`0500…`) and USB (`0300…`):

```powershell
$env:SDL_GAMECONTROLLERCONFIG = "0500b7e67e0500000920000000006803,Nintendo Switch Pro Controller,a:b1,b:b0,back:b4,dpdown:h0.4,dpleft:h0.8,dpright:h0.2,dpup:h0.1,guide:b5,leftshoulder:b9,leftstick:b7,lefttrigger:a4,leftx:a0,lefty:a1,rightshoulder:b10,rightstick:b8,righttrigger:a5,rightx:a2,righty:a3,start:b6,x:b3,y:b2,misc1:b11,`n0300b7e67e0500000920000000006803,Nintendo Switch Pro Controller,a:b1,b:b0,back:b4,dpdown:h0.4,dpleft:h0.8,dpright:h0.2,dpup:h0.1,guide:b5,leftshoulder:b9,leftstick:b7,lefttrigger:a4,leftx:a0,lefty:a1,rightshoulder:b10,rightstick:b8,righttrigger:a5,rightx:a2,righty:a3,start:b6,x:b3,y:b2,misc1:b11,"
```

- The mapping is SDL's own default for this pad with only `a`/`b` and `x`/`y` exchanged; `` `n `` separates the two lines.
- Other pads have their own GUID (the first field). Take that pad's default SDL mapping and swap the same four entries.
- Remove the line to go back to positional buttons. It is read only at startup.
- To keep it for every start, add `SDL_GAMECONTROLLERCONFIG` to your Windows user's environment variables with the same value (one mapping per line there is not possible, so keep only your pad's mapping).

---

## 4. Native `mods\` Loader & Trainers (WorldSmith / Z-ROX / Kerosene)

`wool.exe` loads `.dll` and `.asi` mods natively at startup — no `xinput1_4.dll` proxy needed:

1. Create a **`mods`** folder inside your `wooL\` folder (`wooL\mods\`).
2. Drop your trainer `.dll` or `.asi` (e.g., `worldsmith.dll`) into `wooL\mods\`.
3. **Z-ROX Controller Hold (`WOOL_TRAINER=1`):** When `WOOL_TRAINER=1` is set, `wool.exe` maps the shared Z-ROX memory page (`0x5A52_4F58_0000`) so navigating the Z-ROX menu on a gamepad pauses D-Pad / A / B / LB / RB inputs in-game automatically.
4. Set `WOOL_NO_MODS=1` if you want to temporarily boot with all mods disabled.
