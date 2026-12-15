Ember for **Windows and Linux**: performance modes, fan curves, live temperatures and per-key lighting for gaming laptops, with 23 themes and wallpaper-driven colours.

## Download

| System | File |
| --- | --- |
| Windows 10/11 | `Ember_*_x64-setup.exe` (installs for your user, no admin prompt) |
| Debian, Ubuntu, Mint, Pop!_OS | `Ember_*_amd64.deb` |
| Fedora, openSUSE | `Ember-*.x86_64.rpm` |
| Any other distro | `Ember_*_amd64.AppImage` |

Install steps are in the [README](https://github.com/krishd987/Ember#install). The builds are unsigned: on Windows choose **More info → Run anyway** in SmartScreen.

## What's new

- **Linux support.** Ember now runs on Linux using the kernel's own laptop driver: Silent, Balanced and Turbo modes, fan speeds, custom fan curves, CPU temperature from the kernel and NVIDIA GPU stats from the driver. Lighting and per-key colours go over hidraw. The .deb and .rpm install a udev rule so no root is needed.
- **Per-key colours** on the G732: paint every key, the logo, the lid strips and the lightbar.
- **Honest readings:** Settings shows where every reading comes from, and Ember never shows simulated numbers unless Demo mode is on.
- New page, mode and effect icons, a clearer tray icon, and a window that fits smaller and scaled screens.

## Before you rely on it

Writes are only enabled on the G732LXS, and that hasn't been run on real hardware yet. Work through [docs/HARDWARE_TESTING.md](https://github.com/krishd987/Ember/blob/main/docs/HARDWARE_TESTING.md) first, and turn on **Settings → Demo mode** if anything misbehaves.
