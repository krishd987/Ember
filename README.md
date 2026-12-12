# Ember

A small, fast control app for gaming laptops on Windows: performance modes, fan curves, live temperatures and keyboard/zone lighting. Its interface takes after a riced Linux desktop, with 23 colour themes, wallpaper galleries, and a theme that builds itself from your wallpaper.

Ember is an independent project and is not affiliated with any laptop maker.

## What it does

- **Overview:** CPU and GPU temperature, load, clocks and fan speed, a two-minute temperature graph, memory and storage use.
- **Performance:** Silent, Balanced and Turbo modes, plus an editable 8-point fan curve for each fan in each mode.
- **Lighting:** 12 effects with colour, speed and brightness controls, previewed on a drawing of your keyboard. On per-key RGB models (G732 for now) **Paint keys** lets you colour every key, the logo, lid strips and lightbar segments one by one, with brush, row, fill, picker, eraser, presets and undo. You choose when each zone (keyboard, logo, lightbar, lid, rear) lights up: while on, while asleep, at start-up and at shutdown. A list shows the other lighting devices Ember finds, such as a mouse or an SSD.
- **Themes:** 23 presets (Catppuccin, Rosé Pine, Kanagawa, Tokyo Night, Gruvbox, Nord and more), plus Auto from wallpaper. You can tweak colours, fonts, corners, glass, motion and layout; tweaks are saved per theme.
- **Tray:** closing the window keeps Ember in the tray, where you can switch modes. Run `Ember.exe --tray` to start hidden.

Keyboard shortcuts: `1` to `5` switch pages, `P` hides the interface so you can see the wallpaper, and `Esc` brings it back.

## Readings

**Settings → Where readings come from** shows the source of each reading: laptop firmware, the graphics driver, a Windows thermal sensor, or Demo mode. When Demo mode is on, a **Demo data** chip appears in the top bar. If Ember can't open the laptop's firmware interface, it shows **Readings only** and never substitutes simulated numbers.

## Safety

- Above 85 °C, a custom fan curve can never be slower than the factory curve. Ember raises those points for you.
- If the CPU or GPU stays at 95 °C or more for 10 seconds while a custom curve is on, Ember restores the factory curves.
- Ember only writes to models listed as verified in `crates/ember-hw/src/models.rs`. On any other model it only shows readings. See [docs/HARDWARE_TESTING.md](docs/HARDWARE_TESTING.md).

## Install

1. Go to the **Actions** tab, open the latest successful **Windows build** run, and download `Ember-windows-installer`. Tagged releases also attach the installer.
2. Run `Ember_x.y.z_x64-setup.exe`. It installs for the current user, with no admin prompt.
3. Version 1 is unsigned, so Windows SmartScreen may warn you. Choose **More info**, then **Run anyway**.

Ember appears in Start and in Windows search as **Ember**.

### Your own wallpapers

Drop images onto the Ember window, or use **Themes → Wallpaper → Open wallpaper folder**. Ember keeps them in:

```
%APPDATA%\app.ember.control\wallpapers\library
```

The Catppuccin themes also have a curated gallery. To fill it, put the images in `%APPDATA%\app.ember.control\wallpapers\personal` using the file names listed in `crates/ember-theme/presets/catppuccin-mocha.toml`, for example `swirly-painting.webp`. Ember doesn't ship any wallpapers.

## Build from source

You need Rust (stable) and Node.js 20 or newer.

```bash
cargo test -p ember-theme -p ember-hw
```

```bash
cd crates/ember-app && npx @tauri-apps/cli@2 build
```

The installer is written to `target/release/bundle/nsis/`. To try Ember without touching the hardware, turn on **Settings → Demo mode**.

To preview the interface without building, open `ui/index.html` in a browser. It runs against a simulated laptop.

## Layout

| Path | What it is |
| --- | --- |
| `crates/ember-theme` | Theme format, the 23 presets, contrast checks, auto palette from an image, CSS export |
| `crates/ember-hw` | Firmware calls for modes, fans and temperatures, lighting messages, fan-curve safety, simulator |
| `crates/ember-app` | The Tauri app: commands, tray, settings, sensor loop |
| `ui/` | The interface (plain HTML, CSS and JavaScript) |
| `tools/gen_presets.py` | Generates the preset files and `NOTICE.md` |

## Credits

The firmware and lighting protocol details come from studying [g-helper](https://github.com/seerge/g-helper) (GPL-3.0) and asusctl (MPL-2.0). No code was copied from either project. Palette credits and font licences are listed in [NOTICE.md](NOTICE.md).

Ember is released under the MIT licence.
