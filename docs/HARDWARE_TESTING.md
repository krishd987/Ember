# Hardware testing

Ember only writes to the firmware or the lighting controller on models listed in `VERIFIED` in `crates/ember-hw/src/models.rs`. All other models get read-only monitoring.

The G732LXS entry is there so the first tester can try writes. **It hasn't been run on real hardware yet.** Follow the checklist below on that laptop before you rely on it. If any step fails, turn on **Settings → Demo mode**, which stops all hardware writes, and record what happened.

## Before you start

- Plug in the charger and close other fan or lighting tools, including the vendor's own control app, so they don't overwrite Ember's changes.
- Keep a temperature monitor open to cross-check Ember's readings: HWiNFO on Windows, `sensors` (lm-sensors) or `nvidia-smi` on Linux.
- Know how to reset the factory curves: **Performance → Reset to factory**. A full shutdown also clears custom curves.

## Checklist

Do the steps in order. Record each result as pass or fail, along with the model code shown under **Settings → This laptop**.

### Readings

1. **Settings** shows your model and says it is verified. The top bar shows no "Demo data" or "Readings only" chip, and **Settings → Where readings come from** lists Laptop firmware for CPU temperature and fan speeds.
2. The CPU and GPU temperatures on the Overview are within 3 °C of your monitor.
3. The fan speeds track your monitor's values and read **Off** when the fans stop.
4. GPU load, clock and power appear while a game or benchmark is running.

### Performance modes

5. Switching to **Silent** makes the fans quieter within a few seconds, and the tray menu shows the same mode.
6. **Turbo** raises fan speed under load, and the mode holds after a restart.
7. Switching modes using the laptop's own key or app is reflected in Ember within 2 seconds.

### Fan curves

8. The dashed factory curve looks plausible: it rises with temperature and reaches 100% at or below 100 °C.
9. Lower one point below 70 °C and choose **Apply curve**. Fan speed follows the new curve at that temperature.
10. Lower a point at 90 °C below the factory curve and apply it. Ember raises the point and says so.
11. **Reset to factory** brings back the original fan behaviour.
12. Switching to a mode starts it on its factory curves, because the firmware resets them on a mode change.
13. Watchdog (optional, and only with care): run a heavy load with a deliberately low curve below 85 °C. If either chip holds at 95 °C for 10 seconds, Ember restores the factory curves and shows a message.

### Lighting

14. **Static** with a chosen colour lights up the keyboard, logo and lightbar.
15. Breathing, Colour cycle, Rainbow and Strobing all run, and the Slow, Normal and Fast speeds differ.
16. Brightness 0 to 3 changes the backlight. 0 turns it off.
17. In each zone, unticking **While on** turns that zone off. Unticking **While asleep** keeps it dark during sleep.
18. The rear light (if fitted) follows the effect.
19. The lighting survives a restart of Ember and of the computer.

### Per-key colours

20. In **Lighting → Paint keys**, paint Esc red. Only Esc turns red. Repeat for a few keys across the keyboard (F12, Backspace, Enter, the arrows, Space) and note any key that lights a different key, or doesn't light at all.
21. Paint the logo, the two lid strips and the six lightbar segments. Each lights the matching part.
22. **Fill** paints every key; **Undo** brings back the previous colours.
23. Restart Ember. The painted colours come back.
24. Picking an effect switches back to it; choosing **Paint keys** again shows the painted colours.

## Linux

Run the same checklist, then these extra steps. Note your distribution and the output of `uname -r`.

25. `ls /sys/devices/platform/asus-nb-wmi` lists `throttle_thermal_policy`, and `sensors` shows an `asus` device with two fans. If not, Ember shows **Readings only**.
26. **Settings → Where readings come from** lists Linux kernel drivers for CPU temperature and fan speeds.
27. Without the udev rule, changing the mode shows "permission denied". After installing the .deb or .rpm (or the rule by hand, see the README), the same change works without root.
28. After **Apply curve**, `cat /sys/class/hwmon/hwmon*/pwm1_enable` for the `asus_custom_fan_curve` device prints `1`; switching mode sets it back to `2`.
29. Lighting and per-key colours (steps 14 to 24) work through hidraw.

## Reporting

Open an issue with the model code, the BIOS version, the checklist results and the text of any messages Ember showed. A new model joins `VERIFIED` only after it passes steps 1 to 12 and 14 to 17, and per-key colours only after steps 20 to 23. The G732 key map is borrowed from the 2020 SCAR 15 (G532), so report any key that lights the wrong spot.
