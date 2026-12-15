# Ember

A small, fast control app for gaming laptops on Windows and Linux: performance modes, fan curves, live temperatures and keyboard/zone lighting. Its interface takes after a riced Linux desktop, with 23 colour themes, wallpaper galleries, and a theme that builds itself from your wallpaper.

Ember is an independent project and is not affiliated with any laptop maker.

## What it does

- **Overview:** CPU and GPU temperature, load, clocks and fan speed, a two-minute temperature graph, memory and storage use.
- **Performance:** Silent, Balanced and Turbo modes, plus an editable 8-point fan curve for each fan in each mode.
- **Lighting:** 12 effects with colour, speed and brightness controls, previewed on a drawing of your keyboard. On per-key RGB models (G732 for now) **Paint keys** lets you colour every key, the logo, lid strips and lightbar segments one by one, with brush, row, fill, picker, eraser, presets and undo. You choose when each zone (keyboard, logo, lightbar, lid, rear) lights up: while on, while asleep, at start-up and at shutdown. A list shows the other lighting devices Ember finds, such as a mouse or an SSD.
- **Themes:** 23 presets (Catppuccin, Rosé Pine, Kanagawa, Tokyo Night, Gruvbox, Nord and more), plus Auto from wallpaper. You can tweak colours, fonts, corners, glass, motion and layout; tweaks are saved per theme.
- **Tray:** closing the window keeps Ember in the tray, where you can switch modes. Start it with `--tray` to start hidden (`Ember.exe --tray` on Windows, `Ember --tray` on Linux).

Keyboard shortcuts: `1` to `5` switch pages, `P` hides the interface so you can see the wallpaper, and `Esc` brings it back.

## Readings

**Settings → Where readings come from** shows the source of each reading: laptop firmware, the graphics driver, a Windows thermal sensor, Linux kernel drivers, or Demo mode. When Demo mode is on, a **Demo data** chip appears in the top bar. If Ember can't open the laptop's firmware interface, it shows **Readings only** and never substitutes simulated numbers.

## Safety

- Above 85 °C, a custom fan curve can never be slower than the factory curve. Ember raises those points for you.
- If the CPU or GPU stays at 95 °C or more for 10 seconds while a custom curve is on, Ember restores the factory curves.
- Ember only writes to models listed as verified in `crates/ember-hw/src/models.rs`. On any other model it only shows readings. See [docs/HARDWARE_TESTING.md](docs/HARDWARE_TESTING.md).

## Install

Download the file for your system from the [latest release](https://github.com/krishd987/Ember/releases/latest).

### Windows

1. Run `Ember_x.y.z_x64-setup.exe`. It installs for the current user, with no admin prompt.
2. Ember is unsigned, so Windows SmartScreen may warn you. Choose **More info**, then **Run anyway**.

Ember appears in Start and in Windows search as **Ember**.

### Linux

Ember talks to the laptop through the kernel's own laptop driver (`asus-nb-wmi`, in every mainstream kernel) and needs no daemon. Kernel 6.1 or newer is recommended for custom fan curves.

| Distribution | File | Install |
| --- | --- | --- |
| Debian, Ubuntu, Mint, Pop!_OS | `Ember_x.y.z_amd64.deb` | `sudo apt install ./Ember_x.y.z_amd64.deb` |
| Fedora, openSUSE | `Ember-x.y.z-1.x86_64.rpm` | `sudo dnf install ./Ember-x.y.z-1.x86_64.rpm` |
| Anything else (Arch, Hyprland setups…) | `Ember_x.y.z_amd64.AppImage` | `chmod +x Ember_*.AppImage`, then run it |

The .deb and .rpm also install a udev rule (`/usr/lib/udev/rules.d/70-ember.rules`) so you can change modes, fan curves and lighting without root. With the AppImage, install the rule once yourself:

```bash
sudo curl -fsSLo /etc/udev/rules.d/70-ember.rules https://raw.githubusercontent.com/krishd987/Ember/main/packaging/linux/70-ember.rules
```

```bash
sudo udevadm control --reload-rules && sudo udevadm trigger
```

The rule lets every local user write the performance-mode and fan-curve files, and gives the signed-in user access to the lighting controller. Without it Ember still shows readings, and says "permission denied" when you change something.

If you use asusctl/supergfxctl or another tool that sets modes and curves, close it while you use Ember so they don't overwrite each other.

### Your own wallpapers

Drop images onto the Ember window, or use **Themes → Wallpaper → Open wallpaper folder**. Ember keeps them in:

| System | Folder |
| --- | --- |
| Windows | `%APPDATA%\app.ember.control\wallpapers\library` |
| Linux | `~/.local/share/app.ember.control/wallpapers/library` |

The Catppuccin themes also have a curated gallery. To fill it, put the images in the `personal` folder next to `library` using the file names listed in `crates/ember-theme/presets/catppuccin-mocha.toml`, for example `swirly-painting.webp`. Ember doesn't ship any wallpapers.

## Build from source

You need Rust (stable) and Node.js 20 or newer. On Linux you also need the WebKitGTK development packages; on Debian or Ubuntu:

```bash
sudo apt install libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev patchelf
```

Run the tests:

```bash
cargo test -p ember-theme -p ember-hw -p ember-app
```

Build the packages for the system you're on:

```bash
cd crates/ember-app && npx @tauri-apps/cli@2 build
```

They're written to `target/release/bundle/`. To try Ember without touching the hardware, turn on **Settings → Demo mode**.

To preview the interface without building, open `ui/index.html` in a browser. It runs against a simulated laptop.

### Making a release

In the **Actions** tab, run the **Release** workflow and enter a tag such as `v0.3.0`, or push a `v*` tag. It builds the Windows installer and the Linux .deb, .rpm and AppImage, then publishes them as a GitHub release.

## Layout

| Path | What it is |
| --- | --- |
| `crates/ember-theme` | Theme format, the 23 presets, contrast checks, auto palette from an image, CSS export |
| `crates/ember-hw` | Hardware backends (Windows firmware interface, Linux kernel driver), lighting messages, fan-curve safety, simulator |
| `packaging/linux` | udev rule and post-install script for the Linux packages |
| `crates/ember-app` | The Tauri app: commands, tray, settings, sensor loop |
| `ui/` | The interface (plain HTML, CSS and JavaScript) |
| `tools/gen_presets.py` | Generates the preset files and `NOTICE.md` |

## Credits

The firmware and lighting protocol details come from studying [g-helper](https://github.com/seerge/g-helper) (GPL-3.0) and asusctl (MPL-2.0). No code was copied from either project. Palette credits and font licences are listed in [NOTICE.md](NOTICE.md).

Ember is released under the MIT licence.
