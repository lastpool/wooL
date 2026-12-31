# Controls, Mouse & Keyboard, DualSense & Trainer Guide

---

## 1. Mouse & Keyboard (`WOOL_CONTROLS=auto|mnk|pad`)

The stock build only supported keyboard-as-gamepad buttons with no mouse input. Our **Enhanced Fork (v2+)** adds Raw Input (`WM_INPUT`) mouse camera look, mouse triggers, scroll-wheel cycling, PC keyboard key-cap prompts, and customizable `controls.ini` keybinds.

### Capturing & Releasing the Mouse
- In `auto`, an active physical controller takes priority. Keyboard/mouse mapping returns after the last active pad has been idle for 300 ms, or immediately when it disconnects. `mnk` keeps the configured bindings available regardless of past controller input.
- While captured, a sampled short button/trigger press remains available to the next current pad reading for up to 100 ms. This does not change key bindings, extend mouse movement or generate repeated presses.
- **Capture mouse:** Wait for startup shader compilation to finish, then **left-click inside the game window** (when no controller is active, or anytime when `WOOL_CONTROLS=mnk`).
- **Release mouse:** Open the wooL settings menu (**`Ctrl+F1`** or **`Shift+F1`**, or the pause menu's **wooL Settings** row) or **`Alt+Tab`** out of the window.

### Default PC Keyboard & Mouse Bindings

| Action | Default Key / Mouse Button | Xbox Equivalent |
|---|---|---|
| **Move / Steer** | `W` `A` `S` `D` | Left Stick |
| **Camera Look / Aim** | **Mouse Movement** *(or `I` `J` `K` `L`)* | Right Stick |
| **Shoot** | **Left Mouse Button** | Right Trigger (`RT`) |
| **Aim** | **Right Mouse Button** | Left Trigger (`LT`) |
| **Gas / Brake** (keyboard driving) | `W` / `S` | `RT` / `LT` |
| **Sprint** | `Shift` | `A` |
| **Confirm / Accept** | `Enter` | `A` |
| **Jump** | `Space` *(or `X`)* | `X` |
| **Handbrake** | `Space` | `A` |
| **Reload / Cancel / Back** | `R` / `Backspace` | `B` |
| **Enter / Exit Vehicle** | `F` | `Y` |
| **Interact / Context** | `E` | D-Pad Right |
| **Weapon Wheel** | `Tab` / **Mouse Side Button 4** | Left Bumper (`LB`) |
| **Take Cover** | `Q` / **Mouse Side Button 5** | Right Bumper (`RB`) |
| **Next / Previous Weapon** | **Mouse Scroll Wheel** | — |
| **Crouch / Stealth** | `Ctrl` | Left Stick Click (`L3`) |
| **Look Behind** | `C` / **Middle Mouse Click** | Right Stick Click (`R3`) |
| **Focus / Special** | `CapsLock` | Left + Right Stick Click (`LS+RS`) |
| **Quick Throw / Detonate** | `G` | — |
| **Switch Shoulder** (aiming on foot) | `X` | — |
| **Dive** (swimming) | `Ctrl` | — |
| **Horn / Headlights** (driving) | `N` / `H` | `L3` / — |
| **Aircraft: yaw / nose down, up / landing gear** | `Q` `E` / `Shift` `Ctrl` / `G` | `X` `B` / Left Stick / `L3` |
| **Mouse on the right stick** (minigames) | hold `Alt` | Right Stick |
| **Phone / D-Pad** | Arrow Keys *(or `1` `2` `3` `4`)* | D-Pad Up / Down / Left / Right |
| **Camera Mode / View** | `V` | View / Select |
| **Pause / Map** | `Esc` / `P` / `M` | Menu / Start |
| **wooL Settings Menu** (called the `F1` menu in these docs) | **`Ctrl+F1`** / **`Shift+F1`**, or the pause menu's **wooL Settings** row | `View` + `Menu`, or `LB` + `RB` + `View`; or the pause menu's **wooL Settings** row |
| **First-person view** (on / off) | **`F1`** or **`F3`** | A short click of the Right Stick (`R3`, under ¼ s); a longer hold stays Look Behind |
| **wooL Performance Overlay** | **`F2`** | — |
| **Problem report** (a folder in `reports\`) | **`F9`** | — |
| **Borderless Window Toggle** | **`Alt + Enter`** | — |

### Which file your keys are in
**`controls.ini`**, in the `wooL\` folder, is the one file with your keys and mouse options, the same as in every version up to 0.1.4. `F1` → Controls and the launcher's Keys page change it, you can edit it by hand while the game runs (it is taken within a second), and an update never touches it.

| Files there | What plays |
|---|---|
| `controls.ini` | It, all of it |
| `controls.ini` and `bindings.ini` | `controls.ini`. `bindings.ini` is not read, so the two can never disagree |
| `bindings.ini` alone | Its keys are written into a new `controls.ini` once; that counts from then on, and `bindings.ini` stays as it is |
| Neither | The defaults above. `controls.ini` is made at your first change |

A `controls.ini` from 0.1.4 or before is read as it was meant there: what you changed stays yours (keys, both sensitivities, the wheel's direction, the inverted axis, the camera), and what you left alone has the default of this version. The first change from the menu or the launcher adds `version = 2`: from then on each line says exactly what it says, and lines of old defaults become comments. Your own comments stay, and 0.1.4 can still read the file; `keyboard_driving` and `vehicle_auto_center` are always written out, because 0.1.4 has them the other way round when there is no line.

**A key you give to something else does only that.** Several actions have a key now that they did not have in 0.1.4 (horn, headlights, quick throw, switch shoulder, dive, the aircraft's keys), and some have a second one. Such a default key goes away where you gave it to another action. To have it on both, choose it for both. The same goes for wooL's own keys while you play: `F5` (the keys as on foot in any seat), `F6` (frees the mouse pointer), `F4` (the camera's auto-center in a vehicle), `[` and `]` (mouse sensitivity) and `F9` (problem report).

**Shoot and aim** have a mouse button and, if you like, a key beside it. A new mouse button takes the place of the old one, so for a left-handed mouse give shoot `Mouse2` and aim `Mouse1`; aiming at the wheel goes with it (`vehicle_aim` in the file sets it apart).

With `WOOL_MNK_BINDINGS` set to a file of the `bindings.ini` kind, that file plays instead and the menu cannot change the keys.

### Key layouts
`F1` → Controls → **Key layout**. **Modern PC (default)** is the layout above; its buttons follow the control scheme chosen in the game's own settings, whichever it is (so there is no separate layout for the shooter schemes). **Classic PC** maps traditional PC action-game keys onto the title's **Default** scheme so the in-game *effects* match: `Shift` runs (L3, not A), `Space` jumps (A, not X), `Ctrl` crouches (B, not L3), `F`/`E` interact or enter (Y), `Q` takes cover (RB), `Tab` is the loadout (LB), `C` looks behind (R3), `Caps Lock` is Focus, `Mouse3`/`B` melee (X), `V`/`M` the map (View), `T` the phone, `G` walks, and — in a vehicle — `G` horn, `Q` radio / vehicle menu, `H` headlights, `Space` handbrake; in an aircraft's pilot seat the flight keys (below); `Mouse4` / `Mouse5` held for the puzzle drag (below). Picking a layout replaces every key and keeps the options; changing a single key makes it **Custom**. With other keys for the buttons on foot than Modern PC's, each key presses the button it is named for, as in 0.1.4; `auto_pad_layout = 1` or `0` in the file says it yourself.

**Mouse & keyboard** in the same tab turns them off and on while you play; off, only the controller works. With **Controls** set to **Keyboard & mouse** they are always on, whatever the switch says.

### Buttons in the `F1` menu
| Row | Xbox / PlayStation | Keyboard |
|---|---|---|
| A value out of several (with arrows) | Left / right on the D-pad or stick | `Left` / `Right` |
| A switch, on or off | `A` / Cross | `Enter` |
| Something to be done (a key, export, import, reset, preset) | `A` / Cross | `Enter` |
| Back to the default, any row that has one | `X` / Square | `Space` |

The other buttons do nothing to the row. The line at the bottom of the menu names the ones that count for the row you are on.

### Saving changes on leaving the menu
Most options take effect at once. Those that make the game build its picture's resources again (the upscaler and its mode, shadows, hair, fog, ground and so on) change in the menu only and get a pink dot; the note on the right says so. Leaving the menu with such a change asks **Save changes?**: **Yes** writes them to `settings.ini` and applies all of them together, behind a page that says so for a moment; **No** puts back every option changed since the menu was opened, those that took effect at once too (key bindings and NVIDIA's shader heap stay). Options for the next start are saved at once.

Options that wait for the next start (the resolution, HDR, Max Ray Tracing and so on) are kept at once and get a pink dot too. Leaving the menu with one of them changed asks **Restart the game now?** and names them; the cursor stands on **No**. **Yes** ends the game as its own exit does, the launcher makes the shaders the change needs and starts the game again; progress since the last save is lost. **No** keeps the choice for the next start and is not asked again until another such change. After **Save changes?** where there are changes of both kinds. Only with the launcher open: a game started by a script or by `wool.exe` itself shows the dot alone.

### Sharing `F1` settings (export / import)
`F1` → General → **Export settings** writes every `F1` setting to `wool-settings-export.ini` beside `settings.ini` and shows it in Explorer; **Import settings** (same tab) reads such a file chosen in the Windows file dialog and applies it through the menu's own save. The file has `[wool-settings]` (`format`, `version = 1`), `[settings]` (the `settings.ini` options), `[menu]` (the menu's own options and start options) and `[controls]` (the layout, mouse options, keyboard driving and every key; an export of 0.1.4 is read as it was meant there). Unknown keys are ignored; invalid values are skipped, and the result line says how many were applied, skipped and ignored and whether some wait for the next start. Never exported or imported: folders and paths (`pipeline_cache_dir`, anything `*_dir` / path / DLL / device-like), and the memory budgets (`stream_budget`, `card_budget`), which depend on the machine. An option fixed by an environment variable or the command line is skipped.

### Vehicles
- **Keyboard driving** (on; `keyboard_driving = 0` turns it off): in the driver's seat (not aircraft), `W` / `S` are gas / brake, `Shift` / `Ctrl` lean, and the mouse buttons that shoot and aim on foot do so here.
- **Camera auto-center** (`vehicle_auto_center`, `auto`): the camera goes back behind the vehicle 1.5 s after the mouse moved it; `0` leaves it where you put it, `1` is the game's own. `F4` goes round the three while you play (`Alt+F4` still closes the game). It counts with a controller alone too, and with **Mouse & keyboard** off.
- **Horn / radio / headlights** (`horn = N`, `radio_wheel`, no key, `headlights = H`): while driving, hold to sound the horn, send D-pad Left (the indicator / vehicle menu at the wheel), or toggle the headlights. The horn's and the radio's key do only that at the wheel.
- **Pilot-seat keys** (`flight_*`): `Q` / `E` yaw, `Shift` / `Ctrl` nose down / up, `G` landing gear; `W` / `S` are then throttle / climb and brake / descend, `A` / `D` roll, `Space` fires. `flight_throttle_up/down`, `flight_roll_left/right` and `flight_fire` add keys of your own for those. Give nose down and up to `W` and `S` themselves, as Classic PC does, and those stay on the stick, with the throttle on `Num+` / `Num-` and the mouse buttons. A key bound to flying does only that while flying. NumLock must be on for the numpad keys. `flight_mouse = 1` flies pitch / roll with the mouse, by your `sensitivity`, instead of turning the camera.

These need build 1.0.2.1 (checked at start).

### Walking, punching, aiming
- **Walk** (`walk`, no key): hold it to walk; the left stick is shortened to `walk_scale` (0.4).
- `lmb_melee = 1`: on foot and unarmed, the mouse button that shoots also punches; never with a weapon in hand.
- `ads_sensitivity` (0.1 to 2, 1): the look's sensitivity while a weapon is aimed on foot, against `sensitivity`.

### Puzzle drag (swipe / drag / turn minigames)
In minigames with a locked camera, and while `Alt` is held, the mouse already places the right stick and it stays where you leave it. `left_stick_drag` / `right_stick_drag` (no key; **Classic PC** has them on `Mouse4` / `Mouse5`) do that at any time for the stick you choose: hold the key and move the mouse; the stick follows like a thumb on it, stays while the key is held, and goes back to the middle on release. Circling the mouse turns it round its rim. The camera pauses meanwhile. `stick_drag_range` is how many counts of the mouse make a full stick (50 to 5000, 400).

### Editing `controls.ini` by hand
Copy [`docs/controls.example.ini`](controls.example.ini) into your main **`wooL\`** folder as **`controls.ini`**, or change anything in the menu once and it is made. Several keys for one action are separated by commas; `none` takes the key away.

### Showing PC Key-Cap Button Prompts In-Game
With `WOOL_PROMPTS=auto` (the default) key caps are chosen at start when `WOOL_CONTROLS=mnk` is set or no controller is connected. To force them anyway (for example with a pad plugged in), pick **Keys** under **F1 → Controls → Controller**, or set (see [how to set a variable](environment-variables.md#2-environment-variables-wool_)):
```powershell
$env:WOOL_PROMPTS = 'keys'
```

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

Enhanced `wool.exe` loads `.dll` and `.asi` mods natively at startup — no `xinput1_4.dll` proxy needed:

1. Create a **`mods`** folder inside your `wooL\` folder (`wooL\mods\`).
2. Drop your trainer `.dll` or `.asi` (e.g., `worldsmith.dll`) into `wooL\mods\`.
3. **Z-ROX Controller Hold (`WOOL_TRAINER=1`):** When `WOOL_TRAINER=1` is set, `wool.exe` maps the shared Z-ROX memory page (`0x5A52_4F58_0000`) so navigating the Z-ROX menu on a gamepad pauses D-Pad / A / B / LB / RB inputs in-game automatically. Off by default; a DualSense counts like an Xbox pad.
4. Set `$env:WOOL_NO_MODS = '1'` if you want to temporarily boot with all mods disabled, or create an empty `mods\all-off.txt` to keep them off until you delete it.

The release launcher does all of this on its **Mods** page: drop a mod or a ZIP on it, turn mods on and off, set their order, and put back removed ones (they stay in `mods\removed\`). Rebuilt `.rpf` archives go to `mods\rpf\`, at the place they have in the game folder.

Mods load once the game is mapped and ready, just before it starts. A stand-in for a Windows DLL (`winmm.dll`, `dxgi.dll`, `dwmapi.dll`, `xinput1_4.dll`...) loads at the very start, and so does a `winmm.dll` beside `wool.exe`. If a mod only works when it is there from the very start, write its file name into `mods\load-early.txt`, one name a line; `*` loads all of them at the very start, as before.
